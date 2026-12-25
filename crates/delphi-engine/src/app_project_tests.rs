//! `specs/138b` §21 and §22.1 (slice A10-S2): work from the app belongs to the project picked, or is refused before anything happens.
//!
//! Every test drives the daemon as the app does, by method name and parameters, over a workspace with two registered projects outside
//! Delphi's home (inside it no folder is ever on hold).

use super::EngineService;
use crate::model::Step;
use crate::testkit::{ratify_spec, setup, Fx, LIVENESS};
use delphi_core::event::EventEnvelope;
use delphi_core::proto::{code, Scope};
use delphi_core::server::{CallContext, RpcOutcome};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const KEY: &str = "app-0a1b2c";
const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const SESSION: &str = "abcdef0123456789";

struct Two {
    f: Fx,
    svc: Arc<EngineService>,
    a: PathBuf,
    b: PathBuf,
    _dir: tempfile::TempDir,
}

/// A git repository at `dir/name` whose marker names `id`, as a joined project's has.
fn project(dir: &Path, name: &str, id: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::write(p.join("src/lib.rs"), format!("pub fn {name}() {{}}\n")).unwrap();
    delphi_core::project_marker::write(&p, id).unwrap();
    crate::worktree::tests::init_repo(&p, &dir.join("git-home"));
    p
}

/// The registry and `config.toml` as `delphi join` leaves them for these projects.
fn join(f: &Fx, projects: &[(&str, &Path)]) {
    let ws = &f.engine.ws.dir;
    let map: serde_json::Map<String, Value> = projects.iter().map(|(id, root)| (id.to_string(), json!({"project_id": id, "root": root}))).collect();
    std::fs::write(ws.join("local/projects.json"), json!({"schema": 1, "projects": map}).to_string()).unwrap();
    let roots: Vec<String> = projects.iter().map(|(_, r)| format!("{:?}", r.display().to_string())).collect();
    std::fs::write(ws.join("config.toml"), format!("[workspace]\nprojects = [{}]\n", roots.join(", "))).unwrap();
}

fn hold(f: &Fx, grants: &[&str]) {
    let k = delphi_core::app_keys::AppKey { name: KEY.into(), public_key: "ab".repeat(32), paired_at: "2026-12-01T00:00:00.000Z".into(), last_used: "2026-12-01T00:00:00.000Z".into(), app_version: "0.7.6".into(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false };
    delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&[k]).unwrap();
}

fn texts(text: &str, n: usize) -> Vec<Step> {
    (0..n).map(|_| Step::text(text)).collect()
}

/// A workspace with no project yet, and two repositories beside it.
fn unjoined(steps: Vec<Step>) -> Two {
    beside(setup(steps, 5.0, |_| {}))
}

fn beside(f: Fx) -> Two {
    ratify_spec(&f);
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (a, b) = (project(&root, "alpha", A), project(&root, "beta", B));
    let svc = EngineService::new(f.engine.clone(), &f.m.id);
    svc.adopt(f.m.clone());
    hold(&f, &["read", "request", "control", "private"]);
    Two { f, svc, a, b, _dir: dir }
}

fn two(steps: Vec<Step>) -> Two {
    let t = unjoined(steps);
    join(&t.f, &[(A, &t.a), (B, &t.b)]);
    t
}

async fn act(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
    svc.app_act(KEY, method, p).await.unwrap_or_else(|| panic!("{method} is an act of the app"))
}

async fn read(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
    svc.extension().call(method, p, CallContext { scope: Scope::App, client_id: 7 }).await.expect("handled")
}

async fn ask(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
    svc.extension().app_request(KEY, method, p).await.expect("a request of the app")
}

async fn open(svc: &Arc<EngineService>, id: &str) -> String {
    let r = act(svc, "app.project_open", json!({"project_id": id})).await.unwrap_or_else(|e| panic!("open {id}: {}", e.message));
    assert_eq!(r["project_id"], id, "{r}");
    r["mission_id"].as_str().unwrap().to_string()
}

fn dir_of(t: &Two, mission: &str) -> PathBuf {
    delphi_core::sessions::dir(&t.f.engine.ws.dir, mission)
}

/// The missions on disk that are no host session's.
fn missions(t: &Two) -> Vec<String> {
    delphi_core::sessions::dirs(&t.f.engine.ws.dir).into_iter().map(|(id, _)| id).filter(|id| !id.starts_with("host-")).collect()
}

/// A mission folder as something outside the app leaves it, with `stamp` when it has one.
fn outside_mission(t: &Two, id: &str, stamp: Option<&str>) {
    let d = dir_of(t, id);
    std::fs::create_dir_all(d.join("events")).unwrap();
    if let Some(s) = stamp {
        std::fs::write(d.join("scope"), s).unwrap();
    }
}

fn turn(mission: &str, prompt: &str, turn: char, seq: u64) -> Value {
    json!({"mission": mission, "prompt": prompt, "expected_seq": seq, "turn_id": turn.to_string().repeat(32)})
}

fn with(mut p: Value, k: &str, v: &str) -> Value {
    p[k] = json!(v);
    p
}

async fn event(svc: &Arc<EngineService>, mission: &str, kind: &str) -> EventEnvelope {
    let m = svc.mission(Some(mission)).await.unwrap();
    let until = Instant::now() + LIVENESS;
    loop {
        let log = m.replay().unwrap();
        if let Some(e) = log.iter().rev().find(|e| e.kind == kind) {
            return e.clone();
        }
        assert!(Instant::now() < until, "no {kind} in {mission}: {:?}", log.iter().map(|e| (&e.kind, &e.payload)).collect::<Vec<_>>());
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn idle(svc: &Arc<EngineService>) {
    let until = Instant::now() + LIVENESS;
    while !svc.running.lock().unwrap().is_empty() {
        assert!(Instant::now() < until, "still running");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The folder the task's worktree was cut from.
fn built_in(t: &Two, e: &EventEnvelope) -> PathBuf {
    t.f.engine.exec.known_worktree(&e.mission_id, e.task_id.as_deref().unwrap()).expect("a worktree").project
}

fn reason(e: &delphi_core::proto::RpcError) -> &str {
    e.data.as_ref().and_then(|d| d["reason"].as_str()).unwrap_or("")
}

/// Every file of a folder with its bytes.
fn bytes(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(bytes(&e.path()));
        } else {
            out.insert(e.path(), std::fs::read(e.path()).unwrap());
        }
    }
    out
}

const BUILD: &str = "Implement @specs/011-retry.md: add a function as @project/beta/src/lib.rs does it";

/// AC-A10-1: a build from the app runs in the picked project, also when the first pointer of its task names the other one, and the
/// mission is the app's: stamped by the project and marked, the mark empty.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_1_a_build_runs_in_the_picked_project_whatever_its_first_pointer_names() {
    let t = two(texts("Built.", 8));
    let m = open(&t.svc, A).await;
    assert_eq!(std::fs::read_to_string(dir_of(&t, &m).join("scope")).unwrap(), A);
    assert_eq!(std::fs::read(dir_of(&t, &m).join("app")).unwrap(), b"", "the mark is an empty file");
    act(&t.svc, "app.task_submit", with(with(turn(&m, BUILD, 'a', 0), "project_id", A), "target", "builder")).await.unwrap();
    let e = event(&t.svc, &m, "worktree.created").await;
    assert_eq!((built_in(&t, &e), e.payload["project"].as_str()), (t.a.clone(), Some("alpha")));
}

/// AC-A10-1 and AC-A10-5: a handoff a coding tool left in the picked project is listed and resumes there, and its build runs there though
/// its text points at the other project. One left in the other project is neither listed nor resumed.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_5_a_handoff_of_the_picked_project_resumes_there_and_another_s_does_not() {
    let t = two(texts("Built.", 8));
    let host = CallContext { scope: Scope::Host, client_id: 0 };
    let other = "fedcba9876543210";
    for (session, cwd) in [(SESSION, &t.a), (other, &t.b)] {
        let put = json!({"session": session, "tool": "codex", "cwd": cwd.to_string_lossy(), "objective": BUILD, "target_agent": "builder"});
        t.svc.extension().call("host.handoff_put", put, host).await.expect("handled").unwrap();
    }
    let m = open(&t.svc, A).await;
    let drawn = json!({"mission_id": m, "project_id": A});
    let list = read(&t.svc, "app.handoff_list", drawn.clone()).await.unwrap();
    let ids: Vec<&str> = list["handoffs"].as_array().unwrap().iter().filter_map(|h| h["handoff_id"].as_str()).collect();
    assert_eq!(ids, [format!("ho_host_{SESSION}")]);
    let theirs = open(&t.svc, B).await;
    let get = |mission: &str, session: &str| read(&t.svc, "app.handoff_get", json!({"mission_id": mission, "handoff_id": format!("ho_host_{session}")}));
    let hash = get(&theirs, other).await.unwrap()["handoff"]["payload_blake3"].clone();
    let e = act(&t.svc, "app.handoff_resume", json!({"handoff_id": format!("ho_host_{other}"), "payload_blake3": hash, "mission": m, "project_id": A})).await.unwrap_err();
    assert_eq!(e.code, code::NOT_FOUND, "{}", e.message);
    assert!(t.svc.running.lock().unwrap().is_empty(), "nothing started");

    let hash = get(&m, SESSION).await.unwrap()["handoff"]["payload_blake3"].clone();
    let r = act(&t.svc, "app.handoff_resume", json!({"handoff_id": format!("ho_host_{SESSION}"), "payload_blake3": hash, "mission": m, "project_id": A})).await.unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!(r["mission_id"], json!(m));
    let e = event(&t.svc, &m, "worktree.created").await;
    assert_eq!(built_in(&t, &e), t.a, "the build follows the mission, not the handoff's text");
}

