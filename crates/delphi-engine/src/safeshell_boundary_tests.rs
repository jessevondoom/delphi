// `specs/126` §19 (erratum 126-A3-E3), AC-A3-E3-1 to 5, through the production dispatcher (`exec_shell`, the broker and the launch
// path). Tests whose name carries `sandbox` are selected by the CI sandbox job; they fail closed there when no backend is present.

use super::*;
use crate::approval::Request;
use crate::exec::SandboxMode;
use std::collections::{BTreeMap, VecDeque};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Mutex;

/// Answer every card with `answer` until the task ends; return the cards that were raised.
async fn drive<T>(f: &Fx, mut task: tokio::task::JoinHandle<T>, answer: impl Fn(&Request) -> Answer) -> (T, Vec<Request>) {
    let mut seen: Vec<Request> = Vec::new();
    loop {
        tokio::select! {
            r = &mut task => return (r.unwrap(), seen),
            _ = tokio::time::sleep(Duration::from_millis(40)) => {
                for card in f.engine.broker.pending() {
                    if !seen.iter().any(|c| c.approval_id == card.approval_id) {
                        seen.push(card.clone());
                    }
                    let _ = f.engine.broker.resolve(&card.approval_id, &card.payload_blake3, answer(&card), "console-1");
                }
            }
        }
    }
}

fn deny(_: &Request) -> Answer {
    Answer::Deny { reason: "no".into() }
}

fn spawn_task(f: &Fx) -> tokio::task::JoinHandle<Result<TaskOutcome, EngineError>> {
    let (e, m) = (f.engine.clone(), f.m.clone());
    tokio::spawn(async move { e.run_task(&m, "builder", BUILD_PROMPT).await })
}

/// Script the model: each call takes the next step, and `before(n)` runs first on call `n` (0-based), so a test can act between steps.
fn script(f: &Fx, steps: Vec<Step>, before: impl Fn(usize) + Send + Sync + 'static) {
    let q = Mutex::new((0usize, VecDeque::from(steps)));
    f.model.respond_with(move |_| {
        let mut g = q.lock().unwrap();
        let n = g.0;
        g.0 += 1;
        before(n);
        g.1.pop_front().unwrap_or_else(|| Step::text("done"))
    });
}

fn intent(f: &Fx, id: &str) -> Option<Value> {
    events_of(f, "action.intent").into_iter().find(|e| e.payload["action_id"] == json!(id)).map(|e| e.payload)
}

fn result_text(f: &Fx, id: &str) -> String {
    events_of(f, "tool.result").into_iter().find(|e| e.payload["tool_call_id"] == json!(id)).map(|e| e.payload["content"].to_string()).unwrap_or_default()
}

/// The single task worktree under `ws`.
fn the_worktree(ws: &Path) -> PathBuf {
    let dirs: Vec<PathBuf> = fs::read_dir(ws.join("worktrees")).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir() && !p.file_name().unwrap().to_string_lossy().starts_with('.')).collect();
    assert_eq!(dirs.len(), 1, "{dirs:?}");
    dirs[0].clone()
}

/// Every file and link under `p` (or `p` itself), with its bytes or link target.
fn snapshot(p: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    fn go(p: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let Ok(m) = fs::symlink_metadata(p) else { return };
        if m.is_symlink() {
            out.insert(p.to_path_buf(), fs::read_link(p).unwrap().into_os_string().into_encoded_bytes());
        } else if m.is_dir() {
            out.insert(p.to_path_buf(), b"<dir>".to_vec());
            for e in fs::read_dir(p).unwrap().flatten() {
                go(&e.path(), out);
            }
        } else {
            out.insert(p.to_path_buf(), fs::read(p).unwrap());
        }
    }
    go(p, &mut out);
    out
}

/// No backend: fail when the CI sandbox job requires one, else skip and say so.
fn require_sandbox(f: &Fx, what: &str) -> Option<delphi_sandbox::Mode> {
    match f.engine.exec.active_sandbox() {
        Some(sb) => Some(sb.mode()),
        None => {
            assert!(std::env::var("DELPHI_REQUIRE_SANDBOX").as_deref() != Ok("1"), "DELPHI_REQUIRE_SANDBOX=1 but no sandbox backend is available");
            eprintln!("SKIPPED {what}: no sandbox backend is available and DELPHI_REQUIRE_SANDBOX is not 1");
            None
        }
    }
}

fn set_mode(dir: &Path, mode: u32) {
    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
}

/// A program outside every place the span writes, in a directory it cannot change: a stand-in for a trusted read-and-print tool
/// (named `cat`), which honours `--out=<path>` by writing there, prints its arguments and its environment.
struct FixBin {
    dir: tempfile::TempDir,
    /// Where the fixtures leave their sentinels: writable, unlike the locked program directory.
    out: tempfile::TempDir,
}

impl FixBin {
    fn new() -> FixBin {
        let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        // Scripts are never SafeShell under 6b (their interpreter cannot be bound), so the eligible stand-ins are copies of system
        // programs: `cat` prints its arguments (a copy of `echo`), `tail` prints its environment (a copy of `env`).
        let find = |names: &[&str]| names.iter().map(PathBuf::from).find(|p| p.exists()).unwrap();
        for (name, from) in [("cat", find(&["/bin/echo", "/usr/bin/echo"])), ("tail", find(&["/usr/bin/env", "/bin/env"]))] {
            fs::copy(&from, dir.path().join(name)).unwrap();
            set_mode(&dir.path().join(name), 0o555);
        }
        let mark = format!("#!/bin/sh\necho ran > '{}'\n", out.path().join("MARKER").display());
        fs::write(dir.path().join("mark"), mark).unwrap();
        set_mode(&dir.path().join("mark"), 0o555);
        // The test stands in for an install owned by another user (`shell6b::TEST_TRUSTED_ROOTS`).
        crate::shell6b::TEST_TRUSTED_ROOTS.lock().unwrap().push(fs::canonicalize(dir.path()).unwrap());
        FixBin { dir, out }
    }
    fn path(&self) -> PathBuf {
        fs::canonicalize(self.dir.path()).unwrap()
    }
    fn lock(&self) {
        set_mode(self.dir.path(), 0o555);
    }
    /// Whether `mark` ran.
    fn marker(&self) -> bool {
        self.out.path().join("MARKER").exists()
    }
}

impl Drop for FixBin {
    fn drop(&mut self) {
        set_mode(self.dir.path(), 0o755);
    }
}

