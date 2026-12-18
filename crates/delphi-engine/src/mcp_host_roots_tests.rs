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
    srv: Option<Arc<Server>>,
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
    let r = Rig { ws, base, _t: t, tx: mpsc_dummy(), sink: Sink::default(), th: None, srv: None };
    r.boot(launch, roots_cap, wait_ms, None)
}

/// [`rig`] whose daemon link goes to `sock`.
fn rig_linked(launch: &str, wait_ms: u64, sock: PathBuf) -> Rig {
    let t = tempfile::tempdir().unwrap();
    let ws = crate::workspace::tests::make_workspace(t.path()).dir;
    let base = std::fs::canonicalize(t.path()).unwrap();
    for d in ["a/specs", "b/specs", "plain"] {
        std::fs::create_dir_all(base.join(d)).unwrap();
    }
    std::fs::write(base.join("a/specs/001-a.md"), "---\nid: spec-001\nstatus: approved\n---\n# A\nthe 001-a procedure\n").unwrap();
    register(&ws, &[(A, &base.join("a")), (B, &base.join("b"))]);
    let r = Rig { ws, base, _t: t, tx: mpsc_dummy(), sink: Sink::default(), th: None, srv: None };
    r.boot(launch, true, wait_ms, Some(sock))
}

fn mpsc_dummy() -> Sender<Vec<u8>> {
    std::sync::mpsc::channel().0
}

impl Rig {
    fn boot(mut self, launch: &str, roots_cap: bool, wait_ms: u64, sock: Option<PathBuf>) -> Rig {
        let launch = self.base.join(launch);
        let d = crate::mcp_detect::detect(&self.ws, &launch, None, None);
        let mut server = Server::new(&self.ws).with_roots_wait(Duration::from_millis(wait_ms)).with_detected(&self.ws, &launch, &d);
        if let Some(sock) = sock {
            server.link = Some(HostLink::at(sock, &launch));
        }
        let server = Arc::new(server);
        let (tx, sink, th) = start_with(server.clone());
        (self.tx, self.sink, self.th, self.srv) = (tx, sink, Some(th), Some(server));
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

    fn roots(&self) -> Arc<Roots> {
        self.srv.as_ref().unwrap().roots.clone()
    }

    /// Tool `name` as call `id`, waited for: its text.
    fn tool(&self, id: i64, name: &str, args: Value) -> String {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}}));
        self.wait_reply(id)["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
    }

    /// The session bound to project A by the roots, through a first `session_brief` as call 10.
    fn bind_a(&self) {
        self.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
        self.answer(1, json!([self.uri("a")]));
        let brief = self.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
        assert!(brief.contains("001-a") && brief.contains("project source: roots"), "{brief}");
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

/// R-7 (P1-4): a launch folder that gives a project records it as the session's first, through the same latch as the roots. When the
/// launch folder stops resolving, the roots may restore that project (found in another folder) but never select another; a launch
/// folder that now gives another project is not admitted either.
#[test]
fn a_launch_project_is_latched_and_roots_may_only_restore_it() {
    let r = rig("a", true, 2_000);
    assert!(r.brief(10).contains("001-a"));
    // A moves to another folder; the launch folder gives nothing; roots naming B stay home.
    std::fs::create_dir_all(r.base.join("c/specs")).unwrap();
    std::fs::write(r.base.join("c/specs/001-c.md"), "---\nid: spec-001\nstatus: approved\n---\n# C\nthe 001-c procedure\n").unwrap();
    register(&r.ws, &[(A, &r.base.join("c")), (B, &r.base.join("b"))]);
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("b")]));
    let brief = r.wait_reply(11)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(!brief.contains("001-b") && !brief.contains("001-a") && brief.contains("roots not_admitted"), "the launch project latched: {brief}");
    // Roots naming A's new folder restore A.
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    r.answer(2, json!([r.uri("c")]));
    std::thread::sleep(Duration::from_millis(100));
    let brief = r.brief(12);
    assert!(brief.contains("001-c") && brief.contains("project source: roots"), "restored: {brief}");
    // The launch folder now gives B: not the first project, so home.
    register(&r.ws, &[(A, &r.base.join("c")), (B, &r.base.join("a"))]);
    let brief = r.brief(13);
    assert!(!brief.contains("001-a") && !brief.contains("001-c") && brief.contains("project source: home (shadowed: launch-folder not_admitted)"), "{brief}");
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

