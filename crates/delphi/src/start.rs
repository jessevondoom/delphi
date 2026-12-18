//! Bare `delphi`: get from nothing to the console in one command, and `delphi doctor --fix`.
//!
//! A preflight runs before the console opens. It creates the workspace for the current project (or, outside any
//! git repository, a `default` workspace that holds only the built-in memories and context), runs the model
//! access setup when no endpoint exists, and runs the doctor when the install is new or changed. A healthy
//! install pays a few file reads. Nothing is written into the project (D-03); everything lives under the home.

use crate::home::{self, InitOptions, Resolve, Workspace};
use crate::report::{Level, Report};
use crate::setup::{self, Ui};
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};

/// The workspace used outside any project.
pub const DEFAULT_WORKSPACE: &str = "default";

/// Find the workspace for `cwd`, creating the default workspace when no project scope matches.
pub fn ensure_workspace(home: &Path, cwd: &Path, explicit: Option<String>) -> Result<(Workspace, Vec<String>)> {
    let mut notes = Vec::new();
    let ws_dir = |n: &str| home.join("workspaces").join(n);
    let name = match home::resolve_workspace(home, cwd, explicit) {
        Resolve::Found(n) => n,
        Resolve::NoneRegistered(_) | Resolve::NotInGitRepo => {
            if !ws_dir(DEFAULT_WORKSPACE).join("config.toml").exists() {
                home::init(&InitOptions { home: home.to_path_buf(), workspace: DEFAULT_WORKSPACE.into(), projects: vec![], theme: "greek".into() })?;
                notes.push(format!("Created the `{}` workspace under {}.", DEFAULT_WORKSPACE, home.join("workspaces").display()));
            } else {
                notes.push(format!("Using the `{}` workspace; no registered project contains this directory.", DEFAULT_WORKSPACE));
            }
            DEFAULT_WORKSPACE.into()
        }
        Resolve::Ambiguous(v) => return Err(anyhow!("several workspaces register this project ({}); pass --workspace or set DELPHI_WORKSPACE", v.join(", "))),
        Resolve::NoSuchWorkspace(n) => return Err(anyhow!("no workspace named `{}` in {}", n, home.display())),
    };
    // `specs/058` §23.3.3: a held folder gets the operator's line (paths and the fix) among the start notes.
    if let Some(held) = delphi_engine::scope::resolve(&ws_dir(&name), cwd).held {
        notes.push(delphi_engine::scope::operator_line(&ws_dir(&name), &held));
    }
    Ok((Workspace { dir: ws_dir(&name), name }, notes))
}

pub fn endpoint_count(ws_dir: &Path) -> usize {
    std::fs::read_to_string(ws_dir.join("config.toml"))
        .ok()
        .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
        .and_then(|v| v.get("endpoints").and_then(|e| e.as_array()).map(|a| a.len()))
        .unwrap_or(0)
}

/// What the doctor can offer to do about a finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remedy {
    /// No model access yet: the guided setup.
    Setup,
    /// `claude` is installed but signed out.
    ClaudeLogin,
    /// No (or stale, or failed) probe results: one tiny call per endpoint.
    Probe,
    /// The endpoint/access block differs from its ratified version: show the diff and ask (never defaulted by `--yes`).
    RatifyConfig,
    /// Only a Claude subscription, so research and topic pages keep nothing: the bridge's token (`specs/154` §4.3). Asked with
    /// default no, and only when the shared gate allows asking.
    BridgeClaude,
    /// An app change to `config.toml` left a commit journal whose files match neither side, or a keep record (`specs/138b` §20.5,
    /// OD-A9-12): show each file's state and ask whether to keep the current files (the default) or restore "before".
    RatifyJournal,
}

/// `specs/154` §4.2-§4.3: the bridge's offer, one line and the question, the same as `delphi setup` asks it.
pub const BRIDGE_QUESTION: &str = "With only a Claude subscription, research and topic pages cannot keep anything yet. The fix uses a token from claude setup-token; those calls then count against your plan. Set it up now?";

impl Remedy {
    fn question(&self) -> &'static str {
        match self {
            Remedy::Setup => "No model access is set up. Run the guided setup now?",
            Remedy::ClaudeLogin => "Claude Code is installed but not signed in. Sign in now (`claude auth login`)?",
            Remedy::Probe => "Test each model connection now (one tiny call per endpoint)?",
            Remedy::RatifyConfig => "The model access settings changed since you last ratified them. Review the change now?",
            Remedy::BridgeClaude => BRIDGE_QUESTION,
            Remedy::RatifyJournal => "An app change to config.toml was interrupted and another write followed it. Settle it now?",
        }
    }

    /// The answer an empty line gives: yes for every fix but the bridge, which spends the operator's plan (`specs/154` §4.3).
    fn default_yes(&self) -> bool {
        *self != Remedy::BridgeClaude
    }
}

/// The fixes on offer for a report, once each, in the order they should run.
pub fn remedies(r: &Report) -> Vec<Remedy> {
    let mut out: Vec<Remedy> = Vec::new();
    let mut add = |x: Remedy| {
        if !out.contains(&x) {
            out.push(x)
        }
    };
    for f in r.findings.iter().filter(|f| f.level >= Level::Warn) {
        let m = f.message.as_str();
        if f.check == "7 model-access" && m.starts_with("no endpoints configured") {
            add(Remedy::Setup);
        } else if f.check == "7 model-access" && m.starts_with(crate::subscription_only::CLAUDE_FIRST_LINE) {
            add(Remedy::BridgeClaude);
        } else if f.check == "7 model-access" && m.starts_with(crate::subscription_only::OTHER_FIRST_LINE) {
            // Its cure is a key or another CLI's token, which no remedy here sets up; its detail mentions a probe, which is not it.
        } else if f.check == "10 harness" && m.contains("not signed in") {
            add(Remedy::ClaudeLogin);
        } else if f.check == "7 model-access" && (m.contains("probe") || m.contains("last probe")) {
            add(Remedy::Probe);
        } else if f.check == "3 taint-audit" && (f.location == delphi_core::registry_lock::COMMIT_JOURNAL || f.location == delphi_core::registry_lock::KEEP_RECORD || f.location == delphi_engine::ratify_commit::OUTCOMES || f.location == delphi_engine::ratify_commit::RECEIPTS || f.location == delphi_engine::ratify_commit::BINDINGS) {
            add(Remedy::RatifyJournal);
        } else if f.check == "3 taint-audit" && f.location == "config.toml" && m.contains("differ from the ratified version") {
            add(Remedy::RatifyConfig);
        }
    }
    // The guided setup ends by putting that same change in front of the operator.
    if out.contains(&Remedy::Setup) {
        out.retain(|r| *r != Remedy::RatifyConfig);
    }
    out
}

/// Where the preflight remembers that this install passed the doctor, and for which release.
fn marker(ws_dir: &Path) -> PathBuf {
    ws_dir.join("local/onboarded")
}

/// What a clean bill of health is bound to: this release and the exact model-access settings (`config.toml`).
/// A new release or a changed config invalidates it, so the doctor runs again; nothing else is read.
fn health_stamp(ws_dir: &Path) -> String {
    let cfg = std::fs::read(ws_dir.join("config.toml")).unwrap_or_default();
    format!("{} {}", env!("CARGO_PKG_VERSION"), &blake3::hash(&cfg).to_hex()[..16])
}