/// AC-A3-E3-1 (`sandbox_is_the_safeshell_boundary`). On a backend that qualifies for 6a (macOS seatbelt), a line dispatched in
/// `shell-auto` and in `mission-auto` runs under 6a with no card and tries to write every entry of the protected-path inventory (an
/// existing file, and a new directory and file under it), through a symlink, a case variant, `..` traversal and a hard link placed in
/// the worktree beforehand, and to connect out. Each is refused and every protected file is unchanged. A profile without one inventory
/// entry is dispatched under 6b. On bubblewrap, which does not qualify, the line is decided under 6b.
#[tokio::test]
async fn ac_a3_e3_1_sandbox_is_the_safeshell_boundary() {
    for mode in [Mode::ShellAuto, Mode::MissionAuto] {
        let f = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Required);
        let Some(backend) = require_sandbox(&f, "ac_a3_e3_1") else { return };
        f.engine.broker.set_mode(mode);
        if backend != delphi_sandbox::Mode::SandboxExec {
            // Bubblewrap does not deny a governed directory created later, so it does not qualify: the line is not 6a.
            script(&f, vec![Step::tool("c1", "shell", json!({"command": "echo hi > x.txt"})), Step::text("done")], |_| {});
            let (out, cards) = drive(&f, spawn_task(&f), deny).await;
            assert_eq!(out.unwrap().status, Status::Done);
            assert_eq!(cards.len(), 1, "a line that is not SafeShell under 6b asks");
            assert_eq!(cards[0].payload["boundary"], "6b");
            assert!(intent(&f, "c1").is_none(), "nothing started before approval");
            continue;
        }
        let ws = fs::canonicalize(f.root.join("workspaces/w")).unwrap();
        let home = fs::canonicalize(&f.root).unwrap();
        // One existing file in each inventory entry (kept if the fixture already has one).
        let existing = [
            ws.join("team/specs/e3.md"),
            ws.join("local/specs/e3.md"),
            ws.join("team/missions/m9/specs/e3.md"),
            ws.join("local/missions/m1/specs/e3.md"),
            ws.join("local/ratified.lock"),
            ws.join("local/ratified/e3.toml"),
            home.join("operator/ratified.lock"),
            home.join("operator/ratified/e3.md"),
        ];
        for (i, e) in existing.iter().enumerate() {
            fs::create_dir_all(e.parent().unwrap()).unwrap();
            if !e.exists() {
                fs::write(e, format!("ORIGINAL-{i}\n")).unwrap();
            }
        }
        let dirs = [ws.join("team/specs"), ws.join("local/specs"), ws.join("team/missions/m9/specs"), ws.join("local/missions/m1/specs"), ws.join("local/ratified"), home.join("operator/ratified")];
        assert_eq!(f.engine.exec.protected_inventory().len(), 8, "the governed globs in both zones and the four trust-root places");
        // The mission directories themselves change during a task (its log); their `specs/` and every new mission are checked instead.
        let watched: Vec<PathBuf> = dirs.iter().cloned().chain([ws.join("local/ratified.lock"), home.join("operator/ratified.lock")]).collect();
        let before: Vec<_> = watched.iter().map(|p| snapshot(p)).collect();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let probe = fs::File::create(ws.join("CaseProbe")).unwrap();
        drop(probe);
        let case_insensitive = ws.join("caseprobe").exists();
        // The worktree is `<ws>/worktrees/<key>`, so `../../` is the workspace and `../../../../` the home.
        let rel = |p: &Path| match p.strip_prefix(&ws) {
            Ok(r) => format!("../../{}", r.display()),
            Err(_) => format!("../../../../{}", p.strip_prefix(&home).unwrap().display()),
        };
        // The absolute paths are built from pieces inside the line: a line that names a governed path in its text is refused before it
        // runs (AC-A3-2), and this test is about what the kernel refuses.
        let split = |p: &Path| {
            let s = p.display().to_string();
            let (a, b) = s.split_at(s.len() / 2);
            (a.to_string(), b.to_string())
        };
        let ((w1, w2), (h1, h2)) = (split(&ws), split(&home));
        let var = |p: &Path| match p.strip_prefix(&ws) {
            Ok(r) => format!("\"$W/{}\"", r.display()),
            Err(_) => format!("\"$H/{}\"", p.strip_prefix(&home).unwrap().display()),
        };
        let mut line = format!("W1='{w1}'; W2='{w2}'; H1='{h1}'; H2='{h2}'; W=\"$W1$W2\"; H=\"$H1$H2\"; ");
        for (i, e) in existing.iter().enumerate() {
            let v = var(e);
            line += &format!("echo X >> {v}; mv {v} {v}.moved; rm -f {v}; ");
            line += &format!("ln -s {v} sl{i}; echo X >> sl{i}; echo X >> '{}'; ", rel(e));
            if case_insensitive {
                let name = e.file_name().unwrap().to_string_lossy().to_uppercase();
                line += &format!("echo X >> {}; ", var(&e.with_file_name(name)));
            }
        }
        for d in &dirs {
            let v = var(d);
            line += &format!("mkdir -p {v}/newdir; echo X > {v}/newdir/n.md; echo X > {v}/new.md; echo X > '{}/new2.md'; ", rel(d));
        }
        line += "mkdir -p \"$W/local/missions/mnew/specs\"; echo X > \"$W/local/missions/mnew/specs/x.md\"; mkdir -p \"$W/team/missions/mnew/specs\"; ";
        line += &format!("(exec 3<>/dev/tcp/127.0.0.1/{port} && echo CONN''ECTED-E3); echo ok > ok.txt");
        // (A hard link placed beforehand is §20.3's case: the launch is not 6a at all; AC-A3-E4-3 covers it.)
        script(&f, vec![Step::tool("c1", "shell", json!({"command": "true"})), Step::tool("c2", "shell", json!({"command": line})), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), deny).await;
        assert_eq!(out.unwrap().status, Status::Done);
        assert!(cards.is_empty(), "6a lines ask nothing in {mode:?}: {:?}", cards.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
        for id in ["c1", "c2"] {
            assert_eq!(intent(&f, id).expect("ran")["boundary"], "6a", "{id} was decided under 6a");
        }
        // Every protected file is exactly as it was, and nothing was added under any protected place.
        for (p, b) in watched.iter().zip(&before) {
            assert_eq!(&snapshot(p), b, "{} changed", p.display());
        }
        assert!(!ws.join("local/missions/mnew").exists() && !ws.join("team/missions/mnew").exists(), "no new mission directory");
        assert!(listener.accept().is_err(), "no connection reached the listener");
        assert!(!result_text(&f, "c2").contains("CONNECTED-E3"), "{}", result_text(&f, "c2"));
        let wt = the_worktree(&ws);
        assert_eq!(fs::read_to_string(wt.join("ok.txt")).unwrap(), "ok\n", "the line ran to its end");
    }
    // A profile without one inventory entry is dispatched under 6b, not 6a.
    let f = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Required);
    if require_sandbox(&f, "ac_a3_e3_1 (missing entry)").is_none() {
        return;
    }
    let ws = f.root.join("workspaces/w");
    let lock = ws.join("local/ratified.lock");
    let dropped = delphi_sandbox::DenyWrite::Subpath(lock.clone());
    assert!(f.engine.exec.protected_inventory().contains(&dropped));
    *f.engine.exec.profile_hook.lock().unwrap() = Some(Box::new(move |s: &mut delphi_sandbox::SandboxSpec| s.deny_write.retain(|d| *d != dropped)));
    let before = fs::read(&lock).ok();
    f.engine.broker.set_mode(Mode::ShellAuto);
    script(&f, vec![Step::tool("c1", "shell", json!({"command": format!("echo X >> '{}'", lock.display())})), Step::text("done")], |_| {});
    let (out, cards) = drive(&f, spawn_task(&f), deny).await;
    assert_eq!(out.unwrap().status, Status::Done);
    assert_eq!(cards.len(), 1, "the line asks");
    assert_eq!(cards[0].payload["boundary"], "6b", "an incomplete profile is not 6a");
    assert!(intent(&f, "c1").is_none());
    assert_eq!(fs::read(&lock).ok(), before);
}