/// AC-A10-4, §21.2 item 4: the handoffs of a project taken out of the registry are not shown as the home's, nor the home's as its own.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_a10_a_removed_project_s_mission_lists_no_handoff_of_the_home() {
    let t = two(vec![]);
    let m = open(&t.svc, A).await;
    let home = delphi_core::sessions::dir(&t.f.engine.ws.dir, &format!("host-{SESSION}"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("handoff.json"), "{}").unwrap();
    join(&t.f, &[(B, &t.b)]);
    assert_eq!(read(&t.svc, "app.handoff_list", json!({"mission_id": m})).await.unwrap()["handoffs"], json!([]));
}

/// AC-A10-1: a console's build with a pointer runs where it did, in a mission of the other project too, and the app that opens that
/// mission for reading leaves its folder byte-for-byte as it was.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_1_a_console_build_keeps_its_order_and_its_mission_is_not_touched() {
    let t = two(texts("Built.", 8));
    // The pick renews the daemon's list, as a restart would.
    open(&t.svc, A).await;
    outside_mission(&t, "m-console", Some(A));
    let m = t.svc.mission(Some("m-console")).await.unwrap();
    let before = bytes(&m.dir);
    let list = read(&t.svc, "app.missions_list", json!({"project_id": A})).await.unwrap();
    let row = list["missions"].as_array().unwrap().iter().find(|r| r["mission_id"] == "m-console").unwrap().clone();
    act(&t.svc, "app.mission_open", json!({"mission_id": "m-console", "payload_blake3": row["mission_blake3"]})).await.unwrap();
    for method in ["observe.state", "app.session_context", "app.handoff_list"] {
        read(&t.svc, method, json!({"mission_id": "m-console", "project_id": A})).await.unwrap_or_else(|e| panic!("{method}: {}", e.message));
    }
    assert_eq!(bytes(&m.dir), before, "no stamp, no mark and no event is added");
    assert_ne!(open(&t.svc, A).await, "m-console", "a mission made outside the app is never the project's app mission");
    t.f.engine.run_task(&m, "builder", BUILD).await.unwrap();
    let e = event(&t.svc, "m-console", "worktree.created").await;
    assert_eq!(built_in(&t, &e), t.b, "the pointer decides, as before");
}

/// Each act that starts work, with parameters good enough to reach the checks of its mission.
fn starts_work() -> Vec<(&'static str, Value)> {
    vec![
        ("app.task_submit", json!({"prompt": "hello", "expected_seq": 0, "turn_id": "e".repeat(32)})),
        ("app.council_start", json!({"proposition": "Ship it?"})),
        ("app.council_follow", json!({"council_id": "t_0001", "verdict_blake3": "0".repeat(64)})),
        ("app.session_new", json!({"payload_blake3": "0".repeat(64)})),
        ("app.handoff_resume", json!({"handoff_id": format!("ho_host_{SESSION}"), "payload_blake3": "0".repeat(64)})),
        ("app.recovery_resume", json!({"payload_blake3": "0".repeat(64), "task_ids": ["t_0001"]})),
        ("app.research_ask", json!({"topic": "why do tides lag"})),
        ("app.research_continue", json!({"topic_id": "tides-0123abcd"})),
    ]
}

async fn start(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
    if method.starts_with("app.research") {
        ask(svc, method, p).await
    } else {
        act(svc, method, p).await
    }
}

/// AC-A10-2, AC-A10-11: for each act that starts work, a mission that is not of its `project_id` is refused, and so is a `project_id`
/// alone, a malformed one, and one named for a mission with no project; and nothing starts or is written in either mission.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_2_an_act_whose_mission_is_not_of_its_project_starts_nothing() {
    let t = two(vec![]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    let logs = || async { (t.svc.mission(Some(&a)).await.unwrap().replay().unwrap().len(), t.svc.mission(Some(&b)).await.unwrap().replay().unwrap().len()) };
    let before = logs().await;
    let made = missions(&t);
    for (method, p) in starts_work() {
        for (mission, project, want) in [
            (Some(a.as_str()), json!(B), code::FORBIDDEN),
            (Some(b.as_str()), json!(A), code::FORBIDDEN),
            (Some("m1"), json!(A), code::FORBIDDEN),
            (Some(a.as_str()), json!("c".repeat(32)), code::FORBIDDEN),
            (Some(a.as_str()), json!("default"), code::INVALID_PARAMS),
            (Some(a.as_str()), json!("../x"), code::INVALID_PARAMS),
            (None, json!(A), code::INVALID_PARAMS),
        ] {
            let mut p = p.clone();
            p["project_id"] = project.clone();
            if let Some(m) = mission {
                p["mission"] = json!(m);
            }
            let e = start(&t.svc, method, p).await.expect_err(method);
            assert_eq!(e.code, want, "{method} {mission:?} {project}: {}", e.message);
        }
    }
    assert!(t.svc.running.lock().unwrap().is_empty() && t.svc.research.lock().unwrap().is_none(), "nothing started");
    assert_eq!((logs().await, missions(&t)), (before, made), "nothing was written or made");
}

/// AC-A10-2: turns drawn in two projects each run in their own, also when the other was opened in between; each record names both.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_2_a_turn_runs_in_the_project_it_was_drawn_in_after_another_pick() {
    let t = two(texts("Done.", 4));
    let a = open(&t.svc, A).await;
    let b = open(&t.svc, B).await;
    assert_ne!(a, b);
    assert_eq!(t.svc.app_mission(), "m1", "a pick is the window's, not the daemon's");
    for (m, id) in [(&a, A), (&b, B)] {
        let r = act(&t.svc, "app.task_submit", with(turn(m, "hello", 'a', 0), "project_id", id)).await.unwrap_or_else(|e| panic!("{}", e.message));
        assert_eq!(r["mission_id"], json!(m));
        event(&t.svc, m, "task.completed").await;
    }
    let named: Vec<Value> = t.f.m.replay().unwrap().into_iter().filter(|e| e.kind == "app.request" && e.payload["method"] == "app.task_submit").map(|e| e.payload["ids"]["project_id"].clone()).collect();
    assert_eq!(named, [json!(A), json!(B)]);
}

/// AC-A10-3: a project joined while the daemon runs opens, and a build in it runs, with no restart; a pointer to it can be read.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_3_a_project_joined_while_the_daemon_runs_opens_and_builds() {
    let t = unjoined(texts("Built.", 8));
    assert_eq!(act(&t.svc, "app.project_open", json!({"project_id": A})).await.unwrap_err().code, code::NOT_FOUND);
    join(&t.f, &[(A, &t.a), (B, &t.b)]);
    let m = open(&t.svc, A).await;
    act(&t.svc, "app.task_submit", with(turn(&m, BUILD, 'a', 0), "target", "builder")).await.unwrap();
    let e = event(&t.svc, &m, "worktree.created").await;
    assert_eq!(built_in(&t, &e), t.a);
    let g = t.f.engine.projects.get();
    assert_eq!(g.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["alpha", "beta"], "the daemon's list of config.toml is renewed");
    // One that cannot be read keeps the list there was, and the project still opens.
    std::fs::write(t.f.engine.ws.dir.join("config.toml"), "[workspace\n").unwrap();
    assert_eq!(open(&t.svc, A).await, m);
    assert_eq!(*t.f.engine.projects.get(), *g);
}

/// Damage a project's marker: its folder is on hold from then on.
fn damage(root: &Path) {
    std::fs::write(root.join(".delphi-project"), "not a marker\n").unwrap();
}