/// 062-A4 (P1-1, P1-2): in a session whose project the roots chose, a daemon-backed tool never waits for the roots and is sent exactly
/// as before roots: from the launch folder, with no binding, so the daemon reads and starts nothing for the roots' project.
#[test]
fn daemon_backed_tools_are_sent_from_the_launch_folder_with_no_binding() {
    use std::io::{BufRead, Write};
    let (_d, sock, seen) = crate::mcp_test_peer::fake_peer(|_, mut r, mut w, got| {
        crate::mcp_test_peer::handshake(&mut r, &mut w);
        let _ = r.read_until(b'\n', got);
        let id = serde_json::from_slice::<Value>(got).map(|v| v["id"].clone()).unwrap_or(Value::Null);
        let _ = writeln!(w, "{}", json!({"jsonrpc": "2.0", "id": id, "result": {"ok": true}}));
    });
    let r = rig_linked("plain", 2_000, sock);
    r.bind_a();
    let calls = [
        ("request_review", json!({"branch": "main", "question": "q"})),
        ("ask_family", json!({"family": "gpt", "question": "q", "diff": {"base": "main"}})),
        ("search_kb", json!({"query": "q"})),
        ("record_finding", json!({"text": "t"})),
    ];
    for (i, (tool, args)) in calls.iter().enumerate() {
        let t = Instant::now();
        r.tool(20 + i as i64, tool, args.clone());
        assert!(t.elapsed() < Duration::from_secs(2), "{tool}");
    }
    let t = Instant::now();
    while seen.requests() < calls.len() && t.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let sent: Vec<Value> = seen.0.lock().unwrap().iter().filter(|b| !b.is_empty()).map(|b| serde_json::from_slice(b).unwrap()).collect();
    let methods: Vec<&str> = sent.iter().filter_map(|v| v["method"].as_str()).collect();
    for m in ["host.review", "host.ask_family", "host.search_kb", "host.record_finding"] {
        assert!(methods.contains(&m), "{m}: {methods:?}");
    }
    let launch = r.base.join("plain").to_string_lossy().to_string();
    let a = r.base.join("a").to_string_lossy().to_string();
    for v in &sent {
        assert_eq!(v["params"]["cwd"], json!(launch), "{v}");
        assert!(v["params"].get("binding").is_none() && !v.to_string().contains(&a), "{v}");
    }
}

/// 062-A4: the backstop on a roots-bound server: a daemon call is refused before anything is sent, in fixed words.
#[test]
fn a_roots_bound_server_sends_nothing_to_the_daemon() {
    let r = rig("plain", true, 2_000);
    let a = r.base.join("a");
    let own = r.srv.as_ref().unwrap().view(Project::new(&r.ws, &a).redacted(), &a, true, false, true);
    assert_eq!(own.daemon("host.search_kb", &json!({})), Err(ROOTS_NO_DAEMON.to_string()));
    assert_eq!(own.ask_job("host.review", &json!({}), &Job::none()), Err(ROOTS_NO_DAEMON.to_string()));
    assert!(!ROOTS_NO_DAEMON.contains('/'));
}

/// Every tool is classified: one that needs no project (the workspace-only `route` and `propose_council_record` among them), one
/// served through the daemon (from the launch folder), or a local one that may be served from the roots' project. A tool added later
/// fails here until it is put in one, and only the local ones take a binding.
#[test]
fn every_tool_is_classified_for_the_roots() {
    for t in tools().as_array().unwrap() {
        let n = t["name"].as_str().unwrap();
        let classes = [NO_PROJECT.contains(&n), DAEMON_BACKED.contains(&n), PROJECT_LOCAL.contains(&n)].iter().filter(|b| **b).count();
        assert_eq!(classes, 1, "{n}");
        assert_eq!(tool_needs_project(n, &json!({"task": "t"})), PROJECT_LOCAL.contains(&n), "{n}");
    }
    assert!(NO_PROJECT.contains(&"route") && NO_PROJECT.contains(&"propose_council_record"));
    assert!(!tool_needs_project("get_agent", &json!({})) && !tool_needs_project("get_agent", &json!({"task": " "})) && !tool_needs_project("get_agent", &json!("task")));
}

/// R-7 (P1-3): resolutions superseded three times fall back to the home layer, not to a binding published before the change.
#[test]
fn three_superseded_resolutions_fall_home_not_to_a_stale_binding() {
    let r = rig("plain", true, 300);
    r.bind_a();
    let roots = r.roots();
    let left = Arc::new(std::sync::Mutex::new(3usize));
    let (r2, l2) = (roots.clone(), left.clone());
    roots.hooks.lock().unwrap().before = Some(Arc::new(move || {
        let mut n = l2.lock().unwrap();
        if *n > 0 {
            *n -= 1;
            r2.on_list_changed();
        }
    }));
    let brief = r.brief(11);
    assert!(!brief.contains("001-a") && brief.contains("project source: home (shadowed: launch-folder unregistered, roots skipped)"), "{brief}");
    assert_eq!(*left.lock().unwrap(), 0);
}

