//! Spawn-site ratchet (spec 093 K1): every place non-test Rust starts a process is listed, with a class, in
//! `spawn_sites.toml`. The scan reads the workspace's crates and the desktop app's Rust (`app/src-tauri/`, spec 136 S6a). A new site, an unlisted file, a higher count or a stale entry fails the build, so a process start
//! cannot appear without a reviewer choosing its class. The scan reads source text; it is a net for the habit of
//! reaching for `Command::new`, not a proof about every way a process can start.

use regex::Regex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const LIST: &str = "crates/delphi/tests/spawn_sites.toml";

/// The folders scanned: the workspace's crates, and the desktop app's bridge, which is a separate Cargo project (spec 136 §3.8).
const SCANNED: &[&str] = &["crates", "app/src-tauri"];

const CLASSES: &[&str] = &["sandbox", "seat", "self", "git", "probe", "opener", "operator-config", "operator-cli", "train", "test-support"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn pattern() -> Regex {
    Regex::new(r"Command::new\(|Command::from\(|CommandBuilder::new\(|\bopenpty\(|\bnative_pty_system\(|\bforkpty\(").unwrap()
}

/// The process-start sites in one file's text, leaving out comments and test code. A `#[cfg(test)] mod` runs to the end of
/// the file (clippy's `items_after_test_module` forbids code after it); any other `#[cfg(test)]` item ends at the
/// closing line at its own indent, or at its own line when it ends with `;`.
fn count_sites(src: &str) -> usize {
    let pat = pattern();
    let lines: Vec<&str> = src.split('\n').collect();
    let (mut n, mut i) = (0usize, 0usize);
    while i < lines.len() {
        let line = lines[i];
        let s = line.trim_start();
        if s.starts_with("#![cfg(test)]") {
            return 0;
        }
        if s.starts_with("#[cfg(test)]") {
            let indent = &line[..line.len() - s.len()];
            i += 1;
            while i < lines.len() && lines[i].trim_start().starts_with("#[") {
                i += 1;
            }
            if i >= lines.len() {
                break;
            }
            let first = lines[i].trim_end();
            let head = first.trim_start();
            if (head.starts_with("mod ") || head.starts_with("pub mod ") || head.starts_with("pub(crate) mod ")) && !first.ends_with(';') {
                return n;
            }
            if first.ends_with(';') {
                i += 1;
                continue;
            }
            i += 1;
            let close = format!("{indent}}}");
            while i < lines.len() && lines[i].trim_end() != close {
                i += 1;
            }
            i += 1;
            continue;
        }
        if !s.starts_with("//") {
            n += pat.find_iter(line).count();
        }
        i += 1;
    }
    n
}

fn is_test_file(name: &str) -> bool {
    name == "tests.rs" || name.ends_with("_tests.rs")
}

fn scan(dir: &Path, root: &Path, out: &mut BTreeMap<String, usize>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if matches!(name.as_str(), "target" | "tests" | "node_modules" | "fixtures") || name.starts_with('.') {
                continue;
            }
            scan(&p, root, out);
        } else if name.ends_with(".rs") && !is_test_file(&name) {
            let n = count_sites(&std::fs::read_to_string(&p).unwrap_or_default());
            if n > 0 {
                out.insert(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), n);
            }
        }
    }
}

/// Every process-start site under the scanned folders.
fn scan_all(root: &Path) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for dir in SCANNED {
        scan(&root.join(dir), root, &mut found);
    }
    found
}

/// The listed sites per file, plus the problems with the list itself (an unknown class, a zero count).
fn listed(text: &str) -> (BTreeMap<String, usize>, Vec<String>) {
    let v: toml::Value = toml::from_str(text).expect("spawn_sites.toml is TOML");
    let mut out = BTreeMap::new();
    let mut bad = vec![];
    for s in v.get("site").and_then(|s| s.as_array()).into_iter().flatten() {
        let file = s.get("file").and_then(|f| f.as_str()).unwrap_or("").to_string();
        let count = s.get("count").and_then(|c| c.as_integer()).unwrap_or(0);
        let class = s.get("class").and_then(|c| c.as_str()).unwrap_or("");
        if !CLASSES.contains(&class) {
            bad.push(format!("{file}: class `{class}` is not one of {CLASSES:?}"));
        }
        if file.is_empty() || count < 1 {
            bad.push(format!("an entry needs a file and a count of at least 1 (got `{file}`, {count})"));
        }
        *out.entry(file).or_insert(0usize) += usize::try_from(count.max(0)).unwrap_or(0);
    }
    (out, bad)
}

