//! `specs/138b` §21.2 item 5 over every kind of card (slice A10-S3): raised decisions are numbered in each mission, so two missions each
//! have an `rd_001`; each is listed, counted once for its project and answered in its own mission, whichever mission is on the screen.

use super::*;
use crate::service::fetch_request;

/// A research run of `mission` that could not reach `url`: its fetch card.
async fn fetch_card(t: &Two, mission: &str, question: &str, run: &str, url: &str) {
    use crate::research_record as rr;
    let (ws, home) = (t.f.engine.ws.dir.clone(), t.f.engine.ws.home.clone());
    let topic = rr::Topic::begin(&ws, &rr::Begin { question, asked_by: rr::Asker::operator(), project: None, depth: delphi_core::research::Depth::Quick, run_id: run }).unwrap();
    topic.refused(run, url, "not_fetchable").unwrap();
    let m = t.svc.mission(Some(mission)).await.unwrap();
    fetch_request::raise_after_run(&m, &ws, &home, &topic, run, None).await;
}

/// A decision an agent of `mission` raised: its id.
async fn question(t: &Two, mission: &str, title: &str) -> String {
    let m = t.svc.mission(Some(mission)).await.unwrap();
    let raise = crate::decision_raised::parse(&json!({"kind": "question", "title": title, "summary": "CARD-TEXT", "choices": [{"id": "a", "label": "A", "reversible": true}, {"id": "b", "label": "B"}]})).unwrap();
    let (id, payload) = crate::decision_raised::admit(&m.replay().unwrap(), &raise).unwrap();
    let mut ev = EventEnvelope::new(&m.id, "decision.raised", payload);
    ev.agent = Some("architect".into());
    m.append(ev).await.unwrap();
    format!("raised:{id}")
}

/// A `source` card of `mission` for `host`, as a run in cards mode leaves one.
async fn source_card(t: &Two, mission: &str, host: &str) {
    use crate::source_triage as st;
    let m = t.svc.mission(Some(mission)).await.unwrap();
    let offer = st::Offer { host: host.into(), runs: 2, count: Default::default() };
    let raise = crate::decision_raised::parse(&st::card(&offer)).unwrap();
    let (id, mut payload) = crate::decision_raised::admit(&m.replay().unwrap(), &raise).unwrap();
    payload["evidence"] = st::evidence(&offer);
    m.append(EventEnvelope::new(&m.id, "decision.raised", payload)).await.unwrap();
    st::update(&t.f.engine.ws.dir, |state| {
        state.hosts.insert(host.to_string(), st::Seen { card: Some((id.clone(), m.id.clone(), delphi_core::time::now_rfc3339())), ..Default::default() });
        (true, ())
    })
    .unwrap();
}

async fn cards(t: &Two, list: &str) -> Vec<Value> {
    read(&t.svc, "sources.cards", json!({})).await.unwrap()[list].as_array().unwrap().clone()
}

fn of(list: &[Value], mission: &str) -> Value {
    list.iter().find(|c| c["mission_id"] == mission).unwrap_or_else(|| panic!("none of {mission}: {list:?}")).clone()
}

fn answer(c: &Value, extra: Value) -> Value {
    let mut p = json!({"approval_id": c["id"], "mission_id": c["mission_id"], "payload_blake3": c["payload_blake3"]});
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    p
}

fn resolved(t: &Two, mission: &str) -> Vec<Value> {
    delphi_core::log::replay(&dir_of(t, mission)).unwrap().into_iter().filter(|e| e.kind == "decision.resolved").map(|e| json!([e.payload["id"], e.payload["choice_id"]])).collect()
}

async fn state(t: &Two) -> Value {
    read(&t.svc, "observe.state", json!({"mission_id": "m1"})).await.unwrap()
}

