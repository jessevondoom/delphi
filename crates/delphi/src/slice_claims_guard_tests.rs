//! Spec 107 AC-107A2-3 to AC-107A2-5 (§10.3, amending spec 135 §4.2): a claim is refused in a checkout with uncommitted tracked
//! changes, on the default branch, or in the worktree of another spec's live claim; only a verified renewal is exempt. The
//! repositories are real (git runs), cloned from a local bare remote; nothing is pushed anywhere else.

use super::*;
use crate::claim_refs::{self, Remote};
use std::process::Command as Cmd;

const T0: i64 = 1_800_000_000;

fn g(dir: &Path, args: &[&str]) -> String {
    let o = Cmd::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t.invalid", "-c", "commit.gpgSign=false", "-c", "core.hooksPath=/dev/null"]).args(args).output().unwrap();
    assert!(o.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

struct World {
    _t: tempfile::TempDir,
    /// A clone, on `main` (the default branch: the clone set `origin/HEAD`).
    clone: PathBuf,
    /// Two worktrees of the clone, on slice branches from `origin/main`.
    wt: PathBuf,
    wt2: PathBuf,
    home: PathBuf,
}

fn world() -> World {
    let t = tempfile::tempdir().unwrap();
    let root = fs_canon(t.path());
    g(&root, &["init", "-q", "--bare", "-b", "main", "remote.git"]);
    g(&root, &["init", "-q", "-b", "main", "seed"]);
    let seed = root.join("seed");
    std::fs::create_dir_all(seed.join("specs")).unwrap();
    std::fs::write(seed.join("specs/135-the-forge.md"), "---\nid: x\nstatus: approved\n---\n# 135\n").unwrap();
    std::fs::write(seed.join("specs/136-another.md"), "---\nid: y\nstatus: approved\n---\n# 136\n").unwrap();
    std::fs::write(seed.join("code.txt"), "one\n").unwrap();
    g(&seed, &["add", "-A"]);
    g(&seed, &["commit", "-q", "-m", "init"]);
    g(&seed, &["push", "-q", root.join("remote.git").to_str().unwrap(), "main"]);
    g(&root, &["clone", "-q", root.join("remote.git").to_str().unwrap(), "clone"]);
    let clone = root.join("clone");
    g(&clone, &["worktree", "add", "-q", "-b", "slice-a", root.join("wt").to_str().unwrap(), "origin/main"]);
    g(&clone, &["worktree", "add", "-q", "-b", "slice-b", root.join("wt2").to_str().unwrap(), "origin/main"]);
    World { clone, wt: root.join("wt"), wt2: root.join("wt2"), home: root.join("home"), _t: t }
}

fn fs_canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap()
}

fn req<'a>(repo: &'a Path, home: &'a Path, spec: &'a str, slice: &'a str, by: Option<&'a str>, take: bool, now: i64) -> ClaimReq<'a> {
    ClaimReq { repo, home, spec, slice, by, ttl_secs: 3600, take, now }
}

fn claims(home: &Path) -> Vec<Claim> {
    load(home).unwrap().claims
}

fn dirty(dir: &Path) {
    std::fs::write(dir.join("code.txt"), "two\n").unwrap();
}

fn remote_has(repo: &Path, path: &str) -> bool {
    Remote::of(repo).unwrap().fetch(false).unwrap().into_iter().any(|s| s.path == path)
}

#[test]
fn the_checkout_reader_names_tracked_changes_only_and_the_default_branch() {
    let w = world();
    std::fs::write(w.wt.join("untracked.txt"), "x").unwrap();
    assert_eq!(claim_refs::read_checkout(&w.wt), claim_refs::Checkout::Read { changed: vec![], default_branch: Some("main".into()) });
    dirty(&w.wt);
    let c = claim_refs::read_checkout(&w.wt);
    assert_eq!(c, claim_refs::Checkout::Read { changed: vec!["code.txt".into()], default_branch: Some("main".into()) });
    assert!(c.on_default(Some("main")) && !c.on_default(Some("slice-a")) && !c.on_default(None));
    let none = claim_refs::Checkout::Read { changed: vec![], default_branch: None };
    assert!(none.on_default(Some("main")) && none.on_default(Some("master")) && !none.on_default(Some("slice-a")));
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join(".git")).unwrap();
    assert_eq!(claim_refs::read_checkout(t.path()), claim_refs::Checkout::NotGit, "a checkout made of files only is not read");
}

/// AC-107A2-3.
#[test]
fn ac3_a_first_claim_is_refused_when_dirty_on_main_or_in_another_specs_worktree() {
    let w = world();
    // A modified tracked file: exit 1, named, nothing recorded.
    dirty(&w.wt);
    let o = claim(&req(&w.wt, &w.home, "135", "F0", None, false, T0));
    assert_eq!(o.code, 1, "{}", o.out);
    assert!(o.err.contains("uncommitted changes") && o.err.contains("  code.txt\n") && o.err.contains("in your own worktree"), "{}", o.err);
    assert!(!w.home.join("forge/claims.json").exists() || claims(&w.home).is_empty());
    // At most ten paths are named.
    for i in 0..12 {
        std::fs::write(w.wt2.join(format!("f{:02}.txt", i)), "a").unwrap();
    }
    g(&w.wt2, &["add", "-A"]);
    let o = claim(&req(&w.wt2, &w.home, "135", "F0", None, false, T0));
    assert_eq!(o.code, 1);
    assert_eq!(o.err.lines().filter(|l| l.starts_with("  f")).count(), 10, "{}", o.err);
    assert!(o.err.contains("  and 2 more\n"), "{}", o.err);
    // The default branch.
    let o = claim(&req(&w.clone, &w.home, "135", "F0", None, false, T0));
    assert_eq!(o.code, 1, "{}", o.out);
    assert!(o.err.contains("on main, the repository's default branch"), "{}", o.err);
    assert!(!w.home.join("forge/claims.json").exists() || claims(&w.home).is_empty());
    // Another spec's live claim in this worktree.
    g(&w.wt, &["checkout", "-q", "--", "code.txt"]);
    assert_eq!(claim(&req(&w.wt, &w.home, "135", "F0", None, false, T0)).code, 0);
    let o = claim(&req(&w.wt, &w.home, "136", "G0", None, false, T0 + 60));
    assert_eq!(o.code, 1, "{}", o.out);
    assert!(o.err.contains("live claim for another spec: 135 F0 by slice-a"), "{}", o.err);
    assert_eq!(claims(&w.home).len(), 1);
    // Once it has expired, the worktree may start another spec.
    assert_eq!(claim(&req(&w.wt, &w.home, "136", "G0", None, false, T0 + 3601)).code, 0);
}

