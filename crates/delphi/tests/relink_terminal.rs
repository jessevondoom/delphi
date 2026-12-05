//! `delphi relink` through the binary (`specs/058` §23.3.2; amendment 058-A11 slice S2). Every run uses a temporary `--home`.
//!
//! - AC-10: without a terminal on stdin or stdout both forms refuse with exit 2 and write nothing; with one, `delphi relink` does not
//!   prompt, and prints the workspace, the old and new paths and the git remote.
//! - AC-23: a sandboxed seat that runs `script -q /dev/null delphi relink`, or is handed a terminal directly, changes neither registry
//!   nor the marker: the boundary is the sandbox, not the terminal check. Run on macOS; elsewhere it is recorded as not run.

mod common;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");

fn delphi(home: &Path, cwd: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(DELPHI);
    c.args(args).arg("--home").arg(home).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_HOME").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").env_remove("DELPHI_SEAT").current_dir(cwd);
    c
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// A home with workspace `w` and project `p` registered, moved to `p-new`, which is a git folder with an `origin` remote.
struct Moved {
    _t: tempfile::TempDir,
    base: PathBuf,
    home: PathBuf,
    old: PathBuf,
    new: PathBuf,
    id: String,
}

fn moved() -> Moved {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let home = base.join("home");
    let old = base.join("p");
    std::fs::create_dir_all(&old).unwrap();
    let o = delphi(&home, &base, &["init", "--non-interactive", "--workspace", "w"]).stdin(Stdio::null()).output().unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let o = delphi(&home, &base, &["project", "register", old.to_str().unwrap(), "--workspace", "w"]).stdin(Stdio::null()).output().unwrap();
    assert!(o.status.success(), "{}", text(&o.stderr));
    let marker: serde_json::Value = serde_json::from_slice(&std::fs::read(old.join(".delphi-project")).unwrap()).unwrap();
    let id = marker["project_id"].as_str().unwrap().to_string();
    let new = base.join("p-new");
    std::fs::rename(&old, &new).unwrap();
    std::fs::create_dir(new.join(".git")).unwrap();
    std::fs::write(new.join(".git/config"), "[remote \"origin\"]\n\turl = https://github.com/acme/p.git\n").unwrap();
    Moved { _t: t, base, home, old, new, id }
}

impl Moved {
    fn ws(&self) -> PathBuf {
        self.home.join("workspaces/w")
    }
    /// Both registries, the marker, and whether a journal or a lock was left.
    fn state(&self) -> (Vec<u8>, Vec<u8>, Vec<u8>, bool) {
        let ws = self.ws();
        (std::fs::read(ws.join("local/projects.json")).unwrap(), std::fs::read(ws.join("config.toml")).unwrap(), std::fs::read(self.new.join(".delphi-project")).unwrap(), ws.join("local/relink.journal.json").exists())
    }
}

/// Run with a pseudo-terminal as stdin and stdout; returns what the terminal showed, stderr and the exit code. Fails when the
/// command is still running after 30 seconds (it would be waiting for an answer).
fn at_terminal(mut cmd: Command) -> (String, String, Option<i32>) {
    use std::os::unix::io::FromRawFd;
    let (mut master, mut slave) = (0, 0);
    // SAFETY: openpty writes two descriptors this function then owns.
    assert_eq!(unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0, "openpty");
    let (mut master, slave) = unsafe { (std::fs::File::from_raw_fd(master), std::fs::File::from_raw_fd(slave)) };
    let mut child = {
        let out = slave.try_clone().unwrap();
        cmd.stdin(Stdio::from(slave)).stdout(Stdio::from(out)).stderr(Stdio::piped());
        let child = cmd.spawn().unwrap();
        drop(cmd);
        child
    };
    let reader = std::thread::spawn(move || {
        let (mut all, mut buf) = (Vec::new(), [0u8; 4096]);
        while let Ok(n) = master.read(&mut buf) {
            if n == 0 {
                break;
            }
            all.extend_from_slice(&buf[..n]);
        }
        all
    });
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            panic!("still running after 30s: it is waiting for an answer");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut err = String::new();
    child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
    (text(&reader.join().unwrap()), err, status.code())
}

