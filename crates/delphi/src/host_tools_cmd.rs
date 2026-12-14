//! `delphi mcp --enable on|off` (`specs/146` §17.1 item 2, row 67, slice G1): the console's `/mcp on|off` at a terminal.
//!
//! It asks the running daemon's `mcp.set` and nothing else, so the daemon's own checks stay the only path that edits `[mcp] enabled`.
//! Inside an agent seat it is refused before anything is asked, as `mcp.set` is. With no daemon, or on any connection error, it changes
//! nothing: it never writes `config.toml` itself and never starts a daemon. It says how to start one, or that the key can be edited by
//! hand, and prints the state the daemon reports.
//!
//! It is the operator's command, so it asks for a console token as the console did. It is not part of the MCP server (`mcp_host` and its
//! modules), which holds no console token and starts nothing (`daemon_start_paths.rs`, specs 137 AC-12 and AC-18).

use delphi_core::client::{Client, ClientError};
use delphi_core::proto::{code, Scope};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

/// Why the switch was not confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    /// No daemon answered, or the connection failed before `mcp.set` was sent: nothing was changed.
    NoDaemon(String),
    /// The daemon answered with a refusal: nothing was changed.
    Refused(String),
    /// `mcp.set` was sent and no answer came back (the connection dropped): the change may have been made (review t_0009 P1 item 2).
    Unknown(String),
}

/// The value of `--enable`: `on` or `off`, nothing else.
pub fn parse(word: Option<&str>) -> Result<bool, String> {
    match word {
        Some("on") => Ok(true),
        Some("off") => Ok(false),
        _ => Err("delphi mcp --enable: say `on` or `off`".into()),
    }
}

/// The cures named when nothing was changed (AC-A6-1): start the daemon, or edit the key by hand.
pub fn cures(config: &Path) -> String {
    format!("Nothing was changed. Start the daemon with `delphi daemon start` and run this again, or set `[mcp] enabled` in {} by hand.", config.display())
}

/// The switch, with what touches the world passed in: `in_seat` (this process was started by an agent seat) and `call` (asks the
/// daemon's `mcp.set` with the wanted state). Prints the state the daemon reports. Exit codes: 0 set · 1 not set · 2 refused or usage.
pub fn switch_with(word: Option<&str>, in_seat: bool, config: &Path, call: impl FnOnce(bool) -> Result<Value, Failed>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let on = match parse(word) {
        Ok(on) => on,
        Err(e) => {
            let _ = writeln!(err, "{e}");
            return 2;
        }
    };
    if in_seat {
        let _ = writeln!(err, "delphi mcp --enable: refused; turning host tools on or off is the operator's, and this process was started by an agent seat");
        return 2;
    }
    match call(on) {
        Ok(v) => match v["enabled"].as_bool() {
            Some(now) => {
                let _ = writeln!(out, "host tools are {} ([mcp] enabled = {now}, as the daemon reports it)", if now { "on" } else { "off" });
                i32::from(now != on)
            }
            None => {
                let _ = writeln!(err, "delphi mcp --enable: the daemon did not say the state; run `delphi mcp --check` or look at `[mcp] enabled` in {}", config.display());
                1
            }
        },
        Err(Failed::NoDaemon(why)) => {
            let _ = writeln!(err, "delphi mcp --enable: no daemon answered for this workspace ({why}). {}", cures(config));
            1
        }
        Err(Failed::Refused(why)) => {
            let _ = writeln!(err, "delphi mcp --enable: the daemon refused: {why}. {}", cures(config));
            1
        }
        Err(Failed::Unknown(why)) => {
            let _ = writeln!(err, "delphi mcp --enable: the request was sent but no answer came back ({why}). The change may have been made: look at `[mcp] enabled` in {} (or run `delphi mcp --check claude-code`) before you run this again.", config.display());
            1
        }
    }
}

/// The two steps of asking the daemon, so a test can stand in for it: getting a console token (nothing is sent that changes anything),
/// then `mcp.set`.
pub(crate) trait Daemon {
    fn attach(&mut self) -> Result<(), ClientError>;
    fn set(&mut self, on: bool) -> Result<Value, ClientError>;
}