/// Two projects each with a fetch card `rd_001`, and a question `rd_001` in the mission shown: all three are listed, and each is answered
/// in its own mission and in no other.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_cards_of_one_id_in_three_missions_are_each_listed_and_answered_in_their_own() {
    let _serial = fetch_request::GRANT_TESTS.lock().await;
    let t = two(vec![]);
    hold(&t.f, &["read", "answer", "control", "private"]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    fetch_card(&t, &a, "Do moorings change the tide?", "r-1", "https://s3-a.example/one").await;
    fetch_card(&t, &b, "Do harbours silt up?", "r-2", "https://s3-b.example/two").await;
    assert_eq!(question(&t, "m1", "Which one?").await, "raised:rd_001");

    let list = cards(&t, "fetch_requests").await;
    let (ca, cb) = (of(&list, &a), of(&list, &b));
    assert_eq!((list.len(), ca["id"].as_str(), cb["id"].as_str()), (2, Some("raised:rd_001"), Some("raised:rd_001")));
    assert_eq!((ca["items"][0]["url"].as_str(), cb["items"][0]["url"].as_str()), (Some("https://s3-a.example/one"), Some("https://s3-b.example/two")));
    let owed = read(&t.svc, "app.owed_list", json!({"mission_id": "m1"})).await.unwrap();
    assert_eq!(owed["items"].as_array().unwrap().iter().filter(|i| i["kind"] == "decision").map(|i| (i["id"].clone(), i["label"].clone())).collect::<Vec<_>>(), [(json!("raised:rd_001"), json!("decision: question"))]);
    assert_eq!(state(&t).await["waiting"], json!({"projects": {A: 1, B: 1}, "no_project": 1}));

    // One card's snapshot under another's mission answers neither.
    let mut crossed = answer(&ca, json!({"decision": "decline"}));
    crossed["mission_id"] = json!(b);
    assert!(act(&t.svc, "app.approval_resolve", crossed).await.is_err());
    crossed = answer(&ca, json!({"decision": "decline"}));
    crossed["mission_id"] = json!("m1");
    assert!(act(&t.svc, "app.approval_resolve", crossed).await.is_err());
    assert!([&a[..], &b[..], "m1"].iter().all(|m| resolved(&t, m).is_empty()));

    act(&t.svc, "app.approval_resolve", answer(&ca, json!({"decision": "decline"}))).await.unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!((resolved(&t, &a), resolved(&t, &b), resolved(&t, "m1")), (vec![json!(["rd_001", "decline"])], vec![], vec![]));
    assert_eq!(cards(&t, "fetch_requests").await.iter().map(|c| c["mission_id"].clone()).collect::<Vec<_>>(), [json!(b)]);

    let got = read(&t.svc, "app.decision_get", json!({"mission_id": "m1", "id": "raised:rd_001"})).await.unwrap();
    act(&t.svc, "app.decision_resolve", json!({"mission_id": "m1", "id": "raised:rd_001", "choice_id": "a", "payload_blake3": got["decision"]["payload_blake3"]})).await.unwrap_or_else(|e| panic!("{}", e.message));
    *fetch_request::LAST_GRANT.lock().unwrap() = None;
    act(&t.svc, "app.approval_resolve", answer(&cb, json!({"decision": "approve", "selected": [0]}))).await.unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!(fetch_request::LAST_GRANT.lock().unwrap().clone().unwrap().urls, ["https://s3-b.example/two"]);
    assert_eq!((resolved(&t, &a).len(), resolved(&t, &b), resolved(&t, "m1")), (1, vec![json!(["rd_001", "approve"])], vec![json!(["rd_001", "a"])]));
    assert_eq!(state(&t).await["waiting"], json!({"projects": {}, "no_project": 0}));
}

