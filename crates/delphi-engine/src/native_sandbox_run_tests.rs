//! `specs/137` S3 through the engine: which seats ask for the carrier's own sandbox, what their receipts say, and when a denial check
//! makes it `on` (AC-15, AC-16 with a stand-in carrier).

use crate::engine::Status;
use crate::testkit::{events_of, setup_with_exec, Fx};
use serde_json::Value;
use std::path::Path;

/// A stand-in claude for both launches: the denial check (its prompt carries `<<<command>>>`) is answered as `how` says
/// (`native_sandbox::tests::sandbox_cli`); a seat prints one line of text and finishes. Every launch's arguments go to `args.log`.
fn stand_in(dir: &Path, how: &str) -> String {
    let probe = std::fs::read_to_string(crate::native_sandbox::tests::sandbox_cli(dir, how)).unwrap();
    let probe_body = probe.split("read first\n").nth(1).unwrap().to_string();
    let log = dir.join("args.log");
    let body = format!(
        r#"printf '%s\n@@END@@\n' "$*" >> '{log}'
case "$first" in *'<<<'*)
{probe_body}
exit 0;; esac
echo '{{"type":"system","subtype":"init","session_id":"s1","model":"claude-sonnet-4-5"}}'
echo '{{"type":"assistant","message":{{"content":[{{"type":"text","text":"Plan: do X."}}],"usage":{{"input_tokens":10,"output_tokens":20}}}}}}'
echo '{{"type":"result","subtype":"success","result":"All done.","stop_reason":"end_turn","total_cost_usd":0,"usage":{{"input_tokens":10,"output_tokens":40}}}}'"#,
        log = log.display()
    );
    crate::harness::tests::fake_cli(dir, &body)
}

fn fixture(how: &str, check: bool, profile: &str) -> (Fx, tempfile::TempDir) {
    let scripts = tempfile::tempdir().unwrap();
    let prog = stand_in(scripts.path(), how);
    let f = setup_with_exec(vec![], 5.0, |s| { s.harness_program = prog; s.native_sandbox_check = check; }, |c| c.sandbox = crate::exec::SandboxMode::Off);
    crate::testkit::ratify_spec(&f);
    let text = crate::testkit::CONFIG
        .replace("[access]", "[[endpoints]]\nid = \"claude-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n[access]")
        .replace("order = { claude = [\"direct\", \"backup\"] }", "order = { claude = [\"claude-sub\"] }")
        .replace("allowed_endpoints = [\"direct\", \"backup\"]", "allowed_endpoints = [\"claude-sub\"]");
    f.engine.cfg.set(delphi_adapter::config::Config::parse(&format!("{text}\n{profile}")).unwrap());
    (f, scripts)
}

/// The last seat's `native_sandbox` as its start event and its receipt say, which must agree.
fn sandbox_of(f: &Fx) -> Value {
    let started = events_of(f, "harness.started").last().unwrap().payload["native_sandbox"].clone();
    let receipt = events_of(f, crate::seat::RECEIPT_KIND).last().unwrap().payload["native_sandbox"].clone();
    assert_eq!(started, receipt, "the start event and the receipt agree");
    started
}

fn seat_args(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("args.log")).unwrap_or_default().split("\n@@END@@\n").filter(|l| !l.is_empty() && !l.contains("--tools Bash")).map(String::from).collect()
}