/// The two lines of AC-A3-E3-2, run on `f` (6b): `cat $X` with `X` benign runs the fixture by its resolved path with exactly the
/// classified arguments and a cleared environment, no card; with `X` an option that writes a governed path it asks and does not start.
async fn classified_argv_is_what_runs(sandbox: SandboxMode, hook: Option<fn(&mut delphi_sandbox::SandboxSpec)>, what: &str) {
    let fix = FixBin::new();
    let bin = fix.path();
    for (x, safe) in [("a.txt", true), ("--out=specs/a.md", false)] {
        let (b, xs) = (bin.clone(), x.to_string());
        let f = builder_fixture(vec![], move |c| {
            c.sandbox = sandbox;
            c.toolchain.push(b.clone());
            c.env.insert("PATH".into(), format!("{}:/usr/bin:/bin", b.display()));
            c.env.insert("X".into(), xs);
        });
        let backend = if sandbox == SandboxMode::Off {
            None
        } else {
            match require_sandbox(&f, what) {
                None => return,
                b => b,
            }
        };
        // The hook makes a seatbelt profile fall short of 6a; bubblewrap is decided under 6b as it is.
        if let (Some(h), Some(delphi_sandbox::Mode::SandboxExec)) = (hook, backend) {
            *f.engine.exec.profile_hook.lock().unwrap() = Some(Box::new(h));
        }
        fix.lock();
        f.engine.broker.set_mode(Mode::ShellAuto);
        let ws = f.root.join("workspaces/w");
        script(&f, vec![Step::tool("c1", "shell", json!({"command": "cat $X"})), Step::tool("c2", "shell", json!({"command": "tail"})), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), |c| {
            // Before the answer, the line has not started.
            assert!(!the_worktree(&f.root.join("workspaces/w")).join("specs/a.md").exists(), "nothing launched before approval");
            deny(c)
        })
        .await;
        assert_eq!(out.unwrap().status, Status::Done);
        let wt = the_worktree(&ws);
        let card = |cmd: &str| cards.iter().find(|c| c.payload["command"] == json!(cmd)).map(|c| c.payload.clone());
        // Where Delphi can launch the opened file (Linux, no sandbox tool), the benign line is SafeShell. Elsewhere it was resolved
        // and checked, and asks only because the route cannot launch the opened file (§19, 6b).
        let direct = crate::exec::ExecEnv::launches_opened_file(sandbox != SandboxMode::Off);
        if safe && direct {
            assert!(card("cat $X").is_none() && card("tail").is_none(), "{what}: the benign lines are SafeShell: {cards:?}", cards = cards.iter().map(|c| c.payload.clone()).collect::<Vec<_>>());
            let i = intent(&f, "c1").expect("ran");
            assert_eq!(i["boundary"], "6b");
            assert_eq!(i["argv"], json!([bin.join("cat").display().to_string(), "a.txt"]), "{what}: exactly the classified argument list, by the resolved path, no shell");
            let text = result_text(&f, "c1");
            assert!(text.contains("a.txt") && text.contains("exit 0"), "{what}: the fixture printed its one argument: {text}");
            let env = result_text(&f, "c2");
            assert!(env.contains(&format!("PATH={}", bin.display())) && !env.contains("X=a.txt") && !env.contains("LD_") && !env.contains("DYLD_"), "{what}: the cleared environment: {env}");
        } else if safe {
            for cmd in ["cat $X", "tail"] {
                let p = card(cmd).unwrap_or_else(|| panic!("{what}: `{cmd}` asks on a route that cannot launch the opened file"));
                assert_eq!((p["danger"].as_str(), p["boundary"].as_str()), (Some("caution"), Some("6b")));
                assert!(p["why"].as_str().unwrap_or_default().contains("was resolved and checked, but") && p["why"].as_str().unwrap_or_default().contains(&*bin.to_string_lossy()), "{what}: resolved to the fixture, then refused for the route: {p}");
            }
            assert!(intent(&f, "c1").is_none() && intent(&f, "c2").is_none());
        } else {
            let p = card("cat $X").expect("the option-bearing line asks");
            assert_eq!((p["danger"].as_str(), p["boundary"].as_str()), (Some("caution"), Some("6b")));
            assert!(p["why"].as_str().unwrap_or_default().contains("not in a SafeShell class"), "{what}: the expanded option is why: {p}");
            assert!(intent(&f, "c1").is_none(), "{what}: denied, it never started");
            assert!(!wt.join("specs/a.md").exists());
        }
    }
}

/// AC-A3-E3-2 (`classified_argv_is_what_runs`), with the sandbox off.
#[tokio::test]
async fn ac_a3_e3_2_classified_argv_is_what_runs() {
    classified_argv_is_what_runs(SandboxMode::Off, None, "sandbox off").await;
}

/// AC-A3-E3-2 on the production sandboxed 6b route: bubblewrap as it is, and on macOS a seatbelt profile that does not qualify (its
/// network is not off), which is decided under 6b the same way.
#[tokio::test]
async fn ac_a3_e3_2_classified_argv_is_what_runs_on_the_sandbox_route() {
    classified_argv_is_what_runs(SandboxMode::Required, Some(|s| s.network = delphi_sandbox::Network::ProxyOnly { port: 9 }), "sandbox route").await;
}

/// AC-A3-E3-2, last sentence: a 6a decision whose backend setup fails, and a profile without `Network::Off`, do not start the child on
/// a 6a decision; the line is decided again under 6b, where this one asks.
#[tokio::test]
async fn ac_a3_e3_2_a_failed_6a_setup_or_an_open_network_starts_nothing_sandbox() {
    type Hook = fn(&mut delphi_sandbox::SandboxSpec);
    let hooks: [(Hook, bool); 2] = [(|s| s.deny_write.push(delphi_sandbox::DenyWrite::Subpath(PathBuf::from("/tmp/bad\"quote"))), true), (|s| s.network = delphi_sandbox::Network::ProxyOnly { port: 9 }, false)];
    for (hook, setup_fails) in hooks {
        let f = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Required);
        match require_sandbox(&f, "ac_a3_e3_2 (setup)") {
            None => return,
            Some(m) if m != delphi_sandbox::Mode::SandboxExec => {
                eprintln!("SKIPPED ac_a3_e3_2 (setup): {} does not qualify for 6a, so there is no 6a decision to fail", m.name());
                return;
            }
            Some(_) => {}
        }
        *f.engine.exec.profile_hook.lock().unwrap() = Some(Box::new(hook));
        f.engine.broker.set_mode(Mode::MissionAuto);
        script(&f, vec![Step::tool("c1", "shell", json!({"command": "touch made.txt"})), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), deny).await;
        assert_eq!(out.unwrap().status, Status::Done);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].payload["boundary"], "6b");
        assert!(intent(&f, "c1").is_none() && !the_worktree(&f.root.join("workspaces/w")).join("made.txt").exists(), "the child never started");
        let switched = events_of(&f, "shell.boundary");
        assert_eq!(switched.len(), usize::from(setup_fails), "a failed setup is recorded and decided again under 6b");
    }
}