fn healthy_before(ws_dir: &Path) -> bool {
    std::fs::read_to_string(marker(ws_dir)).map(|v| v.trim() == health_stamp(ws_dir)).unwrap_or(false)
}

/// The single startup notice for a report, or none. One line, static text, no ids: what is wrong and what to do.
/// A failure that blocks safe operation outranks warnings. Warnings the operator already declined to fix this
/// launch (`skip_setup`) are not repeated. The full report stays in `delphi doctor`.
pub fn notice(r: &Report, skip_setup: bool) -> Option<String> {
    fn short(m: &str) -> String {
        let one = m.lines().next().unwrap_or("").trim();
        if one.chars().count() > 90 {
            format!("{}...", one.chars().take(87).collect::<String>())
        } else {
            one.to_string()
        }
    }
    let fails: Vec<_> = r.findings.iter().filter(|f| f.level == Level::Fail).collect();
    if let Some(f) = fails.first() {
        let more = if fails.len() > 1 { format!(" (+{} more)", fails.len() - 1) } else { String::new() };
        return Some(format!("delphi: blocked by a failed check, {}: {}{}. Run `delphi doctor`.", f.check, short(&f.message), more));
    }
    let warns: Vec<_> = r.findings.iter().filter(|f| f.level == Level::Warn && !(skip_setup && f.check == "7 model-access" && f.message.starts_with("no endpoints configured"))).collect();
    let f = warns.first()?;
    let more = if warns.len() > 1 { format!(" (+{} more)", warns.len() - 1) } else { String::new() };
    Some(format!("delphi: warning, {}{}. Not blocking; `delphi doctor` has the details.", short(&f.message), more))
}

/// Run what `remedies` found, asking before each. Returns whether anything ran, and the remedies the operator declined, so the
/// caller does not offer them again in the same run. `flags`
/// are the non-interactive flags the command was given, for the shared gate (`specs/154` §4.4).
fn apply_asking(ui: &mut dyn Ui, env: &dyn setup::Env, flags: &[&str], home: &Path, ws: &Workspace, cwd: &Path, found: &[Remedy]) -> (bool, Vec<Remedy>) {
    let mut ran = false;
    let mut declined = Vec::new();
    for r in found {
        // The bridge is offered only where the shared gate allows asking; elsewhere it is named, never asked.
        if *r == Remedy::BridgeClaude && crate::subscription_only::may_ask_operator(&env.ask_facts(), flags).is_err() {
            ui.say(&format!("  {}", crate::subscription_only::LATER));
            declined.push(r.clone());
            continue;
        }
        if !ui.yes_no(r.question(), r.default_yes()) {
            if *r == Remedy::BridgeClaude {
                ui.say(&format!("  {}", crate::subscription_only::LATER));
            }
            declined.push(r.clone());
            continue;
        }
        ran = true;
        match r {
            Remedy::Setup => {
                let o = setup::Opts { home: home.to_path_buf(), cwd: cwd.to_path_buf(), workspace: Some(ws.name.clone()), yes: false, check: false };
                if let Err(e) = setup::run(ui, env, &o) {
                    ui.say(&format!("  setup did not finish: {:#}", e));
                }
            }
            Remedy::ClaudeLogin => {
                if !env.run_tty("claude", &["auth", "login"]) {
                    ui.say("  sign-in did not finish; run `claude auth login` when you are ready.");
                }
            }
            Remedy::RatifyConfig => {
                if !setup::ratify_config(ui, home, &ws.dir, false) {
                    ui.say("  Left as a pending proposal; `/ratify` in the console reviews it.");
                }
            }
            Remedy::Probe => {
                let code = delphi_engine::endpoints_cli::run(&ws.dir, &["test".into(), "--probe".into()]);
                if code != 0 {
                    ui.say("  some connections failed; the lines above say which.");
                }
            }
            Remedy::BridgeClaude => {
                crate::subscription_only::run_bridge_claude(ui, env, home, &ws.dir);
            }
            Remedy::RatifyJournal => ratify_journal(ui, &delphi_core::durable::Real, home, &ws.dir),
        }
    }
    (ran, declined)
}

/// The `RatifyJournal` remedy (`specs/138b` §20.5): each target's state shown, one choice asked, then settled under the writer locks
/// against exactly what was shown. Asked again, with the new states, when they changed in between; never restores on "keep".
pub(crate) fn ratify_journal(ui: &mut dyn Ui, fs: &dyn delphi_core::durable::Fs, home: &Path, ws_dir: &Path) {
    ratify_journal_with(ui, fs, home, ws_dir, &|| daemon_live(home, ws_dir));
}

/// Whether the workspace's daemon is running, from its presence record (the same reading `delphi relink` makes).
fn daemon_live(home: &Path, ws_dir: &Path) -> bool {
    let Ok(layout) = delphi_core::spawn::layout(home, ws_dir) else { return false };
    let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap_or(0);
    delphi_core::presence::running_facts(delphi_core::presence::read(&layout.presence).as_ref(), ws_dir, now).is_some()
}