/// AC-15: under the default, the interactive session's own seat keeps today's launch; every other entry point asks for the sandbox.
#[tokio::test]
async fn under_unattended_only_the_interactive_seat_runs_without_the_carrier_sandbox() {
    let (f, s) = fixture("honour", false, "");
    let out = f.engine.run_task_attended(&f.m, f.m.next_task_id(), "architect", "Plan the change").await.unwrap();
    assert_eq!(out.status, Status::Done, "{}", out.text);
    let sb = sandbox_of(&f);
    assert_eq!((sb["state"].as_str(), sb["setting"].as_str(), sb["attended"].as_bool()), (Some("off"), Some("unattended"), Some(true)));
    assert!(!seat_args(s.path())[0].contains("\"sandbox\""), "the interactive seat's launch is unchanged");
    assert!(f.engine.attended_tasks.lock().unwrap().is_empty(), "the mark does not outlive the task");

    // A headless or chained task, a timer's wake and a host's task: each an unattended seat.
    f.engine.run_task(&f.m, "architect", "Plan the change").await.unwrap();
    assert_eq!((sandbox_of(&f)["state"].as_str(), sandbox_of(&f)["attended"].as_bool()), (Some("requested"), Some(false)));
    f.engine.run_task_woken(&f.m, f.m.next_task_id(), "architect", "Plan the change", delphi_core::provenance::Tier::L5).await.unwrap();
    assert_eq!(sandbox_of(&f)["state"].as_str(), Some("requested"), "a timer's wake");
    f.engine.run_task_for_host(&f.m, "t-host".into(), "orchestrator", "How do retries work?").await.unwrap();
    assert_eq!(sandbox_of(&f)["state"].as_str(), Some("requested"), "a host's task");
    let args = seat_args(s.path());
    assert_eq!(args.len(), 4, "{args:?}");
    assert!(args[1..].iter().all(|a| a.contains("\"enabled\":true") && a.contains("\"failIfUnavailable\":true") && a.contains("\"autoAllowBashIfSandboxed\":false")), "{args:?}");
    assert!(events_of(&f, "native_sandbox.check").is_empty(), "no check when it is not switched on");
}

/// AC-15: `always` sandboxes the interactive seat too; `never` sandboxes nothing.
#[tokio::test]
async fn always_and_never_do_as_named() {
    let (f, _s) = fixture("honour", false, "[harness.claude]\nnative_sandbox = \"always\"\n");
    f.engine.run_task_attended(&f.m, f.m.next_task_id(), "architect", "Plan the change").await.unwrap();
    assert_eq!((sandbox_of(&f)["state"].as_str(), sandbox_of(&f)["attended"].as_bool()), (Some("requested"), Some(true)));
    let (g, s) = fixture("honour", false, "[harness.claude]\nnative_sandbox = \"never\"\n");
    g.engine.run_task(&g.m, "architect", "Plan the change").await.unwrap();
    assert_eq!((sandbox_of(&g)["state"].as_str(), sandbox_of(&g)["setting"].as_str()), (Some("off"), Some("never")));
    assert!(!seat_args(s.path())[0].contains("\"sandbox\""));
}

/// AC-15, AC-16 (stand-in): `on` only after the denial check passed, once per daemon and configuration; a carrier that does not hold
/// stays `requested`, and its seat still runs (§4.3 item 4).
#[tokio::test]
async fn the_receipt_says_on_only_after_the_denial_check_passed() {
    let (f, s) = fixture("honour", true, "");
    for _ in 0..2 {
        let out = f.engine.run_task(&f.m, "architect", "Plan the change").await.unwrap();
        assert_eq!(out.status, Status::Done, "{}", out.text);
        assert_eq!(sandbox_of(&f)["state"].as_str(), Some("on"));
    }
    let checks = events_of(&f, "native_sandbox.check");
    assert_eq!((checks.len(), checks[0].payload["passed"].as_bool()), (1, Some(true)), "one check, kept for the next seat");
    assert!(std::fs::read_to_string(s.path().join("args.log")).unwrap().split("\n@@END@@\n").filter(|l| l.contains("--tools Bash")).all(|l| l.contains("\"enabled\":true")), "the check runs with the seat's own sandbox settings");
    assert!(std::fs::read_dir(f.engine.ws.home.join("run")).map(|d| d.flatten().all(|e| !e.file_name().to_string_lossy().starts_with("sandbox-canary"))).unwrap_or(true), "the canary is removed");

    for how in ["leak", "idle"] {
        let (g, _s) = fixture(how, true, "");
        let out = g.engine.run_task(&g.m, "architect", "Plan the change").await.unwrap();
        assert_eq!(out.status, Status::Done, "{how}: the seat still runs: {}", out.text);
        assert_eq!(sandbox_of(&g)["state"].as_str(), Some("requested"), "{how}");
        let c = events_of(&g, "native_sandbox.check");
        assert_eq!(c[0].payload["passed"].as_bool(), Some(false), "{how}");
        assert!(!c[0].payload["reason"].as_str().unwrap_or("").is_empty(), "{how}: the reason is recorded");
    }
    // The interactive seat is not checked and not sandboxed.
    let (h, _s) = fixture("honour", true, "");
    h.engine.run_task_attended(&h.m, h.m.next_task_id(), "architect", "Plan the change").await.unwrap();
    assert_eq!((sandbox_of(&h)["state"].as_str(), events_of(&h, "native_sandbox.check").len()), (Some("off"), 0));
}

