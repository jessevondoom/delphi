//! Start, on a workspace's card in the list (spec 138a §2.6, slice W1): the window's one way to start a daemon, and this app's one
//! process-start site that is not a read or a hand-off to the system opener (`crates/delphi/tests/spawn_sites.toml`).
//!
//! * **What runs** is the installed `delphi`, found as `delphi daemon where` is found ([`crate::locate::candidates`]), with
//!   `daemon start --workspace=<name>`, and `--home=<home>` when the home is not `~/.delphi`. Each is one `--flag=value`
//!   argument, so a name that begins with `-` is never read as a flag, and the vector is handed to the program as it is: no shell.
//! * **What the window names** is a hash from the list it was given. The name, the home and the program are looked up here, from
//!   the files of the Delphi home; nothing the window sends becomes an argument.
//! * **What the child gets**: this app's own environment, untouched (spec 137 §4.1 item 6: a start with no terminal), no terminal, a
//!   closed standard input, and `/` as its folder. The app adds no variable, and in particular no app key, key path or key material
//!   (AC-13). `delphi daemon start` does the rest: the service manager, the attempt, readiness and rollback (spec 137 §4.2).
//! * **Who sees the button**: every workspace with no running daemon, in a home this app holds a paired key for (OD-5). No grant is
//!   checked, since there is no daemon to check one and starting a daemon is within the operator's own reach (137 §2).

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::locate::{Workspace, WorkspaceList};

/// The states of a row with no running daemon: a folder nothing runs in, and a daemon that left its presence file behind.
pub const STARTABLE: [&str; 2] = ["not running", "stopped"];

/// How long the window waits for `delphi daemon start`, which waits for readiness itself (its own limit is shorter).
pub const WAIT: Duration = Duration::from_secs(120);

/// The most of the starter's message the window is shown, in characters (its last lines: the reason and the log path).
pub const MESSAGE_MAX: usize = 1_500;

/// The arguments Start passes (spec 138a §2.6 item 1, AC-13): `daemon start --workspace=<name>`, and `--home=<home>` when `home` is
/// not `default_home`. Each value is one argument; nothing is quoted, because no shell reads them.
pub fn argv(name: &str, home: &Path, default_home: Option<&Path>) -> Vec<OsString> {
    let mut v: Vec<OsString> = vec!["daemon".into(), "start".into(), format!("--workspace={name}").into()];
    if default_home != Some(home) {
        let mut h = OsString::from("--home=");
        h.push(home.as_os_str());
        v.push(h);
    }
    v
}

/// Whether this app holds a paired key for `home`: a key file in the form the app writes (spec 120 §12, `<home>/app/key.json`).
pub fn paired(home: &Path) -> bool {
    use crate::key::KeyStore;
    matches!(crate::key::FileStore::under(home).load(), Ok(Some(_)))
}

/// The row of `list` that `hash` names, when it is one Start may start: no running daemon, inside `<home>/workspaces/` (it has a
/// selector), and a name of one plain path component.
pub fn startable<'a>(list: &'a WorkspaceList, hash: &str) -> Result<&'a Workspace, String> {
    let w = list.workspaces.iter().find(|w| w.hash == hash).ok_or("that is not a workspace in the list this window was given")?;
    if !STARTABLE.contains(&w.state) {
        return Err(format!("{} is {}; only a workspace with no running daemon can be started", w.name, w.state));
    }
    if w.selector.is_none() || w.name.is_empty() || w.name.contains('/') || w.name.contains('\0') || w.name == "." || w.name == ".." {
        return Err("that workspace is not in the home's workspaces folder, so no command names it; start it in a terminal".into());
    }
    Ok(w)
}

/// The installed `delphi`: the first runnable file of the places `delphi daemon where` is looked for.
pub fn program() -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let user_home = std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    crate::locate::candidates(user_home.as_deref()).into_iter().find(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// The command Start runs: `exe` with `args`, a closed standard input, `/` as its folder, and nothing added to the environment.
pub fn command(exe: &Path, args: &[OsString]) -> Command {
    // The one process this file starts (spawn_sites.toml, spec 138a §2.6).
    let mut cmd = Command::new(exe);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).current_dir("/");
    cmd
}

/// Text from the starter, as the window is shown it: control characters other than line ends dropped, and only the last
/// [`MESSAGE_MAX`] characters kept.
pub fn shown(text: &str) -> String {
    let clean: String = text.chars().filter(|c| *c == '\n' || !(c.is_control() || matches!(*c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))).collect();
    let clean = clean.trim();
    let n = clean.chars().count();
    if n <= MESSAGE_MAX {
        clean.to_string()
    } else {
        format!("…{}", clean.chars().skip(n - MESSAGE_MAX).collect::<String>())
    }
}

