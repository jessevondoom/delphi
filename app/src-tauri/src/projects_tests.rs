//! Spec 151 AC-A6-4, AC-A6-5 and AC-A6-16, the bridge's half: the list of projects from real homes, and opening one against a test daemon.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use crate::bridge::{Bridge, Conn, Sink};
use crate::key::{AppKey, FileStore, KeyStore};
use crate::locate::{self, Found};
use crate::opening::{open, stop_everything, Opened, Place, Refused};
use crate::projects::*;

const INSTANCE: &str = "0123456789abcdef0123456789abcdef";
const NAME: &str = "app-0a1b2c";

/// 32 hex digits made of one letter: a project's id.
fn pid(c: char) -> String {
    c.to_string().repeat(32)
}

struct Home {
    t: tempfile::TempDir,
}

impl Home {
    fn new() -> Home {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("home/run")).unwrap();
        Home { t }
    }
    fn path(&self) -> PathBuf {
        self.t.path().join("home")
    }
    fn uid(&self) -> u32 {
        locate::operator_uid(&self.path()).unwrap()
    }
    /// A project's folder, made, outside the home.
    fn folder(&self, at: &str) -> PathBuf {
        let p = self.t.path().join("src").join(at);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::canonicalize(&p).unwrap()
    }
    /// A workspace with these projects `(id, name, folder)`; none: no list at all. Its hash.
    fn workspace(&self, name: &str, projects: &[(&str, &str, &Path)]) -> String {
        let dir = self.path().join("workspaces").join(name);
        std::fs::create_dir_all(dir.join("local")).unwrap();
        std::fs::write(dir.join("config.toml"), "").unwrap();
        if !projects.is_empty() {
            let of: serde_json::Map<String, Value> = projects.iter().map(|(id, n, root)| (id.to_string(), json!({"project_id": id, "root": root, "display_name": n}))).collect();
            std::fs::write(dir.join("local/projects.json"), json!({"schema": 1, "projects": of}).to_string()).unwrap();
        }
        locate::workspace_hash(&dir).unwrap()
    }
    fn list(&self, found: &[Found], max: usize, keep: &[String]) -> Lines {
        lines(&self.path(), self.uid(), &With { found, paired: true, keep, max })
    }
    fn pair(&self) {
        FileStore::under(&self.path()).save(&AppKey::new(NAME, [7u8; 32]).unwrap()).unwrap();
    }
    fn bridge(&self) -> Arc<Bridge> {
        Bridge::with_keys("9.9.9", Box::new(|| None), Box::new(FileStore::under(&self.path())))
    }
}

fn found(hash: &str, state: locate::State, waiting: Value) -> Found {
    Found {
        hash: hash.into(), state, answers: state == locate::State::Running, workspace_name: String::new(), workspace: String::new(), home: String::new(), version: String::new(), pid: 1, started: String::new(),
        narrator_socket: Default::default(), app_socket: Default::default(), summary: (state == locate::State::Running).then(|| locate::summarize_state(&json!({"waiting": waiting}))), update_available: None, restart_pending: false, started_from: "launchd".into(),
    }
}

#[allow(clippy::type_complexity)]
fn shown(l: &Lines) -> Vec<(String, Option<String>, Option<u32>, Option<&'static str>)> {
    l.lines.iter().map(|x| (x.name.clone(), x.under.clone(), x.waiting, x.status)).collect()
}

/// AC-A6-4: four lines in name order before and after the summary; only the waiting project has a number; no path, no command.
#[test]
fn spec_151_ac_a6_4_a_line_for_each_project_and_for_a_workspace_with_none() {
    let h = Home::new();
    let (a, b, c) = (pid('a'), pid('b'), pid('c'));
    let one = h.workspace("one", &[(&a, "harbour", &h.folder("harbour")), (&b, "atlas", &h.folder("atlas"))]);
    h.workspace("two", &[(&c, "delphi", &h.folder("delphi"))]);
    h.workspace("notes", &[]);
    let names = |l: &Lines| l.lines.iter().map(|x| x.name.clone()).collect::<Vec<_>>();
    let before = h.list(&[found(&one, locate::State::Unchecked, json!(null))], 200, &[]);
    assert_eq!(names(&before), ["atlas", "delphi", "harbour", "notes"]);
    let running = found(&one, locate::State::Running, json!({"projects": {(b.clone()): 2}, "no_project": 0}));
    let after = h.list(std::slice::from_ref(&running), 200, &[]);
    assert_eq!(names(&after), names(&before));
    assert_eq!(after.lines.iter().filter(|l| l.waiting.is_some_and(|n| n > 0)).map(|l| (l.name.as_str(), l.waiting)).collect::<Vec<_>>(), [("atlas", Some(2))]);
    assert_eq!(after.lines.iter().map(|l| l.kind).collect::<Vec<_>>(), [Kind::Project, Kind::Project, Kind::Project, Kind::Plain]);
    let sent = serde_json::to_string(&after).unwrap();
    assert!(!sent.contains("/src/") && !sent.contains("workspaces/") && !sent.contains("--"), "{sent}");
    // Approvals of no project, and of a project that is in no list any more: a line each, and no project's number changes.
    let none = found(&one, locate::State::Running, json!({"projects": {(b.clone()): 2, (pid('d')): 4}, "no_project": 3}));
    let with = h.list(&[none], 200, &[]);
    assert_eq!(shown(&with).iter().map(|(n, _, w, _)| (n.as_str(), *w)).collect::<Vec<_>>(), [(UNKNOWN, Some(4)), ("atlas", Some(2)), ("delphi", None), ("harbour", Some(0)), ("notes", None), ("one", Some(3))]);
    // A daemon from before the counts: not known, never 0.
    let old = found(&one, locate::State::Running, json!(null));
    assert!(h.list(&[old], 200, &[]).lines.iter().all(|l| l.waiting.is_none()));
    // Registered while the app is open: there at the next read.
    h.workspace("notes", &[(&pid('e'), "quay", &h.folder("quay"))]);
    assert_eq!(names(&h.list(&[], 200, &[])), ["atlas", "delphi", "harbour", "quay"]);
}