/// specs/058 A11 AC-10 (R2, headless): without a terminal on stdin or on stdout, both forms refuse with exit 2 and write nothing.
#[test]
fn ac_10_without_a_terminal_both_forms_refuse_and_write_nothing() {
    let m = moved();
    let before = m.state();
    let cases: [(&[&str], &str); 2] = [(&["relink"], "delphi relink"), (&["project", "relink", m.id.as_str(), m.new.to_str().unwrap()], "delphi project relink")];
    for (args, who) in cases {
        let o: Output = delphi(&m.home, &m.new, args).stdin(Stdio::null()).output().unwrap();
        assert_eq!(o.status.code(), Some(2), "{who}");
        assert!(text(&o.stderr).contains("run `delphi relink` yourself, at a terminal; nothing was written"), "{who}: {}", text(&o.stderr));
        // A terminal on stdin alone is not enough: stdout is a pipe here.
        let (_, err, code) = at_terminal_stdin_only(delphi(&m.home, &m.new, args));
        assert_eq!(code, Some(2), "{who}: {err}");
        assert!(err.contains("at a terminal"), "{who}: {err}");
    }
    assert_eq!(m.state(), before, "nothing was written");
}

/// specs/058 A11 AC-10 (R2, headless): `delphi`, `delphi chat` and `delphi mcp` started without a terminal in a held folder write
/// nothing to either registry, nor to the marker.
#[test]
fn ac_10_delphi_chat_and_mcp_started_headless_in_a_held_folder_write_no_registry() {
    let m = moved();
    let _reap = common::DaemonReaper::new(&m.home);
    let before = m.state();
    for args in [&["--no-onboard"][..], &["chat", "--plain"], &["mcp"]] {
        let mut child = delphi(&m.home, &m.new, args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
        let now = m.state();
        assert_eq!((&now.0, &now.1, &now.2, now.3), (&before.0, &before.1, &before.2, before.3), "`delphi {}` wrote to a registry", args.join(" "));
    }
}

/// specs/058 A11 S2 (red-team P2-2): with a terminal but `DELPHI_SEAT=1`, the marker every command of Delphi's own seats carries,
/// both forms refuse and write nothing. A confirmation, not the boundary: a command can unset it.
#[test]
fn a_seat_with_a_terminal_is_refused_by_its_marker() {
    let m = moved();
    let before = m.state();
    for args in [&["relink"][..], &["project", "relink", m.id.as_str(), m.new.to_str().unwrap()]] {
        let mut c = delphi(&m.home, &m.new, args);
        c.env("DELPHI_SEAT", "1");
        let (_, err, code) = at_terminal(c);
        assert_eq!(code, Some(2), "{err}");
        assert!(err.contains("run `delphi relink` yourself, at a terminal"), "{err}");
    }
    assert_eq!(m.state(), before);
}

fn at_terminal_stdin_only(mut cmd: Command) -> (String, String, Option<i32>) {
    use std::os::unix::io::FromRawFd;
    let (mut master, mut slave) = (0, 0);
    // SAFETY: as in `at_terminal`.
    assert_eq!(unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0, "openpty");
    let (master, slave) = unsafe { (std::fs::File::from_raw_fd(master), std::fs::File::from_raw_fd(slave)) };
    let o = cmd.stdin(Stdio::from(slave)).output().unwrap();
    drop(master);
    (text(&o.stdout), text(&o.stderr), o.status.code())
}

/// specs/058 A11 AC-10 (R2) and the relink output of §23.3.2 step 6: at a terminal, `delphi relink` asks nothing, relinks, and prints
/// the workspace, the old and new paths and the git `origin` remote; run again, there is nothing to do.
#[test]
fn ac_10_at_a_terminal_relink_does_not_prompt_and_names_the_workspace_paths_and_remote() {
    let m = moved();
    let (shown, err, code) = at_terminal(delphi(&m.home, &m.new, &["relink"]));
    assert_eq!(code, Some(0), "{shown}{err}");
    let line = format!("relinked project p ({}) in workspace w: {} -> {}", m.id, m.old.display(), m.new.display());
    assert!(shown.contains(&line), "{shown}");
    assert!(shown.contains("git remote origin: https://github.com/acme/p.git"), "{shown}");
    assert!(!shown.contains("[y/N]"), "no prompt: {shown}");
    let registry = std::fs::read_to_string(m.ws().join("local/projects.json")).unwrap();
    assert!(registry.contains(&format!("\"root\": \"{}\"", m.new.display())), "{registry}");
    let (shown, _, code) = at_terminal(delphi(&m.home, &m.new, &["relink"]));
    assert_eq!(code, Some(0));
    assert!(shown.contains("nothing to do"), "{shown}");
    // The long form at a terminal refuses a copy with exit 2, and writes nothing.
    let copy = m.base.join("copy");
    std::fs::create_dir(&copy).unwrap();
    std::fs::copy(m.new.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
    let before = m.state();
    let (_, err, code) = at_terminal(delphi(&m.home, &m.base, &["project", "relink", &m.id, copy.to_str().unwrap()]));
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("is a copy") && err.contains("delphi project clone"), "{err}");
    assert_eq!(m.state(), before);
}

/// specs/058 A11 AC-23 (R11): a sandboxed seat in the moved folder, which may read the whole tree but write only its own folder,
/// runs `script -q /dev/null delphi relink`, and is also handed a terminal directly. Neither registry nor the marker changes.
#[test]
fn ac_23_a_sandboxed_seat_with_a_terminal_writes_nothing() {
    if !cfg!(target_os = "macos") {
        eprintln!("specs/058 A11 AC-23: NOT RUN (the seat sandbox check runs on macOS)");
        return;
    }
    let Ok(sandbox) = delphi_sandbox::Sandbox::detect() else {
        common::skip_or_fail("sandbox", "specs/058 A11 AC-23: NOT RUN (no OS sandbox on this machine)");
        return;
    };
    let m = moved();
    let before = m.state();
    let bin_dir = Path::new(DELPHI).parent().unwrap().canonicalize().unwrap();
    let mut spec = delphi_sandbox::SandboxSpec::new();
    spec.worktree = Some(m.new.clone());
    spec.read_only.push(bin_dir);
    spec.read_only.push(m.base.clone());
    spec.env = [("HOME", m.base.join("seat-home").to_string_lossy().into_owned()), ("PATH", "/usr/bin:/bin".into()), ("TERM", "xterm".into())].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let home = m.home.to_string_lossy().into_owned();
    // 1. `script` allocates the terminal itself.
    let mut c = sandbox.command(&spec, "/usr/bin/script", ["-q", "/dev/null", DELPHI, "relink", "--home", home.as_str()]).unwrap();
    c.current_dir(&m.new).stdin(Stdio::null());
    let o = c.output().unwrap();
    assert!(!o.status.success() || !text(&o.stdout).contains("relinked project"), "{}{}", text(&o.stdout), text(&o.stderr));
    assert_eq!(m.state(), before, "script: nothing changed ({}{})", text(&o.stdout), text(&o.stderr));
    // 2. The seat is handed a terminal on stdin and stdout.
    let mut c = sandbox.command(&spec, DELPHI, ["relink", "--home", home.as_str()]).unwrap();
    c.current_dir(&m.new);
    let (shown, err, code) = at_terminal(c);
    assert_ne!(code, Some(0), "{shown}{err}");
    assert_eq!(m.state(), before, "a terminal: nothing changed ({shown}{err})");
    // The seat got past the terminal check: what stopped it is the sandbox (it could not take the registry lock), not the terminal.
    assert!(!err.contains("at a terminal") && err.contains("lock"), "{err}");
    eprintln!("specs/058 A11 AC-23: run; the terminal case refused with: {}", err.trim());
}

/// specs/058 A11 AC-24 (§23.3.3): `delphi project scope` in a moved project's folder shows the operator's line, with the old path and
/// `delphi relink`, even though the folder's own workspace (the default one) was never initialized; after the relink it shows the
/// project again. A copy is pointed to `delphi project clone`.
#[test]
fn ac_24_project_scope_shows_the_held_line_and_the_fix() {
    let m = moved();
    let o = delphi(&m.home, &m.new, &["project", "scope"]).stdin(Stdio::null()).output().unwrap();
    let out = text(&o.stdout);
    assert!(o.status.success(), "{out}{}", text(&o.stderr));
    assert!(out.contains("Project: none (held: moved)"), "{out}");
    assert!(out.contains(&format!("project p isn't at {}: run `delphi relink` in its new folder", m.old.display())), "{out}");
    let o = delphi(&m.home, &m.new, &["project", "scope", "--workspace", "w"]).stdin(Stdio::null()).output().unwrap();
    assert!(text(&o.stdout).contains("run `delphi relink` in its new folder"), "{}", text(&o.stdout));

    // A copy of the relinked project.
    let (shown, err, code) = at_terminal(delphi(&m.home, &m.new, &["relink"]));
    assert_eq!(code, Some(0), "{shown}{err}");
    let o = delphi(&m.home, &m.new, &["project", "scope", "--workspace", "w"]).stdin(Stdio::null()).output().unwrap();
    assert!(text(&o.stdout).contains(&format!("Root: {}", m.new.display())), "{}", text(&o.stdout));
    let copy = m.base.join("p-copy");
    std::fs::create_dir(&copy).unwrap();
    std::fs::copy(m.new.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
    let o = delphi(&m.home, &copy, &["project", "scope", "--workspace", "w"]).stdin(Stdio::null()).output().unwrap();
    let out = text(&o.stdout);
    assert!(out.contains(&format!("this folder is a copy of project p (still at {}): run `delphi project clone` here", m.new.display())), "{out}");
}
