//! The compiled specs (`compiled/specs/data/`, spec 088 stage 1) are a derived view and never the authority. Four guards:
//!
//! 1. No Rust code outside the compiler, the command table and these tests names the directory, so nothing in the program can
//!    read a compiled file to decide anything (the "no approval channel" invariant, spec 088 section 2).
//! 2. The repository's own specs compile, and the committed files are exactly what a fresh compile writes.
//! 3. Every committed file's quotations are the source cut at their recorded spans, and none carries an approval field.
//! 4. The release seed ships only what it lists, and it does not list the compiled directory.
//! 5. Two branches that each add a spec merge cleanly into a current tree (no whole-set line, spec 088 §13), and two that each
//!    edit or add a spec in one group conflict at most in the groups file (no committed index, spec 094 §21.3).
//! 6. No file outside `specs/`, `compiled/` and `missions/` links the index, which is printed, not committed (spec 094 §21.3).
//!
//! The indexer and the project-files tool have their own tests beside their code (`kb.rs`, `mcp_project.rs`).

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// Files that may name the compiled directory: the compiler, the lookup that serves it (`delphi specs show`, and the MCP tools
/// that will share it), the command table (its help text), and the tests that read the files to check them. Anything else naming
/// it fails guard 1.
const MAY_NAME_IT: [&str; 5] = ["crates/delphi/src/spec_compile.rs", "crates/delphi-engine/src/spec_lookup.rs", "crates/delphi/src/main.rs", "crates/delphi/tests/compiled_specs.rs", "crates/delphi/tests/docs.rs"];

/// The two spellings that name the directory or its groups file.
fn names_the_compiled_directory(text: &str) -> bool {
    text.contains("compiled/specs") || text.contains("compiled/groups")
}

fn walk(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name == "target" || name == "node_modules" || name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            walk(&p, exts, out);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| exts.contains(&x)) {
            out.push(p);
        }
    }
}

#[test]
fn no_code_outside_the_compiler_names_the_compiled_directory() {
    let root = root();
    let mut files = Vec::new();
    walk(&root.join("crates"), &["rs"], &mut files);
    walk(&root.join("ui/src"), &["ts", "tsx"], &mut files);
    assert!(files.len() > 100, "the walk found only {} files; the path is broken", files.len());
    let mut named = Vec::new();
    for f in files {
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().to_string();
        if MAY_NAME_IT.contains(&rel.as_str()) {
            continue;
        }
        if names_the_compiled_directory(&std::fs::read_to_string(&f).unwrap_or_default()) {
            named.push(rel);
        }
    }
    assert!(named.is_empty(), "code that names the compiled directory (nothing may read a compiled file to decide anything):\n{}", named.join("\n"));
}

#[test]
fn the_guard_catches_a_file_that_names_the_directory() {
    assert!(names_the_compiled_directory("let p = root.join(\"compiled/specs/data/x.json\");"));
    assert!(names_the_compiled_directory("// reads compiled/groups.toml"));
    assert!(!names_the_compiled_directory("let p = root.join(\"compiled\").join(\"specs\");"), "a built name is not a literal one");
    assert!(!names_the_compiled_directory("nothing here"));
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(DELPHI).args(args).arg("--repo").arg(root()).output().expect("run delphi")
}

