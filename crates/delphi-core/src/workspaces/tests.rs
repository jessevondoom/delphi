use super::*;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;

const FIXTURE: &str = include_str!("../workspaces.fixture.json");

fn uid() -> u32 {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() }
}

/// A narrator socket that answers `auth.issue`, `hello` (with `pid`, and no instance) and `observe.state` with `state`.
fn fake(path: &Path, pid: u64, state: Value) {
    let listener = UnixListener::bind(path).unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let state = state.clone();
            std::thread::spawn(move || {
                let mut out = stream.try_clone().unwrap();
                for line in BufReader::new(stream).lines() {
                    let Ok(line) = line else { return };
                    let req: Value = serde_json::from_str(&line).unwrap();
                    let result = match req["method"].as_str().unwrap() {
                        "auth.issue" => json!({"token": "t", "scope": "narrator"}),
                        "hello" => {
                            json!({"protocol_version": 1, "binary_version": "0.6.5", "scope": "narrator", "pid": pid})
                        }
                        "observe.state" => state.clone(),
                        m => json!({"echo": m}),
                    };
                    if writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": req["id"], "result": result})).is_err() {
                        return;
                    }
                }
            });
        }
    });
}

/// A daemon of `workspace` in `home`: a presence file and, unless `stale`, a narrator socket answering with `state`.
fn daemon(home: &Path, workspace: &Path, pid: u32, state: Option<Value>, started_from: Option<&str>) {
    let l = crate::spawn::layout(home, workspace).unwrap();
    crate::spawn::ensure_run_dir(&l.run_dir).unwrap();
    let canon = std::fs::canonicalize(workspace).unwrap();
    let mut p = presence::Presence::new(&l, "0123456789abcdef0123456789abcdef", "0.6.5", &canon, home);
    p.pid = pid;
    p.started_from = started_from.map(String::from);
    std::fs::write(&l.presence, serde_json::to_string(&p).unwrap()).unwrap();
    std::fs::set_permissions(&l.presence, std::fs::Permissions::from_mode(0o600)).unwrap();
    if let Some(state) = state {
        fake(&l.narrator_sock, pid as u64, state);
    }
}

fn workspace(root: &Path, name: &str) -> PathBuf {
    let d = root.join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("config.toml"), "").unwrap();
    d
}

/// Build the shared fixture home (`workspaces.fixture.json`) under `tmp`; returns the home.
fn build_fixture(tmp: &Path, fx: &Value) -> PathBuf {
    let home = tmp.join("home");
    let root = home.join("workspaces");
    std::fs::create_dir_all(&root).unwrap();
    let mut pid = 40_000;
    let mut add_daemon = |ws: &Path, d: &Value| {
        pid += 1;
        let state = (!d["stale"].as_bool().unwrap_or(false)).then(|| d["state"].clone());
        daemon(&home, ws, pid, state, d["started_from"].as_str());
    };
    for e in fx["entries"].as_array().unwrap() {
        let name = e["name"].as_str().unwrap();
        let path = root.join(name);
        match e["kind"].as_str().unwrap() {
            "workspace" => {
                workspace(&root, name);
            }
            "link" => {
                let real = workspace(tmp, "linked-target");
                std::os::unix::fs::symlink(real, &path).unwrap();
            }
            "file" => std::fs::write(&path, "").unwrap(),
            "no-config" => std::fs::create_dir_all(&path).unwrap(),
            "config-dir" => std::fs::create_dir_all(path.join("config.toml")).unwrap(),
            "config-link" => {
                std::fs::create_dir_all(&path).unwrap();
                std::fs::write(tmp.join("elsewhere.toml"), "").unwrap();
                std::os::unix::fs::symlink(tmp.join("elsewhere.toml"), path.join("config.toml")).unwrap();
            }
            k => panic!("unknown kind {k}"),
        }
        if e["daemon"].is_object() {
            add_daemon(&path, &e["daemon"]);
        }
    }
    let n = &fx["numbered"];
    for i in 0..n["count"].as_u64().unwrap() {
        workspace(&root, &format!("{}{i:02}", n["prefix"].as_str().unwrap()));
    }
    let o = &fx["outside"];
    let outside = tmp.join(o["name"].as_str().unwrap());
    std::fs::create_dir_all(&outside).unwrap();
    add_daemon(&outside, &o["daemon"]);
    home
}

