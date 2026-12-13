//! A setup that has only a subscription CLI, and no model that serves a single call (`specs/154` §4): research and topic pages keep
//! nothing on it. One detection and one gate, shared by `delphi setup`, `delphi doctor` (and `--fix`) and the first bare `delphi`.
//!
//! [`single_call_server`] asks the router, as the daemon will, for the scout (research) and for the writer (topic pages).
//! [`claude_only`] says when the one cure on offer is the bridge's `claude` token (§4.1). [`may_ask_operator`] is the only thing that
//! decides whether the bridge may be offered at all (§4.4): both standard input and standard output a terminal, no recognized
//! host-agent marker, no non-interactive flag. A terminal is not proof of a person, and an agent shell the marker list does not know
//! is not excluded; the bridge flow's own checks stay as a second line, and the operator still makes the token.

use crate::setup::{Env, Ui};
use delphi_adapter::config::{AccessPath, Config};
use std::path::Path;

/// §4.3, the doctor's first line when the bridge's `claude` token is the cure (at most 90 characters: the startup notice's cut).
pub const CLAUDE_FIRST_LINE: &str = "research and topic pages cannot run: only a Claude subscription is set up";
/// §4.3, the cure under [`CLAUDE_FIRST_LINE`].
pub const CLAUDE_CURE: &str = "Run delphi bridge setup claude (it asks for a token from claude setup-token), or add an API key with delphi setup.";
/// §4.3, the first line otherwise.
pub const OTHER_FIRST_LINE: &str = "research and topic pages cannot run: only subscription tools are set up";
/// The cure under [`OTHER_FIRST_LINE`] when copilot is the only subscription tool (OD-5).
pub const COPILOT_CURE: &str = "Run delphi bridge setup copilot (it runs a short test of three calls), or add an API key with delphi setup.";
/// The cure under [`OTHER_FIRST_LINE`] otherwise.
pub const OTHER_CURE: &str = "Add an API key with delphi setup.";
/// §4.2, said after a no, or when the gate does not allow asking.
pub const LATER: &str = "Later: delphi bridge setup claude";

/// The environment variables that say this process runs inside a host agent's shell (§4.4). The first three are the ones
/// `xenia_terminal::inside_an_agent_seat` recognizes (`DELPHI_SEAT` is `registry_lock::SEAT_MARKER`); `CLAUDECODE` is set by
/// Claude Code in the shells it runs (seen as `CLAUDECODE=1`). Adding one here changes nothing elsewhere.
pub const HOST_AGENT_MARKERS: [&str; 4] = ["DELPHI_BRIDGE_SOCKET", "DELPHI_BRIDGE_TOKEN", delphi_core::registry_lock::SEAT_MARKER, "CLAUDECODE"];

/// What makes the first bare `delphi` start non-interactive today (`main.rs`, `cmd_start`): the flag and its variable. `doctor --fix`
/// has none: without a terminal it refuses before anything runs. Today both stop the preflight before it reaches the gate.
#[cfg(test)]
pub const FIRST_START_FLAGS: [&str; 2] = ["--no-onboard", "DELPHI_NO_ONBOARD"];

/// What the gate reads from the process. The real one is [`AskFacts::of_process`]; tests build their own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AskFacts {
    pub stdin_terminal: bool,
    pub stdout_terminal: bool,
    /// The names of [`HOST_AGENT_MARKERS`] that are set.
    pub markers: Vec<&'static str>,
}

impl AskFacts {
    pub fn of_process() -> AskFacts {
        use std::io::IsTerminal;
        AskFacts {
            stdin_terminal: std::io::stdin().is_terminal(),
            stdout_terminal: std::io::stdout().is_terminal(),
            markers: markers_set(|k| std::env::var_os(k).is_some()),
        }
    }

    /// Both terminals, no marker: what an operator at a terminal gives.
    #[cfg(test)]
    pub fn at_a_terminal() -> AskFacts {
        AskFacts { stdin_terminal: true, stdout_terminal: true, markers: Vec::new() }
    }
}

/// The markers of [`HOST_AGENT_MARKERS`] a lookup says are set. `inside_an_agent_seat` is consulted too, so a marker it learns
/// later is never missed here.
pub fn markers_set(has: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = HOST_AGENT_MARKERS.iter().copied().filter(|k| has(k)).collect();
    if out.is_empty() && crate::xenia_terminal::seat_env(&has) {
        out.push(delphi_core::registry_lock::SEAT_MARKER);
    }
    out
}