/// Run `cmd` and wait up to `wait`: `Ok` with what it printed when it exits with 0, else `Err` with the starter's own message (its
/// standard error, else its output) or why it could not be run. A starter still running at the limit is stopped.
pub fn run(mut cmd: Command, wait: Duration) -> Result<String, String> {
    let mut child = cmd.spawn().map_err(|e| format!("delphi could not be run: {e}"))?;
    // A daemon started with `setsid` may keep the pipes open after the starter exits, so each is read on its own thread and only
    // briefly waited for.
    let reader = |pipe: Option<Box<dyn Read + Send>>| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut got = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.by_ref().take(64 * 1024).read_to_end(&mut got);
            }
            let _ = tx.send(String::from_utf8_lossy(&got).into_owned());
        });
        rx
    };
    let out = reader(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = reader(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let deadline = Instant::now() + wait;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("delphi daemon start did not finish in {} seconds; `delphi daemon status` in a terminal says where it got to", wait.as_secs()));
            }
            Err(e) => return Err(format!("delphi daemon start could not be waited for: {e}")),
        }
    };
    let take = |rx: std::sync::mpsc::Receiver<String>| rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default();
    let (out, err) = (take(out), take(err));
    if status.success() {
        return Ok(shown(&out));
    }
    let said = shown(if err.trim().is_empty() { &out } else { &err });
    Err(if said.is_empty() { format!("delphi daemon start failed ({status})") } else { said })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locate::Workspace;

    fn row(name: &str, state: &'static str, selector: bool) -> Workspace {
        Workspace { hash: format!("h-{name}"), name: name.into(), state, path: format!("/h/workspaces/{name}"), version: None, needs_you: None, running: None, started_from: None, pid: None, selector: selector.then(|| format!("--workspace {name}")), command: None }
    }

    fn list(rows: Vec<Workspace>) -> WorkspaceList {
        WorkspaceList { home: "/h".into(), workspaces: rows, not_shown: 0, overflow: None }
    }

    /// A stand-in `delphi`: it writes each argument it was given, one per line with a NUL after it, and its environment, then exits
    /// with `code` after printing `said` on its standard error.
    fn stand_in(dir: &Path, code: i32, said: &str) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let log = dir.join("argv");
        let exe = dir.join("delphi");
        let script = format!("#!/bin/sh\nfor a in \"$@\"; do printf '%s\\0' \"$a\"; done > '{log}'\nenv > '{log}.env'\nprintf '%s' '{said}' >&2\nexit {code}\n", log = log.display());
        std::fs::write(&exe, script).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        (exe, log)
    }

    fn args_of(log: &Path) -> Vec<String> {
        std::fs::read(log).unwrap().split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8(a.to_vec()).unwrap()).collect()
    }

    /// Spec 138a AC-13: Start runs `delphi` with exactly `daemon start --workspace=<name>` (and `--home=<home>` off the default home),
    /// with no shell; a name holding spaces, quotes, `$`, a backtick or a leading `-` reaches the starter as one argument, unchanged.
    #[test]
    fn spec_138a_ac_13_start_passes_hostile_names_as_single_arguments() {
        let tmp = tempfile::tempdir().unwrap();
        let (exe, log) = stand_in(tmp.path(), 0, "");
        let default = Path::new("/srv/o/.delphi");
        for name in ["research", "my notes", "it's", "a\"b", "$HOME", "$(touch pwned)", "`id`", "-rf", "--home=/tmp/x", "x; rm -rf /", "tab\there", "ünï"] {
            assert_eq!(run(command(&exe, &argv(name, default, Some(default))), WAIT), Ok(String::new()), "{name:?}");
            assert_eq!(args_of(&log), vec!["daemon".to_string(), "start".into(), format!("--workspace={name}")], "{name:?}");
        }
        assert!(!tmp.path().join("pwned").exists() && !Path::new("/pwned").exists(), "nothing was read by a shell");
        // Off the default home, the home is one more argument of the same form, also unquoted.
        let odd = tmp.path().join("my home's $x");
        run(command(&exe, &argv("-dash", &odd, Some(default))), WAIT).unwrap();
        assert_eq!(args_of(&log), vec!["daemon".to_string(), "start".into(), "--workspace=-dash".into(), format!("--home={}", odd.display())]);
        assert_eq!(argv("r", default, None).len(), 4, "with no default home known, the home is always named");
    }

    /// Spec 138a §2.6 item 3, AC-13: the child gets this app's environment as it is. The command sets no variable of its own, so no
    /// key, key path or key material can reach the starter from here.
    #[test]
    fn spec_138a_ac_13_the_app_adds_nothing_to_the_childs_environment() {
        let cmd = command(Path::new("/usr/local/bin/delphi"), &argv("w", Path::new("/h"), None));
        assert_eq!(cmd.get_envs().count(), 0, "no variable is set or removed by the app");
        assert_eq!(cmd.get_current_dir(), Some(Path::new("/")));
        assert_eq!(cmd.get_program(), "/usr/local/bin/delphi");
        // And in a real run: the stand-in sees the same environment as this process, with nothing about the app key in it.
        let tmp = tempfile::tempdir().unwrap();
        let (exe, log) = stand_in(tmp.path(), 0, "");
        run(command(&exe, &argv("w", Path::new("/h"), None)), WAIT).unwrap();
        let env = std::fs::read_to_string(log.with_extension("env")).unwrap();
        assert!(!env.lines().any(|l| l.contains("key.json") || l.starts_with("DELPHI_APP")), "{env}");
    }

    /// Spec 138a §2.6 item 4, AC-13: a refused or failed start shows the starter's own message; a start that runs too long is stopped.
    #[test]
    fn spec_138a_ac_13_a_refused_start_shows_the_starters_message() {
        let tmp = tempfile::tempdir().unwrap();
        let (exe, _) = stand_in(tmp.path(), 1, "delphi daemon start: the attempt never became ready; rolled back. Log: /h/logs/daemon.log");
        let said = run(command(&exe, &argv("w", Path::new("/h"), None)), WAIT).unwrap_err();
        assert_eq!(said, "delphi daemon start: the attempt never became ready; rolled back. Log: /h/logs/daemon.log");
        let other = tempfile::tempdir().unwrap();
        let (quiet, _) = stand_in(other.path(), 4, "");
        assert!(run(command(&quiet, &[]), WAIT).unwrap_err().contains("failed"));
        let slow = tmp.path().join("slow");
        std::fs::write(&slow, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&slow, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let t = Instant::now();
        assert!(run(command(&slow, &[]), Duration::from_millis(300)).unwrap_err().contains("did not finish"));
        assert!(t.elapsed() < Duration::from_secs(10));
        assert!(run(command(&tmp.path().join("missing"), &[]), WAIT).unwrap_err().contains("could not be run"));
        // Control and bidirectional characters never reach the window; a long message keeps its end.
        assert_eq!(shown("a\u{1b}[31mb\u{202e}c\nd\u{7}"), "a[31mbc\nd");
        let long = format!("{}END", "x".repeat(5_000));
        assert!(shown(&long).ends_with("END") && shown(&long).chars().count() == MESSAGE_MAX + 1);
    }

    /// Spec 138a §2.6 items 1 and 5: only a row with no running daemon, inside the home's workspaces folder, is started; a running
    /// one, one outside the home and a hash not in the list are refused.
    #[test]
    fn spec_138a_ac_13_only_a_workspace_with_no_running_daemon_is_started() {
        let mut idle = row("calm", "idle", true);
        idle.pid = Some(41);
        let l = list(vec![row("notes", "not running", true), row("old", "stopped", true), idle, row("far", "not running", false), row("cut", "not checked", true), row("x", "older daemon", true)]);
        assert_eq!(startable(&l, "h-notes").unwrap().name, "notes");
        assert_eq!(startable(&l, "h-old").unwrap().name, "old");
        for h in ["h-calm", "h-far", "h-cut", "h-x", "h-none", ""] {
            assert!(startable(&l, h).is_err(), "{h}");
        }
    }

    /// Spec 138a §2.6 item 5: the button is for a home this app holds a paired key for: a key file in the app's own form.
    #[test]
    fn spec_138a_ac_13_a_home_is_paired_when_it_holds_the_apps_key() {
        use crate::key::{AppKey, FileStore, KeyStore};
        let tmp = tempfile::tempdir().unwrap();
        assert!(!paired(tmp.path()));
        FileStore::under(tmp.path()).save(&AppKey::new("app-7f3a2b", [7u8; 32]).unwrap()).unwrap();
        assert!(paired(tmp.path()));
        std::fs::write(tmp.path().join("app/key.json"), "not a key").unwrap();
        assert!(!paired(tmp.path()), "a file that is not a key is no pairing");
    }

    /// Spec 138a §2.6 item 2: the gate file lists this file's one start, class `self`, with the clause naming exactly the arguments
    /// [`argv`] builds.
    #[test]
    fn spec_138a_ac_13_the_gate_file_names_this_start_and_its_arguments() {
        let list = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/delphi/tests/spawn_sites.toml")).unwrap();
        let entry = list.split("[[site]]").find(|s| s.contains("file = \"app/src-tauri/src/start.rs\"")).expect("start.rs is listed");
        assert!(entry.contains("count = 1") && entry.contains("class = \"self\""), "{entry}");
        let words = |v: Vec<OsString>| v.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let (plain, homed) = (words(argv("<name>", Path::new("/d"), Some(Path::new("/d")))), words(argv("<name>", Path::new("<home>"), None)));
        assert_eq!(homed[..plain.len()], plain[..], "the home is only ever added at the end");
        let clause = format!("{} [{}]", plain.join(" "), homed[plain.len()..].join(" "));
        assert_eq!(clause, "daemon start --workspace=<name> [--home=<home>]");
        assert!(entry.contains(&format!("clause_start = \"{clause}\"")), "{clause} not in {entry}");
    }
}
