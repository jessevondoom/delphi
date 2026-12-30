//! The daemon: a token-authenticated JSON-RPC server on a Unix socket (`specs/005` §2.1).
//!
//! Security invariants enforced here:
//! * the socket is created `0600` inside a `0700` directory, and the peer's UID must equal ours;
//! * **every connection needs a capability token** (`console` or `narrator` scope). A connection
//!   that presents none, or a wrong one, is closed before it receives any event, snapshot or
//!   stream. Only `hello` and `auth.issue` may be called before authentication;
//! * tokens are issued over the spawn pipe, or to a peer that is attached to an interactive
//!   terminal (`auth.issue`), and never while an unsandboxed command is running (that needs a
//!   console confirmation);
//! * privileged RPCs require the `console` scope;
//! * **the app socket issues no token** (`specs/120`). A connection there is sent a fresh nonce and must answer with a
//!   signature by a key a terminal paired, over that nonce, this daemon's instance id, the protocol major and the socket's
//!   path; nothing else opens a session. A pairing ticket is given only to a console client attached to a terminal, is good
//!   once and for a minute. There is no lockout (`specs/120` §3 item 4, as amended by `specs/129` §10.1): every connection within
//!   the limits on unproven connections (per peer and for the socket) is sent the challenge, and a refusal costs the caller, whose
//!   answer waits longer with each failure ([`crate::app_refusals`]). A valid signature is answered at once, whatever others failed.
//!   A session calls only the methods of the grants its key holds *now* ([`crate::app_keys::GRANTS`]), and ends the moment
//!   its key is revoked; the requests the key started that have not ended are then cancelled ([`Extension::app_requests_cancel`],
//!   `specs/129` §10.2).

use crate::app_keys::{self, AppKey, CallRefused, KeyStore};
use crate::app_refusals::{LogNow, PeerId, RefusalCost, RefusalLog};
use crate::hub::{ClientQueue, Hub, DEFAULT_QUEUE_CAP};
use crate::peer::controlling_tty;
use crate::proto::{code, Notification, Request, Response, RpcError, Scope, PROTOCOL_MAJOR, RESTART_HINT};
use crate::seat::{self, Claim, Refusal, Seat};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, Notify};

/// The only methods the narrator socket answers (besides the `hello` handshake). Read-only, by name.
pub const NARRATOR_METHODS: [&str; 12] = ["session.ping", "events.subscribe", "session.snapshot", "observe.snapshot", "observe.state", "kb.search", "kb.get", "usage.get", "budget.get", "approval.list", "permissions.get", "ratify.list"];

/// The only methods the relay socket answers (besides the `hello` handshake): read the outstanding cards and the
/// budget, answer a card through the relay's own narrower method, and listen. Everything else is refused by name.
pub const RELAY_METHODS: [&str; 5] = ["session.ping", "events.subscribe", "approval.list", "approval.relay_resolve", "budget.get"];

/// The only methods the host socket answers (besides the `hello` handshake): stage a lesson or a summary as untrusted
/// content, and keep or read one handoff (`specs/062` §8). A host cannot start work, read events or approve anything.
pub const HOST_METHODS: [&str; 36] = [
    "session.ping",
    "host.search_kb",
    "host.propose_note",
    "host.propose_kb_entry",
    "host.propose_kb_page",
    "host.record_finding",
    "host.flag_wrong",
    "host.request_test_authorization",
    "host.record_session_summary",
    "host.handoff_put",
    "host.handoff_get",
    "host.recall_sessions",
    "host.ingest_transcript",
    "host.request_help",
    "host.help_result",
    "host.request_council",
    "host.council_status",
    "host.council_result",
    "host.council_open",
    "host.council_frame",
    "host.council_brief",
    "host.council_submit",
    "host.council_choose",
    "host.request_research",
    "host.research_status",
    "host.research_result",
    "host.record_research",
    "host.capture_source",
    "host.research_feed",
    "host.cancel_job",
    "host.route_decided",
    "host.reads_seen",
    "host.ask_family",
    "host.ask_result",
    "host.review",
    "host.messages_appended",
];

/// The console methods that pair, list, revoke and grant the desktop app's keys (`specs/120` §2, §5, §13.1) and that list and approve
/// a pending update (§13.2 item 5). All need the console scope; the ones that change what a key may do or approve something (all
/// but the three lists, `app.keys`, `app.pair_pending` and `app.update_pending`) also need the caller to be attached to a terminal,
/// as `auth.issue` does.
/// The record of an `answer` or `control` call (`specs/138a` AC-15). The server reports one only for a call it refused before the engine
/// heard of it ([`Daemon::app_may_call`]); the engine writes the rest.
pub const APP_REQUEST_EVENT: &str = "app.request";
pub const APP_ADMIN_METHODS: [&str; 8] = ["auth.pair_ticket", "app.keys", "app.revoke", "app.grant", "app.pair_pending", "app.pair_approve", "app.update_pending", "app.update_approve"];
/// The two of [`APP_ADMIN_METHODS`] that belong to the extension, which holds the pending update (`Extension::app_update_admin`).
pub const APP_UPDATE_ADMIN_METHODS: [&str; 2] = ["app.update_pending", "app.update_approve"];

/// Pairing tickets that may be outstanding at once.
pub const MAX_TICKETS: usize = 4;
/// Pairing requests by code that may be pending at once, how many may be made in an hour, and how many wrong codes cancel one
/// (`specs/120` §13.1 item 4).
pub const MAX_PAIR_PENDING: usize = 3;
pub const MAX_PAIR_PER_HOUR: usize = 6;
pub const MAX_WRONG_CODES: u8 = 3;
/// Unauthenticated connections on the app socket at once (a local program that opens many holds one place each, and no more).
pub const MAX_UNAUTH: usize = 8;
/// Of those, how many one peer may hold, counting its connections that wait out a refusal (`specs/129` §10.1). A connection that waits
/// for its pairing code holds no place here.
pub const MAX_UNAUTH_PER_PEER: usize = 3;
/// Connections waiting out a refusal at once, on the whole socket. One more is closed at once, with no answer. They hold no place
/// among the unproven connections, so a flood of refusals cannot fill the places a valid key needs.
pub const MAX_PENALISED: usize = 16;
/// How long past its request's time an answered pairing request is kept for its app to collect.
const ANSWERED_KEPT: Duration = Duration::from_secs(60);

/// A request line larger than this closes the connection.
pub const MAX_LINE: usize = 1024 * 1024;

/// Where the daemon records what happened on the app socket (`app.paired`, `app.refused`, `app.revoked`, `app.granted`,
/// `app.expired`): the engine writes each as an event. The payload holds a key's short name, a grant's name and a fixed reason,
/// never anything a peer sent as free text.
pub type AppAudit = Arc<dyn Fn(&str, Value) + Send + Sync>;

/// Is a pairing request still worth keeping? A pending one while it is good; an answered one (approved or cancelled) until its app has
/// collected the answer, or a minute past the request's time.
fn pair_kept(p: &PairReq, now: Instant, ttl: Duration) -> bool {
    now.duration_since(p.issued) <= if matches!(p.outcome, PairOutcome::Pending) { ttl } else { ttl + ANSWERED_KEPT }
}

/// What a connection on the app socket holds before it proves a key.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    /// A place among the unproven connections, the socket's and its peer's.
    Unproven,
    /// Waiting for its pairing code: the socket's place only, so the peer may still connect (`specs/129` §10.1).
    Pairing,
    /// Waiting out a refusal: a place among those, and its peer's.
    Penalised,
}

/// The places a connection holds before it proves a key, given back when its handshake ends.
struct UnauthSlot<'a> {
    daemon: &'a Daemon,
    peer: PeerId,
    held: Held,
}

impl UnauthSlot<'_> {
    /// Move to `to`, giving back what the old state held and taking what the new one needs. `false` (nothing changed) when the
    /// places for those waiting out a refusal are all taken.
    fn shift(&mut self, to: Held) -> bool {
        let mut st = self.daemon.app.lock().unwrap();
        if to == Held::Penalised && st.penalised >= MAX_PENALISED {
            return false;
        }
        AppState::release(&mut st, self.peer, self.held);
        match to {
            Held::Unproven | Held::Pairing => st.unauth += 1,
            Held::Penalised => st.penalised += 1,
        }
        if to != Held::Pairing {
            *st.per_peer.entry(self.peer).or_insert(0) += 1;
        }
        self.held = to;
        true
    }
}

impl Drop for UnauthSlot<'_> {
    fn drop(&mut self) {
        let mut st = self.daemon.app.lock().unwrap();
        AppState::release(&mut st, self.peer, self.held);
    }
}

/// What an app is told when its pairing request by code is refused: the limit, by name. The reason word is also what the log keeps.
fn pair_refusal_text(reason: &str) -> &'static str {
    match reason {
        "too_many_pending" => "3 pairing requests are waiting for an operator already; try again in two minutes",
        "too_many_requests_this_hour" => "6 pairing requests were made in the last hour; try again later",
        "already_paired" => "this key is paired already",
        "key_record_full" => "the daemon holds as many keys as it keeps; revoke one first",
        "bad_public_key" => "that is not a public key",
        _ => "pairing was refused",
    }
}

/// A pairing ticket (`specs/120` §2 item 2): 32 random bytes, one use, good until `issued + ticket_ttl`. Kept in memory only.
struct Ticket {
    secret: String,
    /// The short name the key will have, decided when the ticket is made so the terminal can print it.
    name: String,
    issued: Instant,
    /// The operator's answer to the `private` offer (`specs/138b` OD-4), typed at the terminal that asked for the ticket. It gives
    /// `private` only where the carrier guards the key ([`app_keys::pairing_grants_with`]).
    private: bool,
}

/// What became of a pairing request by code, until the connection that filed it is told.
enum PairOutcome {
    Pending,
    /// The operator typed the code: the key is recorded with these grants.
    Approved(Vec<String>),
    /// Too many wrong codes.
    Cancelled,
}

/// A pairing request by code (`specs/120` §13.1): kept in memory only, bound to the public key and to this daemon's instance.
struct PairReq {
    /// The name the key will have, also the request's id on the console.
    name: String,
    /// Six characters of the code alphabet, no dash.
    code: String,
    public_key: String,
    app_version: String,
    issued: Instant,
    wrong: u8,
    outcome: PairOutcome,
}

#[derive(Default)]
struct AppState {
    tickets: Vec<Ticket>,
    pairs: Vec<PairReq>,
    /// When the requests of the last hour were made.
    pair_times: VecDeque<Instant>,
    /// What refusals cost, per peer, per claimed name and for the socket; and the `app.refused` log's count.
    cost: RefusalCost,
    refusal_log: RefusalLog,
    /// Open sessions by client id: the key's name, and what ends the session at once.
    sessions: HashMap<u64, (String, Arc<Notify>)>,
    /// Connections on the app socket that have not proved a key.
    unauth: usize,
    /// Of those (the ones waiting for a pairing code aside), and of those waiting out a refusal, how many each peer holds.
    per_peer: HashMap<PeerId, usize>,
    /// Connections waiting out a refusal.
    penalised: usize,
    /// The last few tickets that were used, with what became of each: (ticket name, outcome, key name).
    spent: VecDeque<(String, String, String)>,
}

impl AppState {
    /// Give back what a connection in state `held` held.
    fn release(st: &mut AppState, peer: PeerId, held: Held) {
        match held {
            Held::Unproven | Held::Pairing => st.unauth = st.unauth.saturating_sub(1),
            Held::Penalised => st.penalised = st.penalised.saturating_sub(1),
        }
        if held != Held::Pairing {
            if let Some(n) = st.per_peer.get_mut(&peer) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    st.per_peer.remove(&peer);
                }
            }
        }
    }
}

