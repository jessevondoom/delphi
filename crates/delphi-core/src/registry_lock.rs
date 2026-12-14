//! The registry locks and the one `config.toml` writer (`specs/058` §23.2 R6, amendment 058-A11).
//!
//! Every writer of a workspace's `local/projects.json` or `config.toml` takes the home-level lock
//! (`<home>/workspaces/.projects.lock`) and then the workspace's (`<ws>/local/projects.lock`), always in that order, so a relink's
//! copy check sees no registry change under it and no whole-document write of `config.toml` undoes a relink's change to it.
//! A command that asks questions before it writes (`delphi bridge setup`, `delphi research setup`) does not hold the locks during
//! its prompts: it takes them right before writing, re-reads the file and merges its own change into the fresh text
//! ([`update_config`]).

use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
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

fn flock_file(path: &Path) -> Result<std::fs::File, String> {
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
    let start = Instant::now();
    loop {
        // SAFETY: flock on a descriptor this function owns.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(file);
        }
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EWOULDBLOCK) {
            return Err(format!("locking {}: {e}", path.display()));
        }
        if start.elapsed() > LOCK_WAIT {
            return Err(format!("another Delphi command has held {} for {}s; try again when it has finished", path.display(), LOCK_WAIT.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Take the home-level lock, then the workspace's. A process takes them once per write: never call this while holding them.
pub fn lock_registries(ws_dir: &Path) -> Result<RegistryLock, String> {
    let home = flock_file(&home_lock_path(ws_dir))?;
    let ws = flock_file(&ws_dir.join("local/projects.lock"))?;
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

/// Replace `config.toml` by atomic rename, keeping its mode; refused when it is a symbolic link. The caller holds the locks.
pub fn write_config(path: &Path, text: &str) -> Result<(), String> {
    let mode = match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => return Err(symlink_refusal(path)),
        Ok(m) => m.mode() & 0o7777,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0o644,
        Err(e) => return Err(format!("checking {}: {e}", path.display())),
    };
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp = crate::tempname::fresh_path(dir, ".config.toml", ".tmp");
    let done = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.set_permissions(std::fs::Permissions::from_mode(mode))?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)?;
        std::fs::File::open(dir)?.sync_all()
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done.map_err(|e| format!("updating {}: {e}", path.display()))
}

/// Under the locks: re-read the workspace's `config.toml`, let `change` turn the fresh text into the new text, and write that.
/// `change` returning the text unchanged writes nothing.
pub fn update_config(ws_dir: &Path, change: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
    let _lock = lock_registries(ws_dir)?;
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
