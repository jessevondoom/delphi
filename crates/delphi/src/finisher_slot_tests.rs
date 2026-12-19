//! Spec 135 §23.5, the finisher's side (A9-L2): AC-A9-8, AC-A9-21, AC-A9-31 and erratum E1 item 1, against a fake machine (the
//! loads and a same-user process table) and a fake gate runner that reports a spawned child.

use super::*;
use crate::finisher_gates::{self as fg, GateCmd, Ran, Runner, Slotted, State};
use crate::machine::{Proc, ProcInfo, Snapshot};
use std::collections::HashMap;
use std::sync::Mutex;

const NOW: i64 = 1_765_000_000;

/// A fake machine, `Sync` so the renewal thread can share it: a host session `claude` 100 with its shell 101, and finishers
/// started from that shell (500, 600, 700).
struct M {
    load: Mutex<[f64; 3]>,
    procs: Mutex<HashMap<i32, Proc>>,
    me: Mutex<i32>,
}

impl M {
    fn new() -> M {
        let m = M { load: Mutex::new([4.0; 3]), procs: Mutex::new(HashMap::new()), me: Mutex::new(500) };
        m.add(1, 0, "launchd", 1);
        m.add(100, 1, "claude", 10);
        m.add(101, 100, "bash", 11);
        for f in [500, 600, 700] {
            m.add(f, 101, "delphi", f as u64 / 10);
        }
        m
    }
    fn add(&self, pid: i32, ppid: i32, exe: &str, start: u64) {
        self.procs.lock().unwrap().insert(pid, Proc { ppid, start, exe: exe.into(), start_unix: Some(start as i64) });
    }
    fn kill(&self, pid: i32) {
        self.procs.lock().unwrap().remove(&pid);
    }
    fn reparent(&self, pid: i32, ppid: i32) {
        if let Some(p) = self.procs.lock().unwrap().get_mut(&pid) {
            p.ppid = ppid;
        }
    }
    fn set_load(&self, l: f64) {
        *self.load.lock().unwrap() = [l; 3];
    }
    fn me(&self, pid: i32) {
        *self.me.lock().unwrap() = pid;
    }
}

impl Machine for M {
    fn load(&self) -> Option<[f64; 3]> {
        Some(*self.load.lock().unwrap())
    }
    fn proc_info(&self, pid: i32) -> Option<ProcInfo> {
        self.procs.lock().unwrap().get(&pid).map(|p| ProcInfo { ppid: p.ppid, comm: p.exe.clone(), start: p.start })
    }
    fn alive(&self, pid: i32, start: u64) -> bool {
        self.procs.lock().unwrap().get(&pid).map(|p| p.start) == Some(start)
    }
    fn my_pid(&self) -> i32 {
        *self.me.lock().unwrap()
    }
    fn snapshot(&self) -> Result<Snapshot, String> {
        Ok(Snapshot { procs: self.procs.lock().unwrap().clone(), unreadable: Vec::new() })
    }
}

fn args<'a>(dir: &'a Path, setup: &'a Setup, wait_secs: u64) -> TakeArgs<'a> {
    TakeArgs { dir, what: "gates build/135-a9-l2".into(), by: "build/135-a9-l2".into(), repo: None, wait_secs, setup }
}

fn register(dir: &Path) -> forge_heavy::File {
    serde_json::from_slice(&std::fs::read(dir.join("heavy.json")).unwrap()).unwrap()
}

/// A gate runner whose cargo children appear in the fake table under the finisher (`500`) while they run: it records each
/// child's environment and, right after `spawned`, what the register's entry holds for it.
struct Fake<'m> {
    m: &'m M,
    dir: PathBuf,
    next: i32,
    answers: Vec<bool>,
    envs: Vec<Vec<(String, String)>>,
    seen_at_spawn: Vec<bool>,
    plain: Vec<GateCmd>,
    /// Moves the faked clock between children (to show the renewal).
    between: Box<dyn FnMut(&M) + 'm>,
}

