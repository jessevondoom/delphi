//! Spec 135 §23.5: AC-A9-2 to AC-A9-7, AC-A9-19, AC-A9-20, AC-A9-30 to AC-A9-34 and AC-A9-36 to AC-A9-39 (with erratum E1)
//! against a fake machine: the loads and a same-user process table (parents, start times, executable names) set by the test.

use super::*;
use crate::forge_heavy::{StartReq, Thresholds};
use crate::machine::{Proc, ProcInfo};
use std::cell::{Cell, RefCell};

const NOW: i64 = 1_765_000_000;

fn absent() -> crate::forge_slots_legacy::Report {
    crate::forge_slots_legacy::Report::Absent
}

pub struct M {
    pub load: RefCell<Option<[f64; 3]>>,
    pub procs: RefCell<HashMap<i32, Proc>>,
    pub unreadable: RefCell<Vec<(i32, String, String)>>,
    pub daemons: Vec<(i32, i64)>,
    pub me: Cell<i32>,
    pub reads: RefCell<BTreeSet<&'static str>>,
    pub fail_snapshot: Cell<bool>,
}

impl M {
    /// Two host sessions under PID 1: A (`claude` 100, its shell 101, this `delphi` 102), B (`claude` 200, 201, 202) and C
    /// (`copilot` 300, 301, 302).
    pub fn new() -> M {
        let m = M { load: RefCell::new(Some([4.0, 4.0, 4.0])), procs: RefCell::new(HashMap::new()), unreadable: RefCell::new(vec![]), daemons: vec![], me: Cell::new(102), reads: RefCell::new(BTreeSet::new()), fail_snapshot: Cell::new(false) };
        m.add(1, 0, "launchd", 1);
        for (root, exe) in [(100, "claude"), (200, "claude"), (300, "copilot")] {
            m.add(root, 1, exe, root as u64 / 10);
            m.add(root + 1, root, "bash", root as u64 / 10 + 1);
            m.add(root + 2, root + 1, "delphi", root as u64 / 10 + 2);
        }
        m
    }
    pub fn add(&self, pid: i32, ppid: i32, exe: &str, start: u64) {
        self.procs.borrow_mut().insert(pid, Proc { ppid, start, exe: exe.into(), start_unix: Some(start as i64) });
    }
    pub fn kill(&self, pid: i32) {
        self.procs.borrow_mut().remove(&pid);
    }
    pub fn reparent(&self, pid: i32, ppid: i32) {
        if let Some(p) = self.procs.borrow_mut().get_mut(&pid) {
            p.ppid = ppid;
        }
    }
    fn set_load(&self, l: f64) {
        *self.load.borrow_mut() = Some([l, l, l]);
    }
}

impl Machine for M {
    fn load(&self) -> Option<[f64; 3]> {
        self.reads.borrow_mut().insert("load");
        *self.load.borrow()
    }
    fn proc_info(&self, pid: i32) -> Option<ProcInfo> {
        self.reads.borrow_mut().insert("proc_info");
        self.procs.borrow().get(&pid).map(|p| ProcInfo { ppid: p.ppid, comm: p.exe.clone(), start: p.start })
    }
    fn alive(&self, pid: i32, start: u64) -> bool {
        self.reads.borrow_mut().insert("alive");
        self.procs.borrow().get(&pid).map(|p| p.start) == Some(start)
    }
    fn my_pid(&self) -> i32 {
        self.me.get()
    }
    fn snapshot(&self) -> Result<Snapshot, String> {
        self.reads.borrow_mut().insert("snapshot");
        if self.fail_snapshot.get() {
            return Err("proc_listpids failed (faked)".into());
        }
        Ok(Snapshot { procs: self.procs.borrow().clone(), unreadable: self.unreadable.borrow().clone() })
    }
    fn daemons(&self) -> Vec<(i32, i64)> {
        self.reads.borrow_mut().insert("daemons");
        self.daemons.clone()
    }
}

fn treq<'a>(dir: &'a Path, what: &'a str, s: &'a Setup, now: i64) -> TakeReq<'a> {
    TakeReq { dir, what, expect_min: None, wait_secs: 0, tier: None, by: "build/x".into(), repo: None, force: false, json: false, setup: s, now }
}

fn take_as(m: &M, me: i32, dir: &Path, what: &str, s: &Setup, now: i64) -> Out {
    m.me.set(me);
    take(&treq(dir, what, s, now), m, &mut |_, _| {})
}

fn id_of(o: &Out) -> String {
    assert_eq!(o.code, 0, "{}{}", o.out, o.err);
    o.out.split_whitespace().nth(1).unwrap().to_string()
}

fn file(dir: &Path) -> File {
    serde_json::from_slice(&std::fs::read(dir.join("heavy.json")).unwrap()).unwrap()
}

fn status_json(m: &M, dir: &Path, s: &Setup, now: i64) -> Value {
    let t = tempfile::tempdir().unwrap();
    let o = status(&StatusReq { dir, repo: t.path(), cargo_home: t.path().join("cargo"), env_jobs: None, setup: s, json: true, now, legacy: &absent }, m);
    assert_eq!(o.code, 0, "{}", o.err);
    serde_json::from_str(&o.out).unwrap()
}

fn status_text(m: &M, dir: &Path, s: &Setup, now: i64) -> String {
    let t = tempfile::tempdir().unwrap();
    status(&StatusReq { dir, repo: t.path(), cargo_home: t.path().join("cargo"), env_jobs: None, setup: s, json: false, now, legacy: &absent }, m).out
}

fn used(m: &M, dir: &Path, s: &Setup, now: i64) -> u64 {
    status_json(m, dir, s, now)["capacity"]["used"].as_u64().unwrap()
}

fn heavy(m: &M, me: i32, dir: &Path, s: &Setup) -> Out {
    m.me.set(me);
    forge_heavy::start(&StartReq { dir, what: "cargo build", expect_min: 25, pid: None, by: "build/h".into(), repo: None, force: false, json: false, thresholds: Thresholds::default(), now: NOW, tier: None, setup: s }, m)
}

// ------------------------------------------------------------------------------------------------------------- AC-A9-2, 3

#[test]
fn slot_defaults_follow_the_core_count() {
    // specs/135 AC-A9-2
    for (cores, slots, build, host, jobs) in [(2, 1, 3.0, 7.5, 1), (4, 1, 6.0, 15.0, 3), (8, 2, 12.0, 30.0, 3), (16, 4, 24.0, 60.0, 3)] {
        let c = Config::auto(cores);
        assert_eq!((c.build_slots.0, c.build_load.0, c.host_only_load.0, c.build_jobs.0), (slots, build, host, jobs), "{cores} cores");
        assert!(c.build_slots.1 && c.build_load.1 && c.build_jobs.1);
    }
    let c = Config::from_text("[forge]\nbuild_slots = 3\nbuild_jobs = 5\nbuild_load = \"auto\"\nslot_expect = \"45m\"", 8).unwrap();
    assert_eq!((c.build_slots, c.build_jobs, c.build_load, c.slot_expect_min), ((3, false), (5, false), (12.0, true), (45, false)));
    for bad in ["build_load = 40", "build_load = 30", "slot_expect = \"9m\"", "slot_expect = \"5h\"", "build_slots = 0", "build_jobs = 0", "build_slots = \"two\""] {
        assert!(Config::from_text(&format!("[forge]\n{bad}"), 8).is_err(), "{bad} is refused at load");
    }
    let c = Config::from_text("[forge]\nheavy_start_load = 20", 8).unwrap();
    assert_eq!(c.build_load, (20.0, false));
    assert!(c.notes[0].contains("heavy_start_load is read as build_load"));
}

#[test]
fn band_is_read_from_the_one_minute_load() {
    // specs/135 AC-A9-3
    let c = Config::auto(8);
    let b = |one: f64| band(Some([one, 0.0, 0.0]), &c);
    assert_eq!((b(11.9), b(12.0), b(30.0), b(30.1)), (Band::Build, Band::Api, Band::Api, Band::HostOnly));
    assert_eq!(band(None, &c), Band::Api);
}

#[test]
fn slot_take_needs_both_loads_under_build_load() {
    // specs/135 AC-A9-3: a dip in the 1-minute load does not start a build in a busy period.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    *m.load.borrow_mut() = Some([5.0, 13.0, 13.0]);
    let o = take_as(&m, 102, t.path(), "x", &s, NOW);
    assert_eq!(o.code, 1, "{}", o.out);
    assert!(o.err.contains("band build") && o.err.contains("5-minute"), "{}", o.err);
    assert!(!t.path().join("heavy.json").exists() || file(t.path()).entries.is_empty());
}

// ---------------------------------------------------------------------------------------------------------------- AC-A9-4

#[test]
fn slot_take_refuses_past_capacity() {
    // specs/135 AC-A9-4
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "test a", &s, NOW));
    let b = id_of(&take_as(&m, 202, t.path(), "test b", &s, NOW));
    let c = take_as(&m, 302, t.path(), "test c", &s, NOW);
    assert_eq!(c.code, 1);
    assert!(c.err.contains(&a) && c.err.contains(&b) && c.err.contains("band build") && c.err.contains("2 of 2 in use, 3 with this one"), "{}", c.err);
    assert_eq!(file(t.path()).entries.len(), 2);
}

