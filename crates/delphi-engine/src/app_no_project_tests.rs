//! `specs/138b` §21.2 items 4, 6 and 7, §22.1 item 3 and §23.1 item 3, slice A10-S4: History and Handoffs by project, the refusal of work
//! that names no project, and what waited in the queue or on a timer looked at again when it starts.

use super::*;
use crate::timers::{NewTimer, OPERATOR};

const OLDER: &str = "Update the Delphi app, then try again.";
const OUTSIDE: &str = "This conversation was started outside the app, so it is read only here. Start a new one to go on.";

/// Put project A in the state the daemon refuses with `word` (`ProjectRefusal::code`).
fn refuse_with(t: &Two, word: &str) {
    match word {
        "on_hold" => damage(&t.a),
        "unregistered" => join(&t.f, &[(B, &t.b)]),
        "folder_missing" => join(&t.f, &[(A, &t.a.with_extension("elsewhere")), (B, &t.b)]),
        // Two ids at one folder: the registration has a problem.
        "not_usable" => join(&t.f, &[(A, &t.a), ("cccccccccccccccccccccccccccccccc", &t.a), (B, &t.b)]),
        "list_unreadable" => std::fs::write(t.f.engine.ws.dir.join("local/projects.json"), "{not json").unwrap(),
        _ => unreachable!("{word}"),
    }
}

const WORDS: [&str; 5] = ["on_hold", "unregistered", "folder_missing", "not_usable", "list_unreadable"];

async fn console(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
    svc.extension().call(method, p, CallContext { scope: Scope::Console, client_id: 3 }).await.expect("handled")
}

fn kinds(t: &Two, mission: &str, kind: &str) -> Vec<EventEnvelope> {
    delphi_core::log::replay(&dir_of(t, mission)).unwrap_or_default().into_iter().filter(|e| e.kind == kind).collect()
}

/// AC-A10-10, second row: from this slice an older app's act that names neither a mission nor a project, or a mission with no project, starts
/// nothing in a workspace that has projects, and says what to do. Reads, answers to cards and stops still work.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_10_an_older_app_s_act_that_names_no_project_is_refused_in_a_workspace_with_projects() {
    let t = two(vec![]);
    hold(&t.f, &["read", "answer", "request", "control", "private"]);
    outside_mission(&t, "m-default", Some("default"));
    let made = missions(&t);
    let list = t.f.engine.ws.dir.join("local/projects.json");
    let good = std::fs::read(&list).unwrap();
    for (method, p) in starts_work() {
        for mission in [None, Some("m1"), Some("m-default")] {
            let p = mission.map_or(p.clone(), |m| with(p.clone(), "mission", m));
            if method == "app.task_submit" && mission.is_none() {
                assert_eq!(start(&t.svc, method, p).await.expect_err(method).code, code::INVALID_PARAMS, "a turn has always named its mission");
                continue;
            }
            let e = start(&t.svc, method, p.clone()).await.expect_err(method);
            assert_eq!((e.code, e.message.as_str(), reason(&e)), (code::FORBIDDEN, OLDER, "no_project"), "{method} {mission:?}");
            // A list that cannot be read may hold projects.
            std::fs::write(&list, "{").unwrap();
            let e = start(&t.svc, method, p).await.expect_err(method);
            assert_eq!(reason(&e), "list_unreadable", "{method} {mission:?}: {}", e.message);
            std::fs::write(&list, &good).unwrap();
        }
    }
    assert!(t.svc.running.lock().unwrap().is_empty() && t.svc.research.lock().unwrap().is_none(), "nothing started");
    assert!(kinds(&t, "m1", "task.created").is_empty() && kinds(&t, "m1", "session.started").len() <= 1);
    assert_eq!(missions(&t), made);

    for method in ["observe.state", "app.missions_list", "app.handoff_list", "app.owed_list", "app.session_context", "app.history_timeline"] {
        read(&t.svc, method, json!({"zoom": "week"})).await.unwrap_or_else(|e| panic!("{method}: {}", e.message));
    }
    let card = raise(&t, "m1", "t_0001").await;
    let deny = json!({"approval_id": card["approval_id"], "workspace": card["workspace"], "payload_blake3": card["payload_blake3"], "decision": "deny"});
    act(&t.svc, "app.approval_resolve", deny).await.unwrap_or_else(|e| panic!("{}", e.message));
    run(&t, "m1", "t_0001");
    act(&t.svc, "app.task_cancel", json!({"all": true})).await.unwrap();
    assert!(running(&t).is_empty(), "stopping is not harder");
}

