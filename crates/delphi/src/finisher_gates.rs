//! `delphi forge finish --gates` (spec 135 §14.4, F1b): the three gates of `AGENTS.md`, run in order in the checkout as the
//! operator's own process (not sandboxed: the finisher is a terminal command), stopping at the first that fails. A failing
//! `cargo test` is rerun once for its failing tests only, by name with `--exact`; a test that passes on the rerun is `flaky`
//! and the gate passes with that note, as `delphi-engine` `finalize.rs` does for a Builder. When `cargo nextest` is
//! installed (spec 125-A1 rule 5) the tests run as CI runs them instead: nextest's `ci` profile, whose own single retry
//! replaces the rerun here (its FLAKY tests are named the same way), then the doc tests by `cargo test --doc`. The process
//! start is behind [`Runner`], so the tests use a fake. With a fast tier first (spec 135 §14.12, H1, [`run_tiered`]): the
//! tests and Clippy of the crates the change reaches (`finisher_fast.rs`), then the lint, and only when those pass the full
//! gates (not with `--fast-only`).

use crate::finisher_fast::Selection;
use std::path::{Path, PathBuf};

/// One command to run: a program, its arguments and the variables added to the operator's environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateCmd {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(&'static str, &'static str)>,
}

/// What a run gave: whether the program started at all, whether it exited 0, and its standard output and error together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// False when the program could not be started (`cargo` not found, say): the gate fails, never passes.
    pub started: bool,
    pub ok: bool,
    pub output: String,
}

/// Starts a gate's process in the checkout. [`SystemRunner`] is the real one.
pub trait Runner {
    fn run(&mut self, repo: &Path, cmd: &GateCmd) -> Ran;
    /// Whether `cargo nextest` can be run here. When it can, the tests run as CI runs them (spec 125-A1): nextest's `ci`
    /// profile, which retries a failing test once itself. A runner that does not say so has none (the tests' fakes).
    fn has_nextest(&mut self, _repo: &Path) -> bool {
        false
    }
    /// Run a cargo child of a build slot (spec 135 §23.2.5): `env` added to its environment, niceness 19 set before it runs,
    /// and `spawned` called with its PID right after the spawn, before it is waited on. When `spawned` fails the child is still
    /// waited on (never signalled) and the run is reported failed with the reason. A runner that does not override this (the
    /// older tests' fakes) runs `cmd` as [`Runner::run`] does.
    fn run_child(&mut self, repo: &Path, cmd: &GateCmd, _env: &[(String, String)], _spawned: &mut dyn FnMut(u32) -> Result<(), String>) -> Ran {
        self.run(repo, cmd)
    }
    /// Why no further cargo child may start (a build slot's band or record, §23.2.5), once that is so; `None` otherwise.
    fn halted(&self) -> Option<String> {
        None
    }
}

/// The operator's own process, in the checkout, its output read after it ends (and its start printed to standard error,
/// since `cargo test --workspace` takes minutes).
pub struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&mut self, repo: &Path, cmd: &GateCmd) -> Ran {
        system_run(repo, cmd, &[], false, &mut |_| Ok(()))
    }

    /// Asked through [`Runner::run`], the one place this file starts a process.
    fn has_nextest(&mut self, repo: &Path) -> bool {
        let r = self.run(repo, &GateCmd { program: "cargo".into(), args: strs(&["nextest", "--version"]), env: Vec::new() });
        r.started && r.ok
    }

    fn run_child(&mut self, repo: &Path, cmd: &GateCmd, env: &[(String, String)], spawned: &mut dyn FnMut(u32) -> Result<(), String>) -> Ran {
        system_run(repo, cmd, env, true, spawned)
    }
}

/// The one process start of this file: `cmd` in `repo`, its output to a fresh log read after it ends. With `nice`, niceness 19
/// is set in the child before it runs (its own priority only; no other process is touched). `spawned` gets the child's PID
/// right after the spawn.
fn system_run(repo: &Path, cmd: &GateCmd, extra: &[(String, String)], nice: bool, spawned: &mut dyn FnMut(u32) -> Result<(), String>) -> Ran {
    eprintln!("running: {}", shown(cmd));
    // Standard output and error go to one file, so the last lines keep their order.
    // A fresh name, never the clock's (spec 125, R7), created exclusively.
    let (log, file) = match delphi_core::tempname::create_file(&std::env::temp_dir(), "delphi-forge-gate", ".log") {
        Ok(made) => made,
        Err(e) => return Ran { started: false, ok: false, output: format!("cannot create a gate log in {}: {}", std::env::temp_dir().display(), e) },
    };
    let err_file = match file.try_clone() {
        Ok(f) => f,
        Err(e) => return Ran { started: false, ok: false, output: format!("cannot open the gate log {}: {}", log.display(), e) },
    };
    let mut command = std::process::Command::new(&cmd.program);
    // A gate's child never carries a slot id (spec 135 AC-A9-8): removed last, whatever the caller's environment or `extra` hold.
    command.args(&cmd.args).envs(cmd.env.iter().copied()).envs(extra.iter().map(|(k, v)| (k.as_str(), v.as_str()))).env_remove("DELPHI_SLOT_ID").current_dir(repo).stdin(std::process::Stdio::null()).stdout(file).stderr(err_file);
    #[cfg(unix)]
    if nice {
        use std::os::unix::process::CommandExt;
        // SAFETY: setpriority is async-signal-safe and touches only the child itself (who 0) before it execs.
        unsafe {
            command.pre_exec(|| {
                libc::setpriority(libc::PRIO_PROCESS as _, 0, 19);
                Ok(())
            });
        }
    }
    #[cfg(not(unix))]
    let _ = nice;
    let mut record_err = None;
    let status = command.spawn().and_then(|mut child| {
        if let Err(e) = spawned(child.id()) {
            record_err = Some(e);
        }
        child.wait()
    });
    let mut output = String::from_utf8_lossy(&std::fs::read(&log).unwrap_or_default()).into_owned();
    let _ = std::fs::remove_file(&log);
    if let Some(e) = record_err {
        output.push_str(&format!("\nthe build slot could not record this process ({}); a failed record never passes", e));
        return Ran { started: true, ok: false, output };
    }
    match status {
        Ok(s) => Ran { started: true, ok: s.success(), output },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ran { started: false, ok: false, output: format!("{}`{}` was not found (is it on PATH?), so this gate did not run: it FAILED, it did not pass", output, cmd.program.display()) },
        Err(e) => Ran { started: false, ok: false, output: format!("{}cannot start `{}`: {}; this gate did not run: it FAILED, it did not pass", output, cmd.program.display(), e) },
    }
}

/// What a build slot does around each cargo child of the gates (spec 135 §23.2.5; `finisher_slot.rs`).
pub trait SpawnHook {
    /// At the step boundary before a cargo child: renew, and wait out a band other than `build` (E1 item 1). `Err(why)` when
    /// the child must not start (`band api`, a lost slot).
    fn before_cargo(&mut self) -> Result<(), String>;
    /// The variables the child's environment gets (`CARGO_BUILD_JOBS` and the lean ones).
    fn env(&self) -> Vec<(String, String)>;
    /// Right after the spawn: record the child in the entry's `seen`.
    fn spawned(&mut self, pid: u32) -> Result<(), String>;
}