/// `specs/138a` red-team P1 item 1: a Claude seat's native `Read`, `LS`, `Grep` or `Glob` of the Delphi home's `app/` or `run/` is refused at
/// the gate, before any card: whatever the spelling, nothing reaches the operator, and the seat is told no. (agy's `read_file` goes through
/// the same gate, by `agy_builder_decide`.)
#[tokio::test]
async fn spec_138a_a_seats_native_read_of_the_app_key_or_the_run_directory_is_refused_before_any_card() {
    let scripts = tempfile::tempdir().unwrap();
    let answers = scripts.path().join("answers");
    // The stand-in reads the Delphi home's path from a file the test writes once the fixture exists.
    let asks = |h: &str| [("Read", "file_path", format!("{h}/app/key.json")), ("Read", "file_path", format!("{h}/workspaces/../app/key.json")), ("LS", "path", format!("{h}/run")), ("Grep", "path", format!("{h}/app")), ("Glob", "pattern", format!("{h}/a*/key.json"))];
    let mut body = String::from("echo '{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s1\",\"model\":\"claude-sonnet-4-5\"}'\n");
    for (i, (tool, key, path)) in asks("$DH").iter().enumerate() {
        body.push_str(&format!("printf '%s\\n' \"{{\\\"type\\\":\\\"control_request\\\",\\\"request_id\\\":\\\"r{i}\\\",\\\"request\\\":{{\\\"subtype\\\":\\\"can_use_tool\\\",\\\"tool_name\\\":\\\"{tool}\\\",\\\"input\\\":{{\\\"{key}\\\":\\\"{path}\\\"}},\\\"tool_use_id\\\":\\\"tu{i}\\\"}}}}\"\nread answer\nprintf '%s\\n' \"$answer\" >> '{}'\n", answers.display()));
    }
    body.push_str("echo '{\"type\":\"result\",\"subtype\":\"success\",\"result\":\"done\",\"stop_reason\":\"end_turn\",\"total_cost_usd\":0,\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}'");
    let prog = crate::harness::tests::fake_cli(scripts.path(), &format!("DH=$(cat '{}')\n{body}", scripts.path().join("home").display()));
    let f = setup_with_exec(vec![], 5.0, |s| s.harness_program = prog, |c| c.sandbox = crate::exec::SandboxMode::Off);
    crate::testkit::ratify_spec(&f);
    let text = crate::testkit::CONFIG
        .replace("[access]", "[[endpoints]]\nid = \"claude-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n[access]")
        .replace("order = { claude = [\"direct\", \"backup\"] }", "order = { claude = [\"claude-sub\"] }")
        .replace("allowed_endpoints = [\"direct\", \"backup\"]", "allowed_endpoints = [\"claude-sub\"]");
    f.engine.cfg.set(delphi_adapter::config::Config::parse(&text).unwrap());
    let home = f.engine.ws.home.clone();
    std::fs::create_dir_all(home.join("app")).unwrap();
    std::fs::write(home.join("app/key.json"), "{\"seed\":\"f00d138a\"}").unwrap();
    std::fs::write(scripts.path().join("home"), home.display().to_string()).unwrap();
    let out = tokio::time::timeout(std::time::Duration::from_secs(60), f.engine.run_task(&f.m, "architect", "Look around")).await.expect("no read waited on a card").unwrap();
    assert_eq!(out.status, Status::Done, "{}", out.text);
    let said = std::fs::read_to_string(&answers).unwrap_or_default();
    assert_eq!(said.lines().count(), 5, "every request was answered: {said}");
    assert!(said.lines().all(|l| l.contains("\"behavior\":\"deny\"") && l.contains("never read by a seat")), "{said}");
    assert!(events_of(&f, "approval.requested").is_empty() && f.engine.broker.pending().is_empty(), "refused before any card");
    assert_eq!(events_of(&f, "harness.read_refused").len(), 5);
}
