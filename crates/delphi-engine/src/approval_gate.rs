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
use crate::approval_code::{Challenges, CodeRefusal};
use crate::approval_input::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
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
    origins: Mutex<HashMap<String, Value>>,
    /// The card codes and the strike budget of every pending request (`specs/058` §26).
    codes: Challenges,
    /// Serialises attempts and challenges, so a correct attempt that races the third wrong one is decided in the order taken.
    attempts: Mutex<()>,
    /// Tests that cannot give a real peer process set this.
    #[cfg(test)]
    any_peer: std::sync::atomic::AtomicBool,
}

impl Gate {
    pub fn new() -> Gate {
        // SAFETY: `getuid` takes no arguments and cannot fail.
        let uid = unsafe { libc::getuid() };
        let operator = std::env::var("USER").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| "operator".into());
        let (app, chat) = (SessionSecret::generate(), SessionSecret::generate());
        // Without randomness a secret is absent and `authenticate` refuses: no card is answered through the gate.
        Gate { ledger: Ledger::new(), auth: ClientAuth::new(uid, &operator, app.clone(), chat.clone()), app, chat, uid, origins: Mutex::new(HashMap::new()), codes: Challenges::new(), attempts: Mutex::new(()), #[cfg(test)] any_peer: std::sync::atomic::AtomicBool::new(false) }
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
        self.codes.raised(&r.approval_id);
    }

    pub(crate) fn withdraw(&self, id: &str) {
        self.ledger.withdraw(id);
        self.codes.end(id);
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

/// The daemon's own process id and the processes Delphi launched under it: a span, a host session, a tool. Delphi launches them as
/// children of the daemon, so a peer that descends from the daemon is one of them (or something one of them started), and it is never
/// sent a code (`specs/058` §26.3 item 3). A parent chain that cannot be read fails closed.
fn not_launched_by_delphi(peer: Option<i32>) -> bool {
    let me = std::process::id() as i32;
    let Some(mut pid) = peer else { return false };
    for _ in 0..64 {
        if pid == me {
            return false;
        }
        if pid <= 1 {
            return true;
        }
        let out = std::process::Command::new("ps").args(["-o", "ppid=", "-p", &pid.to_string()]).output();
        match out.ok().filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|t| t.trim().parse::<i32>().ok()) {
            Some(parent) => pid = parent,
            None => return false,
        }
    }
    false
}

/// What the client says it answered: the card it rendered.
pub struct Asked<'a> {
    pub workspace: &'a str,
    pub id: &'a str,
    pub hash: &'a str,
    pub plan_hash: &'a str,
    pub instance: &'a str,
}

/// The terminal's report with an `approval.challenge`: both stdin and stdout are the device of the `/dev/tty` it opened, and what it
/// saw of a relay (variable names and parent process names only; never values).
pub struct ChallengeReport {
    pub own_tty: bool,
    pub env: Vec<String>,
    pub parents: Vec<String>,
    pub ancestry_known: bool,
}

/// What marks a relay for the card code (`specs/058` §26.3 item 3): the multiplexer and `ssh` variables and parents. Names only.
const CODE_RELAY_ENV: [&str; 5] = ["TMUX", "STY", "SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"];
const CODE_RELAY_PARENTS: [&str; 7] = ["tmux", "screen", "script", "expect", "byobu", "zellij", "sshd"];

impl ChallengeReport {
    fn relayed(&self) -> bool {
        self.env.iter().any(|e| CODE_RELAY_ENV.contains(&e.as_str())) || self.parents.iter().any(|p| CODE_RELAY_PARENTS.iter().any(|r| p.contains(r)))
    }

    pub fn of(r: &Value) -> ChallengeReport {
        let names = |k: &str| r[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>());
        let parents = names("parents");
        ChallengeReport { own_tty: flag(r, "stdin_tty") && flag(r, "stdout_tty"), env: names("env").unwrap_or_default(), ancestry_known: parents.is_some(), parents: parents.unwrap_or_default() }
    }
}

