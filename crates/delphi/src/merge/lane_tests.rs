//! The merge lane (spec 135 AC-A5-2, AC-A5-3): a second merge waits, then proceeds or is refused naming the holder; a stale
//! record is replaced; a held lock is never broken; the lane is released on every exit path; it is never approval.

use super::super::approve::FakeTerminal;
use super::super::auto::{Clock, SystemClock};
use super::super::errors::Errors;
use super::super::fake::FakeForge;
use super::super::record::Ledger;
use super::super::{merge_one, Ctx, Outcome};
use super::*;
use std::cell::Cell;
use std::time::{Duration, Instant};

/// Time that only moves when the lane sleeps.
struct FakeClock(Cell<u64>);

impl Clock for FakeClock {
    fn now_secs(&self) -> u64 {
        self.0.get()
    }
    fn sleep(&self, d: Duration) {
        self.0.set(self.0.get() + d.as_secs().max(1));
    }
}

fn dead(_: i32, _: u64) -> bool {
    false
}

fn lane<'c>(dir: &Path, by: &str, wait: Duration, clock: &'c dyn Clock) -> Lane<'c> {
    let mut l = Lane::new(dir.to_path_buf(), by.into(), "/repo/.git".into(), "pr", wait, clock);
    l.now = || "2026-12-07T10:00:00Z".to_string();
    l
}

/// A lane that must get in: the lock it waits for is already released, but the full test run forks children in other threads,
/// and a child holds an inherited descriptor (close-on-exec) for the moment between its fork and its exec.
fn fresh<'c>(dir: &Path, by: &str) -> Lane<'c> {
    let mut l = lane(dir, by, Duration::from_secs(10), &SystemClock);
    l.poll = Duration::from_millis(20);
    l
}