/// A daemon from before kept these cards by id alone, so the second project's took the place of the first's: both are listed and answered
/// from the file it left. A card answered in one mission takes nothing from a source card of its id in another, and nor does an answer
/// recorded for one source card.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_cards_an_older_daemon_kept_by_id_are_not_lost_and_take_no_other_card() {
    let mut t = beside(setup(vec![], 5.0, |s| s.triage_mode = crate::source_triage::Mode::Cards));
    join(&t.f, &[(A, &t.a), (B, &t.b)]);
    hold(&t.f, &["read", "answer", "control", "private"]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    fetch_card(&t, &a, "Do moorings change the tide?", "r-1", "https://s3-a.example/one").await;
    fetch_card(&t, &b, "Do harbours silt up?", "r-2", "https://s3-b.example/two").await;
    let file = t.f.engine.ws.dir.join("research/fetch-requests.json");
    let topic = |url: &str, list: &[Value]| list.iter().find(|c| c["items"][0]["url"] == url).map(|c| c["topic_id"].clone()).unwrap_or_default();
    let list = cards(&t, "fetch_requests").await;
    let old = json!({"cards": {"rd_001": {"mission": b, "topic_id": topic("https://s3-b.example/two", &list), "raised_at": crate::host_rpc::now_ms() / 1000 - 60, "answered": null}}});
    std::fs::write(&file, old.to_string()).unwrap();
    t.svc = EngineService::new(t.f.engine.clone(), "m1");

    let list = cards(&t, "fetch_requests").await;
    assert_eq!(list.len(), 2, "{list:?}");
    for m in [&a, &b] {
        act(&t.svc, "app.approval_resolve", answer(&of(&list, m), json!({"decision": "decline"}))).await.unwrap_or_else(|e| panic!("{m}: {}", e.message));
        assert_eq!(resolved(&t, m), [json!(["rd_001", "decline"])]);
        assert_eq!(act(&t.svc, "app.approval_resolve", answer(&of(&list, m), json!({"decision": "decline"}))).await.unwrap_err().code, code::NOT_FOUND, "a card is answered once");
    }

    for (m, host) in [("m-one", "one.example"), ("m-two", "two.example")] {
        outside_mission(&t, m, None);
        source_card(&t, m, host).await;
    }
    let list = cards(&t, "cards").await;
    assert_eq!((list.len(), of(&list, "m-one")["id"].as_str(), of(&list, "m-two")["id"].as_str()), (2, Some("raised:rd_001"), Some("raised:rd_001")));
    act(&t.svc, "app.approval_resolve", answer(&of(&list, "m-one"), json!({"decision": "trust", "kind": "journal"}))).await.unwrap_or_else(|e| panic!("{}", e.message));
    act(&t.svc, "app.approval_resolve", answer(&of(&list, "m-two"), json!({"decision": "reject"}))).await.unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!((resolved(&t, "m-one"), resolved(&t, "m-two")), (vec![json!(["rd_001", "trust"])], vec![json!(["rd_001", "reject"])]));
}

