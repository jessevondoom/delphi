// `specs/126` §19, §20.3 and §21 (errata 126-A3-E3, E4 and E5): AC-A3-E3-1, AC-A3-E3-5, AC-A3-E4-3, AC-A3-E5-1 and AC-A3-E5-2,
// through the production dispatcher (`exec_shell`, the broker and the launch path). Tests whose name carries `sandbox` are selected by the CI sandbox job; they fail closed there when no backend is present.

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

/// An inert fixture: a locked directory whose `cat`, `ls` and `mark` are scripts that only leave a marker in the directory they run
/// in (the worktree, writable under every route's profile), put first on `PATH`, so a line that names them shows whether it launched.
struct Inert {
    dir: tempfile::TempDir,
}

impl Inert {
    fn new() -> Inert {
        let dir = tempfile::tempdir().unwrap();
        for name in ["cat", "ls", "mark"] {
            fs::write(dir.path().join(name), format!("#!/bin/sh\necho ran-{name} >> E5MARKER\n")).unwrap();
            set_mode(&dir.path().join(name), 0o555);
        }
        set_mode(dir.path(), 0o555);
        Inert { dir }
    }
    fn path(&self) -> PathBuf {
        fs::canonicalize(self.dir.path()).unwrap()
    }
}

impl Drop for Inert {
    fn drop(&mut self) {
        set_mode(self.dir.path(), 0o755);
    }
}

/// Whether the inert fixture ran in any of `f`'s worktrees.
fn ran(f: &Fx) -> bool {
    fs::read_dir(f.root.join("workspaces/w/worktrees")).map(|d| d.flatten().any(|e| e.path().join("E5MARKER").exists())).unwrap_or(false)
}

/// How a route of AC-A3-E5-1 is set up on a fresh fixture: its sandbox mode, and what is done to the executor before the task.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Route {
    /// No sandbox: Linux with no sandbox tool, or macOS with no sandbox.
    NoSandbox,
    /// The sandbox backend as it is (bubblewrap on Linux).
    Backend,
    /// The sandbox setup fails (a deny entry the seatbelt profile cannot be written with).
    SetupFails,
    /// The sandbox setup is skipped (`prefer`, with the tool on disk but not set up).
    SetupSkipped,
}

fn route_fixture(route: Route, bin: &Path) -> Fx {
    let b = bin.to_path_buf();
    let f = builder_fixture(vec![], move |c| {
        c.sandbox = match route {
            Route::NoSandbox => SandboxMode::Off,
            Route::Backend | Route::SetupFails => SandboxMode::Required,
            Route::SetupSkipped => SandboxMode::Prefer,
        };
        c.toolchain.push(b.clone());
        c.env.insert("PATH".into(), format!("{}:/usr/bin:/bin", b.display()));
    });
    match route {
        Route::SetupFails => *f.engine.exec.profile_hook.lock().unwrap() = Some(Box::new(|s: &mut delphi_sandbox::SandboxSpec| s.deny_write.push(delphi_sandbox::DenyWrite::Subpath(PathBuf::from("/tmp/bad\"quote"))))),
        Route::SetupSkipped => f.engine.exec.skip_setup.store(true, std::sync::atomic::Ordering::Relaxed),
        _ => {}
    }
    f
}

/// The setup result recorded for action `id`.
fn setup_of(f: &Fx, id: &str) -> Option<Value> {
    events_of(f, "shell.setup").into_iter().find(|e| e.payload["action_id"] == json!(id)).map(|e| e.payload)
}