/// AC-107A2-4.
#[test]
fn ac4_renewals_and_same_spec_bundles_claim_as_before() {
    let w = world();
    // A clean worktree on a slice branch claims; two same-spec claims while clean both succeed.
    assert_eq!(claim(&req(&w.wt, &w.home, "135", "F0", None, false, T0)).code, 0);
    let o = claim(&req(&w.wt, &w.home, "135", "F1", None, false, T0 + 10));
    assert_eq!(o.code, 0, "{}", o.err);
    // The same holder renews from a dirty checkout.
    dirty(&w.wt);
    let o = claim(&req(&w.wt, &w.home, "135", "F0", None, false, T0 + 20));
    assert_eq!(o.code, 0, "{}", o.err);
    assert!(o.out.contains("(renewed)"), "{}", o.out);
    // A new same-spec slice after a tracked edit is refused, with the bundle hint.
    let o = claim(&req(&w.wt, &w.home, "135", "F2", None, false, T0 + 30));
    assert_eq!(o.code, 1, "{}", o.out);
    assert!(o.err.contains("claims all its planned slices while the checkout is clean, or commits the current slice"), "{}", o.err);
    assert_eq!(claims(&w.home).len(), 2);
    // Committed, the next slice of the same spec claims in the same worktree.
    g(&w.wt, &["commit", "-q", "-am", "slice F0"]);
    assert_eq!(claim(&req(&w.wt, &w.home, "135", "F2", None, false, T0 + 40)).code, 0);
    assert_eq!(claims(&w.home).len(), 3);
}

/// AC-107A2-5.
#[test]
fn ac5_take_local_and_remote_claims_are_refused_when_dirty_and_a_renewal_must_match() {
    let w = world();
    // A live claim by another holder, from the other worktree.
    assert_eq!(claim_refs::claim(&req(&w.wt2, &w.home, "135", "F0", None, false, T0), true).code, 0);
    dirty(&w.wt);
    // --take.
    let o = claim_refs::claim(&req(&w.wt, &w.home, "135", "F0", None, true, T0 + 10), true);
    assert_eq!(o.code, 1, "{}", o.out);
    assert!(o.err.contains("uncommitted changes"), "{}", o.err);
    assert_eq!(claims(&w.home).iter().map(|c| c.by.as_str()).collect::<Vec<_>>(), ["slice-b"], "the claim is untouched");
    // --local.
    let o = claim_refs::claim(&req(&w.wt, &w.home, "135", "F1", None, false, T0 + 20), true);
    assert_eq!(o.code, 1, "{}", o.out);
    // On the remote.
    let o = claim_refs::claim(&req(&w.wt, &w.home, "135", "F1", None, false, T0 + 30), false);
    assert_eq!(o.code, 1, "{}", o.out);
    assert!(!remote_has(&w.wt, "135/F1"), "nothing is pushed");
    assert_eq!(claims(&w.home).len(), 1);
    // A renewal is exempt only when the holder, the claim and the worktree all match: the same holder named with --by from
    // another (dirty) worktree is refused, and so is a holder whose own claim has expired.
    let o = claim(&req(&w.wt, &w.home, "135", "F0", Some("slice-b"), false, T0 + 40));
    assert_eq!(o.code, 1, "{}", o.out);
    dirty(&w.wt2);
    let o = claim(&req(&w.wt2, &w.home, "135", "F0", None, false, T0 + 3601));
    assert_eq!(o.code, 1, "an expired claim is not renewed from a dirty checkout: {}", o.out);
    let o = claim(&req(&w.wt2, &w.home, "135", "F0", None, false, T0 + 50));
    assert_eq!(o.code, 0, "the live claim renews: {}", o.err);
    assert!(o.out.contains("(renewed)"));
}

/// A git that fails for any reason other than "not a git repository" refuses the claim (fail closed), and records nothing.
#[test]
fn a_checkout_git_cannot_read_refuses_the_claim() {
    let w = world();
    let gitdir = g(&w.wt, &["rev-parse", "--absolute-git-dir"]);
    std::fs::write(Path::new(gitdir.trim()).join("index"), "not an index").unwrap();
    assert!(matches!(claim_refs::read_checkout(&w.wt), claim_refs::Checkout::Unread(_)), "{:?}", claim_refs::read_checkout(&w.wt));
    let o = claim(&req(&w.wt, &w.home, "135", "F0", None, false, T0));
    assert_eq!(o.code, 1, "{}", o.out);
    assert!(o.err.contains("cannot read this checkout's git state: "), "{}", o.err);
    assert!(!w.home.join("forge/claims.json").exists() || claims(&w.home).is_empty());
}