/// Every pending card is counted once, whatever its kind and whichever mission is shown; a decision raised in another mission is listed
/// with its project and answered there. What is counted is what is listed.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_every_kind_of_card_is_counted_once_and_listed_with_its_project() {
    let _serial = fetch_request::GRANT_TESTS.lock().await;
    let t = beside(setup(vec![], 5.0, |s| s.triage_mode = crate::source_triage::Mode::Cards));
    join(&t.f, &[(A, &t.a), (B, &t.b)]);
    hold(&t.f, &["read", "answer", "control", "private"]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    raise(&t, &a, "t_0001").await;
    fetch_card(&t, &a, "Do moorings change the tide?", "r-1", "https://s3-a.example/one").await;
    source_card(&t, &b, "pub.example").await;
    let there = question(&t, &b, "Which harbour?").await;
    question(&t, "m1", "Which one?").await;
    question(&t, "m1", "And then?").await;

    let total = |w: &Value| w["no_project"].as_u64().unwrap() + w["projects"].as_object().unwrap().values().map(|n| n.as_u64().unwrap()).sum::<u64>();
    let listed = |owed: &Value, s: &Value, approvals: &Value| {
        let decisions = |k: &str| owed[k].as_array().unwrap().iter().filter(|i| i["kind"] == "decision" && i["label"] != "decision: source" && i["label"] != "decision: fetch_request").count();
        (decisions("items") + decisions("elsewhere") + s["cards"].as_array().unwrap().len() + s["fetch_requests"].as_array().unwrap().len() + approvals.as_array().unwrap().len()) as u64
    };
    let read_all = || async {
        let owed = read(&t.svc, "app.owed_list", json!({"mission_id": "m1"})).await.unwrap();
        let (s, l) = (read(&t.svc, "sources.cards", json!({})).await.unwrap(), read(&t.svc, "approval.list", json!({})).await.unwrap());
        let w = state(&t).await["waiting"].clone();
        assert_eq!(total(&w), listed(&owed, &s, &l), "what is counted is what is listed: {w} against {owed} {s}");
        (w, owed)
    };
    let (w, owed) = read_all().await;
    assert_eq!(w, json!({"projects": {A: 2, B: 2}, "no_project": 2}));
    assert!(!w.to_string().contains("CARD-TEXT"));
    let far = owed["elsewhere"].as_array().unwrap();
    assert_eq!(far.len(), 1, "a source card is listed as one, not twice: {owed}");
    assert_eq!((far[0]["kind"].as_str(), far[0]["id"].as_str(), far[0]["mission_id"].as_str(), plain(&far[0]["project"])["name"].as_str()), (Some("decision"), Some(there.as_str()), Some(b.as_str()), Some("beta")));
    assert!(!owed.to_string().contains("CARD-TEXT") && !owed.to_string().contains("Which harbour"), "the list carries no text of a decision");
    assert!(!owed["items"].to_string().contains(&b), "an older window reads `items` as the shown mission's: {owed}");

    // Snoozed, it leaves the count and the list together; it is answered in its own mission.
    let got = read(&t.svc, "app.decision_get", json!({"mission_id": b, "id": there})).await.unwrap();
    let hash = got["decision"]["payload_blake3"].clone();
    act(&t.svc, "app.decision_snooze", json!({"mission_id": b, "id": there, "hash": hash, "until": "tomorrow"})).await.unwrap_or_else(|e| panic!("{}", e.message));
    let (w, owed) = read_all().await;
    assert_eq!((w, owed["snoozed"].as_u64()), (json!({"projects": {A: 2, B: 1}, "no_project": 2}), Some(1)));
    act(&t.svc, "app.decision_resolve", json!({"mission_id": b, "id": there, "choice_id": "a", "payload_blake3": hash})).await.unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!((resolved(&t, &b), resolved(&t, "m1")), (vec![json!([there.strip_prefix("raised:"), "a"])], vec![]));
    // A daemon that has just started counts them too, though it has opened none of their missions.
    let svc = EngineService::new(t.f.engine.clone(), "m-fresh");
    let w = read(&svc, "observe.state", json!({})).await.unwrap()["waiting"].clone();
    assert_eq!(w, json!({"projects": {A: 2, B: 1}, "no_project": 2}));
}

