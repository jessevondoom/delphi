//! The input contract of an approval (`specs/058` §24.14 item E3-6, slice E3-S2; §24.16 items 2 and 3 for the terminal and for
//! unverified lines).
//!
//! An answer is accepted only from an authenticated approval client, with input-origin evidence, bound to the exact rendered plan,
//! and consumed once.
//!
//! - **Clients** ([`ClientAuth`]): the app and `delphi chat` only, each with peer credentials and its per-session secret
//!   ([`SessionSecret`], never `Debug`-printed, never placed in an environment, argument or file). The app also needs the
//!   `answer` grant. A host session, an MCP call, a relay or a messenger channel is [`ClientKind::Unsupported`]: it may show a card
//!   and can never answer it.
//! - **Evidence** ([`Evidence`], [`tty_evidence`]): positive or absent. A terminal inside `tmux`, `screen`, a relay, with a paste,
//!   a pipe or no TTY of its own has no evidence, and never claims `typed`.
//! - **Forms** ([`admit`]): the bound card action takes `app_button` or `tty_key`; the words form takes an unpasted, uninserted
//!   `app_composer` line or `tty_line`.
//! - **The ledger** ([`Ledger`]): a card is pending with its hash, plan hash and deadline; [`Ledger::answer`] checks every item-5
//!   condition under one lock and returns a [`Token`] binding operator, workspace, mission, card, hashes, a nonce and the deadline;
//!   [`Ledger::consume`] spends it once and checks the plan hash again at the launch's start.
//! - **Typed words to the planner** ([`classify_line`], [`Derived`]): which lines are the operator's words, which are
//!   `origin: unverified` (§24.16 item 3), and how that origin travels with everything derived from a line.
//!
//! Not here: the display and payload types (E3-S3) and the reader's isolation (E3-S4). The app renderer's and the TTY reader's
//! capture of raw events feeds [`Evidence`]; the evidence is a fact the client reports and the daemon checks against the form.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What printed under a card where the terminal has no evidence (OD-E3-1 (a)).
pub const APPROVE_IN_APP: &str = "approve in the Delphi app";

/// The terminal's own focus guard, as `delphi chat` keeps it.
pub const FOCUS_GUARD: Duration = Duration::from_millis(300);

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A hash of text for the card, plan and edit bindings.
pub fn hash_text(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// `n` random bytes as hex, from the operating system. `None` when it cannot be had (then nothing is issued).
pub(crate) fn random_hex(n: usize) -> Option<String> {
    let mut buf = vec![0u8; n.min(256)];
    #[cfg(unix)]
    {
        // SAFETY: `buf` is a live, writable buffer of `buf.len()` (at most 256) bytes, which `getentropy` accepts.
        if unsafe { libc::getentropy(buf.as_mut_ptr().cast(), buf.len()) } != 0 {
            return None;
        }
    }
    #[cfg(not(unix))]
    {
        return None;
    }
    #[allow(unreachable_code)]
    Some(hex(&buf))
}

// ── clients ─────────────────────────────────────────────────────────────────

/// Who is asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientKind {
    /// The app, over the daemon's authenticated channel, on a paired key holding the `answer` grant.
    App,
    /// `delphi chat`, over the daemon socket.
    Chat,
    /// A host session, an MCP tool call, a relay, a messenger channel or anything else.
    Unsupported,
}

/// A per-session secret. It has no `Debug` text and no `Display`, so it cannot reach a log by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionSecret(String);

impl std::fmt::Debug for SessionSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionSecret(..)")
    }
}

impl SessionSecret {
    /// A fresh secret of 256 bits.
    pub fn generate() -> Option<Self> {
        random_hex(32).map(Self)
    }
    /// The secret as the holder presents it (the one place it leaves).
    pub fn reveal(&self) -> &str {
        &self.0
    }
    fn matches(&self, presented: &str) -> bool {
        !self.0.is_empty() && ct_eq(&self.0, presented)
    }
}

/// What a connection presents, as the daemon read it.
#[derive(Clone)]
pub struct Connection<'a> {
    pub kind: ClientKind,
    /// The peer's user id from the socket (peer credentials).
    pub peer_uid: u32,
    /// The secret the client presented.
    pub secret: &'a str,
    /// The app's paired key holds the `answer` grant (ignored for `delphi chat`).
    pub holds_answer: bool,
}

/// The presented secret is never printed.
impl std::fmt::Debug for Connection<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connection").field("kind", &self.kind).field("peer_uid", &self.peer_uid).field("secret", &"..").field("holds_answer", &self.holds_answer).finish()
    }
}

/// The daemon's side: its own user, the operator it serves and the secrets it issued.
#[derive(Debug)]
pub struct ClientAuth {
    daemon_uid: u32,
    operator: String,
    app: Option<SessionSecret>,
    chat: Option<SessionSecret>,
}

/// Proof that a client passed [`ClientAuth::authenticate`]. Its fields are private and only `authenticate` builds one, so no
/// caller can claim a kind or an operator; both come from the daemon's own state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authenticated {
    kind: ClientKind,
    operator: String,
}

impl Authenticated {
    pub fn kind(&self) -> ClientKind {
        self.kind
    }
    pub fn operator(&self) -> &str {
        &self.operator
    }
}

impl ClientAuth {
    pub fn new(daemon_uid: u32, operator: &str, app: Option<SessionSecret>, chat: Option<SessionSecret>) -> Self {
        Self { daemon_uid, operator: operator.to_string(), app, chat }
    }

    /// Peer credentials, the secret of its kind and (for the app) the `answer` grant. Anything else is unsupported.
    pub fn authenticate(&self, c: &Connection<'_>) -> Result<Authenticated, Refusal> {
        let secret = match c.kind {
            ClientKind::App => &self.app,
            ClientKind::Chat => &self.chat,
            ClientKind::Unsupported => return Err(Refusal::UnsupportedClient),
        };
        if c.peer_uid != self.daemon_uid {
            return Err(Refusal::NotAuthenticated);
        }
        match secret {
            Some(s) if s.matches(c.secret) => {}
            _ => return Err(Refusal::NotAuthenticated),
        }
        if c.kind == ClientKind::App && !c.holds_answer {
            return Err(Refusal::UnsupportedClient);
        }
        Ok(Authenticated { kind: c.kind, operator: self.operator.clone() })
    }
}

/// Where a secret must never appear (a scan test): a span's environment, arguments and files. Returns what leaked it.
pub fn secret_leaks(secret: &SessionSecret, env: &[(String, String)], args: &[String], files: &[(String, String)]) -> Vec<String> {
    let s = secret.reveal();
    let mut out = Vec::new();
    if s.is_empty() {
        return out;
    }
    out.extend(env.iter().filter(|(k, v)| v.contains(s) || k.contains(s)).map(|(k, _)| format!("env:{k}")));
    out.extend(args.iter().enumerate().filter(|(_, a)| a.contains(s)).map(|(i, _)| format!("arg:{i}")));
    out.extend(files.iter().filter(|(_, body)| body.contains(s)).map(|(p, _)| format!("file:{p}")));
    out
}

// ── evidence ────────────────────────────────────────────────────────────────