/// [`ratify_journal`], with how it asks whether the workspace's daemon is running (`daemon_live`): asked under the writer locks.
fn ratify_journal_with(ui: &mut dyn Ui, fs: &dyn delphi_core::durable::Fs, home: &Path, ws_dir: &Path, daemon_live: &dyn Fn() -> bool) {
    use delphi_engine::ratify_commit::{self as rc, Choice, Resolved};
    let settle = rc::Settle::default();
    // One decision under the writer locks (§20.17.2 item 2, red-team #1297 round 3 P1-D): whether to leave the journal to a running
    // daemon, and otherwise what recovery settles alone, as a start does (leftover temporary files, a keep already chosen, a journal the
    // table of §20.17.1 settles). Only a journal recovery keeps is left for the operator's choice. A two outcomes conflict is reported and
    // cleared.
    let first = rc::with_writer_locks(home, ws_dir, || {
        if rc::defer_to_daemon(ws_dir) && daemon_live() {
            return Ok((true, Vec::new()));
        }
        let conflicts = rc::outcome_conflicts(ws_dir);
        // The store's problems it reported (a conflict, targets another writer changed, a decided receipt whose files changed) are
        // cleared; each clears only what it names.
        rc::clear_conflicts(fs, ws_dir)?;
        let out = rc::recover_at_start(fs, ws_dir, &settle).map(|()| (false, conflicts));
        // What recovery settled closes its request, then its binding (§20.17.4 item 1).
        rc::close_requests_offline(fs, ws_dir, &settle);
        out
    });
    match first {
        Ok(Ok((true, _))) => return ui.say("  the running daemon is settling this app change; nothing was changed here. Run `delphi doctor` again in a few seconds."),
        Ok(Ok((false, conflicts))) => {
            for (id, dropped) in conflicts {
                ui.say(&format!("  two outcomes were offered for one app change ({id}); the first stands, and `{dropped}` was dropped. Cleared."));
            }
        }
        Ok(Err(e)) | Err(e) => return ui.say(&format!("  nothing was changed: {e}")),
    }
    if settle.phase().is_some() {
        return finish_final_unlink(ui, fs, home, ws_dir, &settle);
    }
    for _ in 0..5 {
        let shown = match rc::inspect(ws_dir) {
            Ok(Some(s)) => s,
            Ok(None) if std::fs::symlink_metadata(ws_dir.join(delphi_core::registry_lock::KEEP_RECORD)).is_ok() => {
                // A keep already chosen: the daemon finishes it; here, the same retry once, so a stopped daemon does not leave it.
                let _ = rc::with_writer_locks(home, ws_dir, || {
                    rc::settle_once(fs, ws_dir, &settle);
                    rc::close_requests_offline(fs, ws_dir, &settle);
                });
                finish_final_unlink(ui, fs, home, ws_dir, &settle);
                return;
            }
            Ok(None) => return ui.say("  already settled; nothing was changed."),
            Err(e) => return ui.say(&format!("  the journal cannot be read ({e}); it is kept, and app writes stay refused until it is moved aside by hand.")),
        };
        ui.say(&format!("  An app change to {} was interrupted. Each file now:", shown.keys.join(", ")));
        for (path, state) in &shown.targets {
            ui.say(&format!("    {path}: {}", state.name()));
        }
        // A change decided forward is never restored, and one with no journal left has no bytes to restore (#1298 round 2 item 4, round 4
        // item 1): only keeping the files as they are is offered, and "no" changes nothing.
        let choice = if shown.forward || shown.bound_only {
            if !ui.yes_no("Keep the current files as they are and discard the interrupted change? (No leaves it as it is.)", true) {
                return ui.say("  nothing was changed; app writes stay refused until it is settled.");
            }
            Choice::Keep
        } else if ui.yes_no("Keep the current files and discard the journal? (No restores \"before\" from the journal.)", true) {
            Choice::Keep
        } else {
            Choice::Restore
        };
        let done = match rc::with_writer_locks(home, ws_dir, || {
            let r = rc::resolve(fs, ws_dir, &settle, &shown.digest, choice);
            rc::close_requests_offline(fs, ws_dir, &settle);
            r
        }) {
            Ok(Ok(r)) => r,
            Ok(Err(e)) | Err(e) => return ui.say(&format!("  nothing was changed: {e}")),
        };
        match done {
            Resolved::AlreadySettled => return ui.say("  already settled; nothing was changed."),
            Resolved::Changed(_) => {
                ui.say("  The files changed since they were shown; here they are again.");
                continue;
            }
            Resolved::Kept => return ui.say("  Kept the current files; the journal is discarded."),
            Resolved::KeptFinishing => {
                ui.say("  kept; Delphi is finishing it.");
                return finish_final_unlink(ui, fs, home, ws_dir, &settle);
            }
            Resolved::NotDurable => return ui.say("  not yet durable; nothing was changed. Run `delphi doctor --fix` again."),
            Resolved::KeepMayFinish => return ui.say("  your choice to keep the current files could not be confirmed, nor withdrawn: it may still take effect when Delphi finishes it. Run `delphi doctor` again to see where it stands."),
            Resolved::Restored => return ui.say("  Restored \"before\"; the journal is discarded."),
            Resolved::RestoredUnsynced => return ui.say("  Restored \"before\"; Delphi is finishing the journal's removal."),
            Resolved::RestoreFailed(e) => return ui.say(&format!("  the restore failed ({e}); the journal is kept. Run `delphi doctor --fix` again.")),
        }
    }
    ui.say("  The files kept changing; nothing was changed. Run `delphi doctor --fix` again.");
}

/// `keep_current_final_unlink` (§20.5) is held in memory only, and no daemon sees this process's memory: the remedy retries the fsync of
/// `local/` itself, a few times, before it exits.
fn finish_final_unlink(ui: &mut dyn Ui, fs: &dyn delphi_core::durable::Fs, home: &Path, ws_dir: &Path, settle: &delphi_engine::ratify_commit::Settle) {
    for _ in 0..3 {
        if settle.phase().is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = delphi_engine::ratify_commit::with_writer_locks(home, ws_dir, || {
            delphi_engine::ratify_commit::settle_once(fs, ws_dir, settle);
            delphi_engine::ratify_commit::close_requests_offline(fs, ws_dir, settle);
        });
    }
    if settle.phase().is_some() {
        ui.say("  The removal is not yet durable: the files are kept; run `delphi doctor --fix` again to finish it.");
    }
}

/// Drifted files are never ratified in bulk: each is reviewed with its diff in the console.
fn drift_hint(r: &Report) -> Option<&'static str> {
    let drifted = r.findings.iter().any(|f| f.level == Level::Warn && f.check == "3 taint-audit" && f.location != "config.toml" && f.message.contains("pending proposal"));
    drifted.then_some("Changed or new files are pending proposals. Nothing loads them until you review each with its diff: run `delphi`, then `/ratify`.")
}

/// `delphi doctor --fix`: the report, then an offer for each fixable finding, then the report again.
pub fn doctor_fix(ui: &mut dyn Ui, home: &Path, ws: &Workspace, cwd: &Path, opts: &crate::doctor::Options) -> i32 {
    fix_with(ui, &setup::RealEnv, home, ws, cwd, &|| crate::doctor::run(home, ws, opts))
}

/// [`doctor_fix`] on a machine and a doctor of the caller's. `doctor --fix` has no non-interactive flag: without a terminal it is
/// refused before it gets here.
fn fix_with(ui: &mut dyn Ui, env: &dyn setup::Env, home: &Path, ws: &Workspace, cwd: &Path, doctor: &dyn Fn() -> Report) -> i32 {
    let report = doctor();
    report.print();
    let found = remedies(&report);
    if found.is_empty() {
        if let Some(h) = drift_hint(&report) {
            println!("{}", h);
        }
        println!("delphi doctor: workspace `{}`: {}", ws.name, report.worst());
        return report.exit_code();
    }
    let report = if apply_asking(ui, env, &[], home, ws, cwd, &found).0 { doctor() } else { report };
    println!();
    report.print();
    if let Some(h) = drift_hint(&report) {
        println!("{}", h);
    }
    println!("delphi doctor: workspace `{}`: {}", ws.name, report.worst());
    report.exit_code()
}

/// Everything before the console opens. `interactive` is false when piped or for `--no-onboard`: then nothing is
/// asked, and only the workspace is created.
pub fn preflight(home: &Path, cwd: &Path, explicit: Option<String>, interactive: bool) -> Result<Workspace> {
    let (ws, notes) = ensure_workspace(home, cwd, explicit)?;
    for n in &notes {
        eprintln!("delphi: {}", n);
    }
    if !interactive {
        return Ok(ws);
    }
    let opts = crate::doctor::Options { require_providers: false };
    onboard(&mut setup::TerminalUi { auto: false }, &setup::RealEnv, &[], home, &ws, cwd, &|| crate::doctor::run(home, &ws, &opts));
    Ok(ws)
}

