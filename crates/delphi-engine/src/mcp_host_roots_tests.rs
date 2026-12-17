//! `specs/062` §3.3.2 (S13a part 2): the host's roots, end to end through the concurrent server. A scripted client sits on the other
//! side of the channel and the output buffer, so every request Delphi sends and every reply it gives is seen.

use super::*;
use crate::mcp_serve::tests::{start_with, Sink};
use std::sync::mpsc::Sender;
use std::time::Instant;

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

struct Rig {
    _t: tempfile::TempDir,
    ws: PathBuf,
    base: PathBuf,
    tx: Sender<Vec<u8>>,
    sink: Sink,
    th: Option<std::thread::JoinHandle<i32>>,
}

fn line(v: Value) -> Vec<u8> {
    format!("{v}\n").into_bytes()
}

fn register(ws: &Path, projects: &[(&str, &Path)]) {
    let map: serde_json::Map<String, Value> = projects.iter().map(|(id, r)| ((*id).into(), json!({"project_id": id, "root": r, "display_name": id}))).collect();
    std::fs::write(ws.join("local/projects.json"), json!({"schema": 1, "projects": map}).to_string()).unwrap();
}

/// A workspace with projects A (a spec about 001-as) and B, an unregistered folder `plain` and a plugin folder, launched from `launch`.
fn rig(launch: &str, roots_cap: bool, wait_ms: u64) -> Rig {
    let t = tempfile::tempdir().unwrap();
    let ws = crate::workspace::tests::make_workspace(t.path()).dir;
    let base = std::fs::canonicalize(t.path()).unwrap();
    for d in ["a/specs", "b/specs", "plain", "plugin"] {
        std::fs::create_dir_all(base.join(d)).unwrap();
    }
    std::fs::write(base.join("a/specs/001-a.md"), "---\nid: spec-001\nstatus: approved\n---\n# A\nthe 001-a procedure\n").unwrap();
    std::fs::write(base.join("b/specs/001-b.md"), "---\nid: spec-001\nstatus: approved\n---\n# B\nthe 001-b procedure\n").unwrap();
    register(&ws, &[(A, &base.join("a")), (B, &base.join("b"))]);
    let r = Rig { ws, base, _t: t, tx: mpsc_dummy(), sink: Sink::default(), th: None };
    r.boot(launch, roots_cap, wait_ms)
}

fn mpsc_dummy() -> Sender<Vec<u8>> {
    std::sync::mpsc::channel().0
}

