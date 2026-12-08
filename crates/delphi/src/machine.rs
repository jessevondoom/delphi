//! The machine directory and the process facts the forge's machine-wide coordination reads (spec 135 §19.2): the heavy-work
//! register (A5-H1), `forge status` (A5-V1) and the merge lane's non-blocking lock (A5-L1, `merge::lane`). Coordination between one operator's sessions, never authority (§19.6).
//!
//! Nothing here starts a process: a process's parent, name and start time are read with `proc_pidinfo` on macOS (the same
//! `struct proc` fields `sysctl KERN_PROC_PID` gives) and from `/proc/<pid>/stat` on Linux.

use std::io;
use std::path::{Path, PathBuf};

/// `$DELPHI_MACHINE_DIR` when it is set and absolute, else `$HOME/.delphi/machine/`. Never moved by `--home` or `$DELPHI_HOME`
/// (§19.2 item 2): a build under a scratch home still loads the real CPU.
pub fn machine_dir() -> PathBuf {
    machine_dir_from(std::env::var_os("DELPHI_MACHINE_DIR"), std::env::var_os("HOME"))
}

fn machine_dir_from(var: Option<std::ffi::OsString>, home: Option<std::ffi::OsString>) -> PathBuf {
    if let Some(d) = var.map(PathBuf::from).filter(|p| p.is_absolute()) {
        return d;
    }
    home.map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/")).join(".delphi").join("machine")
}

/// Create the directory (0700) if needed.
pub fn ensure_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {}", dir.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| format!("cannot set the mode of {}: {}", dir.display(), e))?;
    }
    Ok(())
}

/// Write `bytes` atomically, then make the file 0600.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    delphi_core::lock::write_atomic(path, bytes).map_err(|e| format!("cannot write {}: {}", path.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|e| format!("cannot set the mode of {}: {}", path.display(), e))?;
    }
    Ok(())
}

/// Open `lock` (created 0600 in a 0700 directory) close-on-exec, so no child keeps a lock taken on it past this process.
fn open_lock(lock: &Path) -> io::Result<std::fs::File> {
    if let Some(d) = lock.parent() {
        ensure_dir(d).map_err(io::Error::other)?;
    }
    let mut o = std::fs::OpenOptions::new();
    o.create(true).truncate(false).read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600).custom_flags(libc::O_CLOEXEC);
    }
    o.open(lock)
}

/// Run `f` holding an exclusive `flock` on `lock` (created 0600 in a 0700 directory). The descriptor is opened close-on-exec, so
/// no child keeps the lock past this process.
pub fn with_lock<T>(lock: &Path, f: impl FnOnce() -> T) -> io::Result<T> {
    let file = open_lock(lock)?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    let out = f();
    drop(file);
    Ok(out)
}

/// Take an exclusive `flock` on `lock` without waiting (`LOCK_EX | LOCK_NB`, §19.2 item 6): `Some(file)` holds it until the file
/// is dropped (or the process ends: the kernel releases it, so the lock itself never goes stale), `None` when another open file
/// holds it. Opened close-on-exec, so a `git` or `gh` child never keeps it.
pub fn try_lock(lock: &Path) -> io::Result<Option<std::fs::File>> {
    let file = open_lock(lock)?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let e = io::Error::last_os_error();
            return if e.raw_os_error() == Some(libc::EWOULDBLOCK) { Ok(None) } else { Err(e) };
        }
    }
    Ok(Some(file))
}

/// What the register needs to know about a process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcInfo {
    pub ppid: i32,
    /// The short command name (`bash`, `claude`, ...), as the kernel keeps it.
    pub comm: String,
    /// The start time, in the kernel's own unit (seconds since the epoch on macOS, clock ticks since boot on Linux): only ever
    /// compared with itself.
    pub start: u64,
}

/// A process's parent, name and start time, or `None` when there is no such process (or it cannot be read).
#[cfg(target_os = "macos")]
pub fn proc_info(pid: i32) -> Option<ProcInfo> {
    if pid <= 0 {
        return None;
    }
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, &mut info as *mut _ as *mut libc::c_void, size) };
    if n != size {
        return None;
    }
    let comm: Vec<u8> = info.pbi_comm.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    Some(ProcInfo { ppid: info.pbi_ppid as i32, comm: String::from_utf8_lossy(&comm).into_owned(), start: info.pbi_start_tvsec })
}