/// AC-A6-4: equal names are told apart by the folders above, the same folder in two workspaces and a workspace's own line by the workspace.
#[test]
fn spec_151_ac_a6_4_equal_names_are_told_apart() {
    let h = Home::new();
    let (x, y, z) = (h.folder("work/clients/site"), h.folder("home/clients/site"), h.folder("shared"));
    h.workspace("one", &[(&pid('a'), "site", &x), (&pid('b'), "shared", &z)]);
    h.workspace("two", &[(&pid('c'), "site", &y), (&pid('b'), "shared", &z)]);
    h.workspace("site", &[]);
    let l = h.list(&[], 200, &[]);
    let said: Vec<(&str, Option<&str>)> = l.lines.iter().map(|x| (x.name.as_str(), x.under.as_deref())).collect();
    assert_eq!(said, [("shared", Some("one")), ("shared", Some("two")), ("site", Some("home/clients")), ("site", Some("site")), ("site", Some("work/clients"))]);
    assert_eq!(h.list(&[], 200, &[]), l, "the same each time");
    // One project beside a workspace of its name; two ids of one folder in one workspace are still two lines.
    let h = Home::new();
    let f = h.folder("work/site");
    h.workspace("site", &[]);
    h.workspace("one", &[(&pid('a'), "site", &f), (&pid('b'), "both", &f), (&pid('c'), "both", &f)]);
    let l = h.list(&[], 200, &[]);
    let said: Vec<(&str, Option<&str>)> = l.lines.iter().map(|x| (x.name.as_str(), x.under.as_deref())).collect();
    assert_eq!((said[2], said[3]), (("site", Some("site")), ("site", Some("work"))));
    assert_ne!(said[0], said[1]);
}

/// AC-A6-4: what cannot be opened says why, and what cannot be read is one line; a link and a damaged file are never read.
#[test]
fn spec_151_ac_a6_4_a_line_that_cannot_open_says_why() {
    let h = Home::new();
    let (held, dup) = (h.folder("held"), h.folder("dup"));
    std::fs::write(held.join(".delphi-project"), "not a marker").unwrap();
    let one = h.workspace("one", &[(&pid('a'), "gone", Path::new("/nowhere/at/all")), (&pid('b'), "held", &held), (&pid('c'), "fine", &h.folder("fine")), (&pid('d'), "dup", &dup), (&pid('e'), "dup two", &dup)]);
    let bad = h.workspace("bad", &[]);
    std::fs::write(h.path().join("workspaces/bad/local/projects.json"), "{not json").unwrap();
    h.workspace("link", &[]);
    std::os::unix::fs::symlink(h.path().join("workspaces/one/local/projects.json"), h.path().join("workspaces/link/local/projects.json")).unwrap();
    h.workspace("big", &[]);
    std::fs::File::create(h.path().join("workspaces/big/local/projects.json")).unwrap().set_len(LIST_BYTES_MAX + 1).unwrap();
    let l = h.list(&[found(&one, locate::State::Stopped, json!(null))], 200, &[]);
    let said: Vec<(&str, Option<&str>, Option<&str>)> = l.lines.iter().map(|x| (x.name.as_str(), x.status, x.reason)).collect();
    assert_eq!(said, [
        ("bad", Some(UNREADABLE), Some("list_unreadable")), ("big", Some(UNREADABLE), Some("list_unreadable")), ("dup", Some(ON_HOLD), Some("not_usable")), ("dup two", Some(ON_HOLD), Some("not_usable")),
        ("fine", Some(CRASHED), None), ("gone", Some(NO_FOLDER), Some("folder_missing")), ("held", Some(ON_HOLD), Some("on_hold")), ("link", Some(UNREADABLE), Some("list_unreadable")),
    ]);
    // Without a paired key every other line says so, a crash included.
    let unpaired = lines(&h.path(), h.uid(), &With { found: &[], paired: false, keep: &[], max: 200 });
    assert_eq!(unpaired.lines.iter().filter(|l| l.status == Some(NOT_PAIRED)).count(), 1);
    // The pick is judged again, in the same words.
    let at = |rest: &str| target(&h.path(), h.uid(), rest).unwrap_err();
    assert_eq!([at(&format!("{one}/{}", pid('a'))), at(&format!("{one}/{}", pid('b'))), at(&format!("{one}/{}", pid('d'))), at(&format!("{bad}/")), at(&format!("{one}/{}", pid('f'))), at("../x/"), at(&format!("{one}/default"))],
        ["folder_missing", "on_hold", "not_usable", "list_unreadable", "unregistered", "unregistered", "unregistered"]);
}