/// Why the gate did not allow asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    StdinNotTerminal,
    StdoutNotTerminal,
    HostAgent(&'static str),
    NonInteractive(String),
}

/// §4.4: `Ok` only when standard input and standard output are terminals, no host-agent marker is set and none of `flags` (the
/// non-interactive flags the caller was given) is present. The one place that decides whether the bridge may be offered.
pub fn may_ask_operator(facts: &AskFacts, flags: &[&str]) -> Result<(), Why> {
    if !facts.stdin_terminal {
        return Err(Why::StdinNotTerminal);
    }
    if !facts.stdout_terminal {
        return Err(Why::StdoutNotTerminal);
    }
    if let Some(m) = facts.markers.first() {
        return Err(Why::HostAgent(m));
    }
    if let Some(f) = flags.first() {
        return Err(Why::NonInteractive(f.to_string()));
    }
    Ok(())
}

/// The harness that serves a single model call for `role` on this config, as routing answers (`specs/143` §2.1), or `None` when no
/// endpoint does. Asked of the router, so it says what the daemon will do.
pub fn single_call_server(cfg: &Config, role: &str) -> Option<String> {
    use delphi_engine::route::{resolve_route, Route, RouteRequest};
    let req = RouteRequest { role: role.into(), tier: "workhorse".into(), prefer_family: Some(cfg.primary_family().to_string()), turn_by_turn: true, single_call: true, ..Default::default() };
    match resolve_route(cfg, &[], 0, &req) {
        Route::Target { key, .. } | Route::Similar { key, .. } => Some(key.endpoint_id),
        _ => None,
    }
}

/// Every allowed endpoint is a harness (and there is at least one endpoint), and neither the scout nor the writer gets a single call.
pub fn subscription_only(cfg: &Config) -> bool {
    !cfg.endpoints.is_empty() && !cfg.endpoints.iter().any(|e| e.path != AccessPath::Harness && cfg.is_allowed(&e.id)) && single_call_server(cfg, "scout").is_none() && single_call_server(cfg, "writer").is_none()
}

fn allowed_harnesses(cfg: &Config) -> impl Iterator<Item = &str> {
    cfg.endpoints.iter().filter(|e| e.path == AccessPath::Harness && cfg.is_allowed(&e.id)).map(|e| e.harness.as_deref().unwrap_or("claude"))
}

/// §4.1: harness-only without single calls, an allowed harness names `claude`, and `claude` is not eligible for the bridge only
/// because no token is named for it.
pub fn claude_only(cfg: &Config) -> bool {
    subscription_only(cfg) && allowed_harnesses(cfg).any(|h| h == "claude") && delphi_engine::harness_single::eligibility(cfg, "claude", "claude").is_err_and(|why| why.starts_with("no token is named"))
}

/// OD-5: harness-only without single calls, and every allowed harness is `copilot`.
pub fn copilot_only(cfg: &Config) -> bool {
    subscription_only(cfg) && allowed_harnesses(cfg).all(|h| h == "copilot")
}

/// §4.1 on a workspace's `config.toml`; false when it cannot be read or parsed.
#[cfg(test)]
pub fn claude_only_at(ws_dir: &Path) -> bool {
    std::fs::read_to_string(ws_dir.join("config.toml")).ok().and_then(|t| Config::parse(&t).ok()).is_some_and(|c| claude_only(&c))
}

