//! Tests of `delphi forge clean` (spec 135 §24.9 and erratum E1 item 6). Real git in fixture repositories under a temporary
//! directory, a fake `gh` script, and a fake machine for the process table, the mount table and the disk figures. The fixture's
//! remote is `ssh://git@github.com/o/n.git`, served by a `core.sshCommand` script from a local bare repository, so `git remote
//! get-url origin` names GitHub while nothing leaves the machine. Nothing here reads this machine's real worktrees or caches.

use super::*;
use std::cell::RefCell;
use std::process::Command;

pub(crate) struct Fx {
    _t: tempfile::TempDir,
    pub root: PathBuf,
    pub bare: PathBuf,
    pub main: PathBuf,
    pub home: PathBuf,
    pub machine: PathBuf,
    pub user_home: PathBuf,
    pub ghdir: PathBuf,
    pub gh: PathBuf,
    pub cfg: ForgeCleanConfig,
}

fn write_exec(p: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Set a path's modification time to `secs_ago` seconds before now, without following a symlink.
fn set_mtime(p: &Path, secs_ago: i64) {
    use std::os::unix::ffi::OsStrExt;
    let t = now() - secs_ago;
    let ts = [libc::timespec { tv_sec: t, tv_nsec: 0 }, libc::timespec { tv_sec: t, tv_nsec: 0 }];
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), ts.as_ptr(), libc::AT_SYMLINK_NOFOLLOW) }, 0, "{}", p.display());
}

fn age_tree(p: &Path, secs_ago: i64) {
    for e in std::fs::read_dir(p).unwrap().flatten() {
        let m = std::fs::symlink_metadata(e.path()).unwrap();
        if m.is_dir() {
            age_tree(&e.path(), secs_ago);
        } else {
            set_mtime(&e.path(), secs_ago);
        }
    }
    set_mtime(p, secs_ago);
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

impl Fx {
    pub fn new() -> Fx {
        let t = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(t.path()).unwrap();
        let bare = root.join("origin.git");
        let main = root.join("main");
        let (home, machine, user_home, ghdir) = (root.join("dhome"), root.join("machine"), root.join("home"), root.join("ghdata"));
        for d in [&home, &machine, &user_home, &ghdir] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(root.join("gitconfig"), "[user]\n\tname = t\n\temail = t@example.com\n[init]\n\tdefaultBranch = main\n[protocol \"file\"]\n\tallow = always\n[commit]\n\tgpgsign = false\n[tag]\n\tgpgsign = false\n").unwrap();
        write_exec(&root.join("fake-ssh"), &format!("#!/bin/sh\nfor a; do last=$a; done\nprog=${{last%% *}}\nexec git ${{prog#git-}} '{}'\n", bare.display()));
        let gh = root.join("gh");
        write_exec(&gh, &format!("#!/bin/sh\nd='{}'\necho \"$@\" >> \"$d/calls\"\n[ -e \"$d/fail\" ] && {{ echo 'gh: boom' >&2; exit 1; }}\nb=''\nwhile [ $# -gt 0 ]; do [ \"$1\" = --head ] && b=$2; shift; done\nif [ -f \"$d/$b.json\" ]; then cat \"$d/$b.json\"; else echo '[]'; fi\n", ghdir.display()));
        let fx = Fx { _t: t, root: root.clone(), bare: bare.clone(), main: main.clone(), home, machine, user_home, ghdir, gh, cfg: ForgeCleanConfig::default() };
        fx.git(&root, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
        fx.git(&root, &["init", "-q", "-b", "main", "main"]);
        fx.git(&main, &["config", "core.sshCommand", &root.join("fake-ssh").display().to_string()]);
        fx.git(&main, &["remote", "add", "origin", "ssh://git@github.com/o/n.git"]);
        std::fs::write(main.join("README"), "hi\n").unwrap();
        std::fs::write(main.join(".gitignore"), "target/\n.env\n").unwrap();
        fx.git(&main, &["add", "-A"]);
        fx.git(&main, &["commit", "-q", "-m", "init"]);
        fx.git(&main, &["push", "-q", "-u", "origin", "main"]);
        fx.git(&main, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
        fx
    }

    pub fn git_out(&self, dir: &Path, args: &[&str]) -> std::process::Output {
        Command::new("git").arg("-C").arg(dir).args(args).env("GIT_CONFIG_GLOBAL", self.root.join("gitconfig")).env("GIT_CONFIG_NOSYSTEM", "1").env_remove("GIT_DIR").env_remove("GIT_INDEX_FILE").output().unwrap()
    }

    pub fn git(&self, dir: &Path, args: &[&str]) -> String {
        let o = self.git_out(dir, args);
        assert!(o.status.success(), "git {:?} in {}: {}", args, dir.display(), String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }

    /// A worktree on a new branch `name` at `root/wt-<name>` (or `path`), with one commit adding `<name>.txt`.
    pub fn wt_at(&self, name: &str, path: &Path) -> (PathBuf, String) {
        self.git(&self.main, &["worktree", "add", "-q", "-b", name, &path.display().to_string(), "main"]);
        let f = format!("{}.txt", name.replace(['/', '\'', '"', '$'], "_"));
        std::fs::write(path.join(&f), format!("{}\n", name)).unwrap();
        self.git(path, &["add", &f]);
        self.git(path, &["commit", "-q", "-m", &format!("work {}", name)]);
        let tip = self.git(path, &["rev-parse", "HEAD"]);
        (path.to_path_buf(), tip)
    }

    pub fn wt(&self, name: &str) -> (PathBuf, String) {
        self.wt_at(name, &self.root.join(format!("wt-{}", name)))
    }

    /// Squash-merge `name` into main, push main, and have the fake `gh` report a merged pull request of it.
    pub fn squash(&self, name: &str, tip: &str) -> String {
        self.git(&self.main, &["merge", "-q", "--squash", name]);
        self.git(&self.main, &["commit", "-q", "-m", &format!("squash {}", name)]);
        self.git(&self.main, &["push", "-q", "origin", "main"]);
        let mc = self.git(&self.main, &["rev-parse", "HEAD"]);
        self.gh_rows(name, &json!([{"number": 1, "state": "MERGED", "headRefOid": tip, "baseRefName": "main", "mergeCommit": {"oid": mc}, "isCrossRepository": false}]));
        mc
    }

    pub fn merged(&self, name: &str) -> (PathBuf, String) {
        let (p, tip) = self.wt(name);
        self.squash(name, &tip);
        (p, tip)
    }

    pub fn gh_rows(&self, branch: &str, rows: &Value) {
        std::fs::write(self.ghdir.join(format!("{}.json", branch)), rows.to_string()).unwrap();
    }

    pub fn req(&self, json: bool) -> Req<'_> {
        Req { project: &self.main, home: &self.home, machine_dir: &self.machine, user_home: &self.user_home, cfg: &self.cfg, json, now: now() }
    }

    pub fn runner(&self) -> SystemRunner {
        SystemRunner { gh: self.gh.clone() }
    }

    pub fn report(&self, sys: &dyn Sys) -> Value {
        let o = report(&self.req(true), &mut self.runner(), sys);
        assert_eq!(o.code, 0, "{}", o.err);
        serde_json::from_str(&o.out).unwrap()
    }

    pub fn common(&self) -> PathBuf {
        self.main.join(".git")
    }
}

/// A row of a report by its path.
fn row<'a>(v: &'a Value, p: &Path) -> &'a Value {
    v["rows"].as_array().unwrap().iter().find(|r| r["path"] == p.to_string_lossy().as_ref()).unwrap_or_else(|| panic!("no row for {} in {}", p.display(), v))
}

fn reason(v: &Value, p: &Path) -> String {
    let r = row(v, p);
    if r["verdict"] == "remove" {
        assert_eq!(r["commands"].as_array().unwrap().len(), 1);
        return "remove".into();
    }
    assert_eq!(r["verdict"], "keep");
    assert!(r["commands"].as_array().unwrap().is_empty(), "a keep row prints no command: {r}");
    r["reason"].as_str().unwrap().to_string()
}

pub(crate) struct FakeSys {
    pub procs: RefCell<Result<Vec<UserProc>, String>>,
    pub mounts: Vec<PathBuf>,
    pub disk: Vec<(PathBuf, PathBuf, u32)>,
    /// Paths under which the disk use cannot be read.
    pub disk_fails: Vec<PathBuf>,
    pub alive: Vec<i32>,
    pub cwd: PathBuf,
}

impl FakeSys {
    fn new(fx: &Fx) -> FakeSys {
        FakeSys { procs: RefCell::new(Ok(vec![])), mounts: vec![PathBuf::from("/")], disk: vec![], disk_fails: vec![], alive: vec![], cwd: fx.root.clone() }
    }
}

impl Sys for FakeSys {
    fn procs(&self, _files: bool) -> Result<Vec<UserProc>, String> {
        self.procs.borrow().clone()
    }
    fn mounts(&self) -> Result<Vec<PathBuf>, String> {
        Ok(self.mounts.clone())
    }
    fn disk(&self, path: &Path) -> Result<(PathBuf, u32), String> {
        let p = canon(path);
        if self.disk_fails.iter().any(|f| p.starts_with(f)) {
            return Err(format!("{}: statfs failed", p.display()));
        }
        Ok(self.disk.iter().find(|(pre, ..)| p.starts_with(pre)).map(|(_, m, pct)| (m.clone(), *pct)).unwrap_or((PathBuf::from("/fake"), 50)))
    }
    fn alive(&self, pid: i32, _start: u64) -> bool {
        self.alive.contains(&pid)
    }
    fn cwd(&self) -> Option<PathBuf> {
        Some(self.cwd.clone())
    }
    fn my_pid(&self) -> i32 {
        1
    }
}

fn proc_at(pid: i32, name: &str, cwd: &Path) -> UserProc {
    UserProc { pid, name: name.into(), cwd: cwd.to_path_buf(), open: vec![] }
}

fn check(fx: &Fx, sys: &dyn Sys, p: &Path, tip: &str, branch: &str) -> i32 {
    check_with(fx, sys, p, tip, branch).code
}

fn check_with(fx: &Fx, sys: &dyn Sys, p: &Path, tip: &str, branch: &str) -> Out {
    super::check(&fx.req(false), p, tip, branch, &mut fx.runner(), sys)
}

/// specs/135 AC-A10-2: a squash-merged worktree holding ignored and untracked files is `remove`, with exactly the line of §24.3
/// item 4; its delete part removes the directory and the registration, ignored files included. (The whole line, through the
/// built binary, is `printed_commands_remove_the_worktree` in `tests/forge_clean.rs`.)
#[test]
fn remove_takes_ignored_and_untracked() {
    let fx = Fx::new();
    let (p, tip) = fx.merged("sq");
    std::fs::create_dir_all(p.join("target/debug")).unwrap();
    std::fs::write(p.join("target/debug/big"), "x").unwrap();
    std::fs::write(p.join(".env"), "SECRET=1").unwrap();
    std::fs::write(p.join("notes.txt"), "mine").unwrap();
    let sys = FakeSys::new(&fx);
    let v = fx.report(&sys);
    assert_eq!(reason(&v, &p), "remove");
    let want = format!("delphi forge clean --check '{0}' '{1}' 'sq' && git -C '{2}' worktree remove --force '{0}'", p.display(), tip, fx.main.display());
    assert_eq!(row(&v, &p)["commands"], json!([want]));
    let text = report(&fx.req(false), &mut fx.runner(), &sys).out;
    assert!(text.contains(&format!("\n{}\n", want)) && text.contains("A remove row is a fact, not a permission"), "{text}");
    assert_eq!(check(&fx, &sys, &p, &tip, "sq"), 0, "the check passes straight after the report");
    let delete = want.split(" && ").nth(1).unwrap();
    let o = Command::new("sh").arg("-c").arg(delete).env("GIT_CONFIG_GLOBAL", fx.root.join("gitconfig")).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!p.exists(), "the directory is gone, ignored files included");
    assert!(!fx.git(&fx.main, &["worktree", "list"]).contains("wt-sq"), "the registration is gone");
    assert!(fx.git_out(&fx.main, &["rev-parse", "--verify", "refs/heads/sq"]).status.success(), "no branch is deleted");
}