/// The entries as the fixture writes them: paths and the home replaced by `<home>` and `<tmp>`.
fn normalized(l: &Listing, tmp: &Path, home: &Path) -> Vec<Value> {
    let canon_tmp = std::fs::canonicalize(tmp).unwrap();
    let fix = |s: &str| s.replace(&*home.to_string_lossy(), "<home>").replace(&*canon_tmp.to_string_lossy(), "<tmp>").replace(&*tmp.to_string_lossy(), "<tmp>");
    l.workspaces.iter().map(|e| json!({"name": e.name, "state": e.state, "needs_you": e.needs_you, "version": e.version, "started_from": e.started_from, "path": fix(&e.path), "command": e.command.as_deref().map(fix)})).collect()
}

/// The full expected list: the fixture's named entries, then the numbered ones.
fn expected(fx: &Value) -> Vec<Value> {
    let mut v: Vec<Value> = fx["expected"].as_array().unwrap().clone();
    let prefix = fx["numbered"]["prefix"].as_str().unwrap();
    for i in 0..fx["expected_numbered"]["count"].as_u64().unwrap() {
        let name = format!("{prefix}{i:02}");
        v.push(json!({"name": name, "state": fx["expected_numbered"]["state"], "needs_you": null, "version": null, "started_from": null, "path": format!("<home>/workspaces/{name}"), "command": format!("delphi --workspace {name} --home <home>")}));
    }
    v
}

#[test]
fn specs_136_ac_7_the_list_of_the_shared_fixture_home_is_the_expected_one() {
    let fx: Value = serde_json::from_str(FIXTURE).unwrap();
    let t = tempfile::tempdir().unwrap();
    let home = build_fixture(t.path(), &fx);
    let limits = Limits { folders: fx["limit"].as_u64().unwrap() as usize, ..APP_LIMITS };
    let l = list_as(&home, None, uid(), limits);
    assert_eq!(normalized(&l, t.path(), &home), expected(&fx));
    assert_eq!(l.not_shown, fx["not_shown"].as_u64().unwrap() as usize, "the 65th entry is past the limit");
    // The 65th entry is the last numbered one; the link, the file, the folder without config.toml and the two odd config.toml
    // are not listed.
    for skipped in ["w-54", "b-link", "c-file", "d-bare", "e-cfgdir", "e-cfglink"] {
        assert!(!l.workspaces.iter().any(|e| e.name == skipped), "{skipped}");
    }
    // With the command's own limits nothing is cut.
    let all = list_as(&home, None, uid(), CLI_LIMITS);
    assert_eq!(all.not_shown, 0);
    assert!(all.workspaces.iter().any(|e| e.name == "w-54" && e.state == "not running"));
}

#[test]
fn specs_136_ac_7_a_folder_owned_by_another_user_is_skipped() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    workspace(&home.join("workspaces"), "mine");
    let (found, cut) = scan_folders(&home, uid(), 64);
    assert_eq!((found.len(), cut), (1, 0));
    // Scanned as another user, the operator's folder is someone else's, and is skipped.
    let (found, _) = scan_folders(&home, uid().wrapping_add(1), 64);
    assert!(found.is_empty());
    // As root the test can make a folder that really is another user's.
    if uid() == 0 {
        let theirs = workspace(&home.join("workspaces"), "theirs");
        std::os::unix::fs::chown(&theirs, Some(1), None).unwrap();
        let (found, _) = scan_folders(&home, 0, 64);
        assert_eq!(found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["mine"]);
    }
    // No home at all is an empty list, not an error.
    assert_eq!(scan_folders(&t.path().join("none"), uid(), 64), (Vec::new(), 0));
}

