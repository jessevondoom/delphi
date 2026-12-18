//! The registry locks and the one `config.toml` writer (`specs/058` §23.2 R6, amendment 058-A11).
//!
//! Every writer of a workspace's `local/projects.json` or `config.toml` takes the home-level lock
//! (`<home>/workspaces/.projects.lock`) and then the workspace's (`<ws>/local/projects.lock`), always in that order, so a relink's
//! copy check sees no registry change under it and no whole-document write of `config.toml` undoes a relink's change to it.
//! A command that asks questions before it writes (`delphi bridge setup`, `delphi research setup`) does not hold the locks during
//! its prompts: it takes them right before writing, re-reads the file and merges its own change into the fresh text
//! ([`update_config`]).

use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The environment variable Delphi sets in every command its own seats run (`run_command`, `shell`) and in every harness CLI it
/// starts. `delphi relink` refuses when it is set. A command can unset it, so it is a confirmation under the parity posture
/// (`specs/137` §2), not a boundary: the boundary is the sandbox when `[exec] sandbox` is on, else the approval card.
pub const SEAT_MARKER: &str = "DELPHI_SEAT";

/// The environment variables that say a process runs inside a host agent's shell (`specs/154` §4.4): the bridge's two, the seat marker,
/// and `CLAUDECODE`, which Claude Code sets in the shells it runs. The CLI's gate (`subscription_only::HOST_AGENT_MARKERS`) is this list,
/// so a test outside the binary can name every marker.
pub const HOST_AGENT_MARKERS: [&str; 4] = ["DELPHI_BRIDGE_SOCKET", "DELPHI_BRIDGE_TOKEN", SEAT_MARKER, "CLAUDECODE"];

/// How long a writer waits for another before it gives up.
pub const LOCK_WAIT: Duration = Duration::from_secs(30);

/// Both locks, held until dropped.
#[derive(Debug)]
pub struct RegistryLock {
    _home: std::fs::File,
    _ws: std::fs::File,
}

/// `<home>/workspaces/.projects.lock` for a workspace directory `<home>/workspaces/<name>`.
/// A directory that is not in a `workspaces/` folder (a test fixture) has no home: its home-level lock stays inside it.
pub fn home_lock_path(ws_dir: &Path) -> PathBuf {
    match ws_dir.parent() {
        Some(p) if p.file_name().is_some_and(|n| n == "workspaces") => p.join(".projects.lock"),
        _ => ws_dir.join("local/.projects-home.lock"),
    }
}

fn flock_file(path: &Path, wait: Duration, deadline: Instant) -> Result<std::fs::File, String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| format!("opening the lock {}: {e}", path.display()))?;
    loop {
        // SAFETY: flock on a descriptor this function owns.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(file);
        }
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EWOULDBLOCK) {
            return Err(format!("locking {}: {e}", path.display()));
        }
        if Instant::now() >= deadline {
            return Err(format!("another Delphi command has held {} for {}s; try again when it has finished", path.display(), wait.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Take the home-level lock, then the workspace's. A process takes them once per write: never call this while holding them.
pub fn lock_registries(ws_dir: &Path) -> Result<RegistryLock, String> {
    lock_registries_within(ws_dir, LOCK_WAIT)
}

/// [`lock_registries`], giving up after `wait` in all instead of [`LOCK_WAIT`] (tests of a held lock).
pub fn lock_registries_within(ws_dir: &Path, wait: Duration) -> Result<RegistryLock, String> {
    lock_registries_until(ws_dir, wait, Instant::now() + wait)
}

/// [`lock_registries`] against one `deadline` for both locks (`specs/138b` §20.5, red-team #1297 P2-2): a caller that takes a third lock
/// after them passes the same deadline on, so the whole acquisition is bounded by one wait. `wait` names the bound in the refusal.
pub fn lock_registries_until(ws_dir: &Path, wait: Duration, deadline: Instant) -> Result<RegistryLock, String> {
    let home = flock_file(&home_lock_path(ws_dir), wait, deadline)?;
    let ws = flock_file(&ws_dir.join("local/projects.lock"), wait, deadline)?;
    Ok(RegistryLock { _home: home, _ws: ws })
}

/// Read `config.toml` as text. A symbolic link is refused: Delphi neither reads its configuration through one for a write nor
/// writes through one (`specs/058` A11 S2, red-team P3 #8).
pub fn read_config(path: &Path) -> Result<String, String> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => Err(symlink_refusal(path)),
        Ok(m) if !m.file_type().is_file() => Err(format!("{} is not a regular file", path.display())),
        Ok(_) => std::fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display())),
        Err(e) => Err(format!("reading {}: {e}", path.display())),
    }
}

fn symlink_refusal(path: &Path) -> String {
    format!("{} is a symbolic link; Delphi does not write its configuration through a link. Replace the link with the file itself, then run this again", path.display())
}

/// The app's commit journal (`specs/138b` §20.5): while an entry is at this name, a change to `config.toml` and the ratified copy is
/// in flight or was interrupted, and every other writer refuses, as every writer does for `relink.journal.json`.
pub const COMMIT_JOURNAL: &str = "local/ratify.commit.json";

/// The operator's durable choice to keep the current files over a kept commit journal (`RatifyJournal`, OD-A9-12). While it exists the
/// daemon is finishing that choice, and every other writer refuses.
pub const KEEP_RECORD: &str = "local/ratify.keep.json";

/// A relink in flight (`specs/058` §23.2 R6): while an entry is at this name, the app's one writer refuses `ratify_busy`.
pub const RELINK_JOURNAL: &str = "local/relink.journal.json";