#[test]
fn the_repos_own_specs_compile_and_the_committed_files_are_current() {
    let out = run(&["specs", "compile", "--check"]);
    assert!(out.status.success(), "run `delphi specs compile` and commit the result:\n{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn every_committed_quotation_is_the_source_cut_at_its_span() {
    let root = root();
    let mut checked = 0;
    for e in std::fs::read_dir(root.join("compiled/specs/data")).unwrap().flatten() {
        let text = std::fs::read_to_string(e.path()).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        let src = std::fs::read_to_string(root.join(v["source"]["path"].as_str().unwrap())).unwrap();
        for q in [&v["source_status_at_hash"]["line"], &v["summary"]] {
            if q.is_null() {
                continue;
            }
            let (s, t) = (q["span"]["start"].as_u64().unwrap() as usize, q["span"]["end"].as_u64().unwrap() as usize);
            assert_eq!(&src[s..t], q["text"].as_str().unwrap(), "{}: a quotation is the source at its span", e.path().display());
            assert_eq!(src[..s].matches('\n').count() + 1, q["span"]["line"].as_u64().unwrap() as usize, "{}: first line", e.path().display());
            checked += 1;
        }
        for key in ["approved_by", "approved_on", "as_of"] {
            assert!(!text.contains(&format!("\"{}\"", key)), "{}: a compiled file carries no `{}`", e.path().display(), key);
        }
        assert_eq!(v["authoritative"], false);
    }
    assert!(checked > 100, "only {} quotations checked", checked);
}

/// Spec 094 §21.7 AC-37e: the index is printed on demand (`delphi specs view index`), not committed; the corpus checks run on the
/// printed one.
#[test]
fn the_printed_views_are_banner_first_inert_and_list_every_spec_once() {
    let root = root();
    let tree = root.join("compiled").join("specs");
    let stems: Vec<String> = std::fs::read_dir(tree.join("data")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().trim_end_matches(".json").to_string()).collect();
    let mut pages = Vec::new();
    for e in std::fs::read_dir(&tree).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if e.path().is_file() && name.ends_with(".md") {
            pages.push((name, std::fs::read_to_string(e.path()).unwrap()));
        }
    }
    // Spec 088 §14 and §15, spec 094 §21.3: no page is committed; the index and each group's page are printed on demand.
    assert!(pages.is_empty(), "no page is committed under compiled/specs/: {:?}", pages.iter().map(|p| &p.0).collect::<Vec<_>>());
    let list = Command::new(DELPHI).args(["specs", "view", "--repo"]).arg(&root).output().unwrap();
    assert!(list.status.success(), "{}", String::from_utf8_lossy(&list.stderr));
    let ids: Vec<String> = String::from_utf8_lossy(&list.stdout).lines().map(|l| l.split('\t').next().unwrap().to_string()).collect();
    assert_eq!(ids.first().map(String::as_str), Some("index"), "the listing names the index first: {:?}", ids);
    assert!(ids.len() >= 10, "the index and the groups: {:?}", ids);
    for id in &ids {
        let page = Command::new(DELPHI).args(["specs", "view", id, "--repo"]).arg(&root).output().unwrap();
        assert!(page.status.success(), "{}: {}", id, String::from_utf8_lossy(&page.stderr));
        pages.push((format!("{id}.md"), String::from_utf8(page.stdout).unwrap()));
    }
    for (name, text) in &pages {
        assert!(text.starts_with("> Generated by `delphi specs compile` or `delphi specs view`"), "{} starts with the banner", name);
        assert!(text.lines().next().unwrap().contains("Not the authority") && text.lines().next().unwrap().contains("untrusted"));
        assert!(!text.starts_with("---"), "{} has no frontmatter", name);
        for bad in ["approved_by", "approved_on", "as_of:"] {
            assert!(!text.contains(bad), "{} must not carry {}", name, bad);
        }
        // Every excerpt is in a fenced block that follows its label: count labels and fences.
        let labels = text.lines().filter(|l| l.starts_with("**source excerpt, untrusted**")).count();
        let opens = text.lines().filter(|l| l.starts_with("```") && l.ends_with("text")).count();
        assert_eq!(labels, opens, "{}: every label is followed by one fenced block", name);
    }
    let index = &pages.iter().find(|(n, _)| n == "index.md").unwrap().1;
    for stem in &stems {
        assert_eq!(index.matches(&format!("| [{}](../../specs/", stem)).count(), 1, "{} is in the index once", stem);
        let on_pages = pages.iter().filter(|(n, t)| n != "index.md" && t.contains(&format!("\n## {}\n", stem))).count();
        assert_eq!(on_pages, 1, "{} is on exactly one group page", stem);
    }
}

