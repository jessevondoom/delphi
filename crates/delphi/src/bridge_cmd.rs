//! `delphi bridge setup claude|copilot|codex` (`specs/143` §2.9, slices G and C): give the single-turn bridge its token for a CLI.
//!
//! At a terminal it says first what the bridge spends (the operator's own subscription quota, shared with their own use) and that
//! heavy or unattended use belongs on an API key (§3, §2.5). It then asks the operator to make the CLI's script token themselves
//! (`claude setup-token`; for `copilot` a fine-grained personal access token with the Copilot Requests permission), takes it with
//! hidden input, and tests it through the bridge's own launch (`harness_single`: a home built empty for the call, tools off, the
//! token in the child's environment only). For `claude` the test is one call; for `copilot` it is **the probe** of its one-prompt
//! mode (`harness_single::probe`, AC-10: the fixed prompt, the canary by two paths, the served model), and only a probe that passed
//! makes it eligible: its fingerprint is written to `[bridge.copilot] probed`. Only a token that passed is stored: in the keychain,
//! under service `delphi` and the CLI's account (`bridge-claude`, `bridge-copilot`), so that its `keychain:` reference names it.
//! The reference, never the token, is written to `[bridge.<cli>] credential`, and the change is shown for the operator to ratify.
//!
//! `setup codex` asks for nothing and stores nothing: `codex` has no equivalent for two items of the recipe, so it is not eligible
//! by design. It writes the probe's report (which names the items) for the doctor, and exits 1.
//!
//! Without a terminal it asks nothing and stores nothing: it takes `--credential` with a reference (`keychain:name`, `env:NAME`,
//! `command:[…]`), runs the test with the token that reference names, writes the reference, and does not ratify. Inside an agent seat
//! it is refused whatever the flags.
//!
//! Delphi never reads the operator's own CLI login, never copies a credential file and never runs the test in the operator's own
//! configuration home (§2.9 item 2): the test is the bridge's launch, nothing else.
//!
//! Everything that touches the world goes through [`Ui`], [`Env`] and a [`Tester`], so the flow is tested with scripted answers, a
//! fake keychain and a fake call.

use crate::setup::{Env, Ui};
use anyhow::{anyhow, bail, Result};
use delphi_adapter::credential::{CredentialRef, Secret};
use std::path::{Path, PathBuf};
use toml_edit::{value, DocumentMut, Item, Table};

/// The keychain account the `claude` token is kept under (service `delphi`).
pub const ENTRY: &str = "bridge-claude";
/// The reference written to `[bridge.claude] credential`.
pub const REFERENCE: &str = "keychain:bridge-claude";
/// The model the test call asks for: the cheapest alias the CLI knows.
pub const TEST_MODEL: &str = "haiku";
/// The test call's prompt: public words, the same on every install.
pub const TEST_PROMPT: &str = "Reply with the single word: ready";

const USAGE: &str = "usage: delphi bridge setup claude|copilot [--credential <keychain:name|env:NAME|command:[...]>] [--model <id>] [--no-test] [--home <dir>] [--workspace <name>]\n       delphi bridge setup codex [--home <dir>] [--workspace <name>]";

/// §3: said before a token is asked for, and in the documentation wherever the bridge is described.
pub const QUOTA_NOTICE: &str = "The bridge lets Delphi's background jobs (topic pages, their validator, summaries, the scout's own calls) use your Claude subscription through your own `claude` CLI, one prompt and one answer with its tools off. Every bridged call spends your own subscription quota, the same quota your own use of Claude draws on. It is for you alone, on this machine. For heavy or unattended use, add an API-key endpoint instead (an [[endpoints]] entry with path = \"api\"): the vendor asks that products use API keys, and an API key does not share your plan's limits. You can keep every bridged job manual with [bridge.jobs].";

/// The same notice for `copilot` (§3).
pub const COPILOT_QUOTA_NOTICE: &str = "The bridge lets Delphi's background jobs (topic pages, their validator, summaries, the scout's own calls) use your GitHub Copilot plan through your own `copilot` CLI, one prompt and one answer with every tool off. Every bridged call spends your own plan's requests, the same requests your own use of Copilot draws on. It is for you alone, on this machine. For heavy or unattended use, add an API-key endpoint instead (an [[endpoints]] entry with path = \"api\"), which does not share your plan's limits. You can keep every bridged job manual with [bridge.jobs].";

/// The closing line of a run without a terminal (`specs/154` §4.2, erratum E1): `[bridge]` is pinned, so the reference it wrote is
/// served only once the operator ratifies it, and a reference ratified before keeps serving until then.
pub const FROM_FLAGS_CLOSING: &str = "The bridge serves this reference only after you ratify it: run /ratify in the console. Until then the bridge keeps the settings you ratified before, if any.";

/// One CLI the command can set up.
pub struct Target {
    pub cli: &'static str,
    /// The keychain account (service `delphi`).
    pub entry: &'static str,
    pub reference: &'static str,
    pub notice: &'static str,
    /// How the operator makes the token themselves.
    pub make_token: &'static str,
    /// Why a pasted value is not this CLI's token, or `None` when it may be.
    pub not_a_token: fn(&str) -> Option<&'static str>,
}

fn not_a_claude_token(t: &str) -> Option<&'static str> {
    (t.len() < 20 || t.chars().any(char::is_whitespace)).then_some("That does not look like a token")
}

/// `copilot` takes a fine-grained personal access token (`github_pat_`), an OAuth token (`gho_`) or a user-to-server token (`ghu_`);
/// a classic personal access token (`ghp_`) is not supported (GitHub's documentation for the CLI).
fn not_a_copilot_token(t: &str) -> Option<&'static str> {
    if t.starts_with("ghp_") {
        return Some("A classic personal access token (ghp_) is not supported by copilot; make a fine-grained one");
    }
    let shaped = ["github_pat_", "gho_", "ghu_"].iter().any(|p| t.starts_with(p)) && t.len() >= 20 && !t.chars().any(char::is_whitespace);
    (!shaped).then_some("That does not look like a GitHub token (github_pat_…)")
}

pub const CLAUDE: Target = Target { cli: "claude", entry: ENTRY, reference: REFERENCE, notice: QUOTA_NOTICE, make_token: "In another terminal, run `claude setup-token` yourself and sign in. It prints a long-lived token for your subscription. Delphi does not run it for you and never reads your own `claude` login.", not_a_token: not_a_claude_token };

pub const COPILOT: Target = Target { cli: "copilot", entry: "bridge-copilot", reference: "keychain:bridge-copilot", notice: COPILOT_QUOTA_NOTICE, make_token: "In your browser, make a fine-grained personal access token yourself (github.com, Settings, Developer settings, Personal access tokens, Fine-grained tokens), owned by your own account, with the account permission \"Copilot Requests\" and nothing else. Delphi does not make it for you and never reads your own `copilot` or `gh` login.", not_a_token: not_a_copilot_token };

/// What a test that passed found.
#[derive(Debug, Clone, PartialEq)]
pub struct Passed {
    /// One line for the screen, in counts and fixed words.
    pub summary: String,
    /// The fingerprint to write to `[bridge.copilot] probed`: a probe passed for that program.
    pub probed: Option<String>,
}