#[test]
fn specs_136_ac_10b_started_from_is_shown_only_as_one_of_five_words() {
    for v in presence::STARTED_FROM {
        assert_eq!(presence::started_from_shown(Some(v)), v);
    }
    let long = "launchd".repeat(10);
    for bad in [None, Some(""), Some("cron"), Some("LAUNCHD"), Some("launchd\n"), Some("launchd\u{1b}[31m"), Some(long.as_str()), Some(" launchd")] {
        assert_eq!(presence::started_from_shown(bad), "unknown", "{bad:?}");
    }
    // Through `delphi workspaces`: a daemon writing junk is `unknown`, one writing nothing is `unknown`, and the text output holds
    // no control character from the file.
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let a = workspace(&home.join("workspaces"), "a");
    let b = workspace(&home.join("workspaces"), "b");
    let c = workspace(&home.join("workspaces"), "c");
    daemon(&home, &a, 41_001, Some(json!({"waiting": {"projects": {}, "no_project": 0}})), Some("setsid"));
    daemon(&home, &b, 41_002, Some(json!({"waiting": {"projects": {}, "no_project": 0}})), Some("\u{1b}]0;owned\u{7}"));
    daemon(&home, &c, 41_003, Some(json!({"waiting": {"projects": {}, "no_project": 0}})), None);
    let l = list_as(&home, None, uid(), CLI_LIMITS);
    let got: Vec<(&str, Option<&str>)> = l.workspaces.iter().map(|e| (e.name.as_str(), e.started_from)).collect();
    assert_eq!(got, [("a", Some("setsid")), ("b", Some("unknown")), ("c", Some("unknown"))]);
    assert!(!render(&l).chars().any(|c| c.is_control() && c != '\n'));
}

/// The argument vector `sh -c` gives `text`, with `delphi` replaced by a program that prints each argument on its own line.
fn argv_of(text: &str) -> Vec<String> {
    let rest = text.strip_prefix("delphi ").expect("a command begins with delphi");
    let script = format!("for a in {rest}; do printf '%s\\0' \"$a\"; done");
    let out = std::process::Command::new("/bin/sh").arg("-c").arg(script).output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().split_terminator('\0').map(String::from).collect()
}

#[test]
fn specs_136_ac_16_every_command_reaches_its_workspace_and_home_through_a_shell() {
    let fx: Value = serde_json::from_str(FIXTURE).unwrap();
    let homes = [Path::new("/srv/o/.delphi"), Path::new("/tmp/my home/it's $HOME"), Path::new("/h/-x")];
    let default = Path::new("/srv/o/.delphi");
    let mut names: Vec<String> = fx["entries"].as_array().unwrap().iter().filter(|e| e["kind"] == "workspace").map(|e| e["name"].as_str().unwrap().to_string()).collect();
    names.extend(["research", "a\\b", "x;rm -rf ~", "`id`", "*", "~", "tab\there", "new\nline", "--home"].map(String::from));
    for home in homes {
        for name in &names {
            let sel = presence::selector(name, true, home, Some(default)).unwrap();
            let mut want = vec!["--workspace".to_string(), name.clone()];
            if home != default {
                want.extend(["--home".to_string(), home.to_string_lossy().into_owned()]);
            }
            assert_eq!(argv_of(&format!("delphi {sel}")), want, "{name:?} in {home:?}: {sel}");
        }
    }
    // The default home is not named; a plain name is not quoted; a workspace outside <home>/workspaces/ gets no command.
    assert_eq!(presence::selector("research", true, default, Some(default)).unwrap(), "--workspace research");
    assert_eq!(presence::selector("-dash", true, default, Some(default)).unwrap(), "--workspace '-dash'");
    assert_eq!(presence::selector("research", false, default, Some(default)), None);
    assert_eq!(presence::selector("", true, default, Some(default)), None);
    // With no default home known, the home is always named.
    assert_eq!(presence::selector("r", true, default, None).unwrap(), "--workspace r --home /srv/o/.delphi");
}

