//! A seat's environment under a cleared daemon environment (`specs/137` §4.1 items 2 and 3).

use super::cli_env_from;
use delphi_core::daemon_env;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn vars(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// The daemon's own environment after a start whose ratified endpoints name FOO_TOKEN and BAR_TOKEN.
fn daemon() -> Vec<(String, String)> {
    vars(&[("PATH", "/usr/bin:/bin"), ("HOME", "/var/op"), ("LANG", "C"), ("FOO_TOKEN", "x"), ("BAR_TOKEN", "b"), ("SSH_AUTH_SOCK", "/s")])
}

/// specs/137 AC-5: the seat of the endpoint whose credential is `env:FOO_TOKEN` has FOO_TOKEN, and no other seat does; a seat gets only
/// its own endpoint's variable plus the base (and its CLI's ratified `env_allow`).
#[test]
fn specs_137_ac5_a_seat_gets_only_its_own_endpoints_variable() {
    let d = daemon();
    let foo = cli_env_from(&d, "env:FOO_TOKEN", &[]);
    assert_eq!(foo.get("FOO_TOKEN").map(String::as_str), Some("x"));
    assert!(!foo.contains_key("BAR_TOKEN") && !foo.contains_key("SSH_AUTH_SOCK"));
    let bar = cli_env_from(&d, "env:BAR_TOKEN", &[]);
    assert!(bar.contains_key("BAR_TOKEN") && !bar.contains_key("FOO_TOKEN"));
    for other in ["keychain:foo", "harness-login", ""] {
        let e = cli_env_from(&d, other, &[]);
        assert!(!e.contains_key("FOO_TOKEN") && !e.contains_key("BAR_TOKEN"), "{other}");
        assert_eq!(e.keys().map(String::as_str).collect::<Vec<_>>(), ["HOME", "LANG", "PATH"]);
    }
    assert!(cli_env_from(&d, "env:FOO_TOKEN", &["SSH_AUTH_SOCK".into()]).contains_key("SSH_AUTH_SOCK"), "env_allow still adds its names");
    // A reserved name never reaches a seat through a credential either.
    assert!(!cli_env_from(&vars(&[("DYLD_INSERT_LIBRARIES", "y")]), "env:DYLD_INSERT_LIBRARIES", &[]).contains_key("DYLD_INSERT_LIBRARIES"));
}

fn executable(p: &Path, body: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// specs/137 AC-7: a script-based CLI (its interpreter found through `env`, as `claude` finds `node`) runs from a seat whose PATH is the
/// recorded one, and does not without its interpreter's directory.
#[test]
fn specs_137_ac7_a_script_based_cli_runs_from_a_seat_with_the_recorded_path() {
    let t = tempfile::tempdir().unwrap();
    let (cli_dir, interp_dir) = (t.path().join("cli/bin"), t.path().join("node/bin"));
    executable(&interp_dir.join("fakenode"), "#!/bin/sh\necho \"ran $1\"\n");
    executable(&cli_dir.join("fakecli"), "#!/usr/bin/env fakenode\n");
    let terminal = format!("{}:{}:/usr/bin:/bin", cli_dir.display(), interp_dir.display());
    let (dirs, found) = daemon_env::propose_path(&terminal, &["fakecli", "fakenode"]);
    assert_eq!(found.len(), 2);
    let run = |path: &str| {
        let plan = daemon_env::Plan { path: path.split(':').map(String::from).collect(), path_ratified: true, ..Default::default() };
        let daemon = daemon_env::build(&plan, &vars(&[("HOME", "/tmp")]));
        let seat = cli_env_from(&daemon, "", &[]);
        Command::new(cli_dir.join("fakecli")).env_clear().envs(&seat).output().unwrap()
    };
    let ok = run(&dirs.join(":"));
    assert!(ok.status.success() && String::from_utf8_lossy(&ok.stdout).contains("ran"), "{:?}", ok);
    let fixed = run(&daemon_env::FALLBACK_PATH.join(":"));
    assert!(!fixed.status.success(), "with the fixed list alone the interpreter is not found");
}

/// specs/137 AC-7: a real build (`cargo build` of a fixture crate) runs from a seat whose PATH is the one proposed from the directory
/// holding `cargo`. Skipped when the test is not run by cargo.
#[test]
fn specs_137_ac7_a_real_cargo_build_runs_from_a_seat_with_the_recorded_path() {
    let Some(cargo) = std::env::var_os("CARGO").map(std::path::PathBuf::from) else { return };
    let Some(dir) = cargo.parent().map(|d| d.display().to_string()) else { return };
    let (dirs, found) = daemon_env::propose_path(&dir, &["cargo", "rustc"]);
    assert!(found.iter().any(|(p, _)| p == "cargo"), "cargo is found where cargo runs from");
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join("src")).unwrap();
    std::fs::write(t.path().join("Cargo.toml"), "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n").unwrap();
    std::fs::write(t.path().join("src/main.rs"), "fn main() { println!(\"built\"); }\n").unwrap();
    let home = std::env::var("HOME").unwrap_or_default();
    let plan = daemon_env::Plan { path: dirs, path_ratified: true, ..Default::default() };
    let daemon = daemon_env::build(&plan, &vars(&[("HOME", &home)]));
    let seat = cli_env_from(&daemon, "", &[]);
    let out = Command::new("cargo").current_dir(t.path()).env_clear().envs(&seat).args(["build", "--quiet", "--offline"]).output();
    // `Command::new("cargo")` resolves through the seat's own PATH.
    let out = out.expect("cargo is found through the seat's PATH");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(t.path().join("target/debug").is_dir());
}