/// AC-A10-4: an unknown, removed, held or missing project is refused with its reason and nothing is made; so is a list that cannot be
/// read, a folder in place of an id, and no id in a workspace that has projects.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_4_a_project_that_cannot_be_worked_in_is_refused_and_nothing_is_made() {
    let t = two(vec![]);
    let made = missions(&t);
    let refuse = |p: Value| {
        let svc = t.svc.clone();
        async move { act(&svc, "app.project_open", p).await.unwrap_err() }
    };
    let e = refuse(json!({"project_id": "c".repeat(32)})).await;
    assert_eq!((e.code, reason(&e)), (code::NOT_FOUND, "unregistered"));
    for bad in [json!({}), json!({"project_id": "default"}), json!({"project_id": t.a}), json!({"project_id": 7}), json!({"cwd": t.a}), json!({"project_id": A.to_uppercase()})] {
        assert_eq!(refuse(bad.clone()).await.code, code::INVALID_PARAMS, "{bad}");
    }
    damage(&t.a);
    let e = refuse(json!({"project_id": A})).await;
    assert_eq!((e.code, reason(&e)), (code::FORBIDDEN, "on_hold"), "{}", e.message);
    std::fs::rename(&t.b, t.b.with_extension("gone")).unwrap();
    let e = refuse(json!({"project_id": B})).await;
    assert_eq!((e.code, reason(&e)), (code::FORBIDDEN, "folder_missing"), "{}", e.message);
    std::fs::write(t.f.engine.ws.dir.join("local/projects.json"), "{not json").unwrap();
    for p in [json!({"project_id": A}), json!({})] {
        let e = refuse(p.clone()).await;
        assert_eq!((e.code, reason(&e)), (code::FORBIDDEN, "list_unreadable"), "{p}");
    }
    assert_eq!(missions(&t), made);
}

/// AC-A10-4: calls at once make one mission, and a later one finds it, after a restart of the daemon too (AC-A10-2).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_138b_ac_a10_4_two_opens_at_once_make_one_mission_and_a_restart_finds_it() {
    let t = two(vec![]);
    // Each on its own task and released together, so they really overlap.
    let go = Arc::new(tokio::sync::Barrier::new(8));
    let calls: Vec<_> = (0..8)
        .map(|_| {
            let (svc, go) = (t.svc.clone(), go.clone());
            tokio::spawn(async move {
                go.wait().await;
                open(&svc, A).await
            })
        })
        .collect();
    let mut got = std::collections::BTreeSet::new();
    for c in calls {
        got.insert(c.await.unwrap());
    }
    assert_eq!(got.len(), 1, "{got:?}");
    let x = got.pop_first().unwrap();
    assert_eq!(missions(&t).len(), 2, "m1 and the project's");
    let again = EngineService::new(t.f.engine.clone(), "m1");
    t.svc.missions.lock().unwrap().remove(&x);
    assert_eq!(open(&again, A).await, x);
    assert_eq!(missions(&t).len(), 2);
}

/// AC-A10-4: the project's own mission is found by its stamp and its mark both; one of them alone, or a held stamp, is not it, and
/// neither is ever added to a mission that exists.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_4_only_a_mission_with_the_stamp_and_the_mark_is_the_project_s() {
    let t = two(vec![]);
    outside_mission(&t, "m-stamp", Some(A));
    outside_mission(&t, "m-mark", None);
    std::fs::write(dir_of(&t, "m-mark").join("app"), "").unwrap();
    outside_mission(&t, "m-held", Some(&format!("held:{A}")));
    std::fs::write(dir_of(&t, "m-held").join("app"), "").unwrap();
    let before: Vec<_> = ["m-stamp", "m-mark", "m-held"].iter().map(|m| bytes(&dir_of(&t, m))).collect();
    let m = open(&t.svc, A).await;
    assert!(!["m-stamp", "m-mark", "m-held", "m1"].contains(&m.as_str()), "{m}");
    assert_eq!(["m-stamp", "m-mark", "m-held"].iter().map(|m| bytes(&dir_of(&t, m))).collect::<Vec<_>>(), before);
}

/// AC-A10-4: a key without `control` opens no project and still reads that project's History, a held project's too; no row is another
/// project's, and those with no project come after.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_4_a_key_without_control_reads_the_project_s_history_and_opens_nothing() {
    let t = two(vec![]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    outside_mission(&t, "m-console-a", Some(A));
    outside_mission(&t, "m-console-b", Some(B));
    outside_mission(&t, "m-held-a", Some(&format!("held:{A}")));
    outside_mission(&t, "m-default", Some("default"));
    hold(&t.f, &["read"]);
    let made = missions(&t);
    assert_eq!(act(&t.svc, "app.project_open", json!({"project_id": A})).await.unwrap_err().code, code::FORBIDDEN);
    damage(&t.a);
    let list = read(&t.svc, "app.missions_list", json!({"project_id": A})).await.unwrap();
    assert_eq!((&list["mission_id"], &list["session_id"], &list["session_blake3"]), (&Value::Null, &Value::Null, &Value::Null));
    let rows: Vec<(&str, Option<&str>)> = list["missions"].as_array().unwrap().iter().map(|r| (r["mission_id"].as_str().unwrap(), r["project_id"].as_str())).collect();
    let split = rows.iter().position(|(_, p)| p.is_none()).unwrap();
    let names = |r: &[(&str, Option<&str>)]| r.iter().map(|(m, _)| m.to_string()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(names(&rows[..split]), [a.as_str(), "m-console-a", "m-held-a"].map(String::from).into());
    assert!(rows[..split].iter().all(|(_, p)| *p == Some(A)) && rows[split..].iter().all(|(_, p)| p.is_none()), "{rows:?}");
    assert_eq!(names(&rows[split..]), ["m-default", "m1"].map(String::from).into());
    // With a mission of the project it names, that one is `current`; one of another project's is refused, as is any read of it.
    let drawn = read(&t.svc, "app.missions_list", json!({"project_id": A, "mission_id": a})).await.unwrap();
    assert_eq!(drawn["mission_id"], json!(a));
    for method in ["app.missions_list", "app.handoff_list", "observe.state", "usage.get"] {
        assert_eq!(read(&t.svc, method, json!({"project_id": A, "mission_id": b})).await.expect_err(method).code, code::FORBIDDEN, "{method}");
        assert!(read(&t.svc, method, json!({"project_id": A, "mission_id": a})).await.is_ok(), "{method}: on hold is still read");
    }
    assert_eq!(read(&t.svc, "observe.state", json!({"project_id": A})).await.unwrap_err().code, code::INVALID_PARAMS, "a project alone names no mission");
    assert_eq!(read(&t.svc, "app.missions_list", json!({"project_id": "c".repeat(32)})).await.unwrap_err().code, code::NOT_FOUND);
    assert_eq!(missions(&t), made);
}

/// AC-A10-4, AC-A10-11: with a project open, a damaged marker or a record taken out of the registry refuses every act that starts work,
/// also when only `mission` is named, and nothing starts; stopping still works; and a project put right is worked in again.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_work_in_a_project_held_or_gone_is_refused_when_only_the_mission_is_named() {
    let t = two(vec![Step::Hang, Step::text("Done.")]);
    let m = open(&t.svc, A).await;
    let running = act(&t.svc, "app.task_submit", turn(&m, "wait", 'a', 0)).await.unwrap()["task_id"].clone();
    let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
    let before = t.svc.mission(Some(&m)).await.unwrap().replay().unwrap().iter().filter(|e| e.kind == "task.created").count();
    for (what, want) in [("held", "on_hold"), ("gone", "unregistered"), ("moved", "folder_missing")] {
        match what {
            "held" => damage(&t.a),
            "gone" => join(&t.f, &[(B, &t.b)]),
            _ => {
                join(&t.f, &[(A, &t.a.with_extension("elsewhere")), (B, &t.b)]);
            }
        }
        for (method, p) in starts_work() {
            for p in [with(p.clone(), "mission", &m), with(with(p, "mission", &m), "project_id", A)] {
                let e = start(&t.svc, method, p).await.expect_err(method);
                // A folder that is gone is caught by the check of the mission itself first, in its own words.
                assert!(reason(&e) == want || (what == "moved" && e.message == crate::scope::MOVED_STAMP_LINE), "{what} {method}: {}", e.message);
            }
        }
        std::fs::write(t.a.join(".delphi-project"), &marker).unwrap();
    }
    assert!(t.svc.research.lock().unwrap().is_none());
    assert_eq!(t.svc.mission(Some(&m)).await.unwrap().replay().unwrap().iter().filter(|e| e.kind == "task.created").count(), before, "nothing started");
    damage(&t.a);
    join(&t.f, &[(B, &t.b)]);
    act(&t.svc, "app.task_cancel", json!({"task_id": running, "mission": m})).await.unwrap();
    idle(&t.svc).await;
    std::fs::write(t.a.join(".delphi-project"), &marker).unwrap();
    join(&t.f, &[(A, &t.a), (B, &t.b)]);
    act(&t.svc, "app.task_submit", turn(&m, "hello", 'b', 1)).await.unwrap();
}