/// The test with `token`: what passed, or why it failed.
pub type Tester<'a> = &'a dyn Fn(&Secret) -> Result<Passed, String>;

pub struct Opts {
    pub home: PathBuf,
    pub ws_dir: PathBuf,
    /// A reference to where the token is kept (`--credential`); never the token itself.
    pub credential: Option<String>,
    /// No terminal: nothing is asked, nothing is stored, nothing is ratified.
    pub from_flags: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    /// The reference written to `[bridge.<cli>] credential`; `None` when nothing was written.
    pub reference: Option<String>,
    /// `None`: not run (`--no-test`).
    pub test_ok: Option<bool>,
    pub stored: bool,
    pub ratified: bool,
    /// The fingerprint written to `[bridge.copilot] probed`.
    pub probed: Option<String>,
}

/// Write `credential = <reference>` under `[bridge.<cli>]`, keeping the rest of the file as it is. For `copilot`, `probed` is the
/// fingerprint a passing probe gave, or removed when no probe passed in this run.
fn write_reference(doc: &mut DocumentMut, cli: &str, reference: &str, probed: Option<&str>) {
    let bridge = doc.entry("bridge").or_insert_with(|| {
        let mut t = Table::new();
        t.set_implicit(true);
        Item::Table(t)
    });
    let Some(bridge) = bridge.as_table_mut() else { return };
    let block = bridge.entry(cli).or_insert_with(|| Item::Table(Table::new()));
    if let Some(t) = block.as_table_mut() {
        t["credential"] = value(reference);
        if cli == "copilot" {
            match probed {
                Some(f) => t["probed"] = value(f),
                None => {
                    t.remove("probed");
                }
            }
        }
    }
}

/// Show the configuration change and ratify it on the operator's yes. Without a terminal nothing is ratified.
fn ratify(ui: &mut dyn Ui, home: &Path, ws_dir: &Path, ask: bool) -> bool {
    use delphi_engine::ratify;
    let pending: Vec<_> = ratify::list(home, ws_dir).into_iter().filter(|p| p.logical.starts_with("config.toml")).collect();
    let mut all = true;
    for p in pending {
        ui.say(&format!("\nconfig.toml changed. This is what you are about to trust ({}):\n{}", p.summary, p.diff));
        if !ask {
            ui.say("  Not ratified: that is yours to do. Review it and run `/ratify` in the console, or run this command again at a terminal.");
            all = false;
        } else if ui.yes_no("Ratify this (the bridge may then serve single model calls with this token)?", true) {
            match p.live_blake3.as_deref().map(|h| ratify::apply(home, ws_dir, &p.id, h)) {
                Some(Ok(_)) => ui.say("  Ratified."),
                other => {
                    ui.say(&format!("  Could not ratify: {:?}", other.map(|r| r.map(|_| ()))));
                    all = false;
                }
            }
        } else {
            ui.say("  Not ratified; it stays a pending proposal (`/ratify` in the console).");
            all = false;
        }
    }
    all
}

#[cfg(test)]
/// The flow for `claude`. `resolve` reads the token a reference names (for `--credential`); `test` is `None` with `--no-test`.
pub fn run(ui: &mut dyn Ui, env: &dyn Env, resolve: &dyn Fn(&str) -> Option<Secret>, test: Option<Tester>, o: &Opts) -> Result<Outcome> {
    run_for(&CLAUDE, ui, env, resolve, test, o)
}

/// The flow for `t`'s CLI.
pub fn run_for(t: &Target, ui: &mut dyn Ui, env: &dyn Env, resolve: &dyn Fn(&str) -> Option<Secret>, test: Option<Tester>, o: &Opts) -> Result<Outcome> {
    ui.say(&format!("Delphi bridge setup: {}\n", t.cli));
    ui.say(t.notice);
    let cfg_path = o.ws_dir.join("config.toml");
    let text = std::fs::read_to_string(&cfg_path).map_err(|e| anyhow!("{}: {}", cfg_path.display(), e))?;
    let mut doc: DocumentMut = text.parse().map_err(|e| anyhow!("config.toml is not valid TOML: {}", e))?;

    // 1. The token: a reference from a flag, or typed here, hidden.
    let mut out = Outcome::default();
    let (reference, token, typed) = if let Some(c) = &o.credential {
        match CredentialRef::parse(c) {
            Ok(CredentialRef::Env(_)) | Ok(CredentialRef::Keychain(_)) | Ok(CredentialRef::Command(_)) => {}
            Ok(_) => bail!("--credential takes a reference to where the token is kept: keychain:name, env:NAME or command:[...]"),
            // The value is not repeated: what was passed may be the token itself.
            Err(_) => bail!("--credential takes a reference such as {}, never the token itself", t.reference),
        }
        (c.clone(), resolve(c), false)
    } else if o.from_flags {
        bail!("without a terminal, pass --credential with a reference to where the token is kept (never the token itself)\n{USAGE}");
    } else {
        ui.say(&format!("\n{}", t.make_token));
        let typed = ui.secret("Paste the token here (it is not shown)");
        let typed = typed.trim();
        if let Some(why) = (t.not_a_token)(typed) {
            ui.say(&format!("  {why}; nothing was saved."));
            return Ok(out);
        }
        (t.reference.to_string(), Some(Secret::new(typed.to_string(), None)), true)
    };

    // 2. The test through the bridge's own launch (for copilot, the probe). A token typed here is tested before it is stored.
    if let Some(test) = test {
        let Some(token) = token.as_ref() else {
            ui.say(&format!("  ✗ test: `{reference}` names no token that can be read; nothing was written."));
            out.test_ok = Some(false);
            return Ok(out);
        };
        ui.say(if t.cli == "copilot" { "\nThe probe: three calls through the bridge (a few of your plan's requests)…" } else { "\nOne test call (a few thousand tokens of your quota)…" });
        match test(token) {
            Ok(passed) => {
                ui.say(&format!("  ✓ {}", passed.summary));
                out.test_ok = Some(true);
                out.probed = passed.probed;
            }
            Err(why) => {
                ui.say(&format!("  ✗ {why}"));
                ui.say("  The token was not stored and config.toml was not changed.");
                out.test_ok = Some(false);
                return Ok(out);
            }
        }
    } else if t.cli == "copilot" {
        ui.say("\nNo probe (--no-test): copilot stays ineligible for single calls until its probe passes; run this command again without --no-test.");
    }

    // 3. The token in the keychain, never in a file.
    if typed {
        let secret = token.as_ref().expect("typed");
        env.secret_set(t.entry, secret.expose()).map_err(|e| anyhow!("could not store the token in your keychain: {}", e))?;
        out.stored = true;
        ui.say(&format!("  The token is stored in your keychain (service delphi, account {}), not in config.toml.", t.entry));
    }

    // 4. The reference in config.toml, checked by the daemon's own parser before it is saved.
    // Written under the registry locks into a fresh read of the file: only `[bridge.<cli>]` comes from the copy read before the
    // questions, so a relink or another writer in the meantime keeps its change (`specs/058` §23.2 R6, red-team P2-1).
    write_reference(&mut doc, t.cli, &reference, out.probed.as_deref());
    delphi_adapter::config::Config::parse(&doc.to_string()).map_err(|e| anyhow!("the change would not parse: {}", e.join("; ")))?;
    crate::home::merge_config(&o.ws_dir, &doc, &[("bridge", Some(t.cli))], |text| {
        delphi_adapter::config::Config::parse(text).map(|_| ()).map_err(|e| format!("the change would not parse: {}", e.join("; ")))
    })?;
    ui.say(&format!("  [bridge.{}] credential = \"{reference}\"", t.cli));
    if let Some(f) = &out.probed {
        ui.say(&format!("  [bridge.copilot] probed = \"{f}\" (the program whose probe passed)"));
    }
    out.reference = Some(reference);

    // 5. The change, for the operator to ratify.
    // Nothing pending reads as ratified at a terminal; from flags nothing is ratified, whatever is pending.
    out.ratified = ratify(ui, &o.home, &o.ws_dir, !o.from_flags) && !o.from_flags;
    let test = match out.test_ok {
        Some(true) => "worked",
        Some(false) => "failed",
        None => "not run",
    };
    ui.say(&format!("\nDone. {}: {test}. {}", if t.cli == "copilot" { "Probe" } else { "Test call" }, if out.ratified { "Ratified." } else { "Not ratified yet." }));
    if o.from_flags {
        ui.say(FROM_FLAGS_CLOSING);
    }
    Ok(out)
}

