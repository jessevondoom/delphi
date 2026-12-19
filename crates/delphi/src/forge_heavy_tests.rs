//! Spec 135 §19.8: AC-A5-4 to AC-A5-7 against a fake machine (the load and the process table set by the test).

use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// A process table and a load the test sets. `alive` is the table's view, start time included.
pub struct Fake {
    pub load: RefCell<Option<[f64; 3]>>,
    pub procs: RefCell<HashMap<i32, ProcInfo>>,
    pub me: i32,
}

impl Fake {
    pub fn new(load5: f64) -> Fake {
        let t: HashMap<i32, ProcInfo> = [
            (500, ProcInfo { ppid: 400, comm: "delphi".into(), start: 50 }),
            (400, ProcInfo { ppid: 300, comm: "zsh".into(), start: 40 }),
            (300, ProcInfo { ppid: 1, comm: "claude".into(), start: 30 }),
            (1, ProcInfo { ppid: 0, comm: "launchd".into(), start: 1 }),
            (777, ProcInfo { ppid: 400, comm: "cargo".into(), start: 77 }),
        ]
        .into();
        Fake { load: RefCell::new(Some([load5, load5, load5])), procs: RefCell::new(t), me: 500 }
    }
    pub fn kill(&self, pid: i32) {
        self.procs.borrow_mut().remove(&pid);
    }
}

impl Machine for Fake {
    fn load(&self) -> Option<[f64; 3]> {
        *self.load.borrow()
    }
    fn proc_info(&self, pid: i32) -> Option<ProcInfo> {
        self.procs.borrow().get(&pid).cloned()
    }
    fn alive(&self, pid: i32, start: u64) -> bool {
        self.procs.borrow().get(&pid).map(|p| p.start) == Some(start)
    }
    fn my_pid(&self) -> i32 {
        self.me
    }
}

const NOW: i64 = 1_765_000_000;

/// The §19.4 tests keep their 13 as `build_load` (§23.2.1) and room for every entry they record.
pub static SETUP: std::sync::LazyLock<crate::forge_slots::Setup> = std::sync::LazyLock::new(|| crate::forge_slots::Setup { cfg: crate::forge_slots::Config::from_text("[forge]\nbuild_slots = 64\nbuild_load = 13\nhost_only_load = 30\n", 8).unwrap(), legacy: vec![], legacy_note: None, legacy_unparsed: 0 });

fn req<'a>(dir: &'a Path, what: &'a str, pid: Option<i32>, by: &str, force: bool) -> StartReq<'a> {
    StartReq { dir, what, expect_min: 25, pid, by: by.into(), repo: Some("/r/.git".into()), force, json: false, thresholds: Thresholds::default(), now: NOW, tier: None, setup: &SETUP }
}

fn entries(dir: &Path) -> Vec<Entry> {
    load(dir).unwrap().entries
}

#[test]
fn ac_a5_4_start_records_and_done_removes_with_its_lines() {
    let t = tempfile::tempdir().unwrap();
    let m = Fake::new(4.0);
    let o = start(&req(t.path(), "cargo test --workspace", Some(777), "build/x", false), &m);
    assert_eq!(o.code, 0, "{}", o.err);
    assert!(o.out.contains("starting heavy: cargo test --workspace, ~25 min (pid 777, load 4.0)"), "{}", o.out);
    let e = entries(t.path());
    assert_eq!(e.len(), 1);
    assert_eq!((e[0].pid, e[0].pid_start, e[0].by.as_str(), e[0].expect_min), (777, 77, "build/x", 25));
    assert!(e[0].id.starts_with("h_") && e[0].id.len() == 10 && e[0].id[2..].chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(delphi_core::time::parse_rfc3339(&e[0].until), Some(NOW + 50 * 60), "until is twice the expected time");
    let d = done(t.path(), None, "build/x", false, NOW + 12 * 60, &m);
    assert_eq!(d.code, 0, "{}", d.err);
    assert!(d.out.contains("done heavy: cargo test --workspace (12 min)"), "{}", d.out);
    assert!(entries(t.path()).is_empty());
    let again = done(t.path(), None, "build/x", false, NOW, &m);
    assert_eq!(again.code, 0);
    assert!(again.out.contains("nothing to remove"), "{}", again.out);
}

#[test]
fn ac_a5_4_a_high_load_refuses_naming_the_live_work_and_force_records_with_a_warning() {
    let t = tempfile::tempdir().unwrap();
    let m = Fake::new(4.0);
    assert_eq!(start(&req(t.path(), "cargo build", Some(777), "build/a", false), &m).code, 0);
    *m.load.borrow_mut() = Some([15.2, 15.2, 15.2]);
    let o = start(&req(t.path(), "cargo clippy", None, "build/b", false), &m);
    assert_eq!(o.code, 1);
    assert!(o.err.contains("15.2") && o.err.contains("13") && o.err.contains("build/a · cargo build · pid 777"), "{}", o.err);
    assert_eq!(entries(t.path()).len(), 1, "a refusal records nothing");
    let at = req(t.path(), "cargo clippy", None, "build/b", false);
    *m.load.borrow_mut() = Some([13.0, 13.0, 13.0]);
    assert_eq!(start(&at, &m).code, 1, "at the threshold is refused too");
    let f = start(&req(t.path(), "cargo clippy", None, "build/b", true), &m);
    assert_eq!(f.code, 0, "{}", f.err);
    assert!(f.out.contains("recorded over the slot admission with --force (band api (load 13.0/13.0"), "{}", f.out);
    assert_eq!(entries(t.path()).len(), 2);
}

#[test]
fn ac_a5_4_thresholds_come_from_config_and_bad_values_keep_the_defaults() {
    assert_eq!(thresholds_from(""), Thresholds::default());
    assert_eq!(thresholds_from("[forge]\nheavy_start_load = 9\nheavy_pause_load = 15.5\n"), Thresholds { start: 9.0, pause: 15.5 });
    assert_eq!(thresholds_from("[forge]\nheavy_start_load = \"high\"\nheavy_pause_load = 0\n"), Thresholds::default());
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("workspaces").join(crate::start::DEFAULT_WORKSPACE);
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("config.toml"), "[forge]\nheavy_start_load = 6\n").unwrap();
    assert_eq!(thresholds(t.path(), t.path()).start, 6.0);
}

