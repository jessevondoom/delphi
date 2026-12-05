//! `delphi forge sync` (spec 135 §15.7 AC-62 to AC-64) against real git repositories with a local bare remote, as
//! `merge/refresh_tests.rs` does. Git runs for real through the finisher's runner; `gh` answers from a script. No network.

use super::*;
use crate::finisher_gates::{Ran, SystemRunner};
use crate::spec_compile::{self, GROUPS_FILE, TREE_DIR};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_SYSTEM", "/dev/null").output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn try_git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git").arg("-C").arg(dir).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap().status.success()
}

/// Real git through the finisher's runner (with a clean global config), `gh pr view` from a script; every call recorded.
struct Real {
    gh_view: Option<String>,
    ran: Vec<String>,
}

impl Runner for Real {
    fn run(&mut self, repo: &Path, cmd: &GateCmd) -> Ran {
        self.ran.push(format!("{} {}", cmd.program.display(), cmd.args.join(" ")));
        if cmd.program == Path::new("gh") {
            return match &self.gh_view {
                Some(v) => Ran { started: true, ok: true, output: v.clone() },
                None => Ran { started: true, ok: false, output: "gh: no answer scripted".into() },
            };
        }
        let mut c = cmd.clone();
        c.env.push(("GIT_CONFIG_GLOBAL", "/dev/null"));
        SystemRunner.run(repo, &c)
    }
}

fn spec_text(stem: &str) -> String {
    format!("---\nid: spec-{stem}\ntitle: \"{stem}: a spec\"\nstatus: approved\n---\n\n# Spec {stem}\n\n## 1. Scope and objectives\n\nWhat {stem} does.\n")
}

const GROUPS_HEAD: &str = "[[group]]\nid = \"a\"\ntitle = \"A\"\norder = 1\n\n[[group]]\nid = \"b\"\ntitle = \"B\"\norder = 2\n\n[specs]\n";
const CLI: &str = "docs/reference/cli.md";

struct Fx {
    _t: tempfile::TempDir,
    origin: PathBuf,
    work: PathBuf,
    home: tempfile::TempDir,
}

fn compile(dir: &Path) {
    let groups = spec_compile::parse_groups(&std::fs::read_to_string(dir.join(GROUPS_FILE)).unwrap()).unwrap();
    let out = spec_compile::build(&spec_compile::read_sources(dir).unwrap(), &groups).unwrap();
    spec_compile::write_all(dir, &out).unwrap();
}

fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", msg]);
}

fn write(dir: &Path, p: &str, text: &str) {
    let f = dir.join(p);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, text).unwrap();
}

fn read(dir: &Path, p: &str) -> String {
    std::fs::read_to_string(dir.join(p)).unwrap_or_default()
}

fn slice(spec: &str, s: &str) -> String {
    format!("{}/{spec}/{s}.md", crate::tracker::DIR)
}

/// A bare origin and a clone: four specs in two groups, compiled, a reference page, two tracker files, a README; `main` pushed.
fn fixture() -> Fx {
    let t = tempfile::tempdir().unwrap();
    let (origin, work) = (t.path().join("origin.git"), t.path().join("work"));
    std::fs::create_dir_all(&origin).unwrap();
    git(&origin, &["init", "-q", "--bare", "-b", "main"]);
    git(t.path(), &["clone", "-q", origin.to_str().unwrap(), work.to_str().unwrap()]);
    for (k, v) in [("user.name", "t"), ("user.email", "t@t"), ("commit.gpgsign", "false")] {
        git(&work, &["config", k, v]);
    }
    let mut groups = GROUPS_HEAD.to_string();
    for (stem, g) in [("001-a1", "a"), ("003-a3", "a"), ("007-b7", "b"), ("009-b9", "b")] {
        write(&work, &format!("specs/{stem}.md"), &spec_text(stem));
        groups.push_str(&format!("\"{stem}\" = \"{g}\"\n"));
    }
    write(&work, GROUPS_FILE, &groups);
    write(&work, CLI, "# old reference\n");
    write(&work, &slice("009", "S1"), "---\nstate: not-built\ndate: 2026-12-01\n---\n");
    write(&work, &slice("007", "S2"), "---\nstate: not-built\ndate: 2026-12-01\n---\n");
    write(&work, "README.md", "readme\n");
    compile(&work);
    commit(&work, "base");
    git(&work, &["push", "-q", "origin", "HEAD:main"]);
    Fx { _t: t, origin, work, home: tempfile::tempdir().unwrap() }
}