/// The test call the command makes for `claude`: the bridge's own launch (`harness_single`), one prompt, tools off, the token in the
/// child's environment only, the call's home and working directory removed afterwards. Only the length of the answer is printed.
pub(crate) fn bridge_test(home: &Path, ws_dir: &Path, token: &Secret) -> Result<Passed, String> {
    use delphi_engine::harness_single as bridge;
    let call = bridge::CallHome::make(&bridge::roots(home), &[ws_dir.to_path_buf()])?;
    let launch = bridge::launch("claude", TEST_MODEL, TEST_PROMPT.into(), &call, Some(token.clone()));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    let a = rt.block_on(bridge::run(&launch, std::time::Duration::from_secs(90))).map_err(|e| format!("test call: {e}"))?;
    Ok(Passed { summary: format!("test call: claude answered ({} characters)", a.text.chars().count()), probed: None })
}

/// The probe the command runs for `cli` (`harness_single::probe`, AC-10), its report kept for the doctor. `Ok` only when every check
/// passed, with the fingerprint of the program probed.
fn bridge_probe(cli: delphi_engine::harness::Cli, program: &str, model: &str, home: &Path, ws_dir: &Path, token: &Secret) -> Result<Passed, String> {
    use delphi_engine::harness_single as bridge;
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    // Amendment C1: the probe uses copilot's package cache, as the bridge's calls do; its first call may take up to 240 s to fill it.
    let cache = bridge::copilot_cache_dir(home);
    let r = rt.block_on(bridge::probe(cli, program, model, token, &bridge::roots(home), &[ws_dir.to_path_buf()], Some(&cache), std::time::Duration::from_secs(120)));
    let _ = r.save(home);
    let lines: Vec<String> = r
        .checks
        .iter()
        .map(|c| match &c.cli_error {
            // The CLI's own error line, redacted, under the check it failed.
            Some(said) => format!("✗ {}: {}\n        the CLI said: {said}", c.name, c.detail),
            None => format!("{} {}: {}", if c.passed { "✓" } else { "✗" }, c.name, c.detail),
        })
        .collect();
    match (r.passed, r.fingerprint.clone()) {
        (true, Some(f)) => Ok(Passed { summary: format!("probe passed for model `{model}` (served: {})\n    {}", r.served.as_deref().unwrap_or("?"), lines.join("\n    ")), probed: Some(f) }),
        _ => Err(format!("probe failed; {} stays ineligible for single calls\n    {}", cli.program(), lines.join("\n    "))),
    }
}

/// The model the copilot probe asks for: `--model`, else the first model of an allowed `copilot` harness endpoint.
fn copilot_probe_model(ws_dir: &Path, flag: Option<String>) -> Option<String> {
    use delphi_adapter::config::{AccessPath, Config};
    flag.or_else(|| {
        let cfg = Config::parse(&std::fs::read_to_string(ws_dir.join("config.toml")).ok()?).ok()?;
        cfg.pool_entries().into_iter().find(|k| cfg.endpoint(&k.endpoint_id).is_some_and(|e| e.path == AccessPath::Harness && e.harness.as_deref() == Some("copilot") && cfg.is_allowed(&e.id))).map(|k| k.model_id)
    })
}

/// `delphi bridge setup codex`: nothing is asked, stored or written to config.toml. The probe's report, which names each item of the
/// recipe `codex` has no equivalent for, is kept for the doctor. Exit 1.
fn setup_codex(home: &Path) -> i32 {
    use delphi_engine::harness::Cli;
    use delphi_engine::harness_single as bridge;
    println!("Delphi bridge setup: codex\n");
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return 1 };
    let r = rt.block_on(bridge::probe(Cli::Codex, "codex", "", &Secret::new(String::new(), None), &bridge::roots(home), &[], None, std::time::Duration::from_secs(1)));
    let _ = r.save(home);
    println!("codex is not eligible for single calls through the bridge, by design: the launch cannot be built with its tools off by construction.");
    for c in &r.checks {
        println!("  ✗ {}: {}", c.name, c.detail);
    }
    println!("\nNothing was asked for, stored or written. Single calls can go to an API-key endpoint (path = \"api\"), or through claude or copilot (`delphi bridge setup claude|copilot`).");
    1
}