/// specs/135 AC-A10-3: a merge-commit merge, and a no-PR branch whose upstream was deleted, are `remove`.
#[test]
fn merge_commit_and_gone_upstream_remove() {
    let fx = Fx::new();
    let (a, atip) = fx.wt("mc");
    fx.git(&fx.main, &["merge", "-q", "--no-ff", "-m", "merge mc", "mc"]);
    fx.git(&fx.main, &["push", "-q", "origin", "main"]);
    let mc = fx.git(&fx.main, &["rev-parse", "HEAD"]);
    fx.gh_rows("mc", &json!([{"number": 2, "state": "MERGED", "headRefOid": atip, "baseRefName": "main", "mergeCommit": {"oid": mc}, "isCrossRepository": false}]));
    let (b, _) = fx.wt("gone");
    fx.git(&b, &["push", "-q", "-u", "origin", "gone"]);
    fx.git(&fx.main, &["merge", "-q", "--no-ff", "-m", "merge gone", "gone"]);
    fx.git(&fx.main, &["push", "-q", "origin", "main", ":gone"]);
    let v = fx.report(&FakeSys::new(&fx));
    assert_eq!(reason(&v, &a), "remove");
    assert_eq!(reason(&v, &b), "remove");
}

/// specs/135 AC-A10-3: a no-PR branch that is an ancestor of origin/main with no upstream (a new worktree) is kept.
#[test]
fn fresh_branch_is_kept() {
    let fx = Fx::new();
    let p = fx.root.join("wt-fresh");
    fx.git(&fx.main, &["worktree", "add", "-q", "-b", "fresh", &p.display().to_string(), "main"]);
    let v = fx.report(&FakeSys::new(&fx));
    assert_eq!(reason(&v, &p), "not on origin/main (no upstream)");
}