/// Ask through `d`. A failure before `mcp.set` is sent changed nothing; after it is sent, a refusal from the daemon changed nothing, and
/// any other failure (the connection dropped before the answer) leaves the outcome unknown.
pub(crate) fn ask(d: &mut dyn Daemon, on: bool) -> Result<Value, Failed> {
    d.attach().map_err(|e| match e {
        ClientError::Rpc { code: k, .. } if k == code::TTY_REQUIRED => Failed::Refused("the daemon only gives a token to a process attached to a terminal: run this in a terminal".into()),
        ClientError::Rpc { message, .. } => Failed::Refused(message),
        other => Failed::NoDaemon(other.to_string()),
    })?;
    d.set(on).map_err(|e| match e {
        ClientError::Rpc { message, .. } => Failed::Refused(message),
        other => Failed::Unknown(other.to_string()),
    })
}

/// The workspace's running daemon on its console socket. Never starts one.
struct Running<'a> {
    home: &'a Path,
    ws_dir: &'a Path,
    client: Option<Client>,
}

impl Daemon for Running<'_> {
    fn attach(&mut self) -> Result<(), ClientError> {
        let l = delphi_core::spawn::layout(self.home, self.ws_dir)?;
        let mut c = Client::connect(&l.sock)?;
        let token = c.issue_token(Scope::Console)?;
        c.hello(&token)?;
        self.client = Some(c);
        Ok(())
    }

    fn set(&mut self, on: bool) -> Result<Value, ClientError> {
        self.client.as_mut().ok_or(ClientError::Closed)?.call("mcp.set", json!({"enabled": on}))
    }
}

fn ask_daemon(home: &Path, ws_dir: &Path, on: bool) -> Result<Value, Failed> {
    ask(&mut Running { home, ws_dir, client: None }, on)
}

