//! Spec 074-A1 (b), S7 part 3: the checked-in `release-payload.list` names exactly the tracked files of each plugin tree the release
//! ships, so the build's expected payload is what the release ships and nothing else (an untracked `.DS_Store` or an editor's
//! backup cannot enter it, and a tracked file cannot be left out). `build.rs` starts no process, so this check lives here, where CI
//! runs it on every pull request. Only a genuine source archive (no `.git` at the repository root) skips it, and never
//! when `CI` is set; inside a checkout any git failure fails it. The build still hashes only the list.

#[path = "../build_payload.rs"]
mod build_payload;

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// `git` in the repository, with no inherited repository override.
fn git(args: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("git").arg("-C").arg(repo()).args(args).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE").output()
}

/// A genuine source archive: no `.git` (a folder, or a linked work tree's file) at the repository root itself. A `.git` above it
/// (an archive unpacked inside another repository) does not make it a checkout of this one.
fn source_archive() -> bool {
    repo().join(".git").symlink_metadata().is_err()
}

#[test]
fn the_payload_list_is_exactly_the_tracked_files_of_each_shipped_tree() {
    if source_archive() {
        // in CI the checkout is always there: a missing `.git` is a broken checkout, never a skip
        assert!(std::env::var_os("CI").is_none(), "CI is set but {} has no `.git`: the membership check cannot run", repo().display());
        eprintln!("a source archive (no `.git` at the repository root); skipped (the build hashes only the list)");
        return;
    }
    // inside a checkout every git failure is a failure, never a skip
    let out = git(&["rev-parse", "--show-toplevel"]).expect("git rev-parse");
    assert!(out.status.success(), "git rev-parse --show-toplevel: {}", String::from_utf8_lossy(&out.stderr));
    let top = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim_end()).canonicalize().expect("the work tree's top level");
    assert_eq!(top, repo(), "the repository root is not the top level of its git work tree");
    let list = build_payload::parse(&std::fs::read_to_string(repo().join(build_payload::LIST)).unwrap()).unwrap();
    for (tree, dir) in build_payload::TREES {
        let out = git(&["ls-files", "-z", "--", dir]).expect("git ls-files");
        assert!(out.status.success(), "git ls-files {dir}: {}", String::from_utf8_lossy(&out.stderr));
        let tracked: Vec<String> = out.stdout.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8(s.to_vec()).unwrap()).collect();
        assert!(!tracked.is_empty(), "{dir} has no tracked file");
        build_payload::membership(&list, tree, &tracked).unwrap_or_else(|e| panic!("{e}"));
    }
}