/// specs/135 AC-A10-4: not on main, one case each, all kept: an open PR, a closed PR, commits after the merged PR, a PR into
/// `release/1.0`, a fork's PR and a row with a null field.
#[test]
fn not_on_main_keeps() {
    let fx = Fx::new();
    let row_of = |state: &str, head: &str, base: &str, mc: Value, cross: Value| json!([{"number": 3, "state": state, "headRefOid": head, "baseRefName": base, "mergeCommit": mc, "isCrossRepository": cross}]);
    let (open, otip) = fx.wt("open");
    fx.gh_rows("open", &row_of("OPEN", &otip, "main", Value::Null, json!(false)));
    let (closed, ctip) = fx.wt("closed");
    fx.gh_rows("closed", &row_of("CLOSED", &ctip, "main", Value::Null, json!(false)));
    let (after, atip) = fx.merged("after");
    std::fs::write(after.join("more.txt"), "more").unwrap();
    fx.git(&after, &["add", "more.txt"]);
    fx.git(&after, &["commit", "-q", "-m", "more"]);
    let (rel, rtip) = fx.merged("rel");
    let mc = fx.git(&fx.main, &["rev-parse", "HEAD"]);
    fx.gh_rows("rel", &row_of("MERGED", &rtip, "release/1.0", json!({"oid": mc}), json!(false)));
    let (fork, ftip) = fx.merged("fork");
    let mc = fx.git(&fx.main, &["rev-parse", "HEAD"]);
    fx.gh_rows("fork", &row_of("MERGED", &ftip, "main", json!({"oid": mc}), json!(true)));
    let (null, ntip) = fx.merged("null");
    fx.gh_rows("null", &row_of("MERGED", &ntip, "main", json!({"oid": null}), json!(false)));
    let v = fx.report(&FakeSys::new(&fx));
    assert_eq!(reason(&v, &open), "not on origin/main (pull request not merged)");
    assert_eq!(reason(&v, &closed), "not on origin/main (pull request not merged)");
    assert_eq!(reason(&v, &after), "not on origin/main (commits after the merged pull request)", "tip {atip} moved on");
    for p in [&rel, &fork, &null] {
        assert!(reason(&v, p).starts_with("not on origin/main ("), "{}", p.display());
    }
}

fn write_claim(fx: &Fx, branch: &str) {
    let c = json!({"version": 1, "claims": [{"repo": canon(&fx.common()).display().to_string(), "spec": "135-x", "slice": "Z1", "by": "other", "branch": branch, "at": "2026-12-19T00:00:00Z", "expires": "2099-01-01T00:00:00Z"}]});
    std::fs::create_dir_all(fx.home.join("forge")).unwrap();
    std::fs::write(fx.home.join("forge/claims.json"), c.to_string()).unwrap();
}

/// specs/135 AC-A10-5: one case per remaining keep reason of §24.2, each kept with its reason and no command printed.
#[test]
fn each_keep_reason() {
    let fx = Fx::new();
    let (unc, _) = fx.merged("unc");
    std::fs::write(unc.join("unc.txt"), "edited\n").unwrap();
    let (claim, _) = fx.merged("claim");
    write_claim(&fx, "claim");
    let (key, _) = fx.merged("key");
    let keys = json!({"version": 1, "next_gen": 2, "keys": [{"repo": canon(&fx.common()).display().to_string(), "key": "fix:x", "gen": 1, "owner": {"label": "l", "worktree": key.display().to_string()}, "label": "l", "at": "2026-12-19T00:00:00Z", "expires": "2099-01-01T00:00:00Z"}]});
    std::fs::write(fx.home.join("forge/keys.json"), keys.to_string()).unwrap();
    let (slot, _) = fx.merged("slot");
    let heavy = json!({"version": 1, "entries": [{"id": "h_00000001", "what": "build", "by": "o", "pid": 4242, "pid_start": 7, "started": "2026-12-19T00:00:00Z", "expect_min": 30, "until": "2099-01-01T00:00:00Z", "slot": true}]});
    std::fs::write(fx.machine.join("heavy.json"), heavy.to_string()).unwrap();
    let (procd, _) = fx.merged("procd");
    let (cur, _) = fx.merged("cur");
    let (det, _) = fx.merged("det");
    fx.git(&det, &["checkout", "-q", "--detach"]);
    let (lock, _) = fx.merged("lock");
    fx.git(&fx.main, &["worktree", "lock", &lock.display().to_string()]);
    let (op, _) = fx.merged("op");
    let gd = fx.git(&op, &["rev-parse", "--absolute-git-dir"]);
    std::fs::write(Path::new(&gd).join("MERGE_HEAD"), "x\n").unwrap();
    let (gone, _) = fx.merged("gone");
    std::fs::remove_dir_all(&gone).unwrap();
    let (odd, _) = fx.wt_at("odd", &fx.root.join("wt-odd\nline"));
    let mut sys = FakeSys::new(&fx);
    sys.alive = vec![4242];
    *sys.procs.borrow_mut() = Ok(vec![proc_at(4242, "claude", &slot), proc_at(777, "zsh", &procd.join("sub"))]);
    sys.cwd = cur.clone();
    let v = fx.report(&sys);
    for (p, want) in [
        (&unc, "uncommitted tracked change".to_string()),
        (&claim, "live claim".into()),
        (&key, "live key".into()),
        (&slot, "live slot".into()),
        (&procd, "process inside (777 zsh)".into()),
        (&fx.main, "main checkout".into()),
        (&cur, "current directory".into()),
        (&det, "detached".into()),
        (&lock, "locked".into()),
        (&op, "operation in progress".into()),
        (&gone, "directory missing".into()),
        (&odd, "unprintable path".into()),
    ] {
        assert_eq!(reason(&v, p), want, "{:?}", p);
    }
    // Ownership unknown: a process table, or a store, that cannot be read.
    *sys.procs.borrow_mut() = Err("process 9 x".into());
    sys.cwd = fx.root.clone();
    let v = fx.report(&sys);
    assert_eq!(reason(&v, &procd), "ownership unknown (process 9 x)");
    *sys.procs.borrow_mut() = Ok(vec![]);
    std::fs::write(fx.home.join("forge/claims.json"), "{not json").unwrap();
    let v = fx.report(&sys);
    assert_eq!(reason(&v, &procd), "ownership unknown (claims)");
}