/// `delphi bridge …` from the command line. Exit codes: 0 set up · 1 the test or probe failed, nothing was saved, or the CLI is not
/// eligible (codex) · 2 usage or refusal.
pub fn cli(home: &Path, ws_dir: &Path, args: &[String]) -> i32 {
    use std::io::IsTerminal;
    let which = args.get(1).map(String::as_str);
    if args.first().map(String::as_str) != Some("setup") || !matches!(which, Some("claude" | "copilot" | "codex")) {
        eprintln!("delphi bridge: `setup claude`, `setup copilot` and `setup codex` exist\n{USAGE}");
        return 2;
    }
    if crate::xenia_terminal::inside_an_agent_seat() {
        eprintln!("delphi bridge setup: refused inside an agent seat; giving the bridge a subscription token is the operator's act, at a terminal");
        return 2;
    }
    let known = ["--credential", "--home", "--workspace", "--model"];
    let mut skip = false;
    for a in args.iter().skip(2) {
        if skip {
            skip = false;
        } else if known.contains(&a.as_str()) {
            skip = true;
        } else if a != "--no-test" {
            eprintln!("delphi bridge setup: unknown argument `{a}`\n{USAGE}");
            return 2;
        }
    }
    if which == Some("codex") {
        return setup_codex(home);
    }
    let target = if which == Some("copilot") { &COPILOT } else { &CLAUDE };
    let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let o = Opts { home: home.to_path_buf(), ws_dir: ws_dir.to_path_buf(), credential: crate::flag(args, "--credential"), from_flags: !tty };
    if !tty && o.credential.is_none() {
        eprintln!("delphi bridge setup: needs a terminal (it takes the token with hidden input). Without one, pass --credential with a reference to where the token is kept.\n{USAGE}");
        return 2;
    }
    let no_test = args.iter().any(|a| a == "--no-test");
    let model = if target.cli == "copilot" { copilot_probe_model(ws_dir, crate::flag(args, "--model")) } else { None };
    if target.cli == "copilot" && model.is_none() && !no_test {
        eprintln!("delphi bridge setup copilot: the probe needs a model: pass --model <id> (copilot never uses `auto`), or allow a copilot harness endpoint first\n{USAGE}");
        return 2;
    }
    let resolve = |c: &str| -> Option<Secret> {
        use delphi_adapter::credential::{Resolved, Resolver};
        match Resolver::system(std::sync::Arc::new(|_| {})).resolve(&CredentialRef::parse(c).ok()?) {
            Ok(Resolved::Token(t)) => Some(t),
            _ => None,
        }
    };
    let claude_test = |t: &Secret| bridge_test(home, ws_dir, t);
    let model = model.unwrap_or_default();
    let copilot_probe = |t: &Secret| bridge_probe(delphi_engine::harness::Cli::Copilot, "copilot", &model, home, ws_dir, t);
    let test: Option<Tester> = match (no_test, target.cli) {
        (true, _) => None,
        (false, "copilot") => Some(&copilot_probe),
        _ => Some(&claude_test),
    };
    match run_for(target, &mut crate::setup::TerminalUi { auto: !tty }, &crate::setup::RealEnv, &resolve, test, &o) {
        Ok(out) if out.reference.is_some() && out.test_ok != Some(false) => 0,
        Ok(_) => 1,
        Err(e) => {
            eprintln!("delphi bridge setup: {:#}", e);
            2
        }
    }
}

// ── passing a limit: the typed confirmation (`specs/143` §2.8 item 3, slice F) ─────────────────────────────────────────────────

/// The words the confirmation picks from: short, plain, unlike one another.
const WORDS: [&str; 16] = ["amber", "basil", "cedar", "delta", "ember", "fjord", "garnet", "harbor", "indigo", "juniper", "kestrel", "lantern", "meadow", "nutmeg", "orchid", "pebble"];

/// A word of [`WORDS`] chosen from the system's randomness; `None` when there is none to read.
pub fn random_word() -> Option<&'static str> {
    use std::io::Read;
    let mut b = [0u8; 1];
    std::fs::File::open("/dev/urandom").ok()?.read_exact(&mut b).ok()?;
    Some(WORDS[(b[0] as usize) % WORDS.len()])
}

/// One line of what a credential has spent today against the daily cap, from a preflight's `usage`.
pub fn usage_line(u: &serde_json::Value) -> String {
    format!("Today through the bridge: {} of {} calls, {} of {} tokens.", u["calls_today"], u["daily_calls"], u["tokens_today"], u["daily_tokens"])
}

/// The confirmation, pure: it passes only when stdin and stdout are a terminal (`terminal`), nothing in the process says an agent
/// seat started it (`refusal`), and `word` is typed back exactly through `ask` (which reads the controlling terminal). No flag, no
/// environment variable and no piped input stands in for it. `what` says what will be spent.
pub fn confirm(what: &str, word: &str, terminal: bool, refusal: Option<String>, ask: &mut dyn FnMut(&str) -> Option<String>) -> Result<(), String> {
    if !terminal {
        return Err("passing a limit needs the confirmation typed at a terminal, and this command's input or output is not one; it stays within the limits".into());
    }
    if let Some(why) = refusal {
        return Err(format!("passing a limit is the operator's act: {why}"));
    }
    match ask(&format!("{what}\nTo pass the limit, type the word `{word}`: ")) {
        Some(typed) if typed.trim() == word => Ok(()),
        Some(_) => Err("the word typed was not the one asked for; nothing was run".into()),
        None => Err("no answer was typed; nothing was run".into()),
    }
}

/// [`confirm`] at the operator's real terminal: stdin and stdout must be one, the process must not be inside an agent seat (its
/// variables or its ancestry), and the word is read from `/dev/tty`.
pub fn confirm_at_terminal(what: &str) -> Result<(), String> {
    use std::io::IsTerminal;
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let refusal = if crate::xenia_terminal::inside_an_agent_seat() { Some("this process runs inside an agent seat".to_string()) } else { crate::run_granted::seat_refusal() };
    let word = random_word().ok_or("no randomness to choose the confirmation word with")?;
    confirm(what, word, terminal, refusal, &mut |prompt| crate::run_granted::tty_ask(prompt))
}

// ── a job the operator starts (`specs/143` §2.8 items 1 and 3) ─────────────────────────────────────────────────────────────────

/// Run `f` on a client of the workspace's daemon, starting one for the call when none runs (and stopping it afterwards). Exit 4
/// when it cannot be reached.
pub fn with_daemon(home: &Path, ws_dir: &Path, name: &str, f: impl FnOnce(&mut delphi_core::client::Client) -> i32) -> i32 {
    use delphi_core::spawn::{connect_or_spawn, SpawnOptions};
    let Some(exe) = crate::chat::daemon_exe() else {
        eprintln!("delphi {name}: cannot locate this program to start the daemon");
        return 4;
    };
    let mut attached = match connect_or_spawn(&SpawnOptions { home, workspace: ws_dir, daemon_exe: &exe, extra_args: vec![], prefix_args: vec!["__core".into()], own_version: Some(env!("CARGO_PKG_VERSION")) }) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("delphi {name}: {e}");
            return 4;
        }
    };
    let code = f(&mut attached.client);
    if attached.spawned {
        let _ = attached.client.call("daemon.shutdown", serde_json::json!({}));
    }
    code
}

/// Before a job the operator starts runs: the daemon's preflight for `job`. `Ok(confirmed)` to go on, `confirmed` when a limit was
/// passed by the typed confirmation; `Err(exit code)` when it must not run, with why already printed: `off` (2), the ceiling (3), a
/// limit not confirmed (3).
pub fn preflight(client: &mut delphi_core::client::Client, job: &str, name: &str) -> Result<bool, i32> {
    let pre = client.call("bridge.preflight", serde_json::json!({"job": job})).unwrap_or_else(|_| serde_json::json!({"admission": "admit"}));
    match pre["admission"].as_str().unwrap_or("admit") {
        "off" => {
            eprintln!("delphi {name}: [bridge.jobs] {job} = \"off\": it does not run through the bridge. Set it to \"manual\" or \"auto\" in config.toml to allow it");
            Err(2)
        }
        "ceiling" => {
            eprintln!("delphi {name}: {}; nothing passes it. {}", delphi_engine::service::CEILING, usage_line(&pre["usage"]));
            Err(3)
        }
        "confirm" => {
            let what = format!("{}.\n{} Passing it spends more of your subscription's quota.", delphi_engine::service::LIMIT, usage_line(&pre["usage"]));
            match confirm_at_terminal(&what) {
                Ok(()) => Ok(true),
                Err(why) => {
                    eprintln!("delphi {name}: {why}");
                    Err(3)
                }
            }
        }
        _ => Ok(false),
    }
}