/// AC-A10-4: the start of a build looks at the registry too, so one whose turn was let in before the project was held is refused, never
/// moved to another project; and a build already begun goes on in the folder it began in.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_4_a_build_in_a_held_project_is_refused_and_one_begun_keeps_its_folder() {
    let t = two(texts("Built.", 12));
    let m = t.svc.mission(Some(&open(&t.svc, A).await)).await.unwrap();
    let envelope = |task: &str| {
        let mut h = crate::handoff::HandoffEnvelope::root(&m.id, task, "builder", "Build it", vec![]);
        h.implements_spec = Some("specs/011-retry.md".into());
        h
    };
    t.f.engine.run_span(&m, "t_0101", envelope("t_0101"), None, 0).await.unwrap();
    assert_eq!(t.f.engine.exec.known_worktree(&m.id, "t_0101").unwrap().project, t.a);
    damage(&t.a);
    join(&t.f, &[(B, &t.b)]);
    let out = t.f.engine.run_span(&m, "t_0101", envelope("t_0101"), None, 0).await.unwrap();
    assert_eq!(out.status, crate::engine::Status::Done, "{}", out.text);
    assert_eq!(t.f.engine.exec.known_worktree(&m.id, "t_0101").unwrap().project, t.a);
    let out = t.f.engine.run_span(&m, "t_0102", envelope("t_0102"), None, 0).await.unwrap();
    assert_ne!(out.status, crate::engine::Status::Done, "{}", out.text);
    assert!(t.f.engine.exec.known_worktree(&m.id, "t_0102").is_none(), "no other project takes its place");
    let made = m.replay().unwrap().into_iter().filter(|e| e.kind == "worktree.created").count();
    assert_eq!(made, 1);
}

/// AC-A10-10 and AC-A10-7: an app that names a mission with no project, or none, starts work as before in a workspace with no project. In
/// one that has projects it is refused from A10-S4 (`no_project`'s tests).
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_10_an_older_app_starts_work_as_before_in_a_workspace_with_no_project() {
    let t = unjoined(texts("Done.", 12));
    act(&t.svc, "app.task_submit", turn("m1", "hello", 'a', 0)).await.unwrap();
    idle(&t.svc).await;
    let session = read(&t.svc, "app.missions_list", json!({})).await.unwrap();
    assert!(session["missions"][0].get("project_id").is_none(), "the list as it was: {session}");
    assert_eq!(act(&t.svc, "app.session_new", json!({"payload_blake3": session["session_blake3"]})).await.unwrap()["mission_id"], "m1");
    assert_eq!(act(&t.svc, "app.council_start", json!({"proposition": "Ship it?"})).await.unwrap()["mission_id"], "m1");
    ask(&t.svc, "app.research_ask", json!({"topic": "why do tides lag"})).await.unwrap();

    let t = unjoined(vec![Step::text("Done.")]);
    let r = act(&t.svc, "app.project_open", json!({})).await.unwrap();
    assert_eq!((&r["project_id"], &r["mission_id"]), (&Value::Null, &json!("m1")));
    assert!(!t.f.m.dir.join("app").exists() && !t.f.m.dir.join("scope").exists());
    act(&t.svc, "app.task_submit", turn("m1", "hello", 'a', 0)).await.unwrap();
}

/// A finished research topic at `root`.
fn topic(root: &Path, question: &str, run: &str) -> String {
    use crate::research_record as rr;
    rr::Topic::begin(root, &rr::Begin { question, asked_by: rr::Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: run }).unwrap().id
}

async fn research_ended(svc: &Arc<EngineService>) {
    let until = Instant::now() + LIVENESS;
    while svc.console_run_going() {
        assert!(Instant::now() < until, "the research run goes on");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// AC-A10-11: going on with research runs in the mission it names, after another pick too, and a topic with no project is not given one;
/// a project's topic is refused in a mission of another project and in one with none, and a follow-up question likewise.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_research_continues_in_the_project_drawn_and_not_in_another() {
    let t = two(vec![]);
    let ws = t.f.engine.ws.dir.clone();
    let (shared, own) = (topic(&ws, "Why do tides lag the moon?", "r-t-1"), topic(&t.a, "How does alpha retry?", "r-t-2"));
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    let run = || t.svc.research.lock().unwrap().clone();
    for p in [json!({"topic_id": own, "mission": b, "project_id": B}), json!({"topic_id": own, "mission": b}), json!({"topic_id": own, "mission": "m1"})] {
        let e = ask(&t.svc, "app.research_continue", p.clone()).await.unwrap_err();
        assert_eq!(e.code, code::FORBIDDEN, "{p}: {}", e.message);
    }
    let e = ask(&t.svc, "app.research_ask", json!({"question": "and beta?", "follows": own, "mission": b})).await.unwrap_err();
    assert_eq!(e.code, code::FORBIDDEN, "{}", e.message);
    // A mission with no project starts no work of the app's, so it follows no project's topic either, whether that project could be worked in or not.
    for held in [false, true] {
        let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
        if held {
            damage(&t.a);
        }
        let e = ask(&t.svc, "app.research_ask", json!({"question": "and gamma?", "follows": own, "mission": "m1"})).await.expect_err("a project's topic from no project");
        assert_eq!((e.code, e.message.as_str()), (code::FORBIDDEN, super::OLDER_APP), "held: {held}");
        std::fs::write(t.a.join(".delphi-project"), marker).unwrap();
    }
    assert!(run().is_none(), "nothing started");

    ask(&t.svc, "app.research_continue", json!({"topic_id": own, "mission": a, "project_id": A})).await.unwrap_or_else(|e| panic!("{}", e.message));
    let r = run().unwrap();
    assert_eq!((r.mission.as_deref(), r.project, r.topic.unwrap().dir.starts_with(&t.a)), (Some(a.as_str()), true, true));
    research_ended(&t.svc).await;
    ask(&t.svc, "app.research_continue", json!({"topic_id": shared, "mission": a, "project_id": A})).await.unwrap_or_else(|e| panic!("{}", e.message));
    let r = run().unwrap();
    assert_eq!((r.mission.as_deref(), r.project, r.topic.unwrap().dir.starts_with(&ws)), (Some(a.as_str()), false, true), "the topic is given no project");
    research_ended(&t.svc).await;
    // One that names neither a mission nor a project is refused, though the topic is a project's (§22.1 item 3, A10-S4).
    for (method, p) in [("app.research_continue", json!({"topic_id": own})), ("app.research_ask", json!({"question": "and why does alpha wait?", "follows": own}))] {
        let e = ask(&t.svc, method, p).await.expect_err(method);
        assert_eq!((e.code, e.message.as_str()), (code::FORBIDDEN, super::OLDER_APP), "{method}");
    }
}

/// §21.3: research an agent asks for in the app's mission of a project is filed in the workspace, not in the project's own folder.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_a10_research_from_the_app_s_mission_is_not_filed_in_the_project_s_folder() {
    let t = two(vec![]);
    let m = open(&t.svc, A).await;
    t.svc.agent_research(&m, "why do tides lag", "architect").await;
    let r = t.svc.research.lock().unwrap().clone().expect("started");
    assert_eq!((r.mission.as_deref(), r.project), (Some(m.as_str()), false));
    assert!(!t.a.join("research").exists());
}