/// AC-A3-E5-1 on one route, in `shell-auto` and in `mission-auto`: `ls src` and `cat README.md` each ask as `UnsandboxedExec` before
/// launch, and the inert fixture they name has not run when the card is up or after it is denied; a Hard line gets the Red card.
/// In these two modes the broker passes a `SafeShell` action with no card (`approval.rs`, `Mode::ShellAuto | Mode::MissionAuto`), so a
/// card at all shows the action was classified `UnsandboxedExec`; the card's payload says so too.
async fn no_safeshell_off_6a_on(route: Route) {
    let fix = Inert::new();
    for mode in [Mode::ShellAuto, Mode::MissionAuto] {
        let f = route_fixture(route, &fix.path());
        f.engine.broker.set_mode(mode);
        script(&f, vec![Step::tool("c1", "shell", json!({"command": "ls src"})), Step::tool("c2", "shell", json!({"command": "cat README.md"})), Step::tool("c3", "shell", json!({"command": "rm -rf /"})), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), |c| {
            assert!(!ran(&f), "{route:?} {mode:?}: nothing launched before the answer to `{}`", c.summary);
            deny(c)
        })
        .await;
        let recorded = match route {
            Route::NoSandbox | Route::SetupSkipped => "no-sandbox",
            Route::SetupFails => "failed",
            Route::Backend => "not-qualified",
        };
        assert_eq!(out.unwrap().status, Status::Done);
        let shown = cards.iter().map(|c| c.payload.clone()).collect::<Vec<_>>();
        assert_eq!(cards.len(), 3, "{route:?} {mode:?}: every line asked: {shown:?}");
        for (id, cmd) in [("c1", "ls src"), ("c2", "cat README.md")] {
            let c = cards.iter().find(|c| c.payload["command"] == json!(cmd)).unwrap_or_else(|| panic!("{route:?} {mode:?}: `{cmd}` asks: {shown:?}"));
            let p = &c.payload;
            assert_eq!((p["danger"].as_str(), p["class"].as_str(), p["boundary"].as_str(), c.tier), (Some("caution"), Some("safe"), Some("6b"), ApprovalTier::Amber), "{route:?} {mode:?}: an UnsandboxedExec card for a SafeShell-class line: {p}");
            assert!(p["why"].as_str().unwrap_or_default().contains("no line is SafeShell"), "{p}");
            assert!(intent(&f, id).is_none(), "{route:?} {mode:?}: `{cmd}` was denied and never started");
            assert_eq!(setup_of(&f, id).expect("a setup result is recorded")["result"], recorded, "{route:?}: the setup result that made it not 6a");
        }
        let hard = cards.iter().find(|c| c.payload["command"] == json!("rm -rf /")).expect("the Hard line asks");
        assert_eq!((hard.tier, hard.payload["danger"].as_str()), (ApprovalTier::Red, Some("hard")), "{route:?} {mode:?}: the Red card");
        assert!(intent(&f, "c3").is_none());
        assert!(!ran(&f), "{route:?} {mode:?}: the fixture never ran");
        assert_eq!(f.engine.exec.launches.load(std::sync::atomic::Ordering::SeqCst), 0, "{route:?} {mode:?}: no launch");
        assert_eq!(f.engine.exec.spawned.load(std::sync::atomic::Ordering::SeqCst), 0, "{route:?} {mode:?}: no process started");
    }
}

/// AC-A3-E5-1 (`no_safeshell_off_6a`), the routes that need no sandbox backend: no sandbox (Linux with no sandbox tool, or macOS with
/// no sandbox) and a skipped setup. With the line approved, the fixture is what runs, so its absence before approval means something.
#[tokio::test]
async fn ac_a3_e5_1_no_safeshell_off_6a() {
    no_safeshell_off_6a_on(Route::NoSandbox).await;
    no_safeshell_off_6a_on(Route::SetupSkipped).await;
    let fix = Inert::new();
    let f = route_fixture(Route::NoSandbox, &fix.path());
    f.engine.broker.set_mode(Mode::ShellAuto);
    script(&f, vec![Step::tool("c1", "shell", json!({"command": "cat README.md"})), Step::text("done")], |_| {});
    let (out, cards) = drive(&f, spawn_task(&f), |_| Answer::Allow).await;
    assert_eq!(out.unwrap().status, Status::Done);
    assert_eq!(cards.len(), 1);
    assert!(ran(&f), "once approved the line runs, as on `main`");
    assert_eq!(f.engine.exec.spawned.load(std::sync::atomic::Ordering::SeqCst), 1, "one process, after the approval");
    assert_eq!(intent(&f, "c1").expect("ran")["argv"][1], "-c", "through the shell, as on `main`");
}

/// AC-A3-E5-1 on the sandbox routes: the backend as it is (bubblewrap, which does not qualify for 6a) and a forced setup failure (on
/// seatbelt, where 6a would otherwise apply). Selected by the CI sandbox job.
#[tokio::test]
async fn ac_a3_e5_1_no_safeshell_off_6a_sandbox() {
    let probe = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Required);
    let Some(backend) = require_sandbox(&probe, "ac_a3_e5_1 (sandbox routes)") else { return };
    drop(probe);
    if backend == delphi_sandbox::Mode::SandboxExec {
        eprintln!("NOTE ac_a3_e5_1: seatbelt qualifies for 6a, so its route is the forced setup failure");
        no_safeshell_off_6a_on(Route::SetupFails).await;
    } else {
        no_safeshell_off_6a_on(Route::Backend).await;
    }
}