/// §21.2 item 4 and AC-A10-1: a project's mission made outside the app is read in the app and takes no work from it, and no byte of it
/// changes; the state says why, so the window need not guess.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_1_a_project_s_mission_made_outside_the_app_takes_no_work_from_the_app() {
    let t = two(vec![]);
    outside_mission(&t, "m-console", Some(A));
    milestone(&t, "m-console", "2026-12-01T10:00:00.000Z");
    std::fs::write(dir_of(&t, "m-console").join("events/.lock"), "").unwrap();
    let before = bytes(&dir_of(&t, "m-console"));
    for (method, p) in starts_work() {
        for p in [with(p.clone(), "mission", "m-console"), with(with(p, "mission", "m-console"), "project_id", A)] {
            let e = start(&t.svc, method, p).await.expect_err(method);
            assert_eq!((e.code, e.message.as_str(), reason(&e)), (code::FORBIDDEN, OUTSIDE, "outside_app"), "{method}");
        }
    }
    let app = open(&t.svc, A).await;
    for (mission, want) in [("m-console", json!("outside_app")), ("m1", json!("no_project")), (app.as_str(), Value::Null)] {
        let state = read(&t.svc, "observe.state", json!({"mission_id": mission})).await.unwrap();
        assert!(state.as_object().unwrap().contains_key("read_only") && state["read_only"] == want, "{mission}: {}", state["read_only"]);
    }
    assert_eq!(bytes(&dir_of(&t, "m-console")), before);
    // With no project in the workspace nothing is read only.
    let t = unjoined(vec![]);
    assert_eq!(read(&t.svc, "observe.state", json!({})).await.unwrap()["read_only"], Value::Null);
}

/// What the operator's other tools do is as it was, in a workspace with projects: the console (which `delphi chat` and `delphi run` are
/// too) and a coding tool start work in a mission with no project and in one made outside the app, though the app may not.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_a10_the_console_and_a_coding_tool_start_work_where_the_app_may_not() {
    let t = two(texts("Done.", 30));
    // The pick renews the daemon's list, as a restart would.
    open(&t.svc, A).await;
    outside_mission(&t, "m-console", Some(A));
    for m in ["m1", "m-console"] {
        for (method, p, kind) in [
            ("task.submit", json!({"target": "architect", "prompt": "hello"}), "task.completed"),
            ("session.new", json!({}), "session.started"),
            ("council.start", json!({"proposition": "Ship it?"}), "council.started"),
            ("task.submit", json!({"target": "builder", "prompt": BUILD}), "worktree.created"),
        ] {
            console(&t.svc, method, with(p, "mission_id", m)).await.unwrap_or_else(|e| panic!("{m} {method}: {}", e.message));
            event(&t.svc, m, kind).await;
            idle(&t.svc).await;
        }
        let state = t.svc.mission(Some(m)).await.unwrap();
        let hash = super::super::super::tests::write_verdict_in(&state, &[(None, "architect", "write the schema")]).await;
        assert!(!hash.is_empty());
        console(&t.svc, "council.follow", json!({"mission_id": m})).await.unwrap_or_else(|e| panic!("{m}: {}", e.message));
        event(&t.svc, m, "council.followed").await;
    }
    console(&t.svc, "research.start", json!({"topic": "why do tides lag"})).await.unwrap_or_else(|e| panic!("{}", e.message));
    research_ended(&t.svc).await;
    let host = CallContext { scope: Scope::Host, client_id: 0 };
    let asked = json!({"session": SESSION, "tool": "claude-code", "cwd": t.b.to_string_lossy(), "question": "does aspirin reduce fever", "new": true});
    let r = t.svc.extension().call("host.request_research", asked, host).await.expect("handled").unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!(r["status"], "queued");
}