/// `delphi mcp --enable on|off` for the resolved workspace.
pub fn run(home: &Path, ws_dir: &Path, word: Option<&str>) -> i32 {
    let config = ws_dir.join("config.toml");
    // Any host-agent marker refuses it (the seat markers and a host's own shell, `subscription_only::HOST_AGENT_MARKERS`), before a
    // socket is opened or a token asked for.
    let in_seat = !crate::subscription_only::markers_set(|k| std::env::var_os(k).is_some()).is_empty();
    switch_with(word, in_seat, &config, |on| ask_daemon(home, ws_dir, on), &mut std::io::stdout(), &mut std::io::stderr())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_with(word: Option<&str>, in_seat: bool, call: impl FnOnce(bool) -> Result<Value, Failed>) -> (i32, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = switch_with(word, in_seat, Path::new("/ws/config.toml"), call, &mut out, &mut err);
        (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
    }

    #[test]
    fn spec_146_ac_a6_1_a_value_other_than_on_or_off_is_refused_and_nothing_is_asked() {
        for bad in [None, Some("yes"), Some("ON"), Some("true"), Some("")] {
            let (code, out, err) = run_with(bad, false, |_| panic!("the daemon is not asked"));
            assert_eq!(code, 2, "{bad:?}");
            assert!(out.is_empty() && err.contains("`on` or `off`"), "{err}");
        }
    }

    #[test]
    fn spec_146_ac_a6_1_inside_an_agent_seat_it_is_refused_before_the_daemon_is_asked() {
        let (code, out, err) = run_with(Some("off"), true, |_| panic!("the daemon is not asked"));
        assert_eq!(code, 2);
        assert!(out.is_empty() && err.contains("refused") && err.contains("agent seat"), "{err}");
    }

    #[test]
    fn spec_146_ac_a6_1_the_state_printed_is_the_one_the_daemon_reports() {
        let (code, out, _) = run_with(Some("off"), false, |on| {
            assert!(!on);
            Ok(json!({"enabled": false}))
        });
        assert_eq!((code, out.trim()), (0, "host tools are off ([mcp] enabled = false, as the daemon reports it)"));
        let (code, out, _) = run_with(Some("on"), false, |on| {
            assert!(on);
            Ok(json!({"enabled": true}))
        });
        assert_eq!((code, out.contains("host tools are on")), (0, true));
        // The daemon's word wins: asked for on and told off, it says off and does not claim success.
        let (code, out, _) = run_with(Some("on"), false, |_| Ok(json!({"enabled": false})));
        assert_eq!((code, out.contains("host tools are off")), (1, true));
    }

    #[test]
    fn spec_146_ac_a6_1_without_a_daemon_or_on_a_refusal_it_names_the_cures() {
        for failed in [Failed::NoDaemon("connection refused".into()), Failed::Refused("not the console".into())] {
            let (code, out, err) = run_with(Some("off"), false, |_| Err(failed.clone()));
            assert_eq!(code, 1);
            assert!(out.is_empty(), "{out}");
            assert!(err.contains("Nothing was changed") && err.contains("delphi daemon start") && err.contains("[mcp] enabled") && err.contains("/ws/config.toml"), "{err}");
        }
    }

    /// A daemon that commits the switch and then drops the connection before answering.
    struct CommitsThenDrops<'a> {
        config: &'a Path,
    }

    impl Daemon for CommitsThenDrops<'_> {
        fn attach(&mut self) -> Result<(), ClientError> {
            Ok(())
        }
        fn set(&mut self, on: bool) -> Result<Value, ClientError> {
            std::fs::write(self.config, format!("[mcp]\nenabled = {on}\n")).unwrap();
            Err(ClientError::Io(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "the daemon closed the connection")))
        }
    }

    /// A daemon whose socket refuses the connection: nothing is sent.
    struct Unreachable;

    impl Daemon for Unreachable {
        fn attach(&mut self) -> Result<(), ClientError> {
            Err(ClientError::Io(std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "connection refused")))
        }
        fn set(&mut self, _: bool) -> Result<Value, ClientError> {
            panic!("nothing is sent after a failed attach")
        }
    }

    /// Review t_0009 P1 item 2: a connection lost after `mcp.set` was sent never says "Nothing was changed"; it says the change may
    /// have been made and where to look. A failure before the send still says nothing was changed.
    #[test]
    fn spec_146_ac_a6_1_a_lost_answer_after_the_send_is_not_called_unchanged() {
        let d = tempfile::tempdir().unwrap();
        let config = d.path().join("config.toml");
        std::fs::write(&config, "[mcp]\nenabled = true\n").unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = switch_with(Some("off"), false, &config, |on| ask(&mut CommitsThenDrops { config: &config }, on), &mut out, &mut err);
        let err = String::from_utf8(err).unwrap();
        assert_eq!(code, 1);
        assert!(std::fs::read_to_string(&config).unwrap().contains("enabled = false"), "the fake committed");
        assert!(!err.contains("Nothing was changed") && err.contains("may have been made") && err.contains("[mcp] enabled"), "{err}");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = switch_with(Some("off"), false, &config, |on| ask(&mut Unreachable, on), &mut out, &mut err);
        assert_eq!(code, 1);
        assert!(String::from_utf8(err).unwrap().contains("Nothing was changed"));
    }

    /// With no daemon listening, `config.toml` is byte for byte what it was, and no daemon was started.
    #[test]
    fn spec_146_ac_a6_1_with_no_daemon_config_toml_is_unchanged_byte_for_byte() {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/default");
        std::fs::create_dir_all(&ws).unwrap();
        let text = "# mine\n[mcp]\nenabled = true   # keep this comment\n[other]\nx = 1\n";
        std::fs::write(ws.join("config.toml"), text).unwrap();
        let before = delphi_core::spawn::launches_on_this_thread();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = switch_with(Some("off"), false, &ws.join("config.toml"), |on| ask_daemon(home.path(), &ws, on), &mut out, &mut err);
        assert_eq!(code, 1);
        assert_eq!(std::fs::read_to_string(ws.join("config.toml")).unwrap(), text, "nothing was written");
        assert_eq!(delphi_core::spawn::launches_on_this_thread(), before, "no daemon was started");
        let err = String::from_utf8(err).unwrap();
        assert!(err.contains("no daemon answered") && err.contains("Nothing was changed"), "{err}");
    }
}
