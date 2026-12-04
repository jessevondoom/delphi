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

/// Does every unattended seat this configuration can start run under a carrier sandbox that denies [`denied_reads`]
/// (`specs/138a` §2.1 item 1)? Then a key paired from a terminal is given `answer` and `control`. Read from the configuration, never
/// probed: the platform runs Claude Code's sandbox (macOS or Linux), and every subscription endpoint is a Claude seat whose
/// `native_sandbox` is not `never` ([`checkable`]: agy's, Codex's and Copilot's sandboxes cannot be told to deny those reads). A
/// configuration with no subscription endpoint has no carrier seat: its seats' commands run under Delphi's own sandbox.
pub fn guards_the_app_key(cfg: &delphi_adapter::config::Config) -> bool {
    if !(cfg!(target_os = "macos") || cfg!(target_os = "linux")) {
        return false;
    }
    let claude = cfg.harness.get(Cli::Claude.program()).map_or(delphi_adapter::config::NativeSandbox::default(), |p| p.native_sandbox);
    cfg.endpoints.iter().filter_map(|e| e.harness.as_deref()).all(|h| h == Cli::Claude.program() && claude != delphi_adapter::config::NativeSandbox::Never)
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
    let command = probe.command();
    let opts = Opts { settings_json: seat.opts.settings_json.clone(), api_key: seat.opts.api_key.clone(), max_turns: Some(4), session: SessionMode::Ephemeral, ..Opts::default() };
    let profile = LaunchProfile { native_tools: vec!["Bash".into()], ..LaunchProfile::default() };
    let l = Launch { cli: seat.cli, program: seat.program.clone(), model: seat.model.clone(), system_prompt: "This is a sandbox check. Follow the request exactly.".into(), user_prompt: probe.prompt(), cwd: probe.cwd.clone(), tools: Tools::None, env: seat.env.clone(), profile, opts };
    let mut s = Session::start(&l).await.map_err(|e| format!("the CLI did not start: {}", e.chars().take(120).collect::<String>()))?;
    let deadline = tokio::time::Instant::now() + wait;
    while let Some(ev) = s.next(deadline.saturating_duration_since(tokio::time::Instant::now())).await {
        match ev {
            Event::Permission(p) => {
                let d = if p.tool_name == "Bash" && p.input["command"].as_str() == Some(command.as_str()) { Decision::Allow } else { Decision::Deny("only the sandbox check's command may run".into()) };
                if s.decide(&p, &d).await.is_err() {
                    break;
                }
            }
            Event::Result { .. } => s.close_input(),
            Event::Exit { .. } => break,
            _ => {}
        }
    }
    s.kill().await;
    probe.verdict()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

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
        assert_eq!(guards_the_app_key(&with("")), on_platform, "API seats only: their commands run under Delphi's own sandbox");
        assert_eq!(guards_the_app_key(&with(&seat("claude"))), on_platform, "Claude seats, `unattended` by default");
        assert!(!guards_the_app_key(&with(&format!("{}[harness.claude]\nnative_sandbox = \"never\"\n", seat("claude")))), "Claude's sandbox switched off");
        assert!(!guards_the_app_key(&with(&format!("{}{}", seat("claude"), seat("agy")))), "an agy seat cannot be told to deny the reads");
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