/// The same for a mission of a project on hold, gone or moved: the console's work there keeps its order.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_a10_the_console_works_in_a_mission_of_a_project_the_app_is_refused_in() {
    for word in ["on_hold", "unregistered", "not_usable", "list_unreadable"] {
        let t = two(texts("Done.", 4));
        outside_mission(&t, "m-console", Some(A));
        t.svc.mission(Some("m-console")).await.unwrap();
        refuse_with(&t, word);
        console(&t.svc, "task.submit", json!({"target": "architect", "prompt": "hello", "mission_id": "m-console"})).await.unwrap_or_else(|e| panic!("{word}: {}", e.message));
        event(&t.svc, "m-console", "task.completed").await;
    }
}

fn milestone(t: &Two, mission: &str, at: &str) {
    let dir = dir_of(t, mission).join("events");
    std::fs::create_dir_all(&dir).unwrap();
    let mut e = EventEnvelope::new(mission, "research.finished", json!({"outcome": "done"}));
    (e.seq, e.timestamp) = (1, at.into());
    std::fs::write(dir.join("000001.jsonl"), format!("{}\n", serde_json::to_string(&e).unwrap())).unwrap();
}

/// §21.2 item 6 and AC-A10-7: History of a project is its missions and host sessions, then those with no project, each chapter saying which;
/// none of another project's, and none whose project cannot be read. The project alone is enough, and a project on hold is still read. An
/// app that names no project gets the list as it was.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_7_history_of_a_project_leaves_out_every_other_project_s() {
    let t = two(vec![]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    for (m, stamp) in [("m-a", Some(A)), ("host-abcdef0123456789", Some(A)), ("m-b", Some(B)), ("host-fedcba9876543210", Some(B)), ("m-none", None), ("m-damaged", Some("not a project"))] {
        outside_mission(&t, m, stamp);
        milestone(&t, m, "2026-12-01T10:00:00.000Z");
    }
    let chapters = |v: &Value| v["chapters"].as_array().unwrap().iter().map(|c| (c["id"].as_str().unwrap().to_string(), c["project_id"].as_str().map(String::from))).collect::<std::collections::BTreeMap<_, _>>();
    let of_a = || [("m-a", Some(A)), ("host-abcdef0123456789", Some(A)), ("m-none", None)].into_iter().map(|(m, p)| (m.to_string(), p.map(String::from)));
    let v = read(&t.svc, "app.history_timeline", json!({"zoom": "week", "project_id": A, "mission_id": a})).await.unwrap();
    let mut want: std::collections::BTreeMap<_, _> = of_a().collect();
    want.insert(a.clone(), Some(A.to_string()));
    assert_eq!(chapters(&v), want);
    let shown: std::collections::BTreeSet<&str> = v["milestones"].as_array().unwrap().iter().map(|m| m["chapter"].as_str().unwrap()).collect();
    assert_eq!(shown, ["m-a", "host-abcdef0123456789", "m-none"].into());
    // A key that may only read names the project alone, and it may be on hold.
    hold(&t.f, &["read"]);
    damage(&t.a);
    let v = read(&t.svc, "app.history_timeline", json!({"zoom": "week", "project_id": A})).await.unwrap();
    assert_eq!(chapters(&v), of_a().collect());
    assert!(v["chapters"].as_array().unwrap().iter().all(|c| c["current"] == false));
    assert_eq!(read(&t.svc, "app.history_timeline", json!({"zoom": "week", "project_id": A, "mission_id": b})).await.unwrap_err().code, code::FORBIDDEN);
    assert_eq!(read(&t.svc, "app.history_timeline", json!({"zoom": "week", "project_id": "d".repeat(32)})).await.unwrap_err().code, code::NOT_FOUND);
    // A conversation with no project, opened from that list, reads the same list.
    for method in ["app.history_timeline", "app.missions_list"] {
        let v = read(&t.svc, method, json!({"zoom": "week", "project_id": A, "mission_id": "m-none"})).await.unwrap_or_else(|e| panic!("{method}: {}", e.message));
        let row = v["chapters"].as_array().or(v["missions"].as_array()).unwrap().iter().find(|r| r["id"] == "m-none" || r["mission_id"] == "m-none").unwrap().clone();
        assert_eq!((&row["current"], &row["project_id"]), (&json!(true), &Value::Null), "{method}");
        assert_eq!(read(&t.svc, method, json!({"zoom": "week", "project_id": A, "mission_id": "m-damaged"})).await.unwrap_err().code, code::FORBIDDEN, "{method}");
    }
    let all = read(&t.svc, "app.history_timeline", json!({"zoom": "week"})).await.unwrap();
    assert!(chapters(&all).contains_key("m-b") && all["chapters"].as_array().unwrap().iter().all(|c| c.get("project_id").is_none()), "as it was: {all}");
    // The same of the missions: one whose project cannot be read is not said to have none.
    let list = read(&t.svc, "app.missions_list", json!({"project_id": A})).await.unwrap();
    assert!(!list.to_string().contains("m-damaged") && !list.to_string().contains("m-b"), "{list}");
}

