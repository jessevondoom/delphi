//! Who is on the other end of the socket (`specs/005` §2.1 item 2).
//!
//! A same-UID check can't tell the operator from their own scripts, so tokens are only issued to a
//! peer that is attached to an interactive terminal. [`controlling_tty`] reads that from the OS
//! (`proc_pidinfo` on macOS, `/proc/<pid>/stat` on Linux) using the peer's pid.

/// The peer's controlling terminal device number, if it has one.
#[cfg(target_os = "macos")]
pub fn controlling_tty(pid: i32) -> Option<u64> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, &mut info as *mut _ as *mut libc::c_void, size) };
    if n != size {
        return None;
    }
    // NODEV is (dev_t)-1; a process without a controlling terminal reports it (or 0).
    match info.e_tdev {
        0 | u32::MAX => None,
        dev => Some(dev as u64),
    }
}

#[cfg(target_os = "linux")]
pub fn controlling_tty(pid: i32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    // Fields after the parenthesised command name: state ppid pgrp session tty_nr ...
    let after = stat.rsplit_once(')')?.1;
    let tty: u64 = after.split_whitespace().nth(4)?.parse().ok()?;
    if tty == 0 {
        None
    } else {
        Some(tty)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn controlling_tty(_pid: i32) -> Option<u64> {
    None
}

/// The parent of a process, or `None` when it is gone or cannot be read (`specs/058` §27.3 item 4: the span-descendant check).
#[cfg(target_os = "macos")]
pub fn parent_of(pid: i32) -> Option<i32> {
    // PROC_PIDT_SHORTBSDINFO (13) is readable for root-owned ancestors such as `login`, which the full bsdinfo is not.
    // Its layout starts `{ pbsi_pid: u32, pbsi_ppid: u32, .. }` and is 64 bytes.
    let mut buf = [0u32; 16];
    let n = unsafe { libc::proc_pidinfo(pid, 13, 0, buf.as_mut_ptr() as *mut libc::c_void, 64) };
    (n == 64 && buf[0] == pid as u32).then_some(buf[1] as i32)
}

#[cfg(target_os = "linux")]
pub fn parent_of(pid: i32) -> Option<i32> {
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn parent_of(_pid: i32) -> Option<i32> {
    None
}

/// When a process started (a value that differs between two processes that held the same id), or `None` when unreadable. A recorded
/// process group is told from a later holder of its id by this.
#[cfg(target_os = "macos")]
pub fn start_time(pid: i32) -> Option<u64> {
    // SAFETY: an all-zero proc_bsdinfo is a valid value; proc_pidinfo writes at most its size.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&mut info as *mut libc::proc_bsdinfo).cast(), size) };
    (n == size).then_some(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

#[cfg(target_os = "linux")]
pub fn start_time(pid: i32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn start_time(_pid: i32) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_ancestry_of_this_process_can_be_read() {
        let mut cur = std::process::id() as i32;
        for _ in 0..64 {
            if cur <= 1 {
                return;
            }
            cur = parent_of(cur).unwrap_or_else(|| panic!("no parent readable for {cur}"));
        }
    }

    #[test]
    fn nonexistent_pid_has_no_tty() {
        assert_eq!(controlling_tty(i32::MAX - 7), None);
    }
}
