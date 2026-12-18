//! `delphi bridge setup claude|copilot|codex` (`specs/143` §2.9, slices G and C): give the single-turn bridge its token for a CLI.
//!
//! At a terminal it says first what the bridge spends (the operator's own subscription quota, shared with their own use) and that
//! heavy or unattended use belongs on an API key (§3, §2.5). It then asks the operator to make the CLI's script token themselves
//! (`claude setup-token`; for `copilot` a fine-grained personal access token with the Copilot Requests permission), takes it with
//! hidden input, and tests it through the bridge's own launch (`harness_single`: a home built empty for the call, tools off, the
//! token in the child's environment only). For `claude` the test is one call; for `copilot` it is **the probe** of its one-prompt
//! mode (`harness_single::probe`, AC-10: the fixed prompt, the canary by two paths, the served model), and only a probe that passed
//! makes it eligible: its fingerprint is written to `[bridge.copilot] probed`.
//!
//! At a terminal it ratifies first (`specs/154` §4.2, erratum E1): `config.toml` must have no other change pending; the change is
//! built once from one read, shown as the diff of the ratified settings, and only after the operator's yes, re-checked under the
//! config lock, is the token stored (under a new keychain account for this attempt, `bridge-<cli>-<8 hex>`, service `delphi`), the
//! reference (never the token) written to `[bridge.<cli>] credential`, and the ratification applied at the pin that was shown. A
//! failure there puts `config.toml` and the keychain back; after a success the account the earlier reference named is deleted.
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

/// The start of the keychain accounts the `claude` token is kept under (service `delphi`): `bridge-claude-<8 hex>`, new each time.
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
    /// The keychain account the setup's accounts start with (service `delphi`): each attempt stores under `<entry>-<8 hex>`.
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

/// Steps 7 and 8 of the flow at a terminal (`specs/154` §4.2): write `config.toml`, then ratify `config.toml#access` at the pin step 3
/// computed. [`STEPS`] are the real ones; tests inject their own.
pub struct Steps<'a> {
    /// Step 7: `config.toml` (the path) gets these bytes.
    pub write: &'a dyn Fn(&Path, &str) -> Result<(), String>,
    /// Step 8: the ratification of `config.toml#access` at this pin, never a fresh hash.
    /// The registry locks the flow holds are passed in: the ratification takes ratify's guard under them (`specs/154` §4.2).
    pub apply: &'a ApplyHeld<'a>,
}

/// Step 8's signature: the held registry locks, the home, the workspace folder and the pin.
pub type ApplyHeld<'a> = dyn Fn(&delphi_core::registry_lock::RegistryLock, &Path, &Path, &str) -> Result<String, String> + 'a;

/// Step 7 as it runs: the workspace folder made if it is missing, the bytes in a `0600` temp file there, `fsync`, `rename`
/// (`registry_lock::write_config`, which refuses a symbolic link).
pub fn write_step(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    }
    delphi_core::registry_lock::write_config(path, text)
}

/// Step 8 as it runs: `ratify::apply_held` of `config.toml#access` at `pin`. It takes ratify's own guard under the registry locks the
/// caller holds, and is refused while the app's commit journal is pending (`specs/138b` §20.5).
pub fn apply_step(held: &delphi_core::registry_lock::RegistryLock, home: &Path, ws_dir: &Path, pin: &str) -> Result<String, String> {
    use delphi_engine::ratify;
    ratify::apply_held(held, home, ws_dir, &format!("ws:{}", ratify::CONFIG_KEY), pin).map_err(|e| e.to_string())
}

/// The real steps 7 and 8.
pub const STEPS: Steps<'static> = Steps { write: &write_step, apply: &apply_step };

/// `config.toml`'s bytes, or `None` when there is no file. A symbolic link, or a file that cannot be read, is an error.
fn read_config(path: &Path) -> Result<Option<String>> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => delphi_core::registry_lock::read_config(path).map(Some).map_err(|e| anyhow!(e)),
    }
}

/// A keychain account for this attempt alone: `<entry>-<8 hex>` (`bridge-<cli>-<8 hex>`), from the system's randomness.
fn fresh_account(entry: &str) -> Result<String> {
    use std::io::Read;
    let mut b = [0u8; 4];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(|e| anyhow!("no randomness for a keychain account name: {e}; nothing was stored or written"))?;
    Ok(format!("{entry}-{:02x}{:02x}{:02x}{:02x}", b[0], b[1], b[2], b[3]))
}

/// The keychain account a ratified `[bridge.<cli>] credential` names, when it is one this command made (`<entry>…`).
fn ratified_account(copy: &str, t: &Target) -> Option<String> {
    let v: toml::Value = toml::from_str(copy).ok()?;
    let r = v.get("bridge")?.get(t.cli)?.get("credential")?.as_str()?;
    r.strip_prefix("keychain:").filter(|a| a.starts_with(t.entry)).map(String::from)
}