/// AC-A6-16: past the limit, the current and the waiting ones are listed, and the count of the rest is right.
#[test]
fn spec_151_ac_a6_16_the_limit_keeps_the_current_and_the_waiting_and_counts_the_rest() {
    let h = Home::new();
    let ids: Vec<String> = (0..30).map(|i| format!("{i:032x}")).collect();
    let folders: Vec<PathBuf> = (0..30).map(|i| h.folder(&format!("p{i:02}"))).collect();
    let names: Vec<String> = (0..30).map(|i| format!("p{i:02}")).collect();
    let rows: Vec<(&str, &str, &Path)> = (0..30).map(|i| (ids[i].as_str(), names[i].as_str(), folders[i].as_path())).collect();
    let one = h.workspace("one", &rows);
    h.workspace("two", &[]);
    let f = found(&one, locate::State::Running, json!({"projects": {(ids[27].clone()): 120}, "no_project": 0}));
    let l = h.list(std::slice::from_ref(&f), 5, &[format!("{one}/{}", ids[29])]);
    assert_eq!(l.lines.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["p00", "p01", "p02", "p27", "p29"]);
    assert_eq!((l.more, l.lines[3].waiting), (26, Some(120)));
    // More waiting ones than the limit: all of them, and nothing else.
    let all: serde_json::Map<String, Value> = ids[..8].iter().map(|i| (i.clone(), json!(1))).collect();
    let l = h.list(&[found(&one, locate::State::Running, json!({"projects": all, "no_project": 0}))], 5, &[]);
    assert_eq!((l.lines.len(), l.more), (8, 23));
}

/// Item 7: the last pick is kept in the app's own folder, as ids and the name it had, and a file that is not the app's is no pick.
#[test]
fn spec_151_the_last_pick_is_kept_and_a_damaged_file_is_none() {
    let h = Home::new();
    assert_eq!(last(&h.path()), None);
    let mut t = Target { hash: "aaaaaaaaaaaa".into(), workspace: "one".into(), project: Some(pid('a')), cards_only: false };
    remember(&h.path(), &t, "har\u{7}bour").unwrap();
    assert_eq!(last(&h.path()), Some(Last { key: format!("aaaaaaaaaaaa/{}", pid('a')), name: "harbour".into() }));
    // One opened only to answer approvals is not a pick to come back to.
    t.cards_only = true;
    remember(&h.path(), &t, "one").unwrap();
    assert_eq!(last(&h.path()).unwrap().name, "harbour");
    (t.cards_only, t.project) = (false, None);
    remember(&h.path(), &t, "one").unwrap();
    let file = h.path().join("app/last-pick.json");
    assert_eq!((last(&h.path()).unwrap().key.as_str(), std::fs::metadata(&file).unwrap().permissions().mode() & 0o777), ("aaaaaaaaaaaa/", 0o600));
    for bad in ["", "[]", "{\"version\":2}", "{\"version\":1,\"workspace\":\"../x\"}", "{\"version\":1,\"workspace\":\"aaaaaaaaaaaa\",\"project\":\"../y\"}"] {
        std::fs::write(&file, bad).unwrap();
        assert_eq!(last(&h.path()), None, "{bad}");
    }
}

/// A daemon for tests: its presence file, a narrator socket that says hello as that daemon, and an app socket that takes any signature,
/// names `methods`, and answers `app.project_open` with `reply`. What the app socket was asked, in order.
struct Fake {
    seen: Arc<Mutex<Vec<Value>>>,
}

fn serve(path: &Path, greet: bool, answer: impl Fn(&Value) -> Value + Send + Sync + 'static) {
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path).unwrap();
    let answer = Arc::new(answer);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let answer = answer.clone();
            std::thread::spawn(move || {
                let mut out = stream.try_clone().unwrap();
                if greet {
                    let _ = writeln!(out, "{}", json!({"jsonrpc": "2.0", "method": "app.challenge", "params": {"nonce": "1".repeat(64), "instance": INSTANCE, "protocol_version": 1}}));
                }
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    let req: Value = serde_json::from_str(&line).unwrap();
                    let mut said = answer(&req);
                    said["jsonrpc"] = json!("2.0");
                    said["id"] = req["id"].clone();
                    if writeln!(out, "{said}").is_err() {
                        return;
                    }
                }
            });
        }
    });
}