/// A runner whose cargo children run under a build slot: each passes [`SpawnHook::before_cargo`] first, gets the hook's
/// environment and niceness, and is recorded right after its spawn. Once a child may not start, or one could not be recorded,
/// no further cargo child starts ([`Runner::halted`]). Other programs (git, the lint) run as the inner runner runs them.
pub struct Slotted<'a, 'r> {
    pub inner: &'a mut (dyn Runner + 'r),
    pub hook: &'a mut (dyn SpawnHook + 'a),
    pub halt: Option<String>,
}

impl Runner for Slotted<'_, '_> {
    fn run(&mut self, repo: &Path, cmd: &GateCmd) -> Ran {
        if cmd.program != Path::new("cargo") {
            return self.inner.run(repo, cmd);
        }
        if let Some(h) = &self.halt {
            return Ran { started: false, ok: false, output: format!("not run ({})", h) };
        }
        if let Err(why) = self.hook.before_cargo() {
            self.halt = Some(why.clone());
            return Ran { started: false, ok: false, output: format!("not run ({})", why) };
        }
        let env = self.hook.env();
        let hook = &mut *self.hook;
        let mut failed = None;
        let ran = self.inner.run_child(repo, cmd, &env, &mut |pid| {
            let r = hook.spawned(pid);
            if let Err(e) = &r {
                failed = Some(e.clone());
            }
            r
        });
        if let Some(e) = failed {
            self.halt = Some(format!("the build slot could not record a gate's process: {}", e));
        }
        ran
    }
    fn has_nextest(&mut self, repo: &Path) -> bool {
        self.inner.has_nextest(repo)
    }
    fn halted(&self) -> Option<String> {
        self.halt.clone()
    }
}

/// A gate as the operator would type it.
pub fn shown(cmd: &GateCmd) -> String {
    let mut s = String::new();
    for (k, v) in &cmd.env {
        s.push_str(&format!("{}={} ", k, v));
    }
    s.push_str(&cmd.program.display().to_string());
    for a in &cmd.args {
        s.push(' ');
        s.push_str(a);
    }
    s
}

const LEAN: [(&str, &str); 2] = [("CARGO_INCREMENTAL", "0"), ("CARGO_PROFILE_DEV_DEBUG", "0")];