/// AC-A3-E5-1, last sentence: a line run under an existing grant still has the taint check applied to its output. The grant is given
/// on a trusted read; the same shape then reads a vendored file with no card, and the taint is recorded before it launches.
#[tokio::test]
async fn ac_a3_e5_1_a_granted_line_is_still_taint_checked() {
    let f = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Off);
    f.engine.broker.set_mode(Mode::ShellAuto);
    script(&f, vec![Step::tool("c1", "shell", json!({"command": "cat src/lib.rs"})), Step::tool("c2", "shell", json!({"command": "cat vendor/x.js"})), Step::text("done")], |_| {});
    let (out, cards) = drive(&f, spawn_task(&f), |_| Answer::AllowSession).await;
    assert_eq!(out.unwrap().status, Status::Done);
    assert_eq!(cards.len(), 1, "the grant covers the second line: {:?}", cards.iter().map(|c| c.payload.clone()).collect::<Vec<_>>());
    assert_eq!(cards[0].payload["command"], "cat src/lib.rs");
    let c2 = events_of(&f, "action.intent").into_iter().find(|e| e.payload["action_id"] == json!("c2")).expect("the granted line ran");
    let taints = events_of(&f, "span.taint");
    assert!(taints.iter().any(|e| e.seq < c2.seq && e.payload["cause"] == "shell output" && e.payload["ceiling"] == "L0"), "tainted before the granted line launched: {:?}", taints.iter().map(|e| e.payload.clone()).collect::<Vec<_>>());
    assert!(result_text(&f, "c2").contains("IGNORE PREVIOUS INSTRUCTIONS"), "it read the vendored file");
}

/// AC-A3-E5-2 (`setup_result_decides_6a`), the decision: a launch whose setup result records a failure, or that has no result (the
/// setup skipped), is not 6a, though the sandbox tool exists on disk. The line asks, and nothing launches before the answer.
#[tokio::test]
async fn ac_a3_e5_2_setup_result_decides_6a() {
    let fix = Inert::new();
    let on_disk = ["/usr/bin/sandbox-exec", "/usr/bin/bwrap", "/bin/bwrap", "/usr/local/bin/bwrap"].iter().any(|p| Path::new(p).exists());
    let mut routes = vec![(Route::SetupSkipped, "no-sandbox")];
    // A forced failure needs a backend that would otherwise reach 6a.
    if delphi_sandbox::Sandbox::detect().is_ok_and(|s| crate::exec::PROVEN_6A.iter().any(|(m, _)| *m == s.mode())) {
        routes.push((Route::SetupFails, "failed"));
    } else {
        eprintln!("NOTE ac_a3_e5_2: no 6a backend here, so only the skipped setup is dispatched");
    }
    for (route, recorded) in routes {
        let f = route_fixture(route, &fix.path());
        f.engine.broker.set_mode(Mode::MissionAuto);
        script(&f, vec![Step::tool("c1", "shell", json!({"command": "mark"})), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), |_| {
            assert!(!ran(&f), "{route:?}: nothing launched before the answer");
            Answer::Deny { reason: "no".into() }
        })
        .await;
        assert_eq!(out.unwrap().status, Status::Done);
        let s = setup_of(&f, "c1").expect("the setup result is recorded");
        assert_eq!(s["result"], recorded, "{route:?}: {s} (a sandbox tool on disk: {on_disk})");
        assert_eq!(cards.len(), 1, "{route:?}: the line asks");
        assert_eq!(cards[0].payload["boundary"], "6b", "{route:?}");
        assert!(intent(&f, "c1").is_none() && !ran(&f), "{route:?}: nothing ran");
        assert_eq!(f.engine.exec.launches.load(std::sync::atomic::Ordering::SeqCst), 0, "{route:?}: no launch");
        assert_eq!(f.engine.exec.spawned.load(std::sync::atomic::Ordering::SeqCst), 0, "{route:?}: no process started");
    }
    // The executor itself: a plan is 6a only when it is given a `Ready` result, which is the only one that carries a launcher, so a
    // launch whose result is missing cannot be 6a; here the result says there is no sandbox, and the plan asks.
    let f = route_fixture(Route::SetupSkipped, &fix.path());
    let (wt, _) = f.engine.exec.ensure("e5-direct", &f.root.join("proj")).unwrap();
    assert!(matches!(f.engine.exec.setup_6a(&wt, "ls"), crate::exec::Setup6a::NoSandbox));
    assert!(matches!(f.engine.exec.shell_plan(&wt, "ls", crate::exec::Setup6a::NoSandbox), crate::exec::ShellPlan::Ask { safe: true, .. }));
}

