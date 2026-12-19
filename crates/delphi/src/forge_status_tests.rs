//! Spec 135 §19.8: AC-A5-9 and AC-A5-10 against a fake machine, a temporary home, machine directory and checkout.

use super::*;
use crate::forge_heavy::tests::Fake;
use crate::forge_heavy::{StartReq, start};
use crate::machine::ProcInfo;
use std::path::PathBuf;

const NOW: i64 = 1_765_000_000;

struct Fx {
    _t: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
    machine: PathBuf,
}

/// A checkout made of files only (no git process): `.git/HEAD` on `build/x`.
fn fixture() -> Fx {
    let t = tempfile::tempdir().unwrap();
    let repo = t.path().join("repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/build/x\n").unwrap();
    let home = t.path().join("home");
    let machine = t.path().join("machine");
    Fx { repo, home, machine, _t: t }
}

fn claims(fx: &Fx, rows: &[(&str, &str, &str)]) {
    let common = std::fs::canonicalize(fx.repo.join(".git")).unwrap().display().to_string();
    let fmt = |s: i64| delphi_core::time::format_unix_millis(s, 0);
    let c: Vec<Value> = rows.iter().map(|(spec, slice, by)| json!({"repo": common, "spec": spec, "slice": slice, "by": by, "branch": by, "at": fmt(NOW - 60), "expires": fmt(NOW + 3600)})).collect();
    std::fs::create_dir_all(fx.home.join("forge")).unwrap();
    std::fs::write(fx.home.join("forge/claims.json"), serde_json::to_vec(&json!({"version": 1, "claims": c})).unwrap()).unwrap();
}

fn heavy(fx: &Fx, m: &Fake, what: &str, pid: i32, by: &str) {
    heavy_at(fx, m, what, pid, by, None, NOW - 5 * 60);
}

fn heavy_at(fx: &Fx, m: &Fake, what: &str, pid: i32, by: &str, tier: Option<u8>, at: i64) {
    let r = StartReq { dir: &fx.machine, what, expect_min: 25, pid: Some(pid), by: by.into(), repo: None, force: true, json: false, thresholds: Thresholds::default(), now: at, tier, setup: &crate::forge_heavy::tests::SETUP };
    assert_eq!(start(&r, m).code, 0);
}

fn run(fx: &Fx, m: &Fake, json: bool) -> Out {
    status(&Req { repo: &fx.repo, home: &fx.home, machine_dir: &fx.machine, cores: 8, json, now: NOW }, m)
}

#[test]
fn the_verdict_follows_the_thresholds() {
    let t = Thresholds::default();
    assert_eq!(verdict(Some([4.0, 6.0, 9.0]), t), "room");
    assert_eq!(verdict(Some([30.0, 13.0, 9.0]), t), "wait");
    assert_eq!(verdict(Some([25.0, 21.0, 9.0]), t), "pause");
    assert_eq!(verdict(Some([19.0, 25.0, 9.0]), t), "wait", "a falling 1-minute load is not a pause");
    assert_eq!(verdict(None, t), "unknown");
}

#[test]
fn ac_a5_9_status_prints_each_part_with_its_tag_and_drops_the_stale_entry() {
    let fx = fixture();
    let m = Fake::new(4.0);
    m.procs.borrow_mut().insert(801, ProcInfo { ppid: 1, comm: "cargo".into(), start: 81 });
    heavy(&fx, &m, "cargo test --workspace", 777, "build/x");
    heavy(&fx, &m, "cargo build", 801, "build/gone");
    m.kill(801);
    claims(&fx, &[("135-the-forge", "A5-V1", "build/x")]);
    *m.load.borrow_mut() = Some([25.0, 21.0, 12.0]);
    let o = run(&fx, &m, false);
    assert_eq!(o.code, 0, "{}", o.err);
    let lines: Vec<&str> = o.out.lines().collect();
    assert!(lines[0].starts_with("Delphi forge status for this machine at ") && lines[0].ends_with(HEADER), "{}", o.out);
    assert!(lines[1].starts_with("load 25.00 21.00 12.00 (1, 5, 15 min) on 8 cores: band api; hold new heavy starts; pause only your own build or clippy between steps, never a running cargo test"), "{}", o.out);
    assert!(o.out.contains("\nmerge lane: free\n"), "{}", o.out);
    let h: Vec<&&str> = lines.iter().filter(|l| l.trim_start().starts_with("h_")).collect();
    assert_eq!(h.len(), 1, "the stale entry is dropped: {}", o.out);
    assert!(h[0].contains("pid 777 · 5 min of ~25") && h[0].contains("agent text (unverified): `cargo test --workspace`") && h[0].ends_with("[agent · build/x]"), "{}", h[0]);
    assert!(o.err.contains("cleared stale heavy entry") && o.err.contains("of build/gone (pid 801 not running)"), "{}", o.err);
    assert!(o.out.contains("  claim 135 A5-V1 · until ") && lines.iter().any(|l| l.starts_with("  claim") && l.ends_with("[agent · build/x]")), "{}", o.out);
    assert!(!o.out.contains("dropped"), "{}", o.out);
}

#[test]
fn ac_a5_9_empty_parts_are_left_out_and_the_room_verdict_shows() {
    let fx = fixture();
    let m = Fake::new(3.0);
    let o = run(&fx, &m, false);
    assert_eq!(o.code, 0, "{}", o.err);
    assert!(o.out.contains(" cores: band build; room (new heavy work starts under 13; pause between steps over 20)"), "{}", o.out);
    assert!(!o.out.contains("heavy work (") && !o.out.contains("claims on"), "{}", o.out);
    assert!(!fx.machine.exists() && !fx.home.exists(), "a status with nothing to read writes nothing");
}

