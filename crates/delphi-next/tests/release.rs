//! The release folder (HOST-20, ARCH-5, ROLE-1): a made-up small one. `scripts/pack.sh` tries a real one.

use delphi_next::release;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_delphi");

fn put(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn small() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "delphi", "the program");
    put(t.path(), "roles/a/AGENT.md", "a");
    put(t.path(), ".claude-plugin/marketplace.json", "{}");
    release::write(t.path(), "1.2.3", "abc123", "2026-01-02").unwrap();
    t
}

fn faults(dir: &Path) -> Vec<String> {
    release::verify(dir).unwrap_err()
}

#[test]
fn host_20_a_whole_release_folder_is_accepted_and_lists_every_file_in_order() {
    let t = small();
    let m = release::verify(t.path()).unwrap();
    assert_eq!((m.version.as_str(), m.build.as_str(), m.date.as_str()), ("1.2.3", "abc123", "2026-01-02"));
    let text = fs::read_to_string(t.path().join("RELEASE.json")).unwrap();
    let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s} is not listed: {text}"));
    assert!(at(".claude-plugin/marketplace.json") < at("\"delphi\"") && at("\"delphi\"") < at("roles/a/AGENT.md"));
    assert!(!text.contains("\"RELEASE.json\""));
    // An installed folder is reached through a link.
    let l = tempfile::tempdir().unwrap();
    symlink(t.path(), l.path().join("current")).unwrap();
    assert_eq!(release::verify(&l.path().join("current")).unwrap(), m);
}

#[test]
fn host_20_changed_missing_and_extra_files_and_links_are_each_named_and_refused() {
    let t = small();
    put(t.path(), "delphi", "another program");
    fs::remove_file(t.path().join("roles/a/AGENT.md")).unwrap();
    put(t.path(), "roles/b/AGENT.md", "b");
    symlink("/etc/hosts", t.path().join("hosts")).unwrap();
    symlink("/etc", t.path().join("roles/etc")).unwrap();
    let mut found = faults(t.path());
    found.sort();
    assert_eq!(found, ["changed: delphi", "extra: roles/b/AGENT.md", "link: hosts", "link: roles/etc", "missing: roles/a/AGENT.md"]);

    // Opening the folder in Finder does not make it a damaged one.
    let t = small();
    put(t.path(), "roles/.DS_Store", "x");
    assert!(release::verify(t.path()).is_ok());

    // The same bytes through a link are still refused.
    let t = small();
    let elsewhere = tempfile::tempdir().unwrap();
    put(elsewhere.path(), "program", "the program");
    fs::remove_file(t.path().join("delphi")).unwrap();
    symlink(elsewhere.path().join("program"), t.path().join("delphi")).unwrap();
    assert_eq!(faults(t.path()), ["link: delphi", "missing: delphi"]);
    assert!(release::write(t.path(), "1", "b", "d").unwrap_err().contains("link: delphi"));
}

#[test]
fn host_20_a_list_that_is_absent_broken_leaves_the_folder_or_omits_the_program_is_refused() {
    let t = small();
    let list = t.path().join("RELEASE.json");
    let whole = fs::read_to_string(&list).unwrap();
    fs::write(&list, whole.replace("roles/a/AGENT.md", "../outside")).unwrap();
    assert_eq!(faults(t.path()), ["missing: ../outside", "extra: roles/a/AGENT.md"]);
    fs::write(&list, "{").unwrap();
    assert!(faults(t.path())[0].contains("not valid JSON"));
    fs::remove_file(&list).unwrap();
    assert!(faults(t.path())[0].contains("cannot read"));
    fs::remove_file(t.path().join("delphi")).unwrap();
    release::write(t.path(), "1.2.3", "abc123", "2026-01-02").unwrap();
    assert_eq!(faults(t.path()), ["not listed: delphi, the program itself"]);
}

/// `versions/one/` with the real program and one role, `current` a link to it, `bin/delphi` a link through `current`.
fn installed() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("share/versions/one");
    put(&dir, "roles/builder/AGENT.md", "---\nid: builder\nrole: \"The role beside the real file\"\n---\n");
    put(&dir, "skills/x/SKILL.md", "---\nname: x\n---\n");
    fs::copy(BIN, dir.join("delphi")).unwrap();
    symlink("versions/one", t.path().join("share/current")).unwrap();
    fs::create_dir(t.path().join("bin")).unwrap();
    let command = t.path().join("bin/delphi");
    symlink("../share/current/delphi", &command).unwrap();
    (t, dir, command)
}

fn run(program: &Path, args: &[&str]) -> (String, String, Option<i32>) {
    let home = tempfile::tempdir().unwrap();
    let mut attempt = 0;
    let out = loop {
        match Command::new(program).args(args).current_dir(home.path()).env("HOME", home.path()).env("DELPHI_NEXT_HOME", home.path()).output() {
            Ok(o) => break o,
            Err(e) if e.raw_os_error() == Some(26) && attempt < 10 => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => panic!("failed to run {}: {e}", program.display()),
        }
    };
    (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap(), out.status.code())
}

#[test]
fn role_1_a_program_started_through_two_links_reads_the_roles_beside_the_real_file() {
    let (_t, _dir, command) = installed();
    let (out, err, code) = run(&command, &["role", "list"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("The role beside the real file") && out.contains("1 roles served"), "{out}");
}

#[test]
fn arch_5_version_is_one_line_with_the_build_and_date_of_the_release_beside_the_program() {
    let own = env!("CARGO_PKG_VERSION");
    let (_t, dir, command) = installed();
    // Settings that cannot be read do not stop it: it needs neither them nor a library.
    let plain = (format!("delphi {own}, built from source\n"), String::new(), Some(0));
    assert_eq!(run(&command, &["--version"]), plain);
    assert_eq!(run(Path::new(BIN), &["--home", "/nonexistent", "--version"]), plain);
    release::write(&dir, own, "abc123", "2026-01-02").unwrap();
    assert_eq!(run(&command, &["--version"]), (format!("delphi {own}, build abc123, 2026-01-02\n"), String::new(), Some(0)));
    let json: serde_json::Value = serde_json::from_str(&run(&command, &["--version", "--json"]).0).unwrap();
    assert_eq!((json["version"].as_str(), json["build"].as_str(), json["verdict"].as_str()), (Some(own), Some("abc123"), Some("ok")));
    // A list that is broken or for another version is said, not hidden.
    release::write(&dir, "9.9.9", "abc123", "2026-01-02").unwrap();
    assert!(run(&command, &["--version"]).0.contains("is for 9.9.9"));
    fs::write(dir.join("RELEASE.json"), "{").unwrap();
    assert!(run(&command, &["--version"]).0.contains("not valid JSON"));
}