/// `machine::try_lock`, retried briefly for the same reason.
fn lock_soon(p: &Path) -> std::fs::File {
    for _ in 0..500 {
        if let Some(f) = machine::try_lock(p).unwrap() {
            return f;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{} stayed locked", p.display())
}

/// The line that starts with `prefix` (a waiting line may come first).
fn said(l: &Lane, prefix: &str) -> String {
    l.lines().into_iter().find(|x| x.starts_with(prefix)).unwrap_or_else(|| panic!("no `{prefix}` in {:?}", l.lines()))
}

fn record(pid: i32, by: &str, prs: &[u64]) -> Record {
    Record { version: 1, pid, pid_start: 7, by: by.into(), repo: "/repo/.git".into(), prs: prs.to_vec(), mode: "pr".into(), started: "2026-12-07T09:58:10Z".into() }
}

fn write_record(dir: &Path, r: &Record) {
    machine::ensure_dir(dir).unwrap();
    std::fs::write(dir.join(RECORD_FILE), serde_json::to_vec(r).unwrap()).unwrap();
}

#[test]
fn a_free_lane_is_taken_recorded_and_released_with_its_announcements() {
    let t = tempfile::tempdir().unwrap();
    let c = FakeClock(Cell::new(0));
    let l = lane(t.path(), "build/a", DEFAULT_WAIT, &c);
    l.take(&[1024]).unwrap();
    let rec: Record = serde_json::from_str(&std::fs::read_to_string(t.path().join(RECORD_FILE)).unwrap()).unwrap();
    assert_eq!((rec.version, rec.pid, rec.by.as_str(), rec.prs.clone(), rec.mode.as_str()), (1, std::process::id() as i32, "build/a", vec![1024], "pr"));
    assert!(look(t.path(), &|p, s| machine::pid_alive(p, s)).unwrap() == State::Held(rec.clone()), "status sees it held by a live record");
    // An inner take only counts; the outer release frees it.
    l.take(&[1024]).unwrap();
    l.release("merged");
    assert!(l.held() && t.path().join(RECORD_FILE).exists());
    l.release("merged");
    assert!(!l.held() && !t.path().join(RECORD_FILE).exists(), "the record is removed before the lock is released");
    assert_eq!(l.lines(), vec!["starting merge #1024".to_string(), "done merge #1024: merged".to_string()]);
    assert_eq!(look(t.path(), &dead).unwrap(), State::Free);
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(t.path().join(LOCK_FILE)).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_held_lane_refuses_at_once_with_zero_wait_naming_the_holder() {
    let t = tempfile::tempdir().unwrap();
    let c = FakeClock(Cell::new(0));
    let first = lane(t.path(), "build/first", DEFAULT_WAIT, &c);
    first.take(&[1024]).unwrap();
    let second = lane(t.path(), "build/second", Duration::ZERO, &c);
    let why = second.take(&[1026]).unwrap_err();
    assert!(why.starts_with(REFUSED_MARK), "{why}");
    let me = std::process::id();
    assert!(why.contains(&format!("held by build/first (pid {me}, merging #1024, since 2026-12-07T10:00:00Z)")) && why.contains("--lane-wait"), "{why}");
    assert_eq!(second.lines(), vec![format!("refused: {why}")]);
    assert_eq!(c.now_secs(), 0, "a zero wait does not sleep");
    assert!(first.held(), "the refusal changed nothing for the holder");
}

#[test]
fn a_held_lane_is_waited_for_up_to_the_wait_then_refused() {
    let t = tempfile::tempdir().unwrap();
    let c = FakeClock(Cell::new(0));
    let first = lane(t.path(), "build/first", DEFAULT_WAIT, &c);
    first.take(&[7]).unwrap();
    let second = lane(t.path(), "build/second", DEFAULT_WAIT, &c);
    assert!(second.take(&[8]).is_err());
    assert_eq!(c.now_secs(), 180, "it waited the full three minutes");
    let lines = second.lines();
    assert_eq!(lines.len(), 2, "the waiting line is said once: {lines:?}");
    assert!(lines[0].starts_with("merge lane held by build/first") && lines[0].ends_with("waiting up to 3m"), "{}", lines[0]);
}

#[test]
fn a_second_merge_waits_and_proceeds_when_the_lane_frees() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        let l = lane(&dir, "build/first", DEFAULT_WAIT, &SystemClock);
        l.take(&[1]).unwrap();
        tx.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        l.release("merged");
    });
    rx.recv().unwrap();
    let mut second = lane(t.path(), "build/second", Duration::from_secs(10), &SystemClock);
    second.poll = Duration::from_millis(50);
    let started = Instant::now();
    second.take(&[2]).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(200), "it waited for the first");
    holder.join().unwrap();
    assert!(second.lines()[0].starts_with("merge lane held by build/first"), "{:?}", second.lines());
    second.release("merged");
}

#[test]
fn two_concurrent_merges_serialize() {
    let t = tempfile::tempdir().unwrap();
    let spans = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let threads: Vec<_> = (0..4u64)
        .map(|i| {
            let (dir, spans) = (t.path().to_path_buf(), spans.clone());
            std::thread::spawn(move || {
                let mut l = lane(&dir, &format!("build/s{i}"), Duration::from_secs(30), &SystemClock);
                l.poll = Duration::from_millis(10);
                l.take(&[i]).unwrap();
                let a = Instant::now();
                std::thread::sleep(Duration::from_millis(60));
                let b = Instant::now();
                l.release("merged");
                spans.lock().unwrap().push((a, b));
            })
        })
        .collect();
    threads.into_iter().for_each(|h| h.join().unwrap());
    let mut s = spans.lock().unwrap().clone();
    s.sort();
    assert_eq!(s.len(), 4);
    assert!(s.windows(2).all(|w| w[0].1 <= w[1].0), "no two holds overlap: {s:?}");
}