/// After a confirmed run: how far the daily cap was passed.
pub fn say_passed(client: &mut delphi_core::client::Client, job: &str, confirmed: bool) {
    if confirmed {
        if let Ok(p) = client.call("bridge.preflight", serde_json::json!({"job": job})) {
            eprintln!("Passed the limit by the confirmation. {}", usage_line(&p["usage"]));
        }
    }
}

/// `delphi memory consolidate`: one consolidation pass now (`specs/116` §6), as a job the operator started. Exit codes: 0 ran · 1
/// refused by its own switch or failed · 2 off through the bridge · 3 a limit · 4 the daemon could not start.
pub fn memory_cli(home: &Path, ws_dir: &Path, args: &[String]) -> i32 {
    if args.first().map(String::as_str) != Some("consolidate") {
        eprintln!("usage: delphi memory consolidate [--home <dir>] [--workspace <name>]");
        return 2;
    }
    with_daemon(home, ws_dir, "memory consolidate", |client| {
        let confirmed = match preflight(client, "consolidation", "memory consolidate") {
            Ok(c) => c,
            Err(code) => return code,
        };
        match client.call("memory.consolidate", serde_json::json!({"confirmed": confirmed})) {
            Ok(v) => {
                println!("consolidated: {} merged, {} proposed for review, {} tokens", v["merged"], v["proposed"], v["tokens"]);
                say_passed(client, "consolidation", confirmed);
                0
            }
            Err(e) => {
                eprintln!("delphi memory consolidate: {e}");
                1
            }
        }
    })
}

/// `delphi kb validate --pending [--limit <n>]`: check waiting library claims now (`specs/040`), as a job the operator started.
/// Exit codes: 0 checked, or nothing waits · 1 refused or failed · 2 off through the bridge or usage · 3 a limit · 4 no daemon.
pub fn validate_cli(home: &Path, ws_dir: &Path, args: &[String]) -> i32 {
    if !args.iter().any(|a| a == "--pending") {
        eprintln!("usage: delphi kb validate --pending [--limit <n>] [--home <dir>] [--workspace <name>]");
        return 2;
    }
    let limit = match crate::flag(args, "--limit").map(|l| l.parse::<u64>()) {
        None => 20,
        Some(Ok(n)) if n >= 1 => n,
        Some(_) => {
            eprintln!("delphi kb validate: --limit takes a whole number of 1 or more");
            return 2;
        }
    };
    with_daemon(home, ws_dir, "kb validate", |client| {
        let confirmed = match preflight(client, "validation", "kb validate") {
            Ok(c) => c,
            Err(code) => return code,
        };
        match client.call("validation.pending", serde_json::json!({"confirmed": confirmed, "limit": limit})) {
            Ok(v) => {
                println!("{} claim(s) checked", v["checked"]);
                say_passed(client, "validation", confirmed);
                match v["stopped"].as_str() {
                    Some(why) if v["checked"] == 0 && why.starts_with("idle") => {
                        println!("{why}");
                        0
                    }
                    Some(why) => {
                        eprintln!("stopped: {why}");
                        if why.starts_with(delphi_engine::service::LIMIT) || why.starts_with(delphi_engine::service::CEILING) { 3 } else { 0 }
                    }
                    None => 0,
                }
            }
            Err(e) => {
                eprintln!("delphi kb validate: {e}");
                if e.to_string().contains("[bridge.jobs]") { 2 } else { 1 }
            }
        }
    })
}

/// The daemon as the source of the golden set's synthetic questions (`kb.eval.synthetic`, `specs/140` slice C).
struct DaemonQuestions<'a>(&'a mut delphi_core::client::Client);

impl delphi_engine::kb_eval::SyntheticSource for DaemonQuestions<'_> {
    fn plan(&mut self, n: usize) -> Result<serde_json::Value, String> {
        let p = self.0.call("kb.eval.synthetic", serde_json::json!({"n": n, "plan": true})).map_err(|e| e.to_string())?;
        if p["route"].is_null() {
            return Err("no model can serve a single call on the fast tier right now".into());
        }
        Ok(p)
    }

    fn make(&mut self, n: usize) -> Result<delphi_engine::kb_eval::Synthetic, String> {
        let v = self.0.call("kb.eval.synthetic", serde_json::json!({"n": n})).map_err(|e| e.to_string())?;
        serde_json::from_value(v).map_err(|e| e.to_string())
    }
}

/// `delphi kb eval build [--synthetic <n>]` (`specs/140` §2.1 item 4): the real cases, and synthetic ones written by the daemon's
/// `fast` model after the cost is printed and the operator says yes. With no daemon or no model the real cases are built alone and
/// the command says the synthetic ones were skipped. The caller has refused it inside an agent seat.
pub fn eval_build_cli(home: &Path, ws_dir: &Path, args: &[String]) -> i32 {
    use delphi_engine::kb_eval::{build_cli, NoModel};
    let stdin = std::io::stdin();
    let mut reached = false;
    let code = with_daemon(home, ws_dir, "kb eval build", |client| {
        reached = true;
        build_cli(ws_dir, args, &mut DaemonQuestions(client), &mut stdin.lock(), &mut std::io::stdout())
    });
    if reached {
        return code;
    }
    build_cli(ws_dir, args, &mut NoModel("the daemon could not be reached".into()), &mut stdin.lock(), &mut std::io::stdout())
}

/// `delphi kb summarize [--pending | <source>]` (`specs/142` §2.6 item 10, `specs/143` §2.8 item 1): write source summaries now, as a
/// job the operator started. It prints what it will spend before it starts, then asks the bridge's preflight (through the bridge, a
/// limit passes only by the confirmation typed at a terminal). Exit codes: 0 written, or nothing pending · 1 refused or failed · 2 off
/// through the bridge or usage · 3 a limit · 4 no daemon.
pub fn summarize_cli(home: &Path, ws_dir: &Path, args: &[String]) -> i32 {
    const USAGE: &str = "usage: delphi kb summarize --pending | <source> [--home <dir>] [--workspace <name>]";
    let pending = args.iter().any(|a| a == "--pending");
    let source = args.iter().find(|a| !a.starts_with("--")).cloned();
    if pending && source.is_some() {
        eprintln!("{USAGE}");
        return 2;
    }
    let target = match &source {
        Some(id) => serde_json::json!({"source": id}),
        None => serde_json::json!({"pending": true}),
    };
    with_daemon(home, ws_dir, "kb summarize", |client| {
        let mut plan = target.clone();
        plan["plan"] = serde_json::json!(true);
        let p = match client.call("library.summarize", plan) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("delphi kb summarize: {e}");
                return 1;
            }
        };
        let n = p["count"].as_u64().unwrap_or(0);
        if n == 0 {
            println!("no source summary is pending");
            return 0;
        }
        let route = p["route"].as_str().unwrap_or("no model that can serve a single call");
        println!("{n} source(s) to summarise: about {} tokens, one call each on {route}{}.", p["tokens_estimate"], if p["bridged"] == true { " (through the bridge: your subscription's quota)" } else { "" });
        if let Some(t) = p["free_at"].as_i64() {
            println!("The week's budget ([library] summary_week_tokens = {}) is spent; it allows more from {}.", p["week_tokens"], delphi_core::time::format_unix_millis(t, 0));
        }
        let confirmed = match preflight(client, "summaries", "kb summarize") {
            Ok(c) => c,
            Err(code) => return code,
        };
        let mut run = target.clone();
        run["confirmed"] = serde_json::json!(confirmed);
        match client.call("library.summarize", run) {
            Ok(v) => {
                println!("{} summary(ies) written, {} dropped by the checks, {} tokens", v["written"].as_array().map_or(0, Vec::len), v["dropped"].as_array().map_or(0, Vec::len), v["tokens"]);
                say_passed(client, "summaries", confirmed);
                match v["stopped"].as_str() {
                    Some(why) => {
                        eprintln!("stopped: {why}");
                        if why.starts_with(delphi_engine::service::LIMIT) || why.starts_with(delphi_engine::service::CEILING) || why.contains("summary_week_tokens") { 3 } else { 1 }
                    }
                    None => 0,
                }
            }
            Err(e) => {
                eprintln!("delphi kb summarize: {e}");
                if e.to_string().contains("[bridge.jobs]") { 2 } else { 1 }
            }
        }
    })
}