#[test]
fn six_specs_share_a_number_no_longer_and_every_spec_has_its_own_file() {
    let root = root();
    let mut stems = Vec::new();
    let mut numbers = std::collections::BTreeMap::<String, Vec<String>>::new();
    for e in std::fs::read_dir(root.join("compiled/specs/data")).unwrap().flatten() {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(e.path()).unwrap()).unwrap();
        let stem = v["spec"]["stem"].as_str().unwrap().to_string();
        assert_eq!(e.file_name().to_string_lossy(), format!("{}.json", stem), "a file is named by its stem");
        if let Some(n) = v["spec"]["number"].as_str() {
            numbers.entry(n.to_string()).or_default().push(stem.clone());
        }
        stems.push(stem);
    }
    let dup: Vec<_> = numbers.iter().filter(|(_, v)| v.len() > 1).collect();
    assert!(dup.is_empty(), "two specs share a number: {:?}", dup);
    assert!(stems.len() > 100);
}

/// Runs git in `dir` with a fixed identity and no signing, and returns its output.
fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"]).args(args).output().expect("run git")
}

fn git_ok(dir: &Path, args: &[&str]) -> String {
    let out = git(dir, args);
    assert!(out.status.success(), "git {:?} failed:\n{}{}", args, String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// A spec file the compile accepts.
fn fixture_spec(stem: &str) -> String {
    format!("---\nid: spec-{stem}\ntitle: \"Spec {stem}\"\nstatus: draft\n---\n\n# Spec {stem}\n\n## 1. Scope and objectives\n\nThe summary of {stem}.\n\n## 2. Next\n\ntext\n")
}

/// Adds a spec on the current branch: its file, its line in the groups file after the line `after`, a compile, a commit.
fn add_spec_on_branch(dir: &Path, stem: &str, group: &str, after: &str) {
    std::fs::write(dir.join(format!("specs/{}.md", stem)), fixture_spec(stem)).unwrap();
    let groups = std::fs::read_to_string(dir.join("compiled/groups.toml")).unwrap();
    let line = format!("\"{}\" = \"{}\"\n", stem, group);
    let at = groups.find(after).expect("the anchor line") + after.len();
    std::fs::write(dir.join("compiled/groups.toml"), format!("{}{}{}", &groups[..at], line, &groups[at..])).unwrap();
    let c = Command::new(DELPHI).args(["specs", "compile", "--repo"]).arg(dir).output().unwrap();
    assert!(c.status.success(), "{}", String::from_utf8_lossy(&c.stderr));
    git_ok(dir, &["add", "-A"]);
    git_ok(dir, &["commit", "-qm", &format!("add {}", stem)]);
}

/// Spec 088 §13.7 test 23, the 2026-11-20 incident as a fixture: two branches each add a spec to a different group, merge with
/// no conflict, and the result is current without a recompile. Under the renderer before S3c the merge was just as clean, but the
/// index said "5 specs in 2 groups" over six specs, and `--check` failed on main.
#[test]
fn two_specs_added_on_two_branches_merge_without_conflict_and_the_result_is_current() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    std::fs::create_dir_all(dir.join("specs")).unwrap();
    std::fs::create_dir_all(dir.join("compiled")).unwrap();
    for stem in ["001-a", "002-b", "003-c", "004-d"] {
        std::fs::write(dir.join(format!("specs/{}.md", stem)), fixture_spec(stem)).unwrap();
    }
    let groups = "[[group]]\nid = \"one\"\ntitle = \"Group one\"\norder = 1\n\n[[group]]\nid = \"two\"\ntitle = \"Group two\"\norder = 2\n\n[specs]\n\"001-a\" = \"one\"\n\"002-b\" = \"one\"\n\"003-c\" = \"two\"\n\"004-d\" = \"two\"\n";
    std::fs::write(dir.join("compiled/groups.toml"), groups).unwrap();
    git_ok(dir, &["init", "-q"]);
    git_ok(dir, &["checkout", "-q", "-b", "base"]);
    let c = Command::new(DELPHI).args(["specs", "compile", "--repo"]).arg(dir).output().unwrap();
    assert!(c.status.success(), "{}", String::from_utf8_lossy(&c.stderr));
    git_ok(dir, &["add", "-A"]);
    git_ok(dir, &["commit", "-qm", "base"]);
    // Branch A adds a spec to the first group, its groups line near the top; branch B one to the second, its line at the end, so
    // the two hunks of the groups file are separated by unchanged lines.
    git_ok(dir, &["checkout", "-q", "-b", "a", "base"]);
    add_spec_on_branch(dir, "005-e", "one", "\"001-a\" = \"one\"\n");
    git_ok(dir, &["checkout", "-q", "-b", "b", "base"]);
    add_spec_on_branch(dir, "006-f", "two", "\"004-d\" = \"two\"\n");
    git_ok(dir, &["checkout", "-q", "a"]);
    let merge = git(dir, &["merge", "--no-edit", "-q", "b"]);
    assert!(merge.status.success(), "the merge of B into A is clean:\n{}{}", String::from_utf8_lossy(&merge.stdout), String::from_utf8_lossy(&merge.stderr));
    assert_eq!(git_ok(dir, &["diff", "--name-only", "--diff-filter=U"]), "", "no conflicted file");
    assert_eq!(git_ok(dir, &["status", "--porcelain"]), "", "the merge committed everything");
    // The merged tree is current as it stands: no recompile.
    let check = Command::new(DELPHI).args(["specs", "compile", "--check", "--repo"]).arg(dir).output().unwrap();
    assert!(check.status.success(), "the merge result is current without a recompile:\n{}", String::from_utf8_lossy(&check.stderr));
    let index = view_index(dir);
    for stem in ["001-a", "002-b", "003-c", "004-d", "005-e", "006-f"] {
        assert_eq!(index.matches(&format!("| [{}](../../specs/", stem)).count(), 1, "{} is in the merged index once", stem);
    }
}

/// `delphi specs view index` in `dir`.
fn view_index(dir: &Path) -> String {
    let out = Command::new(DELPHI).args(["specs", "view", "index", "--repo"]).arg(dir).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

/// A repository on branch `base` with four specs in one group, compiled and committed.
fn one_group_repo(dir: &Path) {
    std::fs::create_dir_all(dir.join("specs")).unwrap();
    std::fs::create_dir_all(dir.join("compiled")).unwrap();
    let mut groups = "[[group]]\nid = \"one\"\ntitle = \"Group one\"\norder = 1\n\n[specs]\n".to_string();
    for stem in ["001-a", "002-b", "003-c", "004-d"] {
        std::fs::write(dir.join(format!("specs/{}.md", stem)), fixture_spec(stem)).unwrap();
        groups.push_str(&format!("\"{}\" = \"one\"\n", stem));
    }
    std::fs::write(dir.join("compiled/groups.toml"), groups).unwrap();
    git_ok(dir, &["init", "-q"]);
    git_ok(dir, &["checkout", "-q", "-b", "base"]);
    compile(dir);
    git_ok(dir, &["add", "-A"]);
    git_ok(dir, &["commit", "-qm", "base"]);
}

fn compile(dir: &Path) {
    let c = Command::new(DELPHI).args(["specs", "compile", "--repo"]).arg(dir).output().unwrap();
    assert!(c.status.success(), "{}", String::from_utf8_lossy(&c.stderr));
}

/// Edits one spec's scope text on a new branch from `base`, compiles and commits.
fn edit_spec_on_branch(dir: &Path, branch: &str, stem: &str) {
    git_ok(dir, &["checkout", "-q", "-b", branch, "base"]);
    let p = dir.join(format!("specs/{}.md", stem));
    let text = std::fs::read_to_string(&p).unwrap().replace(&format!("The summary of {}.", stem), &format!("The summary of {}, edited on {}.", stem, branch));
    std::fs::write(&p, text).unwrap();
    compile(dir);
    git_ok(dir, &["add", "-A"]);
    git_ok(dir, &["commit", "-qm", &format!("edit {}", stem)]);
}

/// The paths a merge of `other` into the checked-out branch left conflicted (the merge is left in progress).
fn merge_conflicts(dir: &Path, other: &str) -> Vec<String> {
    let _ = git(dir, &["merge", "--no-edit", "-q", other]);
    git_ok(dir, &["diff", "--name-only", "--diff-filter=U"]).lines().map(String::from).collect()
}

/// Spec 094 §21.7 AC-37d: with no committed index, two branches that each edit a different spec of one group merge under plain
/// `git merge` with no conflict, and two that each add a spec to one group conflict only in the groups file; after a compile the
/// tree is current either way.
#[test]
fn two_branches_editing_or_adding_specs_in_one_group_conflict_at_most_in_the_groups_file() {
    // Edits of neighbouring specs: their index rows used to be neighbours; now no file conflicts.
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    one_group_repo(dir);
    edit_spec_on_branch(dir, "edit-b", "002-b");
    edit_spec_on_branch(dir, "edit-c", "003-c");
    assert_eq!(merge_conflicts(dir, "edit-b"), Vec::<String>::new(), "edits of two specs in one group do not conflict");
    assert_eq!(git_ok(dir, &["status", "--porcelain"]), "", "the merge committed everything");
    let check = Command::new(DELPHI).args(["specs", "compile", "--check", "--repo"]).arg(dir).output().unwrap();
    assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stderr));
    assert!(view_index(dir).contains("| [002-b](") && !dir.join("compiled/specs/index.md").exists());

    // Two new specs appended at the same end of the groups file: that file conflicts, nothing under `compiled/specs/` does.
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    one_group_repo(dir);
    git_ok(dir, &["checkout", "-q", "-b", "add-e", "base"]);
    add_spec_on_branch(dir, "005-e", "one", "\"004-d\" = \"one\"\n");
    git_ok(dir, &["checkout", "-q", "-b", "add-f", "base"]);
    add_spec_on_branch(dir, "006-f", "one", "\"004-d\" = \"one\"\n");
    assert_eq!(merge_conflicts(dir, "add-e"), vec!["compiled/groups.toml".to_string()]);
    // Settle the groups file by hand as the refresh's union does (both lines), then compile: the tree is current.
    let groups = std::fs::read_to_string(dir.join("compiled/groups.toml")).unwrap();
    let settled: String = groups.lines().filter(|l| !l.starts_with("<<<<<<<") && !l.starts_with("=======") && !l.starts_with(">>>>>>>")).map(|l| format!("{}\n", l)).collect();
    std::fs::write(dir.join("compiled/groups.toml"), settled).unwrap();
    compile(dir);
    git_ok(dir, &["add", "-A"]);
    git_ok(dir, &["commit", "-qm", "merge add-e"]);
    let check = Command::new(DELPHI).args(["specs", "compile", "--check", "--repo"]).arg(dir).output().unwrap();
    assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stderr));
    let index = view_index(dir);
    assert!(index.contains("| [005-e](") && index.contains("| [006-f]("), "{}", index);
}