#[test]
fn heavy_entries_count_toward_slots() {
    // specs/135 AC-A9-4: a plain `heavy start` entry counts toward capacity.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    assert_eq!(heavy(&m, 102, t.path(), &s).code, 0);
    id_of(&take_as(&m, 202, t.path(), "b", &s, NOW));
    assert_eq!(take_as(&m, 302, t.path(), "c", &s, NOW).code, 1);
}

#[test]
fn slot_take_race_has_one_winner() {
    // specs/135 AC-A9-4: two takes of the last slot at once; the register's lock lets exactly one in.
    let t = tempfile::tempdir().unwrap();
    let s = Setup::auto(8);
    id_of(&take_as(&M::new(), 302, t.path(), "c", &s, NOW));
    let dir = t.path().to_path_buf();
    let hs: Vec<_> = [102, 202]
        .into_iter()
        .map(|me| {
            let dir = dir.clone();
            std::thread::spawn(move || take_as(&M::new(), me, &dir, "race", &Setup::auto(8), NOW).code)
        })
        .collect();
    let mut codes: Vec<i32> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    codes.sort();
    assert_eq!(codes, vec![0, 1]);
    assert_eq!(file(t.path()).entries.len(), 2);
}

// ---------------------------------------------------------------------------------------------------------------- AC-A9-5

#[test]
fn dead_holder_frees_its_slot() {
    // specs/135 AC-A9-5: an owner that is dead, or reused (another start time), with no build process, frees its slot.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.kill(100);
    let o = status_text(&m, t.path(), &s, NOW + 60);
    assert!(file(t.path()).entries.is_empty(), "{o}");
    m.add(100, 1, "claude", 10);
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(100, 1, "claude", 99);
    assert_eq!(used(&m, t.path(), &s, NOW), 0, "a reused PID is a dead owner");
}

#[test]
fn expired_slot_with_live_descendant_is_kept() {
    // specs/135 AC-A9-5
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(110, 101, "cargo", 20);
    m.add(111, 110, "rustc", 21);
    let later = NOW + 3 * 3600;
    assert!(status_text(&m, t.path(), &s, later).contains("expired, still running"));
    assert_eq!(file(t.path()).entries.len(), 1);
    m.kill(110);
    m.kill(111);
    status_text(&m, t.path(), &s, later);
    assert!(file(t.path()).entries.is_empty(), "past until with no build process: cleared");
}

#[test]
fn other_roots_cargo_keeps_nothing() {
    // specs/135 AC-A9-5: a cargo whose nearest root is another session keeps nothing of this slot.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(210, 201, "cargo", 30);
    for p in [100, 101, 102] {
        m.kill(p);
    }
    status_text(&m, t.path(), &s, NOW + 60);
    assert!(file(t.path()).entries.is_empty());
}

#[test]
fn dropped_slot_field_still_counts() {
    // specs/135 AC-A9-5: an older binary's entry (no slot, owner or admitted) still counts, and status says the cap is advisory.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let old = Entry { id: "h_0000abcd".into(), what: "old".into(), by: "old".into(), pid: 200, pid_start: 20, started: delphi_core::time::format_unix_millis(NOW, 0), expect_min: 30, until: delphi_core::time::format_unix_millis(NOW + 3600, 0), ..Entry::default() };
    std::fs::write(t.path().join("heavy.json"), serde_json::to_vec(&File { version: 1, entries: vec![old] }).unwrap()).unwrap();
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    assert_eq!(take_as(&m, 302, t.path(), "c", &s, NOW).code, 1);
    assert!(status_text(&m, t.path(), &s, NOW).contains("cap advisory: an older writer was seen"));
}

// ---------------------------------------------------------------------------------------------------------------- AC-A9-6

fn fields(dir: &Path) -> Vec<(String, Option<Owner>, String, String, u32)> {
    file(dir).entries.into_iter().map(|e| (e.id, e.owner, e.until, e.what, e.expect_min)).collect()
}

#[test]
fn slot_renew_and_release_only_by_owner() {
    // specs/135 AC-A9-6 and AC-A9-19 (a `--by` label plays no part: renew and release read the caller's root only).
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    let before = fields(t.path());
    m.me.set(202);
    assert_eq!(renew(t.path(), Some(&a), None, false, &s, NOW + 60, &m).code, 1);
    assert_eq!(release(t.path(), Some(&a), false, NOW + 60, &m).code, 1);
    assert_eq!(fields(t.path()), before);
    m.me.set(102);
    assert_eq!(renew(t.path(), Some(&a), None, false, &s, NOW + 600, &m).code, 0);
    assert_eq!(delphi_core::time::parse_rfc3339(&file(t.path()).entries[0].until), Some(NOW + 600 + 3600));
    assert_eq!(release(t.path(), None, false, NOW + 600, &m).code, 0);
    assert!(file(t.path()).entries.is_empty());
}

#[test]
fn second_session_cannot_take_over_a_slot() {
    // specs/135 AC-A9-19: a second session naming the first's label still cannot renew or release its slot.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    let mut r = treq(t.path(), "b", &s, NOW);
    r.by = "build/x".into();
    m.me.set(202);
    assert_eq!(take(&r, &m, &mut |_, _| {}).code, 0, "a take is a new entry of its own root");
    let before: Vec<_> = fields(t.path());
    let rn = renew(t.path(), Some(&a), None, false, &s, NOW + 60, &m);
    let rl = release(t.path(), Some(&a), false, NOW + 60, &m);
    assert_eq!((rn.code, rl.code), (1, 1));
    assert!(rn.err.contains("not yours") && rl.err.contains("not yours"));
    assert_eq!(fields(t.path()), before);
}

#[test]
fn release_refused_while_descendants_live() {
    // specs/135 AC-A9-6
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(110, 101, "cargo", 20);
    let o = release(t.path(), None, false, NOW, &m);
    assert_eq!(o.code, 1);
    assert!(o.err.contains("process 110 cargo still runs under this session"), "{}", o.err);
    m.kill(110);
    assert_eq!(release(t.path(), None, false, NOW, &m).code, 0);
}

#[test]
fn refused_release_commits_seen() {
    // specs/135 AC-A9-6: a child first seen by a refused release stays counted after its parent exits.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(110, 101, "cargo", 20);
    m.add(111, 110, "rustc", 21);
    m.me.set(202);
    assert_eq!(release(t.path(), Some(&a), false, NOW, &m).code, 1);
    let seen: Vec<i32> = file(t.path()).entries[0].seen.iter().map(|s| s.pid).collect();
    assert_eq!(seen, vec![110, 111]);
    m.kill(110);
    m.reparent(111, 1);
    for p in [100, 101, 102] {
        m.kill(p);
    }
    status_text(&m, t.path(), &s, NOW + 3 * 3600);
    assert_eq!(file(t.path()).entries.len(), 1, "the orphaned rustc keeps the slot");
}

#[test]
fn refused_renew_commits_both_housekeeping_kinds() {
    // specs/135 AC-A9-6: a refused renew commits `seen` and the stale-entry drop, and changes no surviving entry's own fields.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    let mut f = file(t.path());
    let stale = Entry { id: "s-20251206-0000-dead".into(), what: "gone".into(), by: "x".into(), pid: 400, pid_start: 40, started: "2025-12-06T00:00:00.000Z".into(), expect_min: 10, until: "2025-12-06T00:20:00.000Z".into(), slot: Some(true), owner: Some(Owner { pid: 400, started: 40, kind: "host".into(), host: None }), admitted: Some(true), ..Entry::default() };
    f.entries.push(stale);
    std::fs::write(t.path().join("heavy.json"), serde_json::to_vec(&f).unwrap()).unwrap();
    let before = fields(t.path())[0].clone();
    m.add(110, 101, "cargo", 20);
    m.add(111, 110, "rustc", 21);
    m.me.set(202);
    assert_eq!(renew(t.path(), Some(&a), None, false, &s, NOW + 60, &m).code, 1);
    let after = file(t.path());
    assert_eq!(after.entries.len(), 1, "the stale entry is dropped");
    assert_eq!(fields(t.path())[0], before, "the surviving entry's own fields are unchanged");
    assert_eq!(after.entries[0].seen.iter().map(|s| s.pid).collect::<Vec<_>>(), vec![110, 111]);
    m.kill(110);
    m.reparent(111, 1);
    m.kill(100);
    status_text(&m, t.path(), &s, NOW + 3 * 3600);
    assert_eq!(file(t.path()).entries.len(), 1, "the child first seen by the refused renew stays counted");
}

// ---------------------------------------------------------------------------------------------------------------- AC-A9-7

#[test]
fn slots_never_signal_another_process() {
    // specs/135 AC-A9-7: no slot code path signals, renices or stops a process; the fake machine has no such call at all, and the
    // source of the slot module names none.
    let src = include_str!("forge_slots.rs");
    let code = &src[..src.find("#[cfg(test)]").unwrap()];
    for bad in ["libc::kill", "setpriority", "SIGTERM", "SIGKILL", "SIGSTOP", "Command::new", ".spawn("] {
        assert!(!code.contains(bad), "forge_slots.rs has {bad}");
    }
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.add(110, 101, "cargo", 20);
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    renew(t.path(), Some(&a), None, false, &s, NOW, &m);
    release(t.path(), Some(&a), false, NOW, &m);
    status_text(&m, t.path(), &s, NOW);
    let reads = m.reads.borrow().clone();
    assert!(reads.iter().all(|r| ["load", "snapshot", "daemons", "alive", "proc_info"].contains(r)), "{reads:?}");
    assert!(m.procs.borrow().contains_key(&110), "the cargo still runs");
}