/// §21.2 item 6: a project taken out of Delphi while its conversation is open is still read there: its missions, its handoffs, its History.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_a10_the_open_conversation_of_a_project_taken_out_is_still_read() {
    let t = two(vec![]);
    let a = open(&t.svc, A).await;
    join(&t.f, &[(B, &t.b)]);
    for method in ["app.missions_list", "app.handoff_list", "app.history_timeline", "observe.state"] {
        read(&t.svc, method, json!({"zoom": "week", "project_id": A, "mission_id": a})).await.unwrap_or_else(|e| panic!("{method}: {}", e.message));
    }
}

/// AC-A10-4, AC-A10-5: the handoffs of a project are read by a key that may only read, with the project alone; another's never.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_5_a_key_that_only_reads_lists_the_project_s_handoffs() {
    let t = two(vec![]);
    let host = CallContext { scope: Scope::Host, client_id: 0 };
    for (session, cwd) in [(SESSION, &t.a), ("fedcba9876543210", &t.b)] {
        let put = json!({"session": session, "tool": "codex", "cwd": cwd.to_string_lossy(), "objective": "Say hello", "target_agent": "builder"});
        t.svc.extension().call("host.handoff_put", put, host).await.expect("handled").unwrap();
    }
    hold(&t.f, &["read"]);
    let list = read(&t.svc, "app.handoff_list", json!({"project_id": A})).await.unwrap();
    let ids: Vec<&str> = list["handoffs"].as_array().unwrap().iter().filter_map(|h| h["handoff_id"].as_str()).collect();
    assert_eq!((ids, &list["mission_id"]), (vec![format!("ho_host_{SESSION}").as_str()], &Value::Null));
    // One of them, and another project's is not there.
    let one = |session: &str, project: &str| json!({"handoff_id": format!("ho_host_{session}"), "project_id": project});
    let got = read(&t.svc, "app.handoff_get", one(SESSION, A)).await.unwrap();
    assert!(got["mission_id"].is_null() && got["handoff"]["body"].as_str().unwrap().contains("Say hello"), "{got}");
    assert_eq!(read(&t.svc, "app.handoff_get", one("fedcba9876543210", A)).await.unwrap_err().code, code::NOT_FOUND);
    assert_eq!(read(&t.svc, "app.handoff_list", json!({"project_id": "d".repeat(32)})).await.unwrap_err().code, code::NOT_FOUND);
}

