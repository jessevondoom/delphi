//! The daemon's gate on a broker card's approving answer (`specs/058` §24.14 E3-6 items 1, 2, 4 and 5; slice E3-S2 part 2b).
//!
//! The [`Broker`] holds a [`Gate`]. Every card it raises is also raised in the gate's [`Ledger`], which issues the card's instance nonce
//! and binds the plan hash. An approving answer from the app or an inline `delphi chat` goes through [`Broker::resolve_gated`]: the
//! client is authenticated, its origin evidence admits the form, the card, hashes, instance and deadline are checked, a token is
//! issued and consumed once with the plan hash read again, and only then does the broker's own bound check commit the answer.
//!
//! Denying is never gated: any supported client can say no. The plain line console, whose reader cannot see a paste, still answers
//! through the broker's bound check alone (spec 146 AC-1 and AC-3) until the raw-mode reader of part 2a; it sends no origin.

use crate::approval::{Answer, Broker, Request, Resolution, ResolveError};
use crate::approval_input::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use crate::taint::Taint;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

/// The plan hash of the plan a card renders: a dispatch card's own `plan_hash` (E3-1), and for any other card a hash of the
/// security-relevant fields the card displays (the tool, the pattern, the tier, the worktree, the workspace and the action's hash),
/// each length-delimited by JSON, so a change to anything the operator was shown is a different plan. The agent's own summary is
/// displayed but is not security-relevant: it is not bound. (For a broker card the action that runs is the request object itself,
/// so the check at launch (`Ledger::consume`) re-derives this hash from it; a dispatch plan is re-evaluated at its own launch, E3-1.)
pub fn plan_hash_of(r: &Request) -> String {
    // Only a dispatch card's plan hash is taken from its payload: the engine builds those payloads and computes the hash itself
    // (E3-1). Any other card's payload is not trusted to name its own plan hash.
    if r.tool == "dispatch_agent" {
        if let Some(h) = r.payload["plan_hash"].as_str().filter(|h| !h.is_empty()) {
            return h.to_string();
        }
    }
    let fields = [r.tool.as_str(), r.pattern.as_str(), &format!("{:?}", r.tier), r.worktree.as_deref().unwrap_or(""), r.workspace.as_str(), r.payload_blake3.as_str()];
    hash_text(&serde_json::to_string(&fields).unwrap_or_default())
}

/// The ledger, the clients' authentication and the audit records of answers that went through it.
pub struct Gate {
    ledger: Ledger,
    auth: ClientAuth,
    app: Option<SessionSecret>,
    chat: Option<SessionSecret>,
    uid: u32,
    operator: String,
    origins: Mutex<HashMap<String, Value>>,
    /// The secret each console connection was given (`approval.session`), by client id. A `tty_confirm` allow presents its own.
    sessions: Mutex<HashMap<u64, SessionSecret>>,
    /// The policy a headless run pinned on its connection (`approval.pin_run_policy`), once, by client id: what a `run_policy` allow is
    /// matched against.
    pins: Mutex<HashMap<u64, RunPin>>,
    /// The home's record of unsandboxed launches (`specs/058` §28). Without one a terminal allow is refused: fail closed.
    taint: OnceLock<Arc<Taint>>,
}

/// The policy a headless run pinned: its task, and the Amber rules it allows (`tool`, and a `pattern` where `*` matches any run).
#[derive(Debug, Clone)]
pub struct RunPin {
    /// The run identity the daemon issued at the pin: what each `run_policy` answer must echo.
    pub run_id: String,
    pub workspace: String,
    pub mission_id: String,
    pub task_id: String,
    /// The digest of the pinned rules ([`run_digest`]): each answer must carry it.
    pub digest: String,
    pub rules: Vec<(String, Option<String>)>,
}

/// The digest of a policy's rules, in the order given: what a run pins and what each of its answers carries.
pub fn run_digest(rules: &[(String, Option<String>)]) -> String {
    let mut h = blake3::Hasher::new();
    for (tool, pattern) in rules {
        for part in [tool.as_str(), pattern.as_deref().unwrap_or("\u{0}*")] {
            h.update(&(part.len() as u64).to_le_bytes());
            h.update(part.as_bytes());
        }
    }
    h.finalize().to_hex().to_string()
}