/// Every way the scan and the list can disagree, as messages that say what to do.
fn compare(found: &BTreeMap<String, usize>, list: &BTreeMap<String, usize>) -> Vec<String> {
    let mut problems = vec![];
    for (file, n) in found {
        match list.get(file) {
            None => problems.push(format!("{file}: {n} process-start site(s) and no entry in {LIST}. Add an entry with the class that is true; if none fits, ask a reviewer.")),
            Some(l) if l < n => problems.push(format!("{file}: {n} site(s) found, {l} listed. Add the new site to {LIST} with its class.")),
            Some(l) if l > n => problems.push(format!("{file}: {n} site(s) found, {l} listed. A site was removed: lower the count in {LIST}.")),
            Some(_) => {}
        }
    }
    for file in list.keys() {
        if !found.contains_key(file) {
            problems.push(format!("{file}: listed in {LIST} but it starts no process now. Remove the entry."));
        }
    }
    problems
}

#[test]
fn every_process_start_is_listed_and_classified() {
    let root = root();
    let found = scan_all(&root);
    let (list, mut problems) = listed(&std::fs::read_to_string(root.join(LIST)).expect("spawn_sites.toml exists"));
    problems.extend(compare(&found, &list));
    assert!(problems.is_empty(), "the process-start sites no longer match {LIST}:\n  {}", problems.join("\n  "));
}

#[test]
fn the_scan_finds_the_sites_that_matter_and_only_those() {
    // Spec 093 AC-K1a: the seat launcher is a site, and it is listed as one.
    let root = root();
    let found = scan_all(&root);
    assert_eq!(found.get("crates/delphi-engine/src/harness.rs"), Some(&1), "the harness seat start (`Command::from`) must be seen");
    assert!(found.contains_key("crates/delphi-sandbox/src/lib.rs"));
    assert!(!found.keys().any(|f| f.contains("/tests/")), "integration tests are not scanned");
}

/// specs/136 AC-12: the spawn-site gate scans `app/src-tauri/`, and `spawn_sites.toml` lists exactly its sites (`delphi daemon
/// where` in `locate.rs`; `/usr/bin/open -R` twice and `open` or `xdg-open` once in `lib.rs`; and, since spec 138a §2.6, Start's
/// `delphi daemon start` in `start.rs`). Adding another fails the test.
#[test]
fn specs_136_ac_12_the_gate_scans_the_app_and_lists_exactly_its_five_sites() {
    let root = root();
    let found = scan_all(&root);
    let app: BTreeMap<String, usize> = found.iter().filter(|(f, _)| f.starts_with("app/src-tauri/")).map(|(f, n)| (f.clone(), *n)).collect();
    let want: BTreeMap<String, usize> = [("app/src-tauri/src/lib.rs".to_string(), 3usize), ("app/src-tauri/src/locate.rs".to_string(), 1), ("app/src-tauri/src/start.rs".to_string(), 1)].into();
    assert_eq!(app, want, "the app starts `delphi daemon where`, the system's `open` or `xdg-open` and Start's `delphi daemon start`, and nothing else");
    let (list, bad) = listed(&std::fs::read_to_string(root.join(LIST)).unwrap());
    assert!(bad.is_empty(), "{bad:?}");
    let listed_app: BTreeMap<String, usize> = list.iter().filter(|(f, _)| f.starts_with("app/src-tauri/")).map(|(f, n)| (f.clone(), *n)).collect();
    assert_eq!(listed_app, want, "spawn_sites.toml lists exactly the app's five sites");
    assert_eq!(listed_app.values().sum::<usize>(), 5);
    // A sixth site, in a listed file or in a new one, fails the gate.
    let mut fifth = found.clone();
    *fifth.get_mut("app/src-tauri/src/lib.rs").unwrap() += 1;
    assert!(compare(&fifth, &list).iter().any(|p| p.starts_with("app/src-tauri/src/lib.rs") && p.contains("Add the new site")));
    let mut fifth = found;
    fifth.insert("app/src-tauri/src/bridge.rs".into(), 1);
    assert!(compare(&fifth, &list).iter().any(|p| p.starts_with("app/src-tauri/src/bridge.rs") && p.contains("no entry")));
}

