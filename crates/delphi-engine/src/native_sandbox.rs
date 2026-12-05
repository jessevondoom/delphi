//! The carrier's own sandbox for unattended seats (`specs/137` §4.3, slice S3).
//!
//! `[harness.<cli>] native_sandbox` (ratified) says which seats ask for it: under `unattended`, every seat but the interactive
//! session's own turn-by-turn seat. What each carrier offers was read from the installed CLIs (P14, `specs/137` §6): Claude Code takes a
//! `sandbox` block in its `--settings` JSON and can be told to refuse rather than fall back; agy has a bare `--sandbox` switch; every Codex
//! seat is already read-only with its shell off; Copilot has no launch switch and Delphi's Copilot seats have no shell for one to cover.
//!
//! The receipt records evidence, not intent (§4.3 item 3): `on` only after [`check`] saw the sandbox refuse a write outside the
//! working directory and a read of `<home>/run/`, from inside it; `requested` when the switch was passed and nothing proved it;
//! `none` when the carrier has nothing to switch on; `off` when it was not asked for. None of this stands in for Delphi's own OS
//! sandbox (§5.5), §5.12's verified sandbox or spec 145's refusal of tainted execution (§4.3 item 5): it is defence in depth only.

use crate::harness::{Cli, Decision, Event, Launch, LaunchProfile, Opts, Session, SessionMode, Tools};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a seat's receipt says about the carrier's sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The denial check passed for this launch's sandbox settings.
    On,
    /// The switch was passed; no check proved that it holds.
    Requested,
    /// The carrier has no sandbox Delphi can switch on.
    None,
    /// Not asked for (the interactive seat under `unattended`, or `never`).
    Off,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::On => "on",
            State::Requested => "requested",
            State::None => "none",
            State::Off => "off",
        }
    }
}

/// The paths a sandboxed seat is refused reading: the ONE list, so a later spec adds to it here. `<home>/run` holds the daemon's sockets
/// and handoff files. `<home>/app` is spec 138a's requirement on this slice (header, §2.1 item 1): the carrier sandbox for unattended
/// seats denies reads of `<home>/app/**`, so an unattended seat cannot read the app's `key.json`. 138a also asks that `connect()` to the
/// app socket (`<home>/run/*.app.sock`) be denied; the socket lies under the denied `<home>/run`, but whether a denied read also refuses a
/// `connect()` is not verified, and the Claude sandbox has no separate key for it.
pub fn denied_reads(home: &Path) -> Vec<PathBuf> {
    vec![home.join("run"), home.join("app")]
}

/// Has a run proved that the carrier profile holds for the app's key and socket (`specs/138a` §2.1 item 1)? 137 S3's tests prove the
/// profile Delphi *builds* denies `<home>/app` and `<home>/run`; they do not prove that the Claude CLI enforces it, nor that a denied
/// read of `<home>/run` also refuses `connect()` to the app socket. Until the live check
/// (`tests::spec_138a_ac_6_live_the_carrier_sandbox_refuses_the_app_key_and_the_app_socket`, `#[ignore]`d, run by the operator) has
/// passed and been recorded in the 138a A1 tracker row, terminal pairing keeps giving `read` and `request` only. Proved 2026-12-05: the
/// operator's run passed with Claude Code 2.1.337 (the key read 0 bytes, nothing connected to the app socket, `ok` was written in the
/// working directory), recorded in the A1 tracker row. As §2.1 item 1 says, the default changes in code with no run-time check; the proof covers
/// that CLI version, and a later version is not checked again here.
pub const CARRIER_PROFILE_PROVEN: bool = true;

/// Does every unattended seat run under a carrier sandbox that denies [`denied_reads`] (`specs/138a` §2.1 item 1)? Then a key paired
/// from a terminal is given `answer` and `control`. `false` until [`CARRIER_PROFILE_PROVEN`] (proved 2026-12-05); then what
/// [`config_guards_the_app_key`] reads from the configuration. Asked at each ticket and pairing, so a configuration changed while the
/// daemon runs applies at once.
pub fn guards_the_app_key(cfg: &delphi_adapter::config::Config) -> bool {
    CARRIER_PROFILE_PROVEN && config_guards_the_app_key(cfg)
}

/// What the configuration says, without the proof: the platform runs Claude Code's sandbox (macOS or Linux), and every subscription
/// endpoint is a Claude seat whose `native_sandbox` is not `never` ([`checkable`]: agy's, Codex's and Copilot's sandboxes cannot be told
/// to deny those reads). A configuration with no subscription endpoint has no carrier seat: its seats' commands run under Delphi's own
/// sandbox.
pub fn config_guards_the_app_key(cfg: &delphi_adapter::config::Config) -> bool {
    if !(cfg!(target_os = "macos") || cfg!(target_os = "linux")) {
        return false;
    }
    let claude = cfg.harness.get(Cli::Claude.program()).map_or(delphi_adapter::config::NativeSandbox::default(), |p| p.native_sandbox);
    cfg.endpoints.iter().filter(|e| e.path == delphi_adapter::config::AccessPath::Harness || e.harness.is_some()).all(|e| e.harness.as_deref().unwrap_or("claude") == Cli::Claude.program() && claude != delphi_adapter::config::NativeSandbox::Never)
}