/// What `dispatch` knows about the connection besides its scope.
struct Peer {
    pid: Option<i32>,
    /// The key's short name, on the app socket.
    app: Option<String>,
    /// Set when an app session's key is found gone from the record: the refusal just sent is the session's last word.
    gone: AtomicBool,
    /// The seat generation this connection was bound under, when it claimed the driver seat (`specs/136` §3.2 item 6). Only a console
    /// claims it (`specs/136` §13 item 1): an app connection is never bound.
    driver: Mutex<Option<u64>>,
    /// The peer's OS user, from the socket's credentials (`specs/138b` §19.16 item 2: a `ratify` method from a connection that is not on this
    /// machine as the operator's own OS user is refused).
    uid: u32,
}

/// May a `ratify` method be taken from this peer (`specs/138b` §19.16 item 2)? Only from a local process (the socket names a real pid,
/// above 0) of the daemon's own OS user.
/// Is this call a ratification (`specs/138b` §19.16 item 2): an `app.ratify_*` method, or `app.pending_ratify` or `app.pending_discard` of a
/// change an agent staged for `/ratify` (§19.9 item 6, its id `sp-…`): GOVERNANCE §5.7 counts the first as the app's approval of a governed
/// change, and the second writes the governed file back (or removes a new one), so both are held to this machine.
fn is_ratification(method: &str, params: &Value) -> bool {
    app_keys::RATIFY_METHODS.contains(&method) || (matches!(method, "app.pending_ratify" | "app.pending_discard") && params["entry_id"].as_str().is_some_and(|i| i.starts_with("sp-")))
}

fn ratify_from_here(pid: Option<i32>, peer_uid: u32, daemon_uid: u32) -> bool {
    matches!(pid, Some(p) if p > 0) && peer_uid == daemon_uid
}

/// An app key proven by its `app.hello` (`specs/120` §3): the key's name, and the reply still to be sent. The app never claims the
/// seat (`specs/138a` §13.2 item 1).
struct AppProven {
    name: String,
    id: Value,
    result: Value,
}

/// Who is calling an extension method.
#[derive(Debug, Clone, Copy)]
pub struct CallContext {
    pub scope: Scope,
    pub client_id: u64,
}

pub type RpcOutcome = Result<Value, RpcError>;
pub type RpcFuture = Pin<Box<dyn Future<Output = Option<RpcOutcome>> + Send>>;

/// Where the engine plugs in. `call` returns `None` for a method it does not handle. Scope checks for
/// privileged methods are the extension's job; the server has already authenticated the connection.
pub trait Extension: Send + Sync {
    fn call(&self, method: &str, params: Value, ctx: CallContext) -> RpcFuture;

    /// One of the `request` grant's methods ([`crate::app_keys::REQUEST_METHODS`], `specs/120` §4.2), asked on the app socket by the
    /// key named `key`. The server calls this only for an app session whose key holds the grant now, and calls nothing else for
    /// these methods: [`Extension::call`] is never offered them, so no console, narrator, relay or host client reaches them.
    /// An extension that does not answer them leaves this as it is.
    fn app_request(&self, key: &str, method: &str, params: Value) -> RpcFuture {
        let _ = (key, method, params);
        Box::pin(async { None })
    }

    /// One of the `answer` or `control` grants' methods ([`crate::app_keys::is_act_method`], `specs/138a` §2.1 item 6), asked on the
    /// app socket by the key named `key`. The server calls this only for an app session whose key holds the grant at this call, and
    /// calls nothing else for these methods. The extension reads the key's grants again, acts with no rate tally, and writes
    /// `app.request`. For `app.daemon_stop` it only checks and records: the server shuts down after an `Ok` answer.
    fn app_act(&self, key: &str, method: &str, params: Value) -> RpcFuture {
        let _ = (key, method, params);
        Box::pin(async { None })
    }

    /// Any other method asked on the app socket, by the key named `key`, after the server checked that the key's grants offer it.
    /// The name is the key's identity, not a grant: it lets the extension read the key's record again (`specs/146` §17.1 item 5: an
    /// export appends the learning signal only when the key holds `control`), and reaches nothing [`Extension::call`] does not answer
    /// for the app scope. The default is [`Extension::call`].
    fn app_call(&self, key: &str, method: &str, params: Value, ctx: CallContext) -> RpcFuture {
        let _ = key;
        self.call(method, params, ctx)
    }

    /// Does every unattended seat run under 137 S3's carrier sandbox, proved by a run (`specs/138a` §2.1 item 1)? Asked at each pairing
    /// ticket and each terminal pairing, so the answer follows the configuration as it is now. An extension that cannot say leaves this
    /// as it is: no, and a key paired from a terminal holds `read` and `request`.
    fn carrier_sandbox_on(&self) -> bool {
        false
    }

    /// `app.update_pending` and `app.update_approve` ([`APP_UPDATE_ADMIN_METHODS`], `specs/120` §13.2 item 5). The server has already
    /// checked that the caller is a console client and, for the approval, attached to a terminal. An extension that holds no pending
    /// update leaves this as it is.
    fn app_update_admin(&self, method: &str, params: Value) -> RpcFuture {
        let _ = (method, params);
        Box::pin(async { None })
    }

    /// The key `key` was revoked (`whole`), or lost its `request` grant: cancel every request it started that has not ended
    /// (`specs/120` §2 item 8 as amended by `specs/129` §10.2). The server calls this after the record no longer holds the key or
    /// the grant and its sessions are closed, so no new request of the key is admitted past the extension's own second look at the
    /// record. The answer is `{"cancelled": [request ids], "left_running": [{"request", "method"}]}`; an extension that starts no
    /// work for the app leaves this as it is.
    fn app_requests_cancel(&self, key: &str, whole: bool) -> RpcFuture {
        let _ = (key, whole);
        Box::pin(async { None })
    }
}

/// What [`Daemon::app_admin`] leaves for after the key lock is let go: an event to write, once the key's running requests are
/// cancelled when `cancel` says so (`specs/129` §10.2).
struct AdminAfter {
    key: String,
    /// `Some(whole)`: cancel the key's requests; `whole` when the key itself was revoked.
    cancel: Option<bool>,
    event: &'static str,
    payload: Value,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TtyPolicy {
    /// Production: `auth.issue` requires the peer to have a controlling terminal.
    Required,
    /// Tests only.
    #[cfg(any(test, feature = "test-support"))]
    Disabled,
}

pub struct DaemonConfig {
    pub home: PathBuf,
    pub workspace: PathBuf,
    pub tty_policy: TtyPolicy,
    pub queue_cap: usize,
    /// How long an unauthenticated connection may stay silent.
    pub auth_timeout: Duration,
    pub binary_version: String,
    /// How long a pairing ticket is good for (`specs/120` §2 item 2: 60 seconds).
    pub ticket_ttl: Duration,
    /// How long a run of refusals is remembered after its last one, and the window of the `app.refused` log's aggregation
    /// (`specs/129` §10.1: a minute).
    pub app_refusal_window: Duration,
    /// The wait before the answer to a peer's (or a name's) second refusal, doubling with each further one, and its cap (five seconds).
    pub app_refusal_delay: Duration,
    pub app_refusal_delay_cap: Duration,
    /// How long a pairing request by code is good for (`specs/120` §13.1 item 4: two minutes).
    pub pair_request_ttl: Duration,
    /// How often a connection that waits for its pairing request to be answered looks (`specs/120` §13.1).
    pub pair_poll: Duration,
    /// Connections on the app socket that have not proved a key (waiting in the handshake, or holding a pairing request) that may be open
    /// at once; one more is closed without a word.
    pub max_unauth: usize,
    /// Of those, how many one peer may hold, with its connections waiting out a refusal ([`MAX_UNAUTH_PER_PEER`]).
    pub max_unauth_per_peer: usize,
    /// The start attempt this daemon belongs to (`specs/137` §4.2 item 4): its public id, answered to a scope-less `ping` and in
    /// `hello`, and its secret, which the one `hello` that presents it within [`DaemonConfig::attempt_window`] trades for a console token.
    pub attempt: Option<(String, String)>,
    /// How long the attempt secret is good for, from the daemon's construction (the starter's start timeout).
    pub attempt_window: Duration,
    /// Refuse a seat-only method ([`crate::seat::SEAT_ONLY`]) from a connection without `driver` (`specs/136` 136-A1 §12.2 item 1).
    /// Off until the version-skew window of §3.2 item 11 ends, when every console that may attach sends `driver`.
    pub seat_required: bool,
}

impl DaemonConfig {
    pub fn new(home: PathBuf, workspace: PathBuf) -> DaemonConfig {
        DaemonConfig {
            home,
            workspace,
            tty_policy: TtyPolicy::Required,
            queue_cap: DEFAULT_QUEUE_CAP,
            auth_timeout: Duration::from_secs(5),
            binary_version: env!("CARGO_PKG_VERSION").to_string(),
            ticket_ttl: Duration::from_secs(60),
            app_refusal_window: Duration::from_secs(60),
            app_refusal_delay: crate::app_refusals::DELAY_BASE,
            app_refusal_delay_cap: crate::app_refusals::DELAY_CAP,
            pair_request_ttl: Duration::from_secs(120),
            pair_poll: Duration::from_millis(150),
            max_unauth: MAX_UNAUTH,
            max_unauth_per_peer: MAX_UNAUTH_PER_PEER,
            attempt: None,
            attempt_window: crate::spawn::START_TIMEOUT,
            seat_required: false,
        }
    }
}

pub struct Daemon {
    cfg: DaemonConfig,
    pub hub: Hub,
    console_token: String,
    narrator_token: String,
    relay_token: String,
    host_token: String,
    /// True while an unsandboxed (Amber) command runs: no new tokens without console confirmation.
    pub amber_active: AtomicBool,
    uid: u32,
    shutdown: Notify,
    stopped: AtomicBool,
    extension: Mutex<Option<Arc<dyn Extension>>>,
    /// This daemon process, as 32 hex digits: part of what the app signs, so a signature made for one daemon is no use to another.
    instance: String,
    keys: KeyStore,
    /// Tickets, refusals and open app sessions. Also the lock under which the key record is read and written.
    app: Mutex<AppState>,
    app_audit: Mutex<Option<AppAudit>>,
    /// The attempt secret and when it stops being good; taken (set to `None`) by the one `hello` that presents it.
    attempt_secret: Mutex<Option<(String, Instant)>>,
    /// The driver seat (`specs/136` §3.2). Claims and takes hold it for writing; a fenced commit holds it for reading for the whole
    /// call, so every commit is ordered before or after each take (136-A1 F2).
    /// Shared, so a fence can be held as an owned guard for the whole of a request's dispatch.
    seat: Arc<tokio::sync::RwLock<Seat>>,
    /// The seat's generation, readable without the lock (by a commit that already holds it for reading).
    seat_gen: AtomicU64,
}

pub fn random_token() -> io::Result<String> {
    use std::io::Read;
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{:02x}", x)).collect())
}

/// Random bytes from the same source as [`random_token`].
fn random_bytes<const N: usize>() -> io::Result<[u8; N]> {
    use std::io::Read;
    let mut b = [0u8; N];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b)
}

fn ct_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn read_line_limited<R: AsyncBufRead + Unpin>(r: &mut R) -> io::Result<Option<String>> {
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let avail = r.fill_buf().await?;
        if avail.is_empty() {
            return Ok(None); // EOF; a final unterminated line is dropped
        }
        match avail.iter().position(|b| *b == b'\n') {
            Some(i) => {
                buf.extend_from_slice(&avail[..i]);
                r.consume(i + 1);
                return Ok(Some(String::from_utf8_lossy(&buf).into_owned()));
            }
            None => {
                if buf.len() + avail.len() > MAX_LINE {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "request line too long"));
                }
                buf.extend_from_slice(avail);
                let n = avail.len();
                r.consume(n);
            }
        }
    }
}

impl Daemon {
    pub fn new(cfg: DaemonConfig) -> io::Result<Arc<Daemon>> {
        Daemon::with_hub(cfg, Hub::new())
    }