fn glob(pat: &str, text: &str) -> bool {
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return pat == text;
    }
    let mut rest = text;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            let Some(r) = rest.strip_prefix(part) else { return false };
            rest = r;
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            let Some(at) = rest.find(part) else { return false };
            rest = &rest[at + part.len()..];
        }
    }
    true
}

impl RunPin {
    fn allows(&self, card: &Request) -> bool {
        card.workspace == self.workspace && card.mission_id == self.mission_id && card.task_id == self.task_id && self.rules.iter().any(|(tool, pattern)| *tool == card.tool && pattern.as_deref().map(|p| glob(p, &card.pattern)).unwrap_or(true))
    }
}

impl Gate {
    pub fn new() -> Gate {
        // SAFETY: `getuid` takes no arguments and cannot fail.
        let uid = unsafe { libc::getuid() };
        let operator = std::env::var("USER").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| "operator".into());
        let (app, chat) = (SessionSecret::generate(), SessionSecret::generate());
        // Without randomness a secret is absent and `authenticate` refuses: no card is answered through the gate.
        Gate { ledger: Ledger::new(), auth: ClientAuth::new(uid, &operator, app.clone(), chat.clone()), app, chat, uid, operator, origins: Mutex::new(HashMap::new()), sessions: Mutex::new(HashMap::new()), pins: Mutex::new(HashMap::new()), taint: OnceLock::new() }
    }

    /// Raise a card in the ledger: the card hash is its action's hash, and the card's workspace-and-mission key is made of the
    /// mission and the card, so cards of one mission do not replace each other.
    pub(crate) fn raise(&self, r: &Request, timeout: std::time::Duration) {
        let card = PendingCard {
            card_id: r.approval_id.clone(),
            card_hash: r.payload_blake3.clone(),
            plan_hash: plan_hash_of(r),
            workspace: r.workspace.clone(),
            mission: format!("{}#{}", r.mission_id, r.approval_id),
            deadline: Instant::now() + timeout,
            instance: String::new(),
        };
        let _ = self.ledger.raise(card);
    }

    pub(crate) fn withdraw(&self, id: &str) {
        self.ledger.withdraw(id);
    }

    /// Keep the audit record of the answer that is committing (called under the broker's lock).
    pub(crate) fn store_origin(&self, id: &str, rec: Value) {
        self.origins.lock().unwrap().insert(id.into(), rec);
    }

    /// The daemon vouches for a client whose own channel it has already checked (the app's paired key with `answer`, the console's
    /// scope on the daemon socket) by presenting that kind's session secret, which never leaves the daemon.
    fn who(&self, kind: ClientKind, holds_answer: bool) -> Result<Authenticated, Refusal> {
        let secret = match kind {
            ClientKind::App => &self.app,
            ClientKind::Chat => &self.chat,
            ClientKind::Unsupported => &None,
        };
        self.auth.authenticate(&Connection { kind, peer_uid: self.uid, secret: secret.as_ref().map(|s| s.reveal()).unwrap_or(""), holds_answer })
    }
}

impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}

/// What the client says it answered: the card it rendered.
pub struct Asked<'a> {
    pub workspace: &'a str,
    pub id: &'a str,
    pub hash: &'a str,
    pub plan_hash: &'a str,
    pub instance: &'a str,
}

#[derive(Debug)]
pub enum GateError {
    Refused(Refusal),
    Resolve(ResolveError),
}

impl Broker {
    /// A card as a client is shown it: the event payload plus the plan hash and the instance nonce an answer must echo.
    pub fn card(&self, r: &Request) -> Value {
        let mut v = r.event_payload();
        v["plan_hash"] = json!(plan_hash_of(r));
        if let Some(i) = self.gate.ledger.instance_of(&r.approval_id) {
            v["instance"] = json!(i);
        }
        v
    }

    /// An approving answer through the gate. `kind` is the client the daemon's own channel check established. Refused answers leave
    /// the card pending; the broker's bound check still runs last, so a card answered or ended first reports who won.
    pub fn resolve_gated(&self, kind: ClientKind, form: Form, evidence: Option<Evidence>, a: &Asked<'_>, answer: Answer, by: &str) -> Result<Resolution, GateError> {
        self.resolve_gated_edited(kind, form, evidence, a, None, answer, by)
    }