/// AC-A10-7: a mission from before this amendment, with no project, is byte for byte as it was after it is listed, opened and read in the
/// app, and after a turn there was refused.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_7_an_old_mission_with_no_project_is_read_and_never_changed() {
    let t = two(vec![]);
    outside_mission(&t, "m-old", None);
    milestone(&t, "m-old", "2026-12-01T10:00:00.000Z");
    // As every mission the daemon has opened before has.
    std::fs::write(dir_of(&t, "m-old").join("events/.lock"), "").unwrap();
    let before = bytes(&dir_of(&t, "m-old"));
    let list = read(&t.svc, "app.missions_list", json!({"project_id": A})).await.unwrap();
    let row = list["missions"].as_array().unwrap().iter().find(|r| r["mission_id"] == "m-old").unwrap().clone();
    assert_eq!(row["project_id"], Value::Null);
    act(&t.svc, "app.mission_open", json!({"mission_id": "m-old", "payload_blake3": row["mission_blake3"]})).await.unwrap();
    for method in ["observe.state", "app.session_context", "app.handoff_list", "app.history_timeline", "session.snapshot"] {
        read(&t.svc, method, json!({"mission_id": "m-old", "zoom": "day"})).await.unwrap_or_else(|e| panic!("{method}: {}", e.message));
    }
    assert_eq!(act(&t.svc, "app.task_submit", turn("m-old", "hello", 'a', 0)).await.unwrap_err().message, OLDER);
    assert_eq!(bytes(&dir_of(&t, "m-old")), before);
    // The app reads the state on the narrator's socket too.
    outside_mission(&t, "m-watched", None);
    milestone(&t, "m-watched", "2026-12-01T10:00:00.000Z");
    std::fs::write(dir_of(&t, "m-watched").join("events/.lock"), "").unwrap();
    let watched = bytes(&dir_of(&t, "m-watched"));
    let narrator = CallContext { scope: Scope::Narrator, client_id: 8 };
    t.svc.extension().call("observe.state", json!({"mission_id": "m-watched"}), narrator).await.expect("handled").unwrap();
    assert_eq!(bytes(&dir_of(&t, "m-watched")), watched);
    // The console opens it to go on: its session begins then, once, as it does after every restart.
    for _ in 0..2 {
        console(&t.svc, "session.context", json!({"mission_id": "m-old"})).await.unwrap();
    }
    let began = kinds(&t, "m-old", "session.started");
    assert_eq!((began.len(), began[0].payload["reason"].as_str()), (1, Some("restart")));
}

/// AC-A10-13, the queue: for each of the five words, a run that waited its turn ends as failed with the reason, in its record too, and
/// fetches and files nothing.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_13_a_queued_research_run_ends_failed_when_its_project_can_no_longer_be_worked_in() {
    for word in WORDS {
        let t = two(vec![]);
        let m = open(&t.svc, A).await;
        let own = topic(&t.a, "How does alpha retry?", "r-q-1");
        // Every place of the queue is taken, until it is let go.
        let go = Arc::new(tokio::sync::Semaphore::new(0));
        for i in 0..t.f.engine.settings.research_limits.concurrent.max(1) {
            let go = go.clone();
            t.svc.research_jobs.submit(&format!("hold-{i}"), "a-test", delphi_core::research::Depth::Quick, move |_| async move {
                let _ = go.acquire().await;
                Ok(crate::research_jobs::Finish::Done(json!({})))
            });
        }
        let r = ask(&t.svc, "app.research_continue", json!({"topic_id": own, "mission": m, "project_id": A})).await.unwrap_or_else(|e| panic!("{word}: {}", e.message));
        assert_eq!(r["state"], "queued");
        let before = missions(&t);
        refuse_with(&t, word);
        go.close();
        research_ended(&t.svc).await;
        let run = r["research_id"].as_str().unwrap();
        let st = t.svc.research_jobs.status(run, crate::research_console::SESSION).unwrap();
        assert_eq!(st["status"], "failed", "{word}: {st}");
        let why = st["error"].as_str().unwrap().to_string();
        assert!(why.contains("project"), "{word}: {why}");
        let topic = t.svc.research.lock().unwrap().clone().unwrap().topic.unwrap();
        let record = topic.read().unwrap();
        let entry = record["runs"].as_array().unwrap().iter().find(|x| x["id"] == run || x["run_id"] == run).unwrap_or_else(|| panic!("{record}")).clone();
        assert!(entry.to_string().contains("failed") && entry.to_string().contains(&why), "{word}: {entry}");
        assert!(kinds(&t, &m, "research.observed").is_empty() && kinds(&t, &m, "learn.staged").is_empty() && kinds(&t, &m, "decision.raised").is_empty(), "{word}");
        assert_eq!(missions(&t), before);
    }
}

fn set_timer(t: &Two, mission: &str, note: &str, every: Option<i64>) -> String {
    let now = (t.f.engine.clock_unix)();
    t.f.engine.timers.set(NewTimer { mission_id: mission.into(), target: "orchestrator".into(), note: note.into(), creator: OPERATOR.into(), ceiling: "L5".into(), in_secs: Some(600), every_secs: every, ..Default::default() }, now).unwrap().id
}