impl Fake {
    fn start(home: &Path, hash: &str, grants: Value, methods: Value, reply: Value) -> Fake {
        locate::write_presence(home, hash, INSTANCE, 1, "w");
        let run = home.join("run");
        serve(&run.join(format!("{hash}.narrator.sock")), false, |r| match r["method"].as_str().unwrap() {
            "auth.issue" => json!({"result": {"token": "t", "scope": "narrator"}}),
            "hello" => json!({"result": {"protocol_version": 1, "binary_version": "0.7.6", "scope": "narrator", "pid": 1, "instance": INSTANCE}}),
            "observe.state" => json!({"result": {"waiting": {"projects": {(pid('a')): 2}, "no_project": 0}}}),
            m => json!({"result": {"echo": m}}),
        });
        let seen: Arc<Mutex<Vec<Value>>> = Arc::default();
        let log = seen.clone();
        serve(&run.join(format!("{hash}.app.sock")), true, move |r| {
            log.lock().unwrap().push(r.clone());
            match r["method"].as_str().unwrap() {
                "app.hello" => json!({"result": {"protocol_version": 1, "scope": "app", "name": NAME, "grants": grants, "methods": methods}}),
                "app.project_open" => reply.clone(),
                "app.pair" => json!({"result": {"name": NAME, "grants": grants}}),
                m => json!({"result": {"echo": m}}),
            }
        });
        Fake { seen }
    }
    fn asked(&self) -> Vec<String> {
        self.seen.lock().unwrap().iter().map(|r| r["method"].as_str().unwrap().to_string()).filter(|m| m != "app.hello").collect()
    }
}

fn all_methods() -> Value {
    json!(["app.project_open", "app.task_cancel"])
}
fn opened(id: &str) -> Value {
    json!({"result": {"project_id": id, "mission_id": "m-one", "budget": {}, "recovery": null}})
}
fn never(_: &str) -> Result<String, String> {
    panic!("nothing may be started")
}

/// AC-A6-5: a pick with no daemon calls the start once with its workspace, then opens the project; another project of a running one starts
/// nothing; and the window's own connection is not touched by any of it.
#[test]
fn spec_151_ac_a6_5_a_pick_starts_once_and_opens() {
    let h = Home::new();
    h.pair();
    let (home, uid, a) = (h.path(), h.uid(), pid('a'));
    let hash = h.workspace("one", &[(&a, "harbour", &h.folder("harbour"))]);
    let at = Place { home: &home, uid };
    let key = format!("{hash}/{a}");
    let bridge = h.bridge();
    bridge.hold();
    // Opening the app and a reconnect start nothing.
    assert_eq!(open(&bridge, &at, &key, false, &never).unwrap_err().refused, "not_running");
    let (starts, fake) = (AtomicUsize::new(0), Mutex::new(None));
    let starter = |name: &str| {
        assert_eq!(name, "one");
        starts.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(200));
        *fake.lock().unwrap() = Some(Fake::start(&home, &hash, json!(["read", "control"]), all_methods(), opened(&a)));
        Ok("ready".to_string())
    };
    // Two picks at once in one workspace: one start.
    let (one, two) = std::thread::scope(|s| {
        let x = s.spawn(|| open(&bridge, &at, &key, true, &starter));
        let y = s.spawn(|| open(&bridge, &at, &key, true, &starter));
        (x.join().unwrap().unwrap(), y.join().unwrap().unwrap())
    });
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    assert_eq!(one, Opened { hash: hash.clone(), project: Some(a.clone()), mission: Some("m-one".into()), cards_only: false, unpaired: false, no_control: None, passed_over: false });
    assert_eq!(one, two);
    assert_eq!(open(&bridge, &at, &key, true, &never).unwrap(), one, "it runs now");
    let seen = fake.lock().unwrap().as_ref().unwrap().seen.lock().unwrap().clone();
    assert!(seen.iter().filter(|r| r["method"] == "app.project_open").all(|r| r["params"] == json!({"project_id": a})));
    assert!(bridge.held() && bridge.current().is_none(), "nothing was shown");
}