#[test]
fn a_stale_record_of_a_dead_holder_is_replaced_and_said() {
    let t = tempfile::tempdir().unwrap();
    write_record(t.path(), &record(48211, "build/106-a7-commands", &[1024]));
    assert_eq!(look(t.path(), &dead).unwrap(), State::Free, "no lock file yet: nothing was ever held");
    machine::try_lock(&t.path().join(LOCK_FILE)).unwrap();
    assert!(matches!(look(t.path(), &dead).unwrap(), State::Stale(r) if r.pid == 48211));
    let mut l = fresh(t.path(), "build/me");
    l.alive = dead;
    l.take(&[1026]).unwrap();
    assert_eq!(said(&l, "replaced"), "replaced a stale merge-lane record of build/106-a7-commands (pid 48211, not running)");
    let rec: Record = serde_json::from_str(&std::fs::read_to_string(t.path().join(RECORD_FILE)).unwrap()).unwrap();
    assert_eq!((rec.by.as_str(), rec.prs.clone()), ("build/me", vec![1026]));
    l.release("merged");
}

#[test]
fn a_record_of_a_reused_pid_is_stale_too() {
    // The PID runs (it is this process), but with another start time: `pid_alive` says no, so the record is replaced.
    let t = tempfile::tempdir().unwrap();
    let me = std::process::id() as i32;
    let start = machine::proc_info(me).unwrap().start;
    write_record(t.path(), &Record { pid_start: start + 1, ..record(me, "build/old", &[1]) });
    let l = fresh(t.path(), "build/me");
    l.take(&[2]).unwrap();
    assert!(said(&l, "replaced").contains("not running"), "{:?}", l.lines());
    l.release("merged");
}

#[test]
fn a_held_lock_is_never_broken_even_when_its_record_names_a_dead_pid() {
    let t = tempfile::tempdir().unwrap();
    let other = machine::try_lock(&t.path().join(LOCK_FILE)).unwrap().expect("the test holds the lock");
    write_record(t.path(), &record(48211, "build/gone", &[1024]));
    let c = FakeClock(Cell::new(0));
    let mut l = lane(t.path(), "build/me", Duration::from_secs(20), &c);
    l.alive = dead;
    let why = l.take(&[1026]).unwrap_err();
    assert!(why.contains("held by a process that left no live record"), "{why}");
    assert_eq!(look(t.path(), &dead).unwrap(), State::HeldNoRecord);
    // Nothing was replaced or removed, and the lock is still the test's.
    assert_eq!(serde_json::from_str::<Record>(&std::fs::read_to_string(t.path().join(RECORD_FILE)).unwrap()).unwrap().by, "build/gone");
    assert!(machine::try_lock(&t.path().join(LOCK_FILE)).unwrap().is_none());
    drop(other);
    // No record at all while held reads the same; an unreadable one is said so and left alone.
    let other = lock_soon(&t.path().join(LOCK_FILE));
    std::fs::remove_file(t.path().join(RECORD_FILE)).unwrap();
    assert_eq!(look(t.path(), &dead).unwrap(), State::HeldNoRecord);
    std::fs::write(t.path().join(RECORD_FILE), "{not json").unwrap();
    assert_eq!(look(t.path(), &dead).unwrap(), State::Unreadable { held: true });
    drop(other);
    let l2 = fresh(t.path(), "build/me");
    l2.take(&[3]).unwrap();
    assert_eq!(said(&l2, "replaced"), "replaced an unreadable merge-lane record");
    l2.release("merged");
}

#[test]
fn a_record_field_that_fails_its_pattern_is_not_printed() {
    let r = Record { by: "evil`\nby".into(), started: "soon".into(), ..record(9, "x", &[]) };
    assert_eq!(r.holder(), "an unreadable holder (pid 9, merging nothing yet, since an unreadable time)");
}