/// `specs/138b` §21.2 item 5, AC-A10-6: the list reads each daemon's count of every project, not its open mission's cards; a daemon that does
/// not send it is `not checked`, never `idle` or 0. The app's twin is in `app/src-tauri/src/locate.rs`.
#[test]
fn spec_138b_ac_a10_6_the_list_counts_every_project_s_cards_and_an_older_daemon_is_not_checked() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let root = home.join("workspaces");
    let (a, b) = ("a".repeat(32), "b".repeat(32));
    let states = [
        ("elsewhere", json!({"approvals": {}, "waiting": {"projects": {a.as_str(): 2, b.as_str(): 1}, "no_project": 1}})),
        ("older", json!({"approvals": {"ap_1": {"role": "builder"}}, "agents": {"scout": {"state": "running"}}})),
        ("odd", json!({"waiting": {"projects": {a.as_str(): "2"}, "no_project": 0}})),
    ];
    for (i, (name, state)) in states.iter().enumerate() {
        daemon(&home, &workspace(&root, name), 45_000 + i as u32, Some(state.clone()), None);
    }
    let l = list_as(&home, None, uid(), CLI_LIMITS);
    let mut got: Vec<_> = l.workspaces.iter().map(|e| (e.name.as_str(), e.state, e.needs_you)).collect();
    got.sort();
    assert_eq!(got, [("elsewhere", "needs you", Some(4)), ("odd", "not checked", None), ("older", "not checked", None)]);
}

#[test]
fn specs_136_ac_17a_nothing_unchecked_is_idle_and_the_overflow_line_names_the_count_and_the_command() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let root = home.join("workspaces");
    // 70 workspace folders; the first 10 run, every one of them idle.
    let dirs: Vec<PathBuf> = (0..70).map(|i| workspace(&root, &format!("ws-{i:02}"))).collect();
    for (i, d) in dirs.iter().take(10).enumerate() {
        daemon(&home, d, 42_000 + i as u32, Some(json!({"waiting": {"projects": {}, "no_project": 0}})), Some("launchd"));
    }
    let l = list_as(&home, None, uid(), APP_LIMITS);
    let count = |s: &str| l.workspaces.iter().filter(|e| e.state == s).count();
    assert_eq!((count("idle"), count("not checked"), count("not running")), (8, 2, 54), "{:?}", l.workspaces.iter().map(|e| (&e.name, e.state)).collect::<Vec<_>>());
    for e in l.workspaces.iter().filter(|e| e.state == "not checked") {
        assert_eq!(e.needs_you, None, "waiting work is unknown, not absent");
    }
    // `not checked` sorts after `needs you` and before `working`.
    let first_unchecked = l.workspaces.iter().position(|e| e.state == "not checked").unwrap();
    assert!(l.workspaces[..first_unchecked].iter().all(|e| e.state == "needs you"));
    assert_eq!(l.not_shown, 6);
    let line = l.overflow.clone().unwrap();
    assert!(line.starts_with("6 more not shown") && line.contains("`delphi workspaces`"), "{line}");
    assert!(render(&l).trim_end().ends_with(&line));

    // Run entries past the limit: a folder whose daemon's files were not read is `not checked`, never `not running`.
    let few = Limits { folders: 64, run_entries: 4, summaries: 2 };
    let l = list_as(&home, None, uid(), few);
    let state = |n: &str| l.workspaces.iter().find(|e| e.name == n).unwrap().state;
    let running: Vec<&str> = (0..10).map(|i| state(&format!("ws-{i:02}"))).collect();
    assert_eq!(running.iter().filter(|s| **s == "idle").count(), 2, "{running:?}");
    assert_eq!(running.iter().filter(|s| **s == "not checked").count(), 8, "{running:?}");
    assert_eq!(state("ws-10"), "not running");
    assert_eq!(l.not_shown, 6, "the folders past 64; the daemons past 4 are shown as not checked");
}