/// The origin record's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginKind {
    AppButton,
    AppComposer,
    TtyKey,
    TtyLine,
    /// `[y/N]` at the terminal: a bound action typed in `delphi chat`, vouched by the daemon's own checks (`specs/058` §27).
    TtyConfirm,
    /// `delphi run --on-card policy:<file>`: the headless run's own policy answered an Amber card of its own throwaway daemon. It is not
    /// a human's keystroke and never claims to be; it is accepted only for a plain `allow` of a non-Red card (`specs/058` §27, 092).
    RunPolicy,
}

impl OriginKind {
    pub fn as_str(self) -> &'static str {
        match self {
            OriginKind::AppButton => "app_button",
            OriginKind::AppComposer => "app_composer",
            OriginKind::TtyKey => "tty_key",
            OriginKind::TtyLine => "tty_line",
            OriginKind::TtyConfirm => "tty_confirm",
            OriginKind::RunPolicy => "run_policy",
        }
    }
}

/// Positive evidence of where an input came from. Absent evidence is `None` where it is used; a client never claims `typed`
/// without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evidence {
    pub kind: OriginKind,
    /// A paste: the composer's paste marker, or the terminal's bracketed paste.
    pub pasted: bool,
    /// Programmatic insertion or drop into the composer.
    pub inserted: bool,
    /// The reader could see a paste, so `pasted: false` means no paste. False on a cooked terminal line, where `pasted: false` only
    /// means none was seen. Recorded in the audit so the gap is never hidden.
    pub paste_observed: bool,
}

/// What the app's renderer saw of one input.
#[derive(Debug, Clone, Copy)]
pub struct AppInput {
    /// A real user event (`isTrusted`).
    pub is_trusted: bool,
    /// On the card's own button (`true`), or in the composer (`false`).
    pub on_card_button: bool,
    /// The card was shown before the input and the focus guard had passed.
    pub after_focus_guard: bool,
    /// The composer line was built from key events only.
    pub from_key_events: bool,
    pub pasted: bool,
    pub inserted: bool,
}

/// `app_button` or `app_composer` evidence from the renderer's report, or `None`.
pub fn app_evidence(i: &AppInput) -> Option<Evidence> {
    if !i.is_trusted {
        return None;
    }
    if i.on_card_button {
        return (i.after_focus_guard && !i.pasted && !i.inserted).then_some(Evidence { kind: OriginKind::AppButton, pasted: false, inserted: false, paste_observed: true });
    }
    // A composer line that was not built from key events is `inserted`, whatever else it says.
    Some(Evidence { kind: OriginKind::AppComposer, pasted: i.pasted, inserted: i.inserted || !i.from_key_events, paste_observed: true })
}

/// What `delphi chat` saw around one terminal input.
#[derive(Debug, Clone, Default)]
pub struct TtyProbe {
    /// Standard input is a terminal `delphi chat` opened itself (not a pipe, not inherited from a script).
    pub own_tty: bool,
    /// Raw mode for a key; a line read for `tty_line`.
    pub raw_key: bool,
    /// The card was printed before the input, and the input read past the focus guard.
    pub after_card_and_guard: bool,
    /// A paste marker (bracketed paste) was seen with this input.
    pub paste_marker: bool,
    /// The environment variables present (names only matter: `TMUX`, `STY`).
    pub env_names: Vec<String>,
    /// Names of ancestor processes (a multiplexer, `script`, `expect`).
    pub parent_names: Vec<String>,
    /// The whole ancestry was read, up to the init process. A failed, unparseable or depth-limited read leaves this `false`, and
    /// the terminal then has no evidence (fail closed).
    pub ancestry_known: bool,
    /// The reader can see a paste (bracketed paste in raw mode). A cooked line read cannot, so it has no paste evidence either way.
    pub paste_observable: bool,
    /// Accept a line whose paste cannot be observed (the plain line console's cooked read), recording `paste_observed: false`.
    /// Interim, pre-existing behaviour until E3-S2 part 2 puts that console in raw mode with bracketed paste (§24.14 E3-6 item 3);
    /// it is never set for a raw key (`tty_key`).
    pub tolerate_cooked_line: bool,
}

const RELAY_ENV: [&str; 6] = ["TMUX", "STY", "SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY", "ZELLIJ"];
const RELAY_PARENTS: [&str; 7] = ["tmux", "screen", "script", "expect", "byobu", "zellij", "sshd"];

impl TtyProbe {
    /// A detected multiplexer or relay: `TMUX`, `STY`, a terminal-multiplexer parent, a `script` or `expect` parent.
    pub fn relayed(&self) -> bool {
        self.env_names.iter().any(|n| RELAY_ENV.contains(&n.as_str()))
            || self.parent_names.iter().any(|p| {
                let base = p.rsplit('/').next().unwrap_or(p).trim_start_matches('-').to_ascii_lowercase();
                RELAY_PARENTS.iter().any(|r| base == *r || base.starts_with(&format!("{r}-")))
            })
    }
}

/// Why a terminal input has no evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoEvidence {
    NotOwnTty,
    Relayed,
    Pasted,
    TooSoon,
    /// A bound key needs a verified raw-key event; a line read is not one.
    NotRawKey,
    /// The process ancestry could not be read in full.
    UnknownAncestry,
    /// The reader cannot tell a paste from typing, so a line it read is not evidence of typing.
    PasteUnobservable,
}

/// `tty_confirm` evidence (`specs/058` §27): an own terminal, a known ancestry, no relay, read after the card and its guard. A cooked
/// read cannot see a paste, which §27.2 accepts for a bound action; the record says `paste_observed: false`.
pub fn tty_confirm_evidence(p: &TtyProbe) -> Result<Evidence, NoEvidence> {
    if !p.own_tty {
        return Err(NoEvidence::NotOwnTty);
    }
    if !p.ancestry_known {
        return Err(NoEvidence::UnknownAncestry);
    }
    if p.relayed() {
        return Err(NoEvidence::Relayed);
    }
    if !p.after_card_and_guard {
        return Err(NoEvidence::TooSoon);
    }
    Ok(Evidence { kind: OriginKind::TtyConfirm, pasted: false, inserted: false, paste_observed: p.paste_observable })
}

/// Terminal evidence (`tty_key` for a bound key, `tty_line` for a typed line), or why there is none.
pub fn tty_evidence(p: &TtyProbe, line: bool) -> Result<Evidence, NoEvidence> {
    if !p.own_tty {
        return Err(NoEvidence::NotOwnTty);
    }
    if !p.ancestry_known {
        return Err(NoEvidence::UnknownAncestry);
    }
    if p.relayed() {
        return Err(NoEvidence::Relayed);
    }
    if !p.paste_observable && !p.tolerate_cooked_line {
        return Err(NoEvidence::PasteUnobservable);
    }
    if p.paste_marker {
        return Err(NoEvidence::Pasted);
    }
    if !line && !p.paste_observable {
        return Err(NoEvidence::PasteUnobservable);
    }
    if !line && !p.raw_key {
        return Err(NoEvidence::NotRawKey);
    }
    if !p.after_card_and_guard {
        return Err(NoEvidence::TooSoon);
    }
    Ok(Evidence { kind: if line { OriginKind::TtyLine } else { OriginKind::TtyKey }, pasted: false, inserted: false, paste_observed: p.paste_observable })
}