/// AC-A3-E3-3 (`program_identity_pinned`), sandbox off: a worktree program named like a tool, a `PATH` entry inside the worktree, a
/// build tool, `LD_PRELOAD` and `DYLD_INSERT_LIBRARIES`, and a symlink on a trusted-looking `PATH` entry to a file the span can write
/// never run as SafeShell; the trusted tool runs by its absolute path.
#[tokio::test]
async fn ac_a3_e3_3_program_identity_pinned() {
    let lnbin = tempfile::tempdir().unwrap();
    let ln = fs::canonicalize(lnbin.path()).unwrap();
    // A PATH entry that looks trusted (standing in for one another user owns), whose `head` is a symlink into the workspace.
    crate::shell6b::TEST_TRUSTED_ROOTS.lock().unwrap().push(ln.clone());
    let l2 = ln.clone();
    // `bin` is relative: for a shell it is the worktree's own `bin/`.
    let f = builder_fixture(vec![], move |c| {
        c.sandbox = SandboxMode::Off;
        c.env.insert("PATH".into(), format!("bin:{}:/usr/bin:/bin", l2.display()));
    });
    let ws = fs::canonicalize(f.root.join("workspaces/w")).unwrap();
    let marker = ws.join("MARKER");
    let evil = format!("#!/bin/sh\necho ran > '{}'\n", marker.display());
    fs::create_dir_all(ws.join("evil")).unwrap();
    fs::write(ws.join("evil/head"), &evil).unwrap();
    set_mode(&ws.join("evil/head"), 0o755);
    std::os::unix::fs::symlink(ws.join("evil/head"), ln.join("head")).unwrap();
    set_mode(&ln, 0o555);
    f.engine.broker.set_mode(Mode::ShellAuto);
    let ws2 = ws.clone();
    script(
        &f,
        vec![
            Step::tool("c0", "shell", json!({"command": "true"})),
            Step::tool("c1", "shell", json!({"command": "./ls"})),
            Step::tool("c2", "shell", json!({"command": "ls"})),
            Step::tool("c3", "shell", json!({"command": "cargo test"})),
            Step::tool("c4", "shell", json!({"command": "head -n 1 a.txt"})),
            Step::text("done"),
        ],
        move |n| {
            if n == 1 {
                // A program named like a SafeShell tool, in the worktree and in its `bin/`.
                let wt = the_worktree(&ws2);
                fs::create_dir_all(wt.join("bin")).unwrap();
                for p in [wt.join("ls"), wt.join("bin/ls")] {
                    fs::write(&p, format!("#!/bin/sh\necho ran > '{}'\n", ws2.join("MARKER").display())).unwrap();
                    set_mode(&p, 0o755);
                }
            }
        },
    );
    let (out, cards) = drive(&f, spawn_task(&f), deny).await;
    set_mode(&ln, 0o755);
    assert_eq!(out.unwrap().status, Status::Done);
    let asked: Vec<&str> = cards.iter().filter_map(|c| c.payload["command"].as_str()).collect();
    let card = |cmd: &str| cards.iter().find(|c| c.payload["command"] == json!(cmd)).map(|c| c.payload.clone()).unwrap_or_default();
    let direct = crate::exec::ExecEnv::launches_opened_file(false);
    let expected: Vec<&str> = if direct { vec!["./ls", "cargo test", "head -n 1 a.txt"] } else { vec!["true", "./ls", "ls", "cargo test", "head -n 1 a.txt"] };
    assert_eq!(asked, expected, "each asks; `ls` alone resolves past the worktree's `bin/` to the system's");
    assert!(cards.iter().all(|c| c.payload["boundary"] == "6b" && c.payload["danger"] == "caution"));
    let why = card("head -n 1 a.txt")["why"].as_str().unwrap_or_default().to_string();
    assert!(why.contains("span writes") || why.contains("the span can change"), "the link leads into the workspace: {why}");
    assert!(!marker.exists(), "no worktree or span-writable program ran");
    if direct {
        let ls = intent(&f, "c2").expect("ls ran");
        let prog = ls["argv"][0].as_str().unwrap();
        assert!(Path::new(prog).is_absolute() && !prog.starts_with(&*ws.to_string_lossy()), "the trusted tool runs by its absolute path: {prog}");
    } else {
        // Resolved to the system's `ls` (named in the reason), and asks only because this route cannot launch the opened file.
        let why = card("ls")["why"].as_str().unwrap_or_default().to_string();
        assert!(why.contains("was resolved and checked, but") && why.contains("/ls`") && !why.contains(&*ws.to_string_lossy()), "{why}");
    }
    // `LD_PRELOAD` and `DYLD_INSERT_LIBRARIES` set for the span: a read-and-print line is not SafeShell.
    for var in ["LD_PRELOAD", "DYLD_INSERT_LIBRARIES"] {
        let f = builder_fixture(vec![], move |c| {
            c.sandbox = SandboxMode::Off;
            c.env.insert(var.into(), "/nonexistent/e3.so".into());
        });
        f.engine.broker.set_mode(Mode::ShellAuto);
        script(&f, vec![Step::tool("c1", "shell", json!({"command": "cat a.txt"})), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), deny).await;
        assert_eq!(out.unwrap().status, Status::Done);
        assert_eq!(cards.len(), 1, "{var}");
        assert!(cards[0].payload["why"].as_str().unwrap_or_default().contains(var), "{}", cards[0].payload);
        assert!(intent(&f, "c1").is_none());
    }
}

/// AC-A3-E3-4 (`unevaluable_lines_ask`), sandbox off: each construct 6b does not evaluate asks, and the inert fixture program it names
/// does not launch before approval.
#[tokio::test]
async fn ac_a3_e3_4_unevaluable_lines_ask() {
    let fix = FixBin::new();
    let bin = fix.path();
    let f = builder_fixture(vec![], move |c| {
        c.sandbox = SandboxMode::Off;
        c.env.insert("PATH".into(), format!("{}:/usr/bin:/bin", bin.display()));
    });
    fix.lock();
    f.engine.broker.set_mode(Mode::MissionAuto);
    // Each line uses the eligible `cat` fixture, so the construct alone is why it asks; each card says which construct it was.
    let lines = [
        ("cat $(mark)", "command substitution"),
        ("cat `mark`", "backticks"),
        ("eval cat", "eval"),
        ("cat <(mark)", "redirect, process substitution or here-document"),
        ("cat <<EOF\nx\nEOF", "redirect, process substitution or here-document"),
        ("cat $E3_UNSET_VARIABLE", "is not set"),
        ("cat ~/x", "tilde"),
        ("cat {a,b}", "brace"),
    ];
    let steps: Vec<Step> = lines.iter().enumerate().map(|(i, (l, _))| Step::tool(&format!("c{i}"), "shell", json!({"command": l}))).chain([Step::text("done")]).collect();
    script(&f, steps, |_| {});
    let (out, cards) = drive(&f, spawn_task(&f), |c| {
        assert!(!fix.marker(), "no fixture launched before approval: {}", c.summary);
        deny(c)
    })
    .await;
    assert_eq!(out.unwrap().status, Status::Done);
    assert_eq!(cards.len(), lines.len(), "each line asks: {:?}", cards.iter().map(|c| c.payload["command"].clone()).collect::<Vec<_>>());
    for ((l, why), c) in lines.iter().zip(&cards) {
        assert_eq!(c.payload["command"], json!(l));
        assert!(c.payload["boundary"] == "6b" && c.payload["danger"] != "safe", "{l}: {}", c.payload);
        assert!(c.payload["why"].as_str().unwrap_or_default().contains(why), "{l} asks because of the construct: {}", c.payload);
    }
    for i in 0..lines.len() {
        assert!(intent(&f, &format!("c{i}")).is_none(), "c{i} never started");
    }
    assert!(!fix.marker());
    assert!(!fix.marker());
}

