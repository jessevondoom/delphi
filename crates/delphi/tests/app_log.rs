//! `delphi app log --stats` (`specs/138a` §2.7, AC-14): the friction counts, per day, from a fixture event log. Every run uses a
//! temporary `--home`, with a pseudo-terminal as its input, since every form of `delphi app` but opt-out and opt-in needs one.

use delphi_core::event::EventEnvelope;
use delphi_core::log::{EventLog, LogOptions};
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

/// One event at `at` (Unix seconds) of kind `kind`.
fn ev(at: i64, kind: &str, payload: Value) -> EventEnvelope {
    let mut e = EventEnvelope::new("2026-12-01-session", kind, payload);
    e.timestamp = delphi_core::time::format_unix_millis(at, 0);
    e
}

/// `delphi app <args> --home <home> --workspace w` with a terminal on its input; its standard output and exit code.
fn app(home: &Path, args: &[&str]) -> (String, Option<i32>) {
    use std::os::unix::io::FromRawFd;
    let (mut master, mut slave) = (0, 0);
    assert_eq!(unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0, "openpty");
    let (master, slave) = unsafe { (std::fs::File::from_raw_fd(master), std::fs::File::from_raw_fd(slave)) };
    let mut child = Command::new(DELPHI).arg("app").args(args).arg("--home").arg(home).args(["--workspace", "w"]).env_remove("DELPHI_WORKSPACE").env_remove("DELPHI_HOME").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").stdin(Stdio::from(slave)).stdout(Stdio::piped()).stderr(Stdio::piped()).current_dir(home).spawn().unwrap();
    let mut out = String::new();
    child.stdout.take().unwrap().read_to_string(&mut out).unwrap();
    let status = child.wait().unwrap();
    drop(master);
    (out, status.code())
}

/// AC-14: over a fixture event log, the counts and times of §2.7 per day, by tier and by channel; reads no file but the event log
/// (a damaged key record and config do not matter to it); prints no card text.
#[test]
fn spec_138a_ac_14_stats_from_a_fixture_event_log() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let ws = home.join("workspaces/w");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("config.toml"), "").unwrap();
    // Files it must not read: a damaged key record would fail a command that read it.
    std::fs::create_dir_all(home.join("operator")).unwrap();
    std::fs::write(home.join("operator/app-keys.json"), "{ not a key record").unwrap();
    let marker = "CARD-TEXT-MARKER";
    // Noon (UTC) yesterday: every event below falls on one date.
    let day = (now() / 86_400 - 1) * 86_400 + 43_200;
    let card = |id: &str, tier: &str| json!({"approval_id": id, "tier": tier, "tool": "shell", "summary": marker, "payload": {"command": marker}});
    let answered = |id: &str, by: &str| json!({"approval_id": id, "resolution": "approved", "similar": false, "by": by});
    let events = vec![
        ev(day, "approval.requested", card("ap_1", "amber")),
        ev(day + 4, "approval.resolved", answered("ap_1", "console-3")),
        ev(day + 10, "approval.requested", card("ap_2", "red")),
        ev(day + 12, "approval.resolved", answered("ap_2", "app:app-0a1b2c")),
        ev(day + 20, "approval.requested", card("ap_3", "amber")),
        ev(day + 30, "approval.resolved", answered("ap_3", "app:app-0a1b2c")),
        ev(day + 40, "approval.requested", card("ap_4", "red")),
        ev(day + 340, "approval.resolved", json!({"approval_id": "ap_4", "resolution": "timed_out", "by": "timeout"})),
        ev(day + 50, "approval.requested", card("ap_5", "amber")),
        ev(day + 60, "approval.resolved", json!({"approval_id": "ap_5", "resolution": "denied", "reason": marker, "by": "relay:email:me@example.com"})),
        ev(day + 341, "app.request", json!({"name": "app-0a1b2c", "request": "aq-1", "method": "app.approval_resolve", "ids": {"approval_id": "ap_4"}, "state": "refused", "why": "already answered by timeout: TimedOut"})),
        ev(day + 342, "app.request", json!({"name": "app-0a1b2c", "request": "aq-2", "method": "app.approval_resolve", "ids": {"approval_id": "ap_1"}, "state": "refused", "why": "already answered by console-3: Approved"})),
        ev(day + 343, "app.request", json!({"name": "app-0a1b2c", "request": "aq-3", "method": "app.approval_resolve", "ids": {}, "state": "refused", "why": "the answer's payload_blake3 does not match the payload shown"})),
        ev(day + 344, "app.request", json!({"name": "app-0a1b2c", "request": "aq-4", "method": "app.task_cancel", "ids": {}, "state": "refused", "why": "not an answer"})),
        // Outside the window: not counted.
        ev(now() - 40 * 86_400, "approval.requested", card("ap_0", "red")),
    ];
    let dir = ws.join("local/sessions/2026-12-01-session");
    std::fs::create_dir_all(&dir).unwrap();
    let mut log = EventLog::open(&dir, LogOptions::default()).unwrap();
    for e in events {
        log.append(e).unwrap();
    }
    drop(log);

    let (out, code) = app(&home, &["log", "--stats"]);
    assert_eq!(code, Some(0), "{out}");
    let date = delphi_core::time::format_unix_millis(day, 0)[..10].to_string();
    assert!(out.contains("the last 14 day(s)"), "{out}");
    let block: Vec<&str> = out.lines().skip_while(|l| *l != date).take(6).collect();
    assert_eq!(
        block,
        [
            date.as_str(),
            "  raised: amber 3, red 2",
            "  answered: console 1, app 2, relay 1",
            "  denied on timeout: 1",
            "  time to answer: console median 4 s, p90 4 s; app median 2 s, p90 10 s; relay median 10 s, p90 10 s",
            "  refused app answers: expired 1, answered elsewhere 1, changed action 1, other 0",
        ],
        "{out}"
    );
    assert!(!out.contains(marker) && !out.contains("me@example.com") && !out.contains("app-0a1b2c"), "no card text, no sender, no key name: {out}");
    assert_eq!(out.lines().filter(|l| l.starts_with("  raised:")).count(), 1, "the card 40 days back is outside the window: {out}");

    // `--days` narrows the window; an empty window says so.
    let (out, code) = app(&home, &["log", "--stats", "--days", "366"]);
    assert_eq!((code, out.lines().filter(|l| l.starts_with("  raised:")).count()), (Some(0), 2), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
    let (out, code) = app(&home, &["log", "--stats"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("no card was raised or answered in that time"), "{out}");
}