impl NoEvidence {
    /// What the terminal prints. A relayed terminal points to the app; the others say why the input did not count.
    pub fn say(self) -> String {
        match self {
            NoEvidence::Relayed | NoEvidence::NotOwnTty | NoEvidence::UnknownAncestry | NoEvidence::NotRawKey | NoEvidence::PasteUnobservable => {
                format!("this terminal cannot show where an answer came from: {APPROVE_IN_APP}")
            }
            NoEvidence::Pasted => format!("a pasted answer approves nothing: {APPROVE_IN_APP}"),
            NoEvidence::TooSoon => format!("ignored: the answer was not read after the card and its guard were shown: {APPROVE_IN_APP}"),
        }
    }
}

// ── forms ───────────────────────────────────────────────────────────────────

/// The two ways to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// The app's button, or one key at `Proceed? [Y/n]`.
    BoundAction,
    /// "yes", "go", "yes <role>" typed as chat.
    Words,
}

impl OriginKind {
    /// A terminal origin (`tty_key` or `tty_line`).
    pub fn is_tty(self) -> bool {
        matches!(self, OriginKind::TtyKey | OriginKind::TtyLine | OriginKind::TtyConfirm)
    }
    /// Evidence belongs to one client: the app reports `app_*`, `delphi chat` reports `tty_*`. Anything else under that client's
    /// authentication is a claim it cannot make.
    pub fn fits(self, client: ClientKind) -> bool {
        match client {
            ClientKind::App => matches!(self, OriginKind::AppButton | OriginKind::AppComposer),
            ClientKind::Chat => matches!(self, OriginKind::TtyKey | OriginKind::TtyLine | OriginKind::TtyConfirm | OriginKind::RunPolicy),
            ClientKind::Unsupported => false,
        }
    }
}

/// Whether the evidence admits the form (E3-6 item 4) from this authenticated client. `None` evidence admits neither, and evidence
/// of the other client's kind is refused.
pub fn admit(form: Form, who: &Authenticated, ev: Option<Evidence>) -> Result<(), Refusal> {
    let Some(e) = ev else { return Err(Refusal::NoEvidence) };
    if !e.kind.fits(who.kind) {
        return Err(Refusal::WrongClient);
    }
    // strict sink: a terminal answer whose paste could not be observed is no evidence (the cooked-line tolerance is chat's alone)
    if e.kind.is_tty() && e.kind != OriginKind::TtyConfirm && !e.paste_observed {
        return Err(Refusal::PasteUnobserved);
    }
    let clean = !e.pasted && !e.inserted;
    let ok = match form {
        Form::BoundAction => clean && matches!(e.kind, OriginKind::AppButton | OriginKind::TtyKey | OriginKind::TtyConfirm | OriginKind::RunPolicy),
        Form::Words => clean && matches!(e.kind, OriginKind::AppComposer | OriginKind::TtyLine),
    };
    if ok {
        Ok(())
    } else if e.pasted || e.inserted {
        Err(Refusal::PastedOrInserted)
    } else {
        Err(Refusal::WrongForm)
    }
}

/// Why an answer was refused. Each says what to do next; none approves anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    UnsupportedClient,
    NotAuthenticated,
    NoEvidence,
    PastedOrInserted,
    WrongForm,
    /// No such pending card, or a newer card replaced it: nothing is approved and the card is asked again.
    Stale,
    HashMismatch,
    PlanMismatch,
    EditMismatch,
    /// A launch card takes no edit (§24.20.2 item 4): an answer that carries an edit hash is refused and nothing starts.
    EditOnLaunchCard,
    Expired,
    WrongWorkspace,
    /// The token was already consumed, or was never issued.
    Consumed,
    /// The plan hash at the launch differs from the one the token binds.
    PlanChanged,
    NoRandomness,
    /// The evidence is of the other client's kind (`tty_*` under the app, `app_*` under `delphi chat`).
    WrongClient,
    /// A terminal answer whose reader could not observe a paste: refused at the ledger.
    PasteUnobserved,
    /// The peer descends from a process Delphi launched (§27.3 item 4).
    SpanDescendant,
    /// Delphi launched something outside the sandbox in this home, or cannot say it did not.
    SandboxOff,
    /// A terminal yes may not raise trust or authority; the request is not one it may answer.
    ScopeRefused,
    /// The origin is not one a terminal can issue (`tty_key`, `tty_card_code`, anything unknown).
    OriginNotIssued,
    /// The token binds another action than the one being taken.
    ActionMismatch,
}

impl Refusal {
    /// The stable reason code of `specs/058` §27.3 item 6.
    pub fn code(&self) -> &'static str {
        match self {
            Refusal::UnsupportedClient | Refusal::NotAuthenticated | Refusal::WrongClient => "unsupported_client",
            Refusal::NoEvidence | Refusal::PastedOrInserted | Refusal::WrongForm | Refusal::PasteUnobserved => "no_terminal_evidence",
            Refusal::HashMismatch | Refusal::PlanMismatch | Refusal::PlanChanged | Refusal::EditMismatch => "plan_changed",
            Refusal::Stale | Refusal::Expired | Refusal::WrongWorkspace => "card_replaced",
            Refusal::Consumed => "card_resolved",
            Refusal::NoRandomness => "unsupported_client",
            Refusal::SpanDescendant => "span_descendant",
            Refusal::SandboxOff => "sandbox_off",
            Refusal::ScopeRefused | Refusal::ActionMismatch | Refusal::EditOnLaunchCard => "scope_refused",
            Refusal::OriginNotIssued => "origin_not_issued",
        }
    }

    pub fn say(&self) -> &'static str {
        match self {
            Refusal::UnsupportedClient => "this client cannot answer a card; it stays pending for the app or `delphi chat`",
            Refusal::NotAuthenticated => "the client is not authenticated",
            Refusal::NoEvidence => "there is no evidence where this input came from; approve in the Delphi app",
            Refusal::PastedOrInserted => "a pasted or inserted answer approves nothing; use the card's button or type it",
            Refusal::WrongForm => "this input is not an answer in that form; see the card",
            Refusal::Stale => "that card is not the one pending; nothing was approved, and the new card is asked again",
            Refusal::HashMismatch => "the card changed since it was shown; nothing was approved",
            Refusal::PlanMismatch => "the plan changed since it was shown; nothing was approved",
            Refusal::EditMismatch => "the edit does not match its hash; nothing was approved",
            Refusal::EditOnLaunchCard => "a launch card takes no edit; nothing was approved",
            Refusal::Expired => "the card's time ran out; nothing was approved",
            Refusal::WrongWorkspace => "the card belongs to another workspace; nothing was approved",
            Refusal::Consumed => "that approval was already used",
            Refusal::PlanChanged => "the plan changed after it was approved; nothing starts",
            Refusal::NoRandomness => "no randomness for an approval token; nothing was approved",
            Refusal::PasteUnobserved => "this terminal could not show whether the answer was pasted; approve in the Delphi app",
            Refusal::WrongClient => "this input's evidence does not belong to the client that sent it; approve in the Delphi app",
            Refusal::SpanDescendant => "this client runs inside a span Delphi launched; approve in the Delphi app",
            Refusal::SandboxOff => "something Delphi launched outside the sandbox is still running, so a terminal yes is off until it exits; approve in the Delphi app",
            Refusal::ScopeRefused => "a terminal yes does not cover this; approve in the Delphi app",
            Refusal::OriginNotIssued => "that origin is not one a terminal issues; approve in the Delphi app",
            Refusal::ActionMismatch => "the approval was for another action; nothing starts",
        }
    }
}

// ── the ledger ──────────────────────────────────────────────────────────────

