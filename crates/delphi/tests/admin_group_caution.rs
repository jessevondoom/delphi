//! Spec 074 §13.2 (U3e), AC-U3e-5: when the launch path resolves through a folder only the macOS `admin` group may write,
//! `delphi connect <host> --status`, `delphi mcp --check <host>` and `delphi doctor` show §13.2's caution, not an unsafe verdict.

#![cfg(target_os = "macos")]

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A user home whose `~/.local/bin/delphi` links into `<tmp>/Caskroom`, a `0775` folder of group id 80. `None` where this account
/// cannot give a folder that group (it is not in `admin`).
fn fixture(t: &tempfile::TempDir) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let root = std::fs::canonicalize(t.path()).unwrap();
    let cask = root.join("Caskroom");
    std::fs::create_dir_all(&cask).unwrap();
    let exe = cask.join("delphi");
    std::fs::write(&exe, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    if std::os::unix::fs::chown(&cask, None, Some(80)).is_err() || std::fs::metadata(&cask).unwrap().gid() != 80 {
        return None;
    }
    std::fs::set_permissions(&cask, std::fs::Permissions::from_mode(0o775)).unwrap();
    let home = root.join("home");
    std::fs::create_dir_all(home.join(".local/bin")).unwrap();
    std::os::unix::fs::symlink(&exe, home.join(".local/bin/delphi")).unwrap();
    let dhome = root.join("dhome");
    std::fs::create_dir_all(&dhome).unwrap();
    Some((home, dhome, cask))
}

fn run(home: &Path, dhome: &Path, args: &[&str]) -> String {
    let o = Command::new(DELPHI)
        .args(args)
        .env("HOME", home)
        .env("DELPHI_HOME", dhome)
        .env_remove("DELPHI_WORKSPACE")
        .env_remove("DELPHI_INSTALL_DIR")
        .stdin(Stdio::null())
        .current_dir(home)
        .output()
        .unwrap();
    text(&o)
}

#[test]
fn ac_u3e_5_status_mcp_check_and_doctor_show_the_admin_caution() {
    let t = tempfile::tempdir().unwrap();
    let Some((home, dhome, cask)) = fixture(&t) else {
        eprintln!("skipped: this account cannot give a folder group id 80");
        return;
    };
    let caution = format!("caution: {} is writable by the admin group (Homebrew's default): any administrator account on this Mac can change the program Delphi runs here, without a password", cask.display());
    let dh = dhome.display().to_string();
    // Doctor reads a workspace: make one, as the other command-line tests do.
    let proj = home.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    Command::new("git").args(["init", "-q"]).current_dir(&proj).status().unwrap();
    let init = run(&home, &dhome, &["init", "--non-interactive", "--workspace", "w", "--project", &proj.display().to_string(), "--home", &dh]);
    assert!(!init.contains("error"), "{init}");
    for (what, out) in [
        ("connect --status", run(&home, &dhome, &["connect", "claude-code", "--status"])),
        ("mcp --check", run(&home, &dhome, &["mcp", "--check", "claude-code"])),
        ("doctor", run(&home, &dhome, &["doctor", "--workspace", "w", "--home", &dh])),
    ] {
        assert!(out.contains(&caution), "{what} shows the caution:\n{out}");
        assert!(!out.contains("writable by group or others"), "{what} gives no unsafe verdict:\n{out}");
        assert!(!out.contains("launchable: no") && !out.contains("Launchable: no"), "{what}:\n{out}");
    }
}