/// AC-A6-5: what is refused starts nothing; a start that fails and a project refused after a good start each say why.
#[test]
fn spec_151_ac_a6_5_a_refusal_says_its_word_and_changes_nothing() {
    let h = Home::new();
    let (home, uid) = (h.path(), h.uid());
    let held = h.folder("held");
    std::fs::write(held.join(".delphi-project"), "damaged").unwrap();
    let (a, b) = (pid('a'), pid('b'));
    let hash = h.workspace("one", &[(&a, "harbour", &h.folder("harbour")), (&b, "held", &held)]);
    let at = Place { home: &home, uid };
    let bridge = h.bridge();
    let word = |key: &str, start: &dyn Fn(&str) -> Result<String, String>| open(&bridge, &at, key, true, start).unwrap_err();
    let (fine, on_hold) = (format!("{hash}/{a}"), format!("{hash}/{b}"));
    // No key: nothing is started.
    assert_eq!(word(&fine, &never).refused, "not_paired");
    h.pair();
    assert_eq!(word(&on_hold, &never).refused, "on_hold");
    assert_eq!(word(&fine, &|_| Err("no room on the disk".into())), Refused { refused: "start_failed", detail: "no room on the disk".into(), key: None });
    assert_eq!(word(&fine, &|_| Ok("said ready".into())).refused, "start_failed", "it said so, and nothing answers");
    // Refused once it runs: the daemon's word; any other error keeps its message.
    for (data, want) in [(json!({"reason": "folder_missing"}), "folder_missing"), (json!({"reason": "else"}), "refused")] {
        let _f = Fake::start(&home, &hash, json!(["control"]), all_methods(), json!({"error": {"code": -32010, "message": "why", "data": data}}));
        let got = word(&fine, &never);
        assert_eq!((got.refused, got.detail.contains("why")), (want, true));
    }
    // An answer for another project, or without a mission, opens nothing.
    for reply in [opened(&b), json!({"result": {"project_id": a, "mission_id": "../m"}})] {
        let _f = Fake::start(&home, &hash, json!(["control"]), all_methods(), reply);
        assert_eq!(word(&fine, &never).refused, "refused");
    }
    // Without `control`: the project to read, no mission, and the key's name for the one command (138b §21.2 item 2).
    let f = Fake::start(&home, &hash, json!(["read"]), all_methods(), opened(&a));
    let got = open(&bridge, &at, &fine, true, &never).unwrap();
    assert_eq!((got.project.as_deref(), got.mission, got.no_control.as_deref()), (Some(&*a), None, Some(NAME)));
    assert!(f.asked().is_empty());
    assert!(stop_everything(&bridge, &at, &fine).is_err());
    assert!(f.asked().is_empty());
}

/// Spec 138b §22.1 item 4: an older Delphi is told apart by its hello, is asked to open nothing, and its Stop all is `all` alone; one that
/// opens projects is never sent that form from here.
#[test]
fn spec_138b_22_1_an_older_delphi_opens_no_project_and_can_be_stopped() {
    let h = Home::new();
    h.pair();
    let (home, uid, a) = (h.path(), h.uid(), pid('a'));
    let hash = h.workspace("one", &[(&a, "harbour", &h.folder("harbour"))]);
    let at = Place { home: &home, uid };
    let key = format!("{hash}/{a}");
    let bridge = h.bridge();
    let f = Fake::start(&home, &hash, json!(["read", "control"]), json!(["app.task_cancel"]), json!({}));
    assert_eq!(open(&bridge, &at, &key, true, &never).unwrap_err().refused, "older");
    assert!(f.asked().is_empty());
    stop_everything(&bridge, &at, &key).unwrap();
    assert_eq!(f.seen.lock().unwrap().last().unwrap()["params"], json!({"all": true}));
    let new = Fake::start(&home, &hash, json!(["read", "control"]), all_methods(), opened(&a));
    assert!(stop_everything(&bridge, &at, &key).is_err());
    assert!(new.asked().is_empty());
}

/// Spec 138b §23.2: the daemon's word that it passed over a conversation it could not read reaches the window.
#[test]
fn spec_138b_a10_a_conversation_that_was_passed_over_is_told() {
    let h = Home::new();
    h.pair();
    let (home, uid, a) = (h.path(), h.uid(), pid('a'));
    let hash = h.workspace("one", &[(&a, "harbour", &h.folder("harbour"))]);
    let (at, bridge) = (Place { home: &home, uid }, h.bridge());
    for (said, want) in [(json!(true), true), (json!(false), false), (Value::Null, false)] {
        let mut reply = opened(&a);
        reply["result"]["passed_over"] = said;
        let _f = Fake::start(&home, &hash, json!(["read", "control"]), all_methods(), reply);
        let got = open(&bridge, &at, &format!("{hash}/{a}"), true, &never).unwrap();
        assert_eq!((got.mission.as_deref(), got.passed_over), (Some("m-one"), want));
    }
}

/// Items 1 and 7: a workspace with no project is opened by itself; one that has projects only for its approvals; one this app has no key
/// for is shown only to be paired.
#[test]
fn spec_151_a_workspace_by_itself_names_no_mission() {
    let h = Home::new();
    let (home, uid) = (h.path(), h.uid());
    let (plain, one) = (h.workspace("notes", &[]), h.workspace("one", &[(&pid('a'), "harbour", &h.folder("harbour"))]));
    let at = Place { home: &home, uid };
    let bridge = h.bridge();
    let (f, g) = (Fake::start(&home, &plain, json!(["control"]), all_methods(), json!({})), Fake::start(&home, &one, json!(["control"]), all_methods(), json!({})));
    let o = open(&bridge, &at, &format!("{one}/{}", pid('a')), true, &never).unwrap();
    assert_eq!((o.unpaired, o.mission), (true, None));
    h.pair();
    let o = open(&bridge, &at, &format!("{plain}/"), true, &never).unwrap();
    assert_eq!((o.mission, o.cards_only, o.unpaired), (None, false, false));
    let o = open(&bridge, &at, &format!("{one}/"), true, &never).unwrap();
    assert_eq!((o.mission, o.cards_only), (None, true));
    assert!(f.asked().is_empty() && g.asked().is_empty());
}