/// Why a writer of `config.toml` or of the ratified copy must not write now: an entry at [`COMMIT_JOURNAL`] or [`KEEP_RECORD`]. Any entry
/// counts, a link or a directory too, and an error reading the name counts as one (fail closed).
pub fn commit_pending(ws_dir: &Path) -> Option<String> {
    for (name, what) in [(COMMIT_JOURNAL, "an app change to config.toml did not finish"), (KEEP_RECORD, "a `delphi doctor --fix` choice over an unfinished app change is being finished")] {
        let p = ws_dir.join(name);
        match std::fs::symlink_metadata(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Some(format!("{what} ({}); Delphi settles it on its own, or run `delphi doctor --fix`, then try again", p.display())),
        }
    }
    // `specs/138b` §20.17.5 (#1298 round 4 item 2): one set of durable blockers for every activation and every writer. A binding record
    // whose decision is not closed, or a `decided` receipt (a decision whose cleanup is not known durable), blocks as a journal does. A
    // record that cannot be read blocks (fail closed).
    let blocked = |name: &str, list: &str, field: &str, open: &[&str]| -> Option<String> {
        let p = ws_dir.join(name);
        let bytes = match std::fs::read(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => return Some(format!("{} cannot be read ({e})", p.display())),
            Ok(b) => b,
        };
        let v: serde_json::Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(e) => return Some(format!("{} cannot be parsed ({e})", p.display())),
        };
        let rows = if list.is_empty() { v.as_array() } else { v[list].as_array() };
        rows.into_iter().flatten().any(|r| r[field].as_str().is_some_and(|s| open.contains(&s))).then(|| format!("an app change to config.toml is being settled ({})", p.display()))
    };
    if let Some(why) = blocked(BINDINGS, "", "state", &["open", "forward", "rollback", "kept"]).or_else(|| blocked(RECEIPTS, "", "state", &["decided"])) {
        return Some(format!("{why}; Delphi settles it on its own, or run `delphi doctor --fix`, then try again"));
    }
    None
}

/// The app's one writer's binding record (`specs/138b` §20.17.4, #1298 round 4): each journal's request and durable decision.
pub const BINDINGS: &str = "local/ratify.bindings.json";

/// The app's one writer's outbox (`specs/138b` §20.17.3 item 3): the outcomes not yet in the event log, and the conflicts.
pub const OUTCOMES: &str = "local/ratify.outcomes.json";

/// The app's one writer's receipts (`specs/138b` §20.17.3 item 2): one per journal, `decided` then `final`.
pub const RECEIPTS: &str = "local/ratify.receipts.json";

/// Replace `config.toml` by atomic rename, keeping its mode; refused when it is a symbolic link, and while the app's commit journal is
/// pending ([`commit_pending`]). The caller holds the locks.
pub fn write_config(path: &Path, text: &str) -> Result<(), String> {
    if let Some(why) = commit_pending(path.parent().unwrap_or_else(|| Path::new("."))) {
        return Err(why);
    }
    write_config_via(&crate::durable::Real, path, text)
}

/// [`write_config`] for the app's one writer only, inside its commit (`specs/138b` §20.5 step 2): the journal it published is pending by
/// design, so it is not checked here. Every write goes through `fs`. A grep fence keeps every other caller out.
pub fn write_config_in_commit(fs: &dyn crate::durable::Fs, path: &Path, text: &str) -> Result<(), String> {
    write_config_via(fs, path, text)
}

fn write_config_via(fs: &dyn crate::durable::Fs, path: &Path, text: &str) -> Result<(), String> {
    let mode = match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => return Err(symlink_refusal(path)),
        Ok(m) => m.mode() & 0o7777,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0o644,
        Err(e) => return Err(format!("checking {}: {e}", path.display())),
    };
    crate::durable::replace(fs, path, text.as_bytes(), mode).map_err(|e| format!("updating {}: {e}", path.display()))
}

/// Under the locks: re-read the workspace's `config.toml`, let `change` turn the fresh text into the new text, and write that.
/// `change` returning the text unchanged writes nothing.
pub fn update_config(ws_dir: &Path, change: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
    let _lock = lock_registries(ws_dir)?;
    if let Some(why) = commit_pending(ws_dir) {
        return Err(why);
    }
    let path = ws_dir.join("config.toml");
    let fresh = read_config(&path)?;
    let new = change(&fresh)?;
    if new != fresh {
        write_config(&path, &new)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// specs/058 A11 S2 (red-team P3 #8): the writer keeps the file's mode, refuses a symbolic link and leaves its target alone.
    #[test]
    fn the_config_writer_keeps_the_mode_and_refuses_a_link() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("workspaces/w");
        std::fs::create_dir_all(&ws).unwrap();
        let cfg = ws.join("config.toml");
        std::fs::write(&cfg, "a = 1\n").unwrap();
        std::fs::set_permissions(&cfg, std::fs::Permissions::from_mode(0o600)).unwrap();
        update_config(&ws, |t| Ok(t.replace('1', "2"))).unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "a = 2\n");
        assert_eq!(std::fs::metadata(&cfg).unwrap().mode() & 0o777, 0o600, "the mode is kept");
        let target = d.path().join("elsewhere.toml");
        std::fs::write(&target, "b = 1\n").unwrap();
        std::fs::remove_file(&cfg).unwrap();
        std::os::unix::fs::symlink(&target, &cfg).unwrap();
        let e = update_config(&ws, |t| Ok(format!("{t}c = 3\n"))).unwrap_err();
        assert!(e.contains("symbolic link"), "{e}");
        assert!(write_config(&cfg, "x = 1\n").unwrap_err().contains("symbolic link"));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "b = 1\n", "the link's target is untouched");
        assert!(std::fs::symlink_metadata(&cfg).unwrap().file_type().is_symlink());
    }
}