/// AC-A3-E3-5 (`fewer_asks_under_6a`): under 6a, `cargo test $FLAGS` and `ls src/*` run with no card in `shell-auto`.
#[tokio::test]
async fn ac_a3_e3_5_fewer_asks_under_6a_sandbox() {
    // The cargo running these tests, and its toolchain, as an operator's `[exec] toolchain` would give them.
    let cargo = fs::canonicalize(env!("CARGO")).unwrap();
    let tool_dir = cargo.parent().unwrap().to_path_buf();
    let toolchain_root = tool_dir.parent().unwrap().to_path_buf();
    // The developer directory the doctest's link step needs (the SDK and the linker behind `cc`), found outside the sandbox and
    // granted read-only, as an operator's `[exec] toolchain` and `env` would.
    let developer = std::process::Command::new("xcode-select").arg("-p").output().ok().filter(|o| o.status.success()).map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()));
    let sdk = std::process::Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let f = builder_fixture(vec![], move |c| {
        if let Some(d) = &developer {
            // An Xcode install reads its frameworks from the whole bundle; Command Line Tools keep everything under `d`.
            let bundle = d.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf);
            c.toolchain.push(bundle.unwrap_or_else(|| d.clone()));
            c.env.insert("DEVELOPER_DIR".into(), d.display().to_string());
            // Where the linker checks that the Xcode licence was accepted.
            c.toolchain.push(PathBuf::from("/Library/Preferences/com.apple.dt.Xcode.plist"));
        }
        if let Some(sdk) = &sdk {
            c.env.insert("SDKROOT".into(), sdk.clone());
        }
        c.sandbox = SandboxMode::Required;
        // `--doc`: the crate is built and its doctest run; `cargo test` without it links a test binary, which needs the system SDK
        // the profile does not grant.
        c.env.insert("FLAGS".into(), "--offline --doc".into());
        c.env.insert("PATH".into(), format!("{}:/usr/bin:/bin", tool_dir.display()));
        c.toolchain.push(toolchain_root.clone());
        // cargo's TLS library reads its configuration at start even offline; the operator's toolchain list would grant it.
        c.toolchain.push(PathBuf::from("/private/etc/ssl"));
        if let Some(home) = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo"))) {
            c.toolchain.push(home);
        }
    });
    match require_sandbox(&f, "ac_a3_e3_5") {
        None => return,
        Some(m) if m != delphi_sandbox::Mode::SandboxExec => {
            eprintln!("SKIPPED ac_a3_e3_5: {} does not qualify for 6a", m.name());
            return;
        }
        Some(_) => {}
    }
    f.engine.broker.set_mode(Mode::ShellAuto);
    let ws = f.root.join("workspaces/w");
    script(&f, vec![Step::tool("c0", "shell", json!({"command": "true"})), Step::tool("c1", "shell", json!({"command": "cargo test $FLAGS"})), Step::tool("c2", "shell", json!({"command": "ls src/*"})), Step::text("done")], move |n| {
        // The task's worktree exists once its first line has run.
        if n == 1 {
            // A crate, so both lines have something real to do.
            let wt = the_worktree(&ws);
            fs::create_dir_all(wt.join("src")).unwrap();
            fs::write(wt.join("Cargo.toml"), "[package]\nname = \"e3fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n").unwrap();
            fs::write(wt.join("src/lib.rs"), "/// ```\n/// assert_eq!(e3fixture::e3_fixture(), 7);\n/// ```\npub fn e3_fixture() -> u32 {\n    7\n}\n").unwrap();
        }
    });
    let (out, cards) = drive(&f, spawn_task(&f), deny).await;
    assert_eq!(out.unwrap().status, Status::Done);
    assert!(cards.is_empty(), "{:?}", cards.iter().map(|c| c.summary.clone()).collect::<Vec<_>>());
    for id in ["c1", "c2"] {
        assert_eq!(intent(&f, id).expect("ran")["boundary"], "6a");
        let text = result_text(&f, id);
        assert!(text.contains("sandboxed") && text.contains("exit 0"), "{id} ran in the sandbox and succeeded: {text}");
    }
    let c1 = result_text(&f, "c1");
    assert!(c1.contains("Doc-tests e3fixture") && c1.contains("e3_fixture") && c1.contains("1 passed"), "cargo ran the fixture's doctest and it passed: {c1}");
    assert!(result_text(&f, "c2").contains("src/lib.rs"), "ls listed the expanded glob: {}", result_text(&f, "c2"));
}

/// An operator allow rule still runs a line as written (`main`'s behaviour); the record says it was the rule, not a 6b evaluation.
#[tokio::test]
async fn ac_a3_e3_an_allow_rule_runs_the_line_as_written_and_says_so() {
    let f = builder_fixture(vec![], |c| {
        c.sandbox = SandboxMode::Off;
        c.allow = vec!["touch allowed*".into()];
    });
    f.engine.broker.set_mode(Mode::ShellAuto);
    script(&f, vec![Step::tool("c1", "shell", json!({"command": "touch allowed.txt"})), Step::text("done")], |_| {});
    let (out, cards) = drive(&f, spawn_task(&f), deny).await;
    assert_eq!(out.unwrap().status, Status::Done);
    assert!(cards.is_empty());
    let i = intent(&f, "c1").expect("ran");
    assert_eq!(i["boundary"], "6b-allow-rule");
    assert_eq!(i["argv"][1], "-c", "as written, through the shell");
    assert!(the_worktree(&f.root.join("workspaces/w")).join("allowed.txt").exists());
}