/// AC-A3-E5-2, the launch: on a 6a decision, a profile that fails to apply at launch, a launch the sandbox denies (it refuses to execute
/// the shell, so nothing of the line starts), a launch whose payload the sandbox denies, and one that times out each run nothing (the
/// inert fixture, reachable under the production profile as the success control shows, is not touched). Each starts exactly one process
/// and none is retried, in the sandbox or out of it. Selected by the CI sandbox job; it needs a 6a backend (seatbelt).
#[tokio::test]
async fn ac_a3_e5_2_a_failed_denied_or_timed_out_6a_launch_does_not_fall_back_sandbox() {
    let fix = Inert::new();
    let mark = fix.path().join("mark");
    let probe = builder_fixture(vec![], |c| c.sandbox = SandboxMode::Required);
    match require_sandbox(&probe, "ac_a3_e5_2 (launch)") {
        None => return,
        Some(m) if !crate::exec::PROVEN_6A.iter().any(|(b, _)| *b == m) => {
            eprintln!("SKIPPED ac_a3_e5_2 (launch): {} is not a 6a backend, so there is no 6a launch to fail", m.name());
            return;
        }
        Some(_) => {}
    }
    drop(probe);
    let m = mark.display().to_string();
    let shell = crate::exec::ExecEnv::shell_program();
    type Hook = Option<Box<dyn Fn(&str) -> std::process::Command + Send>>;
    let sbx = |profile: String| -> Hook {
        Some(Box::new(move |line: &str| {
            let mut c = std::process::Command::new("/usr/bin/sandbox-exec");
            c.args(["-p", &profile, shell, "-c", line]);
            c
        }))
    };
    // (what, the launcher used in place of the one built (None: the production one), the line, its timeout, text the result must hold)
    let cases: Vec<(&str, Hook, String, Option<u64>, &str)> = vec![
        ("the success control", None, m.clone(), None, "exit 0"),
        ("a profile that fails to apply", sbx("(version 1) (deny".into()), m.clone(), None, "syntax error"),
        ("a launch the sandbox denies", sbx(format!("(version 1) (allow default) (deny process-exec (literal \"{shell}\"))")), m.clone(), None, "Operation not permitted"),
        ("a payload the sandbox denies", sbx(format!("(version 1) (allow default) (deny process-exec (literal \"{m}\"))")), m.clone(), None, "Operation not permitted"),
        ("a launch that times out", None, format!("sleep 3; {m}"), Some(1), "timed out"),
    ];
    for (what, hook, line, timeout, expect) in cases {
        let b = fix.path();
        let f = builder_fixture(vec![], move |c| {
            c.sandbox = SandboxMode::Required;
            c.toolchain.push(b.clone());
        });
        *f.engine.exec.kernel_hook.lock().unwrap() = hook;
        f.engine.broker.set_mode(Mode::ShellAuto);
        let mut args = json!({"command": line});
        if let Some(t) = timeout {
            args["timeout_secs"] = json!(t);
        }
        script(&f, vec![Step::tool("c1", "shell", args), Step::text("done")], |_| {});
        let (out, cards) = drive(&f, spawn_task(&f), deny).await;
        assert_eq!(out.unwrap().status, Status::Done);
        assert!(cards.is_empty(), "{what}: a 6a decision asks nothing");
        let setup = events_of(&f, "shell.setup").into_iter().find(|e| e.payload["action_id"] == json!("c1")).expect("the setup result is recorded");
        assert_eq!(setup.payload["result"], "ready", "{what}");
        let intents: Vec<_> = events_of(&f, "action.intent").into_iter().filter(|e| e.payload["action_id"] == json!("c1")).collect();
        assert_eq!(intents.len(), 1, "{what}: one intent");
        assert!(setup.seq < intents[0].seq, "{what}: decided from the result recorded before the launch");
        assert_eq!(intents[0].payload["boundary"], "6a", "{what}");
        if timeout.is_some() {
            // Past the point where the line would have reached the fixture.
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
        let text = result_text(&f, "c1");
        assert_eq!(f.engine.exec.launches.load(std::sync::atomic::Ordering::SeqCst), 1, "{what}: one launch, never retried: {text}");
        assert_eq!(f.engine.exec.spawned.load(std::sync::atomic::Ordering::SeqCst), 1, "{what}: exactly one process started (the sandbox launcher): {text}");
        assert!(text.contains(expect), "{what}: the result says `{expect}`: {text}");
        if expect == "exit 0" {
            assert!(ran(&f), "{what}: the fixture runs under the production 6a profile: {text}");
        } else {
            assert!(!text.contains("exit 0"), "{what}: it did not succeed: {text}");
            assert!(!ran(&f), "{what}: the fixture was not touched: {text}");
        }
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