/// R-2, R-5 (P2-2): calls waiting for the roots hold no tool worker: with all eight waiting, a call that needs no project answers at once.
#[test]
fn eight_waiting_calls_do_not_starve_a_call_that_needs_no_project() {
    let r = rig("plain", true, 5_000);
    for id in 10..(10 + crate::mcp_serve::MAX_WORKERS as i64) {
        r.send(json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    }
    r.roots_request(1);
    std::thread::sleep(Duration::from_millis(100));
    let t = Instant::now();
    r.send(json!({"jsonrpc": "2.0", "id": 30, "method": "tools/call", "params": {"name": "list_roles", "arguments": {}}}));
    r.wait_reply(30);
    assert!(t.elapsed() < Duration::from_secs(1), "list_roles waited {:?}", t.elapsed());
    assert!(r.reply(10).is_none(), "the briefs still wait");
}

/// R-4 (P2-3): a reply to the tracked request with both `result` and `error`, or not JSON-RPC 2.0, ends the wait at once as `skipped`
/// and binds nothing.
#[test]
fn a_malformed_roots_reply_ends_the_wait_as_skipped() {
    for bad in [json!({"jsonrpc": "2.0", "result": {"roots": []}, "error": {"code": 1, "message": "SENTINEL"}}), json!({"jsonrpc": "1.0", "result": {"roots": []}})] {
        let r = rig("plain", true, 5_000);
        r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
        let mut bad = bad;
        bad["id"] = r.roots_request(1)["id"].clone();
        bad["result"]["roots"] = json!([r.uri("a")]);
        let t = Instant::now();
        r.send(bad.clone());
        let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
        assert!(t.elapsed() < Duration::from_secs(1) && brief.contains("roots skipped") && !brief.contains("001-a"), "{bad}: {brief}");
        assert!(!r.all_output().contains("SENTINEL"));
    }
}

/// R-8 (P2-4): a project the roots chose is never named in any output: not its folder (a sentinel name), not its id. Its data is served.
#[test]
fn a_roots_project_is_never_named_in_any_output() {
    let r = rig("plain", true, 2_000);
    let dir = r.base.join("SENTINEL-ROOT");
    std::fs::create_dir_all(dir.join("specs")).unwrap();
    std::fs::write(dir.join("specs/001-s.md"), "---\nid: spec-001\nstatus: approved\n---\n# S\nthe 001-s procedure\n").unwrap();
    std::fs::write(dir.join(".delphi-project"), "").unwrap();
    register(&r.ws, &[(A, &dir)]);
    crate::mcp_roots::DIAG.lock().unwrap().clear();
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([{"uri": format!("file://{}", dir.display()), "name": "SENTINEL-NAME"}]));
    assert!(r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().contains("001-s"));
    let scaffold = r.tool(11, "scaffold_status", json!({}));
    assert!(scaffold.contains("\"registered\":true"), "{scaffold}");
    r.tool(12, "specs_status", json!({}));
    r.tool(13, "search_project", json!({"query": "procedure"}));
    r.tool(14, "get_agent", json!({"role": "builder", "task": "procedure"}));
    r.tool(15, "query_memory", json!({"query": "procedure"}));
    r.tool(16, "kb_retrieve", json!({"query": "procedure"}));
    r.send(json!({"jsonrpc": "2.0", "id": 17, "method": "resources/list"}));
    r.wait_reply(17);
    let all = r.all_output();
    assert!(!all.contains("SENTINEL") && !all.contains(A) && !all.contains(&*r.base.to_string_lossy()), "R-8: {all}");
    let diag = crate::mcp_roots::DIAG.lock().unwrap().join("\n");
    assert!(!diag.contains("SENTINEL") && !diag.contains(A), "{diag}");
}