#[derive(Default)]
struct Said(Mutex<Vec<Conn>>);
impl Sink for Said {
    fn conn(&self, c: &Conn) {
        self.0.lock().unwrap().push(c.clone());
    }
    fn events(&self, _: &str, _: Vec<Value>) {}
    fn frame(&self, _: &str, _: Value) {}
    fn resync(&self) {}
}
impl Said {
    fn until(&self, what: impl Fn(&Conn) -> bool) -> Conn {
        for _ in 0..400 {
            if let Some(c) = self.0.lock().unwrap().iter().find(|c| what(c)) {
                return c.clone();
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("never said: {:?}", self.0.lock().unwrap());
    }
}

/// Item 6: an attached Delphi that goes away is looked for at first; then it was stopped (its file is gone) or it crashed (the file is
/// there), and the bridge stops looking. One that is only slow to come back is attached to again.
#[test]
fn spec_151_a_stop_and_a_crash_end_the_reconnecting() {
    for (file_stays, want) in [(false, "stopped"), (true, "crashed")] {
        let h = Home::new();
        let hash = "aaaaaaaaaaaa";
        locate::write_presence(&h.path(), hash, INSTANCE, 1, "w");
        let sock = h.path().join("run").join(format!("{hash}.narrator.sock"));
        let bridge = h.bridge();
        bridge.gone_after(Duration::from_millis(300));
        bridge.hold();
        let said: Arc<Said> = Arc::default();
        let (b, s) = (bridge.clone(), said.clone());
        std::thread::spawn(move || b.run(s));
        said.until(|c| c.detail == crate::bridge::NOTHING_OPEN);
        // Its socket is there and nobody listens on it: as after a crash.
        drop(UnixListener::bind(&sock).unwrap());
        let mut f = found(hash, locate::State::Running, json!(null));
        f.narrator_socket = sock.clone();
        assert!(bridge.adopt(1, &f, |_| json!({"roles": {}})));
        let lost = said.until(|c| c.detail == crate::bridge::RECONNECTING);
        assert!(!lost.technical.is_empty() && lost.gone.is_none());
        if !file_stays {
            std::fs::remove_file(h.path().join("run").join(format!("{hash}.json"))).unwrap();
        }
        assert_eq!(said.until(|c| c.gone.is_some()).gone, Some(want));
        std::thread::sleep(Duration::from_millis(300));
        assert!(bridge.held() && bridge.conn().gone == Some(want), "it stays said, and nothing is looked for");
        bridge.stop();
    }
}

/// AC-A6-5: picks one after the other. A pick made earlier that is ready later changes nothing, and what the window is told about it is not
/// even looked up.
#[test]
fn spec_151_ac_a6_5_a_late_pick_never_replaces_a_newer_one() {
    let h = Home::new();
    let bridge = h.bridge();
    let at = |hash: &str| Found { narrator_socket: h.path().join("run").join(format!("{hash}.narrator.sock")), ..found(hash, locate::State::Running, json!(null)) };
    let (a, b) = (at("aaaaaaaaaaaa"), at("bbbbbbbbbbbb"));
    assert!(bridge.adopt(2, &b, |f| json!({"workspace_name": f.hash})));
    assert!(!bridge.adopt(1, &a, |_| panic!("too late")));
    assert_eq!(bridge.target_name().as_deref(), Some("bbbbbbbbbbbb"));
    // The slow half of an earlier one still under way is waited for, and then replaced.
    std::thread::scope(|s| {
        s.spawn(|| assert!(bridge.adopt(3, &a, |f| { std::thread::sleep(Duration::from_millis(200)); json!({"workspace_name": f.hash}) })));
        std::thread::sleep(Duration::from_millis(50));
        assert!(bridge.adopt(4, &b, |f| json!({"workspace_name": f.hash})));
    });
    assert_eq!(bridge.target_name().as_deref(), Some("bbbbbbbbbbbb"));
}

/// A Found the bridge can be pointed at.
fn at(h: &Home, hash: &str) -> Found {
    Found { narrator_socket: h.path().join("run").join(format!("{hash}.narrator.sock")), ..found(hash, locate::State::Running, json!(null)) }
}

/// A read that was asked of one Delphi and answered after the window went to another is kept for neither, and says nowhere it is from; what
/// one workspace's cache holds is never given while the window is on its way to another.
#[test]
fn spec_151_a_read_that_outlives_a_pick_is_not_kept_as_the_new_ones() {
    let h = Home::new();
    h.pair();
    let bridge = h.bridge();
    let cache = Arc::new(crate::cache::AppCache::new(Some(h.path().join("cache"))));
    bridge.set_cache(cache.clone());
    let (a, b) = ("aaaaaaaaaaaa", "bbbbbbbbbbbb");
    let view = json!([{"approval_id": "ap_1", "cache_private": false, "summary": "of a"}]);
    assert!(bridge.adopt(1, &at(&h, a), |_| json!({})));
    assert_eq!(bridge.read_at(|| 7), (7, Some(a.to_string())));
    assert_eq!(crate::kept(&bridge, "read:approvals".into(), || Ok(view.clone())), Ok(view.clone()));
    assert_eq!(cache.get("read:approvals"), Some(view.clone()), "one that stays is kept");
    // Not connected: the cache answers, for the workspace the window shows.
    assert_eq!(crate::kept(&bridge, "read:approvals".into(), || Err("not connected".into())), Ok(view.clone()));

    let slow = || {
        assert!(bridge.adopt(2, &at(&h, b), |_| json!({})));
        Ok(view.clone())
    };
    assert_eq!(crate::kept(&bridge, "read:approvals".into(), slow), Ok(view.clone()));
    bridge.select_cache();
    assert_eq!(cache.get("read:approvals"), None, "it is not the new one's");
    assert_eq!(crate::kept(&bridge, "read:approvals".into(), || Err("not connected".into())), Err("not connected".to_string()));
    assert_eq!(bridge.read_at(|| bridge.adopt(3, &at(&h, a), |_| json!({}))), (true, None));
}

/// AC-A6-16: the project that is open, one that waits and the last pick are there however many folders the home has, and can be picked.
#[test]
fn spec_151_ac_a6_16_a_folder_past_the_limit_is_read_when_it_is_open_or_waits() {
    let h = Home::new();
    for i in 0..FOLDERS_MAX {
        let dir = h.path().join(format!("workspaces/w{i:04}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "").unwrap();
    }
    let one = |ws: &str, c: char| (h.workspace(ws, &[(&pid(c), ws, &h.folder(ws))]), pid(c));
    let ((open, o), (waits, w), (_, _)) = (one("x-open", 'a'), one("y-waits", 'b'), one("z-rest", 'c'));
    let key = format!("{open}/{o}");
    let l = h.list(&[found(&waits, locate::State::Running, json!({"projects": {(w.clone()): 2}, "no_project": 0}))], 200, std::slice::from_ref(&key));
    let names: Vec<&str> = l.lines.iter().map(|x| x.name.as_str()).collect();
    assert!(names.contains(&"x-open") && names.contains(&"y-waits") && !names.contains(&"z-rest"), "{names:?}");
    assert_eq!((l.lines.len(), l.more), (200, FOLDERS_MAX + 3 - 200));
    assert_eq!(target(&h.path(), h.uid(), &key).map(|t| t.workspace), Ok("x-open".to_string()));
}

/// §14.6 item 1: the list is read from the file that was checked: a link put in its place between the two is never followed.
#[test]
fn spec_151_a_list_is_read_from_the_file_that_was_checked() {
    let h = Home::new();
    h.workspace("one", &[(&pid('a'), "mine", &h.folder("mine"))]);
    let list = h.path().join("workspaces/one/local/projects.json");
    let mine = std::fs::read(&list).unwrap();
    let other = h.t.path().join("other.json");
    std::fs::write(&other, json!({"schema": 1, "projects": {(pid('b')): {"project_id": pid('b'), "root": h.folder("theirs"), "display_name": "theirs"}}}).to_string()).unwrap();
    let stop = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let (link, file) = (list.with_extension("link"), list.with_extension("file"));
            while !stop.load(Ordering::SeqCst) {
                std::fs::write(&file, &mine).unwrap();
                std::fs::rename(&file, &list).unwrap();
                std::os::unix::fs::symlink(&other, &link).unwrap();
                std::fs::rename(&link, &list).unwrap();
            }
        });
        let seen = (0..4000).map(|_| h.list(&[], 200, &[])).find(|l| l.lines.iter().any(|x| x.name == "theirs"));
        stop.store(true, Ordering::SeqCst);
        assert_eq!(seen.map(|l| shown(&l)), None);
    });
}