/// One `approval.attempt`: what the console rendered, the action it asks for, and the code it typed.
pub struct Attempt<'a> {
    pub workspace: &'a str,
    pub id: &'a str,
    pub card_hash: &'a str,
    pub plan_hash: &'a str,
    pub edit_hash: &'a str,
    pub action: &'a str,
    pub code: &'a str,
}

/// Why an attempt is refused: the reason the RPC reports.
#[derive(Debug, PartialEq, Eq)]
pub enum AttemptError {
    Reason(&'static str),
}

impl From<CodeRefusal> for AttemptError {
    fn from(r: CodeRefusal) -> Self {
        AttemptError::Reason(r.reason())
    }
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
        self.resolve_gated_with(kind, form, evidence, a, answer, by, None, None)
    }

    /// [`Broker::resolve_gated`] with more fields for the audit record (never a secret).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_gated_with(&self, kind: ClientKind, form: Form, evidence: Option<Evidence>, a: &Asked<'_>, answer: Answer, by: &str, extra: Option<Value>, check: Option<&dyn Fn(&Request) -> Result<(), Refusal>>) -> Result<Resolution, GateError> {
        let who = self.gate.who(kind, true).map_err(GateError::Refused)?;
        let s = Submission { workspace: a.workspace.into(), card_id: a.id.into(), card_hash: a.hash.into(), plan_hash: a.plan_hash.into(), instance: a.instance.into(), edit: None, form, evidence };
        // Run under the broker's lock after its own checks: the ledger's token is spent only for an answer that will commit, and the
        // audit record is stored with the winning resolution (a refused answer leaves the card pending; a loser leaves no record).
        let mut step = |card: &Request| -> Result<Value, Refusal> {
            let now = Instant::now();
            if let Some(check) = check {
                check(card)?;
            }
            let token = self.gate.ledger.answer(&who, &s, now)?;
            self.gate.ledger.consume(&token, &plan_hash_of(card), now)?;
            let mut rec = Ledger::record(&token);
            if kind == ClientKind::App {
                // What the daemon cannot check itself: the window's `trusted` and `on_button` are the renderer's own report (§24.14
                // E3-6 item 3 wants a confirmation minted in the Tauri side's trusted UI; that is not built). Only `past_guard` is the bridge's.
                rec["renderer_claims"] = json!(["trusted", "on_button"]);
            }
            if let (Some(Value::Object(more)), Some(obj)) = (&extra, rec.as_object_mut()) {
                obj.extend(more.clone());
                if check.is_some() {
                    obj.insert("strikes".into(), json!(self.gate.codes.strikes(a.id)));
                }
            }
            Ok(rec)
        };
        self.resolve_with(a.workspace, a.id, a.hash, answer, by, Some(&mut step))
    }

    /// `approval.challenge`: the card code, for the console session that may hold it, or why none is sent (`no_terminal_evidence`).
    /// The card must be pending, the report must show both ttys and no relay, the peer must not descend from a process Delphi launched,
    /// and the request's budget and cap must allow it (`specs/058` §26.3 item 3). Nothing here is logged or put in an event.
    pub fn challenge(&self, id: &str, session: u64, peer_pid: Option<i32>, report: &ChallengeReport) -> Result<String, CodeRefusal> {
        let no = CodeRefusal::NoTerminalEvidence;
        if !report.own_tty || !report.ancestry_known || report.relayed() || !self.peer_allowed(peer_pid) {
            return Err(no);
        }
        let _order = self.gate.attempts.lock().unwrap();
        // Under the broker's lock: the card's instance and the code drawn for it are of the same generation.
        self.under_pending(id, |_| match self.gate.ledger.instance_of(id) {
            Some(instance) => self.gate.codes.offer(id, &instance, session),
            None => Err(no),
        })
        .unwrap_or(Err(no))
    }

    /// Tests that cannot give a real peer process (the test process is the daemon's own) let any peer be eligible.
    #[cfg(test)]
    pub(crate) fn allow_any_peer(&self) {
        self.gate.any_peer.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn peer_allowed(&self, peer: Option<i32>) -> bool {
        #[cfg(test)]
        if self.gate.any_peer.load(std::sync::atomic::Ordering::SeqCst) {
            return true;
        }
        not_launched_by_delphi(peer)
    }

    /// `approval.challenge_withdraw`: end the challenge for good, if `session` is the one that received it.
    pub fn challenge_withdraw(&self, id: &str, session: u64, instance: Option<&str>) -> bool {
        let _order = self.gate.attempts.lock().unwrap();
        self.gate.codes.withdraw(id, session, instance)
    }

    /// `approval.attempt`: one step in the broker's critical section (`specs/058` §26.3 item 4). The card must be pending, the session the
    /// one that was challenged, the strikes unspent, the hashes the ones rendered, the deadline not passed and the action allowed for the
    /// card; a refused action spends no strike. Then the code is compared in constant time (a mismatch spends a strike), and a match
    /// resolves the card in the same step with `tty_card_code` evidence.
    pub fn attempt(&self, session: u64, a: &Attempt<'_>, by: &str) -> Result<Resolution, AttemptError> {
        let _order = self.gate.attempts.lock().unwrap();
        let gone = AttemptError::Reason("card_resolved");
        if !a.edit_hash.is_empty() {
            return Err(AttemptError::Reason("edit_mismatch"));
        }
        let answer = match a.action {
            "once" => Answer::Allow,
            "similar" => Answer::AllowSimilar,
            "session" => Answer::AllowSession,
            _ => return Err(AttemptError::Reason("unknown_action")),
        };
        let Some(instance) = self.gate.ledger.instance_of(a.id) else { return Err(gone) };
        // Every check that depends on the card's current state runs inside the broker's critical section (the card cannot be raised
        // again between a check and the answer): the instance, the session, the strikes, the plan, then the code itself.
        let why = std::cell::Cell::new(None::<AttemptError>);
        let check = |card: &Request| -> Result<(), Refusal> {
            let no = |e: AttemptError| {
                why.set(Some(e));
                Refusal::Stale
            };
            if self.gate.ledger.instance_of(a.id).as_deref() != Some(instance.as_str()) {
                return Err(no(AttemptError::Reason("card_replaced")));
            }
            self.gate.codes.precheck(a.id, &instance, session).map_err(|e| no(e.into()))?;
            if plan_hash_of(card) != a.plan_hash {
                return Err(no(AttemptError::Reason("plan_changed")));
            }
            self.gate.codes.compare(a.id, a.code).map_err(|e| no(e.into()))
        };
        let ev = Evidence { kind: OriginKind::TtyCardCode, pasted: false, inserted: false, paste_observed: true };
        let asked = Asked { workspace: a.workspace, id: a.id, hash: a.card_hash, plan_hash: a.plan_hash, instance: &instance };
        // The strike count is read inside the step too, after the comparison, so the record is the budget at the winning attempt.
        let extra = json!({"code_matched": true, "action": a.action});
        match self.resolve_gated_with(ClientKind::Chat, Form::BoundAction, Some(ev), &asked, answer, by, Some(extra), Some(&check)) {
            Ok(r) => Ok(r),
            Err(GateError::Resolve(ResolveError::Gone { resolution: Some(Resolution::TimedOut), .. })) => Err(AttemptError::Reason("card_expired")),
            Err(GateError::Resolve(ResolveError::Gone { .. })) => Err(gone),
            Err(GateError::Resolve(ResolveError::PayloadMismatch)) => Err(AttemptError::Reason("card_changed")),
            Err(GateError::Resolve(ResolveError::WrongWorkspace)) => Err(AttemptError::Reason("wrong_workspace")),
            Err(GateError::Resolve(ResolveError::SimilarNotAllowedForRed)) => Err(AttemptError::Reason("action_not_allowed")),
            Err(GateError::Resolve(_)) => Err(AttemptError::Reason("card_changed")),
            Err(GateError::Refused(_)) => Err(why.take().unwrap_or(AttemptError::Reason("no_terminal_evidence"))),
        }
    }

    /// The audit record of a card's gated answer (operator, client, origin, `paste_observed`, ids and hashes; no secret), once.
    pub fn take_origin(&self, id: &str) -> Option<Value> {
        self.gate.origins.lock().unwrap().remove(id)
    }
}