#[test]
fn ac_a5_5_dead_reused_and_expired_entries_clear_themselves() {
    let t = tempfile::tempdir().unwrap();
    let m = Fake::new(1.0);
    m.procs.borrow_mut().insert(801, ProcInfo { ppid: 1, comm: "cargo".into(), start: 81 });
    m.procs.borrow_mut().insert(802, ProcInfo { ppid: 1, comm: "cargo".into(), start: 82 });
    for (pid, by) in [(777, "build/live"), (801, "build/dead"), (802, "build/reused")] {
        assert_eq!(start(&req(t.path(), "cargo test", Some(pid), by, false), &m).code, 0);
    }
    m.kill(801);
    m.procs.borrow_mut().insert(802, ProcInfo { ppid: 1, comm: "other".into(), start: 999 });
    let (live_now, cleared) = live(t.path(), NOW + 60, &m).unwrap();
    assert_eq!(live_now.iter().map(|e| e.by.as_str()).collect::<Vec<_>>(), ["build/live"]);
    assert_eq!(cleared.len(), 2, "{:?}", cleared);
    assert!(cleared.iter().any(|c| c.contains("of build/dead (pid 801 not running)")), "{:?}", cleared);
    assert!(cleared.iter().any(|c| c.contains("of build/reused (pid 802 not running)")), "{:?}", cleared);
    assert_eq!(entries(t.path()).len(), 1, "the cleared entries are gone from the file");
    // Past `until` (started + 2 × 25 min) a live process no longer keeps its entry.
    let (after, cleared) = live(t.path(), NOW + 50 * 60, &m).unwrap();
    assert!(after.is_empty());
    assert!(cleared[0].contains("past its expected time"), "{:?}", cleared);
}

#[test]
fn ac_a5_5_done_names_its_own_finished_entry_and_refuses_another_holders_live_one() {
    let t = tempfile::tempdir().unwrap();
    let m = Fake::new(1.0);
    assert_eq!(start(&req(t.path(), "mine", Some(777), "build/me", false), &m).code, 0);
    assert_eq!(start(&req(t.path(), "theirs", None, "build/them", false), &m).code, 0);
    let theirs = entries(t.path()).into_iter().find(|e| e.by == "build/them").unwrap();
    assert_eq!(theirs.pid, 300, "without --pid the nearest non-shell ancestor is recorded");
    let o = done(t.path(), Some(&theirs.id), "build/me", false, NOW, &m);
    assert_eq!(o.code, 1);
    assert!(o.err.starts_with("not yours"), "{}", o.err);
    // The heavy process has ended (the skill's `wait`), and `done` still prints its line.
    m.kill(777);
    let d = done(t.path(), None, "build/me", false, NOW + 120, &m);
    assert!(d.out.contains("done heavy: mine (2 min)"), "{}", d.out);
    assert_eq!(entries(t.path()).len(), 1);
    // A dead entry of another holder may be removed by anyone.
    m.kill(300);
    assert_eq!(done(t.path(), Some(&theirs.id), "build/me", false, NOW, &m).code, 0);
    assert!(entries(t.path()).is_empty());
}