/// The interactive part of the preflight. The guided setup is offered once per run: a decline is remembered, and the
/// doctor's own `Setup` remedy is skipped afterwards (`specs/005e` §6.2). When the guided setup ran, it already asked about the
/// bridge, so the doctor's `BridgeClaude` is not asked a second time (`specs/154` §4.3). `flags` are the non-interactive flags given
/// (`subscription_only::FIRST_START_FLAGS`; today they stop the preflight before it gets here, and the gate holds them too).
fn onboard(ui: &mut dyn Ui, env: &dyn setup::Env, flags: &[&str], home: &Path, ws: &Workspace, cwd: &Path, doctor: &dyn Fn() -> Report) {
    let mut declined: Vec<Remedy> = Vec::new();
    if endpoint_count(&ws.dir) == 0 {
        eprintln!("delphi: no model access is configured yet, so let's connect one.\n");
        let (ran, no) = apply_asking(ui, env, flags, home, ws, cwd, &[Remedy::Setup]);
        declined.extend(no);
        if ran {
            declined.push(Remedy::BridgeClaude);
        }
    }
    if !healthy_before(&ws.dir) {
        let report = doctor();
        let found: Vec<Remedy> = remedies(&report).into_iter().filter(|r| !declined.contains(r)).collect();
        if !found.is_empty() {
            apply_asking(ui, env, flags, home, ws, cwd, &found);
        }
        // Only a clean bill of health is remembered; a failure is shown again next time.
        let after = if found.is_empty() { report } else { doctor() };
        if after.worst() < Level::Fail {
            let _ = std::fs::write(marker(&ws.dir), health_stamp(&ws.dir));
        }
        if let Some(n) = notice(&after, declined.contains(&Remedy::Setup)) {
            eprintln!("{}\n", n);
        }
    }
}

/// What bare `delphi` opens after the preflight (`specs/146` §2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interface {
    /// The desktop app, through `delphi app`'s start path.
    App,
    /// `delphi chat`, the line-mode terminal interface.
    Chat,
}

/// What [`interface`] reads from the process: the platform, whether this is an SSH session, whether a display is named, whether
/// standard input and output are a terminal, and whether an agent seat started it.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub os: String,
    pub ssh: bool,
    pub display: bool,
    pub terminal: bool,
    pub agent_seat: bool,
}

impl Env {
    pub fn of_process() -> Env {
        let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
        Env {
            os: std::env::consts::OS.to_string(),
            ssh: ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"].iter().any(|k| set(k)),
            display: set("DISPLAY") || set("WAYLAND_DISPLAY"),
            // SAFETY: isatty has no preconditions.
            terminal: unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 },
            agent_seat: crate::xenia_terminal::inside_an_agent_seat(),
        }
    }
}

/// What [`interface`] reads from the arguments: a console-only flag, and a `--home` other than the default one.
#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub console_flag: bool,
    pub other_home: bool,
}

/// The flags that keep bare `delphi` in the terminal (§2.3 item 2): they mean something only to `delphi chat`.
pub const CONSOLE_FLAGS: &[&str] = &["--take", "--mission", "--plain", "--inline", "--no-mouse", "--full-screen"];

impl Flags {
    /// `default_home` is the home `delphi` would use with no `--home` (`DELPHI_HOME`, else `~/.delphi`). A `--home` naming that
    /// same folder counts as the default (OD-3); any other is a scratch run, which stays in the terminal.
    pub fn of_args(args: &[String], default_home: &Path) -> Flags {
        let home = args.iter().position(|a| a == "--home").map(|i| args.get(i + 1).map(PathBuf::from).unwrap_or_default());
        let same = |p: &Path| p == default_home || std::fs::canonicalize(p).ok().zip(std::fs::canonicalize(default_home).ok()).is_some_and(|(a, b)| a == b);
        Flags { console_flag: args.iter().any(|a| CONSOLE_FLAGS.contains(&a.as_str())), other_home: home.is_some_and(|h| !same(&h)) }
    }
}