/// `delphi sources recheck --pointers [--limit <n>] [--dry-run]` (`specs/142` §2.7): read again the sources held as pointers. It
/// prints first what it would read and spend; `--dry-run` stops there. Exit codes: 0 done · 1 failed · 2 usage or off · 3 a limit
/// on the summaries · 4 no daemon.
pub fn recheck_cli(home: &Path, ws_dir: &Path, args: &[String]) -> i32 {
    const USAGE: &str = "usage: delphi sources recheck --pointers [--limit <n>] [--dry-run] [--home <dir>] [--workspace <name>]";
    if !args.iter().any(|a| a == "--pointers") {
        eprintln!("{USAGE}");
        return 2;
    }
    if crate::xenia_terminal::inside_an_agent_seat() {
        eprintln!("delphi sources recheck: refused inside an agent seat; reading the library's pointers again is the operator's act");
        return 2;
    }
    let limit = match crate::flag(args, "--limit").map(|l| l.parse::<u64>()) {
        None => 20,
        Some(Ok(n)) if n >= 1 => n,
        Some(_) => {
            eprintln!("delphi sources recheck: --limit takes a whole number of 1 or more");
            return 2;
        }
    };
    let dry = args.iter().any(|a| a == "--dry-run");
    with_daemon(home, ws_dir, "sources recheck", |client| {
        let plan = match client.call("library.recheck_pointers", serde_json::json!({"limit": limit, "plan": true})) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("delphi sources recheck: {e}");
                return 1;
            }
        };
        let would = plan["would_read"].as_array().cloned().unwrap_or_default();
        println!("{} pointer(s); would read {} (each through the daemon's own fetcher, no tokens), then summarise them: about {} tokens.", plan["pointers"], would.len(), plan["summary_tokens_estimate"]);
        for w in &would {
            println!("  read  {}  {}", w["id"].as_str().unwrap_or(""), w["locator"].as_str().unwrap_or(""));
        }
        for h in plan["needs_host"].as_array().into_iter().flatten() {
            println!("  needs a host capture  {}  {}", h["id"].as_str().unwrap_or(""), h["locator"].as_str().unwrap_or(""));
        }
        if dry || would.is_empty() {
            return 0;
        }
        let confirmed = match preflight(client, "summaries", "sources recheck") {
            Ok(c) => c,
            Err(code) => return code,
        };
        match client.call("library.recheck_pointers", serde_json::json!({"limit": limit, "confirmed": confirmed})) {
            Ok(v) => {
                for r in v["rows"].as_array().into_iter().flatten() {
                    let extra = r["level"].as_str().or(r["locator"].as_str()).or(r["why"].as_str()).unwrap_or("");
                    println!("  {}  {}  {}", r["outcome"].as_str().unwrap_or(""), r["id"].as_str().unwrap_or(""), extra);
                }
                let s = &v["summaries"];
                println!("{} summary(ies) written", s["written"].as_array().map_or(0, Vec::len));
                say_passed(client, "summaries", confirmed);
                match s["stopped"].as_str() {
                    Some(why) => {
                        eprintln!("summaries stopped: {why}");
                        if why.starts_with(delphi_engine::service::LIMIT) || why.starts_with(delphi_engine::service::CEILING) { 3 } else { 0 }
                    }
                    None => 0,
                }
            }
            Err(e) => {
                eprintln!("delphi sources recheck: {e}");
                1
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const TOKEN: &str = "sk-ant-oat01-fixture-bridge-token-0001";

    #[derive(Default)]
    struct Keychain {
        stored: RefCell<Vec<(String, String)>>,
    }
    impl Env for Keychain {
        fn run(&self, _: &str, _: &[&str]) -> Option<(i32, String)> {
            None
        }
        fn run_tty(&self, _: &str, _: &[&str]) -> bool {
            false
        }
        fn secret_set(&self, name: &str, secret: &str) -> Result<(), String> {
            self.stored.borrow_mut().push((name.into(), secret.into()));
            Ok(())
        }
        fn http_get(&self, _: &str, _: &[(&str, &str)]) -> Result<(u16, String), String> {
            Err("no network in a test".into())
        }
    }

    #[derive(Default)]
    struct Script {
        said: Vec<String>,
        secret: String,
        asked_secret: usize,
    }
    impl Ui for Script {
        fn say(&mut self, text: &str) {
            self.said.push(text.to_string());
        }
        fn yes_no(&mut self, _: &str, default: bool) -> bool {
            default
        }
        fn line(&mut self, _: &str, default: &str) -> String {
            default.to_string()
        }
        fn secret(&mut self, _: &str) -> String {
            self.asked_secret += 1;
            self.secret.clone()
        }
        fn open_url(&mut self, _: &str) {}
    }

    fn workspace() -> (tempfile::TempDir, Opts) {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("workspaces/w");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(ws.join("config.toml"), "# my settings\n[routing]\nsingle_call_harness = \"auto\"\n").unwrap();
        let o = Opts { home: d.path().to_path_buf(), ws_dir: ws, credential: None, from_flags: false };
        (d, o)
    }

    fn no_resolve(_: &str) -> Option<Secret> {
        None
    }

    fn passed() -> Passed {
        Passed { summary: "test call: claude answered (5 characters)".into(), probed: None }
    }

    const PAT: &str = "github_pat_11FIXTURE0000_bridgecopilot0001";

    // Slice C, AC-10: copilot is written eligible only by a probe that passed: the token typed is the one probed, it is kept under
    // `bridge-copilot`, and the reference and the probed program's fingerprint are written; a probe that fails stores nothing and
    // writes nothing; a classic token is refused before anything is run; `--no-test` writes the reference and no probe, so the CLI
    // stays ineligible.
    #[test]
    fn copilot_is_written_eligible_only_by_a_probe_that_passed() {
        let (_d, o) = workspace();
        let kc = Keychain::default();
        let seen = RefCell::new(Vec::new());
        let probe = |t: &Secret| {
            seen.borrow_mut().push(t.expose().to_string());
            Ok(Passed { summary: "probe passed".into(), probed: Some("0123456789abcdef".into()) })
        };
        let mut ui = Script { secret: PAT.into(), ..Default::default() };
        let out = run_for(&COPILOT, &mut ui, &kc, &no_resolve, Some(&probe), &o).unwrap();
        assert_eq!((out.reference.as_deref(), out.test_ok, out.stored, out.probed.as_deref()), (Some("keychain:bridge-copilot"), Some(true), true, Some("0123456789abcdef")));
        assert_eq!(seen.borrow().as_slice(), [PAT.to_string()]);
        assert_eq!(kc.stored.borrow().as_slice(), [("bridge-copilot".to_string(), PAT.to_string())]);
        assert_eq!(ui.said[1], COPILOT_QUOTA_NOTICE);
        assert!(ui.said.iter().any(|s| s.contains("Copilot Requests")));
        let cfg = std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap();
        let parsed = delphi_adapter::config::Config::parse(&cfg).unwrap();
        assert_eq!((parsed.bridge.copilot_credential.as_deref(), parsed.bridge.copilot_probed.as_deref(), parsed.bridge.claude_credential.as_deref()), (Some("keychain:bridge-copilot"), Some("0123456789abcdef"), None));
        assert!(!cfg.contains(PAT) && !ui.said.join("
").contains(PAT));

        // A probe that fails: nothing stored, nothing written.
        let (_d, o) = workspace();
        let before = std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap();
        let kc = Keychain::default();
        let fails = |_: &Secret| Err("probe failed; copilot stays ineligible for single calls".to_string());
        let mut ui = Script { secret: PAT.into(), ..Default::default() };
        let out = run_for(&COPILOT, &mut ui, &kc, &no_resolve, Some(&fails), &o).unwrap();
        assert_eq!((out.reference, out.test_ok, out.stored, out.probed), (None, Some(false), false, None));
        assert_eq!(std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap(), before);
        // A classic token is refused before any probe.
        let never = |_: &Secret| -> Result<Passed, String> { panic!("not probed") };
        let mut ui = Script { secret: "ghp_classicclassicclassic0001".into(), ..Default::default() };
        let out = run_for(&COPILOT, &mut ui, &kc, &no_resolve, Some(&never), &o).unwrap();
        assert!(out.reference.is_none() && ui.said.iter().any(|s| s.contains("classic")));
        assert!(kc.stored.borrow().is_empty());
        // `--no-test`: the reference, no probe, so not eligible.
        let mut o = o;
        o.from_flags = true;
        o.credential = Some("env:BRIDGE_COPILOT".into());
        let out = run_for(&COPILOT, &mut Script::default(), &kc, &no_resolve, None, &o).unwrap();
        assert_eq!((out.reference.as_deref(), out.probed), (Some("env:BRIDGE_COPILOT"), None));
        let parsed = delphi_adapter::config::Config::parse(&std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap()).unwrap();
        assert_eq!((parsed.bridge.copilot_credential.as_deref(), parsed.bridge.copilot_probed), (Some("env:BRIDGE_COPILOT"), None));
    }

    // specs/154 AC-S1c "Bridge keys pinned (B1)" and "`from_flags`": without a terminal the flow writes the same bytes as before
    // the erratum and prints the same outcome plus one closing line; the reference it wrote is not served until `/ratify`, and the
    // reference ratified before keeps serving until then.
    #[test]
    fn spec_154_ac_s1c_from_flags_writes_the_same_bytes_and_leaves_the_reference_unserved_until_ratify() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let ws = crate::home::init(&crate::home::InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![], theme: "greek".into() }).unwrap().dir;
        let cfg = ws.join("config.toml");
        let before = format!("{}[bridge.claude]\ncredential = \"keychain:bridge-claude-00000001\"\n", std::fs::read_to_string(&cfg).unwrap());
        std::fs::write(&cfg, &before).unwrap();
        for p in delphi_engine::ratify::list(&home, &ws).into_iter().filter(|p| p.logical.starts_with("config.toml")) {
            delphi_engine::ratify::apply(&home, &ws, &p.id, p.live_blake3.as_deref().unwrap()).unwrap();
        }
        let o = Opts { home: home.clone(), ws_dir: ws.clone(), credential: Some("env:BRIDGE_TOKEN".into()), from_flags: true };
        let resolve = |c: &str| (c == "env:BRIDGE_TOKEN").then(|| Secret::new(TOKEN.into(), None));
        let ok = |_: &Secret| Ok(passed());
        let mut ui = Script::default();
        let out = run(&mut ui, &Keychain::default(), &resolve, Some(&ok), &o).unwrap();
        assert_eq!((out.reference.as_deref(), out.test_ok, out.stored, out.ratified), (Some("env:BRIDGE_TOKEN"), Some(true), false, false));
        // The bytes: exactly the reference replaced, as before the erratum.
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), before.replace("keychain:bridge-claude-00000001", "env:BRIDGE_TOKEN"));
        // The outcome as before, plus one closing line.
        assert!(ui.said.iter().any(|l| l.contains("Not ratified: that is yours to do")), "{:?}", ui.said);
        assert!(ui.said.iter().rev().nth(1).unwrap().contains("Done. Test call: worked. Not ratified yet."), "{:?}", ui.said);
        assert_eq!(ui.said.last().map(String::as_str), Some(FROM_FLAGS_CLOSING));
        // Served: still the reference ratified before, until the operator ratifies.
        let served = |ws: &Path| {
            let live = std::fs::read_to_string(ws.join("config.toml")).unwrap();
            delphi_adapter::config::Config::parse(&delphi_engine::boot::effective_config(ws, &live).unwrap().0).unwrap().bridge.claude_credential
        };
        assert_eq!(served(&ws).as_deref(), Some("keychain:bridge-claude-00000001"));
        let p = delphi_engine::ratify::list(&home, &ws).into_iter().find(|p| p.logical.starts_with("config.toml")).expect("a pending proposal");
        delphi_engine::ratify::apply(&home, &ws, &p.id, p.live_blake3.as_deref().unwrap()).unwrap();
        assert_eq!(served(&ws).as_deref(), Some("env:BRIDGE_TOKEN"), "served after /ratify");
    }

    // AC-19: the confirmation passes only at a terminal, outside a seat, with the exact word; a wrong word, no answer, no terminal or
    // a seat each refuse, and nothing is asked when it cannot pass.
    #[test]
    fn the_typed_confirmation_passes_only_with_the_word_at_a_terminal_outside_a_seat() {
        let asked = RefCell::new(0);
        let answer = |a: Option<&str>| {
            let a = a.map(String::from);
            let asked = &asked;
            move |_: &str| {
                *asked.borrow_mut() += 1;
                a.clone()
            }
        };
        assert!(confirm("spend", "cedar", true, None, &mut answer(Some(" cedar\n"))).is_ok());
        assert!(confirm("spend", "cedar", true, None, &mut answer(Some("yes"))).unwrap_err().contains("not the one"));
        assert!(confirm("spend", "cedar", true, None, &mut answer(None)).unwrap_err().contains("no answer"));
        assert_eq!(*asked.borrow(), 3);
        assert!(confirm("spend", "cedar", false, None, &mut answer(Some("cedar"))).unwrap_err().contains("not one"));
        assert!(confirm("spend", "cedar", true, Some("refused: an agent seat".into()), &mut answer(Some("cedar"))).unwrap_err().contains("operator's act"));
        assert_eq!(*asked.borrow(), 3, "nothing is asked when it cannot pass");
        assert!(WORDS.contains(&random_word().unwrap()));
    }

    // AC-21 and §2.9 item 1: at a terminal the notice comes first, the token is taken hidden, tested, kept in the keychain under the
    // account the reference names, and only the reference is written; the rest of config.toml is kept; the token is said nowhere.
    #[test]
    fn at_a_terminal_the_token_is_tested_then_kept_in_the_keychain_and_only_its_reference_is_written() {
        let (_d, o) = workspace();
        let kc = Keychain::default();
        let mut ui = Script { secret: format!("  {TOKEN}\n"), ..Default::default() };
        let seen = RefCell::new(Vec::new());
        let test = |t: &Secret| {
            seen.borrow_mut().push(t.expose().to_string());
            Ok(passed())
        };
        let out = run(&mut ui, &kc, &no_resolve, Some(&test), &o).unwrap();
        assert_eq!((out.reference.as_deref(), out.test_ok, out.stored), (Some(REFERENCE), Some(true), true));
        assert_eq!(seen.borrow().as_slice(), [TOKEN.to_string()], "the typed token is the one tested");
        assert_eq!(kc.stored.borrow().as_slice(), [(ENTRY.to_string(), TOKEN.to_string())]);
        assert_eq!(ui.said[1], QUOTA_NOTICE, "the notice comes before the token is asked for");
        assert!(ui.said.iter().any(|s| s.contains("claude setup-token")));
        let cfg = std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap();
        assert!(cfg.starts_with("# my settings\n[routing]\nsingle_call_harness = \"auto\"\n"), "{cfg}");
        let parsed = delphi_adapter::config::Config::parse(&cfg).unwrap();
        assert_eq!(parsed.bridge.claude_credential.as_deref(), Some(REFERENCE));
        assert!(!cfg.contains(TOKEN) && !ui.said.join("\n").contains(TOKEN), "the token is in no file and on no screen");
    }

    /// specs/058 A11 S2 (red-team P2-1): a relink that lands between setup's read of `config.toml` and its write keeps its project
    /// list: setup merges only `[bridge.<cli>]` into a fresh read, under the registry locks, so the two registries still agree.
    #[test]
    fn a_relink_between_setups_read_and_its_write_keeps_the_project_list() {
        let d = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(d.path()).unwrap();
        let home = base.join("home");
        let ws = crate::home::init(&crate::home::InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![], theme: "greek".into() }).unwrap().dir;
        std::fs::create_dir_all(base.join("p")).unwrap();
        let rec = crate::home::register_and_list(&ws, &base.join("p")).unwrap();
        let new = base.join("p-new");
        std::fs::rename(&rec.root, &new).unwrap();
        let o = Opts { home: home.clone(), ws_dir: ws.clone(), credential: None, from_flags: false };
        let kc = Keychain::default();
        let mut ui = Script { secret: TOKEN.into(), ..Default::default() };
        // The test call runs after setup read the file and before it writes: the operator relinks in another terminal then.
        let test = |_: &Secret| {
            crate::relink::short(&home, &new, None).expect("the relink in between");
            Ok(passed())
        };
        let out = run(&mut ui, &kc, &no_resolve, Some(&test), &o).unwrap();
        assert_eq!(out.reference.as_deref(), Some(REFERENCE));
        assert!(crate::home::projects(&ws).contains(&new), "config.toml still lists the new root");
        assert!(!crate::home::projects(&ws).contains(&rec.root), "and not the old one");
        assert_eq!(crate::home::project_records(&ws).unwrap()[0].root, new);
        let cfg = std::fs::read_to_string(ws.join("config.toml")).unwrap();
        assert_eq!(delphi_adapter::config::Config::parse(&cfg).unwrap().bridge.claude_credential.as_deref(), Some(REFERENCE));
    }

    // A token the test call refuses is not stored and nothing is written; something that is not a token is not even tested.
    #[test]
    fn a_token_that_fails_its_test_or_is_no_token_is_neither_stored_nor_written() {
        let (_d, o) = workspace();
        let before = std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap();
        let kc = Keychain::default();
        let fails = |_: &Secret| Err("the login did not hold (login)".to_string());
        let mut ui = Script { secret: TOKEN.into(), ..Default::default() };
        let out = run(&mut ui, &kc, &no_resolve, Some(&fails), &o).unwrap();
        assert_eq!((out.reference, out.test_ok, out.stored), (None, Some(false), false));
        let called = RefCell::new(0);
        let counts = |_: &Secret| {
            *called.borrow_mut() += 1;
            Ok(passed())
        };
        let mut ui = Script { secret: "yes please".into(), ..Default::default() };
        let out = run(&mut ui, &kc, &no_resolve, Some(&counts), &o).unwrap();
        assert_eq!((out.reference, out.stored, *called.borrow()), (None, false, 0));
        assert!(kc.stored.borrow().is_empty());
        assert_eq!(std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap(), before);
    }

    // Without a terminal: a reference is required, the token it names is tested, nothing is asked, stored or ratified; a value that
    // is not a reference is refused, so a token can never be passed as a flag.
    #[test]
    fn without_a_terminal_only_a_reference_is_taken_and_nothing_is_asked_or_stored() {
        let (_d, mut o) = workspace();
        o.from_flags = true;
        let kc = Keychain::default();
        let ok = |_: &Secret| Ok(passed());
        let mut ui = Script::default();
        assert!(run(&mut ui, &kc, &no_resolve, Some(&ok), &o).is_err(), "no reference");
        o.credential = Some(TOKEN.into());
        assert!(run(&mut ui, &kc, &no_resolve, Some(&ok), &o).is_err(), "a token is not a reference");
        o.credential = Some("env:BRIDGE_TOKEN".into());
        let resolve = |c: &str| (c == "env:BRIDGE_TOKEN").then(|| Secret::new(TOKEN.into(), None));
        let out = run(&mut ui, &kc, &resolve, Some(&ok), &o).unwrap();
        assert_eq!((out.reference.as_deref(), out.test_ok, out.stored, out.ratified), (Some("env:BRIDGE_TOKEN"), Some(true), false, false));
        assert_eq!(ui.asked_secret, 0);
        assert!(kc.stored.borrow().is_empty());
        // A reference that names nothing readable fails the test and writes nothing.
        o.credential = Some("env:NOT_SET".into());
        let (_d2, mut o2) = workspace();
        o2.from_flags = true;
        o2.credential = o.credential.clone();
        let out = run(&mut ui, &kc, &resolve, Some(&ok), &o2).unwrap();
        assert_eq!((out.reference, out.test_ok), (None, Some(false)));
    }
}