#[test]
fn ac_a5_6_whose_pid() {
    let t = tempfile::tempdir().unwrap();
    let m = Fake::new(1.0);
    assert_eq!(start(&req(t.path(), "with pid", Some(777), "a", false), &m).code, 0);
    assert_eq!(start(&req(t.path(), "without", None, "b", false), &m).code, 0);
    let e = entries(t.path());
    assert_eq!((e[0].pid, e[0].pid_start), (777, 77));
    assert_eq!((e[1].pid, e[1].pid_start), (300, 30), "zsh is skipped: the session's own process");
    let gone = start(&req(t.path(), "x", Some(4242), "c", false), &m);
    assert_eq!(gone.code, 2, "a PID that is not running is refused");
    assert_eq!(holder(None, None, &m).unwrap(), "pid-300", "with no branch, the holder is the session's process");
    assert_eq!(holder(None, Some("build/x"), &m).unwrap(), "build/x");
    assert!(holder(Some("a b"), None, &m).is_err());
}

#[test]
fn ac_a5_7_a_malformed_register_is_exit_4_and_left_untouched() {
    let t = tempfile::tempdir().unwrap();
    let m = Fake::new(1.0);
    std::fs::write(t.path().join("heavy.json"), b"{not json").unwrap();
    let o = start(&req(t.path(), "x", Some(777), "a", false), &m);
    assert_eq!(o.code, 4);
    assert!(o.err.contains("heavy.json"), "{}", o.err);
    assert_eq!(done(t.path(), None, "a", false, NOW, &m).code, 4);
    assert!(live(t.path(), NOW, &m).is_err());
    assert_eq!(std::fs::read(t.path().join("heavy.json")).unwrap(), b"{not json");
}

#[test]
fn ac_a5_7_files_are_private_and_what_is_one_short_line() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("machine");
    let m = Fake::new(1.0);
    let long = format!("cargo\ttest\n--workspace `x` \u{7}{}", "y".repeat(200));
    let o = start(&StartReq { json: true, ..req(&dir, &long, Some(777), "a", false) }, &m);
    assert_eq!(o.code, 0, "{}", o.err);
    let v: serde_json::Value = serde_json::from_str(&o.out).unwrap();
    let what = v["entry"]["what"].as_str().unwrap();
    assert!(what.starts_with("cargo test --workspace 'x' y") && what.chars().count() == WHAT_MAX, "{what}");
    assert!(v["announce"].as_str().unwrap().starts_with("starting heavy: cargo test"));
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(std::fs::metadata(dir.join("heavy.json")).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(start(&req(&dir, " \n ", Some(777), "a", false), &m).code, 2);
    assert_eq!(start(&StartReq { expect_min: 241, ..req(&dir, "x", Some(777), "a", false) }, &m).code, 2);
}

#[test]
fn ac_a6_3_a_tier_is_recorded_out_of_range_is_refused_and_the_load_check_is_unchanged() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("machine");
    let m = Fake::new(4.0);
    let o = start(&StartReq { json: true, tier: Some(2), ..req(&dir, "cargo test", Some(777), "a", false) }, &m);
    assert_eq!(o.code, 0, "{}", o.err);
    let v: serde_json::Value = serde_json::from_str(&o.out).unwrap();
    assert_eq!(v["entry"]["tier"], 2);
    assert_eq!(entries(&dir)[0].tier, Some(2));
    assert!(std::fs::read_to_string(dir.join("heavy.json")).unwrap().contains("\"tier\": 2"));
    for bad in [0u8, 6] {
        let o = start(&StartReq { tier: Some(bad), ..req(&dir, "x", Some(777), "b", false) }, &m);
        assert_eq!(o.code, 2, "--tier {bad}");
        assert!(o.err.contains("--tier is 1 to 5"), "{}", o.err);
    }
    assert_eq!(entries(&dir).len(), 1, "a refused tier records nothing");
    let o = start(&req(&dir, "no tier", Some(777), "c", false), &m);
    assert_eq!(o.code, 0, "{}", o.err);
    assert_eq!(entries(&dir)[1].tier, None);
    assert!(!std::fs::read_to_string(dir.join("heavy.json")).unwrap().contains("\"tier\": null"), "an entry without a tier has none");
    // The load check is the same with or without a tier: refused at 13, recorded under --force.
    *m.load.borrow_mut() = Some([14.0, 14.0, 14.0]);
    let with = start(&StartReq { tier: Some(1), ..req(&dir, "x", Some(777), "d", false) }, &m);
    let without = start(&req(&dir, "x", Some(777), "d", false), &m);
    assert_eq!((with.code, without.code), (1, 1));
    assert_eq!(with.err, without.err);
    assert_eq!(start(&StartReq { tier: Some(1), ..req(&dir, "x", Some(777), "d", true) }, &m).code, 0);
    assert_eq!(entries(&dir).len(), 3);
}