/// The bridge flow for `claude`, in this process, as `delphi bridge setup claude` runs it at a terminal: its notice, the hidden
/// token, the test call (through `env`), the keychain (through `env`) and the operator's ratification. Errors are said, not raised.
pub fn run_bridge_claude(ui: &mut dyn Ui, env: &dyn Env, home: &Path, ws_dir: &Path) -> crate::bridge_cmd::Outcome {
    let o = crate::bridge_cmd::Opts { home: home.to_path_buf(), ws_dir: ws_dir.to_path_buf(), credential: None, from_flags: false };
    let test = |t: &delphi_adapter::credential::Secret| env.bridge_test(home, ws_dir, t);
    let no_reference = |_: &str| None;
    match crate::bridge_cmd::run_for(&crate::bridge_cmd::CLAUDE, ui, env, &no_reference, Some(&test), &o) {
        Ok(out) => out,
        Err(e) => {
            ui.say(&format!("  The bridge was not set up: {e:#}"));
            crate::bridge_cmd::Outcome::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const HARNESS_MODELS: &str = "[models.claude]\nfast = \"haiku\"\nworkhorse = \"sonnet\"\nfrontier = \"opus\"\n";

    pub(crate) fn harness(id: &str, cli: &str) -> String {
        format!("[[endpoints]]\nid = \"{id}\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"{cli}\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n")
    }

    fn cfg(text: &str) -> Config {
        Config::parse(text).unwrap()
    }

    /// AC-S2d (detection half): with the token named, the router gives the bridged `claude` to the scout and to the writer; without
    /// it, neither. A non-harness endpoint, or a token named, means this is not a Claude-only setup.
    #[test]
    fn spec_154_ac_s2d_single_call_server_answers_for_the_scout_and_the_writer() {
        let bare = format!("{HARNESS_MODELS}{}[access]\nallowed_endpoints = [\"claude-sub\"]\n", harness("claude-sub", "claude"));
        let c = cfg(&bare);
        assert_eq!((single_call_server(&c, "scout"), single_call_server(&c, "writer")), (None, None));
        assert!(subscription_only(&c) && claude_only(&c) && !copilot_only(&c));
        let bridged = cfg(&format!("{bare}[bridge.claude]\ncredential = \"keychain:bridge-claude\"\n"));
        assert_eq!(single_call_server(&bridged, "scout").as_deref(), Some("claude-sub"));
        assert_eq!(single_call_server(&bridged, "writer").as_deref(), Some("claude-sub"));
        assert!(!subscription_only(&bridged) && !claude_only(&bridged));
        // Switched off with a token named: still harness-only without single calls, but the token is not what is missing.
        let off = cfg(&format!("{bare}[bridge.claude]\ncredential = \"keychain:bridge-claude\"\n[routing]\nsingle_call_harness = \"off\"\n"));
        assert!(subscription_only(&off) && !claude_only(&off));
        let copilot = cfg(&format!("{HARNESS_MODELS}{}[access]\nallowed_endpoints = [\"cp\"]\n", harness("cp", "copilot")));
        assert!(subscription_only(&copilot) && copilot_only(&copilot) && !claude_only(&copilot));
        assert!(!subscription_only(&cfg("")), "no endpoints is reported elsewhere");
    }

    /// AC-S2c (the gate itself): each terminal direction, each marker and each flag refuses; both terminals with none of them asks.
    #[test]
    fn spec_154_ac_s2c_the_gate_needs_both_terminals_no_marker_and_no_flag() {
        let ok = AskFacts::at_a_terminal();
        assert_eq!(may_ask_operator(&ok, &[]), Ok(()));
        assert_eq!(may_ask_operator(&AskFacts { stdout_terminal: false, ..ok.clone() }, &[]), Err(Why::StdoutNotTerminal));
        assert_eq!(may_ask_operator(&AskFacts { stdin_terminal: false, ..ok.clone() }, &[]), Err(Why::StdinNotTerminal));
        for m in HOST_AGENT_MARKERS {
            let facts = AskFacts { markers: markers_set(|k| k == m), ..ok.clone() };
            assert_eq!(may_ask_operator(&facts, &[]), Err(Why::HostAgent(m)), "{m}");
        }
        assert!(HOST_AGENT_MARKERS.contains(&"DELPHI_SEAT") && HOST_AGENT_MARKERS.contains(&"CLAUDECODE"));
        // Every marker `inside_an_agent_seat` knows is on the list.
        for k in ["DELPHI_BRIDGE_SOCKET", "DELPHI_BRIDGE_TOKEN", delphi_core::registry_lock::SEAT_MARKER] {
            assert!(crate::xenia_terminal::seat_env(|x| x == k) && HOST_AGENT_MARKERS.contains(&k), "{k}");
        }
        for f in FIRST_START_FLAGS {
            assert_eq!(may_ask_operator(&ok, &[f]), Err(Why::NonInteractive(f.to_string())), "{f}");
        }
    }

    /// AC-all: no string this slice shows the operator names a spec, a seat, a family, a carrier or an attestation.
    #[test]
    fn spec_154_ac_all_the_new_strings_use_plain_words() {
        for s in [CLAUDE_FIRST_LINE, CLAUDE_CURE, OTHER_FIRST_LINE, COPILOT_CURE, OTHER_CURE, LATER, crate::start::BRIDGE_QUESTION] {
            let l = s.to_lowercase();
            for banned in ["spec", "seat", "family", "carrier", "attestation", "sigstore"] {
                assert!(!l.contains(banned), "{banned} in {s}");
            }
        }
        assert!(CLAUDE_FIRST_LINE.chars().count() <= 90 && OTHER_FIRST_LINE.chars().count() <= 90);
    }
}