/// AC-A10-13, timers: for each of the five words a due timer in the app's mission starts no task. A project taken out ends it, with the
/// reason; after any other it waits, says why without its note, and fires once, late, when the project is right again.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_13_a_due_timer_of_the_app_s_mission_waits_for_its_project_and_then_fires_once() {
    for word in WORDS {
        let t = two(texts("Checked.", 4));
        let marker = std::fs::read(t.a.join(".delphi-project")).unwrap();
        let m = open(&t.svc, A).await;
        let id = set_timer(&t, &m, "SECRET-NOTE of the timer", Some(60));
        t.f.advance(601);
        refuse_with(&t, word);
        for _ in 0..20 {
            t.svc.timer_tick().await;
        }
        assert!(kinds(&t, &m, "timer.fired").is_empty() && kinds(&t, &m, "task.created").is_empty(), "{word}: a task started");
        let timers = console(&t.svc, "timer.list", json!({})).await.unwrap()["timers"].clone();
        let notices = read(&t.svc, "session.snapshot", json!({"mission_id": m})).await.unwrap()["notices"].clone();
        if word == "unregistered" {
            let failed = kinds(&t, &m, "timer.failed");
            assert_eq!((failed.len(), failed[0].payload["timer_id"].as_str()), (1, Some(id.as_str())));
            assert!(failed[0].payload["reason"].as_str().unwrap().contains("not registered"), "{}", failed[0].payload);
            assert_eq!(timers[0]["state"], "cancelled");
            assert!(!notices.to_string().contains("timer"), "{notices}");
            continue;
        }
        assert!(kinds(&t, &m, "timer.failed").is_empty(), "{word}");
        assert_eq!((timers[0]["state"].as_str(), timers[0]["waits"]["reason"].as_str()), (Some("pending"), Some(word)), "{timers}");
        assert!(timers[0]["waits"]["why"].as_str().unwrap().contains("project"), "{word}: {timers}");
        let said: Vec<&str> = notices.as_array().unwrap().iter().filter_map(Value::as_str).filter(|n| n.contains("timer")).collect();
        assert_eq!(said.len(), 1, "{word}: {notices}");
        assert!(said[0].contains(timers[0]["waits"]["why"].as_str().unwrap()) && !notices.to_string().contains("SECRET-NOTE"), "{word}: {said:?}");
        assert_eq!(kinds(&t, &m, "daemon.notice").len(), 1, "{word}: said once, however often it is looked at");
        assert!(!kinds(&t, &m, "daemon.notice")[0].payload.to_string().contains("SECRET-NOTE"));

        put_right(&t, &marker);
        t.f.advance(120);
        for _ in 0..5 {
            t.svc.timer_tick().await;
        }
        let fired = kinds(&t, &m, "timer.fired");
        assert_eq!((fired.len(), fired[0].payload["late_by_secs"].as_i64()), (1, Some(121)), "{word}");
        let prompt = event(&t.svc, &m, "task.created").await.payload["prompt"].as_str().unwrap().to_string();
        assert!(prompt.contains("late") && !prompt.contains("while Delphi was not running and"), "{word}: {prompt}");
        assert!(console(&t.svc, "timer.list", json!({})).await.unwrap()["timers"][0]["waits"].is_null());
        assert!(!read(&t.svc, "session.snapshot", json!({"mission_id": m})).await.unwrap()["notices"].to_string().contains("timer"));
        idle(&t.svc).await;
    }
}