/// Spec 138a AC-13: the app's Start is one listed site, class `self`, whose clause is `daemon start --workspace=<name>` with the home
/// only off the default; `start.rs` holds the clause equal to what its code builds (`spec_138a_ac_13_the_gate_file_names_this_start_and_its_arguments`).
#[test]
fn spec_138a_ac_13_the_apps_start_is_one_listed_site_with_its_clause() {
    let v: toml::Value = toml::from_str(&std::fs::read_to_string(root().join(LIST)).unwrap()).unwrap();
    let sites: Vec<&toml::Value> = v.get("site").and_then(|s| s.as_array()).unwrap().iter().filter(|s| s.get("file").and_then(|f| f.as_str()) == Some("app/src-tauri/src/start.rs")).collect();
    assert_eq!(sites.len(), 1, "one entry");
    let site = sites[0];
    assert_eq!((site.get("count").and_then(|c| c.as_integer()), site.get("class").and_then(|c| c.as_str())), (Some(1), Some("self")));
    assert_eq!(site.get("clause_start").and_then(|c| c.as_str()), Some("daemon start --workspace=<name> [--home=<home>]"));
    // The code passes each value as one `--flag=value` argument and never through a shell.
    let src = std::fs::read_to_string(root().join("app/src-tauri/src/start.rs")).unwrap();
    let code = &src[..src.find("#[cfg(test)]").unwrap()];
    assert!(code.contains("format!(\"--workspace={name}\")") && code.contains("\"--home=\""));
    assert!(!code.contains("\"/bin/sh\"") && !code.contains("\"-c\""), "no shell");
}

#[test]
fn counting_skips_comments_and_test_code() {
    assert_eq!(count_sites("fn a() { Command::new(\"git\"); }\n"), 1);
    assert_eq!(count_sites("// Command::new(\"git\")\n    // Command::new(\"git\")\n"), 0);
    assert_eq!(count_sites("let c = tokio::process::Command::from(std_cmd);\n"), 1);
    assert_eq!(count_sites("let (m, s) = openpty(None, None);\n"), 1);
    // A test module runs to the end of the file, even past a lone `}` inside a string.
    let module = "fn real() { Command::new(\"a\"); }\n#[cfg(test)]\nmod tests {\n    let s = \"\n}\n\";\n    Command::new(\"b\");\n}\n";
    assert_eq!(count_sites(module), 1);
    // A cfg(test) item ends at its own closing line; the code after it counts.
    let item = "#[cfg(test)]\nfn helper() {\n    Command::new(\"t\");\n}\nfn real() { Command::new(\"r\"); }\n";
    assert_eq!(count_sites(item), 1);
    // A cfg(test) line that ends with `;` is one line.
    assert_eq!(count_sites("#[cfg(test)]\nuse std::process::Command;\nfn real() { Command::new(\"r\"); }\n"), 1);
    // An indented cfg(test) item closes at its own indent.
    assert_eq!(count_sites("impl A {\n    #[cfg(test)]\n    fn t() {\n        Command::new(\"t\");\n    }\n    fn r() { Command::new(\"r\"); }\n}\n"), 1);
    assert_eq!(count_sites("#![cfg(test)]\nCommand::new(\"x\");\n"), 0);
}