/// specs/135 AC-A10-6b: between the report and the printed line, a tracked edit, a moved tip, a switched branch, a claim taken and
/// an index made unreadable each make `--check` exit 1, and the worktree and its branch stay. (A submodule initialised and
/// edited is in `populated_submodule_keeps`.) The printed line holds no `branch -d`.
#[test]
fn printed_line_rechecks() {
    let fx = Fx::new();
    let names = ["edit", "tip", "switch", "claimed", "index"];
    let made: Vec<(PathBuf, String)> = names.iter().map(|n| fx.merged(n)).collect();
    let sys = FakeSys::new(&fx);
    let v = fx.report(&sys);
    for (p, tip) in &made {
        assert_eq!(reason(&v, p), "remove");
        let line = row(&v, p)["commands"][0].as_str().unwrap().to_string();
        assert!(!line.contains("branch -d") && !line.contains("branch -D"), "{line}");
        let b = p.file_name().unwrap().to_str().unwrap().trim_start_matches("wt-").to_string();
        assert_eq!(check(&fx, &sys, p, tip, &b), 0);
    }
    std::fs::write(made[0].0.join("edit.txt"), "changed\n").unwrap();
    std::fs::write(made[1].0.join("tip2.txt"), "x").unwrap();
    fx.git(&made[1].0, &["add", "tip2.txt"]);
    fx.git(&made[1].0, &["commit", "-q", "-m", "moved"]);
    fx.git(&made[2].0, &["switch", "-q", "-c", "elsewhere"]);
    write_claim(&fx, "claimed");
    let gd = fx.git(&made[4].0, &["rev-parse", "--absolute-git-dir"]);
    let index = Path::new(&gd).join("index");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&index, std::fs::Permissions::from_mode(0o000)).unwrap();
    for ((p, tip), n) in made.iter().zip(names) {
        let o = check_with(&fx, &sys, p, tip, n);
        assert_eq!(o.code, 1, "{n}: {}", o.err);
        assert!(o.err.starts_with("delphi forge clean --check: ") && o.err.lines().count() == 1, "{n}: {}", o.err);
        assert!(p.is_dir(), "{n}: the worktree stays");
        assert!(fx.git_out(&fx.main, &["rev-parse", "--verify", &format!("refs/heads/{}", n)]).status.success(), "{n}: the branch stays");
    }
    std::fs::set_permissions(&index, std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// specs/135 AC-A10-6b: a worktree with a mount point below it, and one whose root is itself a mount point, are each kept.
#[test]
fn mount_at_or_below_root_keeps() {
    let fx = Fx::new();
    let (below, _) = fx.merged("below");
    let (at, _) = fx.merged("at");
    let mut sys = FakeSys::new(&fx);
    sys.mounts = vec![PathBuf::from("/"), below.join("target/ram"), at.clone()];
    let v = fx.report(&sys);
    assert_eq!(reason(&v, &below), "mount at or below root");
    assert_eq!(reason(&v, &at), "mount at or below root");
}

/// specs/135 AC-A10-6b: a remote rewound after the fetch makes `--check` exit 1.
#[test]
fn rewound_remote_fails_check() {
    let fx = Fx::new();
    let (p, tip) = fx.merged("rw");
    let sys = FakeSys::new(&fx);
    assert_eq!(reason(&fx.report(&sys), &p), "remove");
    let first = fx.git(&fx.bare, &["rev-list", "--max-parents=0", "main"]);
    fx.git(&fx.bare, &["update-ref", "refs/heads/main", &first]);
    let o = check_with(&fx, &sys, &p, &tip, "rw");
    assert_eq!(o.code, 1);
    assert!(o.err.contains("moved since the report"), "{}", o.err);
}

/// specs/135 AC-A10-6b: a remote whose `HEAD` moved to `trunk`, with `main` unchanged, makes `--check` exit 1.
#[test]
fn moved_remote_head_fails_check() {
    let fx = Fx::new();
    let (p, tip) = fx.merged("mh");
    let sys = FakeSys::new(&fx);
    assert_eq!(reason(&fx.report(&sys), &p), "remove");
    fx.git(&fx.bare, &["branch", "trunk", "main"]);
    fx.git(&fx.bare, &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    assert_eq!(check(&fx, &sys, &p, &tip, "mh"), 1);
}

/// specs/135 AC-A10-6b: a remote whose default branch moved from `main` to `trunk` while the local `origin/HEAD` still names
/// `main` keeps every worktree with `default branch uncertain`.
#[test]
fn moved_default_keeps() {
    let fx = Fx::new();
    let (p, _) = fx.merged("md");
    fx.git(&fx.bare, &["branch", "trunk", "main"]);
    fx.git(&fx.bare, &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    let v = fx.report(&FakeSys::new(&fx));
    assert_eq!(reason(&v, &p), "default branch uncertain");
    assert!(v["rows"].as_array().unwrap().iter().all(|r| r["commands"].as_array().unwrap().is_empty()));
}

/// specs/135 AC-A10-6b: a worktree holding an ignored nested clone is kept.
#[test]
fn nested_repository_keeps() {
    let fx = Fx::new();
    let (p, _) = fx.merged("nest");
    std::fs::create_dir_all(p.join("target")).unwrap();
    fx.git(&p.join("target"), &["init", "-q", "inner"]);
    assert_eq!(reason(&fx.report(&FakeSys::new(&fx)), &p), "nested repository");
}

/// specs/135 AC-A10-6b: a replace ref that makes the tip look merged does not make it `remove`.
#[test]
fn replace_refs_ignored() {
    let fx = Fx::new();
    let (p, tip) = fx.wt("rep");
    fx.git(&p, &["push", "-q", "-u", "origin", "rep"]);
    fx.git(&fx.main, &["push", "-q", "origin", ":rep"]);
    let m = fx.git(&fx.main, &["rev-parse", "main"]);
    let parent = fx.git(&fx.main, &["rev-parse", "main^{tree}"]);
    let fake = fx.git(&fx.main, &["commit-tree", &parent, "-p", &tip, "-m", "looks merged"]);
    fx.git(&fx.main, &["replace", &m, &fake]);
    assert!(fx.git_out(&fx.main, &["merge-base", "--is-ancestor", &tip, "main"]).status.success(), "the replace ref fools plain git");
    let v = fx.report(&FakeSys::new(&fx));
    assert_eq!(reason(&v, &p), "not on origin/main (no pull request, commits not on it)");
}

/// specs/135 AC-A10-6b: a checkout whose `core.fsmonitor` names a script that writes a marker leaves no marker after a report or a
/// `--check`.
#[test]
fn fsmonitor_never_runs() {
    let fx = Fx::new();
    let (p, tip) = fx.merged("fsm");
    let marker = fx.root.join("fsmonitor-ran");
    write_exec(&fx.root.join("fsm.sh"), &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()));
    fx.git(&fx.main, &["config", "core.fsmonitor", &fx.root.join("fsm.sh").display().to_string()]);
    fx.git_out(&p, &["status"]);
    assert!(marker.exists(), "plain git status runs the fsmonitor script");
    std::fs::remove_file(&marker).unwrap();
    let sys = FakeSys::new(&fx);
    assert_eq!(reason(&fx.report(&sys), &p), "remove");
    assert_eq!(check(&fx, &sys, &p, &tip, "fsm"), 0);
    assert!(!marker.exists(), "no fsmonitor script ran");
}

/// specs/135 AC-A10-6b: a worktree with an initialised submodule holding an edit, with `submodule.<name>.ignore=all`, is kept; and
/// a submodule initialised and edited after the report makes `--check` exit 1.
#[test]
fn populated_submodule_keeps() {
    let fx = Fx::new();
    let src = fx.root.join("subsrc");
    fx.git(&fx.root, &["init", "-q", "subsrc"]);
    std::fs::write(src.join("s.txt"), "s\n").unwrap();
    fx.git(&src, &["add", "s.txt"]);
    fx.git(&src, &["commit", "-q", "-m", "s"]);
    fx.git(&fx.main, &["submodule", "add", "-q", &src.display().to_string(), "sub"]);
    fx.git(&fx.main, &["commit", "-q", "-m", "add sub"]);
    fx.git(&fx.main, &["push", "-q", "origin", "main"]);
    let (p, tip) = fx.merged("withsub");
    let sys = FakeSys::new(&fx);
    assert_eq!(reason(&fx.report(&sys), &p), "remove", "an uninitialised submodule does not keep it");
    fx.git(&p, &["submodule", "update", "-q", "--init"]);
    std::fs::write(p.join("sub/s.txt"), "edited\n").unwrap();
    fx.git(&fx.main, &["config", "submodule.sub.ignore", "all"]);
    assert_eq!(fx.git(&p, &["status", "--porcelain"]), "", "the superproject's status does not show the edit");
    assert_eq!(check(&fx, &sys, &p, &tip, "withsub"), 1);
    assert_eq!(reason(&fx.report(&sys), &p), "populated submodule");
}

/// specs/135 AC-A10-6: an edited file marked assume-unchanged, one marked skip-worktree, and a flag with no edit: `git status` is
/// clean for all three, and each is kept as a hidden tracked change.
#[test]
fn assume_unchanged_keeps() {
    hidden_case("au", &["--assume-unchanged"], true);
}

/// specs/135 AC-A10-6 (see `assume_unchanged_keeps`).
#[test]
fn skip_worktree_keeps() {
    hidden_case("sw", &["--skip-worktree"], true);
}

/// specs/135 AC-A10-6 (see `assume_unchanged_keeps`).
#[test]
fn flag_without_edit_keeps() {
    hidden_case("nf", &["--assume-unchanged"], false);
}

fn hidden_case(name: &str, flag: &[&str], edit: bool) {
    let fx = Fx::new();
    let (p, _) = fx.merged(name);
    let f = format!("{}.txt", name);
    let mut args = vec!["update-index"];
    args.extend_from_slice(flag);
    args.push(&f);
    fx.git(&p, &args);
    if edit {
        std::fs::write(p.join(&f), "hidden edit\n").unwrap();
    }
    assert_eq!(fx.git(&p, &["status", "--porcelain"]), "", "git status is clean");
    assert_eq!(reason(&fx.report(&FakeSys::new(&fx)), &p), format!("hidden tracked change ({})", f));
}

/// specs/135 AC-A10-7: an unreachable remote keeps every worktree with `fetch failed`, prints no command, and exits 0.
#[test]
fn failed_fetch_keeps_everything() {
    let fx = Fx::new();
    let (p, _) = fx.merged("ff");
    fx.git(&fx.main, &["config", "core.sshCommand", "false"]);
    let sys = FakeSys::new(&fx);
    let v = fx.report(&sys);
    assert_eq!(v["fetch"]["ok"], false);
    assert_eq!(reason(&v, &p), "fetch failed");
    let o = report(&fx.req(false), &mut fx.runner(), &sys);
    assert_eq!(o.code, 0);
    assert!(o.out.contains("fetch failed: ") && !o.out.contains("delphi forge clean --check"), "{}", o.out);
}

/// specs/135 AC-A10-7: a failing `gh` keeps every worktree that needs the pull-request proof.
#[test]
fn failed_gh_keeps() {
    let fx = Fx::new();
    let (p, _) = fx.merged("gf");
    std::fs::write(fx.ghdir.join("fail"), "").unwrap();
    assert_eq!(reason(&fx.report(&FakeSys::new(&fx)), &p), "not on origin/main (gh failed: gh exited 1)");
    let calls = std::fs::read_to_string(fx.ghdir.join("calls")).unwrap();
    assert!(calls.contains("--repo github.com/o/n --head gf"), "gh is bound to the remote's host: {calls}");
}

/// Path, kind, size and content hash of every file under `dirs`, less the fetch's own writes.
fn snapshot(dirs: &[&Path], skip: &dyn Fn(&str) -> bool) -> std::collections::BTreeMap<String, (bool, u64, String)> {
    use sha2::Digest;
    let mut out = std::collections::BTreeMap::new();
    let mut stack: Vec<PathBuf> = dirs.iter().map(|d| d.to_path_buf()).collect();
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let key = p.display().to_string();
            if skip(&key) {
                continue;
            }
            let m = std::fs::symlink_metadata(&p).unwrap();
            if m.is_dir() {
                stack.push(p);
                out.insert(key, (true, 0, String::new()));
            } else {
                let h: String = sha2::Sha256::digest(std::fs::read(&p).unwrap_or_default()).iter().map(|b| format!("{:02x}", b)).collect();
                out.insert(key, (false, m.len(), h));
            }
        }
    }
    out
}