/// AC-A10-13: a timer that waits is cancelled as any other. One in a mission without the app's mark fires as it always did, whatever the
/// state of its project, and nothing is said of it.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_13_a_waiting_timer_is_cancelled_and_one_set_outside_the_app_fires_as_before() {
    let t = two(texts("Checked.", 8));
    let m = open(&t.svc, A).await;
    outside_mission(&t, "m-console", Some(A));
    for mission in ["m-console", "m1"] {
        t.svc.mission(Some(mission)).await.unwrap();
    }
    let id = set_timer(&t, &m, "look again", None);
    let (console_a, none) = (set_timer(&t, "m-console", "look again", None), set_timer(&t, "m1", "look again", None));
    t.f.advance(601);
    damage(&t.a);
    for _ in 0..3 {
        t.svc.timer_tick().await;
    }
    for (mission, timer) in [("m-console", console_a), ("m1", none)] {
        let fired = kinds(&t, mission, "timer.fired");
        assert_eq!((fired.len(), fired[0].payload["timer_id"].as_str()), (1, Some(timer.as_str())), "{mission}");
    }
    let c = console(&t.svc, "timer.cancel", json!({"id": id})).await.unwrap();
    assert_eq!(c["state"], "cancelled");
    assert!(!t.svc.notices_json().iter().any(|n| n.contains("timer")), "{:?}", t.svc.notices_json());
    idle(&t.svc).await;
}

/// AC-A10-13: a late start of A10-S2's, a turn that waited for its place, is refused with the last two words too.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_13_a_turn_that_waited_is_refused_when_the_registration_or_the_list_is_damaged() {
    for word in ["not_usable", "list_unreadable"] {
        let t = two(vec![]);
        let m = open(&t.svc, A).await;
        let lock = t.svc.turn_lock(&m);
        let held = lock.lock().await;
        let (svc, p) = (t.svc.clone(), turn(&m, "hello", 'a', 0));
        let waiting = tokio::spawn(async move { act(&svc, "app.task_submit", p).await });
        tokio::time::sleep(Duration::from_millis(500)).await;
        refuse_with(&t, word);
        drop(held);
        let e = waiting.await.unwrap().expect_err(word);
        assert_eq!(reason(&e), word, "{}", e.message);
        assert!(kinds(&t, &m, "task.created").is_empty(), "{word}: nothing started");
    }
}

/// §23.2: a project's mission whose log cannot be read is passed over, never changed, and the answer says so.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_13_opening_a_project_says_that_a_mission_was_passed_over() {
    let t = two(vec![]);
    let m = open(&t.svc, A).await;
    let whole = act(&t.svc, "app.project_open", json!({"project_id": A})).await.unwrap();
    assert_eq!((whole["mission_id"].as_str(), &whole["passed_over"]), (Some(m.as_str()), &json!(false)));
    let state = t.svc.missions.lock().unwrap().remove(&m).unwrap();
    drop(state);
    let log = dir_of(&t, &m).join("events/000001.jsonl");
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, "{not an event\n{nor this\n").unwrap();
    let before = bytes(&dir_of(&t, &m));
    let again = act(&t.svc, "app.project_open", json!({"project_id": A})).await.unwrap();
    assert_ne!(again["mission_id"], json!(m));
    assert_eq!(again["passed_over"], true, "{again}");
    assert_eq!(bytes(&dir_of(&t, &m)), before);
}

/// AC-A10-8 as §23.3 reads it: with `research_sharing = "workspace"` a finding made from the app is readable from the other project, labelled
/// with its own; when its project is private it is not.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_8_a_finding_of_the_app_is_shared_with_its_project_s_name_and_never_from_a_private_one() {
    for private in [false, true] {
        let finding = json!({"question": "Why does the quollstore stall?", "conclusion": "The quollstore waits for a lock.", "status": "confirmed", "evidence": [{"pointer": "@project/alpha/src/lib.rs#L1", "shows": "the lock"}], "how_verified": "Read it."});
        let t = two(vec![Step::tool("c1", "record_finding", finding), Step::text("Done."), Step::tool("c2", "kb_search", json!({"query": "why does the quollstore stall"})), Step::text("Done.")]);
        let ws = t.f.engine.ws.dir.clone();
        let config = std::fs::read_to_string(ws.join("config.toml")).unwrap();
        std::fs::write(ws.join("config.toml"), format!("{config}[projects]\nresearch_sharing = \"workspace\"\n")).unwrap();
        let registry = ws.join("local/projects.json");
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&registry).unwrap()).unwrap();
        v["projects"][A]["private"] = json!(private);
        std::fs::write(&registry, v.to_string()).unwrap();
        for id in [A, B] {
            let m = open(&t.svc, id).await;
            act(&t.svc, "app.task_submit", with(with(turn(&m, "why does it stall", 'a', 0), "project_id", id), "target", "investigator")).await.unwrap_or_else(|e| panic!("{}", e.message));
            event(&t.svc, &m, "task.completed").await;
            idle(&t.svc).await;
            crate::kb::Kb::open(&ws.join("local/state.db")).unwrap().refresh(&ws, "t").unwrap();
        }
        let seen = t.f.model.requests().last().unwrap().body["messages"].to_string();
        assert_eq!(seen.contains("waits for a lock"), !private, "private: {private}: {seen}");
        if !private {
            assert!(seen.contains("alpha") && seen.contains(crate::shared_research::SHARED_LABEL), "labelled with its project: {seen}");
        }
    }
}