/// Not a check: what one `observe.state` costs in a workspace of 200 missions, each with a log of 500 events, when 10 of them have a
/// question open and when all have. `cargo test -p delphi-engine measure_observe_state -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn measure_observe_state_with_200_missions() {
    let t = two(vec![]);
    let write = |n: usize, events: Vec<EventEnvelope>| {
        delphi_core::log::EventLog::open(&dir_of(&t, &format!("m-many-{n:03}")), delphi_core::log::LogOptions::default()).unwrap().append_batch(events).unwrap();
    };
    for n in 0..200 {
        let id = format!("m-many-{n:03}");
        outside_mission(&t, &id, Some(if n % 2 == 0 { A } else { B }));
        write(n, (0..500).map(|i| EventEnvelope::new(&id, "task.note", json!({"n": i, "text": "word ".repeat(140)}))).collect());
    }
    let raise = crate::decision_raised::parse(&json!({"kind": "question", "title": "q", "summary": "s", "choices": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]})).unwrap();
    for (words, ask) in [("10 questions open", (0..200).step_by(20).collect::<Vec<_>>()), ("200 questions open", (0..200).filter(|n| n % 20 != 0).collect())] {
        for n in ask {
            write(n, vec![EventEnvelope::new(&format!("m-many-{n:03}"), "decision.raised", crate::decision_raised::admit(&[], &raise).unwrap().1)]);
        }
        let mut ms = Vec::new();
        for _ in 0..101 {
            let at = Instant::now();
            state(&t).await;
            ms.push(at.elapsed().as_secs_f64() * 1000.0);
        }
        let first = ms.remove(0);
        ms.sort_by(f64::total_cmp);
        println!("200 missions, {words}: first read {first:.1} ms, then median {:.2} ms, p95 {:.2} ms; {}", ms[50], ms[95], state(&t).await["waiting"]);
    }
    let at = Instant::now();
    for (_, d) in delphi_core::sessions::dirs(&t.f.engine.ws.dir) {
        std::hint::black_box(delphi_core::log::replay(&d).unwrap());
    }
    println!("reading every log instead: {:.0} ms", at.elapsed().as_secs_f64() * 1000.0);
}

/// A real task of each of two projects, both waiting on a model: Stop all for one ends that one, which writes nothing more, and the other
/// project's runs on until its own is stopped.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_stop_all_ends_a_real_task_of_one_project_and_leaves_the_other_s_running() {
    let t = two(vec![Step::Hang, Step::Hang]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    for (m, id, n) in [(&a, A, 'a'), (&b, B, 'b')] {
        act(&t.svc, "app.task_submit", with(turn(m, "Which files are here?", n, 0), "project_id", id)).await.unwrap_or_else(|e| panic!("{}", e.message));
        event(&t.svc, m, "budget.reserve").await;
    }
    let ends = |m: &str| delphi_core::log::replay(&dir_of(&t, m)).unwrap().iter().filter(|e| ["task.cancelled", "task.completed", "task.failed"].contains(&e.kind.as_str())).map(|e| e.kind.clone()).collect::<Vec<_>>();
    let shown = read(&t.svc, "observe.state", json!({"mission_id": a})).await.unwrap();
    assert_eq!(shown["stop_all"]["tasks"], 1);
    let r = act(&t.svc, "app.task_cancel", json!({"all": true, "project_id": A})).await.unwrap();
    assert_eq!(r["cancelled"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!((ends(&a), ends(&b)), (vec!["task.cancelled".to_string()], vec![]));
    assert_eq!(running(&t).len(), 1);
    assert!(t.svc.aborts.lock().unwrap().iter().all(|((m, _), h)| *m == b && !h.is_finished()), "the other project's task goes on");
    act(&t.svc, "app.task_cancel", json!({"all": true, "project_id": B})).await.unwrap();
    assert_eq!((ends(&a).len(), ends(&b), running(&t)), (1, vec!["task.cancelled".to_string()], vec![]));
}

/// A task that starts while Stop all is stopping the ones it found is stopped too, and one whose stop came before its handle was kept.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_stop_all_stops_a_task_that_started_while_it_ran() {
    let t = two(vec![]);
    let a = open(&t.svc, A).await;
    run(&t, &a, "t_0001");
    let gate = t.svc.open_gate.lock().await;
    let svc = t.svc.clone();
    let stop = tokio::spawn(async move { act(&svc, "app.task_cancel", json!({"all": true, "project_id": A})).await });
    idle(&t.svc).await;
    run(&t, &a, "t_0002");
    drop(gate);
    let r = stop.await.unwrap().unwrap();
    assert_eq!((r["cancelled"].clone(), running(&t)), (json!(["t_0001", "t_0002"]), vec![]));

    let late = tokio::spawn(std::future::pending::<()>());
    t.svc.keep_abort((a.clone(), "t_0003".into()), late.abort_handle());
    assert!(tokio::time::timeout(LIVENESS, late).await.expect("ended").unwrap_err().is_cancelled(), "no longer listed as running, so it is ended");
    assert!(t.svc.aborts.lock().unwrap().is_empty());
}

/// Between two steps of a followed Council nothing of it runs; Stop all for its project still ends it, and no other project's.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_stop_all_ends_a_followed_council_between_its_steps() {
    let t = two(vec![Step::text("Done.")]);
    let (a, b) = (open(&t.svc, A).await, open(&t.svc, B).await);
    let step = crate::council_next::steps_from_json(&json!([{"role": "orchestrator", "objective": "Say what is next.", "option": null}]));
    assert_eq!(step.len(), 1);
    let gate = t.svc.chain_gate.lock().await;
    for m in [&a, &b] {
        let m = t.svc.mission(Some(m)).await.unwrap();
        t.svc.spawn_chain(&m, step.clone(), 1, "councils/001.md".into(), None, true);
    }
    assert_eq!(t.svc.chains.lock().unwrap().len(), 2);
    let r = act(&t.svc, "app.task_cancel", json!({"all": true, "project_id": A})).await.unwrap();
    assert_eq!(r["cancelled"], json!([]), "nothing of it was running");
    drop(gate);
    event(&t.svc, &b, "task.created").await;
    let until = Instant::now() + LIVENESS;
    while !t.svc.chains.lock().unwrap().is_empty() {
        assert!(Instant::now() < until, "both chains end");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!delphi_core::log::replay(&dir_of(&t, &a)).unwrap().iter().any(|e| e.kind == "task.created"), "the next step did not start");
}