impl Rig {
    fn boot(mut self, launch: &str, roots_cap: bool, wait_ms: u64) -> Rig {
        let launch = self.base.join(launch);
        let d = crate::mcp_detect::detect(&self.ws, &launch, None, None);
        let server = Server::new(&self.ws).with_roots_wait(Duration::from_millis(wait_ms)).with_detected(&self.ws, &launch, &d);
        let (tx, sink, th) = start_with(Arc::new(server));
        (self.tx, self.sink, self.th) = (tx, sink, Some(th));
        let caps = if roots_cap { json!({"roots": {"listChanged": true}}) } else { json!({}) };
        self.send(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": caps, "clientInfo": {"name": "t", "version": "1"}}}));
        self.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        self.wait_reply(1);
        self
    }

    fn send(&self, v: Value) {
        self.tx.send(line(v)).unwrap();
    }

    fn lines(&self) -> Vec<Value> {
        self.sink.lines()
    }

    fn reply(&self, id: i64) -> Option<Value> {
        self.lines().into_iter().find(|l| l["id"] == json!(id) && l.get("method").is_none())
    }

    fn wait_reply(&self, id: i64) -> Value {
        let t = Instant::now();
        loop {
            if let Some(r) = self.reply(id) {
                return r;
            }
            assert!(t.elapsed() < Duration::from_secs(10), "no reply to {id}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The nth `roots/list` request Delphi has sent (1-based), waited for.
    fn roots_request(&self, n: usize) -> Value {
        let t = Instant::now();
        loop {
            let all: Vec<Value> = self.lines().into_iter().filter(|l| l["method"] == "roots/list").collect();
            if let Some(r) = all.get(n - 1) {
                return r.clone();
            }
            assert!(t.elapsed() < Duration::from_secs(10), "no roots/list #{n}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn roots_requests(&self) -> usize {
        self.lines().iter().filter(|l| l["method"] == "roots/list").count()
    }

    fn answer(&self, n: usize, roots: Value) {
        let id = self.roots_request(n)["id"].clone();
        self.send(json!({"jsonrpc": "2.0", "id": id, "result": {"roots": roots}}));
    }

    fn uri(&self, rel: &str) -> Value {
        json!({"uri": format!("file://{}", self.base.join(rel).display()), "name": "root"})
    }

    /// `session_brief` as call `id`, waited for: its text.
    fn brief(&self, id: i64) -> String {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
        self.wait_reply(id)["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
    }

    fn all_output(&self) -> String {
        self.lines().iter().map(Value::to_string).collect()
    }
}

#[test]
fn the_wait_is_two_seconds() {
    assert_eq!(mcp_roots::WAIT, Duration::from_secs(2));
}

#[test]
fn a_launch_inside_a_project_wins_and_roots_are_never_asked() {
    let r = rig("a", true, 400);
    let brief = r.brief(10);
    assert!(brief.contains("001-a") && brief.contains("project source: launch-folder"), "{brief}");
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    let brief = r.brief(11);
    assert!(brief.contains("001-a"), "{brief}");
    assert_eq!(r.roots_requests(), 0, "R-1: a launch that gives a project sends no roots/list, not even for a change");
}

#[test]
fn a_root_in_a_project_serves_a_launch_in_a_plugin_folder() {
    let r = rig("plugin", true, 2_000);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("plain"), r.uri("a/specs")]));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(brief.contains("001-a"), "{brief}");
    assert!(brief.contains("project source: roots (shadowed: launch-folder unregistered)"), "{brief}");
    assert_eq!(r.roots_requests(), 1);
}

#[test]
fn a_launch_that_stops_resolving_without_a_notification_consults_the_roots() {
    let r = rig("a", true, 2_000);
    assert!(r.brief(10).contains("001-a"));
    register(&r.ws, &[(B, &r.base.join("b"))]);
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("b")]));
    let brief = r.wait_reply(11)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(brief.contains("001-b") && !brief.contains("001-a"), "the previous project's data is never reused: {brief}");
}

#[test]
fn hostile_roots_fall_back_to_the_home_layer() {
    let many: Vec<Value> = (0..300).map(|i| json!({"uri": format!("file:///r{i}")})).collect();
    let hostile: Vec<Value> = vec![
        json!([{"uri": "http://example.invalid/a"}]),
        json!([{"uri": "relative/a"}]),
        json!([{"uri": "file:///x/../etc"}]),
        json!([{"uri": format!("file:///{}", "a".repeat(5000))}]),
        json!(many),
        json!("not a list"),
    ];
    for (i, roots) in hostile.into_iter().enumerate() {
        let r = rig("plain", true, 2_000);
        r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
        r.answer(1, roots);
        let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
        assert!(brief.contains("project source: home") && !brief.contains("001-a"), "case {i}: {brief}");
    }
}

#[cfg(unix)]
#[test]
fn a_symlink_out_of_a_project_is_not_a_root_in_it() {
    let r = rig("plain", true, 2_000);
    let link = r.base.join("a/specs/link");
    std::os::unix::fs::symlink(r.base.join("plain"), &link).unwrap();
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("a/specs/link")]));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(!brief.contains("001-a"), "{brief}");
}

#[test]
fn a_client_without_roots_is_untouched() {
    let r = rig("plain", false, 300);
    r.send(json!({"jsonrpc": "2.0", "id": 5, "method": "tools/list"}));
    assert!(r.wait_reply(5)["result"]["tools"].is_array());
    let brief = r.brief(10);
    assert!(brief.contains("project source: home (shadowed: launch-folder unregistered)"), "{brief}");
    assert_eq!(r.roots_requests(), 0);
}

#[test]
fn an_error_client_and_a_silent_client_leave_initialize_and_tools_list_alone() {
    // An error reply: the call is home at once.
    let r = rig("plain", true, 2_000);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    let id = r.roots_request(1)["id"].clone();
    let t = Instant::now();
    r.send(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "SENTINEL-MESSAGE"}}));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(t.elapsed() < Duration::from_secs(1) && brief.contains("home"), "{brief}");
    assert!(!r.all_output().contains("SENTINEL"), "R-8");
    // Silence: the waiting call does not hold up the reader, and ends at the deadline.
    let r = rig("plain", true, 600);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.roots_request(1);
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "tools/list"}));
    r.send(json!({"jsonrpc": "2.0", "id": 12, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}));
    r.wait_reply(11);
    r.wait_reply(12);
    assert!(r.reply(10).is_none(), "the reader answered the others while the call waited");
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(brief.contains("project source: home (shadowed: launch-folder unregistered, roots skipped)"), "{brief}");
    // Silence ended this period's discovery: a later call does not wait again.
    let t = Instant::now();
    r.brief(13);
    assert!(t.elapsed() < Duration::from_millis(300));
}