/// P2-5: `resources/list` and `resources/read` use the same captured binding; a URI listed under one binding does not resolve after the
/// binding changed, and a fresh list reads.
#[test]
fn a_resource_uri_is_read_only_under_the_binding_it_was_listed_under() {
    let r = rig("plain", true, 2_000);
    // The list waits for the roots, as a read does: it lists the roots' project, not the launch folder's nothing.
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "resources/list"}));
    r.answer(1, json!([r.uri("a")]));
    let listed = r.wait_reply(10)["result"]["resources"].clone();
    let uri = listed.as_array().unwrap().iter().filter_map(|x| x["uri"].as_str()).find(|u| u.starts_with("delphi://project/specs/001-a.md")).expect("A's spec is listed").to_string();
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "resources/read", "params": {"uri": uri}}));
    assert!(r.wait_reply(11)["result"]["contents"][0]["text"].as_str().unwrap().contains("001-a procedure"));
    // The roots change: the old URI does not resolve, neither tagged nor bare.
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    r.answer(2, json!([r.uri("plain")]));
    std::thread::sleep(Duration::from_millis(100));
    for (id, u) in [(12, uri.clone()), (13, "delphi://project/specs/001-a.md".to_string())] {
        r.send(json!({"jsonrpc": "2.0", "id": id, "method": "resources/read", "params": {"uri": u}}));
        let e = r.wait_reply(id);
        assert!(e["error"]["message"].as_str().unwrap().starts_with("scope_changed"), "{e}");
    }
    // Restored: the old URI is still refused (the binding changed twice); a fresh list reads.
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    r.answer(3, json!([r.uri("a")]));
    std::thread::sleep(Duration::from_millis(100));
    r.send(json!({"jsonrpc": "2.0", "id": 14, "method": "resources/read", "params": {"uri": uri}}));
    assert!(r.wait_reply(14)["error"]["message"].as_str().unwrap().starts_with("scope_changed"));
    r.send(json!({"jsonrpc": "2.0", "id": 15, "method": "resources/list"}));
    let fresh = r.wait_reply(15)["result"]["resources"].as_array().unwrap().iter().filter_map(|x| x["uri"].as_str().map(String::from)).find(|u| u.starts_with("delphi://project/specs/001-a.md")).unwrap();
    assert_ne!(fresh, uri);
    r.send(json!({"jsonrpc": "2.0", "id": 16, "method": "resources/read", "params": {"uri": fresh}}));
    assert!(r.wait_reply(16)["result"]["contents"][0]["text"].as_str().unwrap().contains("001-a procedure"));
}


/// The URI of A's spec in a `resources/list` reply.
fn spec_uri(listed: &Value) -> String {
    listed["result"]["resources"].as_array().unwrap().iter().filter_map(|x| x["uri"].as_str()).find(|u| u.starts_with("delphi://project/specs/001-")).expect("a spec is listed").to_string()
}

/// A one-shot hook: `f` runs the first time only.
fn once(f: impl Fn() + Send + Sync + 'static) -> Arc<dyn Fn() + Send + Sync> {
    let done = std::sync::atomic::AtomicBool::new(false);
    Arc::new(move || {
        if !done.swap(true, std::sync::atomic::Ordering::SeqCst) {
            f();
        }
    })
}

/// R-7, Rule 3a (round 2, P1-1): the registry changes after a folder was admitted and before its view is built. The project served
/// is exactly the one admitted, or none (`stale`): never the project the folder resolves to now. Both from the roots and from the launch.
#[test]
fn a_registry_change_after_admission_never_serves_another_project() {
    // From the roots: A was admitted at folder a; then a is B's root and A's is b.
    let r = rig("plain", true, 2_000);
    let (ws, base) = (r.ws.clone(), r.base.clone());
    r.roots().hooks.lock().unwrap().admitted = Some(once(move || register(&ws, &[(A, &base.join("b")), (B, &base.join("a"))])));
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("a")]));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(!brief.contains("001-a") && !brief.contains("001-b") && brief.contains("roots stale"), "{brief}");
    // From the launch folder: the same swap under a session launched in A.
    let r = rig("a", true, 2_000);
    let (ws, base) = (r.ws.clone(), r.base.clone());
    r.roots().hooks.lock().unwrap().admitted = Some(once(move || register(&ws, &[(A, &base.join("b")), (B, &base.join("a"))])));
    let brief = r.brief(10);
    assert!(!brief.contains("001-a") && !brief.contains("001-b") && brief.contains("project source: home (shadowed: launch-folder stale)"), "{brief}");
}

/// A session launched in project A at a folder outside the Delphi home (markers inside the home are not judged, `specs/058`
/// §23.3.1), so a test can hold its launch folder. The returned directory must outlive the rig.
fn outside_rig() -> (Rig, tempfile::TempDir, PathBuf) {
    let (r, outside, a) = outside_rig_at("a");
    (r, outside, a)
}