fn add_spec(dir: &Path, stem: &str, group: &str) {
    write(dir, &format!("specs/{stem}.md"), &spec_text(stem));
    let text = read(dir, GROUPS_FILE) + &format!("\"{stem}\" = \"{group}\"\n");
    write(dir, GROUPS_FILE, &text);
    compile(dir);
}

/// Branch `pr` with `on_pr` and push it, then advance main with `on_main` and push; `pr` is checked out at the end.
fn diverge(f: &Fx, on_pr: impl FnOnce(&Path), on_main: impl FnOnce(&Path)) -> String {
    git(&f.work, &["switch", "-q", "-c", "pr"]);
    on_pr(&f.work);
    commit(&f.work, "the slice\n\nImplements-Spec: specs/009-b9.md");
    git(&f.work, &["push", "-q", "origin", "pr"]);
    let head = git(&f.work, &["rev-parse", "HEAD"]);
    git(&f.work, &["switch", "-q", "main"]);
    on_main(&f.work);
    commit(&f.work, "another pull request merged");
    git(&f.work, &["push", "-q", "origin", "main"]);
    git(&f.work, &["switch", "-q", "pr"]);
    head
}

fn run(f: &Fx, pr: Option<&str>, mode: Mode, push: bool, gh: Option<&str>) -> (Res, Vec<String>) {
    let mut r = Real { gh_view: gh.map(String::from), ran: Vec::new() };
    let req = Req { repo: &f.work, home: f.home.path(), pr, mode, push, now: 1_800_000_000 };
    let res = sync(&req, &mut r);
    (res, r.ran)
}

fn no_force_or_rebase(ran: &[String]) {
    assert!(!ran.iter().any(|a| a.contains("--force") || a.contains(" rebase") || a.contains("push -f") || a.contains("+HEAD")), "{ran:?}");
    assert!(ran.iter().filter(|a| a.starts_with("git ")).all(|a| a.starts_with("git -c core.hooksPath=/dev/null")), "hooks off on every git call: {ran:?}");
}

fn merging(f: &Fx) -> bool {
    try_git(&f.work, &["rev-parse", "-q", "--verify", "MERGE_HEAD"])
}