/// From the reviews of A10-S3: following a Council looks at the project again once it holds the lock, before the choice is recorded.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_a10_following_a_council_looks_at_the_project_again_before_the_choice_is_recorded() {
    let t = two(vec![]);
    let m = open(&t.svc, A).await;
    let state = t.svc.mission(Some(&m)).await.unwrap();
    let hash = super::super::super::tests::write_verdict_in(&state, &[(None, "architect", "write the schema")]).await;
    let held = super::super::super::source_answer::ANSWER.lock().await;
    let (svc, p) = (t.svc.clone(), json!({"council_id": "t_0001", "verdict_blake3": hash, "mission": m}));
    let waiting = tokio::spawn(async move { act(&svc, "app.council_follow", p).await });
    tokio::time::sleep(Duration::from_millis(500)).await;
    damage(&t.a);
    drop(held);
    assert_eq!(reason(&waiting.await.unwrap().expect_err("on hold now")), "on_hold");
    assert!(kinds(&t, &m, "council.followed").is_empty() && kinds(&t, &m, "task.created").is_empty());
}

/// From the reviews of A10-S3: when tasks go on starting while Stop all runs, it says how many are left, never that all were stopped.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_a10_stop_all_says_how_many_tasks_still_run_after_its_last_round() {
    let t = two(vec![]);
    let a = open(&t.svc, A).await;
    run(&t, &a, "t_0001");
    let n = std::sync::atomic::AtomicUsize::new(1);
    let r = t.svc.cancel_all_of(|m| { let k = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst); run(&t, m, &format!("t_{:04}", k + 1)); true }, Some("app:x")).await.unwrap();
    assert!(r["still_running"].as_u64().unwrap() >= 1, "{r}");
    t.svc.running.lock().unwrap().clear();
    run(&t, &a, "t_0001");
    assert!(t.svc.cancel_all_of(|_| true, Some("app:x")).await.unwrap().get("still_running").is_none(), "nothing is left, and nothing is said");
}

/// From the reviews of A10-S3: when the open decisions cannot be read, how many wait is not known; it is never none.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_a10_what_waits_is_not_known_when_the_open_decisions_cannot_be_read() {
    let t = two(vec![]);
    t.svc.raised.break_reads(true);
    let state = read(&t.svc, "observe.state", json!({"mission_id": "m1"})).await.unwrap();
    assert!(state.as_object().unwrap().contains_key("waiting") && state["waiting"].is_null(), "{}", state["waiting"]);
    t.svc.raised.break_reads(false);
    assert_eq!(read(&t.svc, "observe.state", json!({"mission_id": "m1"})).await.unwrap()["waiting"], json!({"projects": {}, "no_project": 0}));
}

/// AC-A10-8, first sentence: a build that finds no project is told what to do in words, with no pointer to copy.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_8_a_build_with_no_project_asks_for_no_pointer() {
    let t = two(vec![]);
    t.f.engine.projects.set(vec![("alpha".into(), t.a.clone()), ("beta".into(), t.b.clone())]);
    let m = t.svc.mission(Some("m1")).await.unwrap();
    let mut h = crate::handoff::HandoffEnvelope::root(&m.id, "t_0101", "builder", "Build it", vec![]);
    h.implements_spec = Some("specs/011-retry.md".into());
    let out = t.f.engine.run_span(&m, "t_0101", h, None, 0).await.unwrap();
    let said = format!("{:?} {}", out.status, out.text);
    assert!(said.contains("This work needs a project. Open Delphi in the project's folder, or name the project in the task.") && !said.contains("@project/"), "{said}");
}