    /// A daemon that fans out through `hub`: the engine publishes to the same hub the clients attach to.
    pub fn with_hub(cfg: DaemonConfig, hub: Hub) -> io::Result<Arc<Daemon>> {
        let cfg_attempt_secret = cfg.attempt.as_ref().map(|(_, s)| (s.clone(), Instant::now() + cfg.attempt_window));
        Ok(Arc::new(Daemon {
            instance: random_token()?[..32].to_string(),
            keys: KeyStore::at(&cfg.home),
            app: Mutex::new(AppState::default()),
            app_audit: Mutex::new(None),
            cfg,
            hub,
            console_token: random_token()?,
            narrator_token: random_token()?,
            relay_token: random_token()?,
            host_token: random_token()?,
            amber_active: AtomicBool::new(false),
            uid: unsafe { libc::geteuid() },
            shutdown: Notify::new(),
            stopped: AtomicBool::new(false),
            extension: Mutex::new(None),
            attempt_secret: Mutex::new(cfg_attempt_secret),
            seat: Arc::new(tokio::sync::RwLock::new(Seat::default())),
            seat_gen: AtomicU64::new(0),
        }))
    }

    /// Install the engine. Methods the server does not implement itself are offered to it.
    pub fn set_extension(&self, ext: Arc<dyn Extension>) {
        *self.extension.lock().unwrap() = Some(ext);
    }

    /// Delivered to the spawning client over the readiness pipe; never written to disk or the environment.
    pub fn console_token(&self) -> &str {
        &self.console_token
    }

    pub fn narrator_token(&self) -> &str {
        &self.narrator_token
    }

    pub fn host_token(&self) -> &str {
        &self.host_token
    }

    pub fn relay_token(&self) -> &str {
        &self.relay_token
    }

    /// The start attempt's public id, when this daemon was started by the starter (`specs/137` §4.2 item 5).
    pub fn attempt_id(&self) -> Option<&str> {
        self.cfg.attempt.as_ref().map(|(id, _)| id.as_str())
    }

    /// Whether `secret` is this attempt's secret, presented in time and for the first time. A right secret is used up; a wrong one,
    /// or one after the window, is refused and changes nothing (`specs/137` AC-18).
    fn claim_attempt(&self, secret: &str) -> bool {
        let mut slot = self.attempt_secret.lock().unwrap_or_else(|e| e.into_inner());
        match slot.as_ref() {
            Some((s, until)) if Instant::now() <= *until && ct_eq(secret, s) => {
                *slot = None;
                true
            }
            Some((_, until)) if Instant::now() > *until => {
                *slot = None;
                false
            }
            _ => false,
        }
    }

    /// Does every unattended seat run under the carrier sandbox now (`specs/138a` §2.1 item 1)? The extension is asked at each ticket, each
    /// pairing and each `app.keys` ([`Extension::carrier_sandbox_on`]); with no extension, no. It decides what a key paired from a terminal
    /// is given and whether `private` is offered; keys already paired keep their records.
    fn carrier_on(&self) -> bool {
        let ext = self.extension.lock().unwrap().clone();
        ext.is_some_and(|e| e.carrier_sandbox_on())
    }