#[test]
fn the_list_and_the_scan_disagree_loudly() {
    let found: BTreeMap<String, usize> = [("a.rs".to_string(), 2usize), ("b.rs".to_string(), 1)].into();
    let same = found.clone();
    assert!(compare(&found, &same).is_empty());
    // A new file, a higher count, a lower count and a stale entry each fail, naming the file.
    let mut list = same.clone();
    list.remove("b.rs");
    assert!(compare(&found, &list).iter().any(|p| p.starts_with("b.rs") && p.contains("no entry")));
    let mut list = same.clone();
    list.insert("a.rs".into(), 1);
    assert!(compare(&found, &list).iter().any(|p| p.starts_with("a.rs") && p.contains("Add the new site")));
    let mut list = same.clone();
    list.insert("a.rs".into(), 3);
    assert!(compare(&found, &list).iter().any(|p| p.starts_with("a.rs") && p.contains("lower the count")));
    let mut list = same;
    list.insert("gone.rs".into(), 1);
    assert!(compare(&found, &list).iter().any(|p| p.starts_with("gone.rs") && p.contains("Remove the entry")));
}

/// Spec 120 AC-18: the daemon's one new start (the `update` grant) names its two clauses, and the argument lists it names are the ones the
/// code builds. A change to either list of arguments is a change to this gate file, which the operator merges at a terminal.
#[test]
fn the_update_grants_spawn_names_its_two_clauses_and_they_are_the_arguments_the_code_builds() {
    use delphi_engine::service::app_update::{apply_argv, check_argv};
    let text = std::fs::read_to_string(root().join(LIST)).unwrap();
    let v: toml::Value = toml::from_str(&text).unwrap();
    let site = v.get("site").and_then(|s| s.as_array()).unwrap().iter().find(|s| s.get("file").and_then(|f| f.as_str()) == Some("crates/delphi-engine/src/app_update.rs")).expect("the update grant's start is listed");
    assert_eq!((site.get("count").and_then(|c| c.as_integer()), site.get("class").and_then(|c| c.as_str())), (Some(1), Some("self")));
    let words = |argv: Vec<std::ffi::OsString>| argv.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
    assert_eq!(site.get("clause_apply").and_then(|c| c.as_str()), Some(words(apply_argv("<name>", Path::new("<home>"), "<version>")).as_str()));
    assert_eq!(site.get("clause_check").and_then(|c| c.as_str()), Some(words(check_argv(Path::new("<home>"))).as_str()));
    // No other file of the crates names the apply's arguments: nothing else starts that command.
    let mut hits = Vec::new();
    fn walk(dir: &Path, hits: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if !p.ends_with("target") && !p.ends_with("tests") {
                    walk(&p, hits);
                }
            } else if p.extension().is_some_and(|x| x == "rs") && std::fs::read_to_string(&p).is_ok_and(|t| t.contains("\"--no-restart\"")) {
                hits.push(p.to_string_lossy().into_owned());
            }
        }
    }
    walk(&root().join("crates"), &mut hits);
    hits.sort();
    assert!(hits.iter().all(|h| h.ends_with("delphi-engine/src/app_update.rs") || h.ends_with("delphi/src/main.rs")), "{hits:?}");
}

#[test]
fn the_list_rejects_an_unknown_class_and_an_empty_entry() {
    let (_, bad) = listed("[[site]]\nfile = \"a.rs\"\ncount = 1\nclass = \"whatever\"\n");
    assert!(bad.iter().any(|b| b.contains("not one of")));
    let (_, bad) = listed("[[site]]\nfile = \"a.rs\"\ncount = 0\nclass = \"git\"\n");
    assert!(bad.iter().any(|b| b.contains("at least 1")));
    let (map, bad) = listed("[[site]]\nfile = \"a.rs\"\ncount = 1\nclass = \"git\"\n\n[[site]]\nfile = \"a.rs\"\ncount = 2\nclass = \"probe\"\n");
    assert!(bad.is_empty());
    assert_eq!(map.get("a.rs"), Some(&3), "a file with two classes adds up");
}