/// Push a new commit to the remote's main from a separate clone, so the report's fetch has something to bring.
fn remote_moves(fx: &Fx) {
    let other = fx.root.join("other");
    fx.git(&fx.root, &["-c", &format!("core.sshCommand={}", fx.root.join("fake-ssh").display()), "clone", "-q", "ssh://git@github.com/o/n.git", "other"]);
    fx.git(&other, &["config", "core.sshCommand", &fx.root.join("fake-ssh").display().to_string()]);
    std::fs::write(other.join("later.txt"), "later\n").unwrap();
    fx.git(&other, &["add", "later.txt"]);
    fx.git(&other, &["commit", "-q", "-m", "later"]);
    fx.git(&other, &["push", "-q", "origin", "HEAD:main"]);
}

/// specs/135 AC-A10-8: a report writes nothing but the fetch's ref, its reflog and new objects; every worktree's index keeps its
/// bytes and mtime.
#[test]
fn report_writes_nothing() {
    let fx = Fx::new();
    let (a, _) = fx.merged("wa");
    let (b, _) = fx.wt("wb");
    std::fs::write(b.join("wb.txt"), "dirty\n").unwrap();
    remote_moves(&fx);
    let common = fx.common();
    let skip = |k: &str| k.contains("/objects/") || k.ends_with("refs/remotes/origin/main") || k.ends_with("logs/refs/remotes/origin") || k.ends_with("logs/refs/remotes/origin/main");
    let dirs: Vec<&Path> = vec![&common, &fx.main, &a, &b];
    let index_of = |p: &Path| {
        use std::os::unix::fs::MetadataExt;
        let gd = PathBuf::from(fx.git(p, &["rev-parse", "--absolute-git-dir"])).join("index");
        let m = std::fs::metadata(&gd).unwrap();
        (std::fs::read(&gd).unwrap(), m.mtime(), m.mtime_nsec())
    };
    let idx: Vec<_> = [&fx.main, &a, &b].iter().map(|p| index_of(p)).collect();
    let before = snapshot(&dirs, &skip);
    let old = fx.git(&fx.main, &["rev-parse", "refs/remotes/origin/main"]);
    let v = fx.report(&FakeSys::new(&fx));
    assert_eq!(v["fetch"]["ok"], true);
    assert_ne!(fx.git(&fx.main, &["rev-parse", "refs/remotes/origin/main"]), old, "the fetch moved origin/main");
    assert_eq!(snapshot(&dirs, &skip), before, "nothing else changed");
    let idx2: Vec<_> = [&fx.main, &a, &b].iter().map(|p| index_of(p)).collect();
    assert!(idx == idx2, "each index keeps its bytes and mtime");
}