#[test]
fn ac62_generated_files_and_the_branchs_own_tracker_file_settle_by_rule_and_nothing_is_pushed_without_push() {
    let f = fixture();
    let head = diverge(
        &f,
        |d| {
            add_spec(d, "010-b10", "b");
            write(d, CLI, "# the branch's reference\n");
            write(d, &slice("009", "S1"), "---\nstate: built\ndate: 2026-12-03\n---\nthe branch built it\n");
        },
        |d| {
            add_spec(d, "011-b11", "b");
            write(d, CLI, "# main's reference\n");
            write(d, &slice("009", "S1"), "---\nstate: approved\ndate: 2026-12-02\n---\n");
        },
    );
    let (res, ran) = run(&f, None, Mode::Start, false, None);
    assert_eq!(res.code, 0, "{}{:?}", res.text(), res.error);
    let settled: Vec<(&str, &str)> = res.settled.iter().map(|(p, r)| (p.as_str(), *r)).collect();
    assert!(settled.contains(&(GROUPS_FILE, UNION)), "{settled:?}");
    assert!(settled.contains(&(CLI, MAIN_REGEN)), "{settled:?}");
    // Spec 094 §21.3: with no committed index, two specs added to one group no longer conflict under `TREE_DIR`.
    assert!(!settled.iter().any(|(p, _)| p.starts_with(TREE_DIR)), "{settled:?}");
    let own = slice("009", "S1");
    assert!(settled.contains(&(own.as_str(), OWN_TRACKER)), "{settled:?}");
    // The results: both groups lines (main's first), the reference this binary generates, the branch's tracker text, a current compile.
    let groups = read(&f.work, GROUPS_FILE);
    assert!(groups.find("\"011-b11\"").unwrap() < groups.find("\"010-b10\"").unwrap(), "{groups}");
    assert_eq!(read(&f.work, CLI), crate::docs_cmd::cli_markdown());
    assert!(read(&f.work, &own).contains("the branch built it"));
    assert!(spec_compile::compile_in(&f.work, true).is_ok());
    // One merge commit, first parent the old head, second origin/main; nothing pushed; nothing left in progress.
    assert!(res.committed && !res.pushed);
    assert_eq!(git(&f.work, &["rev-parse", "HEAD^1"]), head);
    assert_eq!(git(&f.work, &["rev-parse", "HEAD^2"]), git(&f.origin, &["rev-parse", "refs/heads/main"]));
    assert_eq!(git(&f.work, &["log", "-1", "--format=%s"]), "Merge origin/main into pr (delphi forge sync)");
    assert!(git(&f.work, &["log", "-1", "--format=%b"]).contains(&format!("{CLI}: {MAIN_REGEN}")));
    assert_eq!(git(&f.origin, &["rev-parse", "refs/heads/pr"]), head, "nothing pushed without --push");
    assert!(!merging(&f) && git(&f.work, &["status", "--porcelain", "--untracked-files=no"]).is_empty());
    assert_eq!(res.next.unwrap().run.as_deref(), Some("git push"));
    no_force_or_rebase(&ran);
    assert!(!ran.iter().any(|a| a.contains(" push")));
}

