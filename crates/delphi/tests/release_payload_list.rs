//! Spec 074-A1 (b), S7 part 3: the checked-in `release-payload.list` names exactly the tracked files of each plugin tree the release
//! ships, so the build's expected payload is what the release ships and nothing else (an untracked `.DS_Store` or an editor's
//! backup cannot enter it, and a tracked file cannot be left out). `build.rs` starts no process, so this check lives here, where CI
//! runs it on every pull request. Outside a git checkout of this repository (a source tarball) it is skipped, and the build still
//! hashes only the list.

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

/// Whether the repository root is the top level of a git work tree; `false` (skip) without git or outside one.
fn in_checkout() -> bool {
    let Some(out) = git(&["rev-parse", "--show-toplevel"]).ok().filter(|o| o.status.success()) else { return false };
    let top = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim_end());
    top.canonicalize().ok().as_deref() == Some(repo().as_path())
}

#[test]
fn the_payload_list_is_exactly_the_tracked_files_of_each_shipped_tree() {
    if !in_checkout() {
        eprintln!("not a git checkout of this repository; skipped (the build hashes only the list)");
        return;
    }
    let list = build_payload::parse(&std::fs::read_to_string(repo().join(build_payload::LIST)).unwrap()).unwrap();
    for (tree, dir) in build_payload::TREES {
        // inside a checkout a failing `git ls-files` is a failure, never a skip
        let out = git(&["ls-files", "-z", "--", dir]).expect("git ls-files");
        assert!(out.status.success(), "git ls-files {dir}: {}", String::from_utf8_lossy(&out.stderr));
        let tracked: Vec<String> = out.stdout.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8(s.to_vec()).unwrap()).collect();
        assert!(!tracked.is_empty(), "{dir} has no tracked file");
        build_payload::membership(&list, tree, &tracked).unwrap_or_else(|e| panic!("{e}"));
    }
}