#[test]
fn an_unsuperseded_late_reply_is_applied_and_a_superseded_one_is_not() {
    let r = rig("plain", true, 400);
    assert!(r.brief(10).contains("roots skipped"));
    // Late, but its id is still tracked and nothing superseded it.
    r.answer(1, json!([r.uri("a")]));
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.brief(11).contains("001-a"));
    // A change retires the snapshot; a prompt reply to the superseded request is not applied; the refresh's reply is.
    let r = rig("plain", true, 400);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    let first = r.roots_request(1)["id"].clone();
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    std::thread::sleep(Duration::from_millis(50));
    r.send(json!({"jsonrpc": "2.0", "id": first, "result": {"roots": [r.uri("a")]}}));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(!brief.contains("001-a"), "a reply to a superseded request is never applied: {brief}");
    r.answer(2, json!([r.uri("b")]));
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.brief(11).contains("001-b"));
    // A reply to an id that was never sent, or to a retired one, changes nothing.
    r.send(json!({"jsonrpc": "2.0", "id": "delphi-roots-99", "result": {"roots": [r.uri("a")]}}));
    r.send(json!({"jsonrpc": "2.0", "id": first, "result": {"roots": [r.uri("a")]}}));
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.brief(12).contains("001-b"));
}

#[test]
fn a_change_after_a_reply_sends_a_fresh_request_and_the_first_project_stays_latched() {
    let r = rig("plain", true, 2_000);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("a")]));
    assert!(r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().contains("001-a"));
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    r.answer(2, json!([r.uri("b")]));
    std::thread::sleep(Duration::from_millis(100));
    let brief = r.brief(11);
    assert!(!brief.contains("001-b") && brief.contains("project source: home") && brief.contains("not_admitted"), "until part 5 roots never move a session to another project: {brief}");
    // Revoked, then restored to the first project.
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    r.answer(3, json!([r.uri("plain")]));
    std::thread::sleep(Duration::from_millis(100));
    assert!(!r.brief(12).contains("001-a"), "revoked");
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    r.answer(4, json!([r.uri("a")]));
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.brief(13).contains("001-a"), "restored to the first project");
}

#[test]
fn two_distinct_projects_are_ambiguous_and_two_roots_in_one_are_not() {
    let r = rig("plain", true, 2_000);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("a"), r.uri("b")]));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(!brief.contains("001-a") && !brief.contains("001-b") && brief.contains("roots ambiguous"), "{brief}");
    let r = rig("plain", true, 2_000);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("a"), r.uri("a/specs")]));
    assert!(r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().contains("001-a"));
}

#[test]
fn a_waiting_call_does_not_hold_up_a_home_only_call_and_can_be_cancelled() {
    let r = rig("plain", true, 5_000);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.roots_request(1);
    let t = Instant::now();
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": {"name": "list_roles", "arguments": {}}}));
    r.wait_reply(11);
    assert!(t.elapsed() < Duration::from_secs(1), "a call that needs no project never waits for the roots");
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 10}}));
    std::thread::sleep(Duration::from_millis(300));
    assert!(r.reply(10).is_none(), "a cancelled call is not answered");
    r.send(json!({"jsonrpc": "2.0", "id": 12, "method": "tools/list"}));
    r.wait_reply(12);
}

#[test]
fn no_path_uri_or_name_reaches_any_output() {
    let r = rig("plain", true, 2_000);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([{"uri": "file:///SENTINEL-URI/x", "name": "SENTINEL-NAME"}, {"uri": "http://SENTINEL-HTTP/"}, r.uri("a")]));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(brief.contains("001-a"));
    let all = r.all_output();
    let base = r.base.to_string_lossy().to_string();
    assert!(!all.contains("SENTINEL") && !brief.contains(&base), "R-8: {brief}");
}

#[test]
fn concurrent_calls_share_one_request_and_one_binding() {
    let r = rig("plain", true, 2_000);
    for id in 10..16 {
        r.send(json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    }
    r.roots_request(1);
    r.answer(1, json!([r.uri("a")]));
    for id in 10..16 {
        assert!(r.wait_reply(id)["result"]["content"][0]["text"].as_str().unwrap().contains("001-a"));
    }
    assert_eq!(r.roots_requests(), 1);
}