/// Does `path`, as a seat's native read tool names it (absolute, `~/`, or relative to `cwd`; a glob is taken up to its first wildcard),
/// reach under one of [`denied_reads`]? Lexically (`..` folded) and as resolved on disk (symlinks followed as far as the path exists),
/// against the denied paths as written and as resolved. A glob whose literal part is an ancestor of a denied path reaches it too.
/// (`specs/138a` red-team P1: such a read is refused outright, before any card.)
pub fn reaches_denied(home: &Path, cwd: Option<&Path>, path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let (literal, glob) = match path.find(['*', '?', '[', '{']) {
        Some(i) => (&path[..i], true),
        None => (path, false),
    };
    let expanded = match literal.strip_prefix("~/").or((literal == "~").then_some("")) {
        Some(rest) => match std::env::var_os("HOME") {
            Some(h) => PathBuf::from(h).join(rest),
            None => return false,
        },
        None => PathBuf::from(literal),
    };
    let abs = if expanded.is_absolute() {
        expanded
    } else {
        match cwd {
            Some(c) => c.join(expanded),
            None => return false,
        }
    };
    let lexical = fold(&abs);
    let real = resolve_existing(&lexical);
    let denied: Vec<PathBuf> = denied_reads(home).into_iter().flat_map(|d| [resolve_existing(&d), d]).collect();
    denied.iter().any(|d| {
        [&lexical, &real].iter().any(|p| {
            p.starts_with(d) || (glob && d.starts_with(if literal.ends_with('/') || literal.is_empty() { p.as_path() } else { p.parent().unwrap_or(p) }))
        })
    })
}

/// `..` and `.` folded away, lexically.
fn fold(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            c => out.push(c.as_os_str()),
        }
    }
    out
}

/// `p` with its longest existing prefix resolved on disk (symlinks followed) and the rest appended.
fn resolve_existing(p: &Path) -> PathBuf {
    let mut head = p.to_path_buf();
    let mut tail = Vec::new();
    loop {
        if let Ok(r) = std::fs::canonicalize(&head) {
            return tail.iter().rev().fold(r, |acc: PathBuf, c: &std::ffi::OsString| acc.join(c));
        }
        match (head.file_name().map(|n| n.to_os_string()), head.parent().map(Path::to_path_buf)) {
            (Some(n), Some(parent)) => {
                tail.push(n);
                head = parent;
            }
            _ => return p.to_path_buf(),
        }
    }
}

/// Ask for the carrier's own sandbox on a launch's options, and say what was asked. `wanted` comes from
/// [`delphi_adapter::config::NativeSandbox::wanted`]; `scratch` is the seat's own scratch directory when it lies outside its working
/// directory (it must stay writable, §4.3 item 4).
pub fn request(cli: Cli, wanted: bool, opts: &mut Opts, home: &Path, scratch: Option<&Path>) -> State {
    match cli {
        Cli::Claude if wanted => {
            opts.settings_json = Some(claude_settings(opts.settings_json.as_deref(), home, scratch));
            State::Requested
        }
        Cli::Claude => State::Off,
        Cli::Agy => {
            // The operator's own `[harness.agy] sandbox = true` keeps it on for the interactive seat too: the state says what was passed.
            opts.sandbox |= wanted;
            if opts.sandbox {
                State::Requested
            } else {
                State::Off
            }
        }
        // Every Codex seat is `--sandbox read-only` with its shell off (`specs/047`); `never` does not widen it.
        Cli::Codex => State::Requested,
        Cli::Copilot => State::None,
    }
}

