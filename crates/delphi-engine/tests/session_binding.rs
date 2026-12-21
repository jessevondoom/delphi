//! Binding by process tree, against a real process (specs/001 §6H.2, §6H.6 item 2; AC-H6, H15). No host is involved: this test
//! process plays the host, and shells it spawns are the hook and MCP-server processes.

use delphi_engine::session_messages::binding::{bind, host_of, this_host, BindError, HostProc};
use delphi_engine::session_messages::presence::{Action, File, Source, Start};
use delphi_core::peer;

fn start(session: &str, proc: HostProc, source: Source, now: u64) -> Start<'_> {
    Start { host: "claude-code", session, proc, workspace: "ws_0123456789abcdef", source, subagent: false, now_ms: now }
}

fn running(pid: i32, started: u64) -> bool {
    peer::start_time(pid) == Some(started)
}

/// The pid of a `sleep` that sits under two shells under this process, and the shells' wrapper; killed by the caller.
fn spawn_grandchild() -> std::process::Child {
    std::process::Command::new("sh").arg("-c").arg("sh -c 'sleep 20; true'; true").spawn().unwrap()
}

fn descendant_sleep(of: i32) -> i32 {
    for _ in 0..100 {
        let out = std::process::Command::new("ps").args(["-A", "-o", "pid=,ppid=,comm="]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let rows: Vec<(i32, i32, String)> = text.lines().filter_map(|l| {
            let mut p = l.split_whitespace();
            Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.to_string()))
        }).collect();
        for (pid, _, comm) in &rows {
            if comm.ends_with("sleep") {
                let mut cur = *pid;
                for _ in 0..8 {
                    cur = rows.iter().find(|r| r.0 == cur).map(|r| r.1).unwrap_or(0);
                    if cur == of {
                        return *pid;
                    }
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("no sleep under {of}");
}

#[test]
fn binds_by_process_tree() {
    let me = this_host().map(|h| h.pid);
    let mut child = spawn_grandchild();
    let sleeper = descendant_sleep(child.id() as i32);
    // Walking up from the grandchild skips both shells and lands on the nearest non-shell ancestor: the `sh` wrapper's parent,
    // this test process.
    let host = host_of(sleeper).expect("host of a grandchild");
    assert_eq!(host.pid, std::process::id() as i32);
    assert!(running(host.pid, host.started));
    let mut f = File::default();
    assert_eq!(f.register(&start("s1", host, Source::Startup, 1), &running).action, Action::Created);
    assert_eq!(bind(&f.rows, &host, &running).unwrap().session, "s1");
    child.kill().ok();
    child.wait().ok();
    let _ = me;
}

#[test]
fn clear_supersedes() {
    let host = HostProc { pid: std::process::id() as i32, started: peer::start_time(std::process::id() as i32).unwrap() };
    let mut f = File::default();
    f.register(&start("old", host, Source::Startup, 1), &running);
    let out = f.register(&start("new", host, Source::Clear, 2), &running);
    assert_eq!(out.superseded, vec!["old".to_string()]);
    assert_eq!(bind(&f.rows, &host, &running).unwrap().session, "new");
}

#[test]
fn concurrent_conversations_refuse() {
    // Two rows for one host process, neither superseded: fail closed.
    let host = HostProc { pid: std::process::id() as i32, started: peer::start_time(std::process::id() as i32).unwrap() };
    let mut f = File::default();
    f.register(&start("one", host, Source::Startup, 1), &running);
    f.register(&start("two", host, Source::Startup, 2), &running);
    assert_eq!(bind(&f.rows, &host, &running).unwrap_err(), BindError::Ambiguous);
}

#[test]
fn long_turn_still_binds() {
    let host = HostProc { pid: std::process::id() as i32, started: peer::start_time(std::process::id() as i32).unwrap() };
    let mut f = File::default();
    f.register(&start("s", host, Source::Startup, 1), &running);
    // `last_active_ms` is hours old; the process still runs, so it binds.
    assert_eq!(f.rows[0].last_active_ms, 1);
    assert!(bind(&f.rows, &host, &running).is_ok());
}

#[test]
fn pid_reuse_refused() {
    let host = HostProc { pid: std::process::id() as i32, started: peer::start_time(std::process::id() as i32).unwrap() };
    let mut f = File::default();
    f.register(&start("s", host, Source::Startup, 1), &running);
    // The same pid with another start time is another process: no row, and the dead row is not bindable.
    let other = HostProc { pid: host.pid, started: host.started + 1 };
    assert_eq!(bind(&f.rows, &other, &running).unwrap_err(), BindError::NoRow);
    f.rows[0].host_started += 1;
    assert_eq!(bind(&f.rows, &f.rows[0].clone().into_proc(), &running).unwrap_err(), BindError::NoRow);
}

trait IntoProc {
    fn into_proc(self) -> HostProc;
}
impl IntoProc for delphi_engine::session_messages::presence::Row {
    fn into_proc(self) -> HostProc {
        HostProc { pid: self.host_pid, started: self.host_started }
    }
}

#[test]
fn resume_after_clean_exit_and_crash() {
    let dead = |_: i32, _: u64| false;
    let p1 = HostProc { pid: 500, started: 5 };
    let p2 = HostProc { pid: 600, started: 6 };
    let mut f = File::default();
    f.register(&start("s", p1, Source::Startup, 1), &dead);
    assert!(f.end("claude-code", "s", 2));
    // A resume in a new process moves the row (clean exit).
    assert_eq!(f.register(&start("s", p2, Source::Resume, 3), &dead).action, Action::Moved);
    assert_eq!(f.rows.len(), 1);
    assert!(f.rows[0].ended_ms.is_none());
    // A crash: no end row, the process is gone: the same.
    let p3 = HostProc { pid: 700, started: 7 };
    assert_eq!(f.register(&start("s", p3, Source::Resume, 4), &dead).action, Action::Moved);
}

#[test]
fn duplicate_resume_keeps_owner() {
    let alive = |_: i32, _: u64| true;
    let p1 = HostProc { pid: 500, started: 5 };
    let p2 = HostProc { pid: 600, started: 6 };
    let mut f = File::default();
    f.register(&start("s", p1, Source::Startup, 1), &alive);
    let out = f.register(&start("s", p2, Source::Resume, 2), &alive);
    assert!(matches!(out.action, Action::NoRow(_)));
    assert_eq!(f.rows[0].host_pid, 500);
}

#[test]
fn same_id_two_hosts_is_two_rows() {
    let alive = |_: i32, _: u64| true;
    let mut f = File::default();
    f.register(&start("same", HostProc { pid: 1000, started: 1 }, Source::Startup, 1), &alive);
    let mut s = start("same", HostProc { pid: 1001, started: 2 }, Source::Startup, 1);
    s.host = "codex";
    f.register(&s, &alive);
    assert_eq!(f.rows.len(), 2);
    assert_eq!(bind(&f.rows, &HostProc { pid: 1001, started: 2 }, &alive).unwrap().host, "codex");
}

#[test]
fn resume_in_process_supersedes() {
    let alive = |_: i32, _: u64| true;
    let p = HostProc { pid: 800, started: 8 };
    let mut f = File::default();
    f.register(&start("a", p, Source::Startup, 1), &alive);
    let out = f.register(&start("b", p, Source::Resume, 2), &alive);
    assert_eq!(out.superseded, vec!["a".to_string()]);
    assert_eq!(bind(&f.rows, &p, &alive).unwrap().session, "b");
}