/// A card waiting for an answer.
#[derive(Debug, Clone)]
pub struct PendingCard {
    pub card_id: String,
    pub card_hash: String,
    /// E3-1's plan hash of the plan the card renders.
    pub plan_hash: String,
    pub workspace: String,
    pub mission: String,
    pub deadline: Instant,
    /// A fresh daemon-issued nonce for this raising of the card. [`Ledger::raise`] sets it (whatever the caller put here) and hands
    /// it to the client with the card; an answer must echo it, so an answer to an earlier raising of the same id and hashes is
    /// stale.
    pub instance: String,
}

/// What the client captured at input, from what it rendered (E3-6 item 2). The operator is not here: it comes from the
/// authenticated client's daemon-side state.
#[derive(Debug, Clone)]
pub struct Submission {
    pub workspace: String,
    pub card_id: String,
    pub card_hash: String,
    pub plan_hash: String,
    /// The card instance the client rendered ([`PendingCard::instance`]).
    pub instance: String,
    /// The edited objective, and its hash as the client computed it. `None` when there was no edit.
    pub edit: Option<(String, String)>,
    pub form: Form,
    pub evidence: Option<Evidence>,
}

/// What one approval allows: this action once, similar ones, or the rest of the session. A token binds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Once,
    Similar,
    Session,
}

/// What an answer produces (E3-6 item 5). It is consumed once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub operator: String,
    pub client: ClientKind,
    pub origin: OriginKind,
    /// Whether the reader could see a paste (false: a cooked terminal line).
    pub paste_observed: bool,
    pub workspace: String,
    pub mission: String,
    pub card_id: String,
    pub card_hash: String,
    pub plan_hash: String,
    pub instance: String,
    pub edit_hash: Option<String>,
    pub nonce: String,
    pub action: Action,
    pub deadline: Instant,
    /// The edited objective: stored with the answer that commits and nowhere else (E3-5).
    pub edit: Option<String>,
}

#[derive(Default)]
struct State {
    pending: HashMap<String, PendingCard>,
    /// Nonces issued and not yet consumed, with their token.
    live: HashMap<String, Token>,
    spent: std::collections::HashSet<String>,
}

/// The daemon's record of pending cards and issued tokens. One lock, so of two answers exactly one commits.
#[derive(Default)]
pub struct Ledger {
    state: Mutex<State>,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Raise a card and return its instance nonce. A card with the same workspace and mission already pending, or the same id, is
    /// **replaced**: an answer captured against the earlier raising is then stale and approves neither, even when the id and the
    /// hashes are the same. Live tokens of the replaced card are voided.
    pub fn raise(&self, mut card: PendingCard) -> Result<String, Refusal> {
        card.instance = random_hex(16).ok_or(Refusal::NoRandomness)?;
        let mut st = self.state.lock().unwrap();
        let same = |w: &str, m: &str, id: &str| (w == card.workspace && m == card.mission) || id == card.card_id;
        st.pending.retain(|_, p| !same(&p.workspace, &p.mission, &p.card_id));
        st.live.retain(|_, t| !same(&t.workspace, &t.mission, &t.card_id));
        let instance = card.instance.clone();
        st.pending.insert(card.card_id.clone(), card);
        Ok(instance)
    }

    /// Whether a card is still pending.
    pub fn is_pending(&self, card_id: &str) -> bool {
        self.state.lock().unwrap().pending.contains_key(card_id)
    }

    /// The instance nonce of a pending card: what the card shows the client, which must echo it in its answer.
    pub fn instance_of(&self, card_id: &str) -> Option<String> {
        self.state.lock().unwrap().pending.get(card_id).map(|c| c.instance.clone())
    }

    /// A card that ended another way (denied, timed out, taken back) is no longer answerable, and its live tokens are void.
    pub fn withdraw(&self, card_id: &str) {
        let mut st = self.state.lock().unwrap();
        st.pending.remove(card_id);
        st.live.retain(|_, t| t.card_id != card_id);
    }

    /// Check every condition of E3-6 item 5, and issue the token. `who` is the proof from [`ClientAuth::authenticate`]; the operator
    /// and the client kind in the token come from it.
    pub fn answer(&self, who: &Authenticated, s: &Submission, now: Instant) -> Result<Token, Refusal> {
        self.answer_for(who, s, Action::Once, now)
    }

    /// [`Ledger::answer`], binding the token to one action.
    pub fn answer_for(&self, who: &Authenticated, s: &Submission, action: Action, now: Instant) -> Result<Token, Refusal> {
        admit(s.form, who, s.evidence)?;
        let ev = s.evidence.expect("admit refused a missing evidence");
        let (origin, paste_observed) = (ev.kind, ev.paste_observed);
        let mut st = self.state.lock().unwrap();
        let Some(card) = st.pending.get(&s.card_id).cloned() else { return Err(Refusal::Stale) };
        if !ct_eq(&card.instance, &s.instance) {
            return Err(Refusal::Stale);
        }
        if card.workspace != s.workspace {
            return Err(Refusal::WrongWorkspace);
        }
        if now >= card.deadline {
            st.pending.remove(&s.card_id);
            return Err(Refusal::Expired);
        }
        if card.card_hash != s.card_hash {
            return Err(Refusal::HashMismatch);
        }
        if card.plan_hash != s.plan_hash {
            return Err(Refusal::PlanMismatch);
        }
        let (edit, edit_hash) = match &s.edit {
            Some((text, h)) if ct_eq(&hash_text(text), h) => (Some(text.clone()), Some(h.clone())),
            Some(_) => return Err(Refusal::EditMismatch),
            None => (None, None),
        };
        let nonce = random_hex(16).ok_or(Refusal::NoRandomness)?;
        st.pending.remove(&s.card_id);
        let token = Token {
            operator: who.operator.clone(),
            client: who.kind,
            origin,
            paste_observed,
            workspace: card.workspace,
            mission: card.mission,
            card_id: card.card_id,
            card_hash: card.card_hash,
            plan_hash: card.plan_hash,
            instance: card.instance,
            edit_hash,
            nonce: nonce.clone(),
            action,
            deadline: card.deadline,
            edit,
        };
        st.live.insert(nonce, token.clone());
        Ok(token)
    }

    /// Spend a token, once, at the launch's start; the plan hash is validated again there (E3-1 item 5). A losing or repeated
    /// use stores nothing and starts nothing.
    pub fn consume(&self, token: &Token, plan_hash_at_start: &str, now: Instant) -> Result<Token, Refusal> {
        self.consume_action(token, plan_hash_at_start, Action::Once, now)
    }

    /// [`Ledger::consume`] for the action being taken. A token of another action is refused and spent: it cannot be tried again.
    pub fn consume_action(&self, token: &Token, plan_hash_at_start: &str, action: Action, now: Instant) -> Result<Token, Refusal> {
        let mut st = self.state.lock().unwrap();
        let Some(live) = st.live.get(&token.nonce) else {
            return Err(Refusal::Consumed);
        };
        if live != token {
            return Err(Refusal::Consumed);
        }
        if live.action != action {
            st.live.remove(&token.nonce);
            st.spent.insert(token.nonce.clone());
            return Err(Refusal::ActionMismatch);
        }
        if now >= live.deadline {
            st.live.remove(&token.nonce);
            return Err(Refusal::Expired);
        }
        if live.plan_hash != plan_hash_at_start {
            // A changed plan voids the approval: it is spent, so it cannot be tried again against another plan.
            st.live.remove(&token.nonce);
            st.spent.insert(token.nonce.clone());
            return Err(Refusal::PlanChanged);
        }
        let t = st.live.remove(&token.nonce).expect("checked above");
        st.spent.insert(token.nonce.clone());
        Ok(t)
    }