/// §21.3, AC-A10-8: a note staged from the app is in the picked project's layer and in no other; memory is read from that layer; and a
/// finding made there stays in the mission's folder, is filed for that project, and is found from that project only where the operator
/// does not share research between projects. With `[projects] research_sharing = "workspace"`, the default, `specs/116` §5 item 3 shows a
/// finding to the other projects on the rule of `specs/115`, labelled (`shared_research`'s tests); this slice leaves that as it is.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_8_notes_memory_and_findings_of_the_app_are_the_picked_project_s() {
    let finding = json!({"question": "Why does the quollstore stall?", "conclusion": "The quollstore waits for a lock.", "status": "confirmed", "evidence": [{"pointer": "@project/alpha/src/lib.rs#L1", "shows": "the lock"}], "how_verified": "Read it."});
    let search = json!({"query": "why does the quollstore stall"});
    let t = two(vec![
        Step::tool("c1", "note", json!({"text": "the quollstore needs a warm cache"})),
        Step::tool("c2", "record_finding", finding),
        Step::text("Done."),
        Step::tool("c3", "kb_search", search.clone()),
        Step::text("Done."),
        Step::tool("c4", "kb_search", search),
        Step::text("Done."),
    ]);
    let ws = t.f.engine.ws.dir.clone();
    let layer = |id: &str| ws.join("local/projects").join(id);
    for (id, word) in [(A, "Wombat lesson."), (B, "Numbat lesson.")] {
        std::fs::create_dir_all(layer(id).join("memory/agents/investigator")).unwrap();
        std::fs::write(layer(id).join("memory/agents/investigator/lessons.md"), word).unwrap();
    }
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    let go = |m: String, id: &'static str| {
        let svc = t.svc.clone();
        async move {
            act(&svc, "app.task_submit", with(with(turn(&m, "why does it stall", 'a', 0), "project_id", id), "target", "investigator")).await.unwrap_or_else(|e| panic!("{}", e.message));
            event(&svc, &m, "task.completed").await;
            idle(&svc).await;
        }
    };
    go(a.clone(), A).await;
    // Two kinds of note: one the agent wrote, which is kept in the layer's own tier, and one staged from a refused card.
    let m = t.svc.mission(Some(&a)).await.unwrap();
    m.append(EventEnvelope::new(&a, "learn.staged", json!({"id": "n90", "trigger": "denied_card", "summary": "the bilbycache is never cleared", "event_seqs": [1], "tier": "L5"}))).await.unwrap();
    crate::learn::project_staged(&ws);
    let holds = |dir: PathBuf, word: &str| dir.is_dir() && bytes(&dir).values().any(|b| String::from_utf8_lossy(b).contains(word));
    for word in ["needs a warm cache", "bilbycache"] {
        assert!(holds(layer(A), word), "in the picked project's layer: {word}: {:?}", bytes(&ws.join("local")).keys().collect::<Vec<_>>());
        for elsewhere in [layer(B), ws.join("local/staged"), ws.join("local/memory"), ws.join("team")] {
            assert!(!holds(elsewhere.clone(), word), "{word} is in {}", elsewhere.display());
        }
    }
    let memory = |m: &str| crate::scope::prompt_layer(&ws, &dir_of(&t, m), "investigator").map(|l| format!("{l:?}")).unwrap_or_default();
    assert!(memory(&a).contains("Wombat") && !memory(&a).contains("Numbat"), "{}", memory(&a));
    assert!(memory(&b).contains("Numbat") && !memory(&b).contains("Wombat"), "{}", memory(&b));
    assert!(holds(dir_of(&t, &a).join("findings"), "waits for a lock"), "a finding stays in the mission's folder");

    assert_eq!(crate::finding_record::scope_of_dir(&dir_of(&t, &a)), A);
    let config = std::fs::read_to_string(ws.join("config.toml")).unwrap();
    std::fs::write(ws.join("config.toml"), format!("{config}[projects]\nresearch_sharing = \"project\"\n")).unwrap();
    crate::kb::Kb::open(&ws.join("local/state.db")).unwrap().refresh(&ws, "t").unwrap();
    let requests = t.f.model.requests().len();
    go(b, B).await;
    let seen = t.f.model.requests()[requests + 1..].iter().map(|r| r.body["messages"].to_string()).collect::<String>();
    assert!(!seen.contains("waits for a lock"), "not readable from the other project: {seen}");
    let requests = t.f.model.requests().len();
    act(&t.svc, "app.task_submit", with(turn(&a, "why does it stall", 'b', 1), "target", "investigator")).await.unwrap();
    idle(&t.svc).await;
    let seen = t.f.model.requests()[requests + 1..].iter().map(|r| r.body["messages"].to_string()).collect::<String>();
    assert!(seen.contains("waits for a lock"), "readable from its own: {seen}");
}

// Work that starts later than the act that asked for it: the project is looked at again when the work starts.

/// Put project A on hold, take it out of the registry, or register it in a folder that is not there.
fn unusable(t: &Two, how: &str) {
    match how {
        "held" => damage(&t.a),
        "gone" => join(&t.f, &[(B, &t.b)]),
        _ => join(&t.f, &[(A, &t.a.with_extension("elsewhere")), (B, &t.b)]),
    }
}

const UNUSABLE: [(&str, &str); 3] = [("held", "on_hold"), ("gone", "unregistered"), ("moved", "folder_missing")];

fn put_right(t: &Two, marker: &[u8]) {
    std::fs::write(t.a.join(".delphi-project"), marker).unwrap();
    join(&t.f, &[(A, &t.a), (B, &t.b)]);
}

/// AC-A10-11, research an agent asked for: the project is admitted when the card is answered and again when the run would start. One on
/// hold, gone or moved starts nothing, never in the workspace instead: the card stays open and says why, and so does the mission's log.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_an_agent_s_approved_research_starts_nothing_in_a_project_that_cannot_be_worked_in() {
    let t = two(vec![]);
    hold(&t.f, &["read", "answer", "request", "control", "private"]);
    let m = open(&t.svc, A).await;
    let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
    let broker = &t.f.engine.broker;
    for (how, want) in UNUSABLE {
        unusable(&t, how);
        t.svc.agent_research(&m, "why do tides lag", "architect").await;
        assert!(t.svc.research.lock().unwrap().is_none(), "{how}: a run started");
        let e = event(&t.svc, &m, "research.refused").await;
        assert!(e.payload["why"].as_str().is_some_and(|w| w.contains("project")), "{how}: {}", e.payload);

        let payload = json!({"topic": how});
        let waiting = broker.request(crate::approval::Request {
            approval_id: String::new(),
            mission_id: m.clone(),
            task_id: "t_0001".into(),
            span_id: "s1".into(),
            role: "architect".into(),
            tier: crate::approval::Tier::Amber,
            tool: "request_research".into(),
            pattern: format!("request_research {how}"),
            worktree: None,
            summary: "research".into(),
            payload: payload.clone(),
            payload_blake3: crate::approval::payload_blake3(&payload),
            timeout: Duration::from_secs(60),
            workspace: String::new(),
        });
        let id = waiting.approval_id.clone();
        let card = broker.card(&broker.get(&id).unwrap());
        let mut answer = json!({"approval_id": id, "workspace": broker.workspace(), "payload_blake3": card["payload_blake3"], "decision": "allow", "action": "once", "instance": card["instance"], "plan_hash": card["plan_hash"]});
        for k in ["trusted", "on_button", "past_guard"] {
            answer[k] = json!("1");
        }
        let e = act(&t.svc, "app.approval_resolve", answer.clone()).await.expect_err(how);
        assert_eq!(reason(&e), want, "{how}: {}", e.message);
        assert!(broker.get(&id).is_some(), "{how}: the card stays open");
        if how == "held" {
            put_right(&t, &marker);
            act(&t.svc, "app.approval_resolve", answer).await.unwrap_or_else(|e| panic!("{}", e.message));
        } else {
            let deny = json!({"approval_id": id, "workspace": broker.workspace(), "payload_blake3": card["payload_blake3"], "decision": "deny"});
            act(&t.svc, "app.approval_resolve", deny).await.unwrap_or_else(|e| panic!("{how}: a refusal is never held back: {}", e.message));
            put_right(&t, &marker);
        }
    }
    // A mission made outside the app keeps its order: its project's folder, whatever the marker says.
    outside_mission(&t, "m-console", Some(A));
    damage(&t.a);
    t.svc.agent_research("m-console", "why do tides lag", "architect").await;
    assert!(t.svc.research.lock().unwrap().as_ref().is_some_and(|r| r.project), "as before this slice");
}

/// AC-A10-11, a card of pages to fetch: approving it goes on with the topic, so the topic's project and the mission's are admitted before
/// the answer is recorded. Refused, nothing is recorded or started and the card stays open; declining always works; and the run goes on
/// in the card's own mission.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_a_fetch_card_of_a_project_that_cannot_be_worked_in_is_not_approved() {
    use super::super::fetch_request as fr;
    let _serial = fr::GRANT_TESTS.lock().await;
    let t = two(vec![]);
    hold(&t.f, &["read", "answer", "request", "control", "private"]);
    let (ws, home) = (t.f.engine.ws.dir.clone(), t.f.engine.ws.home.clone());
    let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
    let app = open(&t.svc, A).await;
    open(&t.svc, B).await;
    let mut n = 0;
    // A topic of the project from a mission with none (an older app's), and a topic of the workspace from the project's mission.
    for (mission, root) in [("m1", t.a.clone()), (app.as_str(), ws.clone())] {
        for (how, _) in UNUSABLE {
            n += 1;
            let run = format!("r-f-{n}");
            let id = topic(&root, &format!("Do moorings change tide {n}?"), &run);
            let found = crate::research_record::find(&ws, &id).unwrap();
            found.refused(&run, &format!("https://late-{n}.example/one"), "not_fetchable").unwrap();
            let m = t.svc.mission(Some(mission)).await.unwrap();
            fr::raise_after_run(&m, &ws, &home, &found, &run, None).await;
            let cards = t.svc.sources_cards().await.unwrap()["fetch_requests"].as_array().cloned().unwrap();
            assert_eq!(cards.len(), 1, "{cards:?}");
            let answer = |decision: &str| {
                let mut p = json!({"approval_id": cards[0]["id"], "mission_id": mission, "payload_blake3": cards[0]["payload_blake3"], "workspace": "ws", "decision": decision});
                if decision == "approve" {
                    p["selected"] = json!([0]);
                }
                p
            };
            unusable(&t, how);
            let e = act(&t.svc, "app.approval_resolve", answer("approve")).await.expect_err(how);
            assert!(e.message.contains("project"), "{mission} {how}: {}", e.message);
            assert!(t.svc.research.lock().unwrap().is_none(), "{mission} {how}: a run started");
            assert!(!m.replay().unwrap().iter().any(|e| e.kind == "decision.resolved" && e.payload["choice_id"] == "approve"), "{mission} {how}: the answer was recorded");
            assert_eq!(t.svc.sources_cards().await.unwrap()["fetch_requests"].as_array().unwrap().len(), 1, "{mission} {how}: the card stays open");
            if (mission, how) != (app.as_str(), "moved") {
                act(&t.svc, "app.approval_resolve", answer("decline")).await.unwrap_or_else(|e| panic!("{mission} {how}: {}", e.message));
                put_right(&t, &marker);
            } else {
                put_right(&t, &marker);
                act(&t.svc, "app.approval_resolve", answer("approve")).await.unwrap_or_else(|e| panic!("{}", e.message));
                assert_eq!(t.svc.research.lock().unwrap().as_ref().unwrap().mission.as_deref(), Some(mission), "the run is the card's mission's");
            }
        }
    }
}