/// Bare `delphi` opens the app only when every condition of §2.3 item 2 holds (AC-10): the app is found and starting it is on in
/// this build (`found`), the operator has not opted out, a display is available (macOS: no SSH session; Linux: `DISPLAY` or
/// `WAYLAND_DISPLAY` and no SSH session; anything else: never), standard input and output are a terminal, no console-only flag
/// was given, and the home is the default one. An agent seat never opens it either (`delphi app` refuses one). Otherwise `Chat`.
pub fn interface(env: &Env, flags: &Flags, found: bool, opted_out: bool) -> Interface {
    let display = match env.os.as_str() {
        "macos" => !env.ssh,
        "linux" => env.display && !env.ssh,
        _ => false,
    };
    if found && !opted_out && display && env.terminal && !env.agent_seat && !flags.console_flag && !flags.other_home {
        Interface::App
    } else {
        Interface::Chat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_146_ac_10_the_interface_is_the_app_only_when_every_condition_holds() {
        let mac = Env { os: "macos".into(), ssh: false, display: false, terminal: true, agent_seat: false };
        let linux = Env { os: "linux".into(), display: true, ..mac.clone() };
        let none = Flags::default();
        assert_eq!(interface(&mac, &none, true, false), Interface::App, "macOS needs no DISPLAY");
        assert_eq!(interface(&linux, &none, true, false), Interface::App);
        let cases: Vec<(&str, Env, Flags, bool, bool)> = vec![
            ("no app", mac.clone(), none.clone(), false, false),
            ("opted out", mac.clone(), none.clone(), true, true),
            ("SSH on macOS", Env { ssh: true, ..mac.clone() }, none.clone(), true, false),
            ("SSH on Linux", Env { ssh: true, ..linux.clone() }, none.clone(), true, false),
            ("Linux without DISPLAY or WAYLAND_DISPLAY", Env { display: false, ..linux.clone() }, none.clone(), true, false),
            ("another system", Env { os: "freebsd".into(), display: true, ..mac.clone() }, none.clone(), true, false),
            ("a pipe", Env { terminal: false, ..mac.clone() }, none.clone(), true, false),
            ("an agent seat", Env { agent_seat: true, ..mac.clone() }, none.clone(), true, false),
            ("a console flag", mac.clone(), Flags { console_flag: true, ..none.clone() }, true, false),
            ("a home other than the default", mac.clone(), Flags { other_home: true, ..none.clone() }, true, false),
        ];
        for (why, env, flags, found, opted_out) in cases {
            assert_eq!(interface(&env, &flags, found, opted_out), Interface::Chat, "{why}");
        }
    }

    #[test]
    fn spec_146_od_3_console_flags_and_a_scratch_home_keep_delphi_in_the_terminal() {
        let t = tempfile::tempdir().unwrap();
        let default = t.path().join("home-default");
        std::fs::create_dir_all(&default).unwrap();
        let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert!(!Flags::of_args(&a("--workspace w"), &default).console_flag);
        assert!(!Flags::of_args(&a("--workspace w"), &default).other_home, "no --home is the default home");
        for f in CONSOLE_FLAGS {
            assert!(Flags::of_args(&a(&format!("--workspace w {f}")), &default).console_flag, "{f}");
        }
        assert!(!Flags::of_args(&a(&format!("--home {}", default.display())), &default).other_home, "--home naming the default home");
        let dotted = format!("--home {}/../home-default", default.display());
        assert!(!Flags::of_args(&a(&dotted), &default).other_home, "the same folder by another path");
        assert!(Flags::of_args(&a(&format!("--home {}", t.path().join("scratch").display())), &default).other_home);
        assert!(Flags::of_args(&a("--home"), &default).other_home, "a --home without a value is not the default");
    }

    fn git_dir(parent: &Path, name: &str) -> PathBuf {
        let d = parent.join(name);
        std::fs::create_dir_all(d.join(".git")).unwrap();
        std::fs::canonicalize(d).unwrap()
    }

    #[test]
    fn an_unregistered_git_project_uses_the_default_workspace_without_writes() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let proj = git_dir(t.path(), "my app");
        let before = home::projects(&home.join("workspaces/default"));
        let (ws, notes) = ensure_workspace(&home, &proj, None).unwrap();
        assert_eq!(ws.name, DEFAULT_WORKSPACE);
        assert_eq!(notes.len(), 1);
        assert!(ws.dir.join("config.toml").exists());
        assert!(home::projects(&ws.dir).is_empty());
        assert!(!proj.join(".delphi-project").exists());
        assert_eq!(before, home::projects(&home.join("workspaces/default")));
        let (again, notes) = ensure_workspace(&home, &proj, None).unwrap();
        assert_eq!(again.name, DEFAULT_WORKSPACE);
        assert!(notes[0].contains("Using"));
    }

    #[test]
    fn unrelated_unregistered_git_directories_share_default_workspace() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let a = git_dir(&t.path().join("a"), "app");
        let b = git_dir(&t.path().join("b"), "app");
        assert_eq!(ensure_workspace(&home, &a, None).unwrap().0.name, DEFAULT_WORKSPACE);
        assert_eq!(ensure_workspace(&home, &b, None).unwrap().0.name, DEFAULT_WORKSPACE);
    }

    #[test]
    fn outside_a_repository_the_default_workspace_has_no_projects() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let plain = t.path().join("scratch");
        std::fs::create_dir_all(&plain).unwrap();
        let (ws, notes) = ensure_workspace(&home, &plain, None).unwrap();
        assert_eq!(ws.name, DEFAULT_WORKSPACE);
        assert!(notes[0].contains("Created"));
        assert!(home::projects(&ws.dir).is_empty());
        assert!(ws.dir.join("local/memory/agents").is_dir());
        let (_, notes) = ensure_workspace(&home, &plain, None).unwrap();
        assert!(notes[0].contains("Using"));
    }

    /// specs/058 A11 AC-24 (§23.3.3): in a moved project's folder the start notes carry the operator's line, with the old path and
    /// `delphi relink`; the marker selects no workspace (R1), so the folder still starts in the default workspace.
    #[test]
    fn a_moved_project_folder_gets_the_operators_held_line_among_the_start_notes() {
        let t = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(t.path()).unwrap();
        let home = base.join("home");
        let w = home::init(&InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![], theme: "greek".into() }).unwrap();
        let old = base.join("alpha");
        std::fs::create_dir_all(&old).unwrap();
        let rec = home::register_and_list(&w.dir, &old).unwrap();
        let new = base.join("alpha-new");
        std::fs::rename(&old, &new).unwrap();
        let (ws, notes) = ensure_workspace(&home, &new, None).unwrap();
        assert_eq!(ws.name, DEFAULT_WORKSPACE);
        let line = format!("project {} isn't at {}: run `delphi relink` in its new folder", rec.display_name, old.display());
        assert!(notes.contains(&line), "{notes:?}");
        // A folder that is not held gets no such note.
        let (_, notes) = ensure_workspace(&home, &base, None).unwrap();
        assert!(!notes.iter().any(|n| n.contains("relink")), "{notes:?}");
    }

    #[test]
    fn an_unknown_explicit_workspace_is_an_error_not_a_new_one() {
        let t = tempfile::tempdir().unwrap();
        assert!(ensure_workspace(&t.path().join("home"), t.path(), Some("nope".into())).is_err());
    }

    #[test]
    fn remedies_are_picked_from_findings_once_each() {
        let mut r = Report::default();
        r.warn("7 model-access", "", "no endpoints configured (`delphi endpoints add`, specs/009)");
        r.warn("10 harness", "claude-sub", "`claude` is installed but not signed in: run `claude auth login`");
        r.warn("7 model-access", "x", "last probe: expired");
        r.warn("7 model-access", "y", "probe results are over 24 hours old");
        r.push(Level::Ok, "9 sandbox", "", "off");
        assert_eq!(remedies(&r), vec![Remedy::Setup, Remedy::ClaudeLogin, Remedy::Probe]);
        assert!(remedies(&Report::default()).is_empty());
    }

    #[test]
    fn access_drift_offers_a_review_unless_setup_will_show_it_anyway() {
        let mut r = Report::default();
        r.warn("3 taint-audit", "config.toml", "endpoint/access/auth blocks differ from the ratified version: Red-tier proposal (specs/009 §5)");
        assert_eq!(remedies(&r), vec![Remedy::RatifyConfig]);
        r.warn("7 model-access", "", "no endpoints configured (`delphi endpoints add`, specs/009)");
        assert_eq!(remedies(&r), vec![Remedy::Setup], "setup ends with the same review");
    }

    /// Answers "no" to everything and remembers what it was asked.
    #[derive(Default)]
    struct Decliner {
        asked: Vec<String>,
    }

    impl Ui for Decliner {
        fn say(&mut self, _text: &str) {}
        fn yes_no(&mut self, question: &str, _default: bool) -> bool {
            self.asked.push(question.to_string());
            false
        }
        fn line(&mut self, _question: &str, default: &str) -> String {
            default.to_string()
        }
        fn secret(&mut self, _question: &str) -> String {
            String::new()
        }
        fn open_url(&mut self, _url: &str) {}
    }

    #[test]
    fn declining_the_guided_setup_is_asked_once_not_twice() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let proj = git_dir(t.path(), "app");
        let (ws, _) = ensure_workspace(&home, &proj, None).unwrap();
        assert_eq!(endpoint_count(&ws.dir), 0, "a new workspace has no model access");
        let mut ui = Decliner::default();
        let opts = crate::doctor::Options { require_providers: false };
        onboard(&mut ui, &setup::RealEnv, &[], &home, &ws, &proj, &|| crate::doctor::run(&home, &ws, &opts));
        let setup_asks = ui.asked.iter().filter(|q| q.as_str() == Remedy::Setup.question()).count();
        assert_eq!(setup_asks, 1, "asked: {:?}", ui.asked);
    }

    #[test]
    fn the_notice_is_one_static_line_that_names_the_problem_and_the_fix() {
        assert!(notice(&Report::default(), false).is_none());
        let mut r = Report::default();
        r.warn("10 harness", "claude-sub", "`claude` is installed but not signed in: run `claude auth login`");
        r.warn("7 model-access", "x", "last probe: expired");
        let n = notice(&r, false).unwrap();
        assert!(!n.contains('\n') && n.contains("not signed in") && n.contains("(+1 more)") && n.contains("delphi doctor"), "{n}");
        r.push(Level::Fail, "3 taint-audit", "config.toml", "x".repeat(300));
        r.push(Level::Fail, "5 other", "", "second");
        let n = notice(&r, false).unwrap();
        assert!(n.starts_with("delphi: blocked") && n.contains("(+1 more)") && n.len() < 200 && !n.contains('\n'), "{n}");
    }

    #[test]
    fn a_declined_setup_is_not_repeated_as_a_warning() {
        let mut r = Report::default();
        r.warn("7 model-access", "", "no endpoints configured (`delphi endpoints add`, specs/009)");
        assert!(notice(&r, true).is_none());
        assert!(notice(&r, false).is_some());
    }

    #[test]
    fn a_changed_config_or_release_invalidates_the_healthy_stamp() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path();
        std::fs::create_dir_all(ws.join("local")).unwrap();
        std::fs::write(ws.join("config.toml"), "a = 1").unwrap();
        assert!(!healthy_before(ws));
        std::fs::write(marker(ws), health_stamp(ws)).unwrap();
        assert!(healthy_before(ws));
        std::fs::write(ws.join("config.toml"), "a = 2").unwrap();
        assert!(!healthy_before(ws), "a changed config reruns the doctor");
        std::fs::write(marker(ws), env!("CARGO_PKG_VERSION")).unwrap();
        assert!(!healthy_before(ws), "an old-format marker reruns once");
    }

    // ── `specs/154` S2: the bridge's offer at `doctor --fix` and at the first start ─────────────────────────────────────────

    use crate::subscription_only::{self as only, AskFacts};
    use std::cell::{Cell, RefCell};

    /// A machine for the bridge's offer: what the gate reads, a keychain, the bridge's test call, and a signed-in `claude` for the
    /// guided setup.
    #[derive(Default)]
    struct Machine {
        facts: AskFacts,
        stored: RefCell<Vec<String>>,
        test_calls: Cell<usize>,
    }

    impl setup::Env for Machine {
        fn run(&self, program: &str, args: &[&str]) -> Option<(i32, String)> {
            match (program, args.first().copied()) {
                ("claude", Some("--version")) => Some((0, "2.1.310 (Claude Code)\n".into())),
                ("claude", Some("auth")) => Some((0, "{\"loggedIn\":true,\"subscriptionType\":\"pro\"}".into())),
                _ => None,
            }
        }
        fn run_tty(&self, _: &str, _: &[&str]) -> bool {
            false
        }
        fn secret_set(&self, name: &str, _: &str) -> Result<(), String> {
            self.stored.borrow_mut().push(name.into());
            Ok(())
        }
        fn secret_get(&self, name: &str) -> Result<Option<String>, String> {
            Ok(self.stored.borrow().iter().any(|n| n == name).then(|| "stored".to_string()))
        }
        fn secret_delete(&self, name: &str) -> Result<(), String> {
            self.stored.borrow_mut().retain(|n| n != name);
            Ok(())
        }
        fn http_get(&self, _: &str, _: &[(&str, &str)]) -> Result<(u16, String), String> {
            Err("offline".into())
        }
        fn ask_facts(&self) -> AskFacts {
            self.facts.clone()
        }
        fn bridge_test(&self, _: &Path, _: &Path, _: &delphi_adapter::credential::Secret) -> Result<crate::bridge_cmd::Passed, String> {
            self.test_calls.set(self.test_calls.get() + 1);
            Ok(crate::bridge_cmd::Passed { summary: "test call: claude answered (5 characters)".into(), probed: None })
        }
    }

    /// Answers each question that starts with one of `yes` as given there, any other with its default (an empty line), and the
    /// token prompt with `secret`. Remembers every question with its default.
    #[derive(Default)]
    struct Answers {
        yes: Vec<(&'static str, bool)>,
        secret: String,
        asked: Vec<(String, bool)>,
        said: Vec<String>,
        secrets_asked: usize,
    }

    impl Ui for Answers {
        fn say(&mut self, text: &str) {
            self.said.push(text.to_string());
        }
        fn yes_no(&mut self, question: &str, default: bool) -> bool {
            self.asked.push((question.to_string(), default));
            self.yes.iter().find(|(p, _)| question.starts_with(p)).map(|(_, a)| *a).unwrap_or(default)
        }
        fn line(&mut self, _: &str, default: &str) -> String {
            default.to_string()
        }
        fn secret(&mut self, _: &str) -> String {
            self.secrets_asked += 1;
            self.secret.clone()
        }
        fn open_url(&mut self, _: &str) {}
    }

    impl Answers {
        fn bridge_asked(&self) -> usize {
            self.asked.iter().filter(|(q, _)| q == BRIDGE_QUESTION).count()
        }
    }

    /// A workspace whose only allowed endpoint is the `claude` harness, with no `[bridge.claude] credential`.
    fn claude_only_workspace() -> (tempfile::TempDir, PathBuf, Workspace) {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let ws = home::init(&InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![], theme: "greek".into() }).unwrap();
        let cfg = format!("{}[[endpoints]]\nid = \"claude-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n[access]\nallowed_endpoints = [\"claude-sub\"]\n", "[models.claude]\nfast = \"haiku\"\nworkhorse = \"sonnet\"\nfrontier = \"opus\"\n");
        std::fs::write(ws.dir.join("config.toml"), cfg).unwrap();
        // Ratified, as setup leaves it: the bridge flow at a terminal starts only from a clean config (`specs/154` §4.2).
        for p in delphi_engine::ratify::list(&home, &ws.dir).into_iter().filter(|p| p.logical.starts_with("config.toml")) {
            delphi_engine::ratify::apply(&home, &ws.dir, &p.id, p.live_blake3.as_deref().unwrap()).unwrap();
        }
        (t, home, ws)
    }

    /// The doctor's single-calls finding on the workspace's config, standing in for the whole doctor (which would run the CLIs).
    fn single_calls_doctor(ws: &Workspace) -> Report {
        let mut r = Report::default();
        crate::doctor::check_single_calls(&std::fs::read_to_string(ws.dir.join("config.toml")).unwrap(), &mut r);
        r
    }

    /// AC-S2b: the Claude-only warning keys `BridgeClaude`; its question defaults to no, and an empty line stores nothing.
    #[test]
    fn spec_154_ac_s2b_the_bridge_remedy_is_keyed_asked_with_default_no_and_an_empty_line_stores_nothing() {
        let (_t, home, ws) = claude_only_workspace();
        let report = single_calls_doctor(&ws);
        assert_eq!(remedies(&report), vec![Remedy::BridgeClaude], "{:?}", report.findings);
        assert!(!Remedy::BridgeClaude.default_yes() && Remedy::Probe.default_yes());
        let before = std::fs::read(ws.dir.join("config.toml")).unwrap();
        let env = Machine { facts: AskFacts::at_a_terminal(), ..Default::default() };
        let mut ui = Answers::default();
        let (ran, declined) = apply_asking(&mut ui, &env, &[], &home, &ws, &home, &[Remedy::BridgeClaude]);
        assert_eq!(ui.asked, vec![(BRIDGE_QUESTION.to_string(), false)]);
        assert!(!ran && declined == vec![Remedy::BridgeClaude]);
        assert!(ui.said.iter().any(|l| l.trim() == only::LATER), "{:?}", ui.said);
        assert_eq!(std::fs::read(ws.dir.join("config.toml")).unwrap(), before);
        assert!(env.stored.borrow().is_empty() && env.test_calls.get() == 0 && ui.secrets_asked == 0);
        // The generic form ("only subscription tools") offers nothing here, not even the probe its detail mentions.
        let mut r = Report::default();
        r.warn("7 model-access", "config.toml", format!("{}\n{}\nprobe", only::OTHER_FIRST_LINE, only::COPILOT_CURE));
        assert!(remedies(&r).is_empty());
    }

    /// The cases AC-S2c names in which nothing may be asked: each terminal direction, each marker, each non-interactive flag.
    fn refusing(flags: &'static [&'static str]) -> Vec<(String, AskFacts, Vec<&'static str>)> {
        let ok = AskFacts::at_a_terminal();
        let mut out = vec![
            ("stdin a terminal, stdout not".to_string(), AskFacts { stdout_terminal: false, ..ok.clone() }, vec![]),
            ("stdout a terminal, stdin not".to_string(), AskFacts { stdin_terminal: false, ..ok.clone() }, vec![]),
        ];
        for m in only::HOST_AGENT_MARKERS {
            out.push((format!("{m} set"), AskFacts { markers: only::markers_set(|k| k == m), ..ok.clone() }, vec![]));
        }
        for f in flags {
            out.push((format!("{f} given"), ok.clone(), vec![*f]));
        }
        out
    }

    /// AC-S2c at `doctor --fix`: with a Claude-only workspace nothing is asked and nothing stored in every refusing case; at a
    /// terminal with no marker the question appears. A yes runs the bridge flow in this process: token, test call, keychain.
    #[test]
    fn spec_154_ac_s2c_doctor_fix_offers_the_bridge_only_where_the_gate_allows() {
        for (why, facts, flags) in refusing(&[]) {
            assert!(flags.is_empty(), "doctor --fix has no non-interactive flag");
            let (_t, home, ws) = claude_only_workspace();
            let before = std::fs::read(ws.dir.join("config.toml")).unwrap();
            let env = Machine { facts, ..Default::default() };
            let mut ui = Answers { yes: vec![(BRIDGE_QUESTION, true)], ..Default::default() };
            fix_with(&mut ui, &env, &home, &ws, &home, &|| single_calls_doctor(&ws));
            assert_eq!(ui.bridge_asked(), 0, "{why}");
            assert!(ui.said.iter().any(|l| l.trim() == only::LATER), "{why}: {:?}", ui.said);
            assert_eq!(std::fs::read(ws.dir.join("config.toml")).unwrap(), before, "{why}");
            assert!(env.stored.borrow().is_empty() && ui.secrets_asked == 0, "{why}");
        }
        let (_t, home, ws) = claude_only_workspace();
        let env = Machine { facts: AskFacts::at_a_terminal(), ..Default::default() };
        // The operator says yes to the offer and to the ratification (whose default is no, `specs/154` §4.2).
        let mut ui = Answers { yes: vec![(BRIDGE_QUESTION, true), ("Ratify this", true)], secret: "sk-ant-oat01-fixture-bridge-token-0154".into(), ..Default::default() };
        fix_with(&mut ui, &env, &home, &ws, &home, &|| single_calls_doctor(&ws));
        assert_eq!(ui.bridge_asked(), 1);
        assert_eq!((ui.secrets_asked, env.test_calls.get()), (1, 1));
        // The token goes under a fresh account for this attempt (`specs/154` §4.2), which the reference names.
        let stored = env.stored.borrow().clone();
        assert!(stored.len() == 1 && stored[0].starts_with("bridge-claude-"), "{stored:?}");
        let cfg = std::fs::read_to_string(ws.dir.join("config.toml")).unwrap();
        assert!(cfg.contains("[bridge.claude]") && cfg.contains(&format!("keychain:{}", stored[0])), "{cfg}");
        assert!(single_calls_doctor(&ws).findings.iter().all(|f| f.level == Level::Ok), "the doctor's second run is clean");
        // AC-S2d: the stored credential, once ratified, makes the bridged `claude` serve the scout and the writer.
        assert!(ui.asked.iter().any(|(q, _)| q.starts_with("Ratify this")), "{:?}", ui.asked);
        let c = delphi_adapter::config::Config::parse(&cfg).unwrap();
        assert_eq!((only::single_call_server(&c, "scout").as_deref(), only::single_call_server(&c, "writer").as_deref()), (Some("claude-sub"), Some("claude-sub")));
    }

    /// AC-S2c at the first start: the same cases, plus the first start's own flags.
    #[test]
    fn spec_154_ac_s2c_the_first_start_offers_the_bridge_only_where_the_gate_allows() {
        for (why, facts, flags) in refusing(&only::FIRST_START_FLAGS) {
            let (_t, home, ws) = claude_only_workspace();
            let before = std::fs::read(ws.dir.join("config.toml")).unwrap();
            let env = Machine { facts, ..Default::default() };
            let mut ui = Answers { yes: vec![(BRIDGE_QUESTION, true)], ..Default::default() };
            onboard(&mut ui, &env, &flags, &home, &ws, &home, &|| single_calls_doctor(&ws));
            assert_eq!(ui.bridge_asked(), 0, "{why}");
            assert_eq!(std::fs::read(ws.dir.join("config.toml")).unwrap(), before, "{why}");
            assert!(env.stored.borrow().is_empty() && ui.secrets_asked == 0, "{why}");
        }
        let (_t, home, ws) = claude_only_workspace();
        let env = Machine { facts: AskFacts::at_a_terminal(), ..Default::default() };
        let mut ui = Answers::default();
        onboard(&mut ui, &env, &[], &home, &ws, &home, &|| single_calls_doctor(&ws));
        assert_eq!(ui.asked.iter().filter(|(q, d)| q == BRIDGE_QUESTION && !d).count(), 1, "{:?}", ui.asked);
        assert!(env.stored.borrow().is_empty(), "an empty line stores nothing");
    }

    /// AC-S2b, last sentence: in a first start where the guided setup ran, the doctor's `BridgeClaude` is not offered.
    #[test]
    fn spec_154_ac_s2b_after_the_guided_setup_ran_the_first_start_does_not_offer_the_bridge_again() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let ws = home::init(&InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![], theme: "greek".into() }).unwrap();
        assert_eq!(endpoint_count(&ws.dir), 0);
        let env = Machine { facts: AskFacts::at_a_terminal(), ..Default::default() };
        let mut ui = Answers::default();
        onboard(&mut ui, &env, &[], &home, &ws, &home, &|| single_calls_doctor(&ws));
        assert!(ui.asked.iter().any(|(q, _)| q == Remedy::Setup.question()), "{:?}", ui.asked);
        assert!(only::claude_only_at(&ws.dir), "the guided setup left a Claude-only config: {}", std::fs::read_to_string(ws.dir.join("config.toml")).unwrap());
        assert!(remedies(&single_calls_doctor(&ws)).contains(&Remedy::BridgeClaude), "the doctor would offer it");
        // Asked once, by the guided setup itself (`specs/154` §4.2, S1); the preflight does not ask again.
        assert_eq!(ui.bridge_asked(), 1, "{:?}", ui.asked);
    }

    #[test]
    fn drifted_files_get_a_hint_not_a_bulk_ratify() {
        let mut r = Report::default();
        r.warn("3 taint-audit", "REVIEW.md", "differs from the ratified copy: staged as a pending proposal; agents keep loading local/ratified/");
        assert!(remedies(&r).is_empty());
        assert!(drift_hint(&r).unwrap().contains("/ratify"));
        assert!(drift_hint(&Report::default()).is_none());
    }

    /// A journal of the app's one writer whose file matches neither side: `config.toml` was `old` before, the app meant `new`, and a CLI
    /// write left `now`.
    fn kept_journal(old: &str, new: &str, now: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().to_path_buf();
        let ws = home.join("workspaces/w");
        std::fs::create_dir_all(ws.join("local")).unwrap();
        std::fs::write(ws.join("config.toml"), now).unwrap();
        let hex: String = old.bytes().map(|b| format!("{b:02x}")).collect();
        let j = serde_json::json!({"version": 1, "id": "0123456789abcdef", "keys": ["update.require_signed"], "files": [{"path": "config.toml", "before": hex, "after": blake3::hash(new.as_bytes()).to_hex().to_string()}]});
        std::fs::write(ws.join(delphi_core::registry_lock::COMMIT_JOURNAL), serde_json::to_vec(&j).unwrap()).unwrap();
        (t, home, ws)
    }

    /// specs/138b AC-45: `delphi doctor` lists a kept journal, `--fix` offers `RatifyJournal`, and its default keeps the CLI's bytes and
    /// discards the journal; restoring is the other choice and puts "before" back.
    #[test]
    fn spec_138b_ac_45_ratify_journal_is_listed_and_its_default_keeps_the_cli_bytes() {
        let (old, new, cli) = ("[update]\nrequire_signed = false\n", "[update]\nrequire_signed = true\n", "[update]\nrequire_signed = false\n# cli\n");
        let (_t, home, ws) = kept_journal(old, new, cli);
        let (location, message) = delphi_engine::ratify_commit::doctor_problem(&ws).expect("a doctor problem");
        assert!(message.contains("config.toml: other"), "{message}");
        let mut r = Report::default();
        r.fail("3 taint-audit", location, message);
        assert_eq!(remedies(&r), vec![Remedy::RatifyJournal]);
        assert!(Remedy::RatifyJournal.default_yes());
        let mut ui = Answers::default();
        ratify_journal(&mut ui, &delphi_core::durable::Real, &home, &ws);
        assert!(ui.asked.iter().any(|(q, d)| q.starts_with("Keep the current files") && *d), "{:?}", ui.asked);
        assert!(ui.said.iter().any(|l| l.contains("config.toml: other")), "{:?}", ui.said);
        assert_eq!(std::fs::read_to_string(ws.join("config.toml")).unwrap(), cli, "keep never restores");
        assert!(!ws.join(delphi_core::registry_lock::COMMIT_JOURNAL).exists() && delphi_engine::ratify_commit::doctor_problem(&ws).is_none());
        // The other choice restores "before".
        let (_t, home, ws) = kept_journal(old, new, cli);
        let mut ui = Answers { yes: vec![("Keep the current files", false)], ..Default::default() };
        ratify_journal(&mut ui, &delphi_core::durable::Real, &home, &ws);
        assert_eq!(std::fs::read_to_string(ws.join("config.toml")).unwrap(), old, "{:?}", ui.said);
        assert!(!ws.join(delphi_core::registry_lock::COMMIT_JOURNAL).exists());
    }

    /// Red-team #1297 P1-3: a journal without the rollback intent whose files are each "after" is the one start-up recovery (applied) and a
    /// daemon holding it unsettled (rolled back) would decide oppositely. With the daemon running, `--fix` leaves it to the daemon and
    /// changes nothing; a journal with the intent is rolled back by both; with no daemon, recovery settles it.
    #[test]
    fn spec_138b_ac_45_rt_p1_3_doctor_defers_to_a_running_daemon() {
        let (old, new) = ("[update]\nrequire_signed = false\n", "[update]\nrequire_signed = true\n");
        let journal = |ws: &Path| ws.join(delphi_core::registry_lock::COMMIT_JOURNAL);
        let cfg = |ws: &Path| std::fs::read_to_string(ws.join("config.toml")).unwrap();
        let (_t, home, ws) = kept_journal(old, new, new);
        let mut ui = Answers::default();
        ratify_journal_with(&mut ui, &delphi_core::durable::Real, &home, &ws, &|| true);
        assert!(ui.said.iter().any(|l| l.contains("running daemon is settling")), "{:?}", ui.said);
        assert!(journal(&ws).exists() && cfg(&ws) == new, "nothing was changed");
        // With the rollback intent recorded, the daemon and the remedy both roll back: the remedy does not defer.
        let mut j: serde_json::Value = serde_json::from_slice(&std::fs::read(journal(&ws)).unwrap()).unwrap();
        j["intent"] = "rollback".into();
        std::fs::write(journal(&ws), serde_json::to_vec(&j).unwrap()).unwrap();
        let mut ui = Answers::default();
        ratify_journal_with(&mut ui, &delphi_core::durable::Real, &home, &ws, &|| true);
        assert!(!journal(&ws).exists() && cfg(&ws) == old, "{:?}", ui.said);
        // No daemon: recovery settles it, as a start does.
        let (_t, home, ws) = kept_journal(old, new, new);
        ratify_journal_with(&mut Answers::default(), &delphi_core::durable::Real, &home, &ws, &|| false);
        assert!(!journal(&ws).exists() && cfg(&ws) == new);
    }

    /// Red-team #1297 round 3 P1-D (§20.17.2 item 2): whether to leave the journal to a running daemon is decided under the writer locks, in
    /// the one acquisition that then recovers: paused at that decision, the remedy holds the locks, so a daemon cannot settle the journal
    /// between the remedy's look and its action. Each answer is the one the files then show.
    #[test]
    fn spec_138b_ac_45_rt_r3_p1_d_the_deferral_is_decided_under_the_writer_locks() {
        let (old, new) = ("[update]\nrequire_signed = false\n", "[update]\nrequire_signed = true\n");
        for live in [true, false] {
            let (_t, home, ws) = kept_journal(old, new, new);
            let asked = std::cell::Cell::new(false);
            let paused = || {
                asked.set(true);
                // The pause: a daemon trying to settle now waits for the remedy's locks.
                assert!(delphi_core::registry_lock::lock_registries_within(&ws, std::time::Duration::ZERO).is_err(), "the deferral is decided under the locks");
                assert!(ws.join(delphi_core::registry_lock::COMMIT_JOURNAL).exists(), "nothing settled it before the decision");
                live
            };
            let mut ui = Answers::default();
            ratify_journal_with(&mut ui, &delphi_core::durable::Real, &home, &ws, &paused);
            assert!(asked.get());
            assert_eq!(ws.join(delphi_core::registry_lock::COMMIT_JOURNAL).exists(), live, "{live}: {:?}", ui.said);
        }
    }
}