#[test]
fn ac_a5_9_a_malformed_register_is_exit_4_naming_it() {
    let fx = fixture();
    std::fs::create_dir_all(&fx.machine).unwrap();
    std::fs::write(fx.machine.join("heavy.json"), "[").unwrap();
    let o = run(&fx, &Fake::new(1.0), false);
    assert_eq!(o.code, 4);
    assert!(o.err.contains("heavy.json"), "{}", o.err);
}

fn schema() -> jsonschema::Validator {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let s: Value = serde_json::from_str(&std::fs::read_to_string(root.join("schemas/forge-status.schema.json")).unwrap()).unwrap();
    jsonschema::validator_for(&s).unwrap()
}

#[test]
fn ac_a5_10_json_validates_and_a_field_failing_its_pattern_drops_and_counts() {
    let fx = fixture();
    let m = Fake::new(4.0);
    heavy(&fx, &m, "cargo `test`\nnow", 777, "build/x");
    claims(&fx, &[("135-the-forge", "A5-V1", "build/x"), ("135-the-forge", "A5-H1", "evil <b>"), ("135-the-forge", "bad slice!", "build/y")]);
    let o = run(&fx, &m, true);
    assert_eq!(o.code, 0, "{}", o.err);
    let v: Value = serde_json::from_str(&o.out).unwrap();
    let errs: Vec<String> = schema().iter_errors(&v).map(|e| e.to_string()).collect();
    assert!(errs.is_empty(), "{errs:?}\n{v}");
    assert_eq!(v["load"]["verdict"], "room");
    assert_eq!(v["load"]["band"], "build", "specs/135 §23.2.2: forge status gains the band");
    assert_eq!(v["lane"]["state"], "free");
    assert_eq!(v["heavy"][0]["what"], "cargo 'test' now");
    assert_eq!(v["claims"]["local"].as_array().unwrap().len(), 1);
    assert_eq!(v["dropped"], 2);
    assert!(!o.out.contains("evil"), "{}", o.out);
    let text = run(&fx, &m, false);
    assert!(text.out.contains("(2 lines dropped: unreadable)") && !text.out.contains("evil"), "{}", text.out);
    // An unreadable load still validates.
    *m.load.borrow_mut() = None;
    let v: Value = serde_json::from_str(&run(&fx, &m, true).out).unwrap();
    assert!(schema().is_valid(&v) && v["load"]["verdict"] == "unknown", "{v}");
}

#[test]
fn ac_a6_4_status_lists_heavy_work_by_tier_then_start_time_and_json_validates() {
    let fx = fixture();
    let m = Fake::new(4.0);
    for (pid, start) in [(801, 81), (802, 82), (803, 83)] {
        m.procs.borrow_mut().insert(pid, ProcInfo { ppid: 1, comm: "cargo".into(), start });
    }
    heavy_at(&fx, &m, "new capability", 801, "build/c", Some(5), NOW - 9 * 60);
    heavy_at(&fx, &m, "untiered", 802, "build/d", None, NOW - 10 * 60);
    heavy_at(&fx, &m, "fix later", 803, "build/b", Some(2), NOW - 3 * 60);
    heavy_at(&fx, &m, "fix first", 777, "build/a", Some(2), NOW - 7 * 60);
    let o = run(&fx, &m, false);
    assert_eq!(o.code, 0, "{}", o.err);
    let h: Vec<&str> = o.out.lines().filter(|l| l.trim_start().starts_with("h_")).collect();
    let order: Vec<&str> = h.iter().map(|l| l.rsplit("[agent · ").next().unwrap().trim_end_matches(']')).collect();
    assert_eq!(order, ["build/a", "build/b", "build/c", "build/d"], "{}", o.out);
    assert!(h[0].contains(" · tier 2 · pid 777 · ") && h[2].contains(" · tier 5 · pid 801 · "), "{}", o.out);
    assert!(!h[3].contains(" · tier "), "an entry without a tier prints none: {}", h[3]);
    let v: Value = serde_json::from_str(&run(&fx, &m, true).out).unwrap();
    let errs: Vec<String> = schema().iter_errors(&v).map(|e| e.to_string()).collect();
    assert!(errs.is_empty(), "{errs:?}\n{v}");
    let tiers: Vec<Value> = v["heavy"].as_array().unwrap().iter().map(|e| e["tier"].clone()).collect();
    assert_eq!(tiers, [json!(2), json!(2), json!(5), Value::Null]);
}

/// The red-team read of A5-L1: a lane record naming pull request 0 is never emitted (the schema allows only numbers from 1).
#[test]
fn a_lane_record_with_pull_request_zero_is_not_emitted() {
    let fx = fixture();
    let m = Fake::new(1.0);
    std::fs::create_dir_all(&fx.machine).unwrap();
    std::fs::write(fx.machine.join("merge-lane.json"), r#"{"version":1,"pid":777,"pid_start":1,"by":"build/x","repo":"/r","prs":[0],"mode":"pr","started":"2026-12-07T00:00:00Z"}"#).unwrap();
    let held = crate::machine::try_lock(&fx.machine.join("merge-lane.lock")).unwrap().unwrap();
    let o = run(&fx, &m, true);
    drop(held);
    let v: Value = serde_json::from_str(&o.out).unwrap();
    assert_eq!(v["lane"], serde_json::json!({"state": "unreadable"}), "{v}");
    let errs: Vec<String> = schema().iter_errors(&v).map(|e| e.to_string()).collect();
    assert!(errs.is_empty(), "{errs:?}");
}