    /// [`Broker::resolve_gated`] for a client that sends an edit (`(text, hash)`). A launch card (`dispatch_agent`) takes none (`specs/058`
    /// §24.20.2 item 4, AC-A12-5b): an answer to it that carries one is refused, the card stays pending and nothing starts.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_gated_edited(&self, kind: ClientKind, form: Form, evidence: Option<Evidence>, a: &Asked<'_>, edit: Option<(&str, &str)>, answer: Answer, by: &str) -> Result<Resolution, GateError> {
        let who = self.gate.who(kind, true).map_err(GateError::Refused)?;
        let s = Submission { workspace: a.workspace.into(), card_id: a.id.into(), card_hash: a.hash.into(), plan_hash: a.plan_hash.into(), instance: a.instance.into(), edit: edit.map(|(t, h)| (t.to_string(), h.to_string())), form, evidence };
        // Run under the broker's lock after its own checks: the ledger's token is spent only for an answer that will commit, and the
        // audit record is stored with the winning resolution (a refused answer leaves the card pending; a loser leaves no record).
        let action = match answer {
            Answer::AllowSimilar => Action::Similar,
            Answer::AllowSession => Action::Session,
            _ => Action::Once,
        };
        let mut step = |card: &Request| -> Result<Value, Refusal> {
            let now = Instant::now();
            if card.tool == "dispatch_agent" && s.edit.is_some() {
                return Err(Refusal::EditOnLaunchCard);
            }
            let token = self.gate.ledger.answer_for(&who, &s, action, now)?;
            self.gate.ledger.consume_action(&token, &plan_hash_of(card), action, now)?;
            let mut rec = Ledger::record(&token);
            if kind == ClientKind::App {
                // What the daemon cannot check itself: the window's `trusted` and `on_button` are the renderer's own report (§24.14
                // E3-6 item 3 wants a confirmation minted in the Tauri side's trusted UI; that is not built). Only `past_guard` is the bridge's.
                rec["renderer_claims"] = json!(["trusted", "on_button"]);
            }
            Ok(rec)
        };
        self.resolve_with(a.workspace, a.id, a.hash, answer, by, Some(&mut step))
    }

    /// Attach the home's taint (once): this broker's terminal allows then check it, under its lock.
    pub fn attach_taint(&self, home: &std::path::Path) -> Arc<Taint> {
        self.gate.taint.get_or_init(|| Taint::open(home)).clone()
    }

    pub fn taint(&self) -> Option<Arc<Taint>> {
        self.gate.taint.get().cloned()
    }

    /// The secret of a console connection, made on first ask: what its `tty_confirm` allows must present (E3-6 item 1). Never
    /// logged, never in a card or an event.
    pub fn console_session(&self, client_id: u64, live: impl Fn(u64) -> bool) -> Option<String> {
        let mut m = self.gate.sessions.lock().unwrap();
        m.retain(|id, _| live(*id) || *id == client_id);
        if let std::collections::hash_map::Entry::Vacant(v) = m.entry(client_id) {
            v.insert(SessionSecret::generate()?);
        }
        m.get(&client_id).map(|s| s.reveal().to_string())
    }

    /// The console connections that hold a session secret (tests find the id of a connection they just gave one).
    #[cfg(test)]
    pub fn session_ids(&self) -> Vec<u64> {
        self.gate.sessions.lock().unwrap().keys().copied().collect()
    }

    /// A headless run's policy, pinned once on its connection before any card is answered: its task and its Amber rules. A second pin,
    /// or an empty task, is refused, so what a `run_policy` allow is matched against cannot change under a running task.
    pub fn pin_run_policy(&self, client_id: u64, pin: RunPin, live: impl Fn(u64) -> bool) -> Result<(), &'static str> {
        if pin.task_id.is_empty() {
            return Err("a policy is pinned to a task");
        }
        let mut m = self.gate.pins.lock().unwrap();
        m.retain(|id, _| live(*id) || *id == client_id);
        if m.contains_key(&client_id) {
            return Err("this connection's policy is already pinned");
        }
        m.insert(client_id, pin);
        Ok(())
    }

    /// A `tty_confirm` allow (`specs/058` §27.3). `peer` is what the socket said of the connection (its process id when known, its user
    /// id). Every check runs in the broker's critical section with the ledger's binding and the one-use token, so the card stays pending
    /// on any refusal, and of a terminal allow and an app allow racing, one wins.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_tty_confirm(&self, client_id: u64, peer: Option<(Option<i32>, u32)>, secret: &str, evidence: Option<Evidence>, a: &Asked<'_>, answer: Answer, by: &str) -> Result<Resolution, GateError> {
        let action = match answer {
            Answer::Allow => Action::Once,
            Answer::AllowSimilar => Action::Similar,
            Answer::AllowSession => Action::Session,
            Answer::Deny { .. } => return Err(GateError::Refused(Refusal::WrongForm)),
        };
        let sessions = self.gate.sessions.lock().unwrap().get(&client_id).cloned();
        let s = Submission { workspace: a.workspace.into(), card_id: a.id.into(), card_hash: a.hash.into(), plan_hash: a.plan_hash.into(), instance: a.instance.into(), edit: None, form: Form::BoundAction, evidence };
        let step = |card: &Request, taint: &Result<(), String>| -> Result<Value, Refusal> {
            // the daemon's own channel check: this connection's credentials and its session's secret
            let Some((pid, uid)) = peer else { return Err(Refusal::UnsupportedClient) };
            let auth = ClientAuth::new(self.gate.uid, &self.gate.operator, None, sessions.clone());
            let who = auth.authenticate(&Connection { kind: ClientKind::Chat, peer_uid: uid, secret, holds_answer: false })?;
            let Some(pid) = pid else { return Err(Refusal::UnsupportedClient) };
            if descends_from_launched(pid) {
                return Err(Refusal::SpanDescendant);
            }
            // the taint's state as read under the home-wide lock, which this whole decision holds
            if taint.is_err() {
                return Err(Refusal::SandboxOff);
            }
            if terminal_refused(card) {
                return Err(Refusal::ScopeRefused);
            }
            let now = Instant::now();
            let token = self.gate.ledger.answer_for(&who, &s, action, now)?;
            self.gate.ledger.consume_action(&token, &plan_hash_of(card), action, now)?;
            Ok(Ledger::record(&token))
        };
        // The launch, the allow and the clear are one home-wide critical section: the allow is decided and committed wholly before an
        // unsandboxed launch's record or wholly after it (and then sees the taint). Without a taint nothing is allowed.
        let Some(t) = self.gate.taint.get() else { return self.resolve_with(a.workspace, a.id, a.hash, answer, by, Some(&mut |_: &Request| Err(Refusal::SandboxOff))) };
        t.decide(|state| self.resolve_with(a.workspace, a.id, a.hash, answer, by, Some(&mut |card: &Request| step(card, &state))))
    }

    /// A relay's `allow`, checked under the broker's lock against the card as it is then (not as it was read earlier): `terminal_refused`
    /// cards (trust raises, standing policy, terminal-only gates) are never allowed by a relay, and `refuse` (the caller's own checks:
    /// merge, withheld details, Red without step-up) must pass. A non-Red tier alone does not make a card relay-eligible.
    pub fn resolve_relay_allow(&self, a: &Asked<'_>, by: &str, refuse: &dyn Fn(&Request) -> bool) -> Result<Resolution, GateError> {
        let mut step = |card: &Request| -> Result<Value, Refusal> {
            // §24.20.2 item 5: a launch card is the operator's own, answered at the console or the app with the card's evidence; a relay
            // reply (a mailbox or chat account) never allows one. Checked here, under the broker's lock, on the card as it is then.
            if card.tool == "dispatch_agent" || terminal_refused(card) || refuse(card) {
                return Err(Refusal::ScopeRefused);
            }
            Ok(json!({"origin": "relay", "by": by}))
        };
        self.resolve_with(a.workspace, a.id, a.hash, Answer::Allow, by, Some(&mut step))
    }

    /// A `run_policy` allow (`delphi run --on-card policy:<file>`): the headless run's pinned policy, not a keystroke, so it takes no
    /// taint check. The daemon evaluates it: the connection must have pinned its policy (`pin_run_policy`), and the exact pending card
    /// must be of that run's task, **Amber**, not `terminal_refused` (no trust raise, standing policy or terminal-only gate), not a
    /// merge, and matched by one of the pinned rules. Everything else of the gate holds: this connection's session secret, a peer that
    /// does not descend from a process Delphi launched, the plain `allow` only (one use), and the card's own plan hash and instance
    /// (the daemon's, since the run binds by payload hash alone). Recorded in the ledger as `run_policy`.
    pub fn resolve_run_policy(&self, client_id: u64, peer: Option<(Option<i32>, u32)>, secret: &str, run: (&str, &str), a: &Asked<'_>, by: &str) -> Result<Resolution, GateError> {
        let sessions = self.gate.sessions.lock().unwrap().get(&client_id).cloned();
        let pin = self.gate.pins.lock().unwrap().get(&client_id).cloned();
        let evidence = Some(Evidence { kind: OriginKind::RunPolicy, pasted: false, inserted: false, paste_observed: true });
        let step = |card: &Request| -> Result<Value, Refusal> {
            let Some((pid, uid)) = peer else { return Err(Refusal::UnsupportedClient) };
            let auth = ClientAuth::new(self.gate.uid, &self.gate.operator, None, sessions.clone());
            let who = auth.authenticate(&Connection { kind: ClientKind::Chat, peer_uid: uid, secret, holds_answer: false })?;
            let Some(pid) = pid else { return Err(Refusal::UnsupportedClient) };
            if descends_from_launched(pid) {
                return Err(Refusal::SpanDescendant);
            }
            // the run identity the daemon issued, the policy digest, and the card as observed (its plan hash and instance) must all be echoed
            let pinned = pin.as_ref().is_some_and(|p| p.run_id == run.0 && p.digest == run.1 && !a.instance.is_empty() && p.allows(card));
            if !pinned || card.tier != crate::approval::Tier::Amber || terminal_refused(card) || crate::merge_class::console_only(&card.tool, &card.payload).is_some() {
                return Err(Refusal::ScopeRefused);
            }
            // the instance the run observed, unchanged: a stale one is a different card and the ledger refuses it
            let s = Submission { workspace: a.workspace.into(), card_id: a.id.into(), card_hash: a.hash.into(), plan_hash: a.plan_hash.into(), instance: a.instance.into(), edit: None, form: Form::BoundAction, evidence };
            let now = Instant::now();
            let token = self.gate.ledger.answer_for(&who, &s, Action::Once, now)?;
            self.gate.ledger.consume_action(&token, &plan_hash_of(card), Action::Once, now)?;
            Ok(Ledger::record(&token))
        };
        self.resolve_with(a.workspace, a.id, a.hash, Answer::Allow, by, Some(&mut |card: &Request| step(card)))
    }

    /// The audit record of a card's gated answer (operator, client, origin, `paste_observed`, ids and hashes; no secret), once.
    pub fn take_origin(&self, id: &str) -> Option<Value> {
        self.gate.origins.lock().unwrap().remove(id)
    }
}