#[test]
fn slots_read_no_environment() {
    // specs/135 AC-A9-7: no read of any process's arguments or environment, in the slot module or the snapshot reader.
    let slots = include_str!("forge_slots.rs");
    let machine = include_str!("machine.rs");
    let snap = &machine[machine.find("pub struct Proc {").unwrap()..machine.find("#[cfg(test)]\nmod tests").unwrap()];
    for (name, code) in [("forge_slots.rs", &slots[..slots.find("#[cfg(test)]").unwrap()]), ("machine.rs snapshot", snap)] {
        for bad in ["/environ", "_environ", "PROCARGS", "cmdline", "std::env::var", "env::vars", "KERN_PROC_ARGS"] {
            assert!(!code.contains(bad), "{name} reads {bad}");
        }
    }
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-20

#[test]
fn heavy_start_goes_through_slot_admission() {
    // specs/135 AC-A9-20
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    id_of(&take_as(&m, 202, t.path(), "b", &s, NOW));
    let o = heavy(&m, 302, t.path(), &s);
    assert_eq!(o.code, 1, "past build_slots");
    assert!(o.err.contains("no build slot free"), "{}", o.err);
    let t2 = tempfile::tempdir().unwrap();
    m.set_load(13.0);
    let o = heavy(&m, 302, t2.path(), &s);
    assert_eq!(o.code, 1);
    assert!(o.err.contains("band api"), "{}", o.err);
    let s20 = Setup { cfg: Config::from_text("[forge]\nheavy_start_load = 20", 8).unwrap() };
    let o = heavy(&m, 302, t2.path(), &s20);
    assert_eq!(o.code, 0, "{}", o.err);
    assert!(o.out.contains("heavy_start_load is read as build_load"), "{}", o.out);
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-30

#[test]
fn slot_owner_is_the_nearest_session_root() {
    // specs/135 AC-A9-30
    let mut m = M::new();
    let o = owner_walk(&m.snapshot().unwrap(), &[], 102).unwrap();
    assert_eq!((o.pid, o.started, o.kind.as_str(), o.host.as_deref()), (100, 10, "host", Some("claude")));
    m.add(500, 1, "delphi", 1000);
    m.add(501, 500, "sh", 1001);
    m.add(502, 501, "delphi", 1002);
    m.daemons = vec![(500, 1001)];
    let o = owner_walk(&m.snapshot().unwrap(), &m.daemons, 502).unwrap();
    assert_eq!((o.pid, o.kind.as_str(), o.host), (500, "daemon", None));
    assert!(owner_walk(&m.snapshot().unwrap(), &[(500, 5000)], 502).is_err(), "a daemon record of another start is no match");
}

#[test]
fn nested_sessions_are_different_owners() {
    // specs/135 AC-A9-30: two sessions under one launcher shell, and a session nested in another's shell, are different owners.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.add(150, 101, "claude", 15);
    m.add(151, 150, "bash", 16);
    m.add(152, 151, "delphi", 17);
    let outer = id_of(&take_as(&m, 102, t.path(), "outer", &s, NOW));
    let inner = id_of(&take_as(&m, 152, t.path(), "inner", &s, NOW));
    assert_eq!(file(t.path()).entries.iter().map(|e| e.owner.as_ref().unwrap().pid).collect::<Vec<_>>(), vec![100, 150]);
    m.me.set(152);
    assert_eq!(renew(t.path(), Some(&outer), None, false, &s, NOW, &m).code, 1);
    assert_eq!(release(t.path(), Some(&outer), false, NOW, &m).code, 1);
    m.me.set(102);
    assert_eq!(renew(t.path(), Some(&inner), None, false, &s, NOW, &m).code, 1);
    assert_eq!(release(t.path(), Some(&inner), false, NOW, &m).code, 1);
}

#[test]
fn no_root_fails_closed() {
    // specs/135 AC-A9-30: an unreadable step, a reused PID, or no match before PID 1 refuses take and renew; nothing is recorded.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.add(901, 1, "bash", 90);
    m.add(902, 901, "delphi", 91);
    m.add(912, 950, "delphi", 91);
    m.add(921, 1, "claude", 99);
    m.add(922, 921, "delphi", 92);
    for (me, why) in [(902, "no known host CLI"), (912, "cannot be read"), (922, "reused PID")] {
        let o = take_as(&m, me, t.path(), "x", &s, NOW);
        assert_eq!(o.code, 1);
        assert!(o.err.contains("no session root") && o.err.contains(why), "{}", o.err);
        m.me.set(me);
        assert_eq!(renew(t.path(), None, None, false, &s, NOW, &m).code, 1);
    }
    assert!(!t.path().join("heavy.json").exists() || file(t.path()).entries.is_empty());
}

// --------------------------------------------------------------------------------------------------- AC-A9-31 (slot side)

#[test]
fn expect_floor_and_renew_by() {
    // specs/135 AC-A9-31
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    for bad in [9, 300] {
        let mut r = treq(t.path(), "x", &s, NOW);
        r.expect_min = Some(bad);
        assert_eq!(take(&r, &m, &mut |_, _| {}).code, 2, "--expect {bad}m");
    }
    let mut r = treq(t.path(), "x", &s, NOW);
    r.expect_min = Some(20);
    r.json = true;
    let o = take(&r, &m, &mut |_, _| {});
    let v: Value = serde_json::from_str(&o.out).unwrap();
    assert_eq!(delphi_core::time::parse_rfc3339(v["renew_by"].as_str().unwrap()), Some(NOW + 600));
    assert_eq!(delphi_core::time::parse_rfc3339(v["until"].as_str().unwrap()), Some(NOW + 2400));
}

#[test]
fn renewing_owner_never_expires() {
    // specs/135 AC-A9-31
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let mut r = treq(t.path(), "x", &s, NOW);
    r.expect_min = Some(10);
    m.me.set(102);
    let a = id_of(&take(&r, &m, &mut |_, _| {}));
    for i in 1..=24 {
        assert_eq!(renew(t.path(), Some(&a), None, false, &s, NOW + i * 300, &m).code, 0, "renewal {i}");
    }
    assert_eq!(file(t.path()).entries.len(), 1);
    status_text(&m, t.path(), &s, NOW + 24 * 300 + 1201);
    assert!(file(t.path()).entries.is_empty(), "not renewed, past until, no build process: dropped");
}

fn finisher_entry(t: &Path, m: &M) {
    m.add(700, 101, "delphi", 70);
    m.add(710, 700, "cargo", 71);
    let e = Entry { id: "s-20251206-0546-f1f1".into(), what: "gates build/x".into(), by: "build/x".into(), pid: 700, pid_start: 70, started: delphi_core::time::format_unix_millis(NOW, 0), expect_min: 25, until: delphi_core::time::format_unix_millis(NOW + 3000, 0), slot: Some(true), owner: Some(Owner { pid: 700, started: 70, kind: "finisher".into(), host: None }), child: Some(Child { pid: 710, start: 71 }), seen: vec![Seen { pid: 710, start: 71, top: true }], admitted: Some(true), ..Entry::default() };
    std::fs::write(t.join("heavy.json"), serde_json::to_vec(&File { version: 1, entries: vec![e] }).unwrap()).unwrap();
}

#[test]
fn slot_survives_the_spawn_handoff() {
    // specs/135 AC-A9-31: a faked finisher records its slot and its cargo in `seen`, and is killed; the re-parented cargo, or a
    // rustc it started, keeps the slot; then it clears.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    finisher_entry(t.path(), &m);
    m.add(711, 710, "rustc", 72);
    status_text(&m, t.path(), &s, NOW);
    m.kill(700);
    m.reparent(710, 1);
    let late = NOW + 4 * 3600;
    status_text(&m, t.path(), &s, late);
    assert_eq!(file(t.path()).entries.len(), 1, "the orphaned cargo keeps it");
    m.kill(710);
    m.reparent(711, 1);
    status_text(&m, t.path(), &s, late);
    assert_eq!(file(t.path()).entries.len(), 1, "the rustc it started keeps it");
    m.kill(711);
    status_text(&m, t.path(), &s, late);
    assert!(file(t.path()).entries.is_empty());
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-32

#[test]
fn slot_take_refusal_records_nothing() {
    // specs/135 AC-A9-32
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    id_of(&take_as(&m, 202, t.path(), "b", &s, NOW));
    let before = fields(t.path());
    assert_eq!(take_as(&m, 302, t.path(), "c", &s, NOW).code, 1);
    assert_eq!(fields(t.path()), before);
    let t2 = tempfile::tempdir().unwrap();
    m.set_load(20.0);
    assert_eq!(take_as(&m, 302, t2.path(), "c", &s, NOW).code, 1);
    assert!(!t2.path().join("heavy.json").exists() || file(t2.path()).entries.is_empty());
}

#[test]
fn slot_take_prints_no_assignment() {
    // specs/135 AC-A9-32: one line naming the id, the renew-by time and the host; no variable, no command; JSON with the same host.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let o = take_as(&m, 102, t.path(), "test delphi", &s, NOW);
    assert_eq!(o.out.lines().count(), 1, "{}", o.out);
    let line = o.out.trim_end();
    assert!(line.starts_with("slot s-") && line.contains(" taken: test delphi, ~30 min, renew by ") && line.contains("(owner host 100, load 4.0/4.0)"), "{line}");
    assert!(line.ends_with("host claude"), "{line}");
    for bad in ["=", "export", "DELPHI_SLOT_ID", "CARGO_BUILD_JOBS", "cargo "] {
        assert!(!o.out.contains(bad), "{bad} in {line}");
    }
    let mut r = treq(t.path(), "test json", &s, NOW);
    r.json = true;
    let v: Value = serde_json::from_str(&take(&r, &m, &mut |_, _| {}).out).unwrap();
    for k in ["id", "until", "renew_by", "owner", "host"] {
        assert!(v.get(k).is_some(), "{k}");
    }
    assert_eq!(v["host"].as_str(), line.rsplit(' ').next(), "both forms give the same lookup key");
    assert_eq!(v["work"], "build");
    assert!(!v.to_string().contains("DELPHI_SLOT_ID"));
    assert_eq!(work(Some("claude"), Some("foo"), Band::Build, ATTRIBUTION), "api", "an unsupported host nested under a passing one builds nothing");
}

#[test]
fn late_launch_keeps_uncleared_entry() {
    // specs/135 AC-A9-32
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(110, 101, "cargo", 20);
    let o = status_text(&m, t.path(), &s, NOW + 2 * 3600);
    assert!(o.contains("expired, still running") && o.contains("capacity 1/2"), "{o}");
}

#[test]
fn late_launch_after_clear_is_unreserved() {
    // specs/135 AC-A9-32: nothing is refused or stopped; the cargo is charged one unit as unreserved at each read.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    status_text(&m, t.path(), &s, NOW + 2 * 3600);
    assert!(file(t.path()).entries.is_empty());
    m.add(110, 101, "cargo", 20);
    let o = status_text(&m, t.path(), &s, NOW + 2 * 3600);
    assert!(o.contains("unreserved: session claude 100 runs 1 cargo invocations with no slot") && o.contains("capacity 1/2"), "{o}");
    assert!(m.procs.borrow().contains_key(&110));
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-33

fn orphan_setup(t: &Path, m: &M, s: &Setup) {
    id_of(&take_as(m, 102, t, "a", s, NOW));
    m.add(110, 101, "cargo", 20);
    m.add(112, 110, "delphi-1a2b3c", 21);
    status_text(m, t, s, NOW);
    for p in [100, 101, 102, 110] {
        m.kill(p);
    }
    m.reparent(112, 1);
}

#[test]
fn orphaned_test_binary_keeps_its_slot() {
    // specs/135 AC-A9-33
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    orphan_setup(t.path(), &m, &s);
    let late = NOW + 3 * 3600;
    status_text(&m, t.path(), &s, late);
    assert_eq!(file(t.path()).entries.len(), 1);
    m.add(113, 112, "sh", 22);
    let snap = m.snapshot().unwrap();
    let acct = account(&snap, &file(t.path()), &[]);
    assert!(acct.owner_of.contains_key(&113), "a child of the re-parented test binary counts too");
    m.kill(112);
    m.kill(113);
    status_text(&m, t.path(), &s, late);
    assert!(file(t.path()).entries.is_empty());
}

#[test]
fn seen_survives_a_fresh_run() {
    // specs/135 AC-A9-33: a later CLI run (a fresh machine view) still counts the orphan from `seen`.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    orphan_setup(t.path(), &m, &s);
    let fresh = M::new();
    for p in [100, 101, 102] {
        fresh.kill(p);
    }
    fresh.add(112, 1, "delphi-1a2b3c", 21);
    status_text(&fresh, t.path(), &s, NOW + 3 * 3600);
    assert_eq!(file(t.path()).entries.len(), 1);
}

#[test]
fn seen_pid_reuse_is_dead() {
    // specs/135 AC-A9-33
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    orphan_setup(t.path(), &m, &s);
    m.add(112, 1, "delphi-1a2b3c", 99);
    status_text(&m, t.path(), &s, NOW + 3 * 3600);
    assert!(file(t.path()).entries.is_empty());
}

#[test]
fn unseen_orphan_is_the_residual() {
    // specs/135 AC-A9-33: a test binary re-parented before any read saw it counts toward no slot (the stated residual).
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(112, 1, "delphi-1a2b3c", 21);
    m.kill(100);
    status_text(&m, t.path(), &s, NOW + 60);
    assert!(file(t.path()).entries.is_empty());
}

#[test]
fn unreadable_process_blocks_nothing() {
    // specs/135 AC-A9-33: a process whose parent or start time cannot be read keeps no slot and takes no capacity.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.unreadable.borrow_mut().push((990, "cargo".into(), "Operation not permitted".into()));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    id_of(&take_as(&m, 202, t.path(), "b", &s, NOW));
    let v = status_json(&m, t.path(), &s, NOW);
    assert_eq!((v["capacity"]["used"].as_u64(), v["unreadable"].as_u64()), (Some(2), Some(1)));
    assert!(status_text(&m, t.path(), &s, NOW).contains("1 processes could not be read"));
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-34

#[test]
fn two_cargo_runs_under_one_slot_use_two() {
    // specs/135 AC-A9-34
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(110, 101, "cargo", 20);
    m.add(120, 101, "cargo", 21);
    assert_eq!(take_as(&m, 202, t.path(), "b", &s, NOW).code, 1);
    assert!(status_text(&m, t.path(), &s, NOW).contains("over: session host 100 runs 2 cargo invocations under 1 slot(s)"));
    m.me.set(102);
    assert!(renew(t.path(), Some(&a), None, false, &s, NOW, &m).err.contains("over: session host 100 runs 2"));
    m.kill(120);
    assert_eq!(take_as(&m, 202, t.path(), "b", &s, NOW).code, 0);
}

#[test]
fn nested_cargo_is_one_invocation() {
    // specs/135 AC-A9-34: cargo under cargo-clippy under cargo; the toolchain cargo under a rustup proxy; cargo run by a test.
    for chain in [&["cargo", "cargo-clippy", "cargo"][..], &["cargo", "cargo"][..], &["cargo", "delphi-1a2b3c", "cargo"][..]] {
        let t = tempfile::tempdir().unwrap();
        let (m, s) = (M::new(), Setup::auto(8));
        id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
        let mut parent = 101;
        for (i, exe) in chain.iter().enumerate() {
            m.add(110 + i as i32, parent, exe, 20 + i as u64);
            parent = 110 + i as i32;
        }
        assert_eq!(used(&m, t.path(), &s, NOW), 1, "{chain:?}");
    }
}

#[test]
fn seen_nested_cargo_becomes_top_level() {
    // specs/135 AC-A9-34: a nested cargo seen before its enclosing process exits is charged as top-level after, and stays so.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(110, 101, "cargo", 20);
    m.add(111, 110, "cargo-clippy", 21);
    m.add(112, 111, "cargo", 22);
    m.add(120, 101, "cargo", 23);
    assert_eq!(used(&m, t.path(), &s, NOW), 2);
    m.kill(110);
    m.kill(111);
    m.reparent(112, 1);
    assert_eq!(used(&m, t.path(), &s, NOW), 2, "112 is now a top-level invocation beside 120");
    assert!(file(t.path()).entries[0].seen.iter().any(|x| x.pid == 112 && x.top), "recorded top-level in seen");
    m.kill(120);
    assert_eq!(used(&m, t.path(), &s, NOW), 1);
}

#[test]
fn spare_capacity_still_admits() {
    // specs/135 AC-A9-34: build_slots 3, one root charged 2: one more take, or one more heavy start, then the next is refused.
    let s3 = Setup { cfg: Config::from_text("[forge]\nbuild_slots = 3", 8).unwrap() };
    for heavy_first in [false, true] {
        let t = tempfile::tempdir().unwrap();
        let m = M::new();
        id_of(&take_as(&m, 102, t.path(), "a", &s3, NOW));
        m.add(110, 101, "cargo", 20);
        m.add(120, 101, "cargo", 21);
        if heavy_first {
            assert_eq!(heavy(&m, 202, t.path(), &s3).code, 0);
        } else {
            id_of(&take_as(&m, 202, t.path(), "b", &s3, NOW));
        }
        assert_eq!(take_as(&m, 302, t.path(), "c", &s3, NOW).code, 1);
        assert_eq!(heavy(&m, 302, t.path(), &s3).code, 1);
    }
}

#[test]
fn unreserved_cargo_is_charged() {
    // specs/135 AC-A9-34
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.add(210, 201, "cargo", 30);
    let v = status_json(&m, t.path(), &s, NOW);
    assert_eq!(v["capacity"]["used"], 1);
    assert_eq!(v["unreserved"][0]["pid"], 200);
}

#[test]
fn second_entry_regularises_charge() {
    // specs/135 AC-A9-34: a session charged 2 under one entry may take a second; the capacity in use stays 2.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(110, 101, "cargo", 20);
    m.add(120, 101, "cargo", 21);
    assert_eq!(used(&m, t.path(), &s, NOW), 2);
    id_of(&take_as(&m, 102, t.path(), "a2", &s, NOW));
    assert_eq!(used(&m, t.path(), &s, NOW), 2);
}

#[test]
fn renew_reports_band_change() {
    // specs/135 AC-A9-34, E1 item 1: a renew outside `build` keeps the slot and exits 3; a take waiting through a band change waits.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.set_load(13.0);
    let o = renew(t.path(), Some(&a), None, false, &s, NOW + 600, &m);
    assert_eq!(o.code, 3);
    assert!(o.err.contains("band api: start no cargo"), "{}", o.err);
    assert_eq!(delphi_core::time::parse_rfc3339(&file(t.path()).entries[0].until), Some(NOW + 600 + 3600), "still renewed");
    m.set_load(31.0);
    let o = renew(t.path(), Some(&a), None, false, &s, NOW, &m);
    assert!(o.code == 3 && o.err.contains("band host-only") && o.err.contains("drafting"), "{}", o.err);
    m.set_load(4.0);
    assert_eq!(renew(t.path(), Some(&a), None, false, &s, NOW, &m).code, 0);
    let t2 = tempfile::tempdir().unwrap();
    m.set_load(13.0);
    let mut r = treq(t2.path(), "w", &s, NOW);
    r.wait_secs = 30;
    m.me.set(202);
    let mut polls = 0;
    let o = take(&r, &m, &mut |_, _| {
        polls += 1;
    });
    assert_eq!((o.code, polls), (1, 3), "the band stayed api: the take waited, then was refused");
    assert!(o.err.contains("waiting for a build slot"));
    let mut polls = 0;
    let o = take(&r, &m, &mut |_, _| {
        polls += 1;
        if polls == 2 {
            m.set_load(4.0);
        }
    });
    assert_eq!(o.code, 0, "{}", o.err);
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-36

#[test]
fn status_hints_when_cargo_jobs_unset() {
    // specs/135 AC-A9-36
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let repo = t.path().join("repo");
    let ch = t.path().join("cargo");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&ch).unwrap();
    let run = |env: Option<&str>| -> Value { serde_json::from_str(&status(&StatusReq { dir: &t.path().join("m"), repo: &repo, cargo_home: ch.clone(), env_jobs: env.map(str::to_string), setup: &s, json: true, now: NOW, legacy: &absent }, &m).out).unwrap() };
    let v = run(None);
    assert!(v["cargo_jobs"].is_null());
    let h = v["cargo_jobs_hint"].as_str().unwrap();
    assert!(h.contains("[build] jobs = 3") && h.contains("~/.cargo/config.toml") && h.contains("Delphi does not write it"), "{h}");
    assert!(run(Some("3"))["cargo_jobs_hint"].is_null());
    std::fs::write(ch.join("config.toml"), "[build]\njobs = 3\n").unwrap();
    assert!(run(None)["cargo_jobs_hint"].is_null());
    std::fs::create_dir_all(repo.join(".cargo")).unwrap();
    std::fs::write(repo.join(".cargo/config.toml"), "[build]\njobs = 8\n").unwrap();
    let h = run(None)["cargo_jobs_hint"].as_str().unwrap().to_string();
    assert!(h.contains('8') && h.contains("jobs = 3"), "{h}");
}

#[test]
fn slots_never_write_cargo_config() {
    // specs/135 AC-A9-36: no slot command writes, creates or locks a cargo configuration file.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let repo = t.path().join("repo");
    let ch = t.path().join("cargo");
    std::fs::create_dir_all(repo.join(".cargo")).unwrap();
    std::fs::create_dir_all(&ch).unwrap();
    std::fs::write(ch.join("config.toml"), "[build]\njobs = 2\n").unwrap();
    let list = || -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let mut v = vec![];
        for d in [repo.join(".cargo"), ch.clone()] {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                v.push((e.path(), std::fs::read(e.path()).unwrap(), e.metadata().unwrap().modified().unwrap()));
            }
        }
        v.sort();
        v
    };
    let before = list();
    let dir = t.path().join("m");
    let a = id_of(&take_as(&m, 102, &dir, "a", &s, NOW));
    status(&StatusReq { dir: &dir, repo: &repo, cargo_home: ch.clone(), env_jobs: None, setup: &s, json: false, now: NOW, legacy: &absent }, &m);
    renew(&dir, Some(&a), None, false, &s, NOW, &m);
    release(&dir, Some(&a), false, NOW, &m);
    assert_eq!(list(), before);
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-37

#[test]
fn nested_session_cargo_charged_once() {
    // specs/135 AC-A9-37
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.add(150, 101, "claude", 15);
    m.add(151, 150, "bash", 16);
    m.add(152, 151, "delphi", 17);
    id_of(&take_as(&m, 152, t.path(), "inner", &s, NOW));
    m.add(160, 151, "cargo", 20);
    assert_eq!(used(&m, t.path(), &s, NOW), 1);
    let acct = account(&m.snapshot().unwrap(), &file(t.path()), &[]);
    assert!(acct.builds((100, 10)).is_empty() && acct.builds((150, 15)) == vec![160]);
}

#[test]
fn finisher_children_are_the_finishers() {
    // specs/135 AC-A9-37: a cargo a live finisher spawned is the finisher's, not the host session's above it.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    finisher_entry(t.path(), &m);
    let acct = account(&m.snapshot().unwrap(), &file(t.path()), &[]);
    assert_eq!(acct.builds((700, 70)), vec![710]);
    assert!(acct.builds((100, 10)).is_empty());
    assert_eq!(used(&m, t.path(), &s, NOW), 1, "charged once");
}

#[test]
fn rootless_cargo_is_uncharged() {
    // specs/135 AC-A9-37: a cargo whose ancestors include no root (the operator's own terminal) is charged nothing.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.add(901, 1, "zsh", 90);
    m.add(910, 901, "cargo", 91);
    assert_eq!(used(&m, t.path(), &s, NOW), 0);
}

#[test]
fn nested_root_under_build_process_stops_the_walk() {
    // specs/135 AC-A9-37: a host CLI launched by an outer build process, and its cargo, are the inner root's only.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "outer", &s, NOW));
    m.add(110, 101, "cargo", 20);
    m.add(112, 110, "delphi-1a2b3c", 21);
    m.add(150, 112, "claude", 22);
    m.add(151, 150, "bash", 23);
    m.add(152, 151, "delphi", 24);
    m.add(160, 151, "cargo", 25);
    id_of(&take_as(&m, 152, t.path(), "inner", &s, NOW));
    let acct = account(&m.snapshot().unwrap(), &file(t.path()), &[]);
    assert_eq!(acct.builds((100, 10)), vec![110, 112]);
    assert_eq!(acct.builds((150, 22)), vec![160]);
    m.kill(110);
    m.kill(112);
    m.reparent(150, 1);
    m.me.set(102);
    assert_eq!(release(t.path(), None, false, NOW, &m).code, 0, "the inner cargo keeps nothing of the outer slot");
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-38

#[test]
fn status_and_admission_share_one_capacity() {
    // specs/135 AC-A9-38: take's admission, heavy start's admission and status's capacity.used are one function's figure.
    let s3 = Setup { cfg: Config::from_text("[forge]\nbuild_slots = 3", 8).unwrap() };
    let t = tempfile::tempdir().unwrap();
    let m = M::new();
    id_of(&take_as(&m, 102, t.path(), "a", &s3, NOW));
    m.add(110, 101, "cargo", 20);
    m.add(120, 101, "cargo", 21);
    let v = status_json(&m, t.path(), &s3, NOW);
    let f = file(t.path());
    let snap = m.snapshot().unwrap();
    assert_eq!(v["capacity"]["used"].as_u64(), Some(capacity(&f, &account(&snap, &f, &[]), &snap, &s3).used as u64));
    assert_eq!(v["capacity"]["used"], 2);
    assert!(status_text(&m, t.path(), &s3, NOW).contains(", a snapshot"));
    id_of(&take_as(&m, 202, t.path(), "b", &s3, NOW));
    assert_eq!(heavy(&m, 302, t.path(), &s3).code, 1, "3 of 3 by the same figure");
}

// --------------------------------------------------------------------------------------------------------------- AC-A9-39, E1

#[test]
fn shared_name_is_ambiguous() {
    // specs/135 AC-A9-39: a name two hosts run under is never passing, whatever one run shows.
    let rec = [("H1", "node", Record::Passing), ("H2", "node", Record::Failing)];
    assert_eq!(work(Some("node"), None, Band::Build, &rec), "api");
    assert_eq!(work(Some("claude"), None, Band::Build, &[("Claude Code", "claude", Record::Passing)]), "build");
    assert_eq!(work(Some("codex"), None, Band::Build, ATTRIBUTION), "api", "no record: not passing");
    assert_eq!(work(None, None, Band::Build, ATTRIBUTION), "api", "a daemon or finisher root is not a host");
    assert!(!HOST_CLIS.iter().any(|n| ["node", "python3", "bun", "deno"].contains(n)));
}

#[test]
fn failed_host_above_30_is_drafting_only() {
    // specs/135 AC-A9-39, E1 item 1: every fallback is band-dependent; above host_only_load only drafting.
    let rec = [("H1", "node", Record::Passing), ("H2", "node", Record::Failing)];
    assert_eq!(work(Some("node"), None, Band::HostOnly, &rec), "drafting");
    assert_eq!(work(Some("x"), None, Band::Api, ATTRIBUTION), "api");
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.add(901, 1, "bash", 90);
    m.add(902, 901, "delphi", 91);
    m.set_load(31.0);
    let o = take_as(&m, 902, t.path(), "x", &s, NOW);
    assert!(o.code == 1 && o.err.contains("no session root") && o.err.contains("band host-only") && o.err.contains("drafting"), "{}", o.err);
}

#[test]
fn current_inner_root_beats_seen() {
    // specs/135 E1 item 2: a remembered PID that now runs a host CLI is attributed to its own root, not to the old entry.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    m.add(110, 101, "cargo", 20);
    status_text(&m, t.path(), &s, NOW);
    assert!(file(t.path()).entries[0].seen.iter().any(|x| x.pid == 110));
    m.add(110, 101, "claude", 20);
    m.add(115, 110, "bash", 21);
    m.add(116, 115, "cargo", 22);
    let acct = account(&m.snapshot().unwrap(), &file(t.path()), &[]);
    assert!(acct.builds((100, 10)).is_empty(), "{:?}", acct.owner_of);
    assert_eq!(acct.builds((110, 20)), vec![116]);
    assert_eq!(release(t.path(), None, false, NOW, &m).code, 0);
}

#[test]
fn remembered_orphan_without_root_is_kept() {
    // specs/135 E1 item 2: a remembered orphan with no current root stays counted.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    orphan_setup(t.path(), &m, &s);
    let acct = account(&m.snapshot().unwrap(), &file(t.path()), &[]);
    assert_eq!(acct.builds((100, 10)), vec![112]);
}

// ------------------------------------------------------------------------------------------------ red-team read of #1345

#[test]
fn heavy_done_never_removes_another_sessions_slot() {
    // specs/135 AC-A9-6, AC-A9-19 (red-team P1-1): `heavy done` refuses a slot (pointing to `slot release`), and an owned entry
    // follows the root's ownership, never `--by`.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    let before = fields(t.path());
    m.me.set(202);
    let o = forge_heavy::done(t.path(), Some(&a), "build/x", false, NOW, &m);
    assert_eq!(o.code, 1);
    assert!(o.err.contains("slot release"), "{}", o.err);
    m.me.set(102);
    assert_eq!(forge_heavy::done(t.path(), Some(&a), "build/x", false, NOW, &m).code, 1, "not even the owner: a slot is released, not done");
    assert_eq!(fields(t.path()), before);
    assert_eq!(heavy(&m, 102, t.path(), &s).code, 0);
    let h = file(t.path()).entries.iter().find(|e| e.slot.is_none()).unwrap().id.clone();
    m.me.set(202);
    let o = forge_heavy::done(t.path(), Some(&h), "build/h", false, NOW, &m);
    assert!(o.code == 1 && o.err.contains("not yours"), "{}", o.err);
    m.me.set(102);
    m.add(110, 101, "cargo", 20);
    m.add(120, 101, "cargo", 21);
    assert_eq!(forge_heavy::done(t.path(), Some(&h), "other", false, NOW, &m).code, 1, "the owner's two invocations need both entries");
    m.kill(120);
    assert_eq!(forge_heavy::done(t.path(), Some(&h), "other", false, NOW, &m).code, 0);
}

#[test]
fn a_failed_snapshot_commits_nothing() {
    // specs/135 AC-A9-6 (red-team P1-2): a process table that cannot be read is exit 4 and no housekeeping is written.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    let bytes = std::fs::read(t.path().join("heavy.json")).unwrap();
    m.fail_snapshot.set(true);
    let o = take_as(&m, 202, t.path(), "b", &s, NOW + 3 * 3600);
    assert!(o.code == 4 && o.err.contains("process table could not be read"), "{}", o.err);
    let st = status(&StatusReq { dir: t.path(), repo: t.path(), cargo_home: t.path().join("c"), env_jobs: None, setup: &s, json: false, now: NOW + 3 * 3600, legacy: &absent }, &m);
    assert_eq!(st.code, 4);
    assert_eq!(renew(t.path(), Some(&a), None, false, &s, NOW, &m).code, 4);
    assert_eq!(release(t.path(), Some(&a), false, NOW, &m).code, 4);
    assert_eq!(std::fs::read(t.path().join("heavy.json")).unwrap(), bytes, "the past-until entry was not dropped");
}

#[test]
fn seen_record_is_kept_while_unreadable() {
    // specs/135 AC-A9-33 (red-team P2-1): a remembered process that cannot be read at this pass is kept in `seen`.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    orphan_setup(t.path(), &m, &s);
    m.kill(112);
    m.unreadable.borrow_mut().push((112, "delphi-1a2b3c".into(), "Operation not permitted".into()));
    status_text(&m, t.path(), &s, NOW + 60);
    assert!(file(t.path()).entries.iter().flat_map(|e| e.seen.iter()).any(|x| x.pid == 112));
}

#[test]
fn status_drops_rows_failing_their_patterns() {
    // specs/135 §16.2 item 5 (red-team P2-5): a row whose printed field fails its pattern is dropped and counted.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    let mut f = file(t.path());
    let mut bad = f.entries[0].clone();
    bad.id = "s-20251206-0546-beef".into();
    bad.by = "evil <b>".into();
    f.entries.push(bad);
    std::fs::write(t.path().join("heavy.json"), serde_json::to_vec(&f).unwrap()).unwrap();
    let o = status_text(&m, t.path(), &s, NOW);
    assert!(o.contains("(1 lines dropped: unreadable)") && !o.contains("evil"), "{o}");
    assert_eq!(status_json(&m, t.path(), &s, NOW)["dropped"], 1);
}

#[test]
fn renew_of_a_dead_slot_is_refused() {
    // specs/135 AC-A9-6 (red-team P2-8): a slot dropped as stale cannot be renewed; take again.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    let a = id_of(&take_as(&m, 102, t.path(), "a", &s, NOW));
    let o = renew(t.path(), Some(&a), None, false, &s, NOW + 2 * 3600, &m);
    assert!(o.code == 1 && o.err.contains("take a slot again"), "{}", o.err);
    assert!(file(t.path()).entries.is_empty());
}

#[test]
fn two_sessions_under_one_launcher_shell() {
    // specs/135 AC-A9-30 (red-team P2-8): two host sessions started from one shell are two owners.
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    m.add(50, 1, "zsh", 5);
    for root in [400, 410] {
        m.add(root, 50, "claude", root as u64 / 10);
        m.add(root + 1, root, "bash", root as u64 / 10 + 1);
        m.add(root + 2, root + 1, "delphi", root as u64 / 10 + 2);
    }
    let x = id_of(&take_as(&m, 402, t.path(), "x", &s, NOW));
    let y = id_of(&take_as(&m, 412, t.path(), "y", &s, NOW));
    m.me.set(402);
    assert_eq!(renew(t.path(), Some(&y), None, false, &s, NOW, &m).code, 1);
    m.me.set(412);
    assert_eq!(release(t.path(), Some(&x), false, NOW, &m).code, 1);
}

#[test]
fn unreadable_process_is_logged_once_without_arguments() {
    // specs/135 AC-A9-33 (red-team P2-8): the error log gains `slot liveness: process <pid> <exe> unreadable: <error>`.
    use delphi_core::elog::{self, Level, Logger};
    let d = tempfile::tempdir().unwrap();
    let mut st = elog::settings_with(d.path(), None, None);
    st.level = Level::Warn;
    elog::install(Logger::new(d.path(), "cli", "9.9.9", st));
    let t = tempfile::tempdir().unwrap();
    let (m, s) = (M::new(), Setup::auto(8));
    // A PID and name no other test uses: the logger is process-wide and other tests read concurrently.
    m.unreadable.borrow_mut().push((9431, "logprobe".into(), "Operation not permitted".into()));
    let _ = take_as(&m, 102, t.path(), "a", &s, NOW);
    let text = std::fs::read_to_string(d.path().join("logs").join(elog::FILE)).unwrap_or_default();
    elog::uninstall();
    assert_eq!(text.lines().filter(|l| l.contains("slot liveness: process 9431 logprobe unreadable: Operation not permitted")).count(), 1, "{text}");
}

// ------------------------------------------------------------------------------------------- 135-A11 (§25): AC-A11-1 to AC-A11-6

mod a11 {
    use super::*;
    use crate::forge_slots_legacy::{self as legacy, LegacyFs, Probe, Report};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// HH:MM local, `mins` minutes before `now`.
    fn ago(now: i64, mins: i64) -> String {
        let local = now + delphi_core::time::local_offset_secs(now) - mins * 60;
        let m = (local.rem_euclid(86_400)) / 60;
        format!("{:02}:{:02}", m / 60, m % 60)
    }

    /// Two live lines and one lapsed (expect 30m: lapsed at 60 min), a heading and a line that is not a build line.
    fn two_live(now: i64) -> String {
        format!("# Build slots\n- claude-code: 135 A11-S1 start {}\ncopilot: 058 E3-S2 start {}\n- agy: 099 S1 start {}\nnot a build line\n", ago(now, 5), ago(now, 40), ago(now, 75))
    }

    /// A workspace whose config names `file` as the legacy file, at `build_slots`.
    fn ws_with(file: &Path, slots: u32) -> (tempfile::TempDir, Setup) {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path().join("workspaces/default");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(ws.join("config.toml"), format!("[forge]\nbuild_slots = {}\nlegacy_slots_file = \"{}\"\n", slots, file.display())).unwrap();
        let s = setup(t.path(), t.path(), 8).unwrap();
        (t, s)
    }

    fn quiet(o: &Out) {
        for w in ["legacy", "BUILD-SLOTS"] {
            assert!(!o.out.contains(w) && !o.err.contains(w), "admission mentions the legacy file: {}{}", o.out, o.err);
        }
    }

    fn finisher_take(m: &M, me: i32, dir: &Path, s: &Setup) -> Result<crate::finisher_slot::FinisherSlot, String> {
        m.me.set(me);
        let a = crate::finisher_slot::TakeArgs { dir, what: "gates build/x".into(), by: "build/x".into(), repo: None, wait_secs: 0, setup: s };
        crate::finisher_slot::take(&a, m, &|| NOW, &mut |_| {}, &mut Vec::new())
    }

    #[test]
    fn register_is_the_only_count() {
        // specs/135 AC-A11-1: three live legacy lines at capacity 1 are not counted, never read, never mentioned by admission.
        let lf = tempfile::tempdir().unwrap();
        let file_path = lf.path().join("BUILD-SLOTS.md");
        std::fs::write(&file_path, format!("{}- claude: 1 x start {}\n", two_live(NOW), ago(NOW, 1))).unwrap();
        let (_t, s) = ws_with(&file_path, 1);
        assert_eq!(s.cfg.build_slots.0, 1);
        assert_eq!(legacy::live_count(&std::fs::read_to_string(&file_path).unwrap(), NOW, 30), 3);
        let m = M::new();
        let before = legacy::probes_on_this_thread();
        // slot take: admitted with no entry; refused with one live entry.
        let d = tempfile::tempdir().unwrap();
        let o = take_as(&m, 102, d.path(), "a", &s, NOW);
        quiet(&o);
        id_of(&o);
        let o = take_as(&m, 202, d.path(), "b", &s, NOW);
        assert_eq!(o.code, 1, "{}", o.err);
        quiet(&o);
        let mut tr = treq(d.path(), "b", &s, NOW);
        tr.json = true;
        m.me.set(202);
        quiet(&take(&tr, &m, &mut |_, _| {}));
        // heavy start: the same.
        let d = tempfile::tempdir().unwrap();
        let o = heavy(&m, 102, d.path(), &s);
        assert_eq!(o.code, 0, "{}", o.err);
        quiet(&o);
        let o = heavy(&m, 202, d.path(), &s);
        assert_eq!(o.code, 1);
        quiet(&o);
        // The finisher's slot (every gated build takes it): the same.
        let d = tempfile::tempdir().unwrap();
        m.add(400, 101, "delphi", 50);
        m.add(500, 201, "delphi", 51);
        let slot = finisher_take(&m, 400, d.path(), &s).unwrap();
        let e = finisher_take(&m, 500, d.path(), &s).unwrap_err();
        assert!(!e.contains("legacy") && !e.contains("BUILD-SLOTS"), "{e}");
        slot.release(&m, NOW).unwrap();
        // renew and release name nothing either.
        let d = tempfile::tempdir().unwrap();
        let id = id_of(&take_as(&m, 102, d.path(), "a", &s, NOW));
        m.me.set(102);
        quiet(&renew(d.path(), Some(&id), None, false, &s, NOW + 60, &m));
        quiet(&release(d.path(), Some(&id), false, NOW + 60, &m));
        assert_eq!(legacy::probes_on_this_thread(), before, "admission never asks for the legacy report");
    }

    #[test]
    fn unreserved_cargo_fills_capacity() {
        // specs/135 AC-A11-1: no register entry, but another root's live cargo (charged `unreserved`) fills capacity 1.
        let lf = tempfile::tempdir().unwrap();
        let (_t, s) = ws_with(&lf.path().join("BUILD-SLOTS.md"), 1);
        let (m, d) = (M::new(), tempfile::tempdir().unwrap());
        m.add(210, 201, "cargo", 30);
        let o = take_as(&m, 102, d.path(), "a", &s, NOW);
        assert_eq!(o.code, 1, "{}", o.out);
        assert!(o.err.contains("no build slot free: 1 of 1 in use"), "{}", o.err);
        quiet(&o);
        assert!(!d.path().join("heavy.json").exists() || file(d.path()).entries.is_empty(), "nothing recorded");
    }

    fn status_with(m: &M, dir: &Path, s: &Setup, json: bool, rep: &dyn Fn() -> Report) -> Out {
        let t = tempfile::tempdir().unwrap();
        status(&StatusReq { dir, repo: t.path(), cargo_home: t.path().join("cargo"), env_jobs: None, setup: s, json, now: NOW, legacy: rep }, m)
    }

    fn doctor_lines(rep: &Report) -> Vec<(crate::report::Level, String)> {
        let mut r = crate::report::Report::default();
        crate::doctor::legacy_slots_line(rep, &mut r);
        r.findings.into_iter().map(|f| (f.level, f.message)).collect()
    }

    #[test]
    fn legacy_file_reported_not_counted() {
        // specs/135 AC-A11-2: status (text and JSON) and doctor report; four cases are distinct; admission says nothing.
        let lf = tempfile::tempdir().unwrap();
        let path = lf.path().join("BUILD-SLOTS.md");
        let probe = Probe::default();
        let rep = |p: &Path| probe.report(Some(p), Arc::new(legacy::RealFs), legacy::DEADLINE * 20, NOW, 30);
        let (m, d) = (M::new(), tempfile::tempdir().unwrap());
        let s = Setup::auto(8);
        // Two live lines, one lapsed.
        std::fs::write(&path, two_live(NOW)).unwrap();
        let r2 = rep(&path);
        assert_eq!(r2, Report::Lines(2));
        let want = "legacy: 2 live lines, not counted: move to delphi forge slot take";
        assert!(status_with(&m, d.path(), &s, false, &|| r2.clone()).out.contains(want));
        let v: Value = serde_json::from_str(&status_with(&m, d.path(), &s, true, &|| r2.clone()).out).unwrap();
        assert_eq!((v["legacy_lines"].clone(), v["legacy_counted"].clone()), (json!(2), json!(false)));
        assert!(v.get("legacy_error").is_none());
        assert_eq!(v["capacity"]["used"], 0, "not counted");
        assert_eq!(doctor_lines(&r2), vec![(crate::report::Level::Warn, want.to_string())]);
        // No file: nothing shown, no legacy fields.
        let r0 = rep(&lf.path().join("none.md"));
        assert_eq!(r0, Report::Absent);
        assert_eq!(probe.report(None, Arc::new(legacy::RealFs), legacy::DEADLINE, NOW, 30), Report::Absent);
        assert!(!status_with(&m, d.path(), &s, false, &|| r0.clone()).out.contains("legacy"));
        let v: Value = serde_json::from_str(&status_with(&m, d.path(), &s, true, &|| r0.clone()).out).unwrap();
        assert!(v.as_object().unwrap().keys().all(|k| !k.starts_with("legacy")), "{v}");
        assert!(doctor_lines(&r0).is_empty());
        // A readable file with no live lines.
        std::fs::write(&path, format!("# Build slots\n- agy: 099 S1 start {}\n", ago(NOW, 90))).unwrap();
        let rz = rep(&path);
        assert_eq!(rz, Report::Lines(0));
        assert!(status_with(&m, d.path(), &s, false, &|| rz.clone()).out.contains("legacy: 0 live lines, not counted: move to delphi forge slot take"));
        let v: Value = serde_json::from_str(&status_with(&m, d.path(), &s, true, &|| rz.clone()).out).unwrap();
        assert_eq!((v["legacy_lines"].clone(), v["legacy_counted"].clone()), (json!(0), json!(false)));
        assert_eq!(doctor_lines(&rz)[0].0, crate::report::Level::Ok);
        // An unreadable file.
        std::fs::write(&path, vec![0xffu8, 0xfe, 0x00]).unwrap();
        let ru = rep(&path);
        assert!(matches!(&ru, Report::Unreadable(_)), "{ru:?}");
        let v: Value = serde_json::from_str(&status_with(&m, d.path(), &s, true, &|| ru.clone()).out).unwrap();
        assert_eq!((v["legacy_lines"].clone(), v["legacy_counted"].clone()), (Value::Null, json!(false)));
        assert!(v["legacy_error"].as_str().is_some_and(|e| !e.is_empty()));
        assert!(status_with(&m, d.path(), &s, false, &|| ru.clone()).out.contains("legacy: unreadable (not UTF-8), not counted"));
        assert_eq!(doctor_lines(&ru)[0].0, crate::report::Level::Warn);
        // Admission output, text and JSON, on a configured file with live lines, mentions none of it.
        std::fs::write(&path, two_live(NOW)).unwrap();
        let (_t, sc) = ws_with(&path, 2);
        let mut tr = treq(d.path(), "a", &sc, NOW);
        for json in [false, true] {
            tr.json = json;
            m.me.set(if json { 202 } else { 102 });
            let o = take(&tr, &m, &mut |_, _| {});
            assert_eq!(o.code, 0, "{}", o.err);
            quiet(&o);
        }
    }

    /// A fake filesystem: a fixed answer, after a delay or never; counts calls and reads in flight, and records whether its
    /// reader thread held or asked for the register lock.
    struct Fake {
        answer: Option<Result<Vec<u8>, String>>,
        delay: Option<Duration>,
        calls: AtomicUsize,
        now: AtomicUsize,
        max: AtomicUsize,
        locked: AtomicBool,
    }

    impl Fake {
        fn new(answer: Option<Result<Vec<u8>, String>>, delay: Option<Duration>) -> Arc<Fake> {
            Arc::new(Fake { answer, delay, calls: AtomicUsize::new(0), now: AtomicUsize::new(0), max: AtomicUsize::new(0), locked: AtomicBool::new(false) })
        }
    }

    impl LegacyFs for Fake {
        fn read(&self, _path: &Path) -> Option<Result<Vec<u8>, String>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let n = self.now.fetch_add(1, Ordering::SeqCst) + 1;
            self.max.fetch_max(n, Ordering::SeqCst);
            if crate::forge_heavy::register_lock_held() || crate::forge_heavy::register_lock_asks() > 0 {
                self.locked.store(true, Ordering::SeqCst);
            }
            match self.delay {
                Some(d) => std::thread::sleep(d),
                None => loop {
                    std::thread::park();
                },
            }
            self.now.fetch_sub(1, Ordering::SeqCst);
            self.answer.clone()
        }
    }

    #[test]
    fn legacy_reads_bounded_and_unlocked() {
        // specs/135 AC-A11-3
        let t = tempfile::tempdir().unwrap();
        let probe = Probe::default();
        let real = |p: &Path| probe.report(Some(p), Arc::new(legacy::RealFs), legacy::DEADLINE * 20, NOW, 30);
        let line = |r: &Report| r.line().unwrap();
        // A symlink to a readable file.
        let target = t.path().join("real.md");
        std::fs::write(&target, two_live(NOW)).unwrap();
        let link = t.path().join("link.md");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert_eq!(line(&real(&link)), "legacy: unreadable (a symbolic link), not counted");
        // A FIFO with no writer: refused from its metadata, never opened, so the read does not hang.
        let fifo = t.path().join("fifo.md");
        let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let at = Instant::now();
        assert_eq!(line(&real(&fifo)), "legacy: unreadable (not a regular file), not counted");
        assert!(at.elapsed() < Duration::from_secs(1));
        // Over 64 KiB.
        let big = t.path().join("big.md");
        std::fs::write(&big, vec![b'#'; legacy::MAX_BYTES + 1]).unwrap();
        assert_eq!(line(&real(&big)), "legacy: unreadable (over 64 KiB), not counted");
        std::fs::write(&big, vec![b'#'; legacy::MAX_BYTES]).unwrap();
        assert_eq!(real(&big), Report::Lines(0), "exactly 64 KiB is read");
        // A read slower than 50 ms (a fake filesystem).
        let slow = Fake::new(Some(Ok(two_live(NOW).into_bytes())), Some(Duration::from_millis(200)));
        let p2 = Probe::default();
        assert_eq!(line(&p2.report(Some(&target), slow.clone(), legacy::DEADLINE, NOW, 30)), "legacy: unreadable (timeout), not counted");
        // The register lock held by another thread: the probe, called directly, finishes within its deadline and never takes
        // or waits on the lock (the spy: this thread's lock asks, and the reader thread's).
        let dir = t.path().join("m");
        crate::machine::ensure_dir(&dir).unwrap();
        let (held_tx, held_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let lock = dir.join("heavy.lock");
        let holder = std::thread::spawn(move || {
            crate::machine::with_lock(&lock, || {
                held_tx.send(()).unwrap();
                let _ = done_rx.recv();
            })
            .unwrap()
        });
        held_rx.recv().unwrap();
        let asks = crate::forge_heavy::register_lock_asks();
        let quick = Fake::new(Some(Ok(two_live(NOW).into_bytes())), Some(Duration::from_millis(1)));
        let p3 = Probe::default();
        let at = Instant::now();
        assert_eq!(p3.report(Some(&target), quick.clone(), legacy::DEADLINE, NOW, 30), Report::Lines(2));
        assert!(at.elapsed() < legacy::DEADLINE + Duration::from_millis(20), "{:?}", at.elapsed());
        let at = Instant::now();
        assert_eq!(real(&target), Report::Lines(2));
        assert!(at.elapsed() < legacy::DEADLINE + Duration::from_millis(20), "{:?}", at.elapsed());
        assert_eq!(crate::forge_heavy::register_lock_asks(), asks, "the probe never asks for the register lock");
        assert!(!quick.locked.load(Ordering::SeqCst), "the reader never holds or asks for the register lock");
        done_tx.send(()).unwrap();
        holder.join().unwrap();
        // The caller-side assertion: called while this thread holds the register lock, the probe fails at entry.
        let m = M::new();
        let p4 = Probe::default();
        let target2 = target.clone();
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = crate::forge_heavy::with_register(&dir, NOW, &m, false, |_, _, _, _| Ok((p4.report(Some(&target2), Arc::new(legacy::RealFs), legacy::DEADLINE, NOW, 30), false)));
        }));
        let msg = caught.expect_err("the probe asserts its caller holds no register lock");
        let msg = msg.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| msg.downcast_ref::<String>().cloned()).unwrap_or_default();
        assert!(msg.contains("while holding the register lock"), "{msg}");
        assert!(!crate::forge_heavy::register_lock_held(), "the depth unwinds with the panic");
    }

    #[test]
    fn never_writes_legacy_file() {
        // specs/135 AC-A11-4: the file's bytes, inode and modification time are unchanged by every verb that admits or reports.
        use std::os::unix::fs::MetadataExt;
        let lf = tempfile::tempdir().unwrap();
        let path = lf.path().join("BUILD-SLOTS.md");
        std::fs::write(&path, two_live(NOW)).unwrap();
        let stamp = || {
            let md = std::fs::symlink_metadata(&path).unwrap();
            (std::fs::read(&path).unwrap(), md.ino(), md.mtime(), md.mtime_nsec(), md.mode())
        };
        let before = stamp();
        let (_t, s) = ws_with(&path, 2);
        let (m, d) = (M::new(), tempfile::tempdir().unwrap());
        let id = id_of(&take_as(&m, 102, d.path(), "a", &s, NOW));
        m.me.set(102);
        assert_eq!(renew(d.path(), Some(&id), None, false, &s, NOW + 60, &m).code, 0);
        assert_eq!(release(d.path(), Some(&id), false, NOW + 60, &m).code, 0);
        assert_eq!(heavy(&m, 102, d.path(), &s).code, 0);
        m.add(400, 101, "delphi", 50);
        let slot = finisher_take(&m, 400, d.path(), &s).unwrap();
        m.add(410, 400, "cargo", 52);
        slot.record_child(410, &m, NOW).unwrap();
        slot.renew(&m, NOW + 30).unwrap();
        m.kill(410);
        slot.release(&m, NOW + 60).unwrap();
        let rep = || legacy::report(&s.cfg, NOW);
        assert_eq!(rep(), Report::Lines(2));
        status_with(&m, d.path(), &s, false, &rep);
        status_with(&m, d.path(), &s, true, &rep);
        crate::doctor::legacy_slots_line(&rep(), &mut crate::report::Report::default());
        assert_eq!(stamp(), before, "no verb writes, edits or deletes BUILD-SLOTS.md");
    }

    #[test]
    fn legacy_report_deadline() {
        // specs/135 AC-A11-6: a read that never returns; ten reports in one process each return within 50 ms + 20 ms with the
        // timeout line, one read is ever in flight, and slot take succeeds meanwhile without touching the fake.
        let lf = tempfile::tempdir().unwrap();
        let path = lf.path().join("BUILD-SLOTS.md");
        std::fs::write(&path, two_live(NOW)).unwrap();
        let hung = Fake::new(Some(Ok(Vec::new())), None);
        let probe = Probe::default();
        let bound = legacy::DEADLINE + Duration::from_millis(20);
        let (m, d) = (M::new(), tempfile::tempdir().unwrap());
        let s = Setup::auto(8);
        let timeout = "legacy: unreadable (timeout), not counted";
        for i in 0..10 {
            let at = Instant::now();
            let r = probe.report(Some(&path), hung.clone(), legacy::DEADLINE, NOW, 30);
            assert!(at.elapsed() < bound, "report {i} took {:?}", at.elapsed());
            assert_eq!(r.line().as_deref(), Some(timeout));
            // The report paths with that report: slot status (text and JSON) and doctor.
            let rr = r.clone();
            assert!(status_with(&m, d.path(), &s, false, &|| rr.clone()).out.contains(timeout));
            let v: Value = serde_json::from_str(&status_with(&m, d.path(), &s, true, &|| rr.clone()).out).unwrap();
            assert_eq!((v["legacy_lines"].clone(), v["legacy_error"].clone()), (Value::Null, json!("timeout")));
            assert_eq!(doctor_lines(&r), vec![(crate::report::Level::Warn, timeout.to_string())]);
        }
        // Through status itself: the probe runs inside the report path, outside the lock, and returns at the deadline.
        let at = Instant::now();
        let o = status_with(&m, d.path(), &s, false, &|| probe.report(Some(&path), hung.clone(), legacy::DEADLINE, NOW, 30));
        assert!(o.out.contains(timeout));
        assert!(at.elapsed() < Duration::from_secs(2), "{:?}", at.elapsed());
        assert_eq!(hung.calls.load(Ordering::SeqCst), 1, "later reports start no second read");
        assert_eq!(hung.max.load(Ordering::SeqCst), 1, "at most one read in flight");
        let (_t, sc) = ws_with(&path, 2);
        id_of(&take_as(&m, 102, d.path(), "a", &sc, NOW));
        assert_eq!(hung.calls.load(Ordering::SeqCst), 1, "slot take never touches the fake");
    }
}