/// AC-A10-11, a followed Council: each step is a new task, so each looks at the project before it starts. The chain stops with its reason
/// in the log. In a mission made outside the app the app follows nothing (A10-S4), and a follow from the console goes on as before.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_a_council_s_next_step_does_not_start_in_a_project_put_on_hold() {
    for (mission, from_app, steps) in [("app", true, 1), ("outside", true, 0), ("app", false, 1), ("outside", false, 2)] {
        let t = two(vec![]);
        let m = if mission == "app" {
            open(&t.svc, A).await
        } else {
            outside_mission(&t, "m-console", Some(A));
            "m-console".to_string()
        };
        let state = t.svc.mission(Some(&m)).await.unwrap();
        let hash = super::super::tests::write_verdict_in(&state, &[(None, "architect", "write the schema"), (None, "strategist", "check the scope")]).await;
        // The first step's own model call finds the project whole; it is put on hold before that step ends.
        let root = t.a.clone();
        t.f.model.respond_with(move |_| {
            damage(&root);
            Step::text("Done.")
        });
        if from_app {
            let r = act(&t.svc, "app.council_follow", json!({"council_id": "t_0001", "verdict_blake3": hash, "mission": m})).await;
            if steps == 0 {
                assert_eq!(r.expect_err("made outside the app").message, super::OUTSIDE_APP);
                assert!(!state.replay().unwrap().iter().any(|e| e.kind == "council.followed" || e.kind == "task.created"));
                continue;
            }
            r.unwrap_or_else(|e| panic!("{}", e.message));
        } else {
            t.svc.council_follow_in(&state, &Value::Null, false, None, "console").await.unwrap_or_else(|e| panic!("{}", e.message));
        }
        let until = Instant::now() + LIVENESS;
        let count = |kind: &str| state.replay().unwrap().iter().filter(|e| e.kind == kind).count();
        while count("task.failed") == 0 && count("task.output") < 2 {
            assert!(Instant::now() < until, "{mission} {from_app}: the chain neither stopped nor ended");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(count("task.created"), steps, "{mission}, from the app: {from_app}");
        if steps == 1 {
            let e = event(&t.svc, &m, "task.failed").await;
            assert!(e.payload["error"].as_str().unwrap().contains("on hold"), "{}", e.payload);
        }
        idle(&t.svc).await;
    }
}

/// AC-A10-11, a turn that waited for its place in the mission's order: the project is looked at again before its task starts.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_a_turn_that_waited_looks_at_the_project_again() {
    let t = two(texts("Done.", 4));
    let m = open(&t.svc, A).await;
    let lock = t.svc.turn_lock(&m);
    let held = lock.lock().await;
    let (svc, p) = (t.svc.clone(), turn(&m, "hello", 'a', 0));
    let waiting = tokio::spawn(async move { act(&svc, "app.task_submit", p).await });
    tokio::time::sleep(Duration::from_millis(500)).await;
    damage(&t.a);
    drop(held);
    let e = waiting.await.unwrap().expect_err("the project is on hold now");
    assert_eq!(reason(&e), "on_hold", "{}", e.message);
    assert!(!t.svc.mission(Some(&m)).await.unwrap().replay().unwrap().iter().any(|e| e.kind == "task.created"), "nothing started");
}

/// AC-A10-1: two projects whose folders have the same name. In the app's mission of one, `@project/<name>/` is that project's folder, for a
/// build's `AGENTS.md` and for what its agents read, whichever is listed first, and for a build begun before the project was put on hold.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_1_a_project_s_own_name_reads_its_own_folder_when_another_has_the_same_name() {
    let t = unjoined(vec![]);
    let root = t.a.parent().unwrap().to_path_buf();
    for d in ["x", "y"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    let (a, b) = (project(&root.join("x"), "app", A), project(&root.join("y"), "app", B));
    std::fs::write(a.join("AGENTS.md"), "Conventions of the first wombat.\n").unwrap();
    std::fs::write(b.join("AGENTS.md"), "Conventions of the second numbat.\n").unwrap();
    join(&t.f, &[(A, &a), (B, &b)]);
    let agent = |m: &str, task: &str, role: &str| {
        let mut h = crate::handoff::HandoffEnvelope::root(m, task, role, "Read the conventions", vec![]);
        h.implements_spec = (role == "builder").then(|| "specs/011-retry.md".into());
        h
    };
    let said = |from: usize| t.f.model.requests()[from..].iter().map(|r| r.body["messages"].to_string()).collect::<String>();
    // One reply that reads, then one that ends, over and over.
    let turn_no = std::sync::atomic::AtomicUsize::new(0);
    t.f.model.respond_with(move |_| match turn_no.fetch_add(1, std::sync::atomic::Ordering::SeqCst) % 2 {
        0 => Step::tool("c1", "read_file", json!({"path": "@project/app/AGENTS.md"})),
        _ => Step::text("Done."),
    });
    for (id, own, other) in [(A, "first wombat", "second numbat"), (B, "second numbat", "first wombat")] {
        let m = t.svc.mission(Some(&open(&t.svc, id).await)).await.unwrap();
        for (task, role) in [("t_0101", "architect"), ("t_0102", "builder")] {
            let from = t.f.model.requests().len();
            t.f.engine.run_span(&m, task, agent(&m.id, task, role), None, 0).await.unwrap();
            assert!(said(from).contains(own) && !said(from).contains(other), "{id} {role}: {}", said(from));
        }
        let from = t.f.model.requests().len();
        act(&t.svc, "app.task_submit", with(turn(&m.id, "Implement @specs/011-retry.md", 'a', 0), "target", "builder")).await.unwrap();
        event(&t.svc, &m.id, "worktree.created").await;
        idle(&t.svc).await;
        assert!(said(from).contains(own) && !said(from).contains(other), "{id}, the pointer to AGENTS.md: {}", said(from));
        // A build begun goes on, with its own folder under its own name, also when the daemon has forgotten it, as after a restart.
        damage(if id == A { &a } else { &b });
        for restarted in [false, true] {
            if restarted {
                t.f.engine.exec.forget(&m.id, "t_0102");
            }
            let from = t.f.model.requests().len();
            t.f.engine.run_span(&m, "t_0102", agent(&m.id, "t_0102", "builder"), None, 0).await.unwrap();
            assert!(said(from).contains(own) && !said(from).contains(other), "{id}, on hold, restarted: {restarted}: {}", said(from));
        }
    }
}

/// AC-A10-11, a build that waited on its card (no ratified spec): the project is looked at again once the operator has answered. On hold,
/// gone or moved, nothing is cut and the exemption is not recorded; a build already begun goes on in its folder.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_a_build_that_waited_on_its_card_looks_at_the_project_again() {
    let t = two(texts("Built.", 30));
    let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
    let m = t.svc.mission(Some(&open(&t.svc, A).await)).await.unwrap();
    let count = |kind: &str| m.replay().unwrap().iter().filter(|e| e.kind == kind).count();
    // Run `task` with no spec; do `meanwhile` while its card is open; approve it.
    let run = |task: &'static str, how: Option<&'static str>| {
        let (e, m2, t) = (t.f.engine.clone(), m.clone(), &t);
        async move {
            let h = crate::handoff::HandoffEnvelope::root(&m2.id, task, "builder", "Build it", vec![]);
            let going = tokio::spawn(async move { e.run_span(&m2, task, h, None, 0).await.unwrap() });
            let card = crate::testkit::pending_card_where(&t.f, |c| c.tool == "build_without_spec").await.expect("the card");
            if let Some(how) = how {
                unusable(t, how);
            }
            t.f.engine.broker.resolve(&card.approval_id, &card.payload_blake3, crate::approval::Answer::Allow, "console-1").unwrap();
            going.await.unwrap()
        }
    };
    for (task, how) in [("t_0201", "held"), ("t_0202", "gone"), ("t_0203", "moved")] {
        let out = run(task, Some(how)).await;
        assert!(t.f.engine.exec.known_worktree(&m.id, task).is_none(), "{how}: a build started");
        assert_ne!(out.status, crate::engine::Status::Done, "{how}: {}", out.text);
        assert!(format!("{:?} {}", out.status, out.text).contains("project"), "{how}, the reason: {:?} {}", out.status, out.text);
        assert_eq!((count("worktree.created"), count("exemption.approved")), (0, 0), "{how}");
        put_right(&t, &marker);
    }
    assert_eq!(run("t_0204", None).await.status, crate::engine::Status::Done);
    let out = run("t_0204", Some("held")).await;
    assert_eq!(out.status, crate::engine::Status::Done, "a build begun goes on: {}", out.text);
    assert_eq!(t.f.engine.exec.known_worktree(&m.id, "t_0204").unwrap().project, t.a);
}