/// One recorded run: the program, its arguments and its environment.
type Call = (Prog, Vec<String>, Vec<(String, String)>);

struct Recorder {
    inner: SystemRunner,
    calls: Vec<Call>,
}

impl Runner for Recorder {
    fn run(&mut self, prog: Prog, args: &[String], env: &[(&str, &str)]) -> Result<Ran, String> {
        self.calls.push((prog, args.to_vec(), env.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()));
        self.inner.run(prog, args, env)
    }
}

/// The git subcommand of a recorded call (after `-C <dir>` and the `-c <key=value>` pairs).
fn subcommand(args: &[String]) -> (String, Vec<String>) {
    let mut i = 0;
    while i < args.len() && (args[i] == "-C" || args[i] == "-c") {
        i += 2;
    }
    (args.get(i).cloned().unwrap_or_default(), args[(i + 1).min(args.len())..].to_vec())
}

/// specs/135 AC-A10-8: a recording runner shows no `worktree remove`, `prune` or `lock`, no `branch`, no `update-index`, and
/// `GIT_OPTIONAL_LOCKS=0` on every read; only `git` and `gh` are started.
#[test]
fn report_runs_no_mutating_git() {
    let fx = Fx::new();
    let (p, tip) = fx.merged("rec");
    fx.wt("other");
    let mut rec = Recorder { inner: fx.runner(), calls: vec![] };
    let sys = FakeSys::new(&fx);
    assert_eq!(report(&fx.req(true), &mut rec, &sys).code, 0);
    assert_eq!(super::check(&fx.req(false), &p, &tip, "rec", &mut rec, &sys).code, 0);
    let mut fetches = 0;
    for (prog, args, env) in &rec.calls {
        if *prog == Prog::Gh {
            assert_eq!(&args[..2], ["pr", "list"]);
            continue;
        }
        let (sub, rest) = subcommand(args);
        assert!(env.contains(&("GIT_OPTIONAL_LOCKS".into(), "0".into())) && env.contains(&("GIT_NO_REPLACE_OBJECTS".into(), "1".into())), "{args:?}");
        assert!(args.windows(2).any(|w| w == ["-c", "core.fsmonitor=false"]) && args.windows(2).any(|w| w == ["-c", "core.hooksPath=/dev/null"]), "{args:?}");
        assert!(!["branch", "update-index", "prune", "gc", "reset", "checkout", "switch", "commit", "push", "update-ref"].contains(&sub.as_str()), "{args:?}");
        if sub == "worktree" {
            assert_eq!(rest.first().map(String::as_str), Some("list"), "{args:?}");
        }
        if sub == "fetch" {
            fetches += 1;
        }
    }
    assert_eq!(fetches, 1, "one fetch, by the report only");
}

/// specs/135 AC-A10-9: with prune, tags, an extra refspec, a reference-transaction hook, maintenance, gc and commit-graph writes
/// all configured, the fetch writes only `refs/remotes/origin/main`, adds no tag, writes no commit graph and runs no hook.
#[test]
fn fetch_writes_only_origin_default() {
    let fx = Fx::new();
    let (p, _) = fx.merged("fw");
    remote_moves(&fx);
    let other = fx.root.join("other");
    fx.git(&other, &["tag", "v9"]);
    fx.git(&other, &["push", "-q", "origin", "v9", "HEAD:refs/heads/extra"]);
    let m = &fx.main;
    for (k, val) in [("remote.origin.prune", "true"), ("remote.origin.tagOpt", "--tags"), ("maintenance.auto", "true"), ("gc.auto", "1"), ("fetch.writeCommitGraph", "true")] {
        fx.git(m, &["config", k, val]);
    }
    fx.git(m, &["config", "--add", "remote.origin.fetch", "+refs/heads/*:refs/remotes/mirror/*"]);
    fx.git(m, &["update-ref", "refs/remotes/origin/stale", "HEAD"]);
    let marker = fx.root.join("hook-ran");
    write_exec(&fx.common().join("hooks/reference-transaction"), &format!("#!/bin/sh\ntouch '{}'\n", marker.display()));
    let refs = |fx: &Fx| fx.git(&fx.main, &["for-each-ref", "--format=%(refname) %(if)%(symref)%(then)-> %(symref)%(else)%(objectname)%(end)"]);
    let before: Vec<String> = refs(&fx).lines().map(str::to_string).collect();
    let v = fx.report(&FakeSys::new(&fx));
    assert_eq!(v["fetch"]["ok"], true);
    let after: Vec<String> = refs(&fx).lines().map(str::to_string).collect();
    let changed: Vec<&String> = after.iter().filter(|l| !before.contains(l)).chain(before.iter().filter(|l| !after.contains(l))).collect();
    assert!(changed.iter().all(|l| l.starts_with("refs/remotes/origin/main ")), "only origin/main changed: {changed:?}");
    assert_eq!(changed.len(), 2, "origin/main moved: {changed:?}");
    assert!(!marker.exists(), "no hook ran");
    let objects = fx.common().join("objects/info");
    assert!(!std::fs::read_dir(&objects).map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("commit-graph"))).unwrap_or(false), "no commit graph");
    assert!(!fx.common().join("gc.pid").exists() && !fx.common().join("objects/maintenance.lock").exists());
    let _ = p;
}

fn schema() -> jsonschema::Validator {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let s: Value = serde_json::from_str(&std::fs::read_to_string(root.join("schemas/forge-clean.schema.json")).unwrap()).unwrap();
    jsonschema::validator_for(&s).unwrap()
}

/// specs/135 AC-A10-10: `--json` validates against `schemas/forge-clean.schema.json` and carries the same rows and commands as
/// the text.
#[test]
fn clean_json_validates() {
    let mut fx = Fx::new();
    let (p, _) = fx.merged("js");
    fx.wt("kept");
    let cache = fx.user_home.join(".cache/delphi-target-js");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("CACHEDIR.TAG"), format!("{}\n", CACHE_SIGNATURE)).unwrap();
    age_tree(&cache, 3 * 86400);
    fx.cfg.cache_globs = vec!["~/.cache/delphi-target-*".into()];
    let sys = FakeSys::new(&fx);
    let v = fx.report(&sys);
    let errs: Vec<String> = schema().iter_errors(&v).map(|e| e.to_string()).collect();
    assert!(errs.is_empty(), "{errs:?}\n{v}");
    let text = report(&fx.req(false), &mut fx.runner(), &sys).out;
    assert_eq!(text.lines().filter(|l| l.starts_with("remove ") || l.starts_with("keep ")).count(), v["rows"].as_array().unwrap().len());
    for r in v["rows"].as_array().unwrap().iter().chain(v["caches"].as_array().unwrap()) {
        for c in r["commands"].as_array().unwrap() {
            assert!(text.lines().any(|l| l == c.as_str().unwrap()), "{c} is in the text");
        }
    }
    assert_eq!(reason(&v, &p), "remove");
    assert_eq!(v["caches"][0]["verdict"], "remove-cache");
}