    /// The grants a terminal pairing gives with the operator's answer to the `private` offer (`specs/138b` OD-4): `private` only where the
    /// carrier guards the key and the answer was yes.
    fn pairing_grants(&self, private: bool) -> Vec<&'static str> {
        app_keys::pairing_grants_with(self.carrier_on(), private)
    }

    pub fn request_shutdown(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.shutdown.notify_waiters();
        self.shutdown.notify_one();
    }

    fn scope_for(&self, token: &str) -> Option<Scope> {
        // Compare against both so timing doesn't reveal which scope a near-miss was for.
        let c = ct_eq(token, &self.console_token);
        let n = ct_eq(token, &self.narrator_token);
        let r = ct_eq(token, &self.relay_token);
        let h = ct_eq(token, &self.host_token);
        if c {
            Some(Scope::Console)
        } else if n {
            Some(Scope::Narrator)
        } else if r {
            Some(Scope::Relay)
        } else if h {
            Some(Scope::Host)
        } else {
            None
        }
    }

    /// Accept console connections until shutdown is requested.
    pub async fn serve(self: Arc<Self>, listener: UnixListener) {
        self.serve_sockets(listener, None).await
    }

    /// Serve the console socket and, if given, the narrator socket. The socket a client connects to fixes its
    /// scope, whatever it says in `hello`: a narrator token is refused on the console socket and the other way
    /// round, and the narrator socket's dispatcher offers read-only methods and nothing else.
    pub async fn serve_sockets(self: Arc<Self>, console: UnixListener, narrator: Option<UnixListener>) {
        self.serve_all(console, narrator, None).await
    }

    /// As [`Daemon::serve_sockets`], with the relay socket (`specs/014`): a relay token is refused on the other
    /// sockets and theirs on this one, and its dispatcher offers [`RELAY_METHODS`] and nothing else.
    pub async fn serve_all(self: Arc<Self>, console: UnixListener, narrator: Option<UnixListener>, relay: Option<UnixListener>) {
        self.serve_everything(console, narrator, relay, None).await
    }

    /// As [`Daemon::serve_all`], with the host socket (`specs/062`): a host token is refused on the other sockets and
    /// theirs on this one, and its dispatcher offers [`HOST_METHODS`] and nothing else.
    pub async fn serve_everything(self: Arc<Self>, console: UnixListener, narrator: Option<UnixListener>, relay: Option<UnixListener>, host: Option<UnixListener>) {
        self.serve_with_app(console, narrator, relay, host, None).await
    }

    /// As [`Daemon::serve_everything`], with the app socket (`specs/120` §3): no token is issued or taken there. A connection
    /// proves a paired key by signing the daemon's nonce, and its dispatcher offers the methods of the key's grants and nothing else.
    pub async fn serve_with_app(self: Arc<Self>, console: UnixListener, narrator: Option<UnixListener>, relay: Option<UnixListener>, host: Option<UnixListener>, app: Option<UnixListener>) {
        tokio::spawn(self.hub.clone().run_coalescer());
        if let Some(l) = app {
            let me = self.clone();
            tokio::spawn(async move { me.accept_loop(l, Scope::App).await });
            // The `app.refused` count of a window that ended is written once, even when no refusal follows it.
            // It holds the daemon weakly, and ends with it or with a shutdown.
            let weak = Arc::downgrade(&self);
            let window = self.cfg.app_refusal_window;
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(window.max(Duration::from_millis(50)));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    tick.tick().await;
                    let Some(me) = weak.upgrade() else { return };
                    if me.stopped.load(Ordering::SeqCst) {
                        return;
                    }
                    let ended = me.app.lock().unwrap().refusal_log.flush(Instant::now(), window);
                    me.refused_count(ended);
                }
            });
        }
        if let Some(l) = host {
            let me = self.clone();
            tokio::spawn(async move { me.accept_loop(l, Scope::Host).await });
        }
        if let Some(l) = narrator {
            let me = self.clone();
            tokio::spawn(async move { me.accept_loop(l, Scope::Narrator).await });
        }
        if let Some(l) = relay {
            let me = self.clone();
            tokio::spawn(async move { me.accept_loop(l, Scope::Relay).await });
        }
        self.accept_loop(console, Scope::Console).await
    }

    async fn accept_loop(self: Arc<Self>, listener: UnixListener, scope: Scope) {
        // The app signs the path of the socket it connected to. That is the path this listener was bound at, or the same file
        // with links resolved (`/tmp` and `/private/tmp` on macOS); a signature naming any other socket does not verify.
        let mut names: Vec<String> = Vec::new();
        if scope == Scope::App {
            if let Some(p) = listener.local_addr().ok().and_then(|a| a.as_pathname().map(|p| p.to_path_buf())) {
                names.push(p.to_string_lossy().into_owned());
                if let Ok(c) = std::fs::canonicalize(&p) {
                    let c = c.to_string_lossy().into_owned();
                    if !names.contains(&c) {
                        names.push(c);
                    }
                }
            }
        }
        let names = Arc::new(names);
        loop {
            if self.stopped.load(Ordering::SeqCst) {
                return;
            }
            tokio::select! {
                _ = self.shutdown.notified() => return,
                accepted = listener.accept() => {
                    let Ok((stream, _)) = accepted else { continue };
                    let me = self.clone();
                    let names = names.clone();
                    tokio::spawn(async move {
                        // A connection that ended in an I/O error was silent; now it leaves a record (kind only, no peer data).
                        if let Err(e) = me.handle(stream, scope, &names).await {
                            if !matches!(e.kind(), io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset | io::ErrorKind::UnexpectedEof) {
                                crate::elog::warn("daemon", "connection_error", "a client connection ended in an error", json!({"kind": format!("{:?}", e.kind()), "view": scope.as_str()}));
                            }
                        }
                    });
                }
            }
        }
    }

    async fn handle(self: Arc<Self>, stream: UnixStream, socket_scope: Scope, app_socket_names: &[String]) -> io::Result<()> {
        let cred = stream.peer_cred()?;
        if cred.uid() != self.uid {
            return Ok(()); // another OS user: drop without a word
        }
        let peer_pid = cred.pid();
        let (rd, mut wr) = stream.into_split();
        let mut rd = BufReader::new(rd);

        // ── The app socket: no token. A key proves itself, or the connection ends (`specs/120` §3).
        let mut app_key: Option<String> = None;
        let mut app_hello = None;
        if socket_scope == Scope::App {
            match self.app_handshake(&mut rd, &mut wr, app_socket_names, PeerId::of(peer_pid, cred.uid())).await? {
                Some(p) => {
                    app_key = Some(p.name);
                    app_hello = Some((p.id, None, p.result));
                }
                None => return Ok(()),
            }
        }

        // ── Unauthenticated phase: only `hello` and `auth.issue`. Anything else closes the connection.
        let (scope, hello) = loop {
            if app_key.is_some() {
                break (Scope::App, app_hello.take());
            }
            let line = match tokio::time::timeout(self.cfg.auth_timeout, read_line_limited(&mut rd)).await {
                Ok(Ok(Some(l))) => l,
                _ => return Ok(()),
            };
            let Ok(req) = serde_json::from_str::<Request>(&line) else {
                return Ok(());
            };
            match req.method.as_str() {
                "auth.issue" => {
                    let resp = self.auth_issue(&req, peer_pid, socket_scope);
                    write_line(&mut wr, &resp).await?;
                }
                // A scope-less readiness check (`specs/137` §4.2 item 4): the attempt id and the process, nothing that authorizes.
                "ping" => {
                    write_line(&mut wr, &Response::ok(req.id.clone(), json!({"attempt": self.attempt_id(), "pid": std::process::id()}))).await?;
                }
                "hello" => {
                    // The starter's own hello: the attempt secret instead of a token, on the console socket only, once (`specs/137` §4.2
                    // item 4). The answer carries the console token, as the readiness pipe did.
                    let by_attempt = match req.params["attempt_secret"].as_str() {
                        Some(secret) if socket_scope == Scope::Console && self.claim_attempt(secret) => true,
                        Some(_) => return Ok(()),
                        None => false,
                    };
                    let token = if by_attempt { self.console_token.as_str() } else { req.params["token"].as_str().unwrap_or("") };
                    // The token must be the one for the socket it came in on.
                    let Some(scope) = self.scope_for(token).filter(|s| *s == socket_scope) else {
                        return Ok(());
                    };
                    let major = req.params["protocol_version"].as_u64();
                    if major != Some(PROTOCOL_MAJOR as u64) {
                        let mut r = Response::err(req.id.clone(), code::VERSION_SKEW, &format!("protocol major mismatch (daemon {}, client {:?}); {}", PROTOCOL_MAJOR, major, RESTART_HINT));
                        r.error.as_mut().unwrap().data = Some(json!({"daemon_protocol": PROTOCOL_MAJOR, "hint": RESTART_HINT}));
                        write_line(&mut wr, &r).await?;
                        return Ok(());
                    }
                    // `driver` and `take` only with a console token here (136-A1 F3), refused rather than ignored anywhere else.
                    if !seat::may_drive(scope) && carries_driver(&req.params) {
                        write_line(&mut wr, &driver_not_allowed(req.id.clone())).await?;
                        return Ok(());
                    }
                    match Claim::from_params(&req.params) {
                        Ok(claim) => {
                            let mut result = json!({"protocol_version": PROTOCOL_MAJOR, "binary_version": self.cfg.binary_version, "scope": scope.as_str(), "pid": std::process::id(), "attempt": self.attempt_id()});
                            // The starter's hello (`specs/137` §4.2 item 4) is answered with the console token, as the readiness pipe did.
                            if by_attempt {
                                result["token"] = json!(self.console_token);
                            }
                            break (scope, Some((req.id.clone(), claim, result)));
                        }
                        Err(why) => {
                            write_line(&mut wr, &Response::err(req.id.clone(), code::INVALID_PARAMS, why)).await?;
                            return Ok(());
                        }
                    }
                }
                _ => return Ok(()),
            }
        };

        // ── Authenticated phase.
        let queue = ClientQueue::new(self.cfg.queue_cap);
        let client_id = self.hub.attach(scope, queue.clone());
        self.hub.note_peer(client_id, peer_pid, cred.uid());
        // The `hello` reply, with the seat when the console claimed it (`specs/136` §3.2 item 2). A refusal ends the connection.
        let seat_cut = Arc::new(Notify::new());
        let mut driver = None;
        if let Some((id, claim, mut result)) = hello {
            if let Some(c) = claim {
                match self.claim_seat(&c, client_id, seat_cut.clone(), peer_pid).await {
                    Ok(generation) => {
                        driver = Some(generation);
                        result["seat"] = json!({"instance": c.instance, "generation": generation});
                        result["instance"] = json!(self.instance);
                    }
                    Err(e) => {
                        self.hub.detach(client_id);
                        write_line(&mut wr, &Response { jsonrpc: "2.0".into(), id, result: None, error: Some(e) }).await?;
                        return Ok(());
                    }
                }
            }
            if let Err(e) = write_line(&mut wr, &Response::ok(id, result)).await {
                self.release_seat(driver, client_id).await;
                self.hub.detach(client_id);
                return Err(e);
            }
        }
        // An app session is registered under its key's name, with the one thing that ends it at once: revoking the key
        // (`specs/120` §2 item 8), or taking a grant from it.
        let closed = app_key.as_ref().map(|name| {
            let n = Arc::new(Notify::new());
            self.app.lock().unwrap().sessions.insert(client_id, (name.clone(), n.clone()));
            n
        });
        let (resp_tx, mut resp_rx) = mpsc::unbounded_channel::<Response>();
        let writer = tokio::spawn({
            let queue = queue.clone();
            // An app session's open event stream: the record is read again before each event is sent, so a key revoked at
            // another daemon of this home (which cannot reach this daemon's sessions) ends here at the next event, not only at
            // the session's next call (`specs/136` §3.5 item 2).
            let stream_check = app_key.clone().zip(closed.clone()).map(|(name, cut)| (self.clone(), name, cut));
            async move {
                loop {
                    tokio::select! {
                        biased;
                        r = resp_rx.recv() => match r {
                            Some(r) => if write_line(&mut wr, &r).await.is_err() { break },
                            None => break,
                        },
                        n = queue.pop() => match n {
                            Some(n) => {
                                if let Some((me, name, cut)) = &stream_check {
                                    if n.method == "event" && !me.app_key_on_record(name) {
                                        // Sent nothing more: the session is cut, as a revoke at this daemon cuts it.
                                        cut.notify_one();
                                        break;
                                    }
                                }
                                if write_line(&mut wr, &n).await.is_err() { break }
                            }
                            None => break,
                        },
                    }
                }
            }
        });
        let peer = Peer { pid: peer_pid, app: app_key, gone: AtomicBool::new(false), driver: Mutex::new(driver), uid: cred.uid() };
        let session = async {
            loop {
                // A driver connection closed by a take, or by a newer connection of its role, ends once it has nothing more to read.
                // What it sent before that is read and refused at the fence (`driver_seat_lost`), never left unanswered.
                let line = match driver {
                    Some(_) => tokio::select! {
                        biased;
                        l = read_line_limited(&mut rd) => l,
                        _ = seat_cut.notified() => break,
                    },
                    None => read_line_limited(&mut rd).await,
                };
                let Ok(Some(line)) = line else { break };
                let resp = match serde_json::from_str::<Request>(&line) {
                    Ok(req) => self.dispatch(req, scope, client_id, &peer).await,
                    Err(e) => Response::err(Value::Null, code::PARSE, &format!("parse error: {}", e)),
                };
                if resp_tx.send(resp).is_err() || peer.gone.load(Ordering::SeqCst) {
                    break;
                }
            }
        };
        let cut = match &closed {
            // Whatever the session is doing, a call in flight included, stops here.
            Some(c) => tokio::select! {
                biased;
                _ = c.notified() => true,
                _ = session => false,
            },
            None => {
                session.await;
                false
            }
        };
        if closed.is_some() {
            self.app.lock().unwrap().sessions.remove(&client_id);
        }
        let still = *peer.driver.lock().unwrap();
        self.release_seat(still, client_id).await;
        self.hub.detach(client_id);
        drop(resp_tx);
        // An app session that ended on its own is let to send what it was answered (the refusal that says its key is gone);
        // one that was cut (a revoked key) is sent nothing more.
        let mut writer = writer;
        if (closed.is_some() && !cut) || driver.is_some() {
            let _ = tokio::time::timeout(Duration::from_millis(500), &mut writer).await;
        }
        writer.abort();
        Ok(())
    }

    fn auth_issue(&self, req: &Request, peer_pid: Option<i32>, socket_scope: Scope) -> Response {
        let scope = match req.params["scope"].as_str() {
            Some("console") => Scope::Console,
            Some("narrator") => Scope::Narrator,
            Some("relay") => Scope::Relay,
            Some("host") => Scope::Host,
            _ => {
                return Response::err(req.id.clone(), code::INVALID_PARAMS, "scope must be `console`, `narrator`, `relay` or `host`");
            }
        };
        if scope != socket_scope {
            return Response::err(req.id.clone(), code::FORBIDDEN, &format!("this socket issues {} tokens only", socket_scope.as_str()));
        }
        match self.cfg.tty_policy {
            TtyPolicy::Required => {
                // The narrator scope is read-only (the daemon refuses anything that starts work or approves
                // anything for it), so it needs no terminal: `delphi observe --once` works from a script. The
                // scopes that can act, console and relay, keep the rule (operator decision, 2026-10-25). The host scope
                // acts on nothing either: it stages untrusted notes, and a coding tool's MCP process has no terminal.
                let tty = peer_pid.and_then(controlling_tty);
                if tty.is_none() && !matches!(scope, Scope::Narrator | Scope::Host) {
                    return Response::err(req.id.clone(), code::TTY_REQUIRED, "tokens are issued only to a client attached to an interactive terminal");
                }
            }
            #[cfg(any(test, feature = "test-support"))]
            TtyPolicy::Disabled => {}
        }
        if self.amber_active.load(Ordering::SeqCst) {
            return Response::err(req.id.clone(), code::CONFIRMATION_REQUIRED, "an unsandboxed command is running; a new attachment needs confirmation from an attached console");
        }
        let token = match scope {
            Scope::Console => &self.console_token,
            Scope::Narrator => &self.narrator_token,
            Scope::Relay => &self.relay_token,
            Scope::Host => &self.host_token,
            // Unreachable (no socket's scope is `app` here, and the name is not accepted above); refused all the same.
            Scope::App => {
                return Response::err(req.id.clone(), code::FORBIDDEN, "the app socket issues no token");
            }
        };
        Response::ok(req.id.clone(), json!({"token": token, "scope": scope.as_str()}))
    }

    /// Install the recorder for what happens on the app socket. Without one (a bare daemon, a test) it reaches the error log only.
    pub fn set_app_audit(&self, audit: AppAudit) {
        *self.app_audit.lock().unwrap() = Some(audit);
    }

    /// This daemon process's id, as the app is sent it in the challenge and a console in its seat reply. Fresh and random at each
    /// start; compared, never a credential (`specs/136` 136-A1 F6).
    pub fn instance(&self) -> &str {
        &self.instance
    }

    /// The driver seat's generation now (0 before the first claim).
    pub fn seat_generation(&self) -> u64 {
        self.seat_gen.load(Ordering::SeqCst)
    }

    /// Decide a console's claim under the seat lock (`specs/136` §3.2 item 3), close what it displaced, and log a take (item 5).
    async fn claim_seat(&self, c: &Claim, client: u64, cut: Arc<Notify>, pid: Option<i32>) -> Result<u64, RpcError> {
        let mut seat = self.seat.write().await;
        let refused = |c, reason, message, data| seat_error(Value::Null, c, reason, message, data).error.unwrap();
        match seat.admit(c, &self.instance, client, cut, pid, &crate::time::now_rfc3339()) {
            Ok(g) => {
                self.seat_gen.store(g.generation, Ordering::SeqCst);
                for n in &g.closed {
                    n.notify_one();
                }
                if let Some((from_tty, from_generation)) = g.taken {
                    let payload = json!({"from_tty": from_tty, "by_tty": c.tty, "from_generation": from_generation, "generation": g.generation});
                    crate::elog::warn("daemon", "driver_taken", "a console took the driver seat over", payload.clone());
                    let sink = self.app_audit.lock().unwrap().clone();
                    if let Some(sink) = sink {
                        sink("driver.taken", payload);
                    }
                }
                Ok(g.generation)
            }
            Err(Refusal::Held(h)) => Err(refused(code::DRIVER_SEAT_HELD, "driver_seat_held", "another client holds the driver seat", json!({"pid": h.pid, "tty": h.tty, "since": h.since}))),
            Err(Refusal::Lost) => Err(refused(code::DRIVER_SEAT_LOST, "driver_seat_lost", "another client held the driver seat since", json!({}))),
        }
    }

    /// Does a console hold the driver seat now?
    pub async fn seat_held(&self) -> bool {
        self.seat.read().await.held()
    }

    async fn release_seat(&self, driver: Option<u64>, client: u64) {
        if driver.is_some() {
            self.seat.write().await.release(client);
        }
    }

    fn audit(&self, kind: &str, payload: Value) {
        crate::elog::warn("daemon", "app_socket", kind, json!({"kind": kind, "reason": payload["reason"], "view": "app"}));
        let sink = self.app_audit.lock().unwrap().clone();
        if let Some(sink) = sink {
            sink(kind, payload);
        }
    }

    /// Is the peer attached to an interactive terminal (the test `auth.issue` uses)?
    fn at_terminal(&self, peer_pid: Option<i32>) -> bool {
        match self.cfg.tty_policy {
            TtyPolicy::Required => peer_pid.and_then(controlling_tty).is_some(),
            #[cfg(any(test, feature = "test-support"))]
            TtyPolicy::Disabled => true,
        }
    }

    fn now_unix() -> i64 {
        crate::time::parse_rfc3339(&crate::time::now_rfc3339()).unwrap_or(0)
    }

    /// The recorded keys, with those unused for 180 days removed (and the removal written). Called with the app lock held.
    fn live_keys(&self) -> Result<Vec<AppKey>, String> {
        let mut keys = self.keys.load()?;
        let gone = app_keys::prune(&mut keys, Daemon::now_unix());
        if !gone.is_empty() {
            self.keys.save(&keys)?;
            for name in gone {
                self.audit("app.expired", json!({"name": name, "reason": "unused for 180 days"}));
            }
        }
        Ok(keys)
    }

    /// Count a refusal on the app socket against `peer`, the name it claimed and the socket (`specs/129` §10.1), record it, and return
    /// how long its answer waits. `name` is counted and written only when it has a key name's shape, so nothing a peer made up
    /// reaches the log.
    fn app_refused(&self, reason: &str, name: Option<&str>, peer: PeerId) -> Duration {
        let name = name.filter(|n| app_keys::is_name(n));
        let wait = self.app.lock().unwrap().cost.charge(peer, name, Instant::now(), self.cfg.app_refusal_window, self.cfg.app_refusal_delay, self.cfg.app_refusal_delay_cap);
        self.refusal_record(reason, name);
        wait
    }

    /// Write one `app.refused` record, through the log's aggregation: past the first [`crate::app_refusals::LOGGED_PER_WINDOW`] in
    /// a window it adds to a count instead. Refusals that are no peer's doing (a wrong code typed at the terminal, a request that
    /// ran out) come here directly and cost no one a wait.
    fn refusal_record(&self, reason: &str, name: Option<&str>) {
        let (now, ended) = self.app.lock().unwrap().refusal_log.note(Instant::now(), self.cfg.app_refusal_window);
        self.refused_count(ended);
        if now == LogNow::Write {
            self.audit("app.refused", json!({"reason": reason, "name": name}));
        }
    }

    /// The count of refusals a window did not write one by one.
    fn refused_count(&self, ended: Option<u64>) {
        if let Some(count) = ended {
            self.audit("app.refused", json!({"reason": "aggregated", "name": null, "count": count, "window_secs": self.cfg.app_refusal_window.as_secs()}));
        }
    }

    /// Send a refusal's answer after its wait, and end the handshake. The wait is spent among the connections waiting out a refusal,
    /// not among the unproven ones; when those places are all taken the connection is closed at once with no answer.
    async fn refuse<W: tokio::io::AsyncWrite + Unpin>(&self, wr: &mut W, slot: &mut UnauthSlot<'_>, wait: Duration, answer: &Response) -> io::Result<Option<AppProven>> {
        if !wait.is_zero() {
            if !slot.shift(Held::Penalised) {
                return Ok(None);
            }
            tokio::time::sleep(wait).await;
        }
        write_line(wr, answer).await?;
        Ok(None)
    }

    /// The whole of what an unproven connection on the app socket may do: `app.pair` once, with a ticket, and `app.hello` once,
    /// with a signature over the nonce it was just sent. `Some` is a proven key, its reply not yet sent (the seat, when it is claimed,
    /// is decided first); `None` means the connection is over.
    async fn app_handshake<R: AsyncBufRead + Unpin, W: tokio::io::AsyncWrite + Unpin>(&self, rd: &mut R, wr: &mut W, socket_names: &[String], peer: PeerId) -> io::Result<Option<AppProven>> {
        let mut slot = {
            let mut st = self.app.lock().unwrap();
            if st.unauth >= self.cfg.max_unauth {
                crate::elog::warn("daemon", "app_socket", "too many connections that have not proved a key; one was closed", json!({"limit": self.cfg.max_unauth, "view": "app"}));
                return Ok(None);
            }
            if st.per_peer.get(&peer).copied().unwrap_or(0) >= self.cfg.max_unauth_per_peer {
                crate::elog::warn("daemon", "app_socket", "one process holds too many connections that have not proved a key; one was closed", json!({"limit": self.cfg.max_unauth_per_peer, "view": "app"}));
                return Ok(None);
            }
            st.unauth += 1;
            *st.per_peer.entry(peer).or_insert(0) += 1;
            UnauthSlot { daemon: self, peer, held: Held::Unproven }
        };
        let nonce = random_token()?;
        write_line(wr, &Notification::new("app.challenge", json!({"nonce": nonce, "instance": self.instance, "protocol_version": PROTOCOL_MAJOR}))).await?;
        let mut paired = false;
        loop {
            let line = match tokio::time::timeout(self.cfg.auth_timeout, read_line_limited(rd)).await {
                Ok(Ok(Some(l))) => l,
                _ => return Ok(None),
            };
            let Ok(req) = serde_json::from_str::<Request>(&line) else {
                return Ok(None);
            };
            match req.method.as_str() {
                "app.pair" if !paired => match self.app_pair(&req.params) {
                    Ok(v) => {
                        paired = true;
                        write_line(wr, &Response::ok(req.id.clone(), v)).await?;
                    }
                    Err(reason) => {
                        let wait = self.app_refused(reason, None, peer);
                        return self.refuse(wr, &mut slot, wait, &Response::err(req.id.clone(), code::FORBIDDEN, "pairing was refused")).await;
                    }
                },
                // A key that has none asks to be approved by a code its operator types at a terminal (`specs/120` §13.1). The
                // connection waits here for the answer and then goes on to `app.hello` as a connection that paired does.
                "app.pair_request" if !paired => {
                    match self.app_pair_request(&req.params) {
                        Ok((name, code)) => {
                            paired = true;
                            // Waiting for the code is not a failure: it holds no place of its peer's, so the app may still connect.
                            slot.shift(Held::Pairing);
                            let ttl = self.cfg.pair_request_ttl.as_secs();
                            write_line(wr, &Response::ok(req.id.clone(), json!({"code": code, "name": name, "expires_in": ttl}))).await?;
                            let result = loop {
                                tokio::time::sleep(self.cfg.pair_poll).await;
                                if let Some(r) = self.pair_poll(&name) {
                                    break r;
                                }
                            };
                            match result {
                                Ok(grants) => write_line(wr, &Notification::new("app.pair_result", json!({"outcome": "approved", "name": name, "grants": grants}))).await?,
                                Err(outcome) => {
                                    write_line(wr, &Notification::new("app.pair_result", json!({"outcome": outcome}))).await?;
                                    return Ok(None);
                                }
                            }
                        }
                        Err(reason) => {
                            let wait = self.app_refused(reason, None, peer);
                            return self.refuse(wr, &mut slot, wait, &Response::err(req.id.clone(), code::FORBIDDEN, pair_refusal_text(reason))).await;
                        }
                    }
                }
                "app.hello" => {
                    let major = req.params["protocol_version"].as_u64();
                    if major != Some(PROTOCOL_MAJOR as u64) {
                        let mut r = Response::err(req.id.clone(), code::VERSION_SKEW, &format!("protocol major mismatch (daemon {}, client {:?}); {}", PROTOCOL_MAJOR, major, RESTART_HINT));
                        r.error.as_mut().unwrap().data = Some(json!({"daemon_protocol": PROTOCOL_MAJOR, "hint": RESTART_HINT}));
                        write_line(wr, &r).await?;
                        return Ok(None);
                    }
                    let name = req.params["name"].as_str().unwrap_or("");
                    let signature = req.params["signature"].as_str().unwrap_or("");
                    return match self.app_prove(name, signature, &nonce, socket_names) {
                        Ok(key) => {
                            // `driver` and `take` from any key, `control` included, refused rather than ignored (136-A1 F3 as first
                            // written; `specs/138a` §13.2 item 1, `specs/136` §13 item 1): the app never drives.
                            if carries_driver(&req.params) && !seat::may_drive(Scope::App) {
                                write_line(wr, &driver_not_allowed(req.id.clone())).await?;
                                return Ok(None);
                            }
                            // `methods` (`specs/138b` §2.5 H3 item 1): the `app.*` methods this daemon serves that the key's grants
                            // list, so the app can tell a daemon too old for a button from a key that lacks its grant; and the features
                            // of those methods ([`app_keys::FEATURES`], `specs/138b` §18.2 P9 item 3).
                            let methods = app_keys::hello_methods(&key.grants);
                            let result =
                                json!({"protocol_version": PROTOCOL_MAJOR, "binary_version": self.cfg.binary_version, "scope": Scope::App.as_str(), "pid": std::process::id(), "name": key.name, "grants": key.grants, "methods": methods});
                            Ok(Some(AppProven { name: key.name, id: req.id.clone(), result }))
                        }
                        Err(reason) => {
                            let wait = self.app_refused(reason, Some(name), peer);
                            // One answer for every reason: which of them it was is in the operator's log, not on the wire.
                            self.refuse(wr, &mut slot, wait, &Response::err(req.id.clone(), code::FORBIDDEN, "the app key was refused")).await
                        }
                    };
                }
                _ => return Ok(None),
            }
        }
    }

    /// `app.pair_request {public_key, app_version}` (`specs/120` §13.1 items 1 and 4): file a request, and return its key name and
    /// the code to show. A second request from the same public key replaces its first.
    fn app_pair_request(&self, params: &Value) -> Result<(String, String), &'static str> {
        let public_key = params["public_key"].as_str().unwrap_or("");
        let Some(fingerprint) = app_keys::fingerprint(public_key) else {
            return Err("bad_public_key");
        };
        let app_version = app_keys::clean_version(params["app_version"].as_str().unwrap_or(""));
        let now = Instant::now();
        let (name, code) = {
            let mut st = self.app.lock().unwrap();
            let ttl = self.cfg.pair_request_ttl;
            st.pairs.retain(|p| pair_kept(p, now, ttl));
            while st.pair_times.front().is_some_and(|t| now.duration_since(*t) > Duration::from_secs(3600)) {
                st.pair_times.pop_front();
            }
            if st.pair_times.len() >= MAX_PAIR_PER_HOUR {
                return Err("too_many_requests_this_hour");
            }
            // A second request from the same key replaces its first, unless the first was already answered and its app has not yet
            // collected the answer: that one stays until it is delivered or runs out.
            st.pairs.retain(|p| p.public_key != public_key || !matches!(p.outcome, PairOutcome::Pending));
            if st.pairs.iter().filter(|p| matches!(p.outcome, PairOutcome::Pending)).count() >= MAX_PAIR_PENDING {
                return Err("too_many_pending");
            }
            let keys = self.live_keys().map_err(|_| "key_record_unreadable")?;
            if keys.iter().any(|k| k.public_key == public_key) {
                return Err("already_paired");
            }
            if keys.len() >= app_keys::MAX_KEYS {
                return Err("key_record_full");
            }
            let tag = random_bytes::<3>().map_err(|_| "no_randomness")?;
            let name = format!("app-{}", app_keys::hex(&tag));
            if keys.iter().any(|k| k.name == name) || st.pairs.iter().any(|p| p.name == name) {
                return Err("name_taken");
            }
            let code = app_keys::code_from(&random_bytes::<32>().map_err(|_| "no_randomness")?).ok_or("no_randomness")?;
            st.pair_times.push_back(now);
            st.pairs.push(PairReq { name: name.clone(), code: code.replace('-', ""), public_key: public_key.to_string(), app_version: app_version.clone(), issued: now, wrong: 0, outcome: PairOutcome::Pending });
            (name, code)
        };
        self.audit("app.pair_requested", json!({"name": name, "fingerprint": fingerprint, "app_version": app_version}));
        Ok((name, code))
    }

    /// What became of the request `name`, for the connection that filed it: `None` while it waits; `Ok(grants)` once approved;
    /// `Err` with the word for a request that ran out or was cancelled. The request is removed when it is reported.
    fn pair_poll(&self, name: &str) -> Option<Result<Vec<String>, &'static str>> {
        {
            let mut st = self.app.lock().unwrap();
            let Some(i) = st.pairs.iter().position(|p| p.name == name) else {
                return Some(Err("expired"));
            };
            match &st.pairs[i].outcome {
                PairOutcome::Approved(g) => {
                    let g = g.clone();
                    st.pairs.remove(i);
                    return Some(Ok(g));
                }
                PairOutcome::Cancelled => {
                    st.pairs.remove(i);
                    return Some(Err("cancelled"));
                }
                PairOutcome::Pending => {}
            }
            if Instant::now().duration_since(st.pairs[i].issued) <= self.cfg.pair_request_ttl {
                return None;
            }
            st.pairs.remove(i);
        }
        self.refusal_record("expired_request", Some(name));
        Some(Err("expired"))
    }

    /// `app.pair {ticket, public_key, app_version}` (`specs/120` §2 item 5). The ticket is spent whatever follows.
    fn app_pair(&self, params: &Value) -> Result<Value, &'static str> {
        let ticket = params["ticket"].as_str().unwrap_or("");
        let public_key = params["public_key"].as_str().unwrap_or("");
        let now = Instant::now();
        let mut st = self.app.lock().unwrap();
        // Compare with every outstanding ticket, so timing does not say which one a near-miss was for.
        let hit = st.tickets.iter().enumerate().fold(None, |hit, (i, t)| if ct_eq(ticket, &t.secret) { Some(i) } else { hit });
        let Some(i) = hit else {
            return Err("bad_ticket");
        };
        let t = st.tickets.remove(i);
        let outcome = self.app_pair_with(&t, public_key, params["app_version"].as_str().unwrap_or(""), now);
        // What became of the ticket, for the terminal that asked for it (`app.keys`): its name, the outcome and the key's name.
        let (how, key_name) = match &outcome {
            Ok(v) => (if v["already_paired"] == true { "already_paired" } else { "paired" }, v["name"].as_str().unwrap_or("").to_string()),
            Err(reason) => (*reason, String::new()),
        };
        st.spent.push_back((t.name.clone(), how.to_string(), key_name));
        while st.spent.len() > MAX_TICKETS * 2 {
            st.spent.pop_front();
        }
        drop(st);
        if let Ok(v) = &outcome {
            if v["already_paired"] != true {
                self.audit("app.paired", json!({"name": v["name"], "grants": v["grants"], "app_version": v["app_version"]}));
            }
        }
        outcome
    }

    /// The rest of `app.pair`, for a ticket that was found (and is already spent). Called with the app lock held.
    fn app_pair_with(&self, t: &Ticket, public_key: &str, app_version: &str, now: Instant) -> Result<Value, &'static str> {
        if now.duration_since(t.issued) > self.cfg.ticket_ttl {
            return Err("expired_ticket");
        }
        if app_keys::unhex::<32>(public_key).is_none() {
            return Err("bad_public_key");
        }
        let mut keys = self.live_keys().map_err(|_| "key_record_unreadable")?;
        // The same key paired again keeps its record, grants included: a ticket vouches for the app, it does not widen a key
        // the operator narrowed.
        if let Some(k) = keys.iter().find(|k| k.public_key == public_key) {
            return Ok(json!({"name": k.name, "grants": k.grants, "already_paired": true}));
        }
        if keys.len() >= app_keys::MAX_KEYS || keys.iter().any(|k| k.name == t.name) {
            return Err("key_record_full");
        }
        let at = crate::time::now_rfc3339();
        let key = AppKey {
            name: t.name.clone(),
            public_key: public_key.to_string(),
            paired_at: at.clone(),
            last_used: at,
            app_version: app_keys::clean_version(app_version),
            grants: self.pairing_grants(t.private).iter().map(|g| g.to_string()).collect(),
            update_auto: false,
        };
        keys.push(key.clone());
        self.keys.save(&keys).map_err(|_| "key_record_unwritable")?;
        Ok(json!({"name": key.name, "grants": key.grants, "app_version": key.app_version}))
    }

    /// Does `signature` by the key named `name` cover this connection? On success the key's last use is written.
    fn app_prove(&self, name: &str, signature: &str, nonce: &str, socket_names: &[String]) -> Result<AppKey, &'static str> {
        if !app_keys::is_name(name) {
            return Err("unknown_key");
        }
        let _st = self.app.lock().unwrap();
        let mut keys = self.live_keys().map_err(|_| "key_record_unreadable")?;
        // A revoked key is no longer in the record: it is unknown, as a name that never existed is.
        let Some(key) = keys.iter_mut().find(|k| k.name == name) else {
            return Err("unknown_key");
        };
        if !socket_names.iter().any(|socket| key.signed(nonce, &self.instance, PROTOCOL_MAJOR, socket, signature)) {
            return Err("bad_signature");
        }
        key.last_used = crate::time::now_rfc3339();
        let key = key.clone();
        self.keys.save(&keys).map_err(|_| "key_record_unwritable")?;
        Ok(key)
    }

    /// End every open session of the key `name`, at once. Returns how many there were.
    fn close_sessions(st: &AppState, name: &str) -> usize {
        let open: Vec<&Arc<Notify>> = st.sessions.values().filter(|(n, _)| n == name).map(|(_, c)| c).collect();
        for c in &open {
            c.notify_one();
        }
        open.len()
    }

    /// Is the key `name` still in the record? Read before each event an app session is sent (`specs/136` §3.5 item 2): the record
    /// is the home's, so a revoke at any daemon of the home is seen here. A record that cannot be read holds no key, as
    /// [`Daemon::app_may_call`] reads it.
    fn app_key_on_record(&self, name: &str) -> bool {
        let _writers = self.app.lock().unwrap();
        self.keys.load().is_ok_and(|keys| keys.iter().any(|k| k.name == name))
    }

    /// May this app session call `method` now? The key's record is read for every call (`specs/120` §3 item 5).
    fn app_may_call(&self, peer: &Peer, method: &str) -> Result<(), String> {
        let name = peer.app.as_deref().unwrap_or("");
        let _writers = self.app.lock().unwrap();
        let held = self.keys.load().ok().and_then(|keys| keys.into_iter().find(|k| k.name == name)).map(|k| k.grants);
        let Some(held) = held else {
            // The key is gone (or the record cannot be read): the session has nothing to stand on.
            peer.gone.store(true, Ordering::SeqCst);
            return Err("this key is no longer paired".into());
        };
        match app_keys::check_call(&app_keys::GRANTS, &held, method) {
            Ok(()) => Ok(()),
            Err(CallRefused::NoGrant) => Err(format!("`{}` is listed under no grant of the app socket", method)),
            Err(CallRefused::Lacks(g)) => Err(format!("`{}` needs the `{}` grant, which this key does not hold", method, g)),
        }
    }

    /// The console's methods for the app's keys ([`APP_ADMIN_METHODS`]), and, for a revoke or a `request` grant taken away, the
    /// cancel of the key's running requests (`specs/129` §10.2): it comes after the record is written and the sessions are closed, so
    /// a request the server had already handed over is caught by the extension's second look at the record or by this cancel.
    async fn app_admin_then(&self, req: &Request, scope: Scope, peer: &Peer) -> Response {
        let mut after = None;
        let mut resp = self.app_admin(req, scope, peer, &mut after);
        let Some(AdminAfter { key, cancel, event, mut payload }) = after else {
            return resp;
        };
        if let Some(whole) = cancel {
            let ext = self.extension.lock().unwrap().clone();
            let out = match ext {
                Some(ext) => ext.app_requests_cancel(&key, whole).await,
                None => None,
            };
            let out = match out {
                Some(Ok(v)) => v,
                Some(Err(e)) => {
                    crate::elog::warn("daemon", "app_cancel_failed", "the revoked key's requests could not be cancelled", json!({"code": e.code}));
                    json!({})
                }
                None => json!({}),
            };
            let ids = out["cancelled"].as_array().cloned().unwrap_or_default();
            let cancelled = json!({"count": ids.len(), "ids": ids});
            let left = out["left_running"].as_array().cloned().unwrap_or_default();
            payload["requests_cancelled"] = cancelled.clone();
            payload["left_running"] = json!(left);
            if let Some(r) = resp.result.as_mut() {
                r["requests_cancelled"] = cancelled;
                r["left_running"] = json!(left);
            }
        }
        self.audit(event, payload);
        resp
    }

    /// The console's methods for the app's keys ([`APP_ADMIN_METHODS`]). An event of a revoke or a grant is left in `after`, for
    /// [`Daemon::app_admin_then`] to write once the key lock is let go.
    fn app_admin(&self, req: &Request, scope: Scope, peer: &Peer, after: &mut Option<AdminAfter>) -> Response {
        let id = req.id.clone();
        if scope != Scope::Console {
            return Response::err(id, code::FORBIDDEN, "this method requires the console scope");
        }
        // Pairing, revoking and granting are the operator's, at a terminal (`specs/120` §8): a console token alone (a script's,
        // a headless run's) is not enough.
        if !matches!(req.method.as_str(), "app.keys" | "app.pair_pending") && !self.at_terminal(peer.pid) {
            return Response::err(id, code::TTY_REQUIRED, "the app's keys are paired, revoked and granted only by a client attached to an interactive terminal");
        }
        let name = req.params["name"].as_str().unwrap_or("");
        let mut st = self.app.lock().unwrap();
        match req.method.as_str() {
            "auth.pair_ticket" => {
                if self.amber_active.load(Ordering::SeqCst) {
                    return Response::err(id, code::CONFIRMATION_REQUIRED, "an unsandboxed command is running; pairing waits until it ends");
                }
                let now = Instant::now();
                st.tickets.retain(|t| now.duration_since(t.issued) <= self.cfg.ticket_ttl);
                if st.tickets.len() >= MAX_TICKETS {
                    return Response::err(id, code::FORBIDDEN, "too many pairing tickets are outstanding; try again in a minute");
                }
                let keys = match self.live_keys() {
                    Ok(k) => k,
                    Err(e) => return Response::err(id, code::INTERNAL, &e),
                };
                if keys.len() >= app_keys::MAX_KEYS {
                    return Response::err(id, code::FORBIDDEN, &format!("{} keys are paired already; revoke one first (`delphi app revoke <name>`)", keys.len()));
                }
                let (Ok(secret), Ok(tag)) = (random_token(), random_token()) else {
                    return Response::err(id, code::INTERNAL, "no randomness for a ticket");
                };
                let key_name = format!("app-{}", &tag[..6]);
                if keys.iter().any(|k| k.name == key_name) || st.tickets.iter().any(|t| t.name == key_name) {
                    return Response::err(id, code::INTERNAL, "the new key's name is taken; ask again");
                }
                // `specs/138b` OD-4: the operator's answer to the `private` offer, asked by the terminal before it asked for this ticket. A
                // `true` gives nothing where the carrier does not guard the key: the offer is not made there.
                let private = req.params["private"] == true && self.carrier_on();
                st.tickets.push(Ticket { secret: secret.clone(), name: key_name.clone(), issued: now, private });
                Response::ok(id, json!({"ticket": secret, "name": key_name, "expires_in": self.cfg.ticket_ttl.as_secs(), "grants": self.pairing_grants(private)}))
            }
            // The requests waiting for a code (`specs/120` §13.1 item 3). Never the codes: a terminal is told what to ask for, not given it.
            "app.pair_pending" => {
                let now = Instant::now();
                let ttl = self.cfg.pair_request_ttl;
                st.pairs.retain(|p| pair_kept(p, now, ttl));
                let rows: Vec<Value> = st
                    .pairs
                    .iter()
                    .filter(|p| matches!(p.outcome, PairOutcome::Pending))
                    .map(|p| {
                        let age = now.duration_since(p.issued).as_secs();
                        json!({"request_id": p.name, "fingerprint": app_keys::fingerprint(&p.public_key), "app_version": p.app_version, "age_secs": age, "expires_in": ttl.as_secs().saturating_sub(age)})
                    })
                    .collect();
                Response::ok(id, json!({"pending": rows}))
            }
            "app.pair_approve" => {
                let request_id = req.params["request_id"].as_str().unwrap_or("");
                let mut grants: Vec<String> = app_keys::CODE_GRANTS.iter().map(|g| g.to_string()).collect();
                if let Some(extra) = req.params["grants"].as_array() {
                    for g in extra {
                        // Only `request` may be added at this prompt: a key paired by code never starts with more.
                        match g.as_str() {
                            Some("request") => {
                                if !grants.iter().any(|x| x == "request") {
                                    grants.push("request".into());
                                }
                            }
                            Some("read") => {}
                            _ => {
                                return Response::err(id, code::INVALID_PARAMS, "a key approved by code may be given `request` at this prompt and nothing else");
                            }
                        }
                    }
                }
                let now = Instant::now();
                let Some(i) = st.pairs.iter().position(|p| p.name == request_id && matches!(p.outcome, PairOutcome::Pending)) else {
                    return Response::err(id, code::NOT_FOUND, "no such pending request");
                };
                if now.duration_since(st.pairs[i].issued) > self.cfg.pair_request_ttl {
                    st.pairs.remove(i);
                    drop(st);
                    self.refusal_record("expired_request", Some(request_id));
                    return Response::err(id, code::FORBIDDEN, "that request has expired; the app asks again");
                }
                let typed = app_keys::normalize_code(req.params["code"].as_str().unwrap_or(""));
                let right = typed.as_deref().is_some_and(|t| ct_eq(t, &st.pairs[i].code));
                if !right {
                    st.pairs[i].wrong += 1;
                    let cancelled = st.pairs[i].wrong >= MAX_WRONG_CODES;
                    if cancelled {
                        st.pairs[i].outcome = PairOutcome::Cancelled;
                    }
                    drop(st);
                    self.refusal_record(if cancelled { "wrong_code_limit" } else { "wrong_code" }, Some(request_id));
                    let why = if cancelled { format!("that is not the code, {MAX_WRONG_CODES} times: the request is cancelled and the app asks again") } else { "that is not the code shown in the app's window".to_string() };
                    return Response::err(id, code::FORBIDDEN, &why);
                }
                let mut keys = match self.live_keys() {
                    Ok(k) => k,
                    Err(e) => return Response::err(id, code::INTERNAL, &e),
                };
                if keys.len() >= app_keys::MAX_KEYS || keys.iter().any(|k| k.name == st.pairs[i].name || k.public_key == st.pairs[i].public_key) {
                    return Response::err(id, code::FORBIDDEN, "the key record is full or already holds this key; `delphi app list`");
                }
                let at = crate::time::now_rfc3339();
                let key = AppKey { name: st.pairs[i].name.clone(), public_key: st.pairs[i].public_key.clone(), paired_at: at.clone(), last_used: at, app_version: st.pairs[i].app_version.clone(), grants: grants.clone(), update_auto: false };
                keys.push(key.clone());
                if let Err(e) = self.keys.save(&keys) {
                    return Response::err(id, code::INTERNAL, &e);
                }
                st.pairs[i].outcome = PairOutcome::Approved(grants.clone());
                drop(st);
                self.audit("app.pair_approved", json!({"name": key.name, "grants": grants, "app_version": key.app_version}));
                Response::ok(id, json!({"name": key.name, "grants": grants}))
            }
            "app.keys" => match self.live_keys() {
                Ok(keys) => {
                    let rows: Vec<Value> = keys.iter().map(|k| json!({"name": k.name, "grants": k.grants, "update_auto": k.update_auto, "paired_at": k.paired_at, "last_used": k.last_used, "app_version": k.app_version, "sessions": st.sessions.values().filter(|(n, _)| *n == k.name).count()})).collect();
                    // The names of tickets not yet used or run out: the terminal that asked for one watches for its name to leave this list.
                    let now = Instant::now();
                    let pending: Vec<&str> = st.tickets.iter().filter(|t| now.duration_since(t.issued) <= self.cfg.ticket_ttl).map(|t| t.name.as_str()).collect();
                    let spent: Vec<Value> = st.spent.iter().map(|(t, how, key)| json!({"ticket": t, "outcome": how, "key": key})).collect();
                    // `offers`: the grants a terminal pairing here asks the operator about (`specs/138b` OD-4): `private`, where the carrier
                    // guards the key, and nothing elsewhere.
                    let offers: Vec<&str> = if self.carrier_on() { vec![app_keys::OFFERED_GRANT] } else { vec![] };
                    Response::ok(id, json!({"keys": rows, "pending": pending, "spent": spent, "offers": offers, "grants": app_keys::GRANTS.iter().map(|g| json!({"name": g.name, "methods": g.methods})).collect::<Vec<_>>()}))
                }
                Err(e) => Response::err(id, code::INTERNAL, &e),
            },
            "app.revoke" => {
                let mut keys = match self.live_keys() {
                    Ok(k) => k,
                    Err(e) => return Response::err(id, code::INTERNAL, &e),
                };
                if !keys.iter().any(|k| k.name == name) {
                    return Response::err(id, code::NOT_FOUND, "no such key");
                }
                keys.retain(|k| k.name != name);
                if let Err(e) = self.keys.save(&keys) {
                    return Response::err(id, code::INTERNAL, &e);
                }
                let closed = Daemon::close_sessions(&st, name);
                drop(st);
                // The key's running requests are cancelled next, and the event written with what was cancelled (`specs/129` §10.2).
                *after = Some(AdminAfter { key: name.to_string(), cancel: Some(true), event: "app.revoked", payload: json!({"name": name, "sessions_closed": closed}) });
                Response::ok(id, json!({"revoked": name, "sessions_closed": closed}))
            }
            "app.grant" => {
                let grant = req.params["grant"].as_str().unwrap_or("");
                let remove = req.params["remove"].as_bool().unwrap_or(false);
                // `auto` is the operator's standing authorization for `app.update_apply` (`specs/120` §13.2 item 6) and nothing else's.
                let auto = req.params["auto"].as_bool().unwrap_or(false);
                if auto && (grant != "update" || remove) {
                    return Response::err(id, code::INVALID_PARAMS, "`auto` goes with giving `update`: a standing authorization covers `app.update_apply` and nothing else, and `--remove` ends it");
                }
                // Only a grant the table defines (`specs/120` §5 item 1): a name from anywhere else is refused, not stored.
                if !app_keys::is_grant(grant) {
                    return Response::err(id, code::INVALID_PARAMS, &format!("no such grant; the grants are: {}", app_keys::GRANTS.iter().map(|g| g.name).collect::<Vec<_>>().join(", ")));
                }
                let mut keys = match self.live_keys() {
                    Ok(k) => k,
                    Err(e) => return Response::err(id, code::INTERNAL, &e),
                };
                let Some(key) = keys.iter_mut().find(|k| k.name == name) else {
                    return Response::err(id, code::NOT_FOUND, "no such key");
                };
                let held = key.grants.iter().any(|g| g == grant);
                let was_auto = key.update_auto;
                if remove {
                    key.grants.retain(|g| g != grant);
                    if grant == "update" {
                        key.update_auto = false;
                    }
                } else if !held {
                    key.grants.push(grant.to_string());
                }
                if auto {
                    key.update_auto = true;
                }
                let (grants, now_auto) = (key.grants.clone(), key.update_auto);
                if let Err(e) = self.keys.save(&keys) {
                    return Response::err(id, code::INTERNAL, &e);
                }
                // A grant taken away ends the key's open sessions: what a session set going under it (an event subscription)
                // does not outlive it. The app connects again and holds what the record now says.
                let closed = if remove && held { Daemon::close_sessions(&st, name) } else { 0 };
                drop(st);
                let changed = held == remove || was_auto != now_auto;
                if changed {
                    // Taking `request` away also cancels what the key asked for that has not ended (`specs/129` §10.2).
                    let cancel = (remove && held && grant == "request").then_some(false);
                    *after = Some(AdminAfter { key: name.to_string(), cancel, event: "app.granted", payload: json!({"name": name, "grant": grant, "removed": remove, "auto": now_auto, "sessions_closed": closed}) });
                }
                Response::ok(id, json!({"name": name, "grants": grants, "update_auto": now_auto, "changed": changed, "sessions_closed": closed}))
            }
            _ => Response::err(id, code::METHOD_NOT_FOUND, "unknown method"),
        }
    }

    /// Hand one of the `request` grant's methods to the extension, **as a task of its own**. Revoking a key, or taking a grant
    /// from it, ends its session by dropping the session's future, a call in flight included (`specs/120` §2 item 8); a request
    /// that had begun to start work must not be cut halfway through a write, so the work is not part of that future. The revoke
    /// then asks the extension to cancel what the key started ([`Extension::app_requests_cancel`]); the extension stops each piece
    /// of work at a step of its own, and the answer to the closed session is thrown away.
    async fn app_request(&self, req: Request, key: String) -> Response {
        let id = req.id.clone();
        let Some(ext) = self.extension.lock().unwrap().clone() else {
            return Response::err(id, code::METHOD_NOT_FOUND, "unknown method");
        };
        let (method, params) = (req.method, req.params);
        let work = tokio::spawn(async move { ext.app_request(&key, &method, params).await });
        match work.await {
            Ok(Some(Ok(v))) => Response::ok(id, v),
            Ok(Some(Err(e))) => Response { jsonrpc: "2.0".into(), id, result: None, error: Some(e) },
            Ok(None) => Response::err(id, code::METHOD_NOT_FOUND, "unknown method"),
            Err(_) => Response::err(id, code::INTERNAL, "the request could not be answered"),
        }
    }

    /// An `answer` or `control` method for the key `key` (`specs/138a` §2.1 item 6), as a task of its own as a request is, so a
    /// revoke that drops the session does not cut a write in half. `app.daemon_stop` (`specs/138a` §2.1 item 6, §2.3 item 2) goes on to
    /// `dispatch_builtin`, and so to `daemon.shutdown`, only once the extension has read the key's grants again and written `app.request`.
    /// No `app.*` method needs the seat or holds it (`specs/138a` §13.2 items 2 and 3): an app turn is ordered by its mission's own lock
    /// in the extension, never by the seat's read guard.
    async fn app_act(&self, req: Request, key: String, client_id: u64) -> Response {
        let id = req.id.clone();
        let Some(ext) = self.extension.lock().unwrap().clone() else {
            return Response::err(id, code::METHOD_NOT_FOUND, "unknown method");
        };
        let (method, params) = (req.method.clone(), req.params.clone());
        let work = tokio::spawn(async move { ext.app_act(&key, &method, params).await });
        match work.await {
            Ok(Some(Ok(_))) if req.method == "app.daemon_stop" => self.dispatch_builtin(req, Scope::App, client_id),
            Ok(Some(Ok(v))) => Response::ok(id, v),
            Ok(Some(Err(e))) => Response { jsonrpc: "2.0".into(), id, result: None, error: Some(e) },
            Ok(None) => Response::err(id, code::METHOD_NOT_FOUND, "unknown method"),
            Err(_) => Response::err(id, code::INTERNAL, "the request could not be answered"),
        }
    }

    /// `app.update_pending` (a list, console scope) and `app.update_approve` (console scope and a terminal, as a key's grant is):
    /// checked here, answered by the extension that holds the pending request.
    async fn app_update_admin(&self, req: Request, scope: Scope, peer: &Peer) -> Response {
        let id = req.id.clone();
        if scope != Scope::Console {
            return Response::err(id, code::FORBIDDEN, "this method requires the console scope");
        }
        if req.method == "app.update_approve" && !self.at_terminal(peer.pid) {
            return Response::err(id, code::TTY_REQUIRED, "an update is approved only by a client attached to an interactive terminal");
        }
        let Some(ext) = self.extension.lock().unwrap().clone() else {
            return Response::err(id, code::METHOD_NOT_FOUND, "unknown method");
        };
        match ext.app_update_admin(&req.method, req.params).await {
            Some(Ok(v)) => Response::ok(id, v),
            Some(Err(e)) => Response { jsonrpc: "2.0".into(), id, result: None, error: Some(e) },
            None => Response::err(id, code::METHOD_NOT_FOUND, "unknown method"),
        }
    }

    async fn dispatch(&self, req: Request, scope: Scope, client_id: u64, peer: &Peer) -> Response {
        let id = req.id.clone();
        // The fence (`specs/136` §3.2 item 6, 136-A1 F2): a state-changing request on a driver connection holds the seat for
        // reading from its generation check to the end of its commit, so a take waits for it, or it is refused after the take.
        // A driver connection that is no longer bound at the seat's generation is answered nothing else.
        let driving = *peer.driver.lock().unwrap();
        let _fence = match driving {
            Some(generation) => {
                let seat = self.seat.clone().read_owned().await;
                if !seat.current(client_id, generation) {
                    return seat_error(id, code::DRIVER_SEAT_LOST, "driver_seat_lost", "another client holds the driver seat now", json!({}));
                }
                seat::FENCED.contains(&req.method.as_str()).then_some(seat)
            }
            // No `app.*` method is on the list (`specs/138a` §13.2 items 2 and 3); the app socket never reaches a console's method.
            None if scope != Scope::App && seat::seat_required_now(&req.method, self.cfg.seat_required) => {
                return seat_error(id, code::DRIVER_SEAT_REQUIRED, "driver_seat_required", &format!("`{}` needs the console that holds the driver seat", req.method), json!({}));
            }
            _ => None,
        };
        // The app socket offers the methods of the grants the key holds at this moment, by name, and nothing else
        // (`specs/120` §4): a method is unreachable from it until a row is added to the grant table on purpose.
        if scope == Scope::App {
            if let Err(why) = self.app_may_call(peer, &req.method) {
                crate::elog::warn("daemon", "rpc_forbidden", "a method outside the key's grants was refused", json!({"method": req.method, "kind": "app"}));
                // `specs/138a` AC-15 (red-team P2 item 4): an `answer` or `control` call refused here is recorded too, so every such call
                // has its `app.request`: the key's name, the method and a fixed reason; no ids, since nothing was looked up.
                if app_keys::is_act_method(&req.method) {
                    let reason = if peer.gone.load(Ordering::SeqCst) { "unpaired" } else { "lacks_grant" };
                    self.audit(APP_REQUEST_EVENT, json!({"name": peer.app.as_deref().unwrap_or(""), "method": req.method, "state": "refused", "reason": reason}));
                }
                return Response::err(id, code::FORBIDDEN, &why);
            }
        }
        // The `request` grant's methods are the app socket's alone (`specs/120` §4.2): a session whose key holds the grant has them
        // answered by the extension's own entry for them; from any other socket they do not exist.
        if app_keys::REQUEST_METHODS.contains(&req.method.as_str()) || app_keys::UPDATE_METHODS.contains(&req.method.as_str()) {
            return match (scope, peer.app.as_deref()) {
                (Scope::App, Some(key)) => self.app_request(req, key.to_string()).await,
                _ => Response::err(id, code::METHOD_NOT_FOUND, "unknown method"),
            };
        }
        // `answer` and `control` (`specs/138a` §2.1 item 6): the app socket's alone, past the per-call grant read above, through the
        // extension's own entry that skips only the rate tally. From any other socket they do not exist.
        if app_keys::is_act_method(&req.method) {
            // `specs/138b` §19.16 item 2 (GOVERNANCE §5.4, §5.7): on the app socket, a ratification comes only from a process on this machine
            // running as the operator's own OS user. `handle` drops another user's connection before a word; this is said again where it decides.
            return match (scope, peer.app.as_deref()) {
                (Scope::App, Some(key)) if is_ratification(&req.method, &req.params) && !ratify_from_here(peer.pid, peer.uid, self.uid) => {
                    self.audit(APP_REQUEST_EVENT, json!({"name": key, "method": req.method, "state": "refused", "reason": "not_local"}));
                    let mut r = Response::err(id, code::FORBIDDEN, "ratify_not_local: a ratification is accepted only from this machine, as the operator's own OS user");
                    if let Some(e) = r.error.as_mut() {
                        e.data = Some(json!({"reason": "ratify_not_local"}));
                    }
                    r
                }
                (Scope::App, Some(key)) => self.app_act(req, key.to_string(), client_id).await,
                _ => Response::err(id, code::METHOD_NOT_FOUND, "unknown method"),
            };
        }
        // The narrator socket offers a fixed list of read methods. A new method is unreachable from it until
        // someone adds it here on purpose, so nothing mutating can get through by being left off a deny list.
        if scope == Scope::Narrator && !NARRATOR_METHODS.contains(&req.method.as_str()) {
            crate::elog::warn("daemon", "rpc_forbidden", "a method outside the narrator list was refused", json!({"method": req.method, "kind": "narrator"}));
            return Response::err(id, code::FORBIDDEN, &format!("`{}` is not available on the read-only narrator socket", req.method));
        }
        if scope == Scope::Relay && !RELAY_METHODS.contains(&req.method.as_str()) {
            crate::elog::warn("daemon", "rpc_forbidden", "a method outside the relay list was refused", json!({"method": req.method, "kind": "relay"}));
            return Response::err(id, code::FORBIDDEN, &format!("`{}` is not available on the relay socket", req.method));
        }
        if scope == Scope::Host && !HOST_METHODS.contains(&req.method.as_str()) {
            crate::elog::warn("daemon", "rpc_forbidden", "a method outside the host list was refused", json!({"method": req.method, "kind": "host"}));
            return Response::err(id, code::FORBIDDEN, &format!("`{}` is not available on the host socket", req.method));
        }
        // The pending update is the extension's to hold, behind the same scope and terminal checks as the keys.
        if APP_UPDATE_ADMIN_METHODS.contains(&req.method.as_str()) {
            return self.app_update_admin(req, scope, peer).await;
        }
        // The app's keys are the server's own business, and the console's only: never offered to the engine.
        if APP_ADMIN_METHODS.contains(&req.method.as_str()) {
            return self.app_admin_then(&req, scope, peer).await;
        }
        // The server's own methods first; everything else may belong to the engine.
        if matches!(req.method.as_str(), "session.ping" | "events.subscribe" | "daemon.shutdown") {
            return self.dispatch_builtin(req, scope, client_id);
        }
        let ext = self.extension.lock().unwrap().clone();
        if let Some(ext) = ext {
            let ctx = CallContext { scope, client_id };
            let call = match (scope, peer.app.as_deref()) {
                (Scope::App, Some(key)) => ext.app_call(key, &req.method, req.params.clone(), ctx),
                _ => ext.call(&req.method, req.params.clone(), ctx),
            };
            if let Some(outcome) = call.await {
                return match outcome {
                    Ok(v) => Response::ok(id, v),
                    Err(e) => {
                        // The method and the code only: never the params, and the message only at debug level.
                        if crate::elog::enabled(crate::elog::Level::Error) {
                            crate::elog::error("daemon", "rpc_error", &format!("{} failed with code {}", req.method, e.code), json!({"method": req.method, "kind": e.code}));
                            crate::elog::debug_with("daemon", "rpc_error_message", || (e.message.clone(), json!({"method": req.method})));
                        }
                        Response { jsonrpc: "2.0".into(), id, result: None, error: Some(e) }
                    }
                };
            }
        }
        self.dispatch_builtin(req, scope, client_id)
    }

    fn dispatch_builtin(&self, req: Request, scope: Scope, client_id: u64) -> Response {
        let id = req.id.clone();
        match req.method.as_str() {
            "session.ping" => Response::ok(id, json!("pong")),
            "events.subscribe" => {
                self.hub.subscribe(client_id);
                Response::ok(id, json!({"subscribed": true}))
            }
            "session.snapshot" => Response::ok(
                id,
                json!({"clients": {"console": self.hub.client_count(Some(Scope::Console)), "narrator": self.hub.client_count(Some(Scope::Narrator)), "relay": self.hub.client_count(Some(Scope::Relay)), "host": self.hub.client_count(Some(Scope::Host)), "app": self.hub.client_count(Some(Scope::App))}, "missions": []}),
            ),
            // Privileged: console scope only.
            "approval.resolve" | "budget.set" | "permissions.set" | "ratify.apply" | "mission.rewind" | "daemon.shutdown" => {
                if scope != Scope::Console {
                    return Response::err(id, code::FORBIDDEN, "this method requires the console scope");
                }
                if req.method == "daemon.shutdown" {
                    self.request_shutdown();
                    return Response::ok(id, json!({"shutting_down": true}));
                }
                // The approval broker, budget and ratification land with the agent loop (Step 2, M5).
                Response::err(id, code::NOT_FOUND, "no such approval or target")
            }
            // `specs/138a` §2.3 item 2: the app's stop, the same shutdown as `daemon.shutdown`. Reached only from [`Daemon::app_act`], after
            // the key's grants were read again and `app.request` written; `dispatch` answers it from no other socket.
            "app.daemon_stop" => {
                if scope != Scope::App {
                    return Response::err(id, code::METHOD_NOT_FOUND, "unknown method");
                }
                self.request_shutdown();
                Response::ok(id, json!({"shutting_down": true}))
            }
            _ => Response::err(id, code::METHOD_NOT_FOUND, "unknown method"),
        }
    }
}