/// AC-A10-11, an investigator's first command: it copies the project then, so the project is looked at then, not only when the span began.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_an_investigation_copies_nothing_of_a_project_put_on_hold() {
    if delphi_sandbox::Sandbox::detect().is_err() {
        return;
    }
    let t = beside(crate::testkit::setup_with_exec(vec![], 5.0, |_| {}, |c| c.sandbox = crate::exec::SandboxMode::Prefer));
    join(&t.f, &[(A, &t.a), (B, &t.b)]);
    let m = t.svc.mission(Some(&open(&t.svc, A).await)).await.unwrap();
    let made = || m.replay().unwrap().iter().filter(|e| e.kind == "investigation.worktree_created").count();
    for (task, held) in [("t_0301", false), ("t_0302", true)] {
        let (root, turn_no) = (t.a.clone(), std::sync::atomic::AtomicUsize::new(0));
        t.f.model.respond_with(move |_| {
            if turn_no.fetch_add(1, std::sync::atomic::Ordering::SeqCst) > 0 {
                return Step::text("Done.");
            }
            if held {
                damage(&root);
            }
            Step::tool("c1", "run_command", json!({"argv": ["ls"]}))
        });
        let h = crate::handoff::HandoffEnvelope::root(&m.id, task, "investigator", "Look", vec![]);
        t.f.engine.run_span(&m, task, h, None, 0).await.unwrap();
        assert_eq!(made(), 1, "held: {held}");
    }
    let last = event(&t.svc, &m.id, "tool.result").await;
    assert!(last.payload["content"].as_str().unwrap().contains("on hold"), "{}", last.payload);
}

/// AC-A10-11, a research request whose setup takes time (it reads keys and lists): the project is looked at again before the run's record is
/// begun, for a new question, a follow-up and a topic gone on with.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_research_looks_at_the_project_again_after_its_setup() {
    let t = two(vec![]);
    let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
    let own = topic(&t.a, "How does alpha retry?", "r-s-1");
    let m = open(&t.svc, A).await;
    for (method, p) in [("app.research_ask", json!({"question": "why wait?"})), ("app.research_ask", json!({"question": "and then?", "follows": own})), ("app.research_continue", json!({"topic_id": own}))] {
        for (how, _) in UNUSABLE {
            // The setup waits here.
            let (locked, is_locked) = std::sync::mpsc::channel();
            let (release, released) = std::sync::mpsc::channel::<()>();
            let svc = t.svc.clone();
            let holder = std::thread::spawn(move || {
                let _held = svc.research_web.lock().unwrap();
                locked.send(()).unwrap();
                let _ = released.recv();
            });
            is_locked.recv().unwrap();
            let (svc, p2) = (t.svc.clone(), with(p.clone(), "mission", &m));
            let waiting = tokio::spawn(async move { ask(&svc, method, p2).await });
            tokio::time::sleep(Duration::from_millis(700)).await;
            unusable(&t, how);
            release.send(()).unwrap();
            holder.join().unwrap();
            let e = waiting.await.unwrap().expect_err(how);
            assert!(e.message.contains("project"), "{method} {how}: {}", e.message);
            assert!(t.svc.research.lock().unwrap().is_none(), "{method} {how}: a run started");
            put_right(&t, &marker);
        }
    }
}

/// AC-A10-11, a handoff that waited for the host's own calls: the project is looked at again, and the handoff is still there to resume.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_11_a_handoff_that_waited_looks_at_the_project_again() {
    let t = two(texts("Done.", 4));
    let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
    let put = json!({"session": SESSION, "tool": "codex", "cwd": t.a.to_string_lossy(), "objective": "Say hello", "target_agent": "architect"});
    t.svc.extension().call("host.handoff_put", put, CallContext { scope: Scope::Host, client_id: 0 }).await.expect("handled").unwrap();
    let m = open(&t.svc, A).await;
    let id = format!("ho_host_{SESSION}");
    let hash = read(&t.svc, "app.handoff_get", json!({"mission_id": m, "handoff_id": id})).await.unwrap()["handoff"]["payload_blake3"].clone();
    let p = json!({"handoff_id": id, "payload_blake3": hash, "mission": m});
    let gate = t.svc.host_gate.lock().await;
    let (svc, p2) = (t.svc.clone(), p.clone());
    let waiting = tokio::spawn(async move { act(&svc, "app.handoff_resume", p2).await });
    tokio::time::sleep(Duration::from_millis(500)).await;
    damage(&t.a);
    drop(gate);
    let e = waiting.await.unwrap().expect_err("the project is on hold now");
    assert_eq!(reason(&e), "on_hold", "{}", e.message);
    put_right(&t, &marker);
    act(&t.svc, "app.handoff_resume", p).await.unwrap_or_else(|e| panic!("it can still be resumed: {}", e.message));
    idle(&t.svc).await;
}

/// A card of `mission`'s task, raised as the engine raises one: waiting in the broker, with its `approval.requested` in that mission's log.
async fn raise(t: &Two, mission: &str, task: &str) -> Value {
    let broker = &t.f.engine.broker;
    let payload = json!({"command": format!("make {mission}")});
    let waiting = broker.request(crate::approval::Request {
        approval_id: String::new(),
        mission_id: mission.into(),
        task_id: task.into(),
        span_id: "s1".into(),
        role: "builder".into(),
        tier: crate::approval::Tier::Red,
        tool: "shell".into(),
        pattern: "shell make".into(),
        worktree: None,
        summary: format!("CARD-TEXT of {mission}"),
        payload: payload.clone(),
        payload_blake3: String::new(),
        timeout: Duration::from_secs(600),
        workspace: String::new(),
    });
    let r = broker.get(&waiting.approval_id).unwrap();
    let mut ev = EventEnvelope::new(mission, "approval.requested", r.event_payload());
    ev.task_id = Some(task.into());
    t.svc.mission(Some(mission)).await.unwrap().append(ev).await.unwrap();
    broker.card(&r)
}

/// AC-A10-6, the count: with a card waiting in each of two projects and one with no project, none of them in the mission that is open,
/// each project counts one and the third is counted apart, whichever mission is read and on the socket an app that is not attached reads.
/// Numbers and project ids only.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_a_card_in_a_mission_that_is_not_open_is_counted_for_its_project() {
    let t = two(vec![]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    outside_mission(&t, "m-none", None);
    for m in [&a, &b, "m-none"] {
        raise(&t, m, "t_0001").await;
    }
    let narrator = CallContext { scope: Scope::Narrator, client_id: 9 };
    let open_one = t.svc.extension().call("observe.state", json!({}), narrator).await.expect("handled").unwrap();
    assert_eq!(open_one["mission_id"], "m1", "a mission with no card of its own");
    assert_eq!(open_one["approvals"], json!({}), "what the total was made from until now: the open mission's log alone");
    let want = json!({"projects": {A: 1, B: 1}, "no_project": 1});
    assert_eq!(open_one["waiting"], want);
    for m in [&a, &b, "m-none", "m1"] {
        assert_eq!(read(&t.svc, "observe.state", json!({"mission_id": m})).await.unwrap()["waiting"], want, "{m}");
    }
}

/// An object of an app's read without the flag its cache reads (`app_cache::flag_rows`).
fn plain(v: &Value) -> Value {
    let mut v = v.clone();
    v.as_object_mut().unwrap_or_else(|| panic!("an object")).remove("cache_private");
    v
}