/// specs/135 AC-A10-10: a branch name with quotes prints tamed and its command is quoted exactly; a path with an escape character
/// prints tamed and is kept.
#[test]
fn clean_quotes_and_tames() {
    let fx = Fx::new();
    let name = "it's-\"q\"$x`y`";
    let (p, tip) = fx.merged(name);
    let (esc, _) = fx.wt_at("esc", &fx.root.join("wt-\u{1b}[31mred"));
    let sys = FakeSys::new(&fx);
    let v = fx.report(&sys);
    assert_eq!(reason(&v, &p), "remove");
    assert_eq!(reason(&v, &esc), "unprintable path");
    let line = row(&v, &p)["commands"][0].as_str().unwrap().to_string();
    assert!(line.contains(&format!(" '{}' 'it'\\''s-\"q\"$x`y`' && ", tip)), "{line}");
    let words = Command::new("sh").arg("-c").arg(format!("printf '%s\\n' {}", line.split(" && ").next().unwrap().trim_start_matches("delphi forge clean --check "))).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&words.stdout), format!("{}\n{}\n{}\n", p.display(), tip, name), "the shell reads back exactly the words");
    let text = report(&fx.req(false), &mut fx.runner(), &sys).out;
    assert!(!text.contains('\u{1b}') && text.contains("\\u{1b}[31mred"), "{text}");
}

/// specs/135 AC-A10-11: with a faked disk and worktrees on two mounts, one disk line per mount appears and `above_limit` follows
/// `disk_clean_percent` per mount.
#[test]
fn disk_line_and_limit() {
    let mut fx = Fx::new();
    let (a, _) = fx.merged("da");
    let mut sys = FakeSys::new(&fx);
    sys.disk = vec![(canon(&a), PathBuf::from("/m1"), 90), (fx.root.clone(), PathBuf::from("/m2"), 40)];
    let v = fx.report(&sys);
    assert_eq!(v["disk"], json!([{"mount": "/m2", "percent": 40, "limit": 85, "above_limit": false}, {"mount": "/m1", "percent": 90, "limit": 85, "above_limit": true}]));
    assert_eq!(row(&v, &a)["mount"], "/m1");
    assert_eq!(row(&v, &fx.main)["mount"], "/m2");
    let text = report(&fx.req(false), &mut fx.runner(), &sys).out;
    assert!(text.starts_with("disk: 40% used on /m2 (limit 85%)\ndisk: 90% used on /m1 (limit 85%) above the limit\n"), "{text}");
    fx.cfg.disk_clean_percent = 95;
    assert_eq!(fx.report(&sys)["disk"][1]["above_limit"], false);
    // A filesystem whose use cannot be read keeps a line, never dropped (red-team P2-3).
    sys.disk_fails = vec![canon(&a)];
    let v = fx.report(&sys);
    let bad = v["disk"].as_array().unwrap().iter().find(|d| d["mount"] == a.to_string_lossy().as_ref()).unwrap_or_else(|| panic!("{v}"));
    assert_eq!((bad["percent"].clone(), bad["above_limit"].clone()), (Value::Null, json!(false)));
    assert!(schema().is_valid(&v), "{v}");
    let text = report(&fx.req(false), &mut fx.runner(), &sys).out;
    assert!(text.contains(&format!("disk: use unreadable for {} (", a.display())), "{text}");
}

/// specs/135 AC-A10-6b, red-team P2-1: a checkout with no local `refs/remotes/origin/HEAD` has nothing to compare the remote's
/// default with, so every worktree is kept with `default branch uncertain`.
#[test]
fn absent_origin_head_keeps() {
    let fx = Fx::new();
    let (p, tip) = fx.merged("noh");
    fx.git(&fx.main, &["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"]);
    let sys = FakeSys::new(&fx);
    assert_eq!(reason(&fx.report(&sys), &p), "default branch uncertain");
    assert_eq!(check(&fx, &sys, &p, &tip, "noh"), 1);
}

// ---------------------------------------------------------------- caches (erratum E1, AC-A10-14)

fn tagged(dir: &Path) {
    std::fs::create_dir_all(dir.join("debug/deps")).unwrap();
    std::fs::write(dir.join("CACHEDIR.TAG"), format!("{}\n# cargo\n", CACHE_SIGNATURE)).unwrap();
    std::fs::write(dir.join("debug/deps/libx.rlib"), vec![7u8; 10_000]).unwrap();
    age_tree(dir, 3 * 86400);
}

fn cache_row<'a>(v: &'a Value, p: &Path) -> Option<&'a Value> {
    v["caches"].as_array().unwrap().iter().find(|r| r["path"] == p.to_string_lossy().as_ref())
}

fn cache_reason(v: &Value, p: &Path) -> String {
    let r = cache_row(v, p).unwrap_or_else(|| panic!("no cache row for {}: {v}", p.display()));
    match r["verdict"].as_str().unwrap() {
        "remove-cache" => "remove".into(),
        _ => {
            assert!(r["commands"].as_array().unwrap().is_empty());
            r["reason"].as_str().unwrap().into()
        }
    }
}

/// specs/135 AC-A10-14 (erratum E1): a stale target cache is `remove-cache` with its line, whose delete part removes exactly that
/// directory, an apostrophe in its name included.
#[test]
fn stale_cache_is_listed() {
    let fx = Fx::new();
    let c = fx.user_home.join(".cache");
    let (a, quoted, sibling) = (c.join("delphi-target-a"), c.join("delphi-target-o'k"), c.join("delphi-target-o"));
    for d in [&a, &quoted, &sibling] {
        tagged(d);
    }
    let v = fx.report(&FakeSys::new(&fx));
    for d in [&a, &quoted, &sibling] {
        assert_eq!(cache_reason(&v, d), "remove");
    }
    assert!(cache_row(&v, &a).unwrap()["bytes"].as_u64().unwrap() >= 10_000);
    let line = cache_row(&v, &quoted).unwrap()["commands"][0].as_str().unwrap().to_string();
    assert_eq!(line, format!("delphi forge clean --check-cache '{0}' && rm -rf -- '{0}'", quoted.display().to_string().replace('\'', "'\\''")));
    assert_eq!(super::check_cache(&fx.req(false), &quoted, &FakeSys::new(&fx)).code, 0);
    let o = Command::new("sh").arg("-c").arg(line.split(" && ").nth(1).unwrap()).output().unwrap();
    assert!(o.status.success());
    assert!(!quoted.exists() && sibling.exists() && a.exists(), "only that directory went");
}