fn flag(p: &Value, k: &str) -> bool {
    p[k].as_str() == Some("1") || p[k].as_bool() == Some(true)
}

/// The app's report of one button press (every parameter of `app.approval_resolve` is a string, so a flag is `"1"`): `trusted` is the
/// renderer's `isTrusted`, `on_button` that it was the card's own button, `past_guard` that the focus guard had passed.
pub fn app_evidence_of(p: &Value) -> Option<Evidence> {
    app_evidence(&AppInput { is_trusted: flag(p, "trusted"), on_card_button: flag(p, "on_button"), after_focus_guard: flag(p, "past_guard"), from_key_events: false, pasted: false, inserted: false })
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

    fn console_report() -> ChallengeReport {
        ChallengeReport::of(&json!({"stdin_tty": true, "stdout_tty": true, "env": ["PATH"], "parents": ["zsh"]}))
    }

    fn attempt_of<'a>(c: &'a Value, action: &'a str, code: &'a str) -> Attempt<'a> {
        let a = asked(c);
        Attempt { workspace: a.workspace, id: a.id, card_hash: a.hash, plan_hash: a.plan_hash, edit_hash: "", action, code }
    }

    fn reason(r: Result<Resolution, AttemptError>) -> &'static str {
        match r {
            Ok(_) => "ok",
            Err(AttemptError::Reason(w)) => w,
        }
    }

    fn open_peers(b: &Broker) {
        b.gate.any_peer.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// `specs/058` §26.3: the code is sent only to a console that shows no relay and whose peer is not Delphi's own; it is in no card.
    #[tokio::test]
    async fn a_code_goes_only_to_a_console_with_a_terminal_that_is_not_delphis_own() {
        let b = Broker::new("ap_");
        let r = card(&b, "t1");
        let c = b.card(&r);
        let id = &r.approval_id;
        assert!(b.challenge(id, 1, None, &console_report()).is_err(), "an unknown peer fails closed");
        open_peers(&b);
        for bad in [json!({"stdin_tty": true, "stdout_tty": false, "env": [], "parents": []}), json!({"stdin_tty": true, "stdout_tty": true, "env": ["TMUX"], "parents": []}), json!({"stdin_tty": true, "stdout_tty": true, "env": ["SSH_TTY"], "parents": []}), json!({"stdin_tty": true, "stdout_tty": true, "env": [], "parents": ["sshd"]}), json!({"stdin_tty": true, "stdout_tty": true, "env": []})] {
            assert!(b.challenge(id, 1, Some(1), &ChallengeReport::of(&bad)).is_err(), "{bad}");
        }
        assert!(b.challenge("ap_nope", 1, Some(1), &console_report()).is_err(), "no such card");
        let code = b.challenge(id, 1, Some(1), &console_report()).unwrap();
        assert_eq!(code.len(), 4);
        assert!(!c.to_string().contains(&code) && !b.get(id).unwrap().event_payload().to_string().contains(&code), "the code is in no card");
    }

    #[tokio::test]
    async fn a_correct_code_allows_and_is_audited_without_the_code() {
        let b = Broker::new("ap_");
        open_peers(&b);
        let r = card(&b, "t1");
        let c = b.card(&r);
        let code = b.challenge(&r.approval_id, 7, Some(1), &console_report()).unwrap();
        assert_eq!(reason(b.attempt(8, &attempt_of(&c, "once", &code), "console-8")), "wrong_session", "another session");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", &code.to_lowercase()), "console-7")), "ok", "case does not matter");
        let o = b.take_origin(&r.approval_id).unwrap();
        assert_eq!(o["origin"], "tty_card_code");
        assert_eq!(o["code_matched"], true);
        assert!(!o.to_string().contains(&code));
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", &code), "console-7")), "card_resolved", "a second attempt finds the card gone");
    }

    #[tokio::test]
    async fn three_wrong_codes_spend_the_budget_and_a_refused_action_spends_none() {
        let b = Broker::new("ap_");
        open_peers(&b);
        let r = card(&b, "t1");
        let c = b.card(&r);
        let id = &r.approval_id;
        let code = b.challenge(id, 7, Some(1), &console_report()).unwrap();
        let wrong = if code == "2222" { "3333" } else { "2222" };
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "bogus", wrong), "c")), "unknown_action");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", wrong), "c")), "card_code_mismatch");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", wrong), "c")), "card_code_mismatch");
        // a reconnect is a new session: it is not the one that was challenged
        assert_eq!(reason(b.attempt(9, &attempt_of(&c, "once", &code), "c")), "wrong_session");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", wrong), "c")), "card_code_mismatch");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", &code), "c")), "strikes_spent", "the right code after the third strike");
        assert!(b.challenge(id, 9, Some(1), &console_report()).is_err(), "no new code once the budget is spent");
        assert!(b.get(id).is_some(), "the card is still answerable in the app");
        assert!(b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&c), Answer::Allow, "app:k").is_ok());
    }

    #[tokio::test]
    async fn similar_on_a_red_card_is_refused_before_the_code_is_compared() {
        let b = Broker::new("ap_");
        open_peers(&b);
        let red = b.request(Request { tier: Tier::Red, ..b.get(&card(&b, "t3").approval_id).unwrap() });
        let r = b.get(&red.approval_id).unwrap();
        let c = b.card(&r);
        let code = b.challenge(&r.approval_id, 7, Some(1), &console_report()).unwrap();
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "similar", &code), "c")), "action_not_allowed");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "session", &code), "c")), "action_not_allowed");
        assert_eq!(b.gate.codes.strikes(&r.approval_id), 0, "no strike for a refused action");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", &code), "c")), "ok");
    }

    #[tokio::test]
    async fn a_withdrawn_challenge_ends_the_terminal_and_a_changed_plan_or_hash_is_refused() {
        let b = Broker::new("ap_");
        open_peers(&b);
        let r = card(&b, "t1");
        let c = b.card(&r);
        let code = b.challenge(&r.approval_id, 7, Some(1), &console_report()).unwrap();
        let mut a = attempt_of(&c, "once", &code);
        a.plan_hash = "other";
        assert_eq!(reason(b.attempt(7, &a, "c")), "plan_changed");
        let mut a = attempt_of(&c, "once", &code);
        a.card_hash = "other";
        assert_eq!(reason(b.attempt(7, &a, "c")), "card_changed");
        assert!(!b.challenge_withdraw(&r.approval_id, 8, None), "only the session that was challenged may withdraw");
        assert!(b.challenge_withdraw(&r.approval_id, 7, None));
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", &code), "c")), "no_terminal_evidence", "withdrawn for good");
        assert!(b.challenge(&r.approval_id, 7, Some(1), &console_report()).is_err());
        assert!(b.resolve_gated(ClientKind::App, Form::BoundAction, button(), &asked(&c), Answer::Allow, "app:k").is_ok(), "the app still can");
    }

    #[tokio::test]
    async fn a_reissued_card_voids_the_code_of_the_earlier_one() {
        let b = Broker::new("ap_");
        open_peers(&b);
        let r = card(&b, "t1");
        let c = b.card(&r);
        let code = b.challenge(&r.approval_id, 7, Some(1), &console_report()).unwrap();
        b.gate.raise(&r, Duration::from_secs(120));
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", &code), "c")), "card_replaced");
    }

    /// Reissued under the same id with the same hashes and a new deadline: an answer made for the earlier card is refused, an earlier
    /// card's timer ends nothing of the later one, and the strikes carry over.
    #[tokio::test(start_paused = true)]
    async fn the_same_card_raised_again_with_the_same_hashes_refuses_the_old_answer_and_keeps_the_budget() {
        let b = Broker::new("ap_");
        open_peers(&b);
        let r = Request { timeout: Duration::from_secs(60), ..card(&b, "t1") };
        let (id, c1) = (r.approval_id.clone(), b.card(&r));
        let code1 = b.challenge(&id, 7, Some(1), &console_report()).unwrap();
        let wrong = if code1 == "2222" { "3333" } else { "2222" };
        assert_eq!(reason(b.attempt(7, &attempt_of(&c1, "once", wrong), "c")), "card_code_mismatch");
        // the same id, payload and plan: a new generation with a new deadline
        let _w = b.request(Request { timeout: Duration::from_secs(120), ..r.clone() });
        let c2 = b.card(&r);
        assert_ne!(c1["instance"], c2["instance"]);
        assert_eq!(c1["payload_blake3"], c2["payload_blake3"]);
        assert_eq!(reason(b.attempt(7, &attempt_of(&c1, "once", &code1), "c")), "card_replaced", "the old code is void");
        let code2 = b.challenge(&id, 7, Some(1), &console_report()).unwrap();
        assert_ne!(code1, code2, "a replacement excludes every earlier code of the request");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c1, "once", &code2), "c")), "card_replaced", "an answer bound to the old instance never answers the new card");
        // the first generation's timer fires at 60 s and ends nothing of the second
        tokio::time::sleep(Duration::from_secs(61)).await;
        assert!(b.get(&id).is_some(), "the earlier timer did not end the later card");
        assert_eq!(b.gate.codes.strikes(&id), 1, "strikes carried over, and the earlier timer did not clear them");
        assert_eq!(reason(b.attempt(7, &attempt_of(&c2, "once", &code2), "c")), "ok");
    }

    #[tokio::test]
    async fn a_withdraw_names_its_generation_and_the_ninth_draw_is_never_made() {
        let b = Broker::new("ap_");
        open_peers(&b);
        let r = card(&b, "t1");
        let id = r.approval_id.clone();
        let old = b.card(&r)["instance"].as_str().unwrap().to_string();
        b.challenge(&id, 7, Some(1), &console_report()).unwrap();
        let _w = b.request(r.clone());
        let code = b.challenge(&id, 7, Some(1), &console_report()).unwrap();
        assert!(!b.challenge_withdraw(&id, 7, Some(&old)), "a withdraw for the earlier card ends nothing of the later one");
        let c = b.card(&r);
        assert_eq!(reason(b.attempt(7, &attempt_of(&c, "once", &code), "c")), "ok");
        let r = card(&b, "t2");
        for n in 1..=9 {
            let again = b.request(r.clone());
            let _ = again;
            let got = b.challenge(&r.approval_id, 7, Some(1), &console_report());
            assert_eq!(got.is_ok(), n <= 8, "draw {n}");
        }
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
    async fn only_a_dispatch_card_names_its_own_plan_hash() {
        let b = Broker::new("ap_");
        let r = card(&b, "t1");
        let forged = Request { payload: json!({"path": "x", "plan_hash": "forged"}), ..r.clone() };
        assert_ne!(plan_hash_of(&forged), "forged", "a tool card's payload does not choose its plan hash");
        let dispatch = Request { tool: "dispatch_agent".into(), payload: json!({"plan_hash": "ph1"}), ..r };
        assert_eq!(plan_hash_of(&dispatch), "ph1");
    }
}