/// Said when another change to `config.toml` waits for `/ratify`: nothing is asked, stored or written.
fn say_dirty(ui: &mut dyn Ui, why: &str) {
    ui.say(&format!("\n{why}. Review it with /ratify in the console first, then run this again. Nothing was stored or written."));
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

/// The flow for `t`'s CLI, with the real steps 7 and 8.
pub fn run_for(t: &Target, ui: &mut dyn Ui, env: &dyn Env, resolve: &dyn Fn(&str) -> Option<Secret>, test: Option<Tester>, o: &Opts) -> Result<Outcome> {
    run_with(t, ui, env, resolve, test, o, &STEPS)
}

/// The flow for `t`'s CLI with the given steps 7 and 8. At a terminal it ratifies first ([`at_terminal`]); without one (`from_flags`)
/// it takes a reference, tests it, writes it and does not ratify, as before the erratum.
pub fn run_with(t: &Target, ui: &mut dyn Ui, env: &dyn Env, resolve: &dyn Fn(&str) -> Option<Secret>, test: Option<Tester>, o: &Opts, steps: &Steps) -> Result<Outcome> {
    ui.say(&format!("Delphi bridge setup: {}\n", t.cli));
    ui.say(t.notice);
    if !o.from_flags {
        return at_terminal(t, ui, env, resolve, test, o, steps);
    }
    let cfg_path = o.ws_dir.join("config.toml");
    let text = std::fs::read_to_string(&cfg_path).map_err(|e| anyhow!("{}: {}", cfg_path.display(), e))?;
    let mut doc: DocumentMut = text.parse().map_err(|e| anyhow!("config.toml is not valid TOML: {}", e))?;

    // 1. The token: a reference from a flag (no terminal, so never a token typed or passed).
    let mut out = Outcome::default();
    let (reference, token) = if let Some(c) = &o.credential {
        match CredentialRef::parse(c) {
            Ok(CredentialRef::Env(_)) | Ok(CredentialRef::Keychain(_)) | Ok(CredentialRef::Command(_)) => {}
            Ok(_) => bail!("--credential takes a reference to where the token is kept: keychain:name, env:NAME or command:[...]"),
            // The value is not repeated: what was passed may be the token itself.
            Err(_) => bail!("--credential takes a reference such as {}, never the token itself", t.reference),
        }
        (c.clone(), resolve(c))
    } else {
        bail!("without a terminal, pass --credential with a reference to where the token is kept (never the token itself)\n{USAGE}");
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

    // 3. The reference in config.toml, checked by the daemon's own parser before it is saved.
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

    // 4. The change, shown; from flags nothing is ratified, whatever is pending.
    ratify(ui, &o.home, &o.ws_dir, false);
    let test = match out.test_ok {
        Some(true) => "worked",
        Some(false) => "failed",
        None => "not run",
    };
    ui.say(&format!("\nDone. {}: {test}. {}", if t.cli == "copilot" { "Probe" } else { "Test call" }, if out.ratified { "Ratified." } else { "Not ratified yet." }));
    ui.say(FROM_FLAGS_CLOSING);
    Ok(out)
}

/// The flow at a terminal (`specs/154` §4.2, erratum E1): ratify first. (0) `config.toml` must be clean, (1) the token, (2) the
/// test call, (3) the change built once and shown, (4) the operator's yes, (5) the re-check under the config lock, (6) the token
/// under a fresh keychain account, (7) the config written, (8) the ratification applied at the pin of step 3. Steps 0-4 write
/// nothing; a failure in step 7 or 8 puts `config.toml` and the keychain back.
fn at_terminal(t: &Target, ui: &mut dyn Ui, env: &dyn Env, resolve: &dyn Fn(&str) -> Option<Secret>, test: Option<Tester>, o: &Opts, steps: &Steps) -> Result<Outcome> {
    use delphi_core::lock::{access_blocks, hash};
    use delphi_engine::ratify;
    let mut out = Outcome::default();
    let cfg_path = o.ws_dir.join("config.toml");
    let unreadable = |e: String| anyhow!("{e}; nothing was stored or written");

    // 0. Clean, before any token is asked for or any test call spent.
    let first = read_config(&cfg_path)?;
    if let Some(why) = ratify::config_state(&o.home, &o.ws_dir, first.as_deref()).map_err(unreadable)?.pending {
        say_dirty(ui, why);
        return Ok(out);
    }

    // 1. The token: typed here, hidden, or named by a reference.
    let (given, token) = if let Some(c) = &o.credential {
        let parsed = match CredentialRef::parse(c) {
            Ok(r @ (CredentialRef::Env(_) | CredentialRef::Keychain(_) | CredentialRef::Command(_))) => r,
            Ok(_) => bail!("--credential takes a reference to where the token is kept: keychain:name, env:NAME or command:[...]"),
            Err(_) => bail!("--credential takes a reference such as {}, never the token itself", t.reference),
        };
        // A `command:` reference runs a program: shown, and run for the test call only on the operator's yes.
        if matches!(parsed, CredentialRef::Command(_)) && test.is_some() {
            ui.say(&format!("\nThe reference runs a program to read the token: {}", delphi_core::xenia_action::escape(c.as_bytes())));
            if !ui.yes_no("Run it now for the test call?", false) {
                ui.say("  Not run. Nothing was stored or written.");
                return Ok(out);
            }
        }
        (Some(c.clone()), if test.is_some() { resolve(c) } else { None })
    } else {
        ui.say(&format!("\n{}", t.make_token));
        let typed = ui.secret("Paste the token here (it is not shown)");
        let typed = typed.trim();
        if let Some(why) = (t.not_a_token)(typed) {
            ui.say(&format!("  {why}; nothing was saved."));
            return Ok(out);
        }
        (None, Some(Secret::new(typed.to_string(), None)))
    };
    let typed = given.is_none();

    // 2. The test through the bridge's own launch (for copilot, the probe). The token lives only in memory for it.
    if let Some(test) = test {
        let Some(token) = token.as_ref() else {
            ui.say(&format!("  ✗ test: `{}` names no token that can be read; nothing was written.", given.as_deref().unwrap_or_default()));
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

    // 3. One read, one buffer: the bytes shown are the bytes written and pinned.
    let before = read_config(&cfg_path)?;
    let state = ratify::config_state(&o.home, &o.ws_dir, before.as_deref()).map_err(unreadable)?;
    if let Some(why) = state.pending {
        say_dirty(ui, why);
        return Ok(out);
    }
    let account = if typed { Some(fresh_account(t.entry)?) } else { None };
    let reference = account.as_ref().map(|a| format!("keychain:{a}")).or(given).expect("a token typed or a reference given");
    let mut doc: DocumentMut = before.as_deref().unwrap_or("").parse().map_err(|e| anyhow!("config.toml is not valid TOML: {}", e))?;
    write_reference(&mut doc, t.cli, &reference, out.probed.as_deref());
    let after = doc.to_string();
    delphi_adapter::config::Config::parse(&after).map_err(|e| anyhow!("the change would not parse: {}; nothing was stored or written", e.join("; ")))?;
    let projection = access_blocks(&after);
    let pin = hash(projection.as_bytes());
    if state.pin.as_deref() == Some(pin.as_str()) {
        ui.say(&format!("\n[bridge.{}] already names `{reference}` and it is ratified: nothing to change. Nothing was stored or written.", t.cli));
        out.reference = Some(reference);
        out.ratified = true;
        return Ok(out);
    }
    let old_account = ratified_account(&state.copy, t).filter(|a| Some(a) != account.as_ref());
    ui.say(&format!(
        "\nThis is what you are about to trust (the ratified settings of config.toml, before and after):\n{}",
        delphi_core::xenia_action::escape(ratify::line_diff(&state.copy, &projection).as_bytes())
    ));
    if let Some(a) = &account {
        ui.say(&format!("  The token goes to your keychain under a new account, {a} (service delphi); config.toml names it, never the token."));
    }

    // 4. The operator's yes. Default no: an empty line or the end of input stores and writes nothing.
    if !ui.yes_no("Ratify this (the bridge may then serve single model calls with this token)?", false) {
        ui.say("  Not ratified. Nothing was stored or written; config.toml is as it was.");
        return Ok(out);
    }

    // 5. The re-check, first without and then under the config lock (no lock was held across the questions).
    let changed = |ui: &mut dyn Ui| ui.say("  config.toml or its ratification changed while you were answering. Nothing was stored or written; run this again.");
    if read_config(&cfg_path)? != before {
        changed(ui);
        return Ok(out);
    }
    let config_lock = delphi_core::registry_lock::lock_registries(&o.ws_dir).map_err(|e| anyhow!("{e}; nothing was stored or written"))?;
    let now = read_config(&cfg_path)?;
    let again = ratify::config_state(&o.home, &o.ws_dir, now.as_deref()).map_err(unreadable)?;
    if now != before || again.pin != state.pin || again.pending.is_some() {
        changed(ui);
        return Ok(out);
    }

    // 6. Only when a token was typed: it goes under the fresh account, which must not exist yet.
    if let (Some(a), Some(token)) = (&account, &token) {
        match env.secret_get(a) {
            Err(e) => bail!("could not read your keychain ({e}); nothing was stored or written"),
            Ok(Some(_)) => bail!("your keychain already holds an entry under account {a}; nothing was stored or written. Run this again"),
            Ok(None) => {}
        }
        if let Err(e) = env.secret_set(a, token.expose()) {
            // The store may have written before it failed: read back, and delete only what a read shows is there.
            let left = match env.secret_get(a) {
                Ok(None) => format!("your keychain holds nothing under account {a}"),
                Ok(Some(_)) => match env.secret_delete(a) {
                    Ok(()) => format!("the entry it left under account {a} was deleted"),
                    Err(d) => format!("your keychain may hold a token under account {a} (deleting it failed: {d})"),
                },
                Err(r) => format!("your keychain may hold a token under account {a} (reading it back failed: {r})"),
            };
            bail!("could not store the token in your keychain: {e}. config.toml was not changed; {left}");
        }
        out.stored = true;
    }

    // 7 and 8. The bytes of step 3, then the ratification at the pin of step 3.
    let done = (steps.write)(&cfg_path, &after).map_err(|e| format!("writing config.toml failed: {e}")).and_then(|()| (steps.apply)(&config_lock, &o.home, &o.ws_dir, &pin).map_err(|e| format!("ratifying the change failed: {e}")));
    if let Err(first) = done {
        // Still under the lock: config.toml back to the bytes of step 3, the fresh account's entry deleted.
        let config = match &before {
            Some(b) => write_step(&cfg_path, b).map(|()| "config.toml is back as it was".to_string()),
            None => match std::fs::remove_file(&cfg_path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok("config.toml is removed again (there was none before)".to_string()),
            },
        }
        .unwrap_or_else(|e| format!("putting config.toml back failed ({e}): it may hold the unratified change, which is not served"));
        let keychain = match &account {
            None => "nothing was stored in your keychain".to_string(),
            Some(a) => match env.secret_delete(a) {
                Ok(()) => {
                    out.stored = false;
                    format!("the new token under account {a} was deleted")
                }
                Err(e) => format!("your keychain still holds the new token under account {a} (deleting it failed: {e}); no setting names it"),
            },
        };
        let earlier = old_account.as_ref().map(|a| format!("; the earlier token under account {a} was not touched")).unwrap_or_default();
        bail!("{first}. Nothing was ratified: {config}; {keychain}{earlier}");
    }
    out.ratified = true;
    ui.say(&format!("  [bridge.{}] credential = \"{reference}\"", t.cli));
    if let Some(f) = &out.probed {
        ui.say(&format!("  [bridge.copilot] probed = \"{f}\" (the program whose probe passed)"));
    }
    ui.say("  Ratified.");
    out.reference = Some(reference);
    // The earlier account: no ratified setting names it now. A failure is said, not undone.
    if let Some(a) = old_account {
        match env.secret_delete(&a) {
            Ok(()) => ui.say(&format!("  The earlier token (account {a}) was deleted from your keychain.")),
            Err(e) => ui.say(&format!("  The earlier token under account {a} could not be deleted ({e}); nothing names it now, so it is unused.")),
        }
    }
    let test = match out.test_ok {
        Some(true) => "worked",
        Some(false) => "failed",
        None => "not run",
    };
    ui.say(&format!("\nDone. {}: {test}. Ratified.", if t.cli == "copilot" { "Probe" } else { "Test call" }));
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
        fn secret_get(&self, name: &str) -> Result<Option<String>, String> {
            Ok(self.stored.borrow().iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()))
        }
        fn secret_delete(&self, name: &str) -> Result<(), String> {
            self.stored.borrow_mut().retain(|(n, _)| n != name);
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
        fn yes_no(&mut self, q: &str, default: bool) -> bool {
            q.starts_with("Ratify this") || default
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

    /// A home made by `init` whose `config.toml` holds a comment and one live setting, ratified (the flow at a terminal needs a
    /// clean config).
    fn workspace() -> (tempfile::TempDir, Opts) {
        let (d, o) = ratified(Some("# my settings\n[routing]\nsingle_call_harness = \"auto\"\n"));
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
    // a fresh `bridge-copilot-<hex>` account (`specs/154` §4.2), and the reference and the probed program's fingerprint are written; a probe that fails stores nothing and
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
        let reference = out.reference.clone().unwrap();
        let account = reference.strip_prefix("keychain:bridge-copilot-").map(|h| format!("bridge-copilot-{h}")).expect("a fresh copilot account");
        assert_eq!((out.test_ok, out.stored, out.ratified, out.probed.as_deref()), (Some(true), true, true, Some("0123456789abcdef")));
        assert_eq!(seen.borrow().as_slice(), [PAT.to_string()]);
        assert_eq!(kc.stored.borrow().as_slice(), [(account, PAT.to_string())]);
        assert_eq!(ui.said[1], COPILOT_QUOTA_NOTICE);
        assert!(ui.said.iter().any(|s| s.contains("Copilot Requests")));
        let cfg = std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap();
        let parsed = delphi_adapter::config::Config::parse(&cfg).unwrap();
        assert_eq!((parsed.bridge.copilot_credential.as_deref(), parsed.bridge.copilot_probed.as_deref(), parsed.bridge.claude_credential.as_deref()), (Some(reference.as_str()), Some("0123456789abcdef"), None));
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
        let reference = out.reference.clone().unwrap();
        let account = reference.strip_prefix("keychain:").unwrap().to_string();
        assert!(account.starts_with(&format!("{ENTRY}-")), "a fresh account: {account}");
        assert_eq!((out.test_ok, out.stored, out.ratified), (Some(true), true, true));
        assert_eq!(seen.borrow().as_slice(), [TOKEN.to_string()], "the typed token is the one tested");
        assert_eq!(kc.stored.borrow().as_slice(), [(account, TOKEN.to_string())]);
        assert_eq!(ui.said[1], QUOTA_NOTICE, "the notice comes before the token is asked for");
        assert!(ui.said.iter().any(|s| s.contains("claude setup-token")));
        let cfg = std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap();
        assert!(cfg.starts_with("# my settings\n[routing]\nsingle_call_harness = \"auto\"\n"), "{cfg}");
        let parsed = delphi_adapter::config::Config::parse(&cfg).unwrap();
        assert_eq!(parsed.bridge.claude_credential.as_deref(), Some(reference.as_str()));
        assert!(!cfg.contains(TOKEN) && !ui.said.join("\n").contains(TOKEN), "the token is in no file and on no screen");
    }

    /// specs/058 A11 S2 (red-team P2-1): a relink that lands between setup's read of `config.toml` and its write keeps its project
    /// list: setup builds its change from a read made after the test call (`specs/154` §4.2 step 3) and checks it again under the
    /// registry locks before writing, so the two registries still agree.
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
        let reference = out.reference.clone().expect("written");
        assert!(out.ratified && reference.starts_with(&format!("keychain:{ENTRY}-")), "{:?}", ui.said);
        assert!(crate::home::projects(&ws).contains(&new), "config.toml still lists the new root");
        assert!(!crate::home::projects(&ws).contains(&rec.root), "and not the old one");
        assert_eq!(crate::home::project_records(&ws).unwrap()[0].root, new);
        let cfg = std::fs::read_to_string(ws.join("config.toml")).unwrap();
        assert_eq!(delphi_adapter::config::Config::parse(&cfg).unwrap().bridge.claude_credential.as_deref(), Some(reference.as_str()));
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

    // ── specs/154 S1: ratify first (erratum E1, AC-S1b and AC-S1c) ─────────────────────────────────────────────────────────────

    use std::collections::BTreeMap;
    use std::rc::Rc;

    const OLD: &str = "sk-ant-oat01-fixture-earlier-token-00001";
    const OLD_ACCOUNT: &str = "bridge-claude-00000001";
    const ASK_RATIFY: &str = "Ratify this";

    type Log = Rc<RefCell<Vec<String>>>;
    type Hook = RefCell<Option<Box<dyn FnOnce()>>>;

    /// The recording fake keychain: every call is logged in order (in the log the `Ui` shares), and any one can be made to fail.
    #[derive(Default)]
    struct Recorder {
        log: Log,
        store: RefCell<BTreeMap<String, String>>,
        fail_get: bool,
        /// `secret_set` writes, then returns an error.
        set_writes_then_fails: bool,
        /// After a failed `secret_set`, reading back fails too.
        reread_fails: bool,
        /// Run inside `secret_set`, before it stores.
        inside_set: Hook,
        inside_delete: Hook,
    }
    impl Recorder {
        fn holding(entries: &[(&str, &str)]) -> Recorder {
            let r = Recorder::default();
            r.store.borrow_mut().extend(entries.iter().map(|(k, v)| (k.to_string(), v.to_string())));
            r
        }
        fn calls(&self) -> Vec<String> {
            self.log.borrow().iter().filter(|l| l.starts_with("secret_")).cloned().collect()
        }
    }
    impl Env for Recorder {
        fn run(&self, _: &str, _: &[&str]) -> Option<(i32, String)> {
            None
        }
        fn run_tty(&self, _: &str, _: &[&str]) -> bool {
            false
        }
        fn http_get(&self, _: &str, _: &[(&str, &str)]) -> Result<(u16, String), String> {
            Err("no network in a test".into())
        }
        fn secret_get(&self, name: &str) -> Result<Option<String>, String> {
            let failed_set = self.log.borrow().iter().any(|l| l.starts_with("secret_set"));
            self.log.borrow_mut().push(format!("secret_get {name}"));
            if self.fail_get || (self.reread_fails && failed_set) {
                return Err("the keychain is locked".into());
            }
            Ok(self.store.borrow().get(name).cloned())
        }
        fn secret_set(&self, name: &str, secret: &str) -> Result<(), String> {
            self.log.borrow_mut().push(format!("secret_set {name}"));
            if let Some(f) = self.inside_set.borrow_mut().take() {
                f();
            }
            self.store.borrow_mut().insert(name.into(), secret.into());
            if self.set_writes_then_fails {
                return Err("the keychain answered with an error".into());
            }
            Ok(())
        }
        fn secret_delete(&self, name: &str) -> Result<(), String> {
            self.log.borrow_mut().push(format!("secret_delete {name}"));
            if let Some(f) = self.inside_delete.borrow_mut().take() {
                f();
            }
            self.store.borrow_mut().remove(name);
            Ok(())
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Answer {
        Yes,
        No,
        /// An empty line or the end of input: the question's default.
        Default,
        /// The prompt is interrupted.
        Interrupt,
    }

    /// The scripted `Ui`: the token, an answer per question prefix (else the default), and a hook run inside the ratify question
    /// just before it answers. Questions are logged in the shared log.
    struct Asks {
        log: Log,
        secret: String,
        answers: Vec<(&'static str, Answer)>,
        before_answer: Option<Box<dyn FnOnce()>>,
        said: Vec<String>,
        secrets_asked: usize,
    }
    impl Asks {
        fn new(log: &Log, answer: Answer) -> Asks {
            Asks { log: log.clone(), secret: TOKEN.into(), answers: vec![(ASK_RATIFY, answer)], before_answer: None, said: Vec::new(), secrets_asked: 0 }
        }
        fn asked(&self, prefix: &str) -> bool {
            self.log.borrow().iter().any(|l| l.starts_with(&format!("ask {prefix}")))
        }
    }
    impl Ui for Asks {
        fn say(&mut self, text: &str) {
            self.said.push(text.to_string());
        }
        fn yes_no(&mut self, q: &str, default: bool) -> bool {
            self.log.borrow_mut().push(format!("ask {q}"));
            if q.starts_with(ASK_RATIFY) {
                if let Some(f) = self.before_answer.take() {
                    f();
                }
            }
            match self.answers.iter().find(|(p, _)| q.starts_with(p)).map(|(_, a)| *a).unwrap_or(Answer::Default) {
                Answer::Yes => true,
                Answer::No => false,
                Answer::Default => default,
                Answer::Interrupt => panic!("interrupted"),
            }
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

    const CLAUDE_ONLY: &str = "[models.claude]\nfast = \"haiku\"\nworkhorse = \"sonnet\"\nfrontier = \"opus\"\n[[endpoints]]\nid = \"claude-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n[access]\nallowed_endpoints = [\"claude-sub\"]\n";

    /// A home made by `init` whose `config.toml` is `config` and ratified (`None`: no `config.toml` and nothing pinned for it).
    fn ratified(config: Option<&str>) -> (tempfile::TempDir, Opts) {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let ws = crate::home::init(&crate::home::InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![], theme: "greek".into() }).unwrap().dir;
        match config {
            Some(c) => {
                std::fs::write(ws.join("config.toml"), c).unwrap();
                ratify_all(&home, &ws);
            }
            None => {
                std::fs::remove_file(ws.join("config.toml")).unwrap();
                let lock_path = ws.join("local/ratified.lock");
                let mut l = delphi_core::lock::read(&lock_path).unwrap();
                l.files.remove(delphi_core::lock::CONFIG_KEY);
                delphi_core::lock::write(&lock_path, &l).unwrap();
                let _ = std::fs::remove_file(ws.join("local/ratified").join(delphi_core::lock::CONFIG_COPY));
            }
        }
        (d, Opts { home, ws_dir: ws, credential: None, from_flags: false })
    }

    fn ratify_all(home: &Path, ws: &Path) {
        for p in delphi_engine::ratify::list(home, ws).into_iter().filter(|p| p.logical.starts_with("config.toml")) {
            delphi_engine::ratify::apply(home, ws, &p.id, p.live_blake3.as_deref().unwrap()).unwrap();
        }
    }

    /// Every file and folder under `dir`, with its bytes.
    fn tree(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
        walkdir::WalkDir::new(dir).into_iter().flatten().map(|e| (e.path().strip_prefix(dir).unwrap().display().to_string(), e.file_type().is_file().then(|| std::fs::read(e.path()).unwrap()))).collect()
    }

    /// The `[bridge.claude] credential` the daemon serves now.
    fn served(ws: &Path) -> Option<String> {
        let live = std::fs::read_to_string(ws.join("config.toml")).unwrap_or_default();
        delphi_adapter::config::Config::parse(&delphi_engine::boot::effective_config(ws, &live).unwrap().0).unwrap().bridge.claude_credential
    }

    fn with_old() -> String {
        format!("{CLAUDE_ONLY}[bridge.claude]\ncredential = \"keychain:{OLD_ACCOUNT}\"\n")
    }

    fn ok_test(calls: &RefCell<usize>) -> impl Fn(&Secret) -> Result<Passed, String> + '_ {
        move |_| {
            *calls.borrow_mut() += 1;
            Ok(passed())
        }
    }

    /// AC-S1c "No, end of input, interrupted": a no, an empty answer or the end of input (the default is no), or an interrupted
    /// prompt at the question leaves the home and the workspace folder byte for byte as they were, including whether config.toml
    /// exists, with zero `secret_*` calls.
    #[test]
    fn spec_154_ac_s1c_no_end_of_input_or_interrupted_leaves_both_trees_and_calls_no_keychain() {
        for config in [Some(CLAUDE_ONLY), None] {
            for answer in [Answer::No, Answer::Default, Answer::Interrupt] {
                let (_d, o) = ratified(config);
                let before = tree(&o.home);
                let log = Log::default();
                let env = Recorder { log: log.clone(), ..Default::default() };
                let mut ui = Asks::new(&log, answer);
                let calls = RefCell::new(0);
                let test = ok_test(&calls);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&mut ui, &env, &no_resolve, Some(&test), &o)));
                assert_eq!(r.is_err(), answer == Answer::Interrupt);
                assert!(ui.asked(ASK_RATIFY) && *calls.borrow() == 1, "the question was reached");
                assert_eq!(tree(&o.home), before, "{config:?}");
                assert!(env.calls().is_empty(), "{:?}", env.calls());
            }
        }
    }

    /// AC-S1c "Dirty config": a pending proposal, a pin with no file, a file with no pin each refuse before the token prompt, with
    /// zero test calls and zero `secret_*` calls. A fresh workspace with no config.toml and no pin is clean and proceeds.
    #[test]
    fn spec_154_ac_s1c_dirty_config_refuses_before_the_token_prompt() {
        type Make = fn(&Opts);
        let dirty: [(&str, Make); 3] = [
            ("a pending proposal", |o| std::fs::write(o.ws_dir.join("config.toml"), format!("{CLAUDE_ONLY}[bridge.jobs]\npages = \"auto\"\n")).unwrap()),
            ("a pin with no file", |o| std::fs::remove_file(o.ws_dir.join("config.toml")).unwrap()),
            ("a file with no pin", |o| {
                let p = o.ws_dir.join("local/ratified.lock");
                let mut l = delphi_core::lock::read(&p).unwrap();
                l.files.remove(delphi_core::lock::CONFIG_KEY);
                delphi_core::lock::write(&p, &l).unwrap();
            }),
        ];
        for (what, make) in dirty {
            let (_d, o) = ratified(Some(CLAUDE_ONLY));
            make(&o);
            let before = tree(&o.home);
            let log = Log::default();
            let env = Recorder { log: log.clone(), ..Default::default() };
            let mut ui = Asks::new(&log, Answer::Yes);
            let calls = RefCell::new(0);
            let out = run(&mut ui, &env, &no_resolve, Some(&ok_test(&calls)), &o).unwrap();
            assert_eq!((ui.secrets_asked, *calls.borrow(), out.reference), (0, 0, None), "{what}");
            assert!(env.calls().is_empty() && tree(&o.home) == before, "{what}");
            assert!(ui.said.iter().any(|l| l.contains("/ratify") && l.contains("Nothing was stored or written")), "{what}: {:?}", ui.said);
        }
        // Fresh: no file, no pin. It proceeds, and the file it writes is ratified.
        let (_d, o) = ratified(None);
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Default::default() };
        let mut ui = Asks::new(&log, Answer::Yes);
        let calls = RefCell::new(0);
        let out = run(&mut ui, &env, &no_resolve, Some(&ok_test(&calls)), &o).unwrap();
        assert!(out.ratified && out.stored && ui.secrets_asked == 1, "{:?}", ui.said);
        assert_eq!(served(&o.ws_dir), out.reference);
    }

    /// AC-S1c "Changed before the yes": config.toml changed from inside the answer, just before it returns yes, stops before any
    /// `secret_*` call. The trees are compared with their state after the edit: the flow adds no write and does not undo it.
    #[test]
    fn spec_154_ac_s1c_changed_before_the_yes_stops_before_any_keychain_call() {
        let (_d, o) = ratified(Some(CLAUDE_ONLY));
        let cfg = o.ws_dir.join("config.toml");
        let edited = format!("{CLAUDE_ONLY}# edited in another terminal\n");
        let mut expected = tree(&o.home);
        expected.insert("workspaces/w/config.toml".into(), Some(edited.clone().into_bytes()));
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Default::default() };
        let mut ui = Asks::new(&log, Answer::Yes);
        let (c, e) = (cfg.clone(), edited.clone());
        ui.before_answer = Some(Box::new(move || std::fs::write(&c, &e).unwrap()));
        let out = run(&mut ui, &env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o).unwrap();
        assert!(!out.ratified && !out.stored && env.calls().is_empty());
        assert_eq!(tree(&o.home), expected);
        assert!(ui.said.iter().any(|l| l.contains("changed while you were answering")), "{:?}", ui.said);
    }

    /// AC-S1c "The lock is held": inside `secret_set`, a non-blocking try of the config lock fails. AC-S1c "Fresh account": the
    /// token goes under a new `bridge-claude-<hex>` account; the served account's entry is unchanged until step 8, and the served
    /// configuration read between steps 6 and 8 yields the old token; after the apply the old account is deleted. AC-S1b's order:
    /// the question comes before any `secret_set` and any config write.
    #[test]
    fn spec_154_ac_s1c_the_lock_is_held_and_the_token_goes_to_a_fresh_account() {
        use std::os::fd::AsRawFd;
        let (_d, o) = ratified(Some(&with_old()));
        let log = Log::default();
        let env = Rc::new(Recorder { log: log.clone(), ..Recorder::holding(&[(OLD_ACCOUNT, OLD)]) });
        let seen = Rc::new(RefCell::new(Vec::<String>::new()));
        let (ws, s, e) = (o.ws_dir.clone(), seen.clone(), Rc::downgrade(&env));
        let cfg_before = std::fs::read(o.ws_dir.join("config.toml")).unwrap();
        *env.inside_set.borrow_mut() = Some(Box::new(move || {
            let f = std::fs::OpenOptions::new().read(true).write(true).open(ws.join("local/projects.lock")).unwrap();
            let locked = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0;
            s.borrow_mut().push(format!("config lock held: {locked}"));
            let reference = served(&ws).unwrap();
            let env = e.upgrade().unwrap();
            let token = env.store.borrow().get(reference.strip_prefix("keychain:").unwrap()).cloned();
            s.borrow_mut().push(format!("served {reference} -> {}", token.as_deref() == Some(OLD)));
            s.borrow_mut().push(format!("config unchanged: {}", std::fs::read(ws.join("config.toml")).unwrap() == cfg_before));
        }));
        let (ws, s) = (o.ws_dir.clone(), seen.clone());
        *env.inside_delete.borrow_mut() = Some(Box::new(move || s.borrow_mut().push(format!("served at the delete: {}", served(&ws).unwrap()))));
        let mut ui = Asks::new(&log, Answer::Yes);
        let out = run(&mut ui, &*env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o).unwrap();
        assert!(out.ratified && out.stored, "{:?}", ui.said);
        let reference = out.reference.unwrap();
        let account = reference.strip_prefix("keychain:").unwrap().to_string();
        assert!(account.len() == "bridge-claude-".len() + 8 && account.starts_with("bridge-claude-") && account[14..].chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{account}");
        assert_eq!(*seen.borrow(), vec!["config lock held: true".to_string(), format!("served keychain:{OLD_ACCOUNT} -> true"), "config unchanged: true".into(), format!("served at the delete: {reference}")]);
        assert_eq!(env.calls(), vec![format!("secret_get {account}"), format!("secret_set {account}"), format!("secret_delete {OLD_ACCOUNT}")]);
        assert_eq!(*env.store.borrow(), BTreeMap::from([(account.clone(), TOKEN.to_string())]), "the old account is deleted after the apply");
        assert_eq!(served(&o.ws_dir).as_deref(), Some(reference.as_str()));
        let l = log.borrow();
        let (q, set) = (l.iter().position(|x| x.starts_with(&format!("ask {ASK_RATIFY}"))).unwrap(), l.iter().position(|x| x.starts_with("secret_set")).unwrap());
        assert!(q < set, "the question comes first: {l:?}");
        assert!(ui.said.iter().any(|x| x.contains(&account)) && !ui.said.join("\n").contains(TOKEN));
    }

    /// AC-S1c "Keychain read error": a `secret_get` error stops before `secret_set`, with nothing written.
    #[test]
    fn spec_154_ac_s1c_a_keychain_read_error_stops_before_secret_set() {
        let (_d, o) = ratified(Some(CLAUDE_ONLY));
        let before = tree(&o.home);
        let log = Log::default();
        let env = Recorder { log: log.clone(), fail_get: true, ..Default::default() };
        let e = run(&mut Asks::new(&log, Answer::Yes), &env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o).unwrap_err();
        assert!(e.to_string().contains("nothing was stored or written"), "{e}");
        assert_eq!(env.calls().len(), 1, "{:?}", env.calls());
        assert!(env.calls()[0].starts_with("secret_get bridge-claude-"));
        let after = tree(&o.home);
        assert_eq!(after.iter().filter(|(k, v)| before.get(*k) != Some(v)).filter(|(k, _)| !k.ends_with(".lock")).count(), 0, "only the lock files may be new");
        assert_eq!(after.get("workspaces/w/config.toml"), before.get("workspaces/w/config.toml"));
    }

    /// AC-S1c "`secret_set` error": a store that writes and then errors leaves no entry (read back, deleted); one whose read back
    /// also fails is reported by account name. config.toml is not changed.
    #[test]
    fn spec_154_ac_s1c_a_secret_set_error_leaves_no_entry_or_names_it() {
        for reread_fails in [false, true] {
            let (_d, o) = ratified(Some(CLAUDE_ONLY));
            let cfg = std::fs::read(o.ws_dir.join("config.toml")).unwrap();
            let log = Log::default();
            let env = Recorder { log: log.clone(), set_writes_then_fails: true, reread_fails, ..Default::default() };
            let e = run(&mut Asks::new(&log, Answer::Yes), &env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o).unwrap_err().to_string();
            let account = env.calls()[0].strip_prefix("secret_get ").unwrap().to_string();
            assert_eq!(std::fs::read(o.ws_dir.join("config.toml")).unwrap(), cfg);
            if reread_fails {
                assert!(e.contains(&format!("may hold a token under account {account}")), "{e}");
            } else {
                assert!(env.store.borrow().is_empty(), "the entry it left is deleted");
                assert_eq!(env.calls(), vec![format!("secret_get {account}"), format!("secret_set {account}"), format!("secret_get {account}"), format!("secret_delete {account}")]);
                assert!(e.contains("was deleted"), "{e}");
            }
        }
    }

    /// AC-S1c "`command:` consent": a `command:` reference given at the terminal is shown, and on a no it is not run and nothing is
    /// written.
    #[test]
    fn spec_154_ac_s1c_a_command_reference_is_run_only_on_a_yes() {
        let (_d, mut o) = ratified(Some(CLAUDE_ONLY));
        o.credential = Some("command:[\"/bin/echo\", \"token\"]".into());
        let before = tree(&o.home);
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Default::default() };
        let mut ui = Asks::new(&log, Answer::Yes);
        ui.answers.push(("Run it now", Answer::No));
        let resolved = RefCell::new(0);
        let resolve = |_: &str| {
            *resolved.borrow_mut() += 1;
            Some(Secret::new(TOKEN.into(), None))
        };
        let calls = RefCell::new(0);
        let out = run(&mut ui, &env, &resolve, Some(&ok_test(&calls)), &o).unwrap();
        assert!(ui.asked("Run it now") && ui.said.iter().any(|l| l.contains("/bin/echo")));
        assert_eq!((*resolved.borrow(), *calls.borrow(), out.reference), (0, 0, None));
        assert!(env.calls().is_empty() && tree(&o.home) == before && !ui.asked(ASK_RATIFY));
    }

    /// AC-S1c "A reference instead of a token": no `secret_*` store, delete or read of a setup account; the resolver reads what the
    /// reference names for the test call, asserted on its own; the reference is written and ratified.
    #[test]
    fn spec_154_ac_s1c_a_reference_instead_of_a_token_makes_no_keychain_call() {
        let (_d, mut o) = ratified(Some(&with_old()));
        o.credential = Some("keychain:my-own-entry".into());
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Recorder::holding(&[(OLD_ACCOUNT, OLD)]) };
        let reads = RefCell::new(Vec::new());
        let resolve = |c: &str| {
            reads.borrow_mut().push(c.to_string());
            Some(Secret::new(TOKEN.into(), None))
        };
        let mut ui = Asks::new(&log, Answer::Yes);
        let out = run(&mut ui, &env, &resolve, Some(&|_: &Secret| Ok(passed())), &o).unwrap();
        assert!(out.ratified && !out.stored && ui.secrets_asked == 0);
        assert_eq!(*reads.borrow(), vec!["keychain:my-own-entry".to_string()]);
        assert_eq!(env.calls(), vec![format!("secret_delete {OLD_ACCOUNT}")], "only the earlier setup account, no longer named, is deleted");
        assert_eq!(served(&o.ws_dir).as_deref(), Some("keychain:my-own-entry"));
    }

    /// AC-S1c "Failure in step 7 or 8": a failure injected in step 7, and one in step 8, each leave config.toml as it was (or
    /// absent), the keychain holding the earlier entry (with one) or nothing (without), and the message names both states.
    #[test]
    fn spec_154_ac_s1c_a_failure_in_step_7_or_8_undoes_both() {
        let writes_then_fails = |p: &Path, t: &str| -> Result<(), String> {
            write_step(p, t)?;
            Err("the disk is full".into())
        };
        let apply_fails = |_: &delphi_core::registry_lock::RegistryLock, _: &Path, _: &Path, _: &str| -> Result<String, String> { Err("the lock could not be written".into()) };
        let cases: [(&str, Steps); 2] = [("step 7", Steps { write: &writes_then_fails, apply: &apply_step }), ("step 8", Steps { write: &write_step, apply: &apply_fails })];
        for (step, steps) in cases {
            for config in [Some(with_old()), None] {
                let (_d, o) = ratified(config.as_deref());
                let before = tree(&o.home);
                let log = Log::default();
                let env = if config.is_some() { Recorder { log: log.clone(), ..Recorder::holding(&[(OLD_ACCOUNT, OLD)]) } } else { Recorder { log: log.clone(), ..Default::default() } };
                let e = run_with(&CLAUDE, &mut Asks::new(&log, Answer::Yes), &env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o, &steps).unwrap_err().to_string();
                let after = tree(&o.home);
                assert_eq!(after.get("workspaces/w/config.toml"), before.get("workspaces/w/config.toml"), "{step} {config:?}");
                assert_eq!(after.get("workspaces/w/local/ratified.lock"), before.get("workspaces/w/local/ratified.lock"), "{step}: trust unchanged");
                let want: BTreeMap<String, String> = if config.is_some() { BTreeMap::from([(OLD_ACCOUNT.to_string(), OLD.to_string())]) } else { BTreeMap::new() };
                assert_eq!(*env.store.borrow(), want, "{step} {config:?}");
                assert!(e.contains(if config.is_some() { "config.toml is back as it was" } else { "config.toml is removed again" }) && e.contains("was deleted"), "{step}: {e}");
                assert_eq!(served(&o.ws_dir).as_deref(), config.as_ref().map(|_| format!("keychain:{OLD_ACCOUNT}")).as_deref());
            }
        }
    }

    /// AC-S1c "Each check fires on its own": a pending edit made during step 2 (the tester) refuses before the question; at step 5,
    /// drift in the pin only, and a file that goes from absent to empty, each stop before any keychain call.
    #[test]
    fn spec_154_ac_s1c_each_check_fires_on_its_own() {
        // Step 3: an edit during the test call.
        let (_d, o) = ratified(Some(CLAUDE_ONLY));
        let cfg = o.ws_dir.join("config.toml");
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Default::default() };
        let mut ui = Asks::new(&log, Answer::Yes);
        let edits = |_: &Secret| {
            std::fs::write(&cfg, format!("{CLAUDE_ONLY}[bridge.jobs]\npages = \"auto\"\n")).unwrap();
            Ok(passed())
        };
        let out = run(&mut ui, &env, &no_resolve, Some(&edits), &o).unwrap();
        assert!(!ui.asked(ASK_RATIFY) && env.calls().is_empty() && out.reference.is_none(), "{:?}", ui.said);
        // Step 5: the pin drifts (another ratified copy and pin), the file does not.
        let (_d, o) = ratified(Some(CLAUDE_ONLY));
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Default::default() };
        let mut ui = Asks::new(&log, Answer::Yes);
        let ws = o.ws_dir.clone();
        ui.before_answer = Some(Box::new(move || {
            let blocks = delphi_core::lock::access_blocks(&format!("{CLAUDE_ONLY}[bridge.jobs]\npages = \"off\"\n"));
            std::fs::write(ws.join("local/ratified").join(delphi_core::lock::CONFIG_COPY), &blocks).unwrap();
            let mut l = delphi_core::lock::read(&ws.join("local/ratified.lock")).unwrap();
            l.files.insert(delphi_core::lock::CONFIG_KEY.into(), delphi_core::lock::hash(blocks.as_bytes()));
            delphi_core::lock::write(&ws.join("local/ratified.lock"), &l).unwrap();
        }));
        let out = run(&mut ui, &env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o).unwrap();
        assert!(!out.ratified && env.calls().is_empty() && ui.said.iter().any(|l| l.contains("changed while you were answering")), "{:?}", ui.said);
        // Step 5: absent, then empty.
        let (_d, o) = ratified(None);
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Default::default() };
        let mut ui = Asks::new(&log, Answer::Yes);
        let c = o.ws_dir.join("config.toml");
        ui.before_answer = Some(Box::new(move || std::fs::write(&c, "").unwrap()));
        let out = run(&mut ui, &env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o).unwrap();
        assert!(!out.ratified && env.calls().is_empty() && std::fs::read(o.ws_dir.join("config.toml")).unwrap().is_empty());
    }

    /// AC-S1c "Pinned hash": the applier receives the pin computed in step 3 (the hash of the projection of the bytes written); a
    /// change to config.toml between steps 7 and 8 makes the real apply refuse, and both are undone.
    #[test]
    fn spec_154_ac_s1c_the_applier_gets_the_pin_of_step_3() {
        let (_d, o) = ratified(Some(CLAUDE_ONLY));
        let got = RefCell::new(None);
        let records = |l: &delphi_core::registry_lock::RegistryLock, h: &Path, w: &Path, pin: &str| {
            *got.borrow_mut() = Some(pin.to_string());
            apply_step(l, h, w, pin)
        };
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Default::default() };
        let out = run_with(&CLAUDE, &mut Asks::new(&log, Answer::Yes), &env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o, &Steps { write: &write_step, apply: &records }).unwrap();
        assert!(out.ratified);
        let written = std::fs::read_to_string(o.ws_dir.join("config.toml")).unwrap();
        assert_eq!(got.borrow().as_deref(), Some(delphi_core::lock::hash(delphi_core::lock::access_blocks(&written).as_bytes()).as_str()));
        // A change between steps 7 and 8.
        let (_d, o) = ratified(Some(CLAUDE_ONLY));
        let before = std::fs::read(o.ws_dir.join("config.toml")).unwrap();
        let then_edits = |p: &Path, t: &str| -> Result<(), String> {
            write_step(p, t)?;
            std::fs::write(p, format!("{t}[bridge.jobs]\npages = \"auto\"\n")).map_err(|e| e.to_string())
        };
        let log = Log::default();
        let env = Recorder { log: log.clone(), ..Default::default() };
        let e = run_with(&CLAUDE, &mut Asks::new(&log, Answer::Yes), &env, &no_resolve, Some(&|_: &Secret| Ok(passed())), &o, &Steps { write: &then_edits, apply: &apply_step }).unwrap_err().to_string();
        assert!(e.contains("changed after you reviewed it") && e.contains("config.toml is back as it was"), "{e}");
        assert_eq!(std::fs::read(o.ws_dir.join("config.toml")).unwrap(), before);
        assert!(env.store.borrow().is_empty());
    }
}