/// specs/135 AC-A10-14 (erratum E1): each keep-cache reason.
#[test]
fn each_keep_cache_reason() {
    let mut fx = Fx::new();
    let c = fx.user_home.join(".cache");
    let d = |n: &str| c.join(format!("delphi-target-{}", n));
    for n in ["recent", "used", "slot", "notag", "tagfifo", "taglink", "moved", "removed", "mounted"] {
        tagged(&d(n));
    }
    // Modified ten minutes ago.
    set_mtime(&d("recent").join("debug/deps/libx.rlib"), 600);
    // A file moved in, and a file removed, a minute ago: the directory's own mtime shows it.
    std::fs::write(fx.root.join("in.txt"), "x").unwrap();
    set_mtime(&fx.root.join("in.txt"), 9 * 86400);
    std::fs::rename(fx.root.join("in.txt"), d("moved").join("debug/in.txt")).unwrap();
    std::fs::remove_file(d("removed").join("debug/deps/libx.rlib")).unwrap();
    // No tag, a FIFO tag, a symlinked tag.
    std::fs::remove_file(d("notag").join("CACHEDIR.TAG")).unwrap();
    std::fs::remove_file(d("tagfifo").join("CACHEDIR.TAG")).unwrap();
    let fifo = std::ffi::CString::new(d("tagfifo").join("CACHEDIR.TAG").display().to_string()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    std::fs::write(fx.root.join("realtag"), format!("{}\n", CACHE_SIGNATURE)).unwrap();
    std::fs::remove_file(d("taglink").join("CACHEDIR.TAG")).unwrap();
    std::os::unix::fs::symlink(fx.root.join("realtag"), d("taglink").join("CACHEDIR.TAG")).unwrap();
    for n in ["notag", "tagfifo", "taglink"] {
        age_tree(&d(n), 3 * 86400);
    }
    // A symlink that matches the glob; a cache reached through a symlinked ancestor.
    let real = fx.root.join("elsewhere/delphi-target-real");
    tagged(&real);
    std::os::unix::fs::symlink(&real, d("link")).unwrap();
    std::os::unix::fs::symlink(fx.root.join("elsewhere"), fx.user_home.join("viadir")).unwrap();
    fx.cfg.cache_globs = vec!["~/.cache/delphi-target-*".into(), "~/viadir/delphi-target-*".into()];
    // A live slot naming one; a process inside another; a mount below a third.
    std::fs::write(fx.machine.join("heavy.json"), json!({"version": 1, "entries": [{"id": "h_00000002", "what": format!("cargo build into {}", d("slot").display()), "by": "o", "pid": 5151, "pid_start": 3, "started": "2026-12-19T00:00:00Z", "expect_min": 30, "until": "2099-01-01T00:00:00Z"}]}).to_string()).unwrap();
    let mut sys = FakeSys::new(&fx);
    sys.alive = vec![5151];
    *sys.procs.borrow_mut() = Ok(vec![proc_at(6161, "rustc", &d("used").join("debug"))]);
    sys.mounts = vec![PathBuf::from("/"), d("mounted").join("debug")];
    let v = fx.report(&sys);
    for (n, want) in [("recent", "modified 10 min ago"), ("used", "in use (6161 rustc)"), ("slot", "live slot"), ("notag", "no cache tag"), ("tagfifo", "no cache tag"), ("taglink", "no cache tag"), ("moved", "modified 0 min ago"), ("removed", "modified 0 min ago"), ("mounted", "mount at or below root"), ("link", "not a plain directory")] {
        assert_eq!(cache_reason(&v, &d(n)), want, "{n}");
    }
    assert_eq!(cache_reason(&v, &fx.user_home.join("viadir/delphi-target-real")), "not a plain directory");
    // A process or descriptor table that cannot be read keeps a stale, tagged cache (red-team P1-1).
    let stale = c.join("delphi-target-stale");
    tagged(&stale);
    *sys.procs.borrow_mut() = Err("open files of process 9 x".into());
    assert_eq!(cache_reason(&fx.report(&sys), &stale), "unreadable");
    assert_eq!(super::check_cache(&fx.req(false), &stale, &sys).code, 1);
}

/// specs/135 AC-A10-14 (erratum E1): a directory outside the globs is never listed.
#[test]
fn outside_globs_never_listed() {
    let fx = Fx::new();
    let c = fx.user_home.join(".cache");
    tagged(&c.join("other-target"));
    tagged(&c.join("delphi-target-in"));
    tagged(&fx.user_home.join("delphi-target-top"));
    let v = fx.report(&FakeSys::new(&fx));
    let listed: Vec<&str> = v["caches"].as_array().unwrap().iter().map(|r| r["path"].as_str().unwrap()).collect();
    assert_eq!(listed, vec![c.join("delphi-target-in").display().to_string()]);
}

/// specs/135 AC-A10-14 (erratum E1): `--check-cache` exits 1 after a file inside is touched, for a path outside the globs, and
/// after its glob is removed from the configuration.
#[test]
fn check_cache_rechecks() {
    let mut fx = Fx::new();
    let c = fx.user_home.join(".cache");
    let (a, b, out) = (c.join("delphi-target-a"), c.join("delphi-x-target"), c.join("zzz"));
    for d in [&a, &b, &out] {
        tagged(d);
    }
    let sys = FakeSys::new(&fx);
    let code = |fx: &Fx, p: &Path| super::check_cache(&fx.req(false), p, &sys).code;
    assert_eq!((code(&fx, &a), code(&fx, &b)), (0, 0));
    assert_eq!(code(&fx, &out), 1, "outside the globs");
    std::fs::write(a.join("debug/new"), "x").unwrap();
    assert_eq!(code(&fx, &a), 1, "touched");
    fx.cfg.cache_globs = vec!["~/.cache/delphi-target-*".into()];
    assert_eq!(code(&fx, &b), 1, "its glob was removed");
}

#[test]
fn github_urls_are_recognised() {
    for (u, want) in [
        ("https://github.com/o/n.git", Some("github.com/o/n")),
        ("ssh://git@github.com/o/n.git", Some("github.com/o/n")),
        ("git@github.com:o/n", Some("github.com/o/n")),
        ("ssh://git@github.com:22/o/n", Some("github.com/o/n")),
        ("https://gitlab.com/o/n.git", None),
        ("/srv/repos/n.git", None),
        ("https://github.com/o", None),
        ("https://github.com/o/n;rm.git", None),
    ] {
        assert_eq!(github_of(u).as_deref(), want, "{u}");
    }
}

#[test]
fn names_match_like_a_shell() {
    assert!(name_matches(b"delphi-*-target", b"delphi-x-target"));
    assert!(name_matches(b"delphi-target-*", b"delphi-target-"));
    assert!(!name_matches(b"delphi-target-*", b"delphi-targe"));
    assert!(!name_matches(b"*", b".hidden"));
    assert!(name_matches(b"a?c", b"abc") && !name_matches(b"a?c", b"ac"));
}
