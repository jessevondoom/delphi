//! `delphi mcp --check <host>` and its `project:` block (`specs/062` §3.3.3, amendment 062-A5, Rule 3), through the binary. Every run uses a
//! temporary `--home` and `HOME`.
//!
//! - AC-A5-4: the block prints no project name or path, inside a seat or not (stdout and stderr).
//! - AC-A5-5: the block never changes the exit code.
//! - AC-A5-6: a hooks folder and a server resolution that differ print the `mismatch` line, and the exit code is unchanged.

#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");
const MISMATCH: &str = "mismatch: the hooks and the server would resolve different projects";

struct Fixture {
    _t: tempfile::TempDir,
    home: PathBuf,
    user: PathBuf,
    a: PathBuf,
    b: PathBuf,
}

fn run(f: &Fixture, cwd: &Path, args: &[&str], env: &[(&str, &str)], seat: bool) -> Output {
    let mut c = Command::new(DELPHI);
    c.args(args).arg("--home").arg(&f.home).current_dir(cwd).stdin(Stdio::null());
    c.env("HOME", &f.user).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_HOME").env_remove("DELPHI_PROJECT_DIR").env_remove("DELPHI_SEAT").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").env_remove("COPILOT_PROJECT_DIR").env_remove("CLAUDE_PROJECT_DIR");
    if seat {
        c.env("DELPHI_SEAT", "1");
    }
    for (k, v) in env {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn fixture() -> Fixture {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (home, user) = (base.join("home"), base.join("user"));
    let (a, b) = (base.join("SENTINEL_PROJ_ALPHA"), base.join("SENTINEL_PROJ_BETA"));
    for d in [&user, &a, &b] {
        std::fs::create_dir_all(d).unwrap();
    }
    for d in [&a, &b] {
        assert!(Command::new("git").args(["init", "-q"]).current_dir(d).status().unwrap().success());
    }
    let f = Fixture { _t: t, home, user, a, b };
    let o = run(&f, &base, &["init", "--non-interactive", "--workspace", "w", "--project", f.a.to_str().unwrap()], &[], false);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let o = run(&f, &base, &["project", "register", f.b.to_str().unwrap(), "--workspace", "w"], &[], false);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    f
}

fn both(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn check(f: &Fixture, cwd: &Path, env: &[(&str, &str)], seat: bool) -> Output {
    run(f, cwd, &["mcp", "--check", "claude-code", "--workspace", "w"], env, seat)
}

#[test]
fn a5_check_project_block_prints_no_name_or_path() {
    let f = fixture();
    let base = f.a.parent().unwrap().to_str().unwrap().to_string();
    for seat in [false, true] {
        for env in [vec![], vec![("DELPHI_PROJECT_DIR", f.b.to_str().unwrap())], vec![("DELPHI_PROJECT_DIR", "/SENTINEL_NOWHERE")]] {
            let o = check(&f, &f.a, &env, seat);
            let text = both(&o);
            assert!(text.contains("project:") && text.contains("server: source"), "{text}");
            // Everything from the block's header to its last line.
            let block: String = text.lines().skip_while(|l| *l != "project:").take_while(|l| l.starts_with("project:") || l.starts_with("  ")).collect::<Vec<_>>().join("\n");
            for bad in ["SENTINEL", base.as_str(), "ALPHA", "BETA"] {
                assert!(!block.contains(bad), "seat={seat} env={env:?}: {bad} in\n{block}");
            }
        }
    }
}

#[test]
fn a5_check_project_lines_do_not_change_exit_code() {
    let f = fixture();
    // Not configured here (an empty HOME), so the plugin's state decides: non-zero, whatever the block says.
    let base = check(&f, &f.a, &[], false);
    let code = base.status.code().unwrap();
    assert_eq!(code, 1, "{}", both(&base));
    for (cwd, env) in [(&f.a, vec![("DELPHI_PROJECT_DIR", f.b.to_str().unwrap())]), (&f.a, vec![("DELPHI_PROJECT_DIR", "/SENTINEL_NOWHERE")]), (&f.user, vec![]), (&f.b, vec![("DELPHI_PROJECT_DIR", "relative")])] {
        let o = check(&f, cwd, &env, false);
        assert_eq!(o.status.code(), Some(code), "{env:?}: {}", both(&o));
        assert!(both(&o).contains("project:"));
    }
}

#[test]
fn a5_check_reports_hooks_mismatch() {
    let f = fixture();
    let plain = check(&f, &f.a, &[], false);
    assert!(!both(&plain).contains(MISMATCH), "{}", both(&plain));
    // The server would resolve B (the environment), the hooks A (this folder).
    let o = check(&f, &f.a, &[("DELPHI_PROJECT_DIR", f.b.to_str().unwrap())], false);
    assert!(both(&o).contains(MISMATCH), "{}", both(&o));
    assert_eq!(o.status.code(), plain.status.code());
}