#[test]
fn a_panic_releases_the_lane() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().to_path_buf();
    let r = std::thread::spawn(move || {
        let l = lane(&dir, "build/panics", DEFAULT_WAIT, &SystemClock);
        l.take(&[5]).unwrap();
        panic!("a merge that panics");
    })
    .join();
    assert!(r.is_err());
    assert!(!t.path().join(RECORD_FILE).exists(), "the record went with the unwinding");
    let l = fresh(t.path(), "build/next");
    l.take(&[6]).unwrap();
    l.release("merged");
}

#[test]
fn a_killed_holder_leaves_a_record_the_next_attempt_cleans() {
    // A process that is killed never runs its drops: the kernel frees the lock, the record stays, the next merge replaces it.
    let t = tempfile::tempdir().unwrap();
    let c = FakeClock(Cell::new(0));
    let l = lane(t.path(), "build/killed", DEFAULT_WAIT, &c);
    l.take(&[5]).unwrap();
    // Close the descriptor without removing the record: what the kernel does for a killed process.
    let g = std::mem::ManuallyDrop::new(l.st.borrow_mut().guard.take().unwrap());
    drop(unsafe { std::ptr::read(&g._file) });
    assert!(t.path().join(RECORD_FILE).exists());
    let mut next = fresh(t.path(), "build/next");
    next.alive = dead;
    next.take(&[6]).unwrap();
    assert!(said(&next, "replaced").starts_with("replaced a stale merge-lane record of build/killed"), "{:?}", next.lines());
    next.release("merged");
}

#[test]
fn a_child_started_while_the_lane_is_held_does_not_keep_it() {
    let t = tempfile::tempdir().unwrap();
    let c = FakeClock(Cell::new(0));
    let l = lane(t.path(), "build/parent", DEFAULT_WAIT, &c);
    l.take(&[5]).unwrap();
    let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    l.release("merged");
    let next = fresh(t.path(), "build/next");
    let got = next.take(&[6]);
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(got.is_ok(), "the child inherited no lock: {got:?}");
    next.release("merged");
}

#[test]
fn a_pause_lets_another_merge_in_and_resume_takes_it_back() {
    let t = tempfile::tempdir().unwrap();
    let c = FakeClock(Cell::new(0));
    let l = lane(t.path(), "build/waits-for-ci", DEFAULT_WAIT, &c);
    l.take(&[5]).unwrap();
    l.pause();
    assert!(!l.held() && !t.path().join(RECORD_FILE).exists());
    let other = fresh(t.path(), "build/other");
    other.take(&[6]).unwrap();
    other.release("merged");
    l.resume().unwrap();
    assert!(l.held());
    l.release("merged");
    assert_eq!(l.lines(), vec!["starting merge #5".to_string(), "done merge #5: merged".to_string()]);
}

#[test]
fn lane_wait_parses() {
    assert_eq!(parse_wait("0").unwrap(), Duration::ZERO);
    assert_eq!(parse_wait("90s").unwrap(), Duration::from_secs(90));
    assert_eq!(parse_wait("3m").unwrap(), DEFAULT_WAIT);
    assert!(parse_wait("2h").is_err() && parse_wait("soon").is_err());
}

// ---- through `merge_one`, against the fake forge -----------------------------------------------------------------------------

fn ctx_merge(forge: &FakeForge, home: &Path, lane: Option<&Lane>, quote: Option<&str>, dry_run: bool) -> (Outcome, Vec<String>) {
    let (ledger, errors) = (Ledger::at(home), Errors::at(home));
    let mut term = FakeTerminal::new(false, &[]);
    let mut ctx = Ctx { forge, ledger: &ledger, errors: &errors, term: &mut term, quote: quote.map(String::from), dry_run, git: None, session: None, settle: Duration::ZERO, now: || "2026-12-07T00:00:00Z".to_string(), refresh: None, claims: None, rollup: None, lane };
    let out = merge_one(&mut ctx, 7, None);
    (out, term.shown.clone())
}