/// A mission whose log cannot be written does not keep the others running: every task is stopped, and then the failure is said.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_stop_all_stops_every_task_when_one_log_cannot_be_written() {
    let t = two(vec![]);
    for m in ["m-a-1", "m-a-2", "m-a-3"] {
        outside_mission(&t, m, Some(A));
        t.svc.mission(Some(m)).await.unwrap();
        run(&t, m, "t_0001");
    }
    raise(&t, "m-a-1", "t_0001").await;
    use std::io::Write;
    std::fs::OpenOptions::new().append(true).open(dir_of(&t, "m-a-1").join("events/000001.jsonl")).unwrap().write_all(b"{not an event\n").unwrap();
    let e = act(&t.svc, "app.task_cancel", json!({"all": true, "project_id": A})).await.unwrap_err();
    assert!(e.message.contains("Stopped 3 tasks") && e.message.contains("t_0001 of m-a-1"), "{}", e.message);
    assert!(running(&t).is_empty() && t.f.engine.broker.pending().is_empty());
    for m in ["m-a-2", "m-a-3"] {
        event(&t.svc, m, "task.cancelled").await;
    }
}

/// A mission whose project cannot be read is no project's: its card says so, and Stop all says how many tasks it cannot place.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138b_ac_a10_6_a_mission_whose_project_cannot_be_read_is_said() {
    let t = two(vec![]);
    let a = open(&t.svc, A).await;
    outside_mission(&t, "m-damaged", Some("not a project"));
    outside_mission(&t, "m-none", None);
    for m in [&a[..], "m-damaged", "m-none"] {
        run(&t, m, "t_0001");
        raise(&t, m, "t_0001").await;
    }
    let shown = read(&t.svc, "observe.state", json!({"mission_id": a})).await.unwrap();
    assert_eq!(plain(&shown["stop_all"]), json!({"project_id": A, "tasks": 1, "unplaced": 1}));
    let list = read(&t.svc, "approval.list", json!({})).await.unwrap();
    let list = list.as_array().unwrap();
    assert_eq!(["m-damaged", "m-none"].map(|m| of(list, m)["project_unread"].clone()), [json!(true), Value::Null]);
    let state = read(&t.svc, "observe.state", json!({"mission_id": "m-damaged"})).await.unwrap();
    assert!(state["stop_all"].is_null());
}