/// Does a `hello` carry `driver` or `take` (136-A1 F3)?
fn carries_driver(params: &Value) -> bool {
    !params["driver"].is_null() || !params["take"].is_null()
}

fn driver_not_allowed(id: Value) -> Response {
    seat_error(id, code::DRIVER_NOT_ALLOWED, "driver_not_allowed", "only a console may claim the driver seat: the app sends turns without it", json!({}))
}

/// A seat refusal: `data.reason` names it as the spec does, beside what else it carries.
fn seat_error(id: Value, c: i64, reason: &str, message: &str, mut data: Value) -> Response {
    data["reason"] = json!(reason);
    let mut r = Response::err(id, c, message);
    r.error.as_mut().unwrap().data = Some(data);
    r
}

async fn write_line<W: tokio::io::AsyncWrite + Unpin, T: serde::Serialize>(w: &mut W, v: &T) -> io::Result<()> {
    let mut s = serde_json::to_string(v).map_err(io::Error::other)?;
    s.push('\n');
    w.write_all(s.as_bytes()).await?;
    w.flush().await
}

#[cfg(test)]
mod ratify_peer_tests {
    /// specs/138b AC-R1-E1 (§19.16 item 2): a ratification from a connection that is not a local process of the operator's own OS user is
    /// refused: another user, or a peer whose pid the socket does not name.
    #[test]
    fn spec_138b_ac_r1_e1_a_ratification_only_from_this_machine_as_the_operator() {
        assert!(super::ratify_from_here(Some(42), 501, 501));
        assert!(!super::ratify_from_here(Some(42), 502, 501), "another OS user");
        assert!(!super::ratify_from_here(None, 501, 501), "no local pid");
        assert!(!super::ratify_from_here(Some(0), 501, 501), "pid 0 is no process");
        assert!(!super::ratify_from_here(Some(-1), 501, 501), "a negative pid is no process");
    }

    /// specs/138b §19.9 item 6 with AC-R1-E1: ratifying or rejecting a staged change (`app.pending_ratify` or `app.pending_discard` of an
    /// `sp-` id) is held to this machine as `app.ratify_*` is; held research (`he-`) and the other review methods are not.
    #[test]
    fn spec_138b_ac_r1_e1_a_staged_change_is_ratified_only_from_this_machine() {
        use serde_json::json;
        assert!(super::is_ratification("app.ratify_apply", &json!({})) && super::is_ratification("app.ratify_preview", &json!({})));
        assert!(super::is_ratification("app.pending_ratify", &json!({"entry_id": format!("sp-{}", "a".repeat(24))})));
        assert!(!super::is_ratification("app.pending_ratify", &json!({"entry_id": format!("he-{}", "a".repeat(24))})));
        assert!(super::is_ratification("app.pending_discard", &json!({"entry_id": format!("sp-{}", "a".repeat(24))})), "a staged reject writes a governed file");
        assert!(!super::is_ratification("app.pending_discard", &json!({"entry_id": format!("he-{}", "a".repeat(24))})));
        assert!(!super::is_ratification("app.retro_accept", &json!({"entry_id": format!("sp-{}", "a".repeat(24))})));
    }
}