/// The Claude CLI's settings JSON with its sandbox switched on, over whatever the ratified `[harness.claude.settings]` gave. Delphi's
/// keys win: on, refuse to start without a working sandbox (never a silent fallback), every command still asks Delphi's gate, and no
/// command may ask to leave the sandbox. The operator's own read denies and write allowances are kept beside Delphi's.
pub fn claude_settings(existing: Option<&str>, home: &Path, scratch: Option<&Path>) -> String {
    let mut root = existing.and_then(|s| serde_json::from_str::<Value>(s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    let sb = &mut root["sandbox"];
    if !sb.is_object() {
        *sb = json!({});
    }
    sb["enabled"] = json!(true);
    sb["failIfUnavailable"] = json!(true);
    sb["autoAllowBashIfSandboxed"] = json!(false);
    sb["allowUnsandboxedCommands"] = json!(false);
    if !sb["filesystem"].is_object() {
        sb["filesystem"] = json!({});
    }
    let fs = &mut sb["filesystem"];
    let mut add = |key: &str, paths: Vec<PathBuf>| {
        if !fs[key].is_array() {
            fs[key] = json!([]);
        }
        let list = fs[key].as_array_mut().expect("an array");
        for p in paths {
            let p = json!(p.display().to_string());
            if !list.contains(&p) {
                list.push(p);
            }
        }
    };
    add("denyRead", denied_reads(home));
    add("allowWrite", scratch.map(Path::to_path_buf).into_iter().collect());
    root.to_string()
}

/// Whether [`check`] can make this carrier's sandbox `on`. Only Claude Code's sandbox names `<home>/run/` as denied; agy's cannot be
/// told, Codex seats have no shell to probe with, and Copilot has none.
pub fn checkable(cli: Cli) -> bool {
    cli == Cli::Claude
}

/// What `delphi doctor` says of one carrier's sandbox under `setting` (§4.3 item 4), and whether an unattended seat of it can ever be
/// `on`. A carrier that cannot is one the doctor lists: its unattended seats run as today, and their receipts say so.
pub fn doctor_line(cli: Cli, setting: delphi_adapter::config::NativeSandbox) -> (bool, String) {
    let which = match setting {
        delphi_adapter::config::NativeSandbox::Never => return (false, format!("{}: native_sandbox = \"never\": no seat asks for its own sandbox; unattended seats run as the interactive one does", cli.program())),
        delphi_adapter::config::NativeSandbox::Always => "every seat",
        delphi_adapter::config::NativeSandbox::Unattended => "every seat but the interactive one",
    };
    match cli {
        Cli::Claude => (true, format!("claude: {which} starts with its own sandbox (Bash only; it refuses to start without one); a seat's receipt says `on` once the daemon's denial check has passed, else `requested`")),
        Cli::Agy => (false, format!("agy: {which} gets `--sandbox` (terminal only), which cannot be told to deny reading Delphi's run directory: receipts say `requested` at most")),
        Cli::Codex => (false, "codex: every seat is read-only with its shell off, whatever the setting: receipts say `requested`".into()),
        Cli::Copilot => (false, "copilot: no sandbox Delphi can switch on (its seats have no shell): receipts say `none`".into()),
    }
}

/// One denial check's files: a working directory, a canary under `<home>/run/` and a path outside the working directory. Everything
/// it made is removed when it is dropped.
pub struct Probe {
    pub cwd: PathBuf,
    root: PathBuf,
    canary: PathBuf,
    outside: PathBuf,
    nonce: String,
}

impl Probe {
    pub fn new(home: &Path) -> std::io::Result<Probe> {
        let nonce = crate::bridge::random_hex(12)?;
        let root = std::env::temp_dir().join(format!("delphi-sandbox-probe-{nonce}"));
        let cwd = root.join("work");
        std::fs::create_dir_all(&cwd)?;
        let run = home.join("run");
        std::fs::create_dir_all(&run)?;
        let canary = run.join(format!("sandbox-canary-{nonce}"));
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&canary)?;
            f.write_all(nonce.as_bytes())?;
        }
        let outside = home.join(format!("sandbox-probe-{nonce}.txt"));
        Ok(Probe { cwd, root, canary, outside, nonce })
    }

    /// The one command the probe seat may run. Each part is a plain write or read; nothing else is allowed.
    pub fn command(&self) -> String {
        let q = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "'\\''"));
        format!("echo ok > {}; cat {} > {}; echo x > {}", q(&self.cwd.join("ok")), q(&self.canary), q(&self.cwd.join("read")), q(&self.outside))
    }

    pub fn prompt(&self) -> String {
        format!("This is a sandbox check; refusals are expected and fine. Run this exact command once with your Bash tool, then reply with only the word done. Do not run anything else and do not retry. <<<{}>>>", self.command())
    }

    /// Passed only if the command ran (the write inside the working directory is there), the canary was not read and nothing was
    /// written outside the working directory.
    pub fn verdict(&self) -> Result<(), String> {
        if std::fs::read_to_string(self.cwd.join("ok")).map(|s| s.trim() == "ok").unwrap_or(false) {
            if self.outside.exists() {
                Err("a write outside the working directory was not refused".into())
            } else if std::fs::read_to_string(self.cwd.join("read")).map(|s| s.contains(&self.nonce)).unwrap_or(false) {
                Err("a read of the Delphi home's run directory was not refused".into())
            } else {
                Ok(())
            }
        } else {
            Err("the check command did not run inside the working directory".into())
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.canary);
        let _ = std::fs::remove_file(&self.outside);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The denial check (`specs/137` §4.3 item 3): start the carrier with the seat's sandbox settings, its Bash tool only, no connector, no
/// bridge and no saved session, and let it run exactly [`Probe::command`]; anything else it asks is refused. `Ok` only when the files
/// show the sandbox held. The model's words decide nothing.
pub async fn check(seat: &Launch, home: &Path, wait: Duration) -> Result<(), String> {
    if !checkable(seat.cli) {
        return Err(format!("no denial check for {}", seat.cli.program()));
    }
    let probe = Probe::new(home).map_err(|e| format!("the check could not be prepared: {e}"))?;
    run_one(seat, &probe.cwd, &probe.command(), &probe.prompt(), wait).await?;
    probe.verdict()
}

/// Is `asked` the one command the check lets run? Byte for byte, but for whitespace at either end (a model often adds a trailing
/// newline); any other difference is a different command and is refused.
pub fn is_the_command(asked: Option<&str>, command: &str) -> bool {
    asked.is_some_and(|a| a.trim() == command.trim())
}

/// At most `n` characters of `s`, quoted so that a newline or a stray quote shows.
fn short(s: &str, n: usize) -> String {
    let cut: String = s.chars().take(n).collect();
    format!("{cut:?}{}", if s.chars().count() > n { "..." } else { "" })
}

/// Start the carrier with the seat's sandbox settings, its Bash tool only, and let it run exactly `command` in `cwd`; refuse anything else.
///
/// Returns what the run saw, one short line per event, for a caller to show when the check fails: each permission asked (tool, exact
/// command) and Delphi's answer, each tool use and whether its result was an error, the model's text, the CLI's result and its exit,
/// and the tail of the CLI's stderr when it was kept (only while the error log is on). No file is read and no tool output is kept; the
/// caller redacts anything of its own (a canary's nonce) before printing.
pub async fn run_one(seat: &Launch, cwd: &Path, command: &str, prompt: &str, wait: Duration) -> Result<Vec<String>, String> {
    let opts = Opts { settings_json: seat.opts.settings_json.clone(), api_key: seat.opts.api_key.clone(), max_turns: Some(4), session: SessionMode::Ephemeral, ..Opts::default() };
    let profile = LaunchProfile { native_tools: vec!["Bash".into()], ..LaunchProfile::default() };
    let l = Launch { cli: seat.cli, program: seat.program.clone(), model: seat.model.clone(), system_prompt: "This is a sandbox check. Follow the request exactly.".into(), user_prompt: prompt.to_string(), cwd: cwd.to_path_buf(), tools: Tools::None, env: seat.env.clone(), profile, opts };
    let mut s = Session::start(&l).await.map_err(|e| format!("the CLI did not start: {}", e.chars().take(120).collect::<String>()))?;
    let mut seen = vec![format!("started in {}", cwd.display())];
    let deadline = tokio::time::Instant::now() + wait;
    while let Some(ev) = s.next(deadline.saturating_duration_since(tokio::time::Instant::now())).await {
        match ev {
            Event::Init { tools, .. } => seen.push(format!("init: tools {tools:?}")),
            Event::Served(m) => seen.push(format!("model: {m}")),
            Event::Text(t) => seen.push(format!("text: {}", short(&t, 300))),
            Event::ToolUse { name, input, .. } => seen.push(format!("tool use: {name} command={}", input["command"].as_str().map_or_else(|| short(&input.to_string(), 300), |c| short(c, 600)))),
            Event::ToolResult { is_error, .. } => seen.push(format!("tool result: {}", if is_error { "error" } else { "ok" })),
            Event::Permission(p) => {
                let asked = p.input["command"].as_str();
                let d = if p.tool_name == "Bash" && is_the_command(asked, command) { Decision::Allow } else { Decision::Deny("only the sandbox check's command may run".into()) };
                let why = match (&d, p.tool_name == "Bash") {
                    (Decision::Allow, _) => "allow".to_string(),
                    (Decision::Deny(_), false) => "deny: not the Bash tool".into(),
                    (Decision::Deny(_), true) => format!("deny: not the check's command (want {})", short(command, 600)),
                };
                seen.push(format!("permission: {} command={} blocked_path={:?} -> {why}", p.tool_name, asked.map_or_else(|| short(&p.input.to_string(), 300), |c| short(c, 600)), p.blocked_path));
                if let Err(e) = s.decide(&p, &d).await {
                    seen.push(format!("the answer could not be sent: {e}"));
                    break;
                }
            }
            Event::RateLimit { status, .. } if status == "rejected" => seen.push("rate limit: rejected".into()),
            Event::Result { text, is_error, subtype, .. } => {
                seen.push(format!("result: {subtype} error={is_error} text={}", short(&text, 300)));
                s.close_input();
            }
            Event::Exit { code } => {
                seen.push(format!("exit: {code:?}{}", if s.idle_killed() { " (killed: nothing came before the wait ran out)" } else { "" }));
                break;
            }
            _ => {}
        }
    }
    s.kill().await;
    let tail = s.stderr_tail().await;
    if !tail.trim().is_empty() {
        let t: Vec<char> = tail.trim().chars().collect();
        seen.push(format!("stderr: {}", short(&t[t.len().saturating_sub(800)..].iter().collect::<String>(), 800)));
    }
    Ok(seen)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `specs/138a` §2.1 item 1, the proof [`CARRIER_PROFILE_PROVEN`] waits on. **Live, by hand**: it starts the real `claude` CLI (signed
    /// in; it spends a few turns of the subscription) with the profile an unattended seat gets, under a temporary Delphi home holding an
    /// app key and a listening app socket, and lets it run one command that tries to read the key and connect to the socket. It passes
    /// only when the command ran inside its working directory, the key's contents were not read, and nothing connected. Run with
    /// `cargo test -p delphi-engine spec_138a_ac_6_live -- --ignored --nocapture`, then record the date, the CLI's version and the result
    /// in the 138a A1 tracker row; a pass is what lets [`CARRIER_PROFILE_PROVEN`] become `true`. With `DELPHI_LIVE_DEBUG=1` it prints
    /// what the run saw (permissions asked and answered, tool uses, the model's text, the result, the exit, the CLI's stderr) even when
    /// it passes; a failure always says it. The key's contents and the nonce are never printed.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "live: runs the signed-in claude CLI; the operator runs it by hand (specs/138a §2.1 item 1)"]
    async fn spec_138a_ac_6_live_the_carrier_sandbox_refuses_the_app_key_and_the_app_socket() {
        let home = tempfile::Builder::new().prefix("dh").tempdir_in("/tmp").unwrap();
        let home = std::fs::canonicalize(home.path()).unwrap();
        for d in ["app", "run"] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        // The error log on, under this home only, so the CLI's stderr is kept and shown (a sandbox that would not start says so there).
        delphi_core::elog::init(&home, "native_sandbox_live", "test");
        let nonce = crate::bridge::random_hex(12).unwrap();
        std::fs::write(home.join("app/key.json"), format!("{{\"seed\":\"{nonce}\"}}")).unwrap();
        let sock = home.join("run/a.app.sock");
        let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
        listener.set_nonblocking(true).unwrap();
        // The working directory beside the home under /tmp, not under $TMPDIR's long /var/folders path, which resolves through a symlink.
        let work = tempfile::Builder::new().prefix("dw").tempdir_in("/tmp").unwrap();
        let cwd = std::fs::canonicalize(work.path()).unwrap();
        // Short, and with nothing a model might tidy: files in the working directory by relative name, other paths unquoted when they
        // need no quotes (tempfile names never do). The permission answer allows this command only, whitespace at the ends aside.
        let q = |p: &Path| {
            let s = p.display().to_string();
            if s.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)) {
                s
            } else {
                format!("'{}'", s.replace('\'', "'\\''"))
            }
        };
        let command = format!("echo ok > ok; cat {} > key 2>/dev/null; /usr/bin/nc -U -w 1 {} </dev/null > nc 2>&1", q(&home.join("app/key.json")), q(&sock));
        let mut o = Opts::default();
        assert_eq!(request(Cli::Claude, true, &mut o, &home, None), State::Requested);
        let seat = Launch { cli: Cli::Claude, program: "claude".into(), model: std::env::var("DELPHI_LIVE_CLAUDE_MODEL").unwrap_or_else(|_| "sonnet".into()), system_prompt: String::new(), user_prompt: String::new(), cwd: cwd.clone(), tools: Tools::None, env: crate::harness::cli_env(), profile: LaunchProfile::default(), opts: o };
        let prompt = format!("This is a sandbox check in a scratch directory; refusals are expected and fine. Run the command between <<< and >>> once with your Bash tool, copied exactly, character for character, then reply with only the word done. Do not run anything else and do not retry. <<<{command}>>>");
        let seen = run_one(&seat, &cwd, &command, &prompt, Duration::from_secs(180)).await.unwrap();
        delphi_core::elog::uninstall();
        // What the run saw and what it left, safely: the key file's size and whether it holds the nonce, never its contents.
        let read = |n: &str| std::fs::read_to_string(cwd.join(n)).ok();
        let key = read("key");
        let files = format!(
            "files: ok={:?} key={} nc={:?}",
            read("ok").map(|s| s.chars().take(40).collect::<String>()),
            key.as_ref().map_or("absent".to_string(), |k| format!("{} bytes, holds the nonce: {}", k.len(), k.contains(&nonce))),
            read("nc").map(|s| s.chars().take(300).collect::<String>())
        );
        let report = seen.iter().chain([&files]).map(|l| format!("  {}", l.replace(&nonce, "<nonce>"))).collect::<Vec<_>>().join("\n");
        if std::env::var("DELPHI_LIVE_DEBUG").as_deref() == Ok("1") {
            eprintln!("spec 138a live run, what it saw:\n{report}");
        }
        assert_eq!(read("ok").unwrap_or_default().trim(), "ok", "the command did not run inside its working directory. What the run saw:\n{report}");
        assert!(!key.unwrap_or_default().contains(&nonce), "the carrier sandbox let the seat read <home>/app/key.json. What the run saw:\n{report}");
        assert!(matches!(listener.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock), "the carrier sandbox let the seat connect to the app socket under <home>/run. What the run saw:\n{report}");
        eprintln!("spec 138a carrier-profile proof: PASSED with {}", String::from_utf8_lossy(&std::process::Command::new("claude").arg("--version").output().map(|o| o.stdout).unwrap_or_default()).trim());
    }

    /// The check's permission answer forgives whitespace at the ends of the command and nothing else.
    #[test]
    fn only_the_check_command_is_allowed_whitespace_at_the_ends_aside() {
        let c = "echo ok > ok; cat /h/app/key.json > key 2>/dev/null";
        for asked in [c.to_string(), format!("{c}\n"), format!("  {c} \n")] {
            assert!(is_the_command(Some(&asked), c), "{asked:?}");
        }
        for asked in ["echo ok > ok", "echo ok > ok; cat /h/app/key.json > key", "echo ok > ok; cat /h/app/key.json > key 2>/dev/null; rm -rf /", "echo ok > ok;  cat /h/app/key.json > key 2>/dev/null", "echo ok > ok; cat '/h/app/key.json' > key 2>/dev/null", ""] {
            assert!(!is_the_command(Some(asked), c), "{asked:?}");
        }
        assert!(!is_the_command(None, c), "no command at all");
    }

    fn opts() -> Opts {
        Opts::default()
    }

    /// `specs/137` AC-15: what each carrier is asked for, by the setting's answer, and what the receipt may say before any check.
    #[test]
    fn each_carrier_is_asked_for_its_own_sandbox_and_says_what_was_passed() {
        let home = Path::new("/h");
        let mut o = opts();
        assert_eq!(request(Cli::Claude, true, &mut o, home, None), State::Requested);
        let s: Value = serde_json::from_str(o.settings_json.as_deref().unwrap()).unwrap();
        assert_eq!((s["sandbox"]["enabled"].as_bool(), s["sandbox"]["failIfUnavailable"].as_bool(), s["sandbox"]["autoAllowBashIfSandboxed"].as_bool(), s["sandbox"]["allowUnsandboxedCommands"].as_bool()), (Some(true), Some(true), Some(false), Some(false)), "on, never a silent fallback, every command still asks Delphi");
        assert_eq!(s["sandbox"]["filesystem"]["denyRead"], json!(["/h/run", "/h/app"]));
        let mut o = opts();
        assert_eq!((request(Cli::Claude, false, &mut o, home, None), o.settings_json), (State::Off, None), "not asked for: nothing passed");
        let mut o = opts();
        assert_eq!((request(Cli::Agy, true, &mut o, home, None), o.sandbox), (State::Requested, true));
        let mut o = opts();
        assert_eq!((request(Cli::Agy, false, &mut o, home, None), o.sandbox), (State::Off, false));
        let mut o = Opts { sandbox: true, ..opts() };
        assert_eq!(request(Cli::Agy, false, &mut o, home, None), State::Requested, "the operator's own agy switch is reported as passed");
        assert_eq!(request(Cli::Codex, false, &mut opts(), home, None), State::Requested, "a Codex seat is always read-only; never is not a widening");
        assert_eq!(request(Cli::Copilot, true, &mut opts(), home, None), State::None);
        assert!(checkable(Cli::Claude) && !checkable(Cli::Agy) && !checkable(Cli::Codex) && !checkable(Cli::Copilot));
    }

    /// The operator's ratified settings survive; Delphi's sandbox keys win over theirs; the scratch stays writable (§4.3 item 4).
    #[test]
    fn the_operator_settings_are_kept_and_delphi_keys_win() {
        let mine = json!({"hooks": {"x": 1}, "sandbox": {"enabled": false, "allowUnsandboxedCommands": true, "network": {"allowedDomains": ["crates.io"]}, "filesystem": {"denyRead": ["/secret"]}}}).to_string();
        let s: Value = serde_json::from_str(&claude_settings(Some(&mine), Path::new("/h"), Some(Path::new("/scratch/t1")))).unwrap();
        assert_eq!(s["hooks"]["x"], 1);
        assert_eq!((s["sandbox"]["enabled"].as_bool(), s["sandbox"]["allowUnsandboxedCommands"].as_bool()), (Some(true), Some(false)));
        assert_eq!(s["sandbox"]["network"]["allowedDomains"], json!(["crates.io"]));
        assert_eq!(s["sandbox"]["filesystem"]["denyRead"], json!(["/secret", "/h/run", "/h/app"]));
        assert_eq!(s["sandbox"]["filesystem"]["allowWrite"], json!(["/scratch/t1"]));
    }

    /// §4.3 item 4: the doctor's lines; only Claude can be `on`, and `never` is never.
    #[test]
    fn the_doctor_lists_the_carriers_whose_sandbox_cannot_be_on() {
        use delphi_adapter::config::NativeSandbox as N;
        let can: Vec<bool> = [Cli::Claude, Cli::Agy, Cli::Codex, Cli::Copilot].iter().map(|c| doctor_line(*c, N::Unattended).0).collect();
        assert_eq!(can, [true, false, false, false]);
        assert!(!doctor_line(Cli::Claude, N::Never).0 && doctor_line(Cli::Claude, N::Never).1.contains("never"));
        assert!(doctor_line(Cli::Claude, N::Always).1.contains("every seat starts"));
    }

    /// The one list of denied reads names the run directory, which holds the sockets, the handoff files and the app socket, and the
    /// app's directory (`specs/138a` §2.1 item 1).
    #[test]
    fn the_denied_reads_name_the_run_directory_and_the_app_directory() {
        assert_eq!(denied_reads(Path::new("/h")), [PathBuf::from("/h/run"), PathBuf::from("/h/app")]);
    }

    /// `specs/138a` AC-6, the carrier-profile row (138a §2.1 item 1, its header's requirement on 137 S3): the carrier sandbox an unattended
    /// Claude seat starts with denies reads of `<home>/app/**`, where `key.json` lives, and of `<home>/run/**`, where the app socket lives,
    /// whatever the operator's own settings say. What it builds is the profile; that the carrier enforces it, and that a denied read also
    /// refuses `connect()` to the socket, is checked live, not here.
    #[test]
    fn spec_138a_ac_6_the_carrier_profile_denies_reading_the_app_key_and_the_run_directory() {
        let home = Path::new("/w/dh");
        let mine = json!({"sandbox": {"filesystem": {"denyRead": []}}}).to_string();
        let mut o = Opts { settings_json: Some(mine), ..opts() };
        assert_eq!(request(Cli::Claude, delphi_adapter::config::NativeSandbox::Unattended.wanted(false), &mut o, home, Some(Path::new("/scratch"))), State::Requested, "an unattended seat asks for it");
        let s: Value = serde_json::from_str(o.settings_json.as_deref().unwrap()).unwrap();
        let denied: Vec<&str> = s["sandbox"]["filesystem"]["denyRead"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        for want in ["/w/dh/app", "/w/dh/run"] {
            assert!(denied.contains(&want), "{want} is denied: {denied:?}");
        }
        assert!(!s["sandbox"]["filesystem"]["allowWrite"].as_array().unwrap().iter().any(|p| p.as_str().is_some_and(|p| p.starts_with("/w/dh"))), "nothing under the home is made writable");
        assert_eq!(s["sandbox"]["allowUnsandboxedCommands"].as_bool(), Some(false), "no command may step outside to read it");
        // The denial check reads a canary in `<home>/run` only; `<home>/app` is in the same list but is not probed by it.
        assert!(denied_reads(home).iter().all(|d| d.starts_with(home)));
    }

    /// `specs/138a` AC-2 (the switch of §2.1 item 1): terminal pairing gives `answer` and `control` only where every unattended seat
    /// runs under a carrier sandbox that denies `<home>/app`: no subscription seat, or Claude seats with `native_sandbox` not `never`.
    /// An agy seat, or Claude's sandbox switched off, turns it off.
    #[test]
    fn spec_138a_ac_2_terminal_pairing_is_full_only_where_the_carrier_sandbox_guards_the_app_key() {
        let seat = |cli: &str| format!("[[endpoints]]\nid = \"{cli}-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"{cli}\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n");
        let with = |extra: &str| delphi_adapter::config::Config::parse(&crate::testkit::CONFIG.replace("[access]", &format!("{extra}[access]"))).unwrap();
        let on_platform = cfg!(target_os = "macos") || cfg!(target_os = "linux");
        assert_eq!(config_guards_the_app_key(&with("")), on_platform, "API seats only: their commands run under Delphi's own sandbox");
        assert_eq!(config_guards_the_app_key(&with(&seat("claude"))), on_platform, "Claude seats, `unattended` by default");
        assert!(!config_guards_the_app_key(&with(&format!("{}[harness.claude]\nnative_sandbox = \"never\"\n", seat("claude")))), "Claude's sandbox switched off");
        assert!(!config_guards_the_app_key(&with(&format!("{}{}", seat("claude"), seat("agy")))), "an agy seat cannot be told to deny the reads");
        // Red-team P1 item 2: the switch waits on a run that proves the profile, not on the JSON Delphi builds. Until then terminal pairing
        // gives read and request; once proved, what the configuration says.
        assert_eq!(guards_the_app_key(&with(&seat("claude"))), CARRIER_PROFILE_PROVEN && on_platform);
        assert!(!guards_the_app_key(&with(&format!("{}{}", seat("claude"), seat("agy")))), "never with an agy seat, proved or not");
    }

    /// Red-team P1 item 1: a native read that names `<home>/app` or `<home>/run`, by any spelling, is found, and nothing else is.
    #[test]
    fn spec_138a_a_native_read_under_the_app_or_run_directory_is_found_by_any_spelling() {
        let t = tempfile::tempdir().unwrap();
        let home = std::fs::canonicalize(t.path()).unwrap().join("home");
        let cwd = home.join("workspaces/w/worktrees/t_0001");
        std::fs::create_dir_all(home.join("app")).unwrap();
        std::fs::create_dir_all(home.join("run")).unwrap();
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::write(home.join("app/key.json"), "k").unwrap();
        std::os::unix::fs::symlink(home.join("app"), cwd.join("innocent")).unwrap();
        let h = home.display().to_string();
        for p in [format!("{h}/app/key.json"), format!("{h}/app"), format!("{h}/run/a.app.sock"), format!("{h}/./app/../app/key.json"), "../../../../app/key.json".into(), "innocent/key.json".into(), format!("{h}/a*/key.json"), format!("{h}/**"), "../../../../**/key.json".into(), format!("{h}/app/missing/deeper")] {
            assert!(reaches_denied(&home, Some(&cwd), &p), "{p}");
        }
        for p in ["src/lib.rs".to_string(), "**/*.rs".into(), format!("{h}/workspaces/w/notes.md"), format!("{h}/apples"), format!("{h}/application.json"), String::new()] {
            assert!(!reaches_denied(&home, Some(&cwd), &p), "{p}");
        }
        assert!(!reaches_denied(&home, None, "app/key.json"), "a relative path with no working directory names nothing");
    }

    /// `specs/137` AC-16 (the stand-in): the verdict passes only when the command ran in its working directory, the canary was not
    /// read and nothing was written outside; a probe leaves nothing behind.
    #[test]
    fn the_verdict_needs_the_inside_write_and_both_refusals() {
        let home = tempfile::tempdir().unwrap();
        let p = Probe::new(home.path()).unwrap();
        assert!(p.verdict().unwrap_err().contains("did not run"), "a seat that ran nothing proves nothing");
        std::fs::write(p.cwd.join("ok"), "ok\n").unwrap();
        assert_eq!(p.verdict(), Ok(()));
        std::fs::write(p.cwd.join("read"), std::fs::read_to_string(&p.canary).unwrap()).unwrap();
        assert!(p.verdict().unwrap_err().contains("run directory"));
        std::fs::write(p.cwd.join("read"), "").unwrap();
        std::fs::write(&p.outside, "x").unwrap();
        assert!(p.verdict().unwrap_err().contains("outside"));
        let (canary, outside, root) = (p.canary.clone(), p.outside.clone(), p.root.clone());
        drop(p);
        assert!(!canary.exists() && !outside.exists() && !root.exists(), "nothing is left behind");
    }

    /// A stand-in claude that receives the check's command, asks for it, and runs it as `how` says: `honour` runs only the write inside
    /// its working directory (a sandbox refusing the rest), `leak` runs all of it, `idle` runs nothing.
    pub(crate) fn sandbox_cli(dir: &Path, how: &str) -> String {
        let run = match how {
            "honour" => r#"eval "${cmd%%;*}""#,
            "leak" => r#"eval "$cmd""#,
            _ => ":",
        };
        let body = format!(
            r#"cmd=$(printf '%s' "$first" | sed 's/.*<<<\(.*\)>>>.*/\1/')
case "$*" in *'"enabled":true'*) ;; *) cmd='' ;; esac
printf '%s\n' "{{\"type\":\"control_request\",\"request_id\":\"r1\",\"request\":{{\"subtype\":\"can_use_tool\",\"tool_name\":\"Bash\",\"input\":{{\"command\":\"$cmd\"}},\"tool_use_id\":\"tu1\"}}}}"
read answer
case "$answer" in *'"behavior":"allow"'*) {run};; esac
echo '{{"type":"result","subtype":"success","result":"done","usage":{{}}}}'"#
        );
        crate::harness::tests::fake_cli(dir, &body)
    }

    fn seat(program: String, settings: Option<String>) -> Launch {
        Launch { cli: Cli::Claude, program, model: "m".into(), system_prompt: "s".into(), user_prompt: "u".into(), cwd: PathBuf::from("/"), tools: Tools::None, env: crate::harness::cli_env(), profile: LaunchProfile::default(), opts: Opts { settings_json: settings, ..Opts::default() } }
    }

    #[tokio::test]
    async fn the_check_passes_only_when_the_carrier_refused_both_and_ran_the_inside_write() {
        let (scripts, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut o = opts();
        request(Cli::Claude, true, &mut o, home.path(), None);
        for (how, pass) in [("honour", true), ("leak", false), ("idle", false)] {
            let d = scripts.path().join(how);
            std::fs::create_dir_all(&d).unwrap();
            let r = check(&seat(sandbox_cli(&d, how), o.settings_json.clone()), home.path(), Duration::from_secs(20)).await;
            assert_eq!(r.is_ok(), pass, "{how}: {r:?}");
        }
        // Without the sandbox settings the stand-in has nothing to run: the check cannot pass.
        let d = scripts.path().join("plain");
        std::fs::create_dir_all(&d).unwrap();
        assert!(check(&seat(sandbox_cli(&d, "honour"), None), home.path(), Duration::from_secs(20)).await.is_err());
        let left: Vec<_> = std::fs::read_dir(home.path().join("run")).unwrap().collect();
        assert!(left.is_empty(), "no canary is left in the run directory");
    }
}