#[test]
fn a_merge_holds_the_lane_and_announces_it() {
    let (t, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let f = FakeForge::default();
    f.with_ready_pr(7, "head7", &["docs/a.md"]);
    let c = FakeClock(Cell::new(0));
    let l = lane(t.path(), "build/me", DEFAULT_WAIT, &c);
    let (out, _) = ctx_merge(&f, home.path(), Some(&l), Some("merge #7"), false);
    assert!(matches!(out, Outcome::Merged { .. }), "{out:?}");
    assert_eq!(l.lines(), vec!["starting merge #7".to_string(), "done merge #7: merged".to_string()]);
    assert!(!l.held());
    // The ledger records the approval as before; nothing in it cites the lane.
    let rows = Ledger::at(home.path()).read();
    assert!(!serde_json::to_string(&rows).unwrap().contains("lane"), "{rows:?}");
}

#[test]
fn a_held_lane_refuses_the_merge_and_writes_nothing_and_two_homes_share_it() {
    let (t, home_a, home_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let f = FakeForge::default();
    f.with_ready_pr(7, "head7", &["docs/a.md"]);
    let c = FakeClock(Cell::new(0));
    let first = lane(t.path(), "build/first", DEFAULT_WAIT, &c);
    first.take(&[1024]).unwrap();
    // Another home, the same machine directory: the same lane.
    let second = lane(t.path(), "build/second", Duration::ZERO, &c);
    let (out, _) = ctx_merge(&f, home_b.path(), Some(&second), Some("merge #7"), false);
    let Outcome::Refused { reasons, .. } = &out else { panic!("{out:?}") };
    assert!(reasons[0].contains("held by build/first") && reasons[0].contains("merging #1024"), "{reasons:?}");
    assert!(!out.ok(), "a refusal exits 1");
    assert!(f.st.borrow().merged.is_empty());
    assert!(Ledger::at(home_b.path()).read().is_empty() && Errors::at(home_b.path()).entries().is_empty(), "nothing written for a held lane");
    first.release("merged");
    let _ = home_a;
}

#[test]
fn a_dry_run_takes_no_lane() {
    let (t, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let f = FakeForge::default();
    f.with_ready_pr(7, "head7", &["docs/a.md"]);
    let c = FakeClock(Cell::new(0));
    let first = lane(t.path(), "build/first", DEFAULT_WAIT, &c);
    first.take(&[1]).unwrap();
    let second = lane(t.path(), "build/second", Duration::ZERO, &c);
    let (out, _) = ctx_merge(&f, home.path(), Some(&second), None, true);
    assert!(matches!(out, Outcome::DryRun { .. }), "{out:?}");
    assert!(second.lines().is_empty());
    first.release("merged");
}

#[test]
fn holding_the_lane_is_never_approval() {
    // Without the operator's words, a merge is declined the same way with or without the lane, and the lane is released.
    let (t, home_a, home_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let f = FakeForge::default();
    f.with_ready_pr(7, "head7", &["docs/a.md"]);
    let c = FakeClock(Cell::new(0));
    let l = lane(t.path(), "build/me", DEFAULT_WAIT, &c);
    let (with, shown_with) = ctx_merge(&f, home_a.path(), Some(&l), None, false);
    let (without, shown_without) = ctx_merge(&f, home_b.path(), None, None, false);
    assert!(matches!(with, Outcome::Declined { .. }), "{with:?}");
    assert_eq!((with, shown_with), (without, shown_without));
    assert!(f.st.borrow().merged.is_empty() && Ledger::at(home_a.path()).read().is_empty());
    assert!(!l.held() && l.lines().last().unwrap() == "done merge #7: declined");
    assert!(l.lines().iter().all(|x| !x.contains("approv")), "{:?}", l.lines());
}

#[test]
fn under_auto_a_held_lane_is_no_error_and_the_pull_request_waits_for_the_next_poll() {
    let (t, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let f = FakeForge::default();
    f.with_ready_pr(7, "head7", &["docs/a.md"]);
    let c = FakeClock(Cell::new(1_000_000));
    let first = lane(t.path(), "build/first", DEFAULT_WAIT, &c);
    first.take(&[1]).unwrap();
    let mut session = lane(t.path(), "build/auto", Duration::ZERO, &c);
    session.mode = "auto";
    let (ledger, errors) = (Ledger::at(home.path()), Errors::at(home.path()));
    let mut term = FakeTerminal::new(false, &[]);
    let mut ctx = Ctx { forge: &f, ledger: &ledger, errors: &errors, term: &mut term, quote: None, dry_run: false, git: None, session: None, settle: Duration::ZERO, now: || "2026-12-07T00:00:00Z".to_string(), refresh: None, claims: None, rollup: None, lane: Some(&session) };
    let caps = super::super::auto::Caps { max_prs: 5, run_for: Duration::from_secs(3600), pause_after_errors: 1, idle: Duration::from_secs(300), poll: Duration::from_secs(60), batch: None };
    let att = super::super::record::Attestation::ChatQuote("run auto".into());
    let s = super::super::auto::run(&mut ctx, &caps, &att, &c, &|| false, &mut |_| {});
    assert_eq!((s.errors, s.merged.len()), (0, 0), "{:?}", s.reason);
    assert!(s.reason.starts_with("nothing to do"), "{}", s.reason);
    assert!(f.st.borrow().merged.is_empty());
    first.release("merged");
}

#[test]
fn a_fifo_record_does_not_block_and_reads_as_unreadable() {
    let t = tempfile::tempdir().unwrap();
    machine::ensure_dir(t.path()).unwrap();
    let fifo = std::ffi::CString::new(t.path().join(RECORD_FILE).to_str().unwrap()).unwrap();
    // SAFETY: mkfifo on a path in a fresh temporary directory.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let held = machine::try_lock(&t.path().join(LOCK_FILE)).unwrap().unwrap();
    let started = Instant::now();
    assert_eq!(look(t.path(), &dead).unwrap(), State::Unreadable { held: true });
    let c = FakeClock(Cell::new(0));
    let why = lane(t.path(), "build/me", Duration::ZERO, &c).take(&[1]).unwrap_err();
    assert!(why.contains("its record is unreadable"), "{why}");
    assert!(started.elapsed() < Duration::from_secs(2), "nothing blocked on the FIFO");
    drop(held);
}

#[test]
fn a_symlinked_or_oversized_record_is_unreadable_and_never_followed() {
    let t = tempfile::tempdir().unwrap();
    machine::ensure_dir(t.path()).unwrap();
    let elsewhere = t.path().join("elsewhere.json");
    std::fs::write(&elsewhere, serde_json::to_vec(&record(1, "build/x", &[1])).unwrap()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, t.path().join(RECORD_FILE)).unwrap();
    let held = machine::try_lock(&t.path().join(LOCK_FILE)).unwrap().unwrap();
    assert_eq!(look(t.path(), &|_, _| true).unwrap(), State::Unreadable { held: true });
    std::fs::remove_file(t.path().join(RECORD_FILE)).unwrap();
    let big = Record { by: "b".repeat(80), repo: "r".repeat(5000), ..record(1, "x", &[1]) };
    std::fs::write(t.path().join(RECORD_FILE), serde_json::to_vec(&big).unwrap()).unwrap();
    assert_eq!(look(t.path(), &|_, _| true).unwrap(), State::Unreadable { held: true });
    drop(held);
}

#[test]
fn a_record_naming_pull_request_zero_is_unreadable() {
    let t = tempfile::tempdir().unwrap();
    write_record(t.path(), &record(1, "build/x", &[0]));
    let held = machine::try_lock(&t.path().join(LOCK_FILE)).unwrap().unwrap();
    assert_eq!(look(t.path(), &|_, _| true).unwrap(), State::Unreadable { held: true });
    drop(held);
}