/// [`outside_rig`] launched at `<outside>/<launch>` (created); `a` is project A's root there.
fn outside_rig_at(launch: &str) -> (Rig, tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let ws = crate::workspace::tests::make_workspace(t.path()).dir;
    let base = std::fs::canonicalize(t.path()).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let a = std::fs::canonicalize(outside.path()).unwrap().join("a");
    std::fs::create_dir_all(a.join("specs")).unwrap();
    std::fs::write(a.join("specs/001-a.md"), "---\nid: spec-001\nstatus: approved\n---\n# A\nthe 001-a procedure\n").unwrap();
    register(&ws, &[(A, &a)]);
    let at = a.with_file_name(launch);
    std::fs::create_dir_all(&at).unwrap();
    let r = Rig { ws, base, _t: t, tx: mpsc_dummy(), sink: Sink::default(), th: None, srv: None }.boot(at.to_str().unwrap(), true, 2_000, None);
    (r, outside, a)
}

/// R-7, `specs/058` §23.2 R4 (round 2, P1-2): a launch folder held after the session started is served a real home-only view, not
/// the project the session cached at startup.
#[test]
fn a_launch_folder_held_after_start_is_served_home_only() {
    let (r, _outside, a) = outside_rig();
    assert!(r.tool(10, "specs_list", json!({})).contains("001-a"), "the fixture: the launch project at start");
    std::fs::write(a.join(delphi_core::project_marker::NAME), "not an id").unwrap();
    assert!(crate::scope::resolve(&r.ws, &a).held.is_some(), "the fixture: the launch folder is now held");
    for (id, tool, args) in [(11, "specs_list", json!({})), (12, "search_project", json!({"query": "procedure"})), (13, "specs_status", json!({}))] {
        let out = r.tool(id, tool, args);
        assert!(!out.contains("001-a"), "{tool}: {out}");
    }
    r.send(json!({"jsonrpc": "2.0", "id": 14, "method": "resources/list"}));
    assert!(!r.wait_reply(14).to_string().contains("001-a"));
}

/// R-3, R-7 (round 2, P2-3): a call that times out publishes its fall to home, so the late reply that restores A is a new binding and a
/// URI listed before stays dead. A session served from its launch folder alone keeps the bare URIs it had before roots.
#[test]
fn a_timeout_is_published_so_a_late_reply_is_a_new_binding() {
    let r = rig("plain", true, 400);
    r.bind_a();
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "resources/list"}));
    let uri = spec_uri(&r.wait_reply(11));
    assert!(uri.contains(BINDING_TAG));
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    assert!(r.brief(12).contains("roots skipped"), "the refresh went unanswered");
    r.answer(2, json!([r.uri("a")]));
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.brief(13).contains("001-a"), "the late reply serves later calls");
    r.send(json!({"jsonrpc": "2.0", "id": 14, "method": "resources/read", "params": {"uri": uri}}));
    let e = r.wait_reply(14);
    assert!(e["error"]["message"].as_str().is_some_and(|m| m.starts_with("scope_changed")), "{e}");
    // Launch-only: bare URIs, read bare.
    let r = rig("a", true, 400);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "resources/list"}));
    let uri = spec_uri(&r.wait_reply(10));
    assert!(!uri.contains(BINDING_TAG), "{uri}");
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "resources/read", "params": {"uri": uri}}));
    assert!(r.wait_reply(11)["result"]["contents"][0]["text"].as_str().is_some_and(|t| t.contains("001-a procedure")));
}