/// AC-A10-6, the cards: whichever mission is open, the app's list names each card's project and mission and when it was raised, its card is
/// answered, and the count goes down. A relay's and a console's list carry no project, and the count carries no card text.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_each_card_names_its_project_and_is_answered_whichever_mission_is_open() {
    let t = two(vec![]);
    hold(&t.f, &["read", "answer", "request", "control"]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    outside_mission(&t, "m-none", None);
    for m in [&a, &b, "m-none"] {
        raise(&t, m, "t_0001").await;
    }
    let before = crate::host_rpc::now_ms() as u64;
    let list = read(&t.svc, "approval.list", json!({})).await.unwrap();
    let of = |mission: &str| list.as_array().unwrap().iter().find(|c| c["mission_id"] == mission).unwrap_or_else(|| panic!("{mission}: {list}")).clone();
    assert_eq!(plain(&of(&a)["project"]), json!({"id": A, "name": "alpha", "under": null}));
    assert_eq!(plain(&of(&b)["project"]), json!({"id": B, "name": "beta", "under": null}));
    assert!(of("m-none").as_object().unwrap().contains_key("project") && of("m-none")["project"].is_null(), "no project is said, not left out");
    let since = of(&a)["since_ms"].as_u64().unwrap();
    assert!(since <= before + 1000 && since + 60_000 > before, "{since} against {before}");
    let pending = |scope| t.svc.pending_json_for(scope).to_string();
    for scope in [Scope::Relay, Scope::Console] {
        assert!(!pending(scope).contains("\"project\"") && !pending(scope).contains("alpha"), "{scope:?}");
    }
    assert!(pending(Scope::Narrator).contains("alpha"), "a window that only reads sees it too");
    let state = read(&t.svc, "observe.state", json!({"mission_id": "m1"})).await.unwrap();
    assert!(!state["waiting"].to_string().contains("CARD-TEXT") && !state["waiting"].to_string().contains("alpha"));

    // Another mission is the daemon's open one; the card of the first is answered all the same.
    let card = of(&a);
    let mut answer = json!({"approval_id": card["approval_id"], "workspace": card["workspace"], "payload_blake3": card["payload_blake3"], "decision": "allow", "action": "once", "instance": card["instance"], "plan_hash": card["plan_hash"]});
    for k in ["trusted", "on_button", "past_guard"] {
        answer[k] = json!("1");
    }
    act(&t.svc, "app.approval_resolve", answer).await.unwrap_or_else(|e| panic!("{}", e.message));
    let state = read(&t.svc, "observe.state", json!({"mission_id": "m1"})).await.unwrap();
    assert_eq!(state["waiting"], json!({"projects": {B: 1}, "no_project": 1}));
    // A project taken out of the list, or one that cannot be worked in: its card is still counted for it, never as one of no project.
    join(&t.f, &[(A, &t.a)]);
    let state = read(&t.svc, "observe.state", json!({"mission_id": "m1"})).await.unwrap();
    assert_eq!(state["waiting"], json!({"projects": {B: 1}, "no_project": 1}));
    let list = read(&t.svc, "approval.list", json!({})).await.unwrap();
    let gone = list.as_array().unwrap().iter().find(|c| c["mission_id"] == b).unwrap();
    assert_eq!(plain(&gone["project"]), json!({"id": B, "name": null, "under": null}));
}

fn run(t: &Two, mission: &str, task: &str) {
    t.svc.running.lock().unwrap().insert((mission.to_string(), task.to_string()), super::super::Running { target: "builder".into(), prompt: "x".into(), started: Instant::now() });
}

fn running(t: &Two) -> Vec<String> {
    let mut v: Vec<String> = t.svc.running.lock().unwrap().keys().map(|(m, task)| format!("{m}/{task}")).collect();
    v.sort();
    v
}

/// AC-A10-6, Stop all: with the project named, its tasks stop in every mission of it, whoever began them, and no other project's and no
/// console's. It works in a project no work may start in, and an id that is not a project's or is damaged stops nothing.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_stop_all_stops_the_named_project_s_tasks_and_no_others() {
    let t = two(vec![]);
    let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    outside_mission(&t, "m-console-a", Some(A));
    outside_mission(&t, "m-console", None);
    let begin = || {
        t.svc.running.lock().unwrap().clear();
        for m in [&a, "m-console-a", &b, "m-console"] {
            run(&t, m, "t_0001");
        }
    };
    let mut others = vec![format!("{b}/t_0001"), "m-console/t_0001".to_string()];
    others.sort();
    let stop = json!({"all": true, "project_id": A});
    begin();
    let state = read(&t.svc, "observe.state", json!({"mission_id": a})).await.unwrap();
    assert_eq!(plain(&state["stop_all"]), json!({"project_id": A, "tasks": 2}), "a mission of the project the app has not open counts too");
    let r = act(&t.svc, "app.task_cancel", stop.clone()).await.unwrap();
    assert_eq!(r["cancelled"].as_array().unwrap().len(), 2, "{r}");
    assert_eq!(running(&t), others);
    let e = event(&t.svc, "m-console-a", "task.cancelled").await;
    assert_eq!(e.payload["by"], format!("app:{KEY}"));

    // Nothing asks whether work may start there.
    for (how, _) in UNUSABLE {
        begin();
        unusable(&t, how);
        let state = read(&t.svc, "observe.state", json!({"mission_id": a})).await.unwrap();
        assert_eq!(plain(&state["stop_all"]), json!({"project_id": A, "tasks": 2}), "{how}: it is still offered");
        act(&t.svc, "app.task_cancel", stop.clone()).await.unwrap_or_else(|e| panic!("{how}: {}", e.message));
        assert_eq!(running(&t), others, "{how}");
        put_right(&t, &marker);
    }

    // An id of no project stops nothing, and a damaged one is refused: neither is read as "every project".
    begin();
    let all = running(&t);
    let r = act(&t.svc, "app.task_cancel", json!({"all": true, "project_id": "c".repeat(32)})).await.unwrap();
    assert_eq!((r["cancelled"].clone(), running(&t)), (json!([]), all.clone()));
    for p in [json!({"all": true, "project_id": null}), json!({"all": true, "project_id": ""}), json!({"all": true, "project_id": "alpha"}), json!({"all": true, "project_id": A.to_uppercase()}), json!({"project_id": A}), json!({"all": false, "project_id": A}), json!({"all": true, "project_id": A, "mission": a}), json!({"task_id": "t_0001", "project_id": A})] {
        let e = act(&t.svc, "app.task_cancel", p.clone()).await.expect_err(&p.to_string());
        assert_eq!((e.code, running(&t)), (code::INVALID_PARAMS, all.clone()), "{p}: {}", e.message);
    }
    // The project is not required: an app from before it, and one with no project, stop everything, as before.
    let r = act(&t.svc, "app.task_cancel", json!({"all": true})).await.unwrap();
    assert_eq!((r["cancelled"].as_array().unwrap().len(), running(&t)), (4, vec![]));
}

/// AC-A10-10, this slice's rows: in a workspace with no project Stop all is every task's, named by nothing; once there is a project, a
/// mission with none is offered no Stop all, and one task at a time is stopped there. A project list that cannot be read counts as one with
/// projects.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_10_stop_all_in_a_workspace_with_no_project_and_in_a_mission_with_none() {
    let t = unjoined(vec![]);
    outside_mission(&t, "m-other", None);
    let stop_all = |m: &'static str| {
        let svc = t.svc.clone();
        async move { read(&svc, "observe.state", json!({"mission_id": m})).await.unwrap() }
    };
    run(&t, "m1", "t_0001");
    run(&t, "m-other", "t_0001");
    let state = stop_all("m1").await;
    assert_eq!((plain(&state["stop_all"]), state["waiting"].clone()), (json!({"project_id": null, "tasks": 2}), json!({"projects": {}, "no_project": 0})));
    act(&t.svc, "app.task_cancel", json!({"all": true})).await.unwrap();
    assert!(running(&t).is_empty());

    join(&t.f, &[(A, &t.a), (B, &t.b)]);
    run(&t, "m1", "t_0001");
    run(&t, "m-other", "t_0001");
    let state = stop_all("m1").await;
    assert!(state.as_object().unwrap().contains_key("stop_all") && state["stop_all"].is_null(), "said, so an older daemon is told apart: {}", state["stop_all"]);
    act(&t.svc, "app.task_cancel", json!({"task_id": "t_0001", "mission": "m1"})).await.unwrap();
    assert_eq!(running(&t), ["m-other/t_0001"], "one task at a time still stops");
    std::fs::write(t.f.engine.ws.dir.join("local/projects.json"), "{").unwrap();
    assert!(stop_all("m1").await["stop_all"].is_null());
}

/// `specs/151` §14.6 item 1: two projects of one name are told apart by their parent folder, further up where that is the same, and by
/// their own folder where they share it; a name no other project has needs nothing.
#[test]
fn spec_138b_ac_a10_6_projects_of_one_name_are_told_apart() {
    let entry = |id: char, name: &str, root: &str| crate::scope::ProjectEntry { id: crate::scope::ProjectId::parse(&id.to_string().repeat(32)).unwrap(), name: name.into(), root: root.into(), private: false };
    let told = |list: &[crate::scope::ProjectEntry]| crate::scope::told_apart(list).into_iter().map(|(id, under)| (id.chars().next().unwrap(), under)).collect::<Vec<_>>();
    let s = |x: &str| Some(x.to_string());
    assert_eq!(told(&[entry('a', "site", "/x/work/site"), entry('b', "site", "/x/home/site"), entry('c', "tides", "/x/work/tides")]), [('a', s("work")), ('b', s("home")), ('c', None)]);
    assert_eq!(told(&[entry('a', "site", "/x/one/web/site"), entry('b', "site", "/x/two/web/site")]), [('a', s("one/web")), ('b', s("two/web"))]);
    assert_eq!(told(&[entry('a', "site", "/x/work/site-1"), entry('b', "site", "/x/work/site-2")]), [('a', s("site-1")), ('b', s("site-2"))]);
}

#[path = "app_waiting_tests.rs"]
mod waiting;

#[path = "app_no_project_tests.rs"]
mod no_project;