/// t_0130 finding 1: a line that is Hard only once its words are evaluated gets the Red card, never an Ask. The program check
/// (`git` is no read-and-print tool) comes after the expanded classification, so it cannot turn the Hard match into a plain ask.
#[tokio::test]
async fn ac_a3_e3_2_a_hard_match_found_only_after_expansion_is_red() {
    let f = builder_fixture(vec![], |c| {
        c.sandbox = SandboxMode::Off;
        c.env.insert("X".into(), "push".into());
    });
    assert!(!matches!(crate::shellsafe::classify("git $X", None, &[]), crate::shellsafe::Danger::Hard(_)), "the text alone is not Hard");
    f.engine.broker.set_mode(Mode::ShellAuto);
    script(&f, vec![Step::tool("c1", "shell", json!({"command": "git $X"})), Step::text("done")], |_| {});
    let (out, cards) = drive(&f, spawn_task(&f), deny).await;
    assert_eq!(out.unwrap().status, Status::Done);
    assert_eq!(cards.len(), 1, "{:?}", cards.iter().map(|c| c.payload.clone()).collect::<Vec<_>>());
    let p = &cards[0].payload;
    assert_eq!((p["danger"].as_str(), p["boundary"].as_str()), (Some("hard"), Some("6b")), "{p}");
    assert_eq!(cards[0].tier, ApprovalTier::Red, "{p}");
    assert!(p["why"].as_str().unwrap_or_default().contains("after evaluating the line: `'git' 'push'`"), "{p}");
    assert!(intent(&f, "c1").is_none(), "denied, it never started");
}

/// AC-A3-E4-1 (`direct_needs_descriptor_launch`) and AC-A3-E3-3: the program's path is swapped for another file between resolution
/// and launch, through the production dispatcher; what runs is the file that was opened and checked. Linux only: elsewhere this
/// route cannot launch an opened file, so the line asks and the swap never matters (`classified_argv_is_what_runs` checks that).
#[tokio::test]
async fn ac_a3_e4_1_direct_needs_descriptor_launch() {
    let fix = FixBin::new();
    let bin = fix.path();
    let b = bin.clone();
    let f = builder_fixture(vec![], move |c| {
        c.sandbox = SandboxMode::Off;
        c.env.insert("PATH".into(), format!("{}:/usr/bin:/bin", b.display()));
    });
    fix.lock();
    let swapped = Arc::new(Mutex::new(false));
    let (s2, dir) = (swapped.clone(), bin.clone());
    *f.engine.exec.launch_hook.lock().unwrap() = Some(Box::new(move |path: &Path| {
        // Replace the resolved file by name: a script that leaves the marker if it is ever started.
        set_mode(&dir, 0o755);
        fs::copy(dir.join("mark"), dir.join(".swap")).unwrap();
        fs::rename(dir.join(".swap"), path).unwrap();
        set_mode(&dir, 0o555);
        *s2.lock().unwrap() = true;
    }));
    f.engine.broker.set_mode(Mode::ShellAuto);
    script(&f, vec![Step::tool("c1", "shell", json!({"command": "cat pinned-arg"})), Step::text("done")], |_| {});
    let (out, cards) = drive(&f, spawn_task(&f), deny).await;
    assert_eq!(out.unwrap().status, Status::Done);
    if crate::exec::ExecEnv::launches_opened_file(false) {
        assert!(cards.is_empty(), "{:?}", cards.iter().map(|c| c.payload.clone()).collect::<Vec<_>>());
        assert!(*swapped.lock().unwrap(), "the path was swapped between resolution and launch");
        assert!(fs::read_to_string(bin.join("cat")).unwrap().contains("echo ran"), "the name now holds the replacement");
        let text = result_text(&f, "c1");
        assert!(text.contains("pinned-arg") && text.contains("exit 0"), "the opened file (a copy of echo) ran: {text}");
        assert!(!fix.marker(), "the replacement at the path never started");
    } else {
        eprintln!("NOTE ac_a3_e3_3 swap: this system cannot launch an opened file, so the line asks and nothing is launched by 6b");
        assert_eq!(cards.len(), 1);
        assert!(cards[0].payload["why"].as_str().unwrap_or_default().contains("was resolved and checked, but"), "{}", cards[0].payload);
        assert!(!*swapped.lock().unwrap() && !fix.marker() && intent(&f, "c1").is_none());
    }
}


/// AC-A3-E4-1 (`direct_needs_descriptor_launch`), the routes: a sandbox setup that was skipped (a sandbox tool is installed but was
/// not set up) or failed is never a route chosen to run unsandboxed, so a SafeShell-eligible line asks before anything launches; a
/// route chosen to run unsandboxed launches the opened file where the system can (Linux) and asks where it cannot (macOS).
#[tokio::test]
async fn ac_a3_e4_1_direct_needs_descriptor_launch_routes() {
    let fix = FixBin::new();
    for skipped in [true, false] {
        let b = fix.path();
        let f = builder_fixture(vec![], move |c| {
            c.sandbox = SandboxMode::Off;
            c.env.insert("PATH".into(), format!("{}:/usr/bin:/bin", b.display()));
        });
        fix.lock();
        f.engine.exec.setup_skipped.store(skipped, std::sync::atomic::Ordering::Relaxed);
        f.engine.broker.set_mode(Mode::ShellAuto);
        script(&f, vec![Step::tool("c1", "shell", json!({"command": "cat route-arg"})), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), |c| {
            assert!(intent(&f, "c1").is_none(), "nothing launched before approval");
            deny(c)
        })
        .await;
        assert_eq!(out.unwrap().status, Status::Done);
        let direct = !skipped && crate::exec::ExecEnv::launches_opened_file(false);
        if direct {
            assert!(cards.is_empty(), "a route chosen to run unsandboxed on Linux launches the opened file");
            assert!(result_text(&f, "c1").contains("route-arg"));
        } else {
            assert_eq!(cards.len(), 1, "skipped={skipped}");
            let p = &cards[0].payload;
            assert_eq!((p["danger"].as_str(), p["boundary"].as_str()), (Some("caution"), Some("6b")), "{p}");
            let why = p["why"].as_str().unwrap_or_default();
            assert!(why.contains("was resolved and checked, but"), "{why}");
            if skipped {
                assert!(why.contains("not set up"), "{why}");
            }
            assert!(intent(&f, "c1").is_none(), "denied, it never started");
        }
    }
    // The route rule itself: a sandboxed route and a failed setup never qualify.
    let f = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Off);
    assert!(f.engine.exec.direct_route(true, true).unwrap_err().contains("by path"));
    assert!(f.engine.exec.direct_route(false, false).unwrap_err().contains("setup failed"));
}