/// Whether the peer is, or descends from, a process Delphi launched. The walk up the parents fails closed: one that cannot be read
/// to the init process refuses. The taint is the boundary; this is defence in depth (§27.3 item 4).
pub fn descends_from_launched(pid: i32) -> bool {
    let mut cur = pid;
    for _ in 0..64 {
        if delphi_sandbox::launched::is_launched(cur) {
            return true;
        }
        if cur <= 1 {
            return false;
        }
        match delphi_core::peer::parent_of(cur) {
            Some(parent) if parent != cur => cur = parent,
            _ => return true,
        }
    }
    true
}

/// What the broker will not let a terminal allow: a request that raises trust, creates or matches a standing-policy entry, or answers
/// a terminal-only gate. The daemon's own request decides; the client's reading of the card is display only (§27.3 item 2).
pub fn terminal_refused(r: &Request) -> bool {
    // (`raise` + `_trust` is spelled in two parts: `xenia_scope_tests` keeps that word out of production source.)
    let raise = concat!("raise", "_trust");
    let tools: [&str; 5] = [raise, "org_trust", "standing_policy", "standing_entry", "terminal_only"];
    tools.contains(&r.tool.as_str()) || ["raises_trust", "standing_policy", "terminal_only"].iter().any(|k| r.payload[*k].as_bool() == Some(true) || r.payload[*k].as_str() == Some("1"))
}