impl Runner for Fake<'_> {
    fn run(&mut self, _repo: &Path, cmd: &GateCmd) -> Ran {
        self.plain.push(cmd.clone());
        Ran { started: true, ok: true, output: String::new() }
    }
    fn run_child(&mut self, _repo: &Path, _cmd: &GateCmd, env: &[(String, String)], spawned: &mut dyn FnMut(u32) -> Result<(), String>) -> Ran {
        let pid = self.next;
        self.next += 1;
        self.m.add(pid, self.m.my_pid(), "cargo", 900 + pid as u64);
        self.envs.push(env.to_vec());
        let rec = spawned(pid as u32);
        let f = register(&self.dir);
        self.seen_at_spawn.push(f.entries.iter().any(|e| e.child.as_ref().is_some_and(|c| c.pid == pid) && e.seen.iter().any(|s| s.pid == pid && s.top)));
        self.m.kill(pid);
        (self.between)(self.m);
        Ran { started: true, ok: rec.is_ok() && self.answers.remove(0), output: String::new() }
    }
}

fn fake<'m>(m: &'m M, dir: &Path, answers: Vec<bool>) -> Fake<'m> {
    Fake { m, dir: dir.to_path_buf(), next: 510, answers, envs: Vec::new(), seen_at_spawn: Vec::new(), plain: Vec::new(), between: Box::new(|_| {}) }
}

/// specs/135 AC-A9-8: the finisher takes a slot as its own owner; each cargo child sees `CARGO_BUILD_JOBS=<build_jobs>` and the
/// lean variables, never `DELPHI_SLOT_ID`; the slot is released on success and on failure.
#[test]
fn finish_gates_takes_a_slot_and_sets_jobs() {
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    let setup = Setup::auto(8);
    let clock = || NOW;
    for (answers, passed) in [(vec![true, true], true), (vec![true, false], false)] {
        let mut notes = Vec::new();
        let slot = take(&args(t.path(), &setup, 600), &m, &clock, &mut |s| assert_eq!(s, 0, "no wait with room"), &mut notes).unwrap();
        let e = register(t.path()).entries.into_iter().find(|e| e.id == slot.id).unwrap();
        let o = e.owner.clone().unwrap();
        assert_eq!((o.kind.as_str(), o.pid, e.what.as_str(), e.expect_min, e.slot), ("finisher", 500, "gates build/135-a9-l2", 25, Some(true)));
        assert_eq!(o.host.as_deref(), Some("claude"), "the session root above is recorded for display");
        let mut f = fake(&m, t.path(), answers);
        let mut sleep = |s: u64| assert_eq!(s, 0, "no wait in the build band");
        let mut hook = Hook { slot: &slot, m: &m, setup: &setup, clock: &clock, sleep: &mut sleep, wait_secs: 600, notes: Vec::new() };
        let r = fg::run(Path::new("/r"), Path::new("/bin/delphi"), &mut Slotted { inner: &mut f, hook: &mut hook, halt: None });
        assert_eq!(r.iter().all(|g| g.state == State::Passed), passed, "{:?}", r);
        assert_eq!(f.envs.len(), 2, "cargo test and clippy ran under the slot");
        for env in &f.envs {
            assert!(env.contains(&("CARGO_BUILD_JOBS".into(), "3".into())) && env.contains(&("CARGO_INCREMENTAL".into(), "0".into())) && env.contains(&("CARGO_PROFILE_DEV_DEBUG".into(), "0".into())), "{env:?}");
            assert!(env.iter().all(|(k, _)| k != "DELPHI_SLOT_ID"), "{env:?}");
        }
        if passed {
            assert_eq!(f.plain.len(), 1, "the lint is not cargo: it runs plainly");
        }
        assert_eq!(slot.release(&m, NOW).unwrap(), format!("slot {} released", slot.id));
        assert!(register(t.path()).entries.is_empty(), "released on {}", if passed { "success" } else { "failure" });
    }
}