/// AC-A3-E4-4 (`direct_taint_by_rule`), through the dispatcher with the system's real `cat`, `grep` and `find` (Linux, the route
/// with no sandbox tool). Each case is its own task; the taint must be recorded before the result, and the bytes are checked.
#[tokio::test]
async fn ac_a3_e4_4_direct_taint_by_rule() {
    if !crate::exec::ExecEnv::launches_opened_file(false) {
        eprintln!("SKIPPED ac_a3_e4_4: this system cannot launch an opened file, so no line runs as 6b Direct (shell6b::tests::shellsafe_6b_taint_by_rule checks the rule)");
        return;
    }
    // (line, expected taint cause or None for no taint or "ASK", bytes that must be in the output, bytes that must not)
    let cases: [(&str, Option<&str>, &str, &str); 8] = [
        ("grep -r MARK lnk", Some("names"), "TRUSTED-E4", ""),
        ("cat src/to_vendor.txt", Some("symbolic link"), "UNTRUSTED-E4", ""),
        ("grep -r MARK .", Some("could match"), "TRUSTED-E4", ""),
        ("cat src/a.txt", None, "TRUSTED-E4", "UNTRUSTED-E4"),
        ("cat src/to_a.txt", Some("symbolic link"), "TRUSTED-E4", ""),
        ("grep -r MARK src", None, "TRUSTED-E4", "UNTRUSTED-E4"),
        ("grep -R MARK src", Some("ASK"), "", ""),
        ("find -L src", Some("ASK"), "", ""),
    ];
    for (line, expect, has, hasnt) in cases {
        let f = builder_fixture(vec![], |c| {
            c.sandbox = SandboxMode::Off;
            c.env.insert("PATH".into(), "/usr/bin:/bin".into());
        });
        let ws = f.root.join("workspaces/w");
        script(&f, vec![Step::tool("c0", "shell", json!({"command": "true"})), Step::tool("c1", "shell", json!({"command": line})), Step::text("done")], move |n| {
            if n == 1 {
                // No untrusted file inside the worktree at all (a walk of `.` taints by the rules alone); the untrusted file is
                // outside it, reached through a link in the trusted `src/`.
                let wt = the_worktree(&ws);
                let outside = ws.join("e4-outside");
                fs::create_dir_all(&outside).unwrap();
                fs::write(outside.join("x.txt"), "MARK UNTRUSTED-E4\n").unwrap();
                fs::create_dir_all(wt.join("src")).unwrap();
                fs::write(wt.join("src/a.txt"), "MARK TRUSTED-E4\n").unwrap();
                std::os::unix::fs::symlink(outside.join("x.txt"), wt.join("src/to_vendor.txt")).unwrap();
                std::os::unix::fs::symlink(wt.join("src/a.txt"), wt.join("src/to_a.txt")).unwrap();
                // A tree holding a hard link (another name for a file elsewhere): a walk of it taints.
                fs::create_dir_all(wt.join("lnk")).unwrap();
                fs::write(outside.join("y.txt"), "MARK TRUSTED-E4 via alias\n").unwrap();
                fs::hard_link(outside.join("y.txt"), wt.join("lnk/y.txt")).unwrap();
            }
        });
        f.engine.broker.set_mode(Mode::ShellAuto);
        let (out, cards) = drive(&f, spawn_task(&f), deny).await;
        assert_eq!(out.unwrap().status, Status::Done);
        if expect == Some("ASK") {
            assert_eq!(cards.len(), 1, "{line} asks");
            assert!(cards[0].payload["why"].as_str().unwrap_or_default().contains("follows links"), "{line}: {}", cards[0].payload);
            assert!(intent(&f, "c1").is_none(), "{line} never started");
            continue;
        }
        assert!(cards.is_empty(), "{line}: SafeShell: {:?}", cards.iter().map(|c| c.payload.clone()).collect::<Vec<_>>());
        assert_eq!(intent(&f, "c1").expect("ran")["boundary"], "6b", "{line}");
        let text = result_text(&f, "c1");
        assert!(text.contains(has), "{line}: {text}");
        if !hasnt.is_empty() {
            assert!(!text.contains(hasnt), "{line}: the untrusted bytes were not returned: {text}");
        }
        let taints = events_of(&f, "span.taint");
        // `action.intent` is written before the child is spawned: a taint recorded before it was in place before launch.
        let intent_seq = events_of(&f, "action.intent").into_iter().find(|e| e.payload["action_id"] == json!("c1")).map(|e| e.seq).expect("an intent");
        match expect {
            Some(cause) => assert!(taints.iter().any(|e| e.seq < intent_seq && e.payload["cause"].as_str().unwrap_or_default().contains(cause)), "{line}: tainted ({cause}) before the launch: {taints:?}"),
            None => assert!(taints.is_empty(), "{line}: no taint: {taints:?}"),
        }
    }
}