    /// The audit record of an answer: who (the daemon's operator), through which client kind, with which origin evidence, and the
    /// ids and hashes. Never a secret and never the edit's text.
    pub fn record(t: &Token) -> Value {
        let client = match t.client {
            ClientKind::App => "app",
            ClientKind::Chat => "chat",
            ClientKind::Unsupported => "unsupported",
        };
        json!({"operator": t.operator, "client": client, "origin": t.origin.as_str(), "paste_observed": t.paste_observed, "card_id": t.card_id, "card_hash": t.card_hash, "plan_hash": t.plan_hash, "instance": t.instance, "edit_hash": t.edit_hash, "workspace": t.workspace, "mission": t.mission, "nonce": t.nonce, "action": match t.action { Action::Once => "once", Action::Similar => "similar", Action::Session => "session" }})
    }
}

// ── the operator's typed words ──────────────────────────────────────────────

/// What a chat line is, for planning and for authority (E3-6 item 6; §24.16 item 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineOrigin {
    /// From an authenticated client with `app_composer` or `tty_line` evidence. A `pasted` line sent from the composer still plans
    /// as the operator's words (standing words) and never answers, raises or matches a standing entry.
    Words { pasted: bool },
    /// Anything else: an unsupported client, an inserted, piped or relayed line, or a terminal line without `tty_line` evidence.
    Unverified,
}

/// Classify a line.
pub fn classify_line(who: &Result<Authenticated, Refusal>, ev: Option<Evidence>) -> LineOrigin {
    match (who, ev) {
        (Ok(w), Some(e)) if e.kind.fits(w.kind) && !e.inserted && !(e.kind.is_tty() && !e.paste_observed) && matches!(e.kind, OriginKind::AppComposer | OriginKind::TtyLine) => LineOrigin::Words { pasted: e.pasted },
        _ => LineOrigin::Unverified,
    }
}

impl LineOrigin {
    /// The operator's words for E4 item 4's trusted planner: never an unverified line, and never a pasted one in this reading.
    pub fn reaches_trusted_planner(self) -> bool {
        matches!(self, LineOrigin::Words { .. })
    }
    /// May the line answer a card, edit's binding, raise trust or match a standing entry? Only an unpasted line of words.
    pub fn may_authorize(self) -> bool {
        matches!(self, LineOrigin::Words { pasted: false })
    }
    /// What the plan records.
    pub fn label(self) -> &'static str {
        match self {
            LineOrigin::Words { .. } => "operator",
            LineOrigin::Unverified => "unverified",
        }
    }
}

/// The origin carried by everything derived from a line: a plan, a card, a child span, a result, a display row, a note, a summary,
/// restored context. It is separate from E4's trust-entry lineage. Missing provenance is `Unverified`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Derived {
    origin: Option<LineOrigin>,
}