/// specs/135 AC-A9-8: each child is in the entry's `seen` (top-level) and is its `child` right after its spawn, before the next
/// gate starts.
#[test]
fn finish_gates_records_child_in_seen() {
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    let setup = Setup::auto(8);
    let clock = || NOW;
    let slot = take(&args(t.path(), &setup, 600), &m, &clock, &mut |_| {}, &mut Vec::new()).unwrap();
    let mut f = fake(&m, t.path(), vec![true, true]);
    let mut sleep = |_: u64| {};
    let mut hook = Hook { slot: &slot, m: &m, setup: &setup, clock: &clock, sleep: &mut sleep, wait_secs: 600, notes: Vec::new() };
    fg::run(Path::new("/r"), Path::new("/bin/delphi"), &mut Slotted { inner: &mut f, hook: &mut hook, halt: None });
    assert_eq!(f.seen_at_spawn, vec![true, true]);
    // A slot that is gone (removed by hand here) starts no further cargo child: the step boundary's renewal refuses it.
    let mut file = register(t.path());
    file.entries.clear();
    std::fs::write(t.path().join("heavy.json"), serde_json::to_vec(&file).unwrap()).unwrap();
    let mut f = fake(&m, t.path(), vec![true, true]);
    let mut hook = Hook { slot: &slot, m: &m, setup: &setup, clock: &clock, sleep: &mut sleep, wait_secs: 600, notes: Vec::new() };
    let r = fg::run(Path::new("/r"), Path::new("/bin/delphi"), &mut Slotted { inner: &mut f, hook: &mut hook, halt: None });
    assert!(f.envs.is_empty() && matches!(&r[0].state, State::Held { why } if why.starts_with("the build slot was lost")), "{:?}", r);
}

/// specs/135 AC-A9-8: with no free slot the finisher waits up to `--slot-wait`, saying so once, then is refused: no gate runs.
#[test]
fn finish_gates_without_a_slot_runs_no_gate() {
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    let setup = Setup::auto(8);
    let clock = || NOW;
    for f in [600, 700] {
        m.me(f);
        take(&args(t.path(), &setup, 0), &m, &clock, &mut |_| {}, &mut Vec::new()).unwrap();
    }
    m.me(500);
    let (mut sleeps, mut notes) = (0, Vec::new());
    let r = take(&args(t.path(), &setup, 30), &m, &clock, &mut |s| sleeps += s, &mut notes);
    let why = r.unwrap_err();
    assert!(why.contains("no build slot free: 2 of 2 in use"), "{why}");
    assert_eq!(sleeps, 30, "polled every 10 s for --slot-wait");
    assert_eq!(notes.iter().filter(|n| n.starts_with("waiting for a build slot (2/2 in use: gates build/135-a9-l2, gates build/135-a9-l2; band build)")).count(), 1, "{notes:?}");
    assert_eq!(register(t.path()).entries.len(), 2, "nothing recorded for the refused finisher");
    // Outside the build band a take is refused the same way.
    m.set_load(20.0);
    let t2 = tempfile::tempdir().unwrap();
    assert!(take(&args(t2.path(), &setup, 0), &m, &clock, &mut |_| {}, &mut Vec::new()).unwrap_err().contains("band api"));
}

/// specs/135 AC-A9-21: a finisher killed by `SIGKILL` after it recorded its running cargo child: the slot stays while that
/// child, re-parented to PID 1, or its descendants live, and the next read after them clears it.
#[test]
fn killed_finisher_keeps_the_slot_for_its_child() {
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    let setup = Setup::auto(8);
    let slot = take(&args(t.path(), &setup, 0), &m, &|| NOW, &mut |_| {}, &mut Vec::new()).unwrap();
    m.add(510, 500, "cargo", 951);
    slot.record_child(510, &m, NOW).unwrap();
    m.add(511, 510, "rustc", 952);
    // SIGKILL: no handler runs; the cargo is re-parented to PID 1.
    m.kill(500);
    m.reparent(510, 1);
    let later = NOW + 3 * 3600;
    let (live, _) = forge_heavy::live(t.path(), later, &m).unwrap();
    assert_eq!(live.len(), 1, "kept for its child, past until and with its owner dead");
    m.kill(510);
    m.reparent(511, 1);
    assert_eq!(forge_heavy::live(t.path(), later, &m).unwrap().0.len(), 1, "kept for the rustc the cargo started (seen at the last read)");
    m.kill(511);
    let (live, cleared) = forge_heavy::live(t.path(), later, &m).unwrap();
    assert!(live.is_empty() && cleared.iter().any(|c| c.contains(&format!("cleared stale slot {}", slot.id))), "{cleared:?}");
}