/// R-4 (round 2, P2-4): a request the envelope checks refuse is answered at once and never waits for the roots.
#[test]
fn a_malformed_request_never_waits_for_the_roots() {
    let r = rig("plain", true, 5_000);
    let t = Instant::now();
    r.send(json!({"jsonrpc": "1.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    let e = r.wait_reply(10);
    assert!(e["error"].is_object() && t.elapsed() < Duration::from_secs(1), "{e} after {:?}", t.elapsed());
}

/// R-5 (round 2, P2-4): a call cancelled while it resolves publishes nothing, even when the cancellation lands just before the
/// publication: the binding and its generation are unchanged, so a URI listed before still reads.
#[test]
fn a_cancelled_call_publishes_nothing() {
    let r = rig("plain", true, 5_000);
    r.bind_a();
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "resources/list"}));
    let uri = spec_uri(&r.wait_reply(11));
    // The roots change to nothing usable; a call resolving that is cancelled at the publication step.
    let tx = std::sync::Mutex::new(r.tx.clone());
    r.roots().hooks.lock().unwrap().publish = Some(once(move || {
        tx.lock().unwrap().send(line(json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 20}}))).unwrap();
        std::thread::sleep(Duration::from_millis(300));
    }));
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    r.answer(2, json!([r.uri("plain")]));
    std::thread::sleep(Duration::from_millis(100));
    r.send(json!({"jsonrpc": "2.0", "id": 20, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    std::thread::sleep(Duration::from_millis(600));
    assert!(r.reply(20).is_none(), "a cancelled call is not answered");
    // Back to A: the same binding as before, so the earlier URI still reads.
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    r.answer(3, json!([r.uri("a")]));
    std::thread::sleep(Duration::from_millis(100));
    r.send(json!({"jsonrpc": "2.0", "id": 21, "method": "resources/read", "params": {"uri": uri}}));
    let read = r.wait_reply(21);
    assert!(read["result"]["contents"][0]["text"].as_str().is_some_and(|t| t.contains("001-a procedure")), "the cancelled call published a fall to home: {read}");
}

/// R-7 (round 2, P2-5): no folder is resolved under the roots lock (a resolution there fails the test, see `mcp_roots::locked`): the
/// roots, the launch folder, a held launch and the fallback all answer.
#[test]
fn no_folder_is_resolved_under_the_roots_lock() {
    let r = rig("plain", true, 300);
    r.bind_a();
    r.send(json!({"jsonrpc": "2.0", "id": 11, "method": "resources/list"}));
    r.wait_reply(11);
    let roots = r.roots();
    let r2 = roots.clone();
    let left = Arc::new(std::sync::Mutex::new(3usize));
    roots.hooks.lock().unwrap().before = Some(Arc::new(move || {
        let mut n = left.lock().unwrap();
        if *n > 0 {
            *n -= 1;
            r2.on_list_changed();
        }
    }));
    assert!(r.brief(12).contains("roots skipped"), "the fallback answers");
    // The launch branches, a project and then a held folder, resolve nothing under the lock either.
    let (r, _outside, a) = outside_rig();
    assert!(r.brief(10).contains("001-a"));
    std::fs::write(a.join(delphi_core::project_marker::NAME), "not an id").unwrap();
    assert!(!r.brief(11).contains("001-a"));
}

/// R-3 (round 2, P2-6): a `list_changed` while the roots are not eligible still supersedes the tracked request: its late payload,
/// which describes roots that changed, is never applied.
#[test]
fn a_change_while_ineligible_supersedes_the_tracked_request() {
    let r = rig("plain", true, 5_000);
    let first = r.roots_request(1)["id"].clone();
    let roots = r.roots();
    roots.set_eligible(false);
    r.send(json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed"}));
    std::thread::sleep(Duration::from_millis(100));
    roots.set_eligible(true);
    r.send(json!({"jsonrpc": "2.0", "id": first, "result": {"roots": [r.uri("a")]}}));
    std::thread::sleep(Duration::from_millis(100));
    assert!(!roots.has_snapshot(), "a superseded payload was applied");
}

/// R-5 (round 2, P2-7): only a well-formed notification changes roots state: one with an `id`, or not JSON-RPC 2.0, does not.
#[test]
fn a_malformed_notification_changes_no_roots_state() {
    let r = rig("plain", true, 2_000);
    r.bind_a();
    for (i, bad) in [
        json!({"jsonrpc": "2.0", "id": 90, "method": "notifications/roots/list_changed"}),
        json!({"jsonrpc": "1.0", "method": "notifications/roots/list_changed"}),
        json!({"method": "notifications/roots/list_changed"}),
        json!({"jsonrpc": "2.0", "method": "notifications/roots/list_changed", "params": [1]}),
    ]
    .into_iter()
    .enumerate()
    {
        r.send(bad.clone());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(r.roots_requests(), 1, "{bad}");
        let t = Instant::now();
        assert!(r.brief(20 + i as i64).contains("001-a") && t.elapsed() < Duration::from_secs(1), "{bad}");
    }
}

/// 062-A4 (round 2, P2-8): in a session whose project the roots chose, `kb_retrieve`'s shared research group is still asked of the
/// daemon exactly as before roots, from the launch folder with no binding and nothing of the roots' project; the reads of the roots'
/// project are not reported to it.
#[test]
fn kb_retrieve_keeps_the_launch_research_group_under_roots() {
    use std::io::{BufRead, Write};
    let (_d, sock, seen) = crate::mcp_test_peer::fake_peer(|_, mut r, mut w, got| {
        crate::mcp_test_peer::handshake(&mut r, &mut w);
        let _ = r.read_until(b'\n', got);
        let id = serde_json::from_slice::<Value>(got).map(|v| v["id"].clone()).unwrap_or(Value::Null);
        let _ = writeln!(w, "{}", json!({"jsonrpc": "2.0", "id": id, "result": {"project_research": [{"pointer": "research/r.md", "preview": "the launch research", "status": "draft"}]}}));
    });
    let r = rig_linked("plain", 2_000, sock);
    r.bind_a();
    let out = r.tool(20, "kb_retrieve", json!({"query": "procedure", "use": "explore"}));
    // Round 3 (P3-4): the group is labelled as the launch folder's, never as the roots' project's.
    assert!(out.contains("the launch research") && out.contains(r#"group project_research from="launch-folder""#), "{out}");
    r.tool(21, "search_project", json!({"query": "procedure"}));
    let t = Instant::now();
    while seen.requests() < 1 && t.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(200));
    let sent: Vec<Value> = seen.0.lock().unwrap().iter().filter(|b| !b.is_empty()).map(|b| serde_json::from_slice(b).unwrap()).collect();
    let search: Vec<&Value> = sent.iter().filter(|v| v["method"] == "host.search_kb").collect();
    assert_eq!(search.len(), 1, "{sent:?}");
    assert_eq!(search[0]["params"]["only"], json!("project_research"));
    let launch = r.base.join("plain").to_string_lossy().to_string();
    let a = r.base.join("a").to_string_lossy().to_string();
    for v in &sent {
        assert_eq!(v["params"]["cwd"], json!(launch), "{v}");
        assert!(v["params"].get("binding").is_none() && !v.to_string().contains(&a) && v["method"] != "host.reads_seen", "{v}");
    }
    assert!(r.srv.as_ref().unwrap().host_session.reported.lock().unwrap().is_empty(), "the roots' reads were reported");
}

/// R-2 (round 2, P2-8): the workspace-only tools never wait for the roots.
#[test]
fn workspace_only_tools_do_not_wait_for_the_roots() {
    let r = rig("plain", true, 5_000);
    r.roots_request(1);
    for (id, tool, args) in [(10, "route", json!({"task": "review a design"})), (11, "propose_council_record", json!({}))] {
        let t = Instant::now();
        r.send(json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": args}}));
        r.wait_reply(id);
        assert!(t.elapsed() < Duration::from_secs(1), "{tool} waited {:?}", t.elapsed());
    }
}

/// R-7 (round 3, P3-1): the last pass's launch recheck finds the launch folder now held. The call does not fall back to the roots'
/// home: it takes the launch branch once more, publishes `launch_held` and is served the home-only view, without waiting for roots.
#[test]
fn a_launch_folder_held_at_the_last_recheck_is_served_home_only() {
    let (r, _outside, a) = outside_rig_at("plain");
    let launch = a.with_file_name("plain");
    let marker = launch.join(delphi_core::project_marker::NAME);
    let roots = r.roots();
    // Each roots pass makes the launch folder held after its admission, so its recheck refuses the roots; the first three passes
    // start with it healthy again. The fourth (the extra launch pass) finds it held.
    let (m1, m2) = (marker.clone(), marker.clone());
    let passes = Arc::new(std::sync::Mutex::new(0usize));
    roots.hooks.lock().unwrap().pass = Some(Arc::new(move || {
        let mut n = passes.lock().unwrap();
        *n += 1;
        if *n <= 3 {
            let _ = std::fs::remove_file(&m1);
        }
    }));
    roots.hooks.lock().unwrap().admitted = Some(Arc::new(move || std::fs::write(&m2, "not an id").unwrap()));
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([{"uri": format!("file://{}", a.display()), "name": "root"}]));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(!brief.contains("001-a") && brief.contains("project source: home (shadowed: launch-folder launch_held)"), "{brief}");
    assert_eq!(r.roots_requests(), 1);
}

/// R-4 (round 3 P3-3, round 4 P3-A): a frame with an `id` whose `method` is not a string is never applied as a reply. One carrying
/// the tracked id ends the roots wait as unusable at once, even with a well-formed `result` naming a project; an untracked one with
/// no result or error is answered -32600 by the request path, as on `main`.
#[test]
fn a_frame_whose_method_is_not_a_string_never_takes_the_request_path() {
    let r = rig("plain", true, 5_000);
    let t = Instant::now();
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    let tracked = r.roots_request(1)["id"].clone();
    r.send(json!({"jsonrpc": "2.0", "id": 77, "method": null}));
    r.send(json!({"jsonrpc": "2.0", "id": tracked, "method": null, "result": {"roots": [r.uri("a")]}}));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(t.elapsed() < Duration::from_secs(3) && brief.contains("roots skipped") && !brief.contains("001-a"), "{:?} {brief}", t.elapsed());
    assert_eq!(r.wait_reply(77)["error"]["code"], json!(-32600), "{}", r.all_output());
    std::thread::sleep(Duration::from_millis(200));
    // No reply to the tracked frame (its id appears only on Delphi's own `roots/list` request).
    assert!(!r.lines().iter().any(|l| l.get("method").is_none() && l["id"] == tracked), "{}", r.all_output());
}

/// 062-A4 (round 4, P3-B): the one daemon call a roots-bound server still makes is `kb_retrieve`'s own research group. A caller's
/// `only: "project_research"` on `search_kb` does not reach it: `search_kb` builds its own arguments, so on a roots-bound server it
/// is refused `scope_changed` and no frame is sent.
#[test]
fn a_callers_only_on_search_kb_does_not_open_the_daemon_under_roots() {
    let (_d, sock, seen) = crate::mcp_test_peer::fake_peer(|_, mut r, mut w, got| {
        use std::io::BufRead;
        crate::mcp_test_peer::handshake(&mut r, &mut w);
        let _ = r.read_until(b'\n', got);
    });
    let r = rig_linked("plain", 2_000, sock);
    let a = r.base.join("a");
    let own = r.srv.as_ref().unwrap().view(Project::new(&r.ws, &a).redacted(), &a, true, false, true);
    let out = own.call("search_kb", &json!({"query": "procedure", "use": "explore", "only": "project_research"}), &Job::none());
    assert!(matches!(&out, Some(Err(e)) if e.starts_with("scope_changed")), "{out:?}");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(seen.requests(), 0, "no frame reaches the daemon");
}

/// R-7 (round 3, P3-5): `consult_orchestrator` reads the call's own project, the one the roots chose and admitted, never its folder
/// resolved again: a registry that changes after the call's admission (the folder now inside another project) does not move it.
#[test]
fn consult_orchestrator_reads_the_project_the_roots_chose() {
    let r = rig("plain", true, 2_000);
    std::fs::write(r.base.join("a/AGENTS.md"), "# A\n").unwrap();
    r.bind_a();
    let (ws, base) = (r.ws.clone(), r.base.clone());
    r.roots().hooks.lock().unwrap().publish = Some(once(move || register(&ws, &[(B, &base)])));
    let out = r.tool(11, "consult_orchestrator", json!({"task": "check the procedure"}));
    assert!(out.contains("the project's instruction file"), "{out}");
}

/// R-7 (round 3, P3-5): every `contents[].uri` of a read carries the binding it was read under, not only the first.
#[test]
fn every_read_content_uri_carries_its_binding() {
    let mut r = json!({"contents": [{"uri": "delphi://project/a.md"}, {"uri": "delphi://project/b.md"}, {"text": "no uri"}]});
    tag_contents(&mut r, None);
    assert_eq!(r["contents"][1]["uri"], "delphi://project/b.md", "a bare read stays bare");
    tag_contents(&mut r, Some(4));
    assert_eq!(r["contents"][0]["uri"], format!("delphi://project/a.md{BINDING_TAG}4"));
    assert_eq!(r["contents"][1]["uri"], format!("delphi://project/b.md{BINDING_TAG}4"));
    assert!(r["contents"][2].get("uri").is_none_or(Value::is_null));
}

/// Test 28, roots part: a root inside an inner registered project resolves the inner project, as the path rule does; a root at a
/// same-root duplicate registration is refused with the existing diagnostic's code and serves home.
#[test]
fn a_root_in_a_nested_project_resolves_the_inner_one() {
    let r = rig("plain", true, 2_000);
    let inner = r.base.join("a/inner");
    std::fs::create_dir_all(inner.join("specs")).unwrap();
    std::fs::write(inner.join("specs/001-b.md"), "---\nid: spec-001\nstatus: approved\n---\n# B\nthe 001-b procedure\n").unwrap();
    register(&r.ws, &[(A, &r.base.join("a")), (B, &inner)]);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("a/inner/specs")]));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(brief.contains("001-b") && !brief.contains("001-a") && brief.contains("project source: roots"), "{brief}");
    let r = rig("plain", true, 2_000);
    register(&r.ws, &[(A, &r.base.join("b")), (B, &r.base.join("b"))]);
    r.send(json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "session_brief", "arguments": {}}}));
    r.answer(1, json!([r.uri("b")]));
    let brief = r.wait_reply(10)["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(!brief.contains("001-b") && brief.contains("roots not_admitted"), "{brief}");
}