/// §14.6 item 7: the ticket may be waited for two seconds, and the last project opens by itself meanwhile: the start does not undo it. The
/// bridge is held before the window can reach it at all.
#[test]
fn spec_151_a_pick_made_before_the_ticket_was_read_is_not_undone() {
    let h = Home::new();
    let bridge = h.bridge();
    bridge.hold();
    assert!(bridge.adopt(1, &at(&h, "aaaaaaaaaaaa"), |f| json!({"workspace_name": f.hash})));
    crate::launch(&bridge, None);
    assert!(!bridge.held());
    let setup = include_str!("lib.rs").split(".setup(|app| {").nth(1).unwrap();
    let (held, managed, started) = (setup.find("bridge.hold();").unwrap(), setup.find("app.manage(bridge.clone())").unwrap(), setup.find("launch(&bridge").unwrap());
    assert!(held < managed && managed < started);
}

/// The app's start, in a process of its own, since what is tested is what its environment does: [`crate::launch`] and the first read of the
/// list, written to the file named. Run by the test below only.
#[test]
#[ignore = "run by spec_151_ac_a6_18 in a process of its own"]
fn a_start_of_the_app() {
    let Some(out) = std::env::var_os("S13_OUT") else { return };
    let home = locate::delphi_home().unwrap();
    let bridge = Bridge::with_keys("9.9.9", Box::new(|| None), Box::new(FileStore::under(&home)));
    bridge.hold();
    crate::launch(&bridge, std::env::var("S13_TICKET").ok());
    let mut said = serde_json::to_value(crate::projects_of(&bridge, true, None).unwrap()).unwrap();
    // "not paired" goes once the app is paired, which is what a ticket is for.
    for l in said["lines"].as_array_mut().unwrap().iter_mut().filter(|l| l["reason"] == "not_paired") {
        (l["status"], l["reason"]) = (Value::Null, Value::Null);
    }
    said["paired"] = json!(bridge.has_key());
    said["ticket"] = json!(bridge.has_ticket());
    std::fs::write(out, said.to_string()).unwrap();
}