/// specs/135 AC-A9-31 (the finisher side): an entry held across two gates, the faked clock moved past the first `until` between
/// them, is still live, because the renewal ran every `min(5 min, expect / 2)`.
#[test]
fn finisher_renews_between_gates() {
    assert_eq!(renew_every_secs(EXPECT_MIN), 300);
    assert_eq!(renew_every_secs(MIN_EXPECT_FOR_TEST), 300);
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    let setup = Setup::auto(8);
    let now = std::sync::atomic::AtomicI64::new(NOW);
    let clock = || now.load(std::sync::atomic::Ordering::SeqCst);
    let slot = take(&args(t.path(), &setup, 0), &m, &clock, &mut |_| {}, &mut Vec::new()).unwrap();
    let first_until = delphi_core::time::parse_rfc3339(&register(t.path()).entries[0].until).unwrap();
    let mut f = fake(&m, t.path(), vec![true, true]);
    // Between the two gates an hour passes; the renewal thread's tick renews at each 5 minutes of it.
    f.between = Box::new(|m: &M| {
        for _ in 0..12 {
            now.fetch_add(renew_every_secs(EXPECT_MIN) as i64, std::sync::atomic::Ordering::SeqCst);
            slot.renew(m, clock()).unwrap();
        }
    });
    let mut sleep = |_: u64| {};
    let mut hook = Hook { slot: &slot, m: &m, setup: &setup, clock: &clock, sleep: &mut sleep, wait_secs: 600, notes: Vec::new() };
    let r = fg::run(Path::new("/r"), Path::new("/bin/delphi"), &mut Slotted { inner: &mut f, hook: &mut hook, halt: None });
    assert!(clock() > first_until, "the clock moved past the first until");
    assert!(r.iter().all(|g| g.state == State::Passed), "{:?}", r);
    assert_eq!(f.envs.len(), 2, "the second gate ran under the same live slot");
    let e = &register(t.path()).entries[0];
    assert_eq!(e.id, slot.id);
    assert!(delphi_core::time::parse_rfc3339(&e.until).unwrap() > clock());
    // Without renewal the same hour drops the entry at the next read.
    let t2 = tempfile::tempdir().unwrap();
    let s2 = take(&args(t2.path(), &setup, 0), &m, &|| NOW, &mut |_| {}, &mut Vec::new()).unwrap();
    assert!(s2.renew(&m, NOW + 3600).is_err(), "past until with no build process: gone");
}

/// The renewal thread (§23.2.5 item 2) is told to stop when the gates end: `with_renewer` returns the gates' value at once, not
/// after the thread's 5-minute tick. (The renewal itself is `FinisherSlot::renew`, tested in `finisher_renews_between_gates`.)
#[test]
fn the_renewal_thread_stops_with_the_gates() {
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    let setup = Setup::auto(8);
    let slot = take(&args(t.path(), &setup, 0), &m, &|| NOW, &mut |_| {}, &mut Vec::new()).unwrap();
    let started = std::time::Instant::now();
    let v = with_renewer(&slot, &m, &|| NOW, || 7);
    assert_eq!(v, 7);
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "the thread is told to stop at once, not after its 5 minutes");
}