#[cfg(target_os = "linux")]
pub fn proc_info(pid: i32) -> Option<ProcInfo> {
    if pid <= 0 {
        return None;
    }
    parse_proc_stat(&std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn proc_info(_pid: i32) -> Option<ProcInfo> {
    None
}

/// `/proc/<pid>/stat`: `pid (comm) state ppid ...`, the start time being field 22. The name may hold spaces and parentheses,
/// so the fields after it are counted from the last `)`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_proc_stat(s: &str) -> Option<ProcInfo> {
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    let comm = s.get(open + 1..close)?.to_string();
    let rest: Vec<&str> = s.get(close + 1..)?.split_whitespace().collect();
    // rest[0] is field 3 (state), so field n is rest[n - 3].
    Some(ProcInfo { ppid: rest.get(1)?.parse().ok()?, comm, start: rest.get(19)?.parse().ok()? })
}

/// True when `pid` runs (`kill(pid, 0)` succeeds or fails with `EPERM`) **and** started at `start`, so a reused PID never keeps
/// a record alive (§19.2 item 6).
pub fn pid_alive(pid: i32, start: u64) -> bool {
    if pid <= 0 {
        return false;
    }
    let runs = unsafe { libc::kill(pid, 0) } == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
    runs && proc_info(pid).map(|p| p.start) == Some(start)
}

/// The 1-, 5- and 15-minute load (`getloadavg`).
pub fn loadavg() -> Option<[f64; 3]> {
    let mut l = [0f64; 3];
    let n = unsafe { libc::getloadavg(l.as_mut_ptr(), 3) };
    (n == 3).then_some(l)
}

pub fn cores() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

/// The shells a host agent runs its commands through (§19.4 item 2), matched on the name's last component without a login `-`.
pub fn is_shell(comm: &str) -> bool {
    let name = comm.rsplit('/').next().unwrap_or(comm).trim_start_matches('-');
    matches!(name, "sh" | "bash" | "zsh" | "dash" | "fish")
}

/// The nearest ancestor of `pid` that is not a shell, with its start time: in a host agent, the session's own long-lived
/// process. `info` reads the process table (a fake in tests). `None` when the chain cannot be read.
pub fn nearest_non_shell_ancestor(pid: i32, info: &dyn Fn(i32) -> Option<ProcInfo>) -> Option<(i32, u64)> {
    let mut cur = info(pid)?.ppid;
    for _ in 0..64 {
        let p = info(cur)?;
        if !is_shell(&p.comm) || p.ppid <= 0 {
            return Some((cur, p.start));
        }
        cur = p.ppid;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn this_process_is_alive_only_with_its_own_start_time() {
        let me = std::process::id() as i32;
        let p = proc_info(me).expect("this process can be read");
        assert!(pid_alive(me, p.start));
        assert!(!pid_alive(me, p.start + 1), "a reused PID (another start time) is not alive");
        assert!(!pid_alive(0, 0) && !pid_alive(-1, 0));
    }

    #[test]
    fn a_finished_child_is_not_alive() {
        let mut c = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let pid = c.id() as i32;
        let start = proc_info(pid).expect("a running child can be read").start;
        assert!(pid_alive(pid, start));
        c.kill().unwrap();
        c.wait().unwrap();
        assert!(!pid_alive(pid, start));
    }

    #[test]
    fn the_load_and_the_cores_are_read() {
        let l = loadavg().expect("getloadavg answers");
        assert!(l.iter().all(|x| *x >= 0.0));
        assert!(cores() >= 1);
    }

    #[test]
    fn a_proc_stat_line_with_spaces_in_its_name_parses() {
        let s = "4242 (my (odd) cmd) S 17 4242 4242 0 -1 4194304 1 0 0 0 0 0 0 0 20 0 1 0 987654 1 1 18446744073709551615";
        assert_eq!(parse_proc_stat(s), Some(ProcInfo { ppid: 17, comm: "my (odd) cmd".into(), start: 987654 }));
        assert_eq!(parse_proc_stat("garbage"), None);
    }

    #[test]
    fn the_nearest_ancestor_skips_shells() {
        let t: HashMap<i32, ProcInfo> = [
            (100, ProcInfo { ppid: 90, comm: "delphi".into(), start: 5 }),
            (90, ProcInfo { ppid: 80, comm: "bash".into(), start: 4 }),
            (80, ProcInfo { ppid: 70, comm: "-zsh".into(), start: 3 }),
            (70, ProcInfo { ppid: 1, comm: "claude".into(), start: 2 }),
            (1, ProcInfo { ppid: 0, comm: "launchd".into(), start: 1 }),
        ]
        .into();
        let info = |p: i32| t.get(&p).cloned();
        assert_eq!(nearest_non_shell_ancestor(100, &info), Some((70, 2)));
        assert_eq!(nearest_non_shell_ancestor(90, &info), Some((70, 2)));
        assert_eq!(nearest_non_shell_ancestor(7, &info), None, "an unknown process has no ancestor");
        assert!(is_shell("/bin/sh") && is_shell("fish") && !is_shell("node") && !is_shell("bashful"));
    }

    #[test]
    fn the_machine_dir_is_set_only_by_its_own_variable() {
        let os = |s: &str| Some(std::ffi::OsString::from(s));
        assert_eq!(machine_dir_from(os("/tmp/m"), os("/h/x")), PathBuf::from("/tmp/m"));
        assert_eq!(machine_dir_from(os("relative/m"), os("/h/x")), PathBuf::from("/h/x/.delphi/machine"), "a relative value is ignored");
        assert_eq!(machine_dir_from(None, os("/h/x")), PathBuf::from("/h/x/.delphi/machine"));
    }

    #[test]
    fn the_lock_file_is_private_in_a_private_directory() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("machine");
        with_lock(&d.join("x.lock"), || ()).unwrap();
        assert_eq!(std::fs::metadata(&d).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::metadata(d.join("x.lock")).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn try_lock_does_not_wait_and_frees_on_drop() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("m").join("x.lock");
        let held = try_lock(&p).unwrap().expect("a free lock is taken");
        assert!(try_lock(&p).unwrap().is_none(), "a second open file is refused at once");
        drop(held);
        assert!(try_lock(&p).unwrap().is_some(), "dropping the file frees it");
    }
}