/// AC-A6-18: however the app is opened, with a ticket or without, the list, the counts, the project that opens and the line with the focus
/// (both are the last pick's) are the same, and without a ticket no process starts. With one the app pairs at the daemon that gave it.
#[test]
fn spec_151_ac_a6_18_what_a_terminal_names_changes_nothing_but_whose_ticket_it_is() {
    let h = Home::new();
    let [a, b, c] = ["a", "b", "c"].map(|f| h.folder(f));
    let one = h.workspace("one", &[(&pid('a'), "atlas", &a), (&pid('b'), "site", &b)]);
    let two = h.workspace("two", &[(&pid('a'), "tides", &c)]);
    let daemons = [&one, &two].map(|hash| Fake::start(&h.path(), hash, json!(["read"]), all_methods(), opened("x")));
    remember(&h.path(), &target(&h.path(), h.uid(), &format!("{one}/{}", pid('b'))).unwrap(), "site").unwrap();
    // The `delphi` the app would ask: it notes that it was run, and names the sockets of the workspace it was asked about.
    let (exe, ran, out) = (h.t.path().join("delphi"), h.t.path().join("ran"), h.t.path().join("out.json"));
    let run = h.path().join("run");
    std::fs::write(&exe, format!("#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$4\" in one) h={one};; two) h={two};; *) h=000000000000;; esac\nprintf '{{\"narrator_socket\":\"%s/%s.narrator.sock\",\"app_socket\":\"%s/%s.app.sock\"}}' '{r}' $h '{r}' $h\n", ran.display(), r = run.display())).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let start = |workspace: Option<&str>, ticket: bool| -> Value {
        let _ = (std::fs::remove_file(&out), std::fs::remove_file(&ran), std::fs::remove_file(FileStore::under(&h.path()).path()));
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "projects_tests::a_start_of_the_app", "--ignored"]).env_remove("DELPHI_WORKSPACE").env_remove("S13_TICKET");
        cmd.env("HOME", h.t.path()).env("DELPHI_HOME", h.path()).env("DELPHI_EXE", &exe).env("S13_OUT", &out);
        if let Some(w) = workspace {
            cmd.env("DELPHI_WORKSPACE", w);
        }
        if ticket {
            cmd.env("S13_TICKET", "7a".repeat(32));
        }
        assert!(cmd.output().unwrap().status.success());
        serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap()
    };
    let paired_at = || daemons.iter().map(|d| d.asked().iter().filter(|m| *m == "app.pair").count()).collect::<Vec<_>>();
    let plain = start(None, false);
    let names: Vec<(&str, u64)> = plain["lines"].as_array().unwrap().iter().map(|l| (l["name"].as_str().unwrap(), l["waiting"].as_u64().unwrap())).collect();
    assert_eq!((names, &plain["more"], &plain["last"]["name"], &plain["held"], &plain["current"]), (vec![("atlas", 2), ("site", 0), ("tides", 2)], &json!(0), &json!("site"), &json!(true), &Value::Null));
    for (ticket, workspace, pairs) in [
        (false, Some(""), None), (false, Some("one"), None), (false, Some("two"), None), (false, Some("unknown"), None),
        (true, None, None), (true, Some(""), None), (true, Some("one"), Some(0)), (true, Some("two"), Some(1)), (true, Some("unknown"), None),
    ] {
        let before = paired_at();
        let mut said = start(workspace, ticket);
        let at = format!("DELPHI_WORKSPACE {workspace:?}, ticket: {ticket}");
        assert_eq!(said["paired"].take(), json!(pairs.is_some()), "{at}");
        assert_eq!(said["ticket"].take(), json!(false), "{at}: one that could not be used where it is from is not kept for another daemon");
        assert_eq!(said, json!({"paired": null, "ticket": null, "lines": plain["lines"], "more": plain["more"], "last": plain["last"], "held": plain["held"], "current": plain["current"], "program": plain["program"]}), "{at}");
        assert_eq!(ran.exists(), ticket, "{at}: a process is started to ask whose ticket it is, and for nothing else");
        let gained: Vec<usize> = paired_at().iter().zip(before).map(|(now, was)| now - was).collect();
        assert_eq!(gained, [usize::from(pairs == Some(0)), usize::from(pairs == Some(1))], "{at}: paired where the ticket is from");
    }
    assert!(daemons.iter().all(|d| !d.asked().iter().any(|m| m == "app.project_open")), "no project is opened by any of it");
}