fn strs(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// The three gates of `AGENTS.md`. `cargo test` takes `--no-fail-fast`, so a failing test binary does not hide the tests of
/// the next one (the rerun would otherwise pass with those never run). The lint runs this executable, not `cargo run`.
pub fn commands(exe: &Path, repo: &Path) -> [GateCmd; 3] {
    [
        GateCmd { program: "cargo".into(), args: strs(&["test", "--workspace", "--locked", "--no-fail-fast"]), env: LEAN.to_vec() },
        GateCmd { program: "cargo".into(), args: strs(&["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"]), env: Vec::new() },
        GateCmd { program: exe.to_path_buf(), args: vec!["lint".into(), "--repo".into(), repo.display().to_string()], env: Vec::new() },
    ]
}

/// The gates when nextest is installed (spec 125-A1 rule 5): the same tests as `cargo test --workspace`, split as CI splits
/// them. nextest's `ci` profile (`.config/nextest.toml`) runs every test but the doc tests and retries a failing one once
/// itself; the doc tests, which nextest does not run, follow with `cargo test --doc` and are not retried. Then Clippy and
/// the lint as in [`commands`].
pub fn nextest_commands(exe: &Path, repo: &Path) -> [GateCmd; 4] {
    let [_, clippy, lint] = commands(exe, repo);
    [
        GateCmd { program: "cargo".into(), args: strs(&["nextest", "run", "--workspace", "--locked", "--profile", "ci"]), env: LEAN.to_vec() },
        GateCmd { program: "cargo".into(), args: strs(&["test", "--workspace", "--locked", "--doc"]), env: LEAN.to_vec() },
        clippy,
        lint,
    ]
}

/// The tests nextest reports as flaky: its `FLAKY <try>/<tries> [ <time>] <binary> <test>` lines, as `<binary> <test>`.
pub fn nextest_flaky(output: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for l in output.lines() {
        let Some(rest) = l.trim_start().strip_prefix("FLAKY ") else { continue };
        let Some((_, name)) = rest.split_once("] ") else { continue };
        let name = name.trim();
        if !name.is_empty() && !names.iter().any(|x| x == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// The rerun of `cargo test` for the named tests only. The names go to every test binary of the workspace; a binary that
/// has none of them runs nothing, so this builds once more and runs only those tests.
fn rerun(names: &[String], scope: &Scope) -> GateCmd {
    let mut args = strs(&["test"]);
    args.extend(scope.args());
    args.extend(strs(&["--locked", "--no-fail-fast", "--"]));
    args.extend(names.iter().cloned());
    args.push("--exact".into());
    GateCmd { program: "cargo".into(), args, env: LEAN.to_vec() }
}

/// The names of the tests libtest reported failed: the `test <name> ... FAILED` lines and each `failures:` list (the one of
/// bare indented names, not the one of `---- <name> stdout ----` sections), over every test binary of the output.
pub fn failed_tests(output: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        let n = n.trim();
        if !n.is_empty() && !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    };
    let lines: Vec<&str> = output.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if let Some(n) = l.strip_prefix("test ").and_then(|r| r.strip_suffix(" ... FAILED")) {
            add(n);
        }
        if l.trim_end() == "failures:" && lines.get(i + 1).is_some_and(|n| n.starts_with("    ") && !n.trim().is_empty()) {
            i += 1;
            while i < lines.len() && lines[i].starts_with("    ") && !lines[i].trim().is_empty() {
                add(lines[i]);
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    names
}

/// The tests the output says passed (`test <name> ... ok`).
fn passed_tests(output: &str) -> Vec<String> {
    output.lines().filter_map(|l| l.strip_prefix("test ").and_then(|r| r.strip_suffix(" ... ok"))).map(|n| n.trim().to_string()).collect()
}

/// How a gate ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Exited 0, or every failing test passed on its rerun (those are named in `flaky`).
    Passed,
    /// Failed; `tail` is the last 40 lines of the failing run.
    Failed { tail: String },
    /// Not run, because an earlier gate failed.
    NotRun,
    /// Not run, because the build slot held it back (spec 135 §23.2.5, E1 item 1): `band <band>`, or a lost or unrecorded slot.
    Held { why: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateResult {
    pub shown: String,
    pub state: State,
    pub flaky: Vec<String>,
}

const TAIL_LINES: usize = 40;

fn tail(output: &str) -> String {
    let lines: Vec<&str> = output.lines().collect();
    lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n")
}

/// Runs the gates in order and stops at the first that fails; the rest are `NotRun`. With nextest installed the tests run
/// by [`nextest_commands`] and nextest does the one retry; without, by [`commands`] and a failing test is rerun here. The
/// finisher runs [`run_tiered`]; this is the full gates alone, as its tests drive them.
#[cfg(test)]
pub fn run(repo: &Path, exe: &Path, runner: &mut dyn Runner) -> Vec<GateResult> {
    let nextest = runner.has_nextest(repo);
    run_cmds(repo, runner, full_commands(exe, repo, nextest), nextest, &Scope::Workspace)
}

fn full_commands(exe: &Path, repo: &Path, nextest: bool) -> Vec<GateCmd> {
    if nextest {
        nextest_commands(exe, repo).to_vec()
    } else {
        commands(exe, repo).to_vec()
    }
}

/// Which crates a tier's tests build: the workspace, or the named packages (the fast tier).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Workspace,
    Packages(Vec<String>),
}

impl Scope {
    fn args(&self) -> Vec<String> {
        match self {
            Scope::Workspace => strs(&["--workspace"]),
            Scope::Packages(ps) => ps.iter().flat_map(|p| ["-p".to_string(), p.clone()]).collect(),
        }
    }
}

/// The fast tier's gates for `packages`: their tests (with nextest's `ci` profile when it is installed, but no doc tests,
/// which `cargo test -p <a binary crate> --doc` cannot run; the full gates run them), Clippy on their targets, the lint.
pub fn fast_commands(exe: &Path, repo: &Path, packages: &[String], nextest: bool) -> Vec<GateCmd> {
    let scope = Scope::Packages(packages.to_vec()).args();
    let [_, _, lint] = commands(exe, repo);
    let mut test = if nextest { strs(&["nextest", "run"]) } else { strs(&["test"]) };
    test.extend(scope.iter().cloned());
    test.extend(if nextest { strs(&["--locked", "--profile", "ci"]) } else { strs(&["--locked", "--no-fail-fast"]) });
    let mut clippy = strs(&["clippy"]);
    clippy.extend(scope);
    clippy.extend(strs(&["--all-targets", "--locked", "--", "-D", "warnings"]));
    vec![GateCmd { program: "cargo".into(), args: test, env: LEAN.to_vec() }, GateCmd { program: "cargo".into(), args: clippy, env: Vec::new() }, lint]
}

/// `cmds` in order, the first being the tests of `scope` (retried by nextest, or rerun here by name), stopping at the first
/// that fails.
fn run_cmds(repo: &Path, runner: &mut dyn Runner, cmds: Vec<GateCmd>, nextest: bool, scope: &Scope) -> Vec<GateResult> {
    let mut out = Vec::new();
    let mut stopped = false;
    for (i, cmd) in cmds.into_iter().enumerate() {
        let shown = shown(&cmd);
        if let Some(why) = runner.halted() {
            out.push(GateResult { shown, state: State::Held { why }, flaky: Vec::new() });
            continue;
        }
        if stopped {
            out.push(GateResult { shown, state: State::NotRun, flaky: Vec::new() });
            continue;
        }
        let first = runner.run(repo, &cmd);
        let held = if first.started { None } else { runner.halted() };
        let (state, flaky) = if let Some(why) = held {
            (State::Held { why }, Vec::new())
        } else if nextest && i == 0 {
            // nextest has already retried each failing test once: a pass is a pass (its flaky tests named), a failure is final.
            if first.started && first.ok { (State::Passed, nextest_flaky(&first.output)) } else { (State::Failed { tail: tail(&first.output) }, Vec::new()) }
        } else if first.started && first.ok {
            (State::Passed, Vec::new())
        } else if i == 0 && first.started {
            test_rerun(repo, runner, &first, scope)
        } else {
            (State::Failed { tail: tail(&first.output) }, Vec::new())
        };
        stopped = matches!(state, State::Failed { .. } | State::Held { .. });
        out.push(GateResult { shown, state, flaky });
    }
    out
}

/// The gates run with a fast tier first (§14.12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tiered {
    pub selection: Selection,
    /// The fast tier's results; empty when every crate is selected (the full gates are then the only tier).
    pub fast: Vec<GateResult>,
    /// The full gates; `None` when the fast tier failed or `--fast-only` stopped after it. For a change on the documentation
    /// fast path (`docs`), the lint and the spec checks.
    pub full: Option<Vec<GateResult>>,
    pub fast_only: bool,
    /// The change is inside the documentation fast path (spec 094 §20.3; spec 135 §16.5): only [`docs_commands`] ran.
    pub docs: bool,
}

impl Tiered {
    /// Why the build slot held a fast-tier gate back (`band api`, a lost slot), if it did (spec 135 §23.2.5).
    pub fn fast_held(&self) -> Option<&str> {
        self.fast.iter().find_map(|g| match &g.state {
            State::Held { why } => Some(why.as_str()),
            _ => None,
        })
    }

    /// Why the full gates did not run after the fast tier: the slot's reason when it held a gate back, else a failure.
    pub fn fast_stop(&self) -> String {
        self.fast_held().map(str::to_string).unwrap_or_else(|| "the fast tier failed".into())
    }

    /// Whether every gate that had to run ran and passed (with `--fast-only` the full gates do not have to run here).
    pub fn passed(&self) -> bool {
        let ok = |rs: &[GateResult]| rs.iter().all(|g| g.state == State::Passed);
        ok(&self.fast) && match &self.full {
            Some(f) => ok(f),
            None => self.fast_only && !self.fast.is_empty(),
        }
    }

    /// The receipt's tier (spec 135 §16.5): `docs` for the documentation fast path, `fast` when `--fast-only` stopped after the
    /// fast tier, else `full` (also when the fast tier failed and the full gates never ran: the receipt then shows a failure).
    pub fn tier(&self) -> &'static str {
        if self.docs {
            "docs"
        } else if self.full.is_none() && self.fast_only {
            "fast"
        } else {
            "full"
        }
    }
}

/// Is every changed file on the documentation fast path's allow list (spec 094 §20.3, `.github/scripts/docs_only.sh`), and still
/// a file in the checkout (a deleted or renamed one is not: CI's fast path takes only added and modified files)? Fails closed:
/// an empty list is `false`.
pub fn docs_only(repo: &Path, changed: &[String]) -> bool {
    let allowed = |p: &str| {
        if p.starts_with("docs/reference/") || p.contains("..") {
            return false;
        }
        matches!(p, "README.md" | "CHANGELOG.md") || p.starts_with("compiled/") || (p.ends_with(".md") && ["changelog.d/", "docs/", "missions/", "specs/"].iter().any(|d| p.starts_with(d)))
    };
    !changed.is_empty() && changed.iter().all(|p| allowed(p) && repo.join(p).is_file())
}

/// The gates of a change on the documentation fast path (spec 135 §16.5): the spec checks and the generated-reference test
/// (`spec_refs`, `compiled_specs`, `docs`), then the lint, as CI's fast path runs them.
pub fn docs_commands(exe: &Path, repo: &Path) -> Vec<GateCmd> {
    let [_, _, lint] = commands(exe, repo);
    vec![GateCmd { program: "cargo".into(), args: strs(&["test", "--locked", "-p", "delphi", "--test", "spec_refs", "--test", "compiled_specs", "--test", "docs"]), env: LEAN.to_vec() }, lint]
}

/// What `run_tiered` says when the change is on the documentation fast path.
const DOCS_WHY: &str = "every changed file is documentation, a spec or a compiled view (spec 094 §20.3)";

/// The fast tier, then (unless `fast_only`) the full gates; a failing fast tier stops there. When the change reaches every
/// crate there is no fast tier and the full gates run, `--fast-only` or not. A change on the documentation fast path runs
/// [`docs_commands`] only.
pub fn run_tiered(repo: &Path, exe: &Path, runner: &mut dyn Runner, fast_only: bool) -> Tiered {
    let nextest = runner.has_nextest(repo);
    let changed = crate::finisher_fast::changed_files(repo, runner);
    if changed.as_ref().is_ok_and(|c| docs_only(repo, c)) {
        let full = run_cmds(repo, runner, docs_commands(exe, repo), false, &Scope::Packages(vec!["delphi".into()]));
        return Tiered { selection: Selection::All { why: DOCS_WHY.into() }, fast: Vec::new(), full: Some(full), fast_only, docs: true };
    }
    let selection = crate::finisher_fast::selection_of(changed, repo, runner);
    let (fast, run_full) = match &selection {
        Selection::All { .. } => (Vec::new(), true),
        Selection::Crates { crates, .. } => {
            let fast = run_cmds(repo, runner, fast_commands(exe, repo, crates, nextest), nextest, &Scope::Packages(crates.clone()));
            let ok = fast.iter().all(|g| g.state == State::Passed);
            (fast, ok && !fast_only)
        }
    };
    let full = run_full.then(|| run_cmds(repo, runner, full_commands(exe, repo, nextest), nextest, &Scope::Workspace));
    Tiered { selection, fast, full, fast_only, docs: false }
}

/// Printed when `--fast-only` skipped the full gates.
pub const FAST_ONLY_NOTE: &str = "full gates: not run (--fast-only). The fast tier is an early check, not the gate: AGENTS.md still requires the three full gates to pass before you commit or push (`delphi forge finish --gates`).";

/// The finisher's printed report of a tiered run.
pub fn report_tiered(t: &Tiered) -> String {
    let mut s = String::new();
    if t.docs {
        s.push_str(&format!("documentation fast path: {}; the lint and the spec checks run\n", DOCS_WHY));
        s.push_str(&report(t.full.as_deref().unwrap_or_default()).replacen("gates:", "docs gates:", 1));
        return s;
    }
    match &t.selection {
        Selection::All { why } => s.push_str(&format!("fast tier: skipped, every crate is selected ({}); the full gates run\n", why)),
        Selection::Crates { crates, why } => {
            s.push_str(&format!("fast tier: {}\n", crates.join(", ")));
            for w in why {
                s.push_str(&format!("  {}\n", w));
            }
            s.push_str(&report(&t.fast).replacen("gates:", "fast tier gates:", 1));
        }
    }
    match &t.full {
        Some(f) => s.push_str(&report(f).replacen("gates:", "full gates:", 1)),
        None if t.fast_only && t.passed() => {
            s.push_str(FAST_ONLY_NOTE);
            s.push('\n');
        }
        None => s.push_str(&format!("full gates: not run ({})\n", t.fast_stop())),
    }
    s
}

/// The `Checked` lines of a tiered run: the fast tier's gates, labelled, then the full gates, unticked when not run.
pub fn checked_lines_tiered(t: &Tiered, exe: &Path, repo: &Path) -> String {
    let mut s = String::new();
    for l in checked_lines(&t.fast).lines() {
        s.push_str(&l.replacen("] `", "] fast tier: `", 1));
        s.push('\n');
    }
    match &t.full {
        Some(f) => s.push_str(&checked_lines(f)),
        None => {
            let why = match t.fast_held() {
                Some(h) => format!("not run: {}", h),
                None if t.fast_only => "not run: --fast-only; required before you commit or push".into(),
                None => "not run: the fast tier failed".into(),
            };
            for c in commands(exe, repo) {
                s.push_str(&format!("- [ ] `{}` ({})\n", shown(&c), why));
            }
        }
    }
    s
}

/// A failing `cargo test`: rerun once for the failing tests; the gate passes only when each of them is seen passing.
fn test_rerun(repo: &Path, runner: &mut dyn Runner, first: &Ran, scope: &Scope) -> (State, Vec<String>) {
    let names = failed_tests(&first.output);
    if names.is_empty() {
        // A build error, a crashed binary: nothing to rerun by name.
        return (State::Failed { tail: tail(&first.output) }, Vec::new());
    }
    let second = runner.run(repo, &rerun(&names, scope));
    if !second.started {
        return (State::Failed { tail: tail(&second.output) }, Vec::new());
    }
    let passed = passed_tests(&second.output);
    let again = failed_tests(&second.output);
    if second.ok && again.is_empty() && names.iter().all(|n| passed.contains(n)) {
        (State::Passed, names)
    } else {
        let mut t = format!("did not pass on the rerun: {}\n", names.iter().filter(|n| !passed.contains(n)).cloned().collect::<Vec<_>>().join(", "));
        t.push_str(&tail(&second.output));
        (State::Failed { tail: t }, Vec::new())
    }
}

/// The finisher's printed report of the gates.
pub fn report(results: &[GateResult]) -> String {
    let mut s = String::from("gates:\n");
    for (i, r) in results.iter().enumerate() {
        match &r.state {
            State::Passed if r.flaky.is_empty() => s.push_str(&format!("  {}/{} passed: {}\n", i + 1, results.len(), r.shown)),
            State::Passed => s.push_str(&format!("  {}/{} passed, flaky (failed, then passed on a rerun): {}: {}\n", i + 1, results.len(), r.flaky.join(", "), r.shown)),
            State::Failed { tail } => {
                s.push_str(&format!("  {}/{} FAILED: {}\n  last lines:\n", i + 1, results.len(), r.shown));
                for l in tail.lines() {
                    s.push_str(&format!("    {}\n", l));
                }
            }
            State::NotRun => s.push_str(&format!("  {}/{} not run (an earlier gate failed): {}\n", i + 1, results.len(), r.shown)),
            State::Held { why } => s.push_str(&format!("  {}/{} not run ({}): {}\n", i + 1, results.len(), why, r.shown)),
        }
    }
    s
}

/// The `Checked` lines of the pull request body: ticked when passed, with the flaky tests named.
pub fn checked_lines(results: &[GateResult]) -> String {
    let mut s = String::new();
    for r in results {
        let line = match &r.state {
            State::Passed if r.flaky.is_empty() => format!("- [x] `{}`", r.shown),
            State::Passed => format!("- [x] `{}` (flaky, passed on a rerun: {})", r.shown, r.flaky.iter().map(|n| format!("`{}`", n)).collect::<Vec<_>>().join(", ")),
            State::Failed { .. } => format!("- [ ] `{}` (FAILED)", r.shown),
            State::NotRun => format!("- [ ] `{}` (not run: an earlier gate failed)", r.shown),
            State::Held { why } => format!("- [ ] `{}` (not run: {})", r.shown, why),
        };
        s.push_str(&line);
        s.push('\n');
    }
    s
}

// ── The gate receipt (spec 135 §16.5, T1) ───────────────────────────────────────────────────────────────────────────────

/// One gate of a receipt: the command as shown, whether it passed, and the tests that passed only on a rerun.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReceiptGate {
    pub name: String,
    pub ok: bool,
    #[serde(default)]
    pub flaky: Vec<String>,
}

/// `$DELPHI_HOME/forge/gates/<repo id>/<branch>.json`: what `forge finish --gates` ran on which commit. A note to the stop check
/// (§16.4 item 2.3), not evidence for anyone else: CI runs the gates again and no merge reads it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Receipt {
    pub version: u32,
    /// The repository, as the claims name it: its common git directory.
    pub repo: String,
    pub branch: String,
    /// The commit the gates ran on.
    pub head: String,
    /// Whether the worktree had no uncommitted change (untracked files included) when the gates started.
    pub tree_clean: bool,
    pub at: String,
    /// `full`, `docs` or `fast`.
    pub tier: String,
    pub gates: Vec<ReceiptGate>,
}

impl Receipt {
    /// Whether this receipt shows the gates passed on `head` (§16.4 item 2.3): the same commit, a clean tree, the `full` or
    /// `docs` tier (a `fast` one never counts, OD-16), and at least one gate, every one passed.
    pub fn counts_for(&self, head: &str) -> bool {
        self.version == 1 && self.head == head && self.tree_clean && matches!(self.tier.as_str(), "full" | "docs") && !self.gates.is_empty() && self.gates.iter().all(|g| g.ok)
    }
}

/// A branch name a receipt may be filed under: `[A-Za-z0-9._/-]{1,80}`, no empty, `.` or `..` component.
pub fn receipt_branch(b: &str) -> bool {
    (1..=80).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"._/-".contains(&c)) && b.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

/// The receipt's file: under a short hash of the repository id, then the branch (whose `/` make folders). `None` for a branch
/// [`receipt_branch`] refuses.
pub fn receipt_path(home: &Path, repo_id: &str, branch: &str) -> Option<PathBuf> {
    if !receipt_branch(branch) {
        return None;
    }
    let key = &blake3::hash(repo_id.as_bytes()).to_hex()[..16];
    Some(crate::slice_claims::dir(home).join("gates").join(key).join(format!("{}.json", branch)))
}

/// The commit at `HEAD` and whether the worktree is clean, asked through `runner`; `None` when git cannot say.
pub fn head_state(repo: &Path, runner: &mut dyn Runner) -> Option<(String, bool)> {
    let git = |args: &[&str]| GateCmd { program: "git".into(), args: strs(args), env: Vec::new() };
    let head = runner.run(repo, &git(&["rev-parse", "HEAD"]));
    let sha = head.output.lines().map(str::trim).find(|l| (l.len() == 40 || l.len() == 64) && l.chars().all(|c| c.is_ascii_hexdigit()))?.to_string();
    if !(head.started && head.ok) {
        return None;
    }
    let status = runner.run(repo, &git(&["status", "--porcelain"]));
    (status.started && status.ok).then(|| (sha, status.output.trim().is_empty()))
}

/// The receipt of a tiered run: the fast tier's gates (labelled), then the full or docs gates; a gate not run is not `ok`.
pub fn receipt_of(t: &Tiered, repo_id: &str, branch: &str, head: &str, tree_clean: bool, at: &str) -> Receipt {
    let gate = |prefix: &str, g: &GateResult| ReceiptGate { name: format!("{}{}", prefix, g.shown), ok: g.state == State::Passed, flaky: g.flaky.clone() };
    let mut gates: Vec<ReceiptGate> = t.fast.iter().map(|g| gate("fast tier: ", g)).collect();
    gates.extend(t.full.iter().flatten().map(|g| gate("", g)));
    Receipt { version: 1, repo: repo_id.into(), branch: branch.into(), head: head.into(), tree_clean, at: at.into(), tier: t.tier().into(), gates }
}

/// Write the receipt, 0600, atomically, its folders 0700.
pub fn write_receipt(home: &Path, r: &Receipt) -> Result<PathBuf, String> {
    let p = receipt_path(home, &r.repo, &r.branch).ok_or_else(|| format!("the branch {:?} cannot name a receipt", r.branch))?;
    let dir = p.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {}", dir.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut d = Some(dir);
        while let Some(x) = d.filter(|x| x.starts_with(crate::slice_claims::dir(home))) {
            let _ = std::fs::set_permissions(x, std::fs::Permissions::from_mode(0o700));
            d = x.parent();
        }
    }
    let bytes = serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?;
    delphi_core::lock::write_atomic(&p, &bytes).map_err(|e| format!("cannot write {}: {}", p.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(p)
}

/// The receipt of a branch, when there is one that reads; at most 64 KiB, never through a symlink. Read by the stop check (`stop_check.rs`).
pub fn read_receipt(home: &Path, repo_id: &str, branch: &str) -> Option<Receipt> {
    let p = receipt_path(home, repo_id, branch)?;
    let m = std::fs::symlink_metadata(&p).ok()?;
    if !m.is_file() || m.len() > 64 * 1024 {
        return None;
    }
    let r: Receipt = serde_json::from_slice(&std::fs::read(&p).ok()?).ok()?;
    (r.repo == repo_id && r.branch == branch).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Answers each run with the next scripted result and records what was run.
    struct Fake {
        answers: VecDeque<Ran>,
        ran: Vec<GateCmd>,
    }

    impl Runner for Fake {
        fn run(&mut self, _repo: &Path, cmd: &GateCmd) -> Ran {
            self.ran.push(cmd.clone());
            self.answers.pop_front().expect("an unexpected run")
        }
    }

    fn fake(a: Vec<(bool, &str)>) -> Fake {
        Fake { answers: a.into_iter().map(|(ok, o)| Ran { started: true, ok, output: o.to_string() }).collect(), ran: Vec::new() }
    }

    const TWO_BINARIES: &str = "     Running unittests src/lib.rs (target/debug/deps/a-1)\n\nrunning 2 tests\ntest m::one ... ok\ntest m::two ... FAILED\n\nfailures:\n\n---- m::two stdout ----\n    indented output that is not a name\n\nfailures:\n    m::two\n\ntest result: FAILED. 1 passed; 1 failed\n\n     Running tests/x.rs (target/debug/deps/x-2)\n\nrunning 1 test\ntest three ... FAILED\n\nfailures:\n    three\n\ntest result: FAILED. 0 passed; 1 failed\nerror: 2 targets failed\n";

    #[test]
    fn failing_tests_are_read_from_every_binary() {
        assert_eq!(failed_tests(TWO_BINARIES), vec!["m::two".to_string(), "three".to_string()]);
        assert!(failed_tests("error[E0308]: mismatched types\nerror: could not compile").is_empty());
    }

    #[test]
    fn ac15_a_test_that_fails_then_passes_is_flaky_and_the_gate_passes() {
        let mut f = fake(vec![(false, TWO_BINARIES), (true, "test m::two ... ok\ntest three ... ok\n"), (true, ""), (true, "")]);
        let r = run(Path::new("/r"), Path::new("/bin/delphi"), &mut f);
        assert_eq!(r[0].state, State::Passed);
        assert_eq!(r[0].flaky, vec!["m::two".to_string(), "three".to_string()]);
        assert!(r.iter().all(|g| g.state == State::Passed));
        assert_eq!(f.ran.len(), 4);
        assert_eq!(f.ran[1].args[f.ran[1].args.len() - 4..], strs(&["--", "m::two", "three", "--exact"]));
        assert_eq!(f.ran[1].env, LEAN.to_vec());
        assert_eq!(f.ran[3].program, PathBuf::from("/bin/delphi"));
        assert_eq!(f.ran[3].args, strs(&["lint", "--repo", "/r"]));
        assert!(report(&r).contains("flaky (failed, then passed on a rerun): m::two, three"));
        assert!(checked_lines(&r).starts_with("- [x] `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace --locked --no-fail-fast` (flaky, passed on a rerun: `m::two`, `three`)"));
    }

    #[test]
    fn ac15_a_test_that_fails_twice_fails_the_gate_and_stops_the_rest() {
        let mut f = fake(vec![(false, TWO_BINARIES), (false, "test m::two ... ok\ntest three ... FAILED\nfailures:\n    three\n")]);
        let r = run(Path::new("/r"), Path::new("/bin/delphi"), &mut f);
        assert_eq!(f.ran.len(), 2, "clippy and the lint must not run");
        let State::Failed { tail } = &r[0].state else { panic!("{:?}", r[0]) };
        assert!(tail.starts_with("did not pass on the rerun: three\n"), "{}", tail);
        assert!(r[0].flaky.is_empty());
        assert_eq!((r[1].state.clone(), r[2].state.clone()), (State::NotRun, State::NotRun));
        assert!(checked_lines(&r).contains("- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings` (not run: an earlier gate failed)"));
    }

    #[test]
    fn ac15_the_first_failing_gate_stops_the_rest_and_shows_its_last_40_lines() {
        let long: String = (1..=100).map(|i| format!("line {}\n", i)).collect();
        let mut f = fake(vec![(true, ""), (false, &long)]);
        let r = run(Path::new("/r"), Path::new("/bin/delphi"), &mut f);
        assert_eq!(f.ran.len(), 2);
        let State::Failed { tail } = &r[1].state else { panic!("{:?}", r[1]) };
        assert!(tail.starts_with("line 61\n") && tail.ends_with("line 100"), "{}", tail);
        assert_eq!(r[2].state, State::NotRun);
        let p = report(&r);
        assert!(p.contains("2/3 FAILED: cargo clippy") && p.contains("    line 100\n") && !p.contains("line 60\n") && p.contains("3/3 not run"), "{}", p);
    }

    #[test]
    fn a_test_failure_with_no_names_is_not_rerun_and_a_rerun_that_runs_nothing_fails() {
        let mut f = fake(vec![(false, "error: could not compile `x`")]);
        let r = run(Path::new("/r"), Path::new("/bin/delphi"), &mut f);
        assert_eq!(f.ran.len(), 1);
        assert!(matches!(r[0].state, State::Failed { .. }));
        // The rerun exits 0 but never shows the test passing (no binary had it): not flaky, failed.
        let mut f = fake(vec![(false, TWO_BINARIES), (true, "test m::two ... ok\nrunning 0 tests\n")]);
        let r = run(Path::new("/r"), Path::new("/bin/delphi"), &mut f);
        let State::Failed { tail } = &r[0].state else { panic!("{:?}", r[0]) };
        assert!(tail.starts_with("did not pass on the rerun: three\n"), "{}", tail);
    }

    /// A [`Fake`] on a machine where nextest is installed.
    struct WithNextest(Fake);

    impl Runner for WithNextest {
        fn run(&mut self, repo: &Path, cmd: &GateCmd) -> Ran {
            self.0.run(repo, cmd)
        }
        fn has_nextest(&mut self, _repo: &Path) -> bool {
            true
        }
    }

    const NEXTEST_FLAKY: &str = "    Starting 3 tests across 2 binaries\n        PASS [   0.010s] delphi-engine kb::tests::a\n   TRY 1 FAIL [   0.200s] delphi-engine service::tests::cancelling\n     TRY 2 PASS [   0.190s] delphi-engine service::tests::cancelling\n       FLAKY 2/2 [   0.190s] delphi-engine service::tests::cancelling\n        PASS [   0.020s] delphi::e2e three\n     Summary [   0.400s] 3 tests run: 3 passed (1 flaky), 0 skipped\n   FLAKY 2/2 [   0.190s] delphi-engine service::tests::cancelling\n";

    #[test]
    fn spec_125_a1_with_nextest_the_tests_run_as_ci_runs_them_and_a_flaky_pass_is_named() {
        let mut f = WithNextest(fake(vec![(true, NEXTEST_FLAKY), (true, ""), (true, ""), (true, "")]));
        let r = run(Path::new("/r"), Path::new("/bin/delphi"), &mut f);
        assert_eq!(r.len(), 4);
        assert!(r.iter().all(|g| g.state == State::Passed), "{:?}", r);
        assert_eq!(f.0.ran[0].args, strs(&["nextest", "run", "--workspace", "--locked", "--profile", "ci"]));
        assert_eq!(f.0.ran[0].env, LEAN.to_vec());
        assert_eq!(f.0.ran[1].args, strs(&["test", "--workspace", "--locked", "--doc"]));
        assert_eq!(f.0.ran[3].args, strs(&["lint", "--repo", "/r"]));
        assert_eq!(r[0].flaky, vec!["delphi-engine service::tests::cancelling".to_string()], "named once, though nextest prints it twice");
        assert!(r[1].flaky.is_empty());
        assert!(checked_lines(&r).starts_with("- [x] `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo nextest run --workspace --locked --profile ci` (flaky, passed on a rerun: `delphi-engine service::tests::cancelling`)"), "{}", checked_lines(&r));
    }

    #[test]
    fn spec_125_a1_with_nextest_a_failure_is_final_and_is_not_rerun_again() {
        // nextest has retried already: no rerun by name here, and nothing after the failing gate runs.
        let mut f = WithNextest(fake(vec![(false, "   TRY 1 FAIL [ 0.2s] delphi-engine x::y\n   TRY 2 FAIL [ 0.2s] delphi-engine x::y\nerror: test run failed\n")]));
        let r = run(Path::new("/r"), Path::new("/bin/delphi"), &mut f);
        assert_eq!(f.0.ran.len(), 1);
        let State::Failed { tail } = &r[0].state else { panic!("{:?}", r[0]) };
        assert!(tail.contains("TRY 2 FAIL"), "{}", tail);
        assert!(r[1..].iter().all(|g| g.state == State::NotRun));
        // A run with no FLAKY line names none.
        assert!(nextest_flaky("        PASS [   0.010s] delphi-engine kb::tests::a\n").is_empty());
    }

    /// The answers of the fast tier's questions: a merge base, `changed` as the diff, no untracked file, two crates a <- b
    /// and c alone, in `root`.
    fn asked(root: &Path, changed: &str) -> Vec<(bool, String)> {
        let pkg = |n: &str, deps: &str| format!("{{\"name\":\"{}\",\"manifest_path\":\"{}/crates/{}/Cargo.toml\",\"dependencies\":[{}]}}", n, root.display(), n, deps);
        let meta = format!("{{\"packages\":[{},{},{}]}}", pkg("a", ""), pkg("b", "{\"name\":\"a\",\"path\":\"x\"}"), pkg("c", ""));
        vec![(true, "0123456789abcdef0123456789abcdef01234567\n".into()), (true, changed.into()), (true, String::new()), (true, meta)]
    }

    fn scripted(mut a: Vec<(bool, String)>, gates: Vec<(bool, &str)>) -> Fake {
        a.extend(gates.into_iter().map(|(ok, o)| (ok, o.to_string())));
        Fake { answers: a.into_iter().map(|(ok, output)| Ran { started: true, ok, output }).collect(), ran: Vec::new() }
    }

    fn root() -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let r = std::fs::canonicalize(t.path()).unwrap();
        (t, r)
    }

    #[test]
    fn h1_the_fast_tier_runs_the_reached_crates_then_the_full_gates() {
        let (_t, r) = root();
        let mut f = scripted(asked(&r, "crates/a/src/lib.rs\n"), vec![(true, ""); 6]);
        let t = run_tiered(&r, Path::new("/bin/delphi"), &mut f, false);
        assert!(t.passed(), "{:?}", t);
        assert_eq!(f.ran[4].args, strs(&["test", "-p", "a", "-p", "b", "--locked", "--no-fail-fast"]));
        assert_eq!(f.ran[4].env, LEAN.to_vec());
        assert_eq!(f.ran[5].args, strs(&["clippy", "-p", "a", "-p", "b", "--all-targets", "--locked", "--", "-D", "warnings"]));
        assert_eq!(f.ran[6].program, PathBuf::from("/bin/delphi"));
        assert_eq!(f.ran[7].args, strs(&["test", "--workspace", "--locked", "--no-fail-fast"]));
        assert_eq!(f.ran.len(), 10);
        let p = report_tiered(&t);
        assert!(p.starts_with("fast tier: a, b\n  crates/a/src/lib.rs -> a\n  and their dependents: b\nfast tier gates:\n  1/3 passed: CARGO_INCREMENTAL=0"), "{}", p);
        assert!(p.contains("full gates:\n  1/3 passed: CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace"), "{}", p);
        let c = checked_lines_tiered(&t, Path::new("/bin/delphi"), &r);
        assert!(c.starts_with("- [x] fast tier: `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test -p a -p b"), "{}", c);
        assert_eq!(c.lines().count(), 6);
    }

    #[test]
    fn h1_a_failing_fast_tier_stops_before_the_full_gates_and_its_rerun_keeps_the_crates() {
        let (_t, r) = root();
        let mut f = scripted(asked(&r, "crates/c/src/lib.rs\n"), vec![(false, TWO_BINARIES), (false, "test m::two ... FAILED\nfailures:\n    m::two\n")]);
        let t = run_tiered(&r, Path::new("/bin/delphi"), &mut f, false);
        assert!(!t.passed());
        assert_eq!(f.ran.len(), 6, "no clippy, no lint, no full gates");
        assert_eq!(f.ran[5].args, strs(&["test", "-p", "c", "--locked", "--no-fail-fast", "--", "m::two", "three", "--exact"]));
        assert_eq!(t.full, None);
        assert!(report_tiered(&t).ends_with("full gates: not run (the fast tier failed)\n"), "{}", report_tiered(&t));
        assert!(checked_lines_tiered(&t, Path::new("/bin/delphi"), &r).contains("(not run: the fast tier failed)"));
    }

    #[test]
    fn h1_fast_only_stops_after_a_passing_fast_tier_and_says_the_full_gates_are_still_required() {
        let (_t, r) = root();
        let mut f = scripted(asked(&r, "crates/c/src/lib.rs\n"), vec![(true, ""); 3]);
        let t = run_tiered(&r, Path::new("/bin/delphi"), &mut f, true);
        assert!(t.passed());
        assert_eq!(f.ran.len(), 7);
        assert!(report_tiered(&t).contains(FAST_ONLY_NOTE));
        let c = checked_lines_tiered(&t, Path::new("/bin/delphi"), &r);
        assert!(c.contains("- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings` (not run: --fast-only; required before you commit or push)"), "{}", c);
    }

    #[test]
    fn h1_when_every_crate_is_selected_only_the_full_gates_run_even_with_fast_only() {
        let (_t, r) = root();
        let mut f = scripted(asked(&r, "crates/a/src/lib.rs\nCargo.lock\n"), vec![(true, ""); 3]);
        let t = run_tiered(&r, Path::new("/bin/delphi"), &mut f, true);
        assert!(t.passed() && t.fast.is_empty());
        assert_eq!(f.ran.len(), 7);
        assert_eq!(f.ran[4].args, strs(&["test", "--workspace", "--locked", "--no-fail-fast"]));
        assert!(report_tiered(&t).starts_with("fast tier: skipped, every crate is selected (Cargo.lock changes the whole build); the full gates run\n"), "{}", report_tiered(&t));
        // nextest's fast tier runs the crates under the ci profile and leaves the doc tests to the full gates.
        let c = fast_commands(Path::new("/bin/delphi"), &r, &["a".into()], true);
        assert_eq!(c[0].args, strs(&["nextest", "run", "-p", "a", "--locked", "--profile", "ci"]));
        assert_eq!(c.len(), 3);
    }

    const HEAD: &str = "3f9a01c2d4e5f60718293a4b5c6d7e8f90a1b2c3";

    /// `head_state`'s answers: `HEAD`, then `git status --porcelain`.
    fn head_answers(status: &str) -> Vec<(bool, String)> {
        vec![(true, format!("{HEAD}\n")), (true, status.into())]
    }

    /// Runs what `forge finish --gates` runs (the head, then the tiers) and files the receipt in `home`.
    fn receipt_run(home: &Path, r: &Path, mut answers: Vec<(bool, String)>, gates: Vec<(bool, &str)>, status: &str, fast_only: bool) -> (Receipt, Fake) {
        let mut a = head_answers(status);
        a.append(&mut answers);
        let mut f = scripted(a, gates);
        let (head, clean) = head_state(r, &mut f).unwrap();
        let t = run_tiered(r, Path::new("/bin/delphi"), &mut f, fast_only);
        let rec = receipt_of(&t, "/repo/.git", "build/135-t1", &head, clean, "2026-12-05T10:00:00.000Z");
        let p = write_receipt(home, &rec).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(p.ends_with("build/135-t1.json") && p.starts_with(home.join("forge/gates")), "{}", p.display());
        assert_eq!(read_receipt(home, "/repo/.git", "build/135-t1").as_ref(), Some(&rec), "the receipt reads back");
        (rec, f)
    }

    /// AC-87 (spec 135 §16.5): `forge finish --gates` leaves a receipt with the head, the tier and each gate; `--fast-only`
    /// writes `tier: "fast"`; a docs-only change runs the lint and the spec checks and writes `tier: "docs"`.
    #[test]
    fn a_gate_run_leaves_a_receipt_for_its_head() {
        let home = tempfile::tempdir().unwrap();
        let (_t, r) = root();
        // The full run: the fast tier on a and b, then the full gates. It counts for HEAD, and for no other commit.
        let (rec, _) = receipt_run(home.path(), &r, asked(&r, "crates/a/src/lib.rs\n"), vec![(true, ""); 6], "", false);
        assert_eq!((rec.version, rec.head.as_str(), rec.tier.as_str(), rec.tree_clean, rec.gates.len()), (1, HEAD, "full", true, 6));
        assert!(rec.gates[0].name.starts_with("fast tier: CARGO_INCREMENTAL=0") && rec.gates[3].name.contains("cargo test --workspace"), "{:?}", rec.gates);
        assert!(rec.counts_for(HEAD) && !rec.counts_for("0000000000000000000000000000000000000000"));
        // --fast-only: the fast tier passed and the receipt says so, but it never counts (OD-16).
        let (rec, _) = receipt_run(home.path(), &r, asked(&r, "crates/c/src/lib.rs\n"), vec![(true, ""); 3], "", true);
        assert_eq!((rec.tier.as_str(), rec.gates.len()), ("fast", 3));
        assert!(rec.gates.iter().all(|g| g.ok) && !rec.counts_for(HEAD));
        // A docs-only change: the spec checks and the lint, no cargo metadata, no Clippy.
        std::fs::create_dir_all(r.join("specs")).unwrap();
        std::fs::write(r.join("specs/135-x.md"), "x").unwrap();
        let docs = vec![(true, "0123456789abcdef0123456789abcdef01234567\n".to_string()), (true, "specs/135-x.md\n".into()), (true, String::new())];
        let (rec, f) = receipt_run(home.path(), &r, docs, vec![(true, ""); 2], "", false);
        assert_eq!(f.ran.len(), 7, "head, status, merge base, diff, untracked, then two gates");
        assert_eq!(f.ran[5].args, strs(&["test", "--locked", "-p", "delphi", "--test", "spec_refs", "--test", "compiled_specs", "--test", "docs"]));
        assert_eq!(f.ran[6].args, strs(&["lint", "--repo", &r.display().to_string()]));
        assert_eq!(rec.tier, "docs");
        assert!(rec.counts_for(HEAD));
        // A dirty tree or a failed gate is written as it was, and does not count.
        let (rec, _) = receipt_run(home.path(), &r, asked(&r, "crates/a/src/lib.rs\n"), vec![(true, ""); 6], " M crates/a/src/lib.rs\n", false);
        assert!(!rec.tree_clean && !rec.counts_for(HEAD));
        let (rec, _) = receipt_run(home.path(), &r, asked(&r, "crates/c/src/lib.rs\n"), vec![(true, ""), (false, "error: clippy")], "", false);
        assert_eq!(rec.tier, "full");
        assert!(!rec.gates[1].ok && !rec.counts_for(HEAD), "{:?}", rec.gates);
        // A branch that cannot name a file has no receipt.
        assert!(receipt_path(home.path(), "/repo/.git", "../escape").is_none() && receipt_path(home.path(), "/repo/.git", "a//b").is_none());
        assert!(read_receipt(home.path(), "/other/.git", "build/135-t1").is_none(), "another repository's receipt is another file");
    }

    #[test]
    fn the_documentation_fast_path_is_the_ci_allow_list_and_fails_closed() {
        let (_t, r) = root();
        for f in ["README.md", "docs/guides/a.md", "specs/001-a.md", "compiled/index.md", "missions/m/n.md", "changelog.d/x.md", "docs/reference/cli.md", "AGENTS.md", "crates/x/README.md", "docs/guides/a.txt"] {
            std::fs::create_dir_all(r.join(f).parent().unwrap()).unwrap();
            std::fs::write(r.join(f), "x").unwrap();
        }
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(docs_only(&r, &v(&["README.md", "docs/guides/a.md", "specs/001-a.md", "compiled/index.md", "missions/m/n.md", "changelog.d/x.md"])));
        for bad in ["docs/reference/cli.md", "AGENTS.md", "crates/x/README.md", "docs/guides/a.txt", "specs/gone.md"] {
            assert!(!docs_only(&r, &v(&["specs/001-a.md", bad])), "{bad}");
        }
        assert!(!docs_only(&r, &[]), "nothing changed is not the fast path");
    }

    #[test]
    fn ac15_cargo_not_found_fails_the_gate_and_is_said_plainly() {
        // The fake says the program could not be started, even with ok set: never a pass, no rerun, nothing after it.
        let mut f = Fake { answers: VecDeque::from(vec![Ran { started: false, ok: true, output: "`cargo` was not found (is it on PATH?), so this gate did not run: it FAILED, it did not pass".into() }]), ran: Vec::new() };
        let r = run(Path::new("/r"), Path::new("/bin/delphi"), &mut f);
        assert_eq!(f.ran.len(), 1, "no rerun, no clippy, no lint");
        let State::Failed { tail } = &r[0].state else { panic!("{:?}", r[0]) };
        assert!(tail.contains("`cargo` was not found"), "{}", tail);
        assert_eq!((r[1].state.clone(), r[2].state.clone()), (State::NotRun, State::NotRun));
        assert!(report(&r).contains("1/3 FAILED"), "{}", report(&r));
        // The real runner reports a missing program as not started.
        let t = tempfile::tempdir().unwrap();
        let missing = GateCmd { program: t.path().join("no-such-cargo"), args: Vec::new(), env: Vec::new() };
        let ran = SystemRunner.run(t.path(), &missing);
        assert!(!ran.started && !ran.ok, "{:?}", ran);
        assert!(ran.output.contains("was not found") && ran.output.contains("FAILED"), "{}", ran.output);
    }

    /// Spec 125 R7: gates run at once in one process each read their own output. The log used to be named by the process id
    /// and the clock, which moves in whole microseconds on macOS: two runs started in one microsecond shared a log, and one
    /// read the other's output or none.
    #[test]
    fn gates_run_at_once_each_read_their_own_output() {
        let t = tempfile::tempdir().unwrap();
        let n = 12;
        for _round in 0..3 {
            let gate = std::sync::Arc::new(std::sync::Barrier::new(n));
            let handles: Vec<_> = (0..n)
                .map(|i| {
                    let (gate, dir) = (gate.clone(), t.path().to_path_buf());
                    std::thread::spawn(move || {
                        gate.wait();
                        SystemRunner.run(&dir, &GateCmd { program: "/bin/sh".into(), args: vec!["-c".into(), format!("echo gate-{i}")], env: Vec::new() })
                    })
                })
                .collect();
            for (i, h) in handles.into_iter().enumerate() {
                let ran = h.join().unwrap();
                assert!(ran.started && ran.ok, "{ran:?}");
                assert_eq!(ran.output.trim(), format!("gate-{i}"), "run {i} read another run's log");
            }
        }
    }
}
