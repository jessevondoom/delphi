//! Binding a call to one live presence row (`specs/001` §6H.6 item 2, OD-2), as a function.
//!
//! The host process is found in the process tree: the nearest ancestor of the calling process that is not a shell, with its id
//! and its start time. A hook finds its host that way when it writes the presence row, and the MCP server finds its own host
//! the same way on every call. A call binds to the one *bindable* row (§6H.2 item 1) whose `host_pid` and `host_started` both
//! equal that process's. No row, or two, binds nothing: the three tools refuse with [`NOT_KNOWN`], so two concurrent
//! conversations in one host process get no messaging rather than a wrong identity.
//!
//! **Nothing a caller writes names a sender or a reader.** This function takes the process, never an argument, a claim, a
//! holder or a handle (§6H.6 item 2). A reused process id has a different start time and matches nothing. The start time is
//! read at the finest resolution the system gives: macOS `proc_pidinfo` (seconds and microseconds), Linux `/proc/<pid>/stat`
//! (clock ticks), through `delphi_core::peer::start_time`; never `ps -o lstart`'s whole seconds.
//!
//! H1 tests this against a test host process. No tool, hook or MCP server calls it yet.

use super::presence::Row;
use delphi_core::peer;

/// What a refused tool answers when no single row binds (§6H.3).
pub const NOT_KNOWN: &str = "messenger: this session is not known to Delphi";

/// A host process: its id and its start time (microseconds on macOS, clock ticks on Linux).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostProc {
    pub pid: i32,
    pub started: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindError {
    /// No bindable row has this process.
    NoRow,
    /// Two or more do (two conversations in one host process): fail closed.
    Ambiguous,
}

/// True when `pid` is running **and** started at `started`, so a reused id never keeps a row alive.
pub fn process_running(pid: i32, started: u64) -> bool {
    pid > 0 && peer::start_time(pid) == Some(started)
}

/// The shells a host runs its commands through, on the name's last component without a login `-`.
pub fn is_shell(comm: &str) -> bool {
    let name = comm.rsplit('/').next().unwrap_or(comm).trim_start_matches('-');
    matches!(name, "sh" | "bash" | "zsh" | "dash" | "fish" | "ksh" | "tcsh" | "csh" | "ash")
}

/// The process name (`proc_name` on macOS, `/proc/<pid>/comm` on Linux), or `None` when it cannot be read.
#[cfg(target_os = "macos")]
fn comm_of(pid: i32) -> Option<String> {
    let mut buf = [0u8; 64];
    // SAFETY: proc_name writes at most `buf.len()` bytes into the buffer it is given.
    let n = unsafe { libc::proc_name(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

#[cfg(target_os = "linux")]
fn comm_of(pid: i32) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn comm_of(_pid: i32) -> Option<String> {
    None
}

/// The nearest ancestor of `pid` that is not a shell, with its start time: the host. `None` when the chain cannot be read
/// (a name or a start time is unreadable, or no ancestor is left). `table` gives `(parent, name, start)` of a process; the real
/// process table is [`host_of`]'s, a fake in tests of the walk.
pub fn nearest_non_shell(pid: i32, table: &dyn Fn(i32) -> Option<(i32, String, u64)>) -> Option<HostProc> {
    let mut cur = table(pid)?.0;
    for _ in 0..64 {
        if cur <= 1 {
            return None;
        }
        let (ppid, comm, started) = table(cur)?;
        if !is_shell(&comm) {
            return Some(HostProc { pid: cur, started });
        }
        cur = ppid;
    }
    None
}

/// The host of the process `pid`, from the real process table.
pub fn host_of(pid: i32) -> Option<HostProc> {
    nearest_non_shell(pid, &|p| Some((peer::parent_of(p)?, comm_of(p)?, peer::start_time(p)?)))
}

/// The host of this process: what a hook or the MCP server records or looks for.
pub fn this_host() -> Option<HostProc> {
    host_of(std::process::id() as i32)
}

/// The one bindable row of `rows` for the host process `proc`. A row is bindable when it is neither superseded nor ended and
/// its process is still running, however old its `last_active_ms` is (§6H.2 item 1): a long turn never locks itself out.
pub fn bind<'a>(rows: &'a [Row], proc: &HostProc, running: &dyn Fn(i32, u64) -> bool) -> Result<&'a Row, BindError> {
    let mut hits = rows.iter().filter(|r| r.host_pid == proc.pid && r.host_started == proc.started && r.bindable(running));
    match (hits.next(), hits.next()) {
        (Some(r), None) => Ok(r),
        (None, _) => Err(BindError::NoRow),
        (Some(_), Some(_)) => Err(BindError::Ambiguous),
    }
}