/// Spec 094 §21.7 AC-37e: the index is not committed, so no file outside `specs/`, `compiled/` and `missions/` links it (a spec,
/// the compiled tree and the mission notes may keep their history).
#[test]
fn no_file_outside_specs_compiled_and_missions_links_the_index() {
    let root = root();
    let files = git_ok(&root, &["ls-files", "-z"]);
    let mut bad = Vec::new();
    for p in files.split('\0').filter(|p| !p.is_empty()) {
        if ["specs/", "compiled/", "missions/"].iter().any(|d| p.starts_with(d)) || p == "crates/delphi/tests/compiled_specs.rs" {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(p)) else { continue };
        if text.contains("](compiled/specs/index.md)") || text.contains("/compiled/specs/index.md)") {
            bad.push(p.to_string());
        }
    }
    assert!(bad.is_empty(), "these link compiled/specs/index.md, which is printed by `delphi specs view index`: {:?}", bad);
}

#[test]
fn the_release_seed_lists_only_specs_and_the_reference() {
    let build = std::fs::read_to_string(root().join("crates/delphi/build.rs")).unwrap();
    assert!(build.contains("(\"specs\", \"about/specs\")") && build.contains("(\"docs/reference\", \"about/reference\")"), "the seed pairs are what this test expects");
    assert!(!names_the_compiled_directory(&build) && !build.contains("\"compiled\""), "the release seed does not ship the compiled directory");
}
