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
    c.args(args)
        .arg("--home")
        .arg(&f.home)
        .current_dir(cwd)
        .stdin(Stdio::null());
    c.env("HOME", &f.user)
        .env_remove("DELPHI_WORKSPACE")
        .env_remove("DELPHI_HOME")
        .env_remove("DELPHI_PROJECT_DIR")
        .env_remove("DELPHI_SEAT")
        .env_remove("DELPHI_BRIDGE_SOCKET")
        .env_remove("DELPHI_BRIDGE_TOKEN")
        .env_remove("COPILOT_PROJECT_DIR")
        .env_remove("CLAUDE_PROJECT_DIR");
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
    let (a, b) = (
        base.join("SENTINEL_PROJ_ALPHA"),
        base.join("SENTINEL_PROJ_BETA"),
    );
    for d in [&user, &a, &b] {
        std::fs::create_dir_all(d).unwrap();
    }
    for d in [&a, &b] {
        assert!(Command::new("git")
            .args(["init", "-q"])
            .current_dir(d)
            .status()
            .unwrap()
            .success());
    }
    let f = Fixture {
        _t: t,
        home,
        user,
        a,
        b,
    };
    let o = run(
        &f,
        &base,
        &[
            "init",
            "--non-interactive",
            "--workspace",
            "w",
            "--project",
            f.a.to_str().unwrap(),
        ],
        &[],
        false,
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let o = run(
        &f,
        &base,
        &[
            "project",
            "register",
            f.b.to_str().unwrap(),
            "--workspace",
            "w",
        ],
        &[],
        false,
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    f
}

fn both(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn check(f: &Fixture, cwd: &Path, env: &[(&str, &str)], seat: bool) -> Output {
    run(
        f,
        cwd,
        &["mcp", "--check", "claude-code", "--workspace", "w"],
        env,
        seat,
    )
}

#[test]
fn a5_check_project_block_prints_no_name_or_path() {
    let f = fixture();
    let base = f.a.parent().unwrap().to_str().unwrap().to_string();
    for seat in [false, true] {
        for env in [
            vec![],
            vec![("DELPHI_PROJECT_DIR", f.b.to_str().unwrap())],
            vec![("DELPHI_PROJECT_DIR", "/SENTINEL_NOWHERE")],
        ] {
            let o = check(&f, &f.a, &env, seat);
            let text = both(&o);
            assert!(
                text.contains("project:") && text.contains("server: source"),
                "{text}"
            );
            // Everything from the block's header to its last line.
            let block: String = text
                .lines()
                .skip_while(|l| *l != "project:")
                .take_while(|l| l.starts_with("project:") || l.starts_with("  "))
                .collect::<Vec<_>>()
                .join("\n");
            for bad in ["SENTINEL", base.as_str(), "ALPHA", "BETA"] {
                assert!(
                    !block.contains(bad),
                    "seat={seat} env={env:?}: {bad} in\n{block}"
                );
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
    for (cwd, env) in [
        (&f.a, vec![("DELPHI_PROJECT_DIR", f.b.to_str().unwrap())]),
        (&f.a, vec![("DELPHI_PROJECT_DIR", "/SENTINEL_NOWHERE")]),
        (&f.user, vec![]),
        (&f.b, vec![("DELPHI_PROJECT_DIR", "relative")]),
    ] {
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
    let o = check(
        &f,
        &f.a,
        &[("DELPHI_PROJECT_DIR", f.b.to_str().unwrap())],
        false,
    );
    assert!(both(&o).contains(MISMATCH), "{}", both(&o));
    assert_eq!(o.status.code(), plain.status.code());
}

/// The `server:` line of a `--check` run.
fn server_line(o: &Output) -> String {
    both(o)
        .lines()
        .find(|l| l.trim_start().starts_with("server:"))
        .unwrap_or_else(|| panic!("no server line:\n{}", both(o)))
        .trim()
        .to_string()
}

/// Parity with startup (P1-1): the workspace is chosen from a valid named folder, as `delphi mcp` chooses it, not from the terminal folder.
#[test]
fn a5_check_parity_a_project_registered_only_in_workspace_b() {
    let f = fixture();
    let base = f.a.parent().unwrap().to_path_buf();
    let c = base.join("proj-c");
    std::fs::create_dir_all(&c).unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&c)
        .status()
        .unwrap()
        .success());
    let o = run(
        &f,
        &base,
        &[
            "init",
            "--non-interactive",
            "--workspace",
            "w2",
            "--project",
            c.to_str().unwrap(),
        ],
        &[],
        false,
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let o = run(
        &f,
        &base,
        &[
            "project",
            "register",
            c.to_str().unwrap(),
            "--workspace",
            "w2",
        ],
        &[],
        false,
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // From the (non-git) user folder, with no --workspace: only the named folder can choose the workspace.
    let by_env = run(
        &f,
        &f.user,
        &["mcp", "--check", "claude-code"],
        &[("DELPHI_PROJECT_DIR", c.to_str().unwrap())],
        false,
    );
    assert_eq!(
        server_line(&by_env),
        "server: source env; admission project",
        "{}",
        both(&by_env)
    );
    let by_flag = run(
        &f,
        &f.user,
        &[
            "mcp",
            "--check",
            "claude-code",
            "--cwd",
            c.to_str().unwrap(),
        ],
        &[],
        false,
    );
    assert_eq!(
        server_line(&by_flag),
        "server: source flag; admission project",
        "{}",
        both(&by_flag)
    );
    // The launch folder in B (a project of workspace w) with the named folder in w2: the named source still decides, as at startup.
    let launch_a = run(
        &f,
        &f.b,
        &["mcp", "--check", "claude-code"],
        &[("DELPHI_PROJECT_DIR", c.to_str().unwrap())],
        false,
    );
    assert_eq!(
        server_line(&launch_a),
        "server: source env; admission project",
        "{}",
        both(&launch_a)
    );
    // The hook picks its workspace from its own cwd (B, in w): it resolves B there, the server resolves C in w2, so they differ.
    assert!(
        both(&launch_a).contains("hooks: project"),
        "{}",
        both(&launch_a)
    );
    assert!(both(&launch_a).contains(MISMATCH), "{}", both(&launch_a));
}

/// Parity with startup (P1-1): a non-UTF-8 `DELPHI_PROJECT_DIR` is a refused named source, never dropped.
#[test]
fn a5_check_parity_non_utf8_env_is_refused_not_dropped() {
    use std::os::unix::ffi::OsStrExt;
    let f = fixture();
    let mut bytes = f.b.as_os_str().as_bytes().to_vec();
    bytes.push(0xFF);
    let bad = std::ffi::OsStr::from_bytes(&bytes);
    let mut c = Command::new(DELPHI);
    c.args([
        "mcp",
        "--check",
        "claude-code",
        "--workspace",
        "w",
        "--home",
    ])
    .arg(&f.home)
    .current_dir(&f.a)
    .stdin(Stdio::null());
    c.env("HOME", &f.user)
        .env_remove("DELPHI_WORKSPACE")
        .env_remove("DELPHI_HOME")
        .env("DELPHI_PROJECT_DIR", bad);
    let o = c.output().unwrap();
    assert_eq!(
        server_line(&o),
        "server: source env; admission home (not_admitted)",
        "{}",
        both(&o)
    );
}

/// `--check` with the home given by `DELPHI_HOME` (so the last argument is whatever the test puts last), and `--cwd` raw.
fn check_raw(f: &Fixture, cwd: &Path, args: &[std::ffi::OsString]) -> Output {
    let mut c = Command::new(DELPHI);
    c.args(args).current_dir(cwd).stdin(Stdio::null());
    c.env("HOME", &f.user)
        .env("DELPHI_HOME", &f.home)
        .env_remove("DELPHI_WORKSPACE")
        .env_remove("DELPHI_PROJECT_DIR")
        .env_remove("COPILOT_PROJECT_DIR")
        .env_remove("CLAUDE_PROJECT_DIR");
    c.output().unwrap()
}

/// Parity with startup (P1-1): a `--cwd` that is truly the last argument is supplied-but-empty, which is refused, never absent.
#[test]
fn a5_check_parity_a_trailing_cwd_is_refused_not_absent() {
    let f = fixture();
    let args: Vec<std::ffi::OsString> =
        ["mcp", "--check", "claude-code", "--workspace", "w", "--cwd"]
            .iter()
            .map(Into::into)
            .collect();
    let o = check_raw(&f, &f.a, &args);
    assert_eq!(args.last().unwrap(), "--cwd");
    assert_eq!(
        server_line(&o),
        "server: source flag; admission home (not_admitted)",
        "{}",
        both(&o)
    );
}

/// Parity with startup (P1-1): a non-UTF-8 `--cwd` value is a refused named source; the binary does not panic.
#[test]
fn a5_check_parity_a_non_utf8_cwd_flag_is_refused_not_a_panic() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let f = fixture();
    let mut bytes = f.b.as_os_str().as_bytes().to_vec();
    bytes.push(0xFF);
    let mut args: Vec<std::ffi::OsString> =
        ["mcp", "--check", "claude-code", "--workspace", "w", "--cwd"]
            .iter()
            .map(Into::into)
            .collect();
    args.push(std::ffi::OsString::from_vec(bytes));
    let o = check_raw(&f, &f.a, &args);
    assert!(!both(&o).contains("panicked"), "{}", both(&o));
    assert_eq!(
        server_line(&o),
        "server: source flag; admission home (not_admitted)",
        "{}",
        both(&o)
    );
}

/// A non-UTF-8 argument is rejected before dispatch, never rewritten to a `\u{FFFD}` path: `init --home <bad>` creates nothing anywhere.
#[test]
fn non_utf8_home_is_rejected_not_rewritten() {
    use std::os::unix::ffi::OsStringExt;
    let f = fixture();
    let work = f.user.join("cwdroot");
    std::fs::create_dir_all(&work).unwrap();
    let mut bad = b"bad-home-".to_vec();
    bad.push(0xFF);
    let mut args: Vec<std::ffi::OsString> =
        ["init", "--non-interactive", "--workspace", "x", "--home"]
            .iter()
            .map(Into::into)
            .collect();
    args.push(std::ffi::OsString::from_vec(bad));
    let o = Command::new(DELPHI)
        .args(&args)
        .current_dir(&work)
        .env("HOME", &f.user)
        .env_remove("DELPHI_HOME")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", both(&o));
    assert!(both(&o).contains("not valid UTF-8"), "{}", both(&o));
    let names: Vec<_> = std::fs::read_dir(&work)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert!(
        names.is_empty(),
        "the replacement-character path was created: {names:?}"
    );
    assert!(!work.join("bad-home-\u{FFFD}").exists());
}

fn bad_bytes(base: &Path) -> std::ffi::OsString {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let mut v = base.as_os_str().as_bytes().to_vec();
    v.push(0xFF);
    std::ffi::OsString::from_vec(v)
}

/// Only the effective (first) `--cwd` value is read raw. A later `--cwd` with a non-UTF-8 value would be ignored, so it is rejected.
#[test]
fn a_duplicate_cwd_with_a_non_utf8_value_is_rejected() {
    let f = fixture();
    let mut args: Vec<std::ffi::OsString> =
        ["mcp", "--check", "claude-code", "--workspace", "w", "--cwd"]
            .iter()
            .map(Into::into)
            .collect();
    args.push(f.b.as_os_str().to_owned());
    args.push("--cwd".into());
    args.push(bad_bytes(&f.b));
    let o = check_raw(&f, &f.a, &args);
    assert_eq!(o.status.code(), Some(2), "{}", both(&o));
    assert!(both(&o).contains("not valid UTF-8"), "{}", both(&o));
    // The first one, the effective one, is still read raw (and refused by detection) as before.
    let mut args: Vec<std::ffi::OsString> =
        ["mcp", "--check", "claude-code", "--workspace", "w", "--cwd"]
            .iter()
            .map(Into::into)
            .collect();
    args.push(bad_bytes(&f.b));
    args.push("--cwd".into());
    args.push(f.b.as_os_str().to_owned());
    let o = check_raw(&f, &f.a, &args);
    assert_eq!(
        server_line(&o),
        "server: source flag; admission home (not_admitted)",
        "{}",
        both(&o)
    );
}

/// A mode that never reads `--cwd` rejects a non-UTF-8 value after it, rather than ignoring it.
#[test]
fn a_mode_that_does_not_read_cwd_rejects_a_non_utf8_value() {
    let f = fixture();
    for mode in [
        vec!["mcp", "--print-claude-md"],
        vec!["mcp", "--print-config", "claude-code"],
    ] {
        let mut args: Vec<std::ffi::OsString> = mode.iter().map(Into::into).collect();
        args.push("--cwd".into());
        args.push(bad_bytes(&f.b));
        let o = check_raw(&f, &f.a, &args);
        assert_eq!(o.status.code(), Some(2), "{mode:?}: {}", both(&o));
        assert!(
            both(&o).contains("not valid UTF-8"),
            "{mode:?}: {}",
            both(&o)
        );
    }
}

/// Modes that return before startup and `--check` (`--hook`, `--statusline`, `--hooks`, `--enable`) never read `--cwd`, alone or with
/// `--check`: a non-UTF-8 value after it is rejected, not ignored.
#[test]
fn the_early_modes_reject_a_non_utf8_cwd_value_even_with_check() {
    let f = fixture();
    for mode in [
        vec!["--hook", "claude-code"],
        vec!["--statusline"],
        vec!["--hooks", "on"],
        vec!["--enable", "on"],
    ] {
        for with_check in [false, true] {
            let mut args: Vec<std::ffi::OsString> = vec!["mcp".into()];
            args.extend(mode.iter().map(Into::into));
            if with_check {
                args.extend(["--check", "claude-code"].iter().map(Into::into));
            }
            args.push("--cwd".into());
            args.push(bad_bytes(&f.b));
            let o = check_raw(&f, &f.a, &args);
            assert_eq!(
                o.status.code(),
                Some(2),
                "{mode:?} check={with_check}: {}",
                both(&o)
            );
            assert!(
                both(&o).contains("not valid UTF-8"),
                "{mode:?} check={with_check}: {}",
                both(&o)
            );
        }
    }
}