/// specs/135 E1 item 1 (Reading A, Needs an erratum in the tracker): when the band rises between gates, the next gate waits,
/// renewing, for up to `--slot-wait`; a return to `build` lets it run, otherwise it and the rest are `not run (band api)`.
#[test]
fn finisher_defers_a_gate_when_the_band_rises() {
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    let setup = Setup::auto(8);
    let clock = || NOW;
    let slot = take(&args(t.path(), &setup, 0), &m, &clock, &mut |_| {}, &mut Vec::new()).unwrap();
    // The band stays api: the clippy gate waits 30 s (three polls), then it and the lint are held.
    let mut f = fake(&m, t.path(), vec![true, true]);
    f.between = Box::new(|m: &M| m.set_load(20.0));
    let mut slept = 0;
    let mut sleep = |s: u64| slept += s;
    let mut hook = Hook { slot: &slot, m: &m, setup: &setup, clock: &clock, sleep: &mut sleep, wait_secs: 30, notes: Vec::new() };
    let mut sl = Slotted { inner: &mut f, hook: &mut hook, halt: None };
    let r = fg::run(Path::new("/r"), Path::new("/bin/delphi"), &mut sl);
    drop(sl);
    assert_eq!(r[0].state, State::Passed);
    assert_eq!((r[1].state.clone(), r[2].state.clone()), (State::Held { why: "band api".into() }, State::Held { why: "band api".into() }));
    assert!(fg::report(&r).contains("2/3 not run (band api): cargo clippy"), "{}", fg::report(&r));
    assert!(fg::checked_lines(&r).contains("(not run: band api)"));
    assert_eq!(hook.notes.len(), 1, "said once: {:?}", hook.notes);
    assert_eq!(f.envs.len(), 1, "no cargo started in the api band");
    assert!(f.plain.is_empty(), "the lint after a held gate does not run");
    drop(hook);
    assert_eq!(slept, 30);
    assert_eq!(register(t.path()).entries.len(), 1, "the slot is kept while deferred");
    // The band returns during the wait: the gate runs.
    m.set_load(4.0);
    let mut f = fake(&m, t.path(), vec![true, true]);
    f.between = Box::new(|m: &M| m.set_load(20.0));
    let polls = std::cell::Cell::new(0);
    let mut sleep = |_: u64| {
        polls.set(polls.get() + 1);
        m.set_load(4.0);
    };
    let mut hook = Hook { slot: &slot, m: &m, setup: &setup, clock: &clock, sleep: &mut sleep, wait_secs: 600, notes: Vec::new() };
    let r = fg::run(Path::new("/r"), Path::new("/bin/delphi"), &mut Slotted { inner: &mut f, hook: &mut hook, halt: None });
    assert!(r.iter().all(|g| g.state == State::Passed), "{:?}", r);
    assert_eq!(polls.get(), 1);
    assert_eq!(f.envs.len(), 2);
}

const MIN_EXPECT_FOR_TEST: u32 = 10;

/// specs/135 AC-A9-7 (the finisher part) and AC-A9-8: a slot's cargo child runs at niceness 19 with the slot's environment, set
/// in the child before it runs; this process keeps its own priority, and a plain run is not reniced. A record that fails is
/// reported as a failed run, after the child has been waited on (never signalled).
#[cfg(unix)]
#[test]
fn finisher_sets_niceness_only_in_its_children() {
    let t = tempfile::tempdir().unwrap();
    let cmd = GateCmd { program: "/bin/sh".into(), args: vec!["-c".into(), "echo nice=$(ps -o nice= -p $$ | tr -d ' '); echo jobs=$CARGO_BUILD_JOBS; echo slot=${DELPHI_SLOT_ID:-none}".into()], env: Vec::new() };
    // SAFETY: getpriority only reads this process's own priority.
    let mine = || unsafe { libc::getpriority(libc::PRIO_PROCESS as _, 0) };
    let before = mine();
    let mut pids = Vec::new();
    let r = fg::SystemRunner.run_child(t.path(), &cmd, &[("CARGO_BUILD_JOBS".into(), "3".into()), ("DELPHI_SLOT_ID".into(), "s-x".into())], &mut |p| {
        pids.push(p);
        Ok(())
    });
    assert!(r.started && r.ok && r.output.contains("nice=19") && r.output.contains("jobs=3") && r.output.contains("slot=none"), "the real child has no DELPHI_SLOT_ID: {r:?}");
    assert_eq!(pids.len(), 1, "the child was reported right after its spawn");
    assert_eq!(mine(), before, "this process keeps its own priority");
    let plain = fg::SystemRunner.run(t.path(), &cmd);
    assert!(plain.output.contains(&format!("nice={}", before)), "{plain:?}");
    let failed = fg::SystemRunner.run_child(t.path(), &cmd, &[], &mut |_| Err("register locked (faked)".into()));
    assert!(failed.started && !failed.ok && failed.output.contains("nice=19") && failed.output.contains("could not record this process (register locked (faked))"), "{failed:?}");
}