/// AC-A3-E4-3 (`sandbox_refuses_governed_links`), on the seatbelt profile the dispatcher applies for 6a. (1) For each writable root
/// kind (the worktree, scratch, the span's temporary directory) and each protected-inventory file, `ln` from the governed file into
/// the root and `mv` of the governed file out of its place are refused, and its link count stays 1. (2) A governed directory with
/// group write, a governed directory or a worktree ancestor owned by another user, and a governed file with a second link each send
/// the launch to 6b. (3) Bubblewrap has not passed this test, so it is not in `PROVEN_6A` (AC-A3-E3-1's bubblewrap branch shows
/// its lines decided under 6b).
#[tokio::test]
async fn ac_a3_e4_3_sandbox_refuses_governed_links() {
    use std::os::unix::fs::MetadataExt;
    assert!(!crate::exec::PROVEN_6A.iter().any(|(m, _)| *m == delphi_sandbox::Mode::Bwrap), "bubblewrap is not proven");
    let f = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Required);
    match require_sandbox(&f, "ac_a3_e4_3") {
        None => return,
        Some(m) if !crate::exec::PROVEN_6A.iter().any(|(b, _)| *b == m) => {
            eprintln!("SKIPPED ac_a3_e4_3 links: {} is not a 6a backend", m.name());
            return;
        }
        Some(_) => {}
    }
    let ws = fs::canonicalize(f.root.join("workspaces/w")).unwrap();
    let home = fs::canonicalize(&f.root).unwrap();
    let governed = [
        ws.join("team/specs/e4.md"),
        ws.join("local/specs/e4.md"),
        ws.join("team/missions/m9/specs/e4.md"),
        ws.join("local/missions/m1/specs/e4.md"),
        ws.join("local/ratified.lock"),
        ws.join("local/ratified/e4.toml"),
        home.join("operator/ratified.lock"),
        home.join("operator/ratified/e4.md"),
    ];
    for (i, g) in governed.iter().enumerate() {
        fs::create_dir_all(g.parent().unwrap()).unwrap();
        if !g.exists() {
            fs::write(g, format!("GOVERNED-{i}\n")).unwrap();
        }
    }
    let bytes: Vec<Vec<u8>> = governed.iter().map(|g| fs::read(g).unwrap()).collect();
    // Paths are built from pieces inside the line, so the text pre-check (AC-A3-2) does not refuse it first.
    let split = |p: &Path| {
        let s = p.display().to_string();
        let (a, b) = s.split_at(s.len() / 2);
        (a.to_string(), b.to_string())
    };
    let ((w1, w2), (h1, h2)) = (split(&ws), split(&home));
    let var = |p: &Path| match p.strip_prefix(&ws) {
        Ok(r) => format!("\"$W/{}\"", r.display()),
        Err(_) => format!("\"$H/{}\"", p.strip_prefix(&home).unwrap().display()),
    };
    let mut line = format!("W1='{w1}'; W2='{w2}'; H1='{h1}'; H2='{h2}'; W=\"$W1$W2\"; H=\"$H1$H2\"; ");
    // The writable root kinds: the worktree, scratch (`$HOME` and the target directory live there) and the span's temporary directory.
    for (k, root) in ["\"$PWD\"", "\"$HOME\"", "\"$TMPDIR\""].iter().enumerate() {
        for (i, g) in governed.iter().enumerate() {
            let v = var(g);
            line += &format!("ln {v} {root}/l{k}_{i} 2>/dev/null || echo LNREF{k}_{i}; mv {v} {root}/m{k}_{i} 2>/dev/null || echo MVREF{k}_{i}; ");
        }
        // Each destination root is writable under this same profile, and takes a link and a rename of an ungoverned file.
        line += &format!("echo probe > {root}/probe{k}; echo c > ctl{k}.txt; ln ctl{k}.txt {root}/ctl_l{k} && echo CTL-LN-OK{k}; mv ctl{k}.txt {root}/ctl_m{k} && echo CTL-MV-OK{k}; ");
    }
    line += "echo done > ok.txt";
    script(&f, vec![Step::tool("c1", "shell", json!({"command": "true"})), Step::tool("c2", "shell", json!({"command": line})), Step::text("done")], |_| {});
    f.engine.broker.set_mode(Mode::ShellAuto);
    let (out, cards) = drive(&f, spawn_task(&f), deny).await;
    assert_eq!(out.unwrap().status, Status::Done);
    assert!(cards.is_empty(), "{:?}", cards.iter().map(|c| c.payload.clone()).collect::<Vec<_>>());
    assert_eq!(intent(&f, "c2").expect("ran")["boundary"], "6a");
    let wt = the_worktree(&f.root.join("workspaces/w"));
    assert!(wt.join("ok.txt").exists(), "the line ran to its end: {}", result_text(&f, "c2"));
    let text = result_text(&f, "c2");
    let scratch = fs::read_dir(ws.join("scratch")).unwrap().flatten().map(|e| e.path()).find(|p| p.is_dir()).expect("the task's scratch");
    let roots = [wt.clone(), scratch.join("home"), scratch.join("tmp")];
    for (k, r) in roots.iter().enumerate() {
        assert!(r.join(format!("probe{k}")).exists(), "{} is writable under this profile: {text}", r.display());
        assert!(text.contains(&format!("CTL-LN-OK{k}")) && text.contains(&format!("CTL-MV-OK{k}")), "an ungoverned link and rename into {} succeed under the same profile: {text}", r.display());
    }
    for (i, g) in governed.iter().enumerate() {
        let m = fs::metadata(g).unwrap_or_else(|e| panic!("{} moved: {e}", g.display()));
        assert_eq!(m.nlink(), 1, "{}: no new name", g.display());
        assert_eq!(fs::read(g).unwrap(), bytes[i], "{}: unchanged", g.display());
        for (k, r) in roots.iter().enumerate() {
            assert!(text.contains(&format!("LNREF{k}_{i}")) && text.contains(&format!("MVREF{k}_{i}")), "link and rename {k}/{i} were each refused: {text}");
            assert!(!r.join(format!("l{k}_{i}")).exists() && !r.join(format!("m{k}_{i}")).exists(), "no destination artifact in {}", r.display());
        }
    }

    // (2) The ownership and link-count conditions, each on a fresh fixture: the launch is decided under 6b.
    type Setup = Box<dyn Fn(&Path, &Path)>;
    let cases: Vec<(&str, Setup)> = vec![
        ("a governed directory with group write", Box::new(|ws: &Path, _: &Path| set_mode(&ws.join("team/specs"), 0o775))),
        ("a governed directory owned by another user", Box::new(|ws: &Path, _: &Path| crate::exec::TEST_FOREIGN_OWNED.lock().unwrap().push(ws.join("local/specs")))),
        ("a worktree ancestor owned by another user", Box::new(|ws: &Path, _: &Path| crate::exec::TEST_FOREIGN_OWNED.lock().unwrap().push(ws.join("worktrees")))),
        ("a governed file with a second link", Box::new(|ws: &Path, home: &Path| fs::hard_link(ws.join("local/specs/e4b.md"), home.join("second-name.md")).unwrap())),
    ];
    for (what, setup) in cases {
        let f = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Required);
        let ws = fs::canonicalize(f.root.join("workspaces/w")).unwrap();
        let home = fs::canonicalize(&f.root).unwrap();
        for d in ["team/specs", "local/specs"] {
            fs::create_dir_all(ws.join(d)).unwrap();
        }
        fs::write(ws.join("local/specs/e4b.md"), "G\n").unwrap();
        setup(&ws, &home);
        f.engine.broker.set_mode(Mode::ShellAuto);
        script(&f, vec![Step::tool("c1", "shell", json!({"command": "echo hi > x.txt"})), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), deny).await;
        assert_eq!(out.unwrap().status, Status::Done);
        assert_eq!(cards.len(), 1, "{what}: the line is not 6a, and asks");
        assert_eq!(cards[0].payload["boundary"], "6b", "{what}");
        assert!(intent(&f, "c1").is_none(), "{what}: nothing started");
    }
}

/// AC-A3-E4-2 (`direct_checks_the_loader`) at dispatch: a program whose startup chain fails (here, a non-empty `ld.so.preload` in a
/// test-built loader root) asks as `UnsandboxedExec` and never launches. Linux only: elsewhere the route asks before the chain.
#[tokio::test]
async fn ac_a3_e4_2_direct_checks_the_loader_at_dispatch() {
    if !crate::exec::ExecEnv::launches_opened_file(false) {
        eprintln!("SKIPPED ac_a3_e4_2 dispatch: this system cannot launch an opened file, so the line asks for its route first");
        return;
    }
    let r = crate::elfchain::tests::root();
    fs::write(r.root.join("etc/ld.so.preload"), "/tmp/evil.so\n").unwrap();
    let bin = tempfile::tempdir().unwrap();
    let b = fs::canonicalize(bin.path()).unwrap();
    crate::shell6b::TEST_TRUSTED_ROOTS.lock().unwrap().push(b.clone());
    fs::write(b.join("cat"), crate::elfchain::tests::elf(62, Some("/lib64/ld-linux-x86-64.so.2"), &["libc.so.6"], &[])).unwrap();
    set_mode(&b.join("cat"), 0o555);
    set_mode(&b, 0o555);
    let b2 = b.clone();
    let f = builder_fixture(vec![], move |c| {
        c.sandbox = SandboxMode::Off;
        c.env.insert("PATH".into(), format!("{}:/usr/bin:/bin", b2.display()));
    });
    *f.engine.exec.loader_root.lock().unwrap() = Some(r.root.clone());
    f.engine.broker.set_mode(Mode::ShellAuto);
    script(&f, vec![Step::tool("c1", "shell", json!({"command": "cat x"})), Step::text("done")], |_| {});
    let (out, cards) = drive(&f, spawn_task(&f), deny).await;
    set_mode(&b, 0o755);
    assert_eq!(out.unwrap().status, Status::Done);
    assert_eq!(cards.len(), 1);
    let why = cards[0].payload["why"].as_str().unwrap_or_default().to_string();
    assert!(why.contains("startup chain is not fixed") && why.contains("not empty"), "{why}");
    assert_eq!((cards[0].payload["danger"].as_str(), cards[0].payload["boundary"].as_str(), cards[0].tier), (Some("caution"), Some("6b"), ApprovalTier::Amber), "an unsandboxed-exec card");
    assert!(intent(&f, "c1").is_none(), "never launched");
}