#[test]
fn ac62_with_push_a_plain_push_lands_and_a_moved_remote_branch_rejects_it() {
    let f = fixture();
    diverge(&f, |d| write(d, "a.txt", "a\n"), |d| write(d, "b.txt", "b\n"));
    let (res, ran) = run(&f, Some("7"), Mode::Start, true, Some(r#"{"headRefName":"pr","baseRefName":"main"}"#));
    assert_eq!(res.code, 0, "{:?}", res.error);
    assert!(res.pushed);
    assert_eq!(git(&f.origin, &["rev-parse", "refs/heads/pr"]), git(&f.work, &["rev-parse", "HEAD"]));
    assert_eq!(res.next.as_ref().unwrap().run.as_deref(), Some("delphi forge preflight 7"));
    assert!(ran.iter().any(|a| a == "git -c core.hooksPath=/dev/null push -q origin HEAD:refs/heads/pr"), "{ran:?}");
    no_force_or_rebase(&ran);

    // Main moves again, and someone moves the remote branch meanwhile: the plain push is rejected, nothing is overwritten.
    git(&f.work, &["switch", "-q", "main"]);
    write(&f.work, "c.txt", "c\n");
    commit(&f.work, "more on main");
    git(&f.work, &["push", "-q", "origin", "main"]);
    // Another session pushes a commit to `pr` that this checkout does not have.
    git(&f.work, &["switch", "-q", "-c", "side", "pr"]);
    write(&f.work, "d.txt", "d\n");
    commit(&f.work, "pushed by someone else");
    git(&f.work, &["push", "-q", "origin", "side:refs/heads/pr"]);
    let theirs = git(&f.work, &["rev-parse", "HEAD"]);
    git(&f.work, &["switch", "-q", "pr"]);
    let (res, _) = run(&f, None, Mode::Start, true, None);
    assert_eq!(res.code, 1, "{:?}", res.error);
    assert!(res.committed && !res.pushed);
    assert!(res.error.unwrap().contains("rejected"));
    assert_eq!(git(&f.origin, &["rev-parse", "refs/heads/pr"]), theirs, "the remote branch is as the other push left it");
}

#[test]
fn ac63_a_code_conflict_stays_in_progress_with_the_settled_files_staged_and_continue_commits_once_resolved() {
    let f = fixture();
    diverge(
        &f,
        |d| {
            write(d, "README.md", "the branch's readme\n");
            write(d, CLI, "# the branch's reference\n");
        },
        |d| {
            write(d, "README.md", "main's readme\n");
            write(d, CLI, "# main's reference\n");
        },
    );
    let (res, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(res.code, 1);
    assert_eq!(res.conflicts.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), vec!["README.md"]);
    assert!(res.conflicts[0].1.contains("the slice") && res.conflicts[0].2.contains("another pull request merged"), "{:?}", res.conflicts);
    let n = res.next.clone().unwrap();
    assert_eq!(n.run.as_deref(), Some("delphi forge sync --continue"));
    assert!(n.say.contains("git-merge-and-conflict-resolution"));
    assert!(merging(&f));
    let staged = git(&f.work, &["diff", "--cached", "--name-only"]);
    assert!(staged.contains(CLI), "the settled file is staged: {staged}");
    // A second start is refused while it is in progress.
    assert_eq!(run(&f, None, Mode::Start, false, None).0.code, 1);
    // --continue refuses while markers remain.
    let (c, _) = run(&f, None, Mode::Continue, false, None);
    assert_eq!(c.code, 1);
    assert!(c.error.unwrap().contains("conflict markers remain in: README.md"));
    assert!(merging(&f));
    // Resolved: it commits, and the resolution's change is said, not refused.
    write(&f.work, "README.md", "the branch's readme, merged with main's\n");
    let (c, _) = run(&f, None, Mode::Continue, false, None);
    assert_eq!(c.code, 0, "{:?}", c.error);
    assert!(c.committed && !merging(&f));
    assert_eq!(read(&f.work, CLI), crate::docs_cmd::cli_markdown());
    assert!(c.notes.iter().any(|n| n.contains("README.md")), "{:?}", c.notes);
    assert_eq!(git(&f.work, &["rev-list", "--count", "HEAD^2..HEAD^1"]), "1");
}

/// Seen live on #965, #969, #985 and #987: `origin/main` moved between the start and `--continue`, and `--continue` compared
/// the result against the new `origin/main`, so files only main had changed since were reported as the resolution's.
#[test]
fn ac63_continue_compares_against_the_parent_it_merged_not_a_main_that_moved_since() {
    let f = fixture();
    diverge(&f, |d| write(d, "README.md", "the branch's readme\n"), |d| write(d, "README.md", "main's readme\n"));
    let (res, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(res.code, 1, "{:?}", res.error);
    let merged = res.merged.clone();
    assert!(merging(&f));
    // Another pull request merges into main meanwhile, and this worktree fetches it.
    let other = f._t.path().join("other");
    git(f._t.path(), &["clone", "-q", f.origin.to_str().unwrap(), other.to_str().unwrap()]);
    for (k, v) in [("user.name", "t"), ("user.email", "t@t"), ("commit.gpgsign", "false")] {
        git(&other, &["config", k, v]);
    }
    write(&other, "NOTES.md", "only main changed this\n");
    commit(&other, "a later pull request merged");
    git(&other, &["push", "-q", "origin", "HEAD:main"]);
    git(&f.work, &["fetch", "-q", "origin"]);
    assert_ne!(git(&f.work, &["rev-parse", "origin/main"]), merged, "the fake main moved mid-sync");
    write(&f.work, "README.md", "the branch's readme, merged with main's\n");
    let (c, _) = run(&f, None, Mode::Continue, false, None);
    assert_eq!(c.code, 0, "{:?}", c.error);
    assert!(c.committed);
    assert!(!c.notes.iter().any(|n| n.contains("NOTES.md")), "a file only main changed is not the resolution's: {:?}", c.notes);
    assert!(c.notes.iter().any(|n| n.contains("README.md")), "the real resolution is still said: {:?}", c.notes);
    assert_eq!(git(&f.work, &["rev-parse", "HEAD^2"]), merged, "the merge commit's second parent is the commit sync fetched");
}

#[test]
fn ac63_abort_undoes_only_a_merge_sync_started() {
    let f = fixture();
    diverge(&f, |d| write(d, "README.md", "x\n"), |d| write(d, "README.md", "y\n"));
    let before = git(&f.work, &["rev-parse", "HEAD"]);
    // A merge the author started by hand: sync neither starts over it nor aborts it.
    assert!(!try_git(&f.work, &["merge", "-q", "--no-ff", "--no-commit", "origin/main"]));
    let (s, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(s.code, 1);
    assert!(s.error.unwrap().contains("did not start"));
    assert_eq!(run(&f, None, Mode::Abort, false, None).0.code, 1);
    assert!(merging(&f), "the author's merge is untouched");
    git(&f.work, &["merge", "--abort"]);
    // Sync's own: aborted, and the branch is as it was.
    assert_eq!(run(&f, None, Mode::Start, false, None).0.code, 1);
    let (a, ran) = run(&f, None, Mode::Abort, false, None);
    assert_eq!(a.code, 0, "{:?}", a.error);
    assert!(!merging(&f));
    assert_eq!(git(&f.work, &["rev-parse", "HEAD"]), before);
    assert!(ran.iter().any(|x| x.ends_with("merge --abort")));
}

#[test]
fn ac63_eleven_code_conflicts_or_a_gate_path_conflict_send_to_abort_for_the_operator() {
    let f = fixture();
    diverge(
        &f,
        |d| (0..11).for_each(|i| write(d, &format!("src/f{i}.rs"), "branch\n")),
        |d| (0..11).for_each(|i| write(d, &format!("src/f{i}.rs"), "main\n")),
    );
    let (res, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!((res.code, res.conflicts.len()), (1, 11));
    let n = res.next.unwrap();
    assert_eq!((n.run.as_deref(), n.who), (Some("delphi forge sync --abort"), "operator"));

    let f = fixture();
    diverge(&f, |d| write(d, "deny.toml", "branch\n"), |d| write(d, "deny.toml", "main\n"));
    let (res, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(res.code, 1);
    let n = res.next.unwrap();
    assert_eq!((n.run.as_deref(), n.who), (Some("delphi forge sync --abort"), "operator"));
    assert!(res.notes.iter().any(|x| x.contains("a gate path conflicts (deny.toml)")), "{:?}", res.notes);
}

#[test]
fn ac63_a_dirty_worktree_main_a_detached_head_and_another_branchs_pr_are_refused() {
    let f = fixture();
    diverge(&f, |d| write(d, "a.txt", "a\n"), |d| write(d, "b.txt", "b\n"));
    write(&f.work, "README.md", "uncommitted\n");
    let (r, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(r.code, 1);
    assert!(r.error.unwrap().contains("uncommitted changes: M README.md"));
    git(&f.work, &["checkout", "-q", "--", "README.md"]);
    let (r, _) = run(&f, Some("7"), Mode::Start, false, Some(r#"{"headRefName":"other","baseRefName":"main"}"#));
    assert_eq!(r.code, 1);
    assert!(r.error.unwrap().contains("never checks out another branch"));
    let (r, _) = run(&f, Some("x"), Mode::Start, false, None);
    assert_eq!(r.code, 2);
    git(&f.work, &["switch", "-q", "main"]);
    let (r, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(r.code, 1);
    assert!(r.error.unwrap().contains("base branch"));
    git(&f.work, &["switch", "-q", "--detach", "HEAD"]);
    let (r, ran) = run(&f, None, Mode::Start, false, None);
    assert_eq!(r.code, 1);
    assert!(r.error.unwrap().contains("detached head"));
    assert!(!ran.iter().any(|a| a.contains(" merge ")), "refused before any merge: {ran:?}");
}

#[test]
fn ac64_a_clean_merge_whose_compiled_views_are_stale_is_regenerated() {
    // Both sides add a spec in different groups: no conflict at all, and the compile still runs and must pass its check.
    let f = fixture();
    diverge(
        &f,
        |d| {
            write(d, "specs/002-a2.md", &spec_text("002-a2"));
            let g = read(d, GROUPS_FILE).replace("\"003-a3\" = \"a\"\n", "\"002-a2\" = \"a\"\n\"003-a3\" = \"a\"\n");
            write(d, GROUPS_FILE, &g);
            compile(d);
        },
        |d| add_spec(d, "010-b10", "b"),
    );
    let (res, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(res.code, 0, "{:?}", res.error);
    assert!(res.settled.is_empty(), "{:?}", res.settled);
    let index = spec_compile::view_in(&f.work, Some("index")).unwrap();
    assert!(index.contains("[002-a2]") && index.contains("[010-b10]"), "{index}");
    assert!(spec_compile::compile_in(&f.work, true).is_ok());
}

/// Spec 094 §21.7 AC-37c: a branch made while the index was committed edits it (its compile rewrote the index), and `main` has
/// since deleted it (S37a). The modify/delete conflict is settled by `TakeBase`: the file is removed, and the compile is current.
#[test]
fn ac37c_an_index_the_branch_edited_and_main_deleted_is_removed_and_the_compile_is_current() {
    let f = fixture();
    let index = format!("{TREE_DIR}/index.md");
    let old_index = |d: &Path| write(d, &index, &spec_compile::view_in(d, Some("index")).unwrap());
    old_index(&f.work);
    commit(&f.work, "main while the index was committed");
    git(&f.work, &["push", "-q", "origin", "HEAD:main"]);
    diverge(
        &f,
        |d| {
            add_spec(d, "010-b10", "b");
            old_index(d);
        },
        |d| {
            std::fs::remove_file(d.join(&index)).unwrap();
            add_spec(d, "002-a2", "a");
        },
    );
    let (res, ran) = run(&f, None, Mode::Start, false, None);
    assert_eq!(res.code, 0, "{}{:?}", res.text(), res.error);
    let settled: Vec<(&str, &str)> = res.settled.iter().map(|(p, r)| (p.as_str(), *r)).collect();
    assert!(settled.contains(&(index.as_str(), MAIN_REGEN)), "{settled:?}");
    assert!(!f.work.join(&index).exists(), "the settlement removes the index");
    assert!(spec_compile::compile_in(&f.work, true).is_ok());
    let printed = spec_compile::view_in(&f.work, Some("index")).unwrap();
    assert!(printed.contains("[002-a2]") && printed.contains("[010-b10]"), "{printed}");
    assert!(res.committed && !merging(&f) && git(&f.work, &["status", "--porcelain", "--untracked-files=no"]).is_empty());
    no_force_or_rebase(&ran);
}

#[test]
fn ac64_a_merge_that_changes_the_branchs_own_change_is_refused_by_the_widened_check() {
    // Main already made the branch's change, and the slice's tracker file of another slice was taken by main's side: the
    // branch's own change outside the generated files is no longer what it was, so nothing is committed.
    let f = fixture();
    diverge(&f, |d| write(d, "README.md", "readme\nthe same line\n"), |d| write(d, "README.md", "readme\nthe same line\n"));
    let before = git(&f.work, &["rev-parse", "HEAD"]);
    let (res, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(res.code, 1);
    assert!(res.error.unwrap().contains("README.md (no longer changed)"));
    assert!(!res.committed && !merging(&f));
    assert_eq!(git(&f.work, &["rev-parse", "HEAD"]), before);
}

#[test]
fn ac62_another_slices_tracker_file_takes_mains_side_and_is_said_when_a_claim_names_the_slice() {
    let f = fixture();
    // The branch's claim is 009 S1; it also changed 007 S2, which main changed too.
    let common = std::fs::canonicalize(f.work.join(".git")).unwrap();
    let claims = json!({"version": 1, "claims": [{"repo": common.display().to_string(), "spec": "009-b9", "slice": "S1", "by": "pr", "branch": "pr", "at": "2026-12-03T00:00:00Z", "expires": "2099-01-01T00:00:00Z"}]});
    write(f.home.path(), "forge/claims.json", &claims.to_string());
    diverge(
        &f,
        |d| {
            write(d, &slice("009", "S1"), "---\nstate: built\ndate: 2026-12-03\n---\nmine\n");
            write(d, &slice("007", "S2"), "---\nstate: built\ndate: 2026-12-03\n---\nnot mine\n");
        },
        |d| {
            write(d, &slice("009", "S1"), "---\nstate: approved\ndate: 2026-12-02\n---\n");
            write(d, &slice("007", "S2"), "---\nstate: merged\ndate: 2026-12-02\n---\n");
        },
    );
    let (res, _) = run(&f, None, Mode::Start, false, None);
    assert_eq!(res.code, 0, "{:?}", res.error);
    let (own, other) = (slice("009", "S1"), slice("007", "S2"));
    assert!(res.settled.contains(&(own.clone(), OWN_TRACKER)) && res.settled.contains(&(other.clone(), OTHER_TRACKER)), "{:?}", res.settled);
    assert!(read(&f.work, &own).contains("mine") && read(&f.work, &other).contains("state: merged"));
    assert!(res.notes.iter().any(|n| n.contains(&other) && n.contains("this branch changed it")));
}

#[test]
fn rules_strip_and_the_reference_guard() {
    let gates: Vec<String> = crate::merge::gates::DEFAULT_GATES.iter().map(|s| s.to_string()).collect();
    let own = vec![slice("135", "P2")];
    assert_eq!(rule_for(GROUPS_FILE, &own, &gates), Some(UNION));
    assert_eq!(rule_for(&format!("{TREE_DIR}/data/135-x.json"), &own, &gates), Some(MAIN_REGEN));
    assert_eq!(rule_for("docs/reference/delphi.1", &own, &gates), Some(MAIN_REGEN));
    assert_eq!(rule_for(".claude-plugin/marketplace.json", &own, &gates), Some(MAIN_REGEN));
    assert_eq!(rule_for(&slice("135", "P2"), &own, &gates), Some(OWN_TRACKER));
    assert_eq!(rule_for(&slice("135", "P1"), &own, &gates), Some(OTHER_TRACKER));
    for code in ["missions/2026-10-23-foundational-design/spec-tracker.md", "Cargo.lock", "specs/135-x.md", "crates/delphi/src/main.rs", "merge-gates.toml", ".github/workflows/ci.yml"] {
        assert_eq!(rule_for(code, &own, &gates), None, "{code}");
    }
    let d = "diff --git a/docs/reference/cli.md b/docs/reference/cli.md\n@@ -1 +1 @@\n-a\n+b\ndiff --git a/x.rs b/x.rs\n@@ -1 +1 @@\n-c\n+d\n";
    let s = strip(d, &generated);
    assert!(!s.contains("cli.md") && s.contains("x.rs") && s.contains("+d"));
    // A tree with none of the reference sources is any program's; one with a different copy is not this binary's.
    let t = tempfile::tempdir().unwrap();
    assert!(built_from(t.path()).is_ok());
    write(t.path(), "crates/delphi/src/main.rs", "fn main() {}\n");
    assert!(built_from(t.path()).unwrap_err().contains(&"crates/delphi/src/main.rs"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(built_from(&root).is_ok(), "this checkout is what this test binary was built from");
    assert!(has_markers("a\n<<<<<<< HEAD\nb\n=======\nc\n>>>>>>> origin/main\n") && !has_markers("Title\n=======\n"));
    // This module starts no process of its own.
    assert!(!include_str!("forge_sync.rs").contains(concat!("Command", "::new(")));
}

#[test]
fn the_json_carries_every_field_and_a_next() {
    let f = fixture();
    diverge(&f, |d| write(d, "a.txt", "a\n"), |d| write(d, "b.txt", "b\n"));
    let (res, _) = run(&f, None, Mode::Start, false, None);
    let j = res.json();
    for k in ["branch", "merged", "settled", "regenerated", "conflicts", "committed", "pushed", "next"] {
        assert!(j.get(k).is_some(), "{k} in {j}");
    }
    assert_eq!(j["next"]["who"], "builder");
    assert_eq!(j["merged"].as_str().unwrap().len(), 40);
}