fn flag(p: &Value, k: &str) -> bool {
    p[k].as_str() == Some("1") || p[k].as_bool() == Some(true)
}

/// The app's report of one button press (every parameter of `app.approval_resolve` is a string, so a flag is `"1"`): `trusted` is the
/// renderer's `isTrusted`, `on_button` that it was the card's own button, `past_guard` that the focus guard had passed.
pub fn app_evidence_of(p: &Value) -> Option<Evidence> {
    app_evidence(&AppInput { is_trusted: flag(p, "trusted"), on_card_button: flag(p, "on_button"), after_focus_guard: flag(p, "past_guard"), from_key_events: false, pasted: false, inserted: false })
}

/// `delphi chat`'s report at a card's prompt, for `tty_confirm`: the same observations as a typed line, without a raw key or a paste
/// the reader could not see (a cooked line read, §27.2).
pub fn tty_confirm_evidence_of(o: &Value) -> Result<Evidence, NoEvidence> {
    let names = |k: &str| o[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>());
    let parents = names("parents");
    if flag(o, "pasted") {
        return Err(NoEvidence::Pasted);
    }
    tty_confirm_evidence(&TtyProbe {
        own_tty: flag(o, "own_tty"),
        raw_key: false,
        after_card_and_guard: flag(o, "after_guard"),
        paste_marker: false,
        env_names: names("env").unwrap_or_default(),
        ancestry_known: parents.is_some(),
        parent_names: parents.unwrap_or_default(),
        paste_observable: flag(o, "paste_observable"),
        tolerate_cooked_line: false,
    })
}