impl Derived {
    /// Provenance that was not recorded: never admits trust or a standing match.
    pub fn unknown() -> Self {
        Self { origin: None }
    }
    /// A trusted root: a line from an authenticated client with evidence that fits it (§24.16 item 3). The only way to a verified
    /// origin; there is no constructor from a bare [`LineOrigin`].
    pub fn from_line(who: &Result<Authenticated, Refusal>, ev: Option<Evidence>) -> Self {
        Self { origin: Some(classify_line(who, ev)) }
    }
    /// A line known to be unverified.
    pub fn unverified() -> Self {
        Self { origin: Some(LineOrigin::Unverified) }
    }
    /// Derive from every parent: unverified if any parent is unverified or unknown, and **unknown when there are no parents** (a
    /// derivation with no recorded ancestry has no verified source).
    pub fn from_parents(parents: &[Derived]) -> Self {
        let Some((first, rest)) = parents.split_first() else { return Derived::unknown() };
        let mut out = *first;
        for p in rest {
            out = match (out.origin, p.origin) {
                (None, _) | (_, None) => Derived::unknown(),
                (Some(LineOrigin::Unverified), _) | (_, Some(LineOrigin::Unverified)) => Derived::unverified(),
                (Some(LineOrigin::Words { pasted: a }), Some(LineOrigin::Words { pasted: b })) => Self { origin: Some(LineOrigin::Words { pasted: a || b }) },
            };
        }
        out
    }
    /// Unverified or unknown: it never enters the trusted planner, raises trust or matches a standing entry.
    pub fn is_unverified(self) -> bool {
        !matches!(self.origin, Some(LineOrigin::Words { .. }))
    }
    pub fn label(self) -> &'static str {
        self.origin.map_or("unverified", LineOrigin::label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UID: u32 = 501;

    fn auth() -> (ClientAuth, SessionSecret, SessionSecret) {
        let (a, c) = (SessionSecret::generate().unwrap(), SessionSecret::generate().unwrap());
        (ClientAuth::new(UID, "op", Some(a.clone()), Some(c.clone())), a, c)
    }

    fn app_ok(a: &ClientAuth, s: &SessionSecret) -> Authenticated {
        a.authenticate(&Connection { kind: ClientKind::App, peer_uid: UID, secret: s.reveal(), holds_answer: true }).unwrap()
    }

    fn chat_ok(a: &ClientAuth, s: &SessionSecret) -> Authenticated {
        a.authenticate(&Connection { kind: ClientKind::Chat, peer_uid: UID, secret: s.reveal(), holds_answer: false }).unwrap()
    }

    fn button() -> Option<Evidence> {
        Some(Evidence { kind: OriginKind::AppButton, pasted: false, inserted: false, paste_observed: true })
    }

    fn card(id: &str, plan: &str, now: Instant) -> PendingCard {
        PendingCard { card_id: id.into(), card_hash: hash_text(&format!("card {id} {plan}")), plan_hash: plan.into(), workspace: "ws".into(), mission: "m1".into(), deadline: now + Duration::from_secs(60), instance: String::new() }
    }

    /// Raise `c` and return it as the daemon holds it, with the instance it issued.
    fn raised(l: &Ledger, c: &PendingCard) -> PendingCard {
        PendingCard { instance: l.raise(c.clone()).unwrap(), ..c.clone() }
    }

    fn sub(c: &PendingCard, ev: Option<Evidence>, form: Form) -> Submission {
        Submission { workspace: c.workspace.clone(), card_id: c.card_id.clone(), card_hash: c.card_hash.clone(), plan_hash: c.plan_hash.clone(), instance: c.instance.clone(), edit: None, form, evidence: ev }
    }

    #[test]
    fn only_the_app_with_answer_and_chat_authenticate() {
        let (a, app, chat) = auth();
        assert_eq!(app_ok(&a, &app).kind(), ClientKind::App);
        assert_eq!(app_ok(&a, &app).operator(), "op", "the operator is the daemon's");
        let ok = |kind, uid, secret: &str, ans| a.authenticate(&Connection { kind, peer_uid: uid, secret, holds_answer: ans });
        assert_eq!(ok(ClientKind::Chat, UID, chat.reveal(), false).unwrap().kind(), ClientKind::Chat);
        // a client without `answer`, or one that is neither, cannot answer
        assert_eq!(ok(ClientKind::App, UID, app.reveal(), false), Err(Refusal::UnsupportedClient));
        assert_eq!(ok(ClientKind::Unsupported, UID, app.reveal(), true), Err(Refusal::UnsupportedClient));
        // wrong peer, wrong or the other client's secret
        assert_eq!(ok(ClientKind::App, UID + 1, app.reveal(), true), Err(Refusal::NotAuthenticated));
        assert_eq!(ok(ClientKind::App, UID, chat.reveal(), true), Err(Refusal::NotAuthenticated));
        assert_eq!(ok(ClientKind::Chat, UID, "", true), Err(Refusal::NotAuthenticated));
        assert!(!format!("{app:?}").contains(app.reveal()), "a secret is never printed");
        // nor does the connection wrapper print the secret it carries, or the auth state that holds the secrets
        let c = Connection { kind: ClientKind::App, peer_uid: UID, secret: app.reveal(), holds_answer: true };
        assert!(!format!("{c:?}").contains(app.reveal()) && !format!("{a:?}").contains(app.reveal()) && !format!("{a:?}").contains(chat.reveal()));
    }

    #[test]
    fn a_secret_scan_finds_a_leak_and_clean_runs_pass() {
        let (_, app, _) = auth();
        let env = vec![("PATH".to_string(), "/bin".to_string())];
        assert!(secret_leaks(&app, &env, &["--x".into()], &[("a".into(), "nothing".into())]).is_empty());
        let leaked = secret_leaks(&app, &[("K".into(), format!("v{}", app.reveal()))], &[format!("--t={}", app.reveal())], &[("f".into(), app.reveal().into())]);
        assert_eq!(leaked, ["env:K", "arg:0", "file:f"]);
    }

    #[test]
    fn app_evidence_needs_a_trusted_event_after_the_guard() {
        let base = AppInput { is_trusted: true, on_card_button: true, after_focus_guard: true, from_key_events: true, pasted: false, inserted: false };
        assert_eq!(app_evidence(&base).unwrap().kind, OriginKind::AppButton);
        assert!(app_evidence(&AppInput { is_trusted: false, ..base }).is_none(), "a script's click is no evidence");
        assert!(app_evidence(&AppInput { after_focus_guard: false, ..base }).is_none());
        let line = AppInput { on_card_button: false, ..base };
        assert_eq!(app_evidence(&line).unwrap(), Evidence { kind: OriginKind::AppComposer, pasted: false, inserted: false, paste_observed: true });
        assert!(app_evidence(&AppInput { from_key_events: false, ..line }).unwrap().inserted);
        assert!(app_evidence(&AppInput { pasted: true, ..line }).unwrap().pasted);
    }

    #[test]
    fn terminal_evidence_is_positive_or_absent() {
        let ok = TtyProbe { own_tty: true, raw_key: true, after_card_and_guard: true, ancestry_known: true, paste_observable: true, ..Default::default() };
        assert_eq!(tty_evidence(&ok, false).unwrap().kind, OriginKind::TtyKey);
        assert_eq!(tty_evidence(&ok, true).unwrap().kind, OriginKind::TtyLine);
        assert_eq!(tty_evidence(&TtyProbe { own_tty: false, ..ok.clone() }, false), Err(NoEvidence::NotOwnTty));
        assert_eq!(tty_evidence(&TtyProbe { paste_marker: true, ..ok.clone() }, false), Err(NoEvidence::Pasted));
        assert_eq!(tty_evidence(&TtyProbe { after_card_and_guard: false, ..ok.clone() }, true), Err(NoEvidence::TooSoon));
        // a bound key needs a verified raw-key event; a line read is not one, but is still a line
        assert_eq!(tty_evidence(&TtyProbe { raw_key: false, ..ok.clone() }, false), Err(NoEvidence::NotRawKey));
        assert_eq!(tty_evidence(&TtyProbe { raw_key: false, ..ok.clone() }, true).unwrap().kind, OriginKind::TtyLine);
        // an ancestry that was not read in full is no evidence, whatever else is clean
        for line in [false, true] {
            let e = tty_evidence(&TtyProbe { ancestry_known: false, ..ok.clone() }, line);
            assert_eq!(e, Err(NoEvidence::UnknownAncestry));
        }
        assert_eq!(tty_evidence(&TtyProbe { own_tty: true, raw_key: true, after_card_and_guard: true, ..Default::default() }, true), Err(NoEvidence::UnknownAncestry), "the default fails closed");
        assert!(NoEvidence::UnknownAncestry.say().contains(APPROVE_IN_APP));
        // the plain line console's cooked line is tolerated for now (E3-S2 part 2 removes this), recorded as unobserved, never for a key
        let cooked = TtyProbe { paste_observable: false, tolerate_cooked_line: true, ..ok.clone() };
        assert!(!tty_evidence(&cooked, true).unwrap().paste_observed);
        assert_eq!(tty_evidence(&cooked, false), Err(NoEvidence::PasteUnobservable), "a raw key is always observed");
        assert!(tty_evidence(&ok, true).unwrap().paste_observed);
        assert_eq!(tty_evidence(&TtyProbe { paste_marker: true, ..cooked }, true), Err(NoEvidence::Pasted));
        // a reader that cannot see a paste gives no evidence; a seen paste, or a line not read after the guard, says to use the app
        assert_eq!(tty_evidence(&TtyProbe { paste_observable: false, ..ok.clone() }, true), Err(NoEvidence::PasteUnobservable));
        for n in [NoEvidence::PasteUnobservable, NoEvidence::Pasted, NoEvidence::TooSoon] {
            assert!(n.say().contains(APPROVE_IN_APP), "{n:?}");
        }
        for env in ["TMUX", "STY"] {
            let p = TtyProbe { env_names: vec![env.into()], ..ok.clone() };
            assert_eq!(tty_evidence(&p, false), Err(NoEvidence::Relayed));
            assert!(NoEvidence::Relayed.say().contains(APPROVE_IN_APP));
        }
        for parent in ["tmux", "/usr/bin/screen", "-script", "expect", "tmux-server"] {
            assert_eq!(tty_evidence(&TtyProbe { parent_names: vec![parent.into()], ..ok.clone() }, true), Err(NoEvidence::Relayed), "{parent}");
        }
        assert!(tty_evidence(&TtyProbe { parent_names: vec!["zsh".into(), "Terminal".into(), "screenshot".into()], ..ok }, true).is_ok());
    }

    #[test]
    fn each_form_takes_its_own_evidence() {
        let (a, app, chat) = auth();
        let (app, chat) = (app_ok(&a, &app), chat_ok(&a, &chat));
        let e = |kind, pasted, inserted| Some(Evidence { kind, pasted, inserted, paste_observed: true });
        use OriginKind::*;
        assert_eq!(admit(Form::BoundAction, &app, e(AppButton, false, false)), Ok(()));
        assert_eq!(admit(Form::BoundAction, &chat, e(TtyKey, false, false)), Ok(()));
        assert_eq!(admit(Form::BoundAction, &chat, e(TtyLine, false, false)), Err(Refusal::WrongForm));
        assert_eq!(admit(Form::BoundAction, &chat, e(TtyKey, true, false)), Err(Refusal::PastedOrInserted), "a pasted key approves nothing");
        assert_eq!(admit(Form::Words, &app, e(AppComposer, false, false)), Ok(()));
        assert_eq!(admit(Form::Words, &chat, e(TtyLine, false, false)), Ok(()));
        assert_eq!(admit(Form::Words, &app, e(AppComposer, true, false)), Err(Refusal::PastedOrInserted));
        assert_eq!(admit(Form::Words, &app, e(AppComposer, false, true)), Err(Refusal::PastedOrInserted));
        assert_eq!(admit(Form::Words, &app, e(AppButton, false, false)), Err(Refusal::WrongForm));
        assert_eq!(admit(Form::Words, &app, None), Err(Refusal::NoEvidence));
        assert_eq!(admit(Form::BoundAction, &chat, None), Err(Refusal::NoEvidence), "a multiplexer has no evidence: neither form approves");
        // evidence belongs to the client that sent it
        assert_eq!(admit(Form::Words, &app, e(TtyLine, false, false)), Err(Refusal::WrongClient), "tty evidence under app auth");
        assert_eq!(admit(Form::BoundAction, &app, e(TtyKey, false, false)), Err(Refusal::WrongClient));
        assert_eq!(admit(Form::BoundAction, &chat, e(AppButton, false, false)), Err(Refusal::WrongClient), "app evidence under chat auth");
        assert_eq!(admit(Form::Words, &chat, e(AppComposer, false, false)), Err(Refusal::WrongClient));
        // strict sinks: a terminal answer whose paste was not observed is refused, here and as words
        let cooked = |kind| Some(Evidence { kind, pasted: false, inserted: false, paste_observed: false });
        assert_eq!(admit(Form::Words, &chat, cooked(TtyLine)), Err(Refusal::PasteUnobserved));
        assert_eq!(admit(Form::BoundAction, &chat, cooked(TtyKey)), Err(Refusal::PasteUnobserved));
        assert_eq!(classify_line(&Ok(chat.clone()), cooked(TtyLine)), LineOrigin::Unverified, "an unobserved paste is no words");
        assert!(Refusal::PasteUnobserved.say().contains(APPROVE_IN_APP));
    }

    /// AC-A15-1: a token binds one action, and is used once.
    #[test]
    fn a_token_is_for_one_action_and_a_tty_confirm_is_recorded_as_one() {
        let (a, _, chat) = auth();
        let (l, now) = (Ledger::new(), Instant::now());
        let ev = Some(Evidence { kind: OriginKind::TtyConfirm, pasted: false, inserted: false, paste_observed: false });
        let who = chat_ok(&a, &chat);
        let c = raised(&l, &card("c1", "plan-a", now));
        let t = l.answer_for(&who, &sub(&c, ev, Form::BoundAction), Action::Once, now).unwrap();
        assert_eq!(l.consume_action(&t, "plan-a", Action::Session, now), Err(Refusal::ActionMismatch), "a token for once presented for session");
        assert_eq!(l.consume_action(&t, "plan-a", Action::Once, now), Err(Refusal::Consumed), "and it is spent by the refusal");
        let c = raised(&l, &card("c2", "plan-a", now));
        let t = l.answer_for(&who, &sub(&c, ev, Form::BoundAction), Action::Session, now).unwrap();
        let rec = Ledger::record(&t);
        assert_eq!((rec["origin"].as_str(), rec["action"].as_str(), rec["paste_observed"].as_bool()), (Some("tty_confirm"), Some("session"), Some(false)));
        assert!(l.consume_action(&t, "plan-a", Action::Session, now).is_ok());
        assert_eq!(l.consume_action(&t, "plan-a", Action::Session, now), Err(Refusal::Consumed), "the second use");
        assert_eq!(Refusal::SandboxOff.code(), "sandbox_off");
        assert_eq!(admit(Form::Words, &who, ev), Err(Refusal::WrongForm), "tty_confirm is a bound action, never words");
    }

    #[test]
    fn a_bound_answer_gives_one_token_consumed_once() {
        let (a, app, _) = auth();
        let (l, now) = (Ledger::new(), Instant::now());
        let c = raised(&l, &card("c1", "plan-a", now));
        let t = l.answer(&app_ok(&a, &app), &sub(&c, button(), Form::BoundAction), now).unwrap();
        assert_eq!((t.plan_hash.as_str(), t.workspace.as_str(), t.mission.as_str()), ("plan-a", "ws", "m1"));
        assert!(!l.is_pending("c1"));
        assert_eq!(l.answer(&app_ok(&a, &app), &sub(&c, button(), Form::BoundAction), now), Err(Refusal::Stale), "a second answer finds no card");
        assert!(l.consume(&t, "plan-a", now).is_ok());
        assert_eq!(l.consume(&t, "plan-a", now), Err(Refusal::Consumed), "replayed");
    }

    #[test]
    fn a_reissued_card_refuses_an_answer_to_the_earlier_raising() {
        let (a, app, _) = auth();
        let (l, now) = (Ledger::new(), Instant::now());
        let first = raised(&l, &card("c", "plan-a", now));
        // the same id, hashes and plan, raised again with a later deadline
        let mut again = card("c", "plan-a", now);
        again.deadline = now + Duration::from_secs(600);
        let second = raised(&l, &again);
        assert_ne!(first.instance, second.instance, "each raising has its own instance");
        assert_eq!(l.answer(&app_ok(&a, &app), &sub(&first, button(), Form::BoundAction), now), Err(Refusal::Stale), "the old answer is refused");
        assert!(l.is_pending("c"), "the new card is still asked");
        let t = l.answer(&app_ok(&a, &app), &sub(&second, button(), Form::BoundAction), now).unwrap();
        // a token of the replaced raising cannot be spent either
        let third = raised(&l, &card("c", "plan-a", now));
        assert_ne!(third.instance, t.instance);
        assert_eq!(l.consume(&t, "plan-a", now), Err(Refusal::Consumed), "the earlier token was voided by the reissue");
    }

    #[test]
    fn a_stale_answer_approves_neither_card() {
        let (a, app, _) = auth();
        let (l, now) = (Ledger::new(), Instant::now());
        let (x, y) = (raised(&l, &card("x", "plan-x", now)), raised(&l, &card("y", "plan-y", now)));
        assert_eq!(l.answer(&app_ok(&a, &app), &sub(&x, button(), Form::BoundAction), now), Err(Refusal::Stale));
        assert!(l.is_pending("y"), "card Y is still asked");
        // a yes captured against X cannot be carried onto Y
        let mut cross = sub(&x, button(), Form::BoundAction);
        cross.card_id = "y".into();
        assert_eq!(l.answer(&app_ok(&a, &app), &cross, now), Err(Refusal::Stale), "X's instance is not Y's");
        cross.instance = y.instance.clone();
        assert_eq!(l.answer(&app_ok(&a, &app), &cross, now), Err(Refusal::HashMismatch));
        assert!(l.is_pending("y"));
    }

    #[test]
    fn plan_edit_workspace_deadline_and_client_are_each_checked() {
        let (a, app, _) = auth();
        let (l, now) = (Ledger::new(), Instant::now());
        let c = raised(&l, &card("c", "plan-a", now));
        let mut s = sub(&c, button(), Form::BoundAction);
        s.plan_hash = "plan-b".into();
        assert_eq!(l.answer(&app_ok(&a, &app), &s, now), Err(Refusal::PlanMismatch));
        let mut s = sub(&c, button(), Form::BoundAction);
        s.edit = Some(("edited objective".into(), hash_text("another text")));
        assert_eq!(l.answer(&app_ok(&a, &app), &s, now), Err(Refusal::EditMismatch));
        let mut s = sub(&c, button(), Form::BoundAction);
        s.workspace = "other".into();
        assert_eq!(l.answer(&app_ok(&a, &app), &s, now), Err(Refusal::WrongWorkspace));
        let s = sub(&c, button(), Form::BoundAction);
        let nobody = a.authenticate(&Connection { kind: ClientKind::Unsupported, peer_uid: UID, secret: "", holds_answer: true });
        assert_eq!(nobody, Err(Refusal::UnsupportedClient), "an unsupported client gets no proof to answer with");
        assert!(l.is_pending("c"), "a refused answer leaves the card pending for a supported client");
        assert_eq!(l.answer(&app_ok(&a, &app), &s, now + Duration::from_secs(61)), Err(Refusal::Expired));
        assert!(!l.is_pending("c"));
    }

    #[test]
    fn an_edit_travels_with_the_answer_that_commits() {
        let (a, app, _) = auth();
        let (l, now) = (Ledger::new(), Instant::now());
        let c = raised(&l, &card("c", "p", now));
        let mut s = sub(&c, button(), Form::BoundAction);
        s.edit = Some(("my objective".into(), hash_text("my objective")));
        let t = l.answer(&app_ok(&a, &app), &s, now).unwrap();
        assert_eq!((t.edit.as_deref(), t.edit_hash.as_deref()), (Some("my objective"), Some(hash_text("my objective").as_str())));
        let rec = Ledger::record(&t).to_string();
        assert!(!rec.contains("my objective"), "the log carries hashes, not the text");
        assert!(!rec.contains(app.reveal()), "and no secret");
        assert_eq!(Ledger::record(&t)["paste_observed"], true);
        // the audit names the daemon's operator, the client kind and the origin
        assert_eq!((t.operator.as_str(), Ledger::record(&t)["client"].as_str(), Ledger::record(&t)["origin"].as_str()), ("op", Some("app"), Some("app_button")));
    }

    #[test]
    fn a_plan_changed_between_approval_and_launch_starts_nothing() {
        let (a, app, _) = auth();
        let (l, now) = (Ledger::new(), Instant::now());
        let c = raised(&l, &card("c", "plan-a", now));
        let t = l.answer(&app_ok(&a, &app), &sub(&c, button(), Form::BoundAction), now).unwrap();
        assert_eq!(l.consume(&t, "plan-z", now), Err(Refusal::PlanChanged));
        assert_eq!(l.consume(&t, "plan-a", now), Err(Refusal::Consumed), "the void approval cannot be retried");
        // a forged token with a nonce that was never issued
        let mut forged = t.clone();
        forged.nonce = "00".into();
        assert_eq!(l.consume(&forged, "plan-a", now), Err(Refusal::Consumed));
    }

    #[test]
    fn a_pasted_relayed_or_unsupported_yes_approves_nothing() {
        let (a, app, chat) = auth();
        let (l, now) = (Ledger::new(), Instant::now());
        let c = raised(&l, &card("c", "p", now));
        let pasted = Some(Evidence { kind: OriginKind::TtyLine, pasted: true, inserted: false, paste_observed: true });
        assert_eq!(l.answer(&chat_ok(&a, &chat), &sub(&c, pasted, Form::Words), now), Err(Refusal::PastedOrInserted));
        assert_eq!(l.answer(&app_ok(&a, &app), &sub(&c, None, Form::Words), now), Err(Refusal::NoEvidence));
        // a tty line under the app's authentication is not the app's to claim
        let tty = Some(Evidence { kind: OriginKind::TtyLine, pasted: false, inserted: false, paste_observed: true });
        assert_eq!(l.answer(&app_ok(&a, &app), &sub(&c, tty, Form::Words), now), Err(Refusal::WrongClient));
        let host = a.authenticate(&Connection { kind: ClientKind::Unsupported, peer_uid: UID, secret: app.reveal(), holds_answer: true });
        assert_eq!(host, Err(Refusal::UnsupportedClient));
        assert!(l.is_pending("c"));
        assert!(l.answer(&app_ok(&a, &app), &sub(&c, button(), Form::BoundAction), now).is_ok(), "the button still works");
    }

    #[test]
    fn only_authenticated_composer_or_tty_lines_are_the_operators_words() {
        let (a, app, chat) = auth();
        let who = Ok(app_ok(&a, &app));
        let ev = |kind, pasted, inserted| Some(Evidence { kind, pasted, inserted, paste_observed: true });
        use OriginKind::*;
        let typed = classify_line(&who, ev(AppComposer, false, false));
        assert!(typed.reaches_trusted_planner() && typed.may_authorize());
        let pasted = classify_line(&who, ev(AppComposer, true, false));
        assert!(pasted.reaches_trusted_planner() && !pasted.may_authorize(), "pasted plans as on main, never authorizes");
        assert_eq!(classify_line(&who, ev(AppComposer, false, true)), LineOrigin::Unverified, "an inserted line");
        assert_eq!(classify_line(&who, None), LineOrigin::Unverified, "a terminal under tmux has no evidence");
        assert_eq!(classify_line(&Err(Refusal::UnsupportedClient), ev(AppComposer, false, false)), LineOrigin::Unverified, "a relayed line");
        assert_eq!(classify_line(&who, ev(AppButton, false, false)), LineOrigin::Unverified);
        // evidence of the other client's kind does not make words
        assert_eq!(classify_line(&who, ev(TtyLine, false, false)), LineOrigin::Unverified, "tty_line under app auth");
        assert_eq!(classify_line(&Ok(chat_ok(&a, &chat)), ev(AppComposer, false, false)), LineOrigin::Unverified, "app_composer under chat auth");
        assert_eq!(classify_line(&Ok(chat_ok(&a, &chat)), ev(TtyLine, false, false)).label(), "operator");
        assert_eq!(LineOrigin::Unverified.label(), "unverified");
        assert!(!LineOrigin::Unverified.reaches_trusted_planner() && !LineOrigin::Unverified.may_authorize());
    }

    #[test]
    fn unverified_origin_survives_every_derivation() {
        let (a, app, _) = auth();
        let line = Some(Evidence { kind: OriginKind::AppComposer, pasted: false, inserted: false, paste_observed: true });
        let words = Derived::from_line(&Ok(app_ok(&a, &app)), line);
        let unverified = Derived::from_line(&Err(Refusal::UnsupportedClient), line);
        assert!(!words.is_unverified() && unverified.is_unverified());
        // plan -> child -> result -> summary: one unverified ancestor taints the lot
        let plan = Derived::from_parents(&[words, unverified]);
        let result = Derived::from_parents(&[plan, words]);
        let summary = Derived::from_parents(&[result]);
        assert!(plan.is_unverified() && result.is_unverified() && summary.is_unverified());
        assert_eq!(summary.label(), "unverified");
        // missing provenance never admits trust
        assert!(Derived::unknown().is_unverified());
        assert!(Derived::from_parents(&[words, Derived::unknown()]).is_unverified());
        assert!(!Derived::from_parents(&[words, words]).is_unverified());
        assert!(Derived::from_parents(&[]).is_unverified(), "no ancestry is unverified, never the operator's words");
        assert_eq!(Derived::from_parents(&[]).label(), "unverified");
    }
}