/// Needs an erratum (A9-L2, red-team P1-2): started as `AGENTS.md` says (`cargo run … forge finish --gates`), the parent `cargo`
/// is not charged beside the finisher's slot while the finisher lives, so with `build_slots` 1 the finisher can take its slot.
#[test]
fn cargo_run_launcher_is_not_charged_beside_its_finisher() {
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    let cfg = slots::Config::from_text("[forge]\nbuild_slots = 1\n", 8).unwrap();
    let setup = Setup { cfg, legacy: Vec::new(), legacy_note: None, legacy_unparsed: 0 };
    // claude 100 → bash 101 → cargo 400 (`cargo run`) → delphi 500 (the finisher).
    m.add(400, 101, "cargo", 40);
    m.reparent(500, 400);
    let slot = take(&args(t.path(), &setup, 0), &m, &|| NOW, &mut |_| {}, &mut Vec::new()).expect("the launcher is not charged");
    // Its cargo children are the finisher's; the capacity in use stays 1.
    m.add(510, 500, "cargo", 951);
    m.add(511, 510, "rustc", 952);
    slot.record_child(510, &m, NOW).unwrap();
    let file = register(t.path());
    let snap = m.snapshot().unwrap();
    let acct = slots::account(&snap, &file, &[]);
    assert_eq!(slots::capacity(&file, &acct, &snap, &setup).used, 1);
    // Another finisher is refused at 1 of 1, not 2.
    m.me(600);
    let why = take(&args(t.path(), &setup, 0), &m, &|| NOW, &mut |_| {}, &mut Vec::new()).unwrap_err();
    assert!(why.contains("1 of 1 in use, 2 with this one"), "{why}");
    // Once the finisher is gone, the `cargo run` is charged again (as unreserved under its host session).
    m.kill(510);
    m.kill(511);
    m.kill(500);
    let mut file = register(t.path());
    file.entries.clear();
    let acct = slots::account(&snap_of(&m), &file, &[]);
    assert_eq!(slots::capacity(&file, &acct, &snap_of(&m), &setup).used, 1, "the bare cargo 400 is charged");
}

fn snap_of(m: &M) -> Snapshot {
    m.snapshot().unwrap()
}

/// Red-team P2-1: a fast-tier gate the slot held back reports the band, not "the fast tier failed".
#[test]
fn a_band_held_fast_tier_reports_the_band() {
    let held = fg::GateResult { shown: "cargo clippy -p a".into(), state: State::Held { why: "band api".into() }, flaky: Vec::new() };
    let passed = fg::GateResult { shown: "cargo test -p a".into(), state: State::Passed, flaky: Vec::new() };
    let t = fg::Tiered { selection: crate::finisher_fast::Selection::Crates { crates: vec!["a".into()], why: Vec::new() }, fast: vec![passed, held], full: None, fast_only: false, docs: false };
    let r = fg::report_tiered(&t);
    assert!(r.contains("full gates: not run (band api)") && !r.contains("the fast tier failed"), "{r}");
    let c = fg::checked_lines_tiered(&t, Path::new("/bin/delphi"), Path::new("/r"));
    assert!(c.contains("(not run: band api)") && !c.contains("the fast tier failed"), "{c}");
}