#[test]
fn an_empty_home_says_so_and_a_daemon_outside_the_home_is_shown_by_its_path() {
    let t = tempfile::tempdir().unwrap();
    let l = list_as(&t.path().join("home"), None, uid(), CLI_LIMITS);
    assert!(l.workspaces.is_empty() && l.overflow.is_none());
    assert!(render(&l).starts_with("No workspace in "));
    let json = serde_json::to_value(&l).unwrap();
    assert!(json["workspaces"].as_array().unwrap().is_empty());
}

/// Spec 136 §3.4 item 6: a daemon whose presence file is there and whose socket takes the connection but does not answer `hello` in
/// time (a loaded machine) is `not checked`, never `stopped`; one whose socket refuses the connection is `stopped`, as before.
#[test]
fn a_daemon_that_takes_the_connection_but_answers_late_is_not_checked_never_stopped() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let root = home.join("workspaces");
    let busy = workspace(&root, "busy");
    daemon(&home, &busy, 31, None, Some("launchd"));
    let l = crate::spawn::layout(&home, &busy).unwrap();
    // It listens (the kernel takes the connection) and never answers.
    let _late = UnixListener::bind(&l.narrator_sock).unwrap();
    let gone = workspace(&root, "gone");
    daemon(&home, &gone, 32, None, None);
    drop(UnixListener::bind(crate::spawn::layout(&home, &gone).unwrap().narrator_sock).unwrap());

    let listing = list_as(&home, None, uid(), CLI_LIMITS);
    let row = |n: &str| listing.workspaces.iter().find(|e| e.name == n).unwrap().clone();
    let b = row("busy");
    assert_eq!((b.state, b.pid, b.needs_you, b.started_from), ("not checked", Some(31), None, Some("launchd")), "{b:?}");
    assert_eq!(row("gone").state, "stopped");

    // The rule, for every outcome (the app's `locate::state_of` is the same).
    let p = presence::read(&l.presence).unwrap();
    let hello = json!({"pid": 31});
    assert_eq!(seen(Some(&p), &Probe::Answered(hello.clone())), Some(Seen::Running));
    assert_eq!(seen(Some(&p), &Probe::Answered(json!({"pid": 99}))), Some(Seen::Stopped));
    assert_eq!(seen(Some(&p), &Probe::Silent), Some(Seen::Unchecked));
    assert_eq!(seen(Some(&p), &Probe::Refused), Some(Seen::Stopped));
    assert_eq!(seen(None, &Probe::Answered(hello)), Some(Seen::Older));
    assert_eq!(seen(None, &Probe::Silent), Some(Seen::Older));
    assert_eq!(seen(None, &Probe::Refused), None);
}

/// A narrator socket left behind with no presence file and nothing listening is a dead leftover: its folder is `not running`, and
/// with no folder it is not listed. A socket with no file that answers is still an `older daemon` (spec 130 §2 item 4).
#[test]
fn a_leftover_socket_that_refuses_a_connection_is_not_an_older_daemon() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().to_path_buf();
    let root = home.join("workspaces");
    let default = workspace(&root, "default");
    let l = crate::spawn::layout(&home, &default).unwrap();
    crate::spawn::ensure_run_dir(&l.run_dir).unwrap();
    drop(UnixListener::bind(&l.narrator_sock).unwrap());
    let run = &l.run_dir;
    drop(UnixListener::bind(run.join("aaaaaaaaaaaa.narrator.sock")).unwrap());
    fake(&run.join("ffffffffffff.narrator.sock"), 7, json!({}));
    // A socket that takes the connection and answers late, with no file: an older daemon that does not answer.
    let _late = UnixListener::bind(run.join("eeeeeeeeeeee.narrator.sock")).unwrap();

    let listing = list_as(&home, None, uid(), CLI_LIMITS);
    let states: Vec<(&str, &str)> = listing.workspaces.iter().map(|e| (e.hash.as_str(), e.state)).collect();
    let hash = crate::spawn::workspace_hash(&default).unwrap();
    assert_eq!(states, vec![("eeeeeeeeeeee", "older daemon"), ("ffffffffffff", "older daemon"), (hash.as_str(), "not running")], "{states:?}");
    assert!(l.narrator_sock.exists(), "the reader deletes nothing");
}