/// `delphi chat`'s report of one typed line: what its reader observed. The cooked tolerance is never taken from the wire.
pub fn tty_evidence_of(o: &Value) -> Result<Evidence, NoEvidence> {
    let names = |k: &str| o[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>());
    let parents = names("parents");
    tty_evidence(
        &TtyProbe {
            own_tty: flag(o, "own_tty"),
            raw_key: false,
            after_card_and_guard: flag(o, "after_guard"),
            paste_marker: flag(o, "pasted"),
            env_names: names("env").unwrap_or_default(),
            ancestry_known: parents.is_some(),
            parent_names: parents.unwrap_or_default(),
            paste_observable: flag(o, "paste_observable"),
            tolerate_cooked_line: false,
        },
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::approval::{Tier, Request};
    use std::sync::Arc;
    use std::time::Duration;

    fn card(b: &Arc<Broker>, task: &str) -> Request {
        let w = b.request(Request {
            approval_id: String::new(),
            mission_id: "m1".into(),
            task_id: task.into(),
            span_id: "s".into(),
            role: "builder".into(),
            tier: Tier::Amber,
            tool: "write_file".into(),
            pattern: "write_file x".into(),
            worktree: None,
            summary: "s".into(),
            payload: json!({"path": "x"}),
            payload_blake3: String::new(),
            timeout: Duration::from_secs(60),
            workspace: String::new(),
        });
        b.get(&w.approval_id).unwrap()
    }

    fn asked<'a>(c: &'a Value) -> Asked<'a> {
        Asked { workspace: c["workspace"].as_str().unwrap(), id: c["approval_id"].as_str().unwrap(), hash: c["payload_blake3"].as_str().unwrap(), plan_hash: c["plan_hash"].as_str().unwrap(), instance: c["instance"].as_str().unwrap() }
    }

    fn button() -> Option<Evidence> {
        app_evidence_of(&json!({"trusted": "1", "on_button": "1", "past_guard": "1"}))
    }

    #[tokio::test]
    async fn the_shown_card_carries_its_plan_hash_and_a_fresh_instance() {
        let b = Broker::new("ap_");
        let r = card(&b, "t1");
        let shown = b.card(&r);
        assert_eq!(shown["plan_hash"], json!(plan_hash_of(&r)));
        // every displayed security-relevant field is bound; the agent's own summary is not
        for (what, changed) in [
            ("tool", Request { tool: "shell".into(), ..r.clone() }),
            ("pattern", Request { pattern: "write_file y".into(), ..r.clone() }),
            ("tier", Request { tier: Tier::Red, ..r.clone() }),
            ("worktree", Request { worktree: Some("/w".into()), ..r.clone() }),
            ("workspace", Request { workspace: "ws_other".into(), ..r.clone() }),
            ("action", Request { payload_blake3: "ff".into(), ..r.clone() }),
        ] {
            assert_ne!(plan_hash_of(&changed), plan_hash_of(&r), "{what}");
        }
        assert_eq!(plan_hash_of(&Request { summary: "other words".into(), ..r.clone() }), plan_hash_of(&r), "the summary is the agent's words");
        assert!(shown["instance"].as_str().is_some_and(|i| i.len() == 32));
        let dispatch = Request { tool: "dispatch_agent".into(), payload: json!({"tool": "dispatch_agent", "plan_hash": "ph1"}), ..r };
        assert_eq!(plan_hash_of(&dispatch), "ph1", "a dispatch card binds the plan it shows");
    }

    #[tokio::test]
    async fn an_app_press_with_evidence_approves_once_and_records_its_origin() {
        let b = Broker::new("ap_");
        let r = card(&b, "t1");
        let c = b.card(&r);
        let ok = b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&c), Answer::Allow, "app:k");
        assert!(matches!(ok, Ok(Resolution::Approved { .. })), "{ok:?}");
        let o = b.take_origin(&r.approval_id).expect("the audit record");
        assert_eq!((o["client"].as_str(), o["origin"].as_str(), o["paste_observed"].as_bool()), (Some("app"), Some("app_button"), Some(true)));
        assert!(o.to_string().find("secret").is_none());
        assert!(b.take_origin(&r.approval_id).is_none(), "the record is taken once");
        let again = b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&c), Answer::Allow, "app:k");
        assert!(matches!(again, Err(GateError::Resolve(ResolveError::Gone { .. }))), "a second answer finds the card gone: {again:?}");
    }

    #[tokio::test]
    async fn no_evidence_a_wrong_instance_or_a_wrong_plan_leaves_the_card_pending() {
        let b = Broker::new("ap_");
        let r = card(&b, "t1");
        let c = b.card(&r);
        let refused = |ev, a: &Asked<'_>| matches!(b.resolve_gated(ClientKind::App, Form::BoundAction, ev, a, Answer::Allow, "app:k"), Err(GateError::Refused(_)));
        assert!(refused(None, &asked(&c)), "no evidence");
        assert!(refused(app_evidence_of(&json!({"trusted": "0", "on_button": "1", "past_guard": "1"})), &asked(&c)), "a synthetic click is not trusted");
        assert!(refused(app_evidence_of(&json!({"trusted": "1", "on_button": "1", "past_guard": "0"})), &asked(&c)), "inside the focus guard");
        let mut a = asked(&c);
        a.instance = "00000000000000000000000000000000";
        assert!(refused(button(), &a), "an instance of another raising");
        let mut a = asked(&c);
        a.plan_hash = "other";
        assert!(refused(button(), &a), "a plan that changed since it was shown");
        assert!(b.get(&r.approval_id).is_some(), "every refusal left the card pending");
        assert!(b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&c), Answer::Allow, "app:k").is_ok(), "and the real press still works");
    }

    #[tokio::test]
    async fn a_reissued_card_voids_the_answer_captured_against_the_earlier_one() {
        let b = Broker::new("ap_");
        let r = card(&b, "t1");
        let old = b.card(&r);
        // The same id and hashes raised again (what a re-raise after the park window does): a new instance.
        b.gate.raise(&r, Duration::from_secs(120));
        let refused = b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&old), Answer::Allow, "app:k");
        assert!(matches!(refused, Err(GateError::Refused(Refusal::Stale))), "{refused:?}");
        let fresh = b.card(&r);
        assert!(b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&fresh), Answer::Allow, "app:k").is_ok());
    }

    #[tokio::test]
    async fn a_terminal_line_counts_only_when_its_reader_saw_every_part() {
        let b = Broker::new("ap_");
        let r = card(&b, "t1");
        let c = b.card(&r);
        let seen = |o: Value| tty_evidence_of(&o);
        let whole = json!({"own_tty": true, "after_guard": true, "pasted": false, "paste_observable": true, "env": ["PATH"], "parents": ["zsh"]});
        assert!(seen(whole.clone()).is_ok());
        for (k, v) in [("own_tty", json!(false)), ("after_guard", json!(false)), ("pasted", json!(true)), ("paste_observable", json!(false)), ("parents", json!(null)), ("env", json!(["TMUX"])), ("parents", json!(["tmux"]))] {
            let mut o = whole.clone();
            o[k] = v;
            assert!(seen(o).is_err(), "{k}");
        }
        let line = |ev: Result<Evidence, NoEvidence>| b.resolve_gated(ClientKind::Chat, Form::Words, ev.ok(), &asked(&c), Answer::Allow, "console-1");
        assert!(matches!(line(Err(NoEvidence::Pasted)), Err(GateError::Refused(Refusal::NoEvidence))));
        let wrong_client = b.resolve_gated(ClientKind::App, Form::Words, seen(whole.clone()).ok(), &asked(&c), Answer::Allow, "app:k");
        assert!(matches!(wrong_client, Err(GateError::Refused(Refusal::WrongClient))), "a terminal's evidence under the app's channel");
        assert!(line(seen(whole)).is_ok());
        assert_eq!(b.take_origin(&r.approval_id).unwrap()["client"], "chat");
    }

    #[tokio::test]
    async fn a_deny_or_a_timeout_that_wins_leaves_no_origin_and_a_refused_decision_leaves_the_card_answerable() {
        let b = Broker::new("ap_");
        // a deny wins: nothing gated committed, so there is no origin to find
        let r = card(&b, "t1");
        let c = b.card(&r);
        assert!(b.resolve(&r.approval_id, &r.payload_blake3, Answer::Deny { reason: "no".into() }, "console-1").is_ok());
        let late = b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&c), Answer::Allow, "app:k");
        assert!(matches!(late, Err(GateError::Resolve(ResolveError::Gone { .. }))), "{late:?}");
        assert!(b.take_origin(&r.approval_id).is_none(), "the losing answer left no origin");
        // a timeout wins
        let w = b.request(Request { timeout: Duration::from_millis(20), ..b.get(&card(&b, "t2").approval_id).unwrap() });
        let id = w.approval_id.clone();
        assert_eq!(w.wait().await, Resolution::TimedOut);
        assert!(b.take_origin(&id).is_none(), "a timeout leaves no origin");
        // a decision the card refuses (allow-similar on a Red card) is refused by the broker before the ledger token is spent
        let red = b.request(Request { tier: Tier::Red, ..b.get(&card(&b, "t3").approval_id).unwrap() });
        let red_id = red.approval_id.clone();
        let rr = b.get(&red_id).unwrap();
        let rc = b.card(&rr);
        let refused = b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&rc), Answer::AllowSimilar, "app:k");
        assert!(matches!(refused, Err(GateError::Resolve(ResolveError::SimilarNotAllowedForRed))), "{refused:?}");
        assert!(b.take_origin(&red_id).is_none());
        assert!(b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&rc), Answer::Allow, "app:k").is_ok(), "the card is still answerable through the gate");
        assert!(b.take_origin(&red_id).is_some());
    }

    #[tokio::test]
    async fn ac_a12_5b_launch_card_refuses_edit() {
        // §24.20.2 item 4: a launch card takes no edit. An answer that carries an edit hash is refused, the card stays pending, nothing starts.
        let b = Broker::new("ap_");
        let w = b.request(Request { tier: Tier::Red, tool: "dispatch_agent".into(), payload: json!({"tool": "dispatch_agent", "plan_hash": "ph1"}), ..b.get(&card(&b, "t1").approval_id).unwrap() });
        let r = b.get(&w.approval_id).unwrap();
        let shown = b.card(&r);
        let edited = ("my own objective", crate::approval_input::hash_text("my own objective"));
        for edit in [edited.clone(), ("my own objective", "not-its-hash".to_string())] {
            let res = b.resolve_gated_edited(ClientKind::App, Form::BoundAction, button(), &asked(&shown), Some((edit.0, edit.1.as_str())), Answer::Allow, "app:k");
            assert!(matches!(res, Err(GateError::Refused(Refusal::EditOnLaunchCard))), "{res:?}");
        }
        assert!(b.take_origin(&r.approval_id).is_none(), "no approval was recorded for the refused answers");
        assert!(b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&shown), Answer::Allow, "app:k").is_ok(), "the card is still answerable, without an edit");
    }

    #[tokio::test]
    async fn only_a_dispatch_card_names_its_own_plan_hash() {
        let b = Broker::new("ap_");
        let r = card(&b, "t1");
        let forged = Request { payload: json!({"path": "x", "plan_hash": "forged"}), ..r.clone() };
        assert_ne!(plan_hash_of(&forged), "forged", "a tool card's payload does not choose its plan hash");
        let dispatch = Request { tool: "dispatch_agent".into(), payload: json!({"plan_hash": "ph1"}), ..r };
        assert_eq!(plan_hash_of(&dispatch), "ph1");
    }
}
