//! The bridge between the window and the daemon (spec 111 §3.2): it keeps two narrator connections (one for calls, one for
//! `events.subscribe`), forwards the daemon's notifications to the window in batches, says when it is not connected, and
//! attaches again when the daemon comes back. It never starts a daemon.
//!
//! With a paired key (spec 120 §2 item 7, §3) the two connections are made on the daemon's app socket instead, each proved
//! by a signature; the first time, a ticket a terminal handed over pairs the key. With no key, a key the daemon refuses, or
//! a daemon with no app socket, it attaches on the narrator socket and reads, as before. Either way the window can ask for
//! the same nine reads; a paired window can also ask for the encyclopedia's eleven (spec 117 §3; `crate::ency`), which the
//! client never sends on the narrator socket. Nothing else can be named.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};

use crate::client::{Client, Error, Hello, Method};
use crate::key::{self, AppKey, KeyStore};
use crate::locate::{self, Found, SummaryCache};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Conn {
    pub connected: bool,
    pub detail: String,
    /// The short name of the key this window proved, when it is attached on the app socket (spec 120); `None` when it reads
    /// on the narrator socket.
    pub paired: Option<String>,
    /// The grants that key held when the session opened.
    pub grants: Vec<String>,
    /// The `app.*` methods those grants reach on this daemon, as its `app.hello` named them (spec 138b §2.5 H3 item 1), in the
    /// window's words for them ([`window_names`]: the window never names a daemon method). `None`: the daemon predates the list, so
    /// it is older than the window and a card says "update this daemon" (AC-18).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub methods: Option<Vec<String>>,
    /// Why a window that has a key (or was handed a ticket) is reading without one: the key was refused, could not be
    /// read, the pairing failed. Empty when it is paired or never tried. The title row shows it (spec 120 §6 item 2).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unpaired_because: String,
    /// The code this window asked the daemon's operator to type at a terminal (spec 120 §13.1), while it waits. The window
    /// shows it; it is never sent anywhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pair_code: Option<String>,
    /// Which attachment this is (spec 138b P6, red-team re-read of #1129): a new number each time the bridge attaches, so a window
    /// that sees `connected` stay true across a reconnect (both changes drawn at once) still knows it is another connection. 0 while
    /// detached.
    pub epoch: u64,
    /// The Delphi this window was attached to is not there any more and the bridge no longer looks for it (spec 151 §14.6 item 6):
    /// `stopped` when it was stopped (its presence file went with it), `crashed` when it was not. `None` in every other state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gone: Option<&'static str>,
    /// What went wrong, in the program's own words: for the window's Details only (§14.6 item 6). Empty when nothing did.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub technical: String,
}

/// The daemon's `app.*` methods in the window's words (spec 138b §2.5 H3 item 1): the answer to a card is `answer`, as the window's
/// command is named; any other `app.<noun>_<verb>` is `<noun>.<verb>`, as the window names its requests (`task.cancel`,
/// `research.ask`, `update.apply`). The window compares these words; only this side names the daemon's methods.
pub fn window_names(methods: Option<Vec<String>>) -> Option<Vec<String>> {
    methods.map(|m| {
        m.iter()
            .filter_map(|x| match x.strip_prefix("app.") {
                Some(x) => Some(if x == "approval_resolve" { "answer".to_string() } else { x.replacen('_', ".", 1) }),
                // A feature the daemon names beside a method (`specs/138b` §18.2 P9 item 3) reaches the window as it is.
                None => crate::client::FEATURES.contains(&x.as_str()).then(|| x.clone()),
            })
            .collect()
    })
}

impl Conn {
    fn off(detail: &str) -> Conn {
        Conn { connected: false, detail: detail.to_string(), paired: None, grants: Vec::new(), methods: None, unpaired_because: String::new(), pair_code: None, epoch: 0, gone: None, technical: String::new() }
    }
}


/// An app turn whose `expected_seq` is behind its mission (`delphi_core::proto::code::THREAD_SEQ_MISMATCH`, spec 138a §13.2 item 2).
pub const THREAD_SEQ_MISMATCH: i64 = -32014;
/// What the window is told when a turn was refused because the thread moved on: nothing was sent, and sending again is safe.
pub const TURN_MOVED_ON: &str = "the thread moved on since this window drew it; nothing was sent: send it again";

/// What the bridge found out about the key, once: the key, none, or why it could not be read.
type Loaded = Result<Option<AppKey>, String>;

/// Where the bridge sends what the window should know. The app's is the window; a test's is a channel.
pub trait Sink: Send + Sync + 'static {
    fn conn(&self, c: &Conn);
    /// Persisted events (`event` notifications), in order, with the hash of the daemon they came from (spec 136 §3.4 item 7; empty
    /// when the socket's name carries none).
    fn events(&self, from: &str, batch: Vec<Value>);
    /// A live text frame (`delta.frame`): never persisted, only for text that is still being written.
    fn frame(&self, from: &str, frame: Value);
    /// The daemon dropped notifications for this client: ask for the state again.
    fn resync(&self);
}

/// What the connection says until the bridge's first try to attach has an outcome (the app cache's first draw waits on it).
pub const LOOKING: &str = "Looking for Delphi";
/// Said while no project is open: the start screen is showing.
pub const NOTHING_OPEN: &str = "No project is open";
/// Said while the bridge attaches again after it lost Delphi (spec 151 §14.6 item 6); what went wrong is [`Conn::technical`].
pub const RECONNECTING: &str = "Reconnecting to Delphi\u{2026}";
/// How long nothing may answer before the window is told that Delphi stopped, and the bridge stops looking. An update or a restart at a
/// terminal is back well within it.
pub const GONE_AFTER: Duration = Duration::from_secs(15);

/// How to remove the record of a key that was approved and could not be kept.
const KEY_NOT_KEPT: &str = "`delphi app list` in a terminal names it, and `delphi app revoke <name>` removes it";

/// What a call is told while there is no connection.
pub const NOT_CONNECTED: &str = "not connected to Delphi";

/// What the window is told when it asks for something to be started without a paired key.
pub const NOT_PAIRED_TO_ASK: &str = "asking from this window needs a paired key: run `delphi app` in a terminal once";
/// What the window is told when a daemon from before spec 138b §21 refuses an act for naming its mission: nothing ran, in that mission or
/// in another.
pub const CANNOT_NAME_MISSION: &str = "this Delphi is older than the app and cannot be told which conversation to work in, so nothing was started or stopped: update it with `delphi update`, then restart it";

/// The refusals an older daemon gives an act that names its mission: the general one of its parameter check, and the two of the methods
/// that check their own parameters. Any other error is passed on as it is.
fn said_of_mission(e: String) -> String {
    let older = ["`mission` is not one of them", "`project_id` is not one of them", "`app.research_cancel` takes `run_id` alone", "takes a `task_id`, `all: true`, or a `mission`"];
    if older.iter().any(|o| e.contains(o)) { CANNOT_NAME_MISSION.into() } else { e }
}

/// The parameters of a read for the mission the window names: `{mission_id}` when it is a mission id (lowercase letters, digits
/// and `-`, at most 64, not starting with `-`, as the daemon's `valid_mission_id` takes it), `{}` with none; anything else is refused and
/// the daemon is not asked.
pub fn mission_param(mission: Option<&str>) -> Result<Value, String> {
    match mission {
        None | Some("") => Ok(json!({})),
        Some(m) if m.len() <= 64 && !m.starts_with('-') && m.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') => Ok(json!({ "mission_id": m })),
        Some(_) => Err("that is not a mission id this app sends".into()),
    }
}

/// The parameters of `sources.claims` (spec 098 §20.11 F1, spec 138b K1b): `{host}`, and `{cursor}` when the window names the
/// `next_cursor` of an earlier page. The host is checked for the shape of a source card's ASCII host (lowercase letters, digits, `.`
/// and `-`, at most 253, starting with a letter or digit) and the cursor for the daemon's (`c` and digits); anything else is refused
/// and the daemon is not asked. The daemon still refuses a host with no open card.
pub fn claims_params(host: &str, cursor: Option<&str>) -> Result<Value, String> {
    let host_ok = !host.is_empty() && host.len() <= 253 && host.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
    if !host_ok {
        return Err("that is not a source card's host".into());
    }
    match cursor {
        None | Some("") => Ok(json!({ "host": host })),
        Some(c) if c.len() >= 2 && c.len() <= 10 && c.starts_with('c') && c[1..].bytes().all(|b| b.is_ascii_digit()) => Ok(json!({ "host": host, "cursor": c })),
        Some(_) => Err("that is not a page of a source card's claims".into()),
    }
}

/// How to give this key `private`, in words: its name only when it is of the daemon's form (`app-` and six hex digits), single-quoted;
/// otherwise a placeholder and where to find the name. The name came from the daemon and is never put in a command unchecked.
pub fn grant_private_words(name: &str) -> String {
    grant_words(name, "private")
}

/// How to give this key `grant`, in words, as [`grant_private_words`] says it: the key's name only when it is of the daemon's form,
/// single-quoted; the grant is one of this app's fixed words.
pub fn grant_words(name: &str, grant: &str) -> String {
    let ok = name.len() == 10 && name.starts_with("app-") && name[4..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let grant = if grant.bytes().all(|b| b.is_ascii_lowercase()) && !grant.is_empty() && grant.len() <= 12 { grant } else { "<grant>" };
    if ok {
        format!("`delphi app grant '{name}' {grant}` in a terminal gives it")
    } else {
        format!("`delphi app list` in a terminal names this key, and `delphi app grant <name> {grant}` gives it")
    }
}

/// What the window is told of a private read on a key without `private` (spec 138b §2.2 P1 item 6): what the grant is, then how to give it.
pub const NO_PRIVATE: &str = "this app's key does not hold `private`, the grant for your private records (the project history, the mission notebook, and the bodies that can quote what you typed):";

/// The knowledge base reads the window may ask for through `kb.get` (spec 111 §2.2): search, listings, one document, and a
/// picture beside a document (the daemon decodes it and sends pixels, never the file), and the golden set's retrieval-quality history
/// (`specs/140` slice H: numbers and run stamps, read from the daemon's ledger). Everything else under `/v1/` is left out.
pub const KB_READS: [&str; 7] = ["/v1/search", "/v1/documents", "/v1/doc", "/v1/image", "/v1/kinds", "/v1/collections", "/v1/eval/history"];

/// Whether `target` is one of [`KB_READS`], with or without a query, and short enough for the daemon to take.
pub fn kb_target_ok(target: &str) -> bool {
    let path = target.split('?').next().unwrap_or("");
    target.len() <= 2048 && !target.contains(['\n', '\r', '#']) && KB_READS.contains(&path)
}

/// The most pixels a side the window may ask a picture for (spec 118 §4 item 3). The daemon holds the same ceiling; the
/// bridge holds it too, so a window that asks for more never makes the daemon decode and send it.
pub const IMAGE_SIDE_MAX: u64 = 1600;

/// The `kb.get` target the bridge sends for a target the window asked for, or `None` when the window may not make that
/// read. Every target must pass [`kb_target_ok`]. A picture's size, `max`, is clamped to 1 to [`IMAGE_SIDE_MAX`] here,
/// read the way the daemon reads it (percent-decoded name and value, the last one given counts); a `max` that is not a
/// number is dropped, so the daemon's default applies. A library picture is one more form of the image read (spec 118 §4
/// item 4), and only that form: `src=lib:<source>/<file>` given once, with `max` and nothing else, a plain source id and a
/// plain picture name. It is sent rebuilt from those two parts; the daemon serves it only with its licence record, and
/// refuses one without (`no licence record`, spec 118 §2 item 2).
pub fn kb_target(target: &str) -> Option<String> {
    if !kb_target_ok(target) {
        return None;
    }
    let Some(("/v1/image", query)) = target.split_once('?') else { return Some(target.to_string()) };
    let mut kept: Vec<String> = Vec::new();
    let mut max = None;
    let (mut lib, mut srcs, mut others) = (None, 0, 0);
    for part in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        let key = query_decode(k);
        match key.as_str() {
            "max" => max = Some(query_decode(v)),
            _ => {
                if key == "src" {
                    srcs += 1;
                    if let Some(r) = query_decode(v).strip_prefix("lib:") {
                        lib = Some(r.to_string());
                    }
                } else {
                    others += 1;
                }
                kept.push(part.to_string());
            }
        }
    }
    let max = max.and_then(|v| v.parse::<u64>().ok()).map(|n| format!("max={}", n.clamp(1, IMAGE_SIDE_MAX)));
    if let Some(r) = lib {
        // The library form: one `src`, no other name, a plain `<source>/<file>`.
        let (sid, file) = r.split_once('/')?;
        if srcs != 1 || others != 0 || !lib_part(sid) || !lib_part(file) || !is_picture(file) {
            return None;
        }
        return Some(format!("/v1/image?src=lib:{}/{}{}", sid, file, max.map(|m| format!("&{m}")).unwrap_or_default()));
    }
    kept.extend(max);
    Some(format!("/v1/image?{}", kept.join("&")))
}

/// A source id or a picture's file name as the library writes them: letters, digits, `.`, `_` and `-`, never `.` or `..`.
fn lib_part(s: &str) -> bool {
    !s.is_empty() && s.len() <= 200 && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// A picture the daemon decodes: PNG, JPEG, GIF or WebP (an SVG is never served, spec 118 §4 item 2).
fn is_picture(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp"].iter().any(|e| l.ends_with(e))
}

/// A query name or value decoded as the daemon decodes it (`kbserve::parse_query`): `+` is a space, `%XX` a byte.
fn query_decode(s: &str) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'+', _, _) => out.push(b' '),
            (b'%', Some(h), Some(l)) => {
                out.push(h * 16 + l);
                i += 2;
            }
            (c, _, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// How the bridge finds the socket: the app's asks `delphi`; a test's names its own.
pub type Locator = Box<dyn Fn() -> Option<(Value, PathBuf)> + Send + Sync>;

const BATCH_MAX: usize = 256;
const BATCH_WAIT: Duration = Duration::from_millis(40);
const CALL_TIMEOUT: Duration = Duration::from_secs(20);
/// Said while the bridge attaches again because a call got no answer.
const CALLS_LOST: &str = "Delphi did not answer in time";

/// The workspace a narrator socket is named with.
fn hash_of_socket(sock: &Path) -> Option<String> {
    sock.file_name()?.to_str()?.strip_suffix(".narrator.sock").filter(|h| locate::is_hash(h)).map(String::from)
}

pub struct Bridge {
    version: String,
    locate: Locator,
    conn: Mutex<Conn>,
    info: Mutex<Value>,
    /// The connection the window's calls go over. One pointed at another daemon gets a new inner lock, so a pick never waits for a slow
    /// answer of the daemon it leaves.
    calls: Mutex<Arc<Mutex<Option<Client>>>>,
    stop: AtomicBool,
    /// Where the key is kept; `None` for a bridge that only ever reads on the narrator socket.
    keys: Option<Box<dyn KeyStore>>,
    /// The key, asked of the store once in the app's life (a keychain may ask the operator; it is not asked again and again).
    key: Mutex<Option<Loaded>>,
    /// A pairing ticket a terminal handed over, until it is used. Held in memory only.
    ticket: Mutex<Option<String>>,
    /// The code shown while a request waits to be approved at a terminal (spec 120 §13.1), and what to say when it ended unapproved.
    pairing: Mutex<Option<String>>,
    pair_note: Mutex<String>,
    /// Asked once for each daemon this window attaches to.
    pair_tried: AtomicBool,
    /// A key was just approved: leave the read-only connection and attach again with it.
    reattach: AtomicBool,
    /// The call connection was lost (a call timed out, or its socket closed) while the event connection may be healthy: [`Bridge::pump`]
    /// ends, so the bridge says so and attaches both again. Without it the window said "Connected" and refused every call from then on.
    calls_lost: AtomicBool,
    /// Where [`Bridge::adopt`] pointed the bridge (spec 130 §3.2): that daemon's info and narrator socket. `None` until it is, and
    /// the locator decides. It stays, so a daemon that goes away is looked for again where it was.
    target: Mutex<Option<(Value, PathBuf)>>,
    /// The narrator socket the bridge is attached, or trying to attach, to.
    current: Mutex<Option<PathBuf>>,
    /// Nothing is attached until [`Bridge::adopt`] names a daemon: the start screen is showing (spec 130 §3.2).
    held: AtomicBool,
    /// [`Bridge::adopt`] was called: the connection that is open is dropped and the bridge attaches again, to the new target.
    switch: AtomicBool,
    /// The number of the last pick this bridge took ([`Bridge::adopt`]): one that comes later but was made earlier changes nothing.
    picks: Mutex<u64>,
    /// How many times the bridge was pointed at another daemon. A call that waited for its turn across a switch is not sent.
    switches: std::sync::atomic::AtomicU64,
    /// The value of `switches` that the attach now under way belongs to. When they differ, what it made or says is of the daemon before,
    /// and is dropped ([`Bridge::keep_calls`], [`Bridge::say`]).
    attaching: std::sync::atomic::AtomicU64,
    /// One start at a time for each workspace, so two picks in one never start it twice ([`Bridge::starting`]).
    starting: Mutex<std::collections::BTreeMap<String, Arc<Mutex<()>>>>,
    /// [`GONE_AFTER`]; a test's is shorter.
    gone_after: Mutex<Duration>,
    summaries: Mutex<SummaryCache>,
    /// The app turn sequence this window last saw for each mission (spec 138a §13.2 item 2): from a turn's answer, a `turn.accepted`
    /// event, or a `thread_seq_mismatch` refusal's `current_seq`. Sent as `expected_seq`; never used to retry a refused turn.
    turn_seq: Mutex<std::collections::HashMap<String, u64>>,
    /// How many times the bridge has attached: the next [`Conn::epoch`].
    epochs: std::sync::atomic::AtomicU64,
    /// Where the window is told what changed, once [`Bridge::run`] has it: a claim, a refusal and a lost seat change the connection's state.
    sink: Mutex<Option<Arc<dyn Sink>>>,
    /// The app cache (spec 138a §14.2, slice K2), once the app gives it one: wiped here on unpair and key rotation, pruned on a
    /// workspace's removal. `None` in a bridge that keeps nothing.
    cache: Mutex<Option<Arc<crate::cache::AppCache>>>,
}

/// A fresh `turn_id` (spec 138a §13.2 item 2): 16 random bytes as 32 hex digits, made per send. Should the system's generator fail,
/// the time and the pid stand in: still never derived from the key.
fn new_turn_id() -> String {
    let bytes: Vec<u8> = match key::new_seed() {
        Ok(seed) => seed[..16].to_vec(),
        Err(_) => {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            ((t as u64).to_le_bytes().into_iter().chain((std::process::id() as u64).to_le_bytes())).collect()
        }
    };
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Bridge {
    /// A bridge with no key store: it attaches on the narrator socket only.
    pub fn new(version: &str, locate: Locator) -> Arc<Bridge> {
        Bridge::build(version, locate, None)
    }

    /// A bridge that proves a paired key when `keys` holds one (spec 120 §2 item 7).
    pub fn with_keys(version: &str, locate: Locator, keys: Box<dyn KeyStore>) -> Arc<Bridge> {
        Bridge::build(version, locate, Some(keys))
    }

    fn build(version: &str, locate: Locator, keys: Option<Box<dyn KeyStore>>) -> Arc<Bridge> {
        Arc::new(Bridge {
            version: version.to_string(),
            locate,
            conn: Mutex::new(Conn::off(LOOKING)),
            info: Mutex::new(json!({ "roles": {} })),
            calls: Mutex::default(),
            stop: AtomicBool::new(false),
            keys,
            key: Mutex::new(None),
            ticket: Mutex::new(None),
            pairing: Mutex::new(None),
            pair_note: Mutex::new(String::new()),
            pair_tried: AtomicBool::new(false),
            reattach: AtomicBool::new(false),
            calls_lost: AtomicBool::new(false),
            target: Mutex::new(None),
            current: Mutex::new(None),
            held: AtomicBool::new(false),
            switch: AtomicBool::new(false),
            picks: Mutex::new(0),
            switches: std::sync::atomic::AtomicU64::new(0),
            attaching: std::sync::atomic::AtomicU64::new(0),
            starting: Mutex::new(std::collections::BTreeMap::new()),
            gone_after: Mutex::new(GONE_AFTER),
            summaries: Mutex::new(SummaryCache::new()),
            turn_seq: Mutex::new(std::collections::HashMap::new()),
            epochs: std::sync::atomic::AtomicU64::new(0),
            sink: Mutex::new(None),
            cache: Mutex::new(None),
        })
    }

    /// Give the bridge the ticket a terminal handed this app (spec 120 §2 item 3). It is used once, at the next attach.
    pub fn offer_ticket(&self, ticket: Option<String>) {
        if let Some(t) = ticket.filter(|t| key::is_ticket(t)) {
            *self.ticket.lock().unwrap() = Some(t);
        }
    }

    /// Forget a ticket that was not used.
    pub fn drop_ticket(&self) {
        *self.ticket.lock().unwrap() = None;
    }

    /// Whether a ticket was handed over and not used yet.
    pub fn has_ticket(&self) -> bool {
        self.ticket.lock().unwrap().is_some()
    }

    pub fn conn(&self) -> Conn {
        self.conn.lock().unwrap().clone()
    }

    /// Give the bridge the app cache (spec 138a §14.2): from then on an unpair and a new key wipe the workspace's folder, and a list of
    /// workspaces prunes the folders of removed ones.
    pub fn set_cache(&self, cache: Arc<crate::cache::AppCache>) {
        *self.cache.lock().unwrap() = Some(cache);
    }

    pub fn cache(&self) -> Option<Arc<crate::cache::AppCache>> {
        self.cache.lock().unwrap().clone()
    }

    /// Point the cache at the workspace this window shows (or, with no daemon found, the one it showed last) and at the key it proved.
    /// A window reading without its key (refused, or never paired) keeps nothing on disk; with no daemon to ask, the stored key names
    /// the file, so a cold start draws what that key's cache holds.
    pub fn select_cache(&self) {
        let Some(cache) = self.cache() else { return };
        let Some(ws) = self.pointed().or_else(|| cache.last()) else { return };
        let conn = self.conn();
        let refused = matches!(*self.key.lock().unwrap(), Some(Err(_)));
        let key = if refused || (conn.connected && conn.paired.is_none()) { None } else { self.home_key().map(|k| crate::cache::key_id(&key::public_hex(k.seed()))) };
        cache.select(&ws, key.as_deref());
    }

    /// Wipe the cache of the workspace this window is attached to, or trying to attach to (an unpair, a new key).
    fn wipe_cache(&self) {
        if let (Some(cache), Some(ws)) = (self.cache(), self.current()) {
            cache.wipe(&ws);
        }
    }

    pub fn info(&self) -> Value {
        self.info.lock().unwrap().clone()
    }

    /// Attach to nothing until [`Bridge::adopt`] names a daemon (the start screen is showing).
    pub fn hold(&self) {
        self.held.store(true, Ordering::SeqCst);
    }

    pub fn held(&self) -> bool {
        self.held.load(Ordering::SeqCst)
    }

    /// The hash of the daemon the bridge is attached to or looking for, when it has one.
    pub fn current(&self) -> Option<String> {
        hash_of_socket(self.current.lock().unwrap().as_deref()?)
    }

    /// The daemons of `home` (spec 130 §3.1), with a summary for each running one when `summaries` is asked for (§3.3: no
    /// daemon is read more than once in five seconds), the one this window shows first.
    pub fn daemons(&self, home: &Path, summaries: bool) -> Vec<Found> {
        let mut found = locate::discover(home);
        if summaries {
            let shown = self.current().filter(|_| !self.held());
            locate::add_summaries(&mut found, &mut self.summaries.lock().unwrap(), shown.as_deref());
        }
        found
    }

    /// The list of workspaces (spec 136 §3.4) made of `found`, as [`Bridge::daemons`] finds them, and the folders of `<home>/workspaces/`:
    /// what the needs-you total counts. Reads files; starts nothing. A workspace that is not there any more takes its cache with it (spec
    /// 138a §14.2 item 3); a list cut short prunes nothing.
    pub fn workspaces_of(&self, home: &Path, uid: u32, found: &[Found]) -> locate::WorkspaceList {
        let list = locate::workspaces_from(home, locate::default_home().as_deref(), uid, found);
        if let Some(cache) = self.cache().filter(|_| list.not_shown == 0) {
            cache.prune(&list.workspaces.iter().map(|w| w.hash.clone()).collect::<Vec<_>>());
        }
        list
    }

    /// Show `found` (spec 151 §14.6 item 2): the window's pick number `pick` is taken only when it is newer than the last one taken, so a
    /// slow earlier pick never replaces a later one, whichever is ready first. `false`: it was too late, and nothing changed. The daemon
    /// this window is already attached to is not attached again. `info_for` makes what the window is told about it
    /// ([`locate::info_for`]); it is not called when nothing changes.
    pub fn adopt(&self, pick: u64, found: &Found, info_for: impl FnOnce(&Found) -> Value) -> bool {
        // Held to the end: a second pick waits for the first, and then replaces it.
        let mut last = self.picks.lock().unwrap();
        if pick <= *last {
            return false;
        }
        *last = pick;
        if self.current().as_deref() == Some(&found.hash) && !self.held() && self.conn().connected {
            return true;
        }
        self.point(found, info_for(found));
        true
    }

    fn point(&self, found: &Found, info: Value) {
        *self.target.lock().unwrap() = Some((info, found.narrator_socket.clone()));
        {
            // Together, so no call that begins after the switch can still find the connection to the one before.
            let mut calls = self.calls.lock().unwrap();
            self.switches.fetch_add(1, Ordering::SeqCst);
            *calls = Arc::default();
        }
        // A key paired with one daemon is refused by another (spec 130 §3.2): what was learned about it is not carried over.
        *self.key.lock().unwrap() = None;
        *self.pairing.lock().unwrap() = None;
        self.pair_note.lock().unwrap().clear();
        self.pair_tried.store(false, Ordering::SeqCst);
        // Until the attach has an outcome, the connection is being looked for: the first draw waits for that (`first_draw`).
        {
            let mut conn = self.conn.lock().unwrap();
            *conn = Conn::off(LOOKING);
            if let Some(sink) = self.sink.lock().unwrap().as_ref() {
                sink.conn(&conn);
            }
        }
        self.held.store(false, Ordering::SeqCst);
        self.switch.store(true, Ordering::SeqCst);
    }

    /// A shorter [`GONE_AFTER`].
    #[cfg(test)]
    pub fn gone_after(&self, d: Duration) {
        *self.gone_after.lock().unwrap() = d;
    }

    /// The name of what the bridge was pointed at.
    #[cfg(test)]
    pub fn target_name(&self) -> Option<String> {
        self.target.lock().unwrap().as_ref().and_then(|(i, _)| i["workspace_name"].as_str().map(String::from))
    }

    /// Whether the window was pointed at another daemon since the attach now under way began.
    fn is_left(&self) -> bool {
        self.switches.load(Ordering::SeqCst) != self.attaching.load(Ordering::SeqCst)
    }

    /// Keep the call connection an attach made, unless the window left that daemon meanwhile: a call must never go to the one before.
    fn keep_calls(&self, calls: Client) -> bool {
        let mut held = self.calls.lock().unwrap();
        if self.is_left() {
            return false;
        }
        *held = Arc::new(Mutex::new(Some(calls)));
        true
    }

    /// The lock a start of the workspace `hash` names is made under.
    pub fn starting(&self, hash: &str) -> Arc<Mutex<()>> {
        self.starting.lock().unwrap().entry(hash.to_string()).or_default().clone()
    }

    /// A short-lived connection to `found`'s app socket with the home's key, for one act that is asked before the window shows that
    /// Delphi, or without showing it: the client, what the key may do there, and the key's name. It subscribes to nothing, and closes when
    /// it is dropped.
    pub fn visit(&self, found: &Found) -> Result<(Client, Hello, String), Error> {
        let key = self.home_key().ok_or(Error::NotPaired)?;
        let (c, hello) = Client::attach_app(&found.app_socket, &self.version, &key)?;
        c.set_read_timeout(Some(CALL_TIMEOUT));
        Ok((c, hello, key.name))
    }

    /// Whether this app holds a key for the home, as it is kept.
    pub fn has_key(&self) -> bool {
        self.home_key().is_some()
    }

    /// Use the ticket a terminal handed over (spec 120 §2 item 3) while no project is open: the key is paired and kept, and the
    /// connection it was proved on is dropped. Nothing is shown and no project is opened by it.
    pub fn pair_while_held(&self, app: &Path) {
        if self.ticket.lock().unwrap().is_none() {
            return;
        }
        let Some(keys) = self.keys.as_deref() else { return };
        self.attaching.store(self.switches.load(Ordering::SeqCst), Ordering::SeqCst);
        let done = self.attach_paired(app, keys);
        if !self.is_left() {
            *self.calls.lock().unwrap() = Arc::default();
        }
        if let Err(why) = done {
            *self.pair_note.lock().unwrap() = why;
        }
    }

    /// The home's key: the one this window loaded, or the store's. `None` when there is none, or it could not be read.
    fn home_key(&self) -> Option<AppKey> {
        if let Some(Ok(Some(k))) = self.key.lock().unwrap().clone() {
            return Some(k);
        }
        self.keys.as_deref()?.load().ok().flatten()
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// What `read` brought, and the workspace of the Delphi it was read from: `None` when the window went to another one meanwhile, or
    /// shows none.
    pub fn read_at<T>(&self, read: impl FnOnce() -> T) -> (T, Option<String>) {
        let (asked, of) = (self.switches.load(Ordering::SeqCst), self.pointed());
        let got = read();
        (got, of.filter(|_| self.switches.load(Ordering::SeqCst) == asked))
    }

    /// Whether the window still shows `ws`, which [`Bridge::read_at`] named.
    pub fn shows(&self, ws: &str) -> bool {
        self.pointed().as_deref() == Some(ws)
    }

    /// The workspace the window was last pointed at, from the moment it was; [`Bridge::current`] follows once the attach to it begins.
    pub fn pointed(&self) -> Option<String> {
        let target = self.target.lock().unwrap().as_ref().map(|(_, s)| s.clone());
        target.or_else(|| self.current.lock().unwrap().clone()).as_deref().and_then(hash_of_socket)
    }

    /// One allowed read. A refusal from the daemon is an error the window shows; a lost connection also drops the call
    /// connection and tells the event loop (`calls_lost`), which attaches both again. The call itself is never sent a second time.
    pub fn call(&self, method: Method, params: Value) -> Result<Value, String> {
        self.call_err(method, params).map_err(|e| e.to_string())
    }

    /// [`Bridge::call`], keeping the daemon's error whole (its code and data), for the seat's refusals.
    fn call_err(&self, method: Method, params: Value) -> Result<Value, Error> {
        let asked = self.switches.load(Ordering::SeqCst);
        let calls = self.calls.lock().unwrap().clone();
        let mut guard = calls.lock().unwrap();
        // The window went to another Delphi while this call waited for its turn: it was meant for the one before, and is not sent.
        if self.switches.load(Ordering::SeqCst) != asked {
            return Err(Error::Protocol(NOT_CONNECTED.to_string()));
        }
        let client = guard.as_mut().ok_or_else(|| Error::Protocol(NOT_CONNECTED.to_string()))?;
        match client.call(method, params) {
            Ok(v) => Ok(v),
            Err(e) => {
                if e.is_disconnect() {
                    *guard = None;
                    // One that was lost after the window left it is no loss of the new one.
                    if self.switches.load(Ordering::SeqCst) == asked {
                        self.calls_lost.store(true, Ordering::SeqCst);
                    }
                }
                Err(e)
            }
        }
    }

    /// One of the `private` grant's reads (spec 138b §2.2 P1 items 4-6): the project history or the mission notebook of the daemon's open
    /// mission. Sent only when this window's key held `private` when its session opened; otherwise the answer is the sentence that says
    /// what the grant is and how to give it, and the daemon is not asked. The daemon reads the key's record again for every call.
    ///
    /// `mission`: the mission the window shows (spec 138b §2.2 P1 item 5, `app.notes_get {mission_id}`), checked for a mission id's form
    /// ([`mission_param`]); without one the daemon reads its open mission's.
    pub fn private_read(&self, method: Method, mission: Option<&str>) -> Result<Value, String> {
        if !matches!(method, Method::HistoryView | Method::NotesGet) {
            return Err("that is not a private read this app makes".into());
        }
        self.private_call(method, mission_param(mission)?)
    }

    /// `app.decision_get` (spec 138b §2.2 P2 items 1-2, `private`): one raised decision (`raised:<id>`) or digest pick (`digest:<pick
    /// id>`) of the mission the window shows, the id checked for its form ([`crate::answer::decision_id`]). Sent as the other private
    /// reads are: only when the key holds `private`.
    pub fn decision_read(&self, id: &str, mission: Option<&str>) -> Result<Value, String> {
        let id = crate::answer::decision_id(&Value::String(id.to_string())).ok_or("that is not a decision id this app sends")?.to_string();
        let mut params = mission_param(mission)?;
        params["id"] = Value::String(id);
        self.private_call(Method::DecisionGet, params)
    }

    /// Spec 138b §2.2 P3: a read of the host handoffs or the missions (`read`, paired-only), or of a handoff's body or the session's
    /// context (`private`, sent only when the key holds it), named by a fixed word; the parameters are built by `crate::work::read_params`.
    pub fn work_read(&self, what: &str, arg: &Value) -> Result<Value, String> {
        let (method, params) = crate::work::read_params(what, arg).ok_or("that is not a read this app makes, or its id is not of the form the daemon gives")?;
        if Method::PRIVATE.contains(&method) {
            self.private_call(method, params)
        } else {
            self.call(method, params)
        }
    }

    /// `app.export` (spec 138b §2.2 P4a item 1, `private`): the daemon-built Markdown of the latest session or a named one (`session`, `s_`
    /// and digits) or of the whole mission, of the mission the window shows. Fixed words and ids only: no Markdown, label or name is sent.
    pub fn export_read(&self, scope: &str, mission: Option<&str>, session: Option<&str>) -> Result<Value, String> {
        let mut params = mission_param(mission)?;
        match (scope, session) {
            ("mission", None) | ("session", None) => {}
            ("session", Some(s)) if s.len() <= 16 && s.strip_prefix("s_").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) => params["session"] = json!(s),
            _ => return Err("that is not an export this app asks for".into()),
        }
        params["scope"] = json!(scope);
        self.private_call(Method::Export, params)
    }

    fn private_call(&self, method: Method, params: Value) -> Result<Value, String> {
        let conn = self.conn();
        match conn.paired {
            None => Err(NOT_PAIRED_TO_ASK.into()),
            Some(name) if !conn.grants.iter().any(|g| g == "private") => Err(format!("{NO_PRIVATE} {}", grant_private_words(&name))),
            Some(_) => self.call(method, params),
        }
    }

    /// One of the four requests (spec 120 §4.2). Asked only when this window's key held `request` when its session
    /// opened; otherwise the answer is the sentence that says how to get there, and the daemon is not asked. The daemon
    /// reads the key's record again for every call, so a grant taken away since is refused there too.
    pub fn request(&self, method: Method, params: Value) -> Result<Value, String> {
        if !method.asks() {
            return Err("that is not a request this app makes".into());
        }
        let conn = self.conn();
        match conn.paired {
            None => return Err(NOT_PAIRED_TO_ASK.into()),
            Some(name) if !conn.grants.iter().any(|g| g == method.grant()) => return Err(format!("this app's key does not hold `{g}`: {}", grant_words(&name, method.grant()), g = method.grant())),
            Some(_) => {}
        }
        match method {
            Method::TaskSubmit => self.turn(params),
            _ if !params["mission"].is_null() => self.call(method, params).map_err(said_of_mission),
            _ => self.call(method, params),
        }
    }

    /// One of the `ratify` grant's two methods (`specs/138b` §19.9 item 1, slice R2), asked only when this window's key held `ratify`
    /// when its session opened; the daemon reads the key's record again at every call. A refusal keeps the daemon's reason
    /// (`error.data.reason`) when it is one of [`crate::ratify::REASONS`], so the window can say what to do (`ratify::said`).
    pub fn ratify_call(&self, method: Method, params: Value) -> Result<Value, String> {
        if !Method::RATIFY.contains(&method) {
            return Err("that is not a ratification this app makes".into());
        }
        let conn = self.conn();
        match conn.paired {
            None => return Err(NOT_PAIRED_TO_ASK.into()),
            Some(name) if !conn.grants.iter().any(|g| g == "ratify") => return Err(format!("this app's key does not hold `ratify`: {}", grant_words(&name, "ratify"))),
            Some(_) => {}
        }
        self.call_err(method, params).map_err(|e| crate::ratify::said(&e))
    }

    /// Send a turn (`app.task_submit`, spec 138a §13.2 item 2) with no seat: to the mission the window drew
    /// (spec 138b §21.2 item 1; none is asked for or filled in here, and without one nothing is sent), with the sequence this window last saw for it and a fresh `turn_id`. A `thread_seq_mismatch` is said, and
    /// remembered as the sequence to send next; it is never retried here, so the operator sends again once the thread is redrawn.
    fn turn(&self, mut params: Value) -> Result<Value, String> {
        let mission = crate::work::mission_id(&params["mission"]).ok_or("this window has drawn no conversation to send to; nothing was sent")?.to_string();
        let seq = self.turn_seq.lock().unwrap().get(&mission).copied().unwrap_or(0);
        params["expected_seq"] = json!(seq);
        params["turn_id"] = json!(new_turn_id());
        match self.call_err(Method::TaskSubmit, params) {
            Ok(v) => {
                if let Some(n) = v["seq"].as_u64() {
                    self.note_seq(&mission, n);
                }
                Ok(v)
            }
            Err(Error::Rpc { code: THREAD_SEQ_MISMATCH, data, .. }) => {
                if let Some(n) = data["current_seq"].as_u64() {
                    self.note_seq(&mission, n);
                }
                Err(TURN_MOVED_ON.into())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// `observe.state`, the first read a window makes on attaching; its `app_seq` (spec 138a §13.5 item 2, D4) seeds this window's
    /// sequence for the mission it names, so the first turn after attaching is sent with the mission's current sequence. A seen sequence
    /// never moves back. `mission`: the one the window shows, or none before it has drawn one (the daemon then names its own).
    pub fn state(&self, mission: Option<&str>) -> Result<Value, String> {
        let v = self.call(Method::ObserveState, mission_param(mission)?)?;
        self.saw_state(&v);
        Ok(v)
    }

    fn saw_state(&self, state: &Value) {
        if let (Some(m), Some(n)) = (state["mission_id"].as_str().filter(|m| !m.is_empty() && m.len() <= 64), state["app_seq"].as_u64()) {
            self.note_seq(m, n);
        }
    }

    /// A `turn.accepted` event moves this window's sequence for its mission on, whichever sender's turn it was.
    fn saw_turn(&self, event: &Value) {
        if event["type"] == "turn.accepted" {
            if let (Some(m), Some(n)) = (event["payload"]["mission"].as_str(), event["payload"]["seq"].as_u64()) {
                self.note_seq(m, n);
            }
        }
    }

    fn note_seq(&self, mission: &str, n: u64) {
        let mut seen = self.turn_seq.lock().unwrap();
        let at = seen.entry(mission.chars().take(64).collect()).or_insert(0);
        *at = (*at).max(n);
    }

    fn set_conn(&self, sink: &dyn Sink, connected: bool, detail: &str) {
        self.say(sink, Conn { connected, ..Conn::off(detail) });
    }

    /// Lost, and looking again: the plain words, with what went wrong for Details.
    fn say_lost(&self, sink: &dyn Sink, technical: &str) {
        self.say(sink, Conn { technical: technical.to_string(), ..Conn::off(RECONNECTING) });
    }

    fn say(&self, sink: &dyn Sink, mut c: Conn) {
        // A window that is reading while a request waits for its code (or after one ran out) says so.
        if c.connected && c.paired.is_none() {
            c.pair_code = self.pairing.lock().unwrap().clone();
            if c.unpaired_because.is_empty() {
                c.unpaired_because = self.pair_note.lock().unwrap().clone();
            }
        }
        // Said under the lock, so that what is said last is what is so.
        let mut cur = self.conn.lock().unwrap();
        if *cur != c && !self.is_left() {
            *cur = c.clone();
            sink.conn(&c);
        }
    }

    /// Attach: on the app socket with the paired key when there is one (or a ticket to pair with), otherwise, and whenever
    /// that does not open a session, on the narrator socket to read. Returns the event connection and what to tell the window.
    fn attach(&self, narrator: &Path, app: Option<&Path>) -> Result<(Client, Conn), Error> {
        let mut why_not_paired = String::new();
        if let (Some(app), Some(keys)) = (app, self.keys.as_deref()) {
            match self.attach_paired(app, keys) {
                Ok(Some((events, name, hello))) => {
                    let detail = "Connected to Delphi".to_string();
                    return Ok((events, Conn { connected: true, detail, paired: Some(name), grants: hello.grants, methods: window_names(hello.methods), unpaired_because: String::new(), pair_code: None, epoch: 0, gone: None, technical: String::new() }));
                }
                Ok(None) => {}
                Err(why) => why_not_paired = why,
            }
        }
        let calls = Client::attach(narrator, &self.version)?;
        calls.set_read_timeout(Some(CALL_TIMEOUT));
        let mut events = Client::attach(narrator, &self.version)?;
        events.call(Method::Subscribe, json!({}))?;
        if !self.keep_calls(calls) {
            return Err(Error::Closed);
        }
        let detail = "Connected to Delphi, read-only".to_string();
        Ok((events, Conn { connected: true, detail, paired: None, grants: Vec::new(), methods: None, unpaired_because: why_not_paired, pair_code: None, epoch: 0, gone: None, technical: String::new() }))
    }

    /// With no key, no ticket and an app socket to ask on, ask the daemon's operator to approve this app by a code (spec 120
    /// §13.1), once for each daemon. The window keeps reading meanwhile; the request waits on a thread of its own.
    fn maybe_ask_to_pair(self: &Arc<Self>, app: Option<&Path>, conn: &Conn, sink: &Arc<dyn Sink>) {
        let Some(app) = app.filter(|a| self.keys.is_some() && a.exists()) else { return };
        let unkeyed = matches!(self.key.lock().unwrap().as_ref(), Some(Ok(None)));
        if conn.paired.is_some() || !conn.unpaired_because.is_empty() || !unkeyed || self.pair_tried.swap(true, Ordering::SeqCst) {
            return;
        }
        let (me, app, sink) = (self.clone(), app.to_path_buf(), sink.clone());
        std::thread::spawn(move || me.ask_to_pair(&app, sink.as_ref()));
    }

    /// The request and the wait for its answer. The key is made here and kept only when the daemon says it was approved.
    fn ask_to_pair(&self, app: &Path, sink: &dyn Sink) {
        let end = |why: &str| {
            *self.pairing.lock().unwrap() = None;
            *self.pair_note.lock().unwrap() = why.to_string();
            self.say(sink, self.conn());
        };
        let asked_at = self.switches.load(Ordering::SeqCst);
        let Some(keys) = self.keys.as_deref() else { return };
        let Ok(seed) = key::new_seed() else { return end("the app could not make a key to ask with") };
        let asked = Client::knock(app).and_then(|(mut c, _)| {
            let asked = c.pair_request(&key::public_hex(&seed), &self.version)?;
            Ok((c, asked))
        });
        let (mut c, asked) = match asked {
            Ok(x) => x,
            Err(Error::Rpc { message, .. }) => return end(&format!("Delphi would not take a pairing request ({message}); `delphi app` in a terminal pairs this app")),
            Err(_) => return end("Delphi would not take a pairing request; `delphi app` in a terminal pairs this app"),
        };
        *self.pairing.lock().unwrap() = Some(asked.code.clone());
        self.say(sink, self.conn());
        c.set_read_timeout(Some(Duration::from_secs(1)));
        let until = std::time::Instant::now() + Duration::from_secs(asked.expires_in + 10);
        let outcome = loop {
            if self.stop.load(Ordering::SeqCst) || self.switches.load(Ordering::SeqCst) != asked_at {
                return;
            }
            match c.next_notification() {
                Ok(Some(n)) if n["method"].as_str() == Some("app.pair_result") => break n["params"].clone(),
                Ok(Some(_)) => {}
                Ok(None) if std::time::Instant::now() < until => {}
                _ => break json!({ "outcome": "expired" }),
            }
        };
        if outcome["outcome"].as_str() != Some("approved") || outcome["name"].as_str() != Some(asked.name.as_str()) {
            let why = if outcome["outcome"].as_str() == Some("cancelled") { "the request was cancelled after wrong codes" } else { "the request ran out before it was approved" };
            return end(&format!("{why}; restart the app, or run `delphi app` in a terminal, to pair it"));
        }
        let Some(key) = AppKey::new(&asked.name, seed) else { return end("Delphi approved a key this app cannot use") };
        if let Err(why) = keys.save(&key) {
            return end(&format!("approved, but the key could not be kept ({why}); {KEY_NOT_KEPT}"));
        }
        *self.key.lock().unwrap() = Some(Ok(Some(key)));
        // A new key: what was kept for this workspace under any other goes (spec 138a §14.2 item 3, key rotation).
        self.wipe_cache();
        *self.pairing.lock().unwrap() = None;
        self.pair_note.lock().unwrap().clear();
        self.reattach.store(true, Ordering::SeqCst);
    }

    /// The paired way in (spec 120 §2 items 4, 5 and 7; §3 item 2). `Ok(None)`: there is no key and no ticket, or no app
    /// socket to try, so there is nothing to say. `Err`: why a key or a ticket did not open a session; the caller reads on.
    fn attach_paired(&self, app: &Path, keys: &dyn KeyStore) -> Result<Option<(Client, String, Hello)>, String> {
        // No socket file: no daemon, or one from before the app socket. The key is not asked for on its account.
        if !app.exists() {
            return Ok(None);
        }
        let refused = |e: Error| match e {
            Error::Rpc { .. } => "this app's key was refused; `delphi app` in a terminal pairs it again".to_string(),
            Error::Closed => "Delphi closed the connection; it does for a minute after five refusals".to_string(),
            Error::Io(_) => "Delphi did not answer this app".to_string(),
            Error::Protocol(m) => m,
            Error::NotPaired => crate::client::NOT_PAIRED.to_string(),
        };
        let stored = self.key.lock().unwrap().get_or_insert_with(|| keys.load()).clone();
        let ticket = self.ticket.lock().unwrap().take();
        let (key, proved) = match ticket {
            // First run from a terminal: pair, keep the key, and prove it on the same connection.
            Some(ticket) => {
                // A key that may exist but could not be read is not replaced by a new one.
                let stored = stored.map_err(|why| format!("not paired: {why}"))?;
                let seed = match &stored {
                    Some(k) => *k.seed(),
                    None => key::new_seed().map_err(|e| format!("not paired: no key could be made ({e})"))?,
                };
                let (mut c, challenge) = Client::knock(app).map_err(|e| format!("not paired: {}", refused(e)))?;
                let name = c.pair(&ticket, &key::public_hex(&seed), &self.version).map_err(|e| match e {
                    Error::Rpc { .. } => "the pairing was refused; run `delphi app` in a terminal again".to_string(),
                    other => format!("not paired: {}", refused(other)),
                })?;
                let key = AppKey::new(&name, seed).ok_or("not paired: Delphi did not name the key")?;
                if stored.as_ref().is_none_or(|k| k.name != key.name) {
                    // A key that cannot be kept is not used: the daemon's record of it is left for the operator to remove.
                    keys.save(&key).map_err(|why| format!("paired, but the key could not be kept ({why}); {KEY_NOT_KEPT}"))?;
                    *self.key.lock().unwrap() = Some(Ok(Some(key.clone())));
                    // Key rotation (spec 138a §14.2 item 3): the cache kept under the last key goes.
                    self.wipe_cache();
                }
                let grants = c.prove(&key, &challenge, app, &self.version).map_err(refused)?;
                (key, Some((c, grants)))
            }
            None => match stored? {
                Some(key) => (key, None),
                None => return Ok(None),
            },
        };
        let (calls, _) = match proved {
            Some(p) => p,
            None => Client::attach_app(app, &self.version, &key).map_err(|e| {
                let why = refused(e);
                // A key the daemon refused is not offered again while this window is open: every refusal is recorded
                // there, and five in a minute close the socket to everyone.
                if why.starts_with("this app's key was refused") {
                    *self.key.lock().unwrap() = Some(Err(why.clone()));
                    // Unpaired (spec 138a §14.2 item 3): the daemon no longer takes this key, so what was kept under it goes.
                    self.wipe_cache();
                }
                why
            })?,
        };
        calls.set_read_timeout(Some(CALL_TIMEOUT));
        let (mut events, hello) = Client::attach_app(app, &self.version, &key).map_err(refused)?;
        events.call(Method::Subscribe, json!({})).map_err(|e| match e {
            Error::Rpc { .. } => "this app's key may not read; `delphi app grant <name> read` in a terminal gives it back".to_string(),
            other => refused(other),
        })?;
        if !self.keep_calls(calls) {
            return Err(refused(Error::Closed));
        }
        // A session never sends `driver`: the app never drives (spec 138a §13.2 item 1).
        Ok(Some((events, key.name, hello)))
    }

    /// Read notifications until the connection is lost. Events that arrive close together go to the window as one batch.
    fn pump(&self, events: &mut Client, sink: &dyn Sink) -> Error {
        let mut batch: Vec<Value> = Vec::new();
        // The daemon this connection is to: every batch it forwards is tagged with it, so the window can drop one that arrives
        // after it switched away (spec 136 §3.4 item 7).
        let from = self.current().unwrap_or_default();
        loop {
            if self.stop.load(Ordering::SeqCst) || self.switch.load(Ordering::SeqCst) || self.reattach.load(Ordering::SeqCst) || self.calls_lost.load(Ordering::SeqCst) {
                return Error::Closed;
            }
            // With nothing waiting to be sent, wait for the next notification; with a batch open, wait only briefly for more.
            events.set_read_timeout(Some(if batch.is_empty() { Duration::from_millis(500) } else { BATCH_WAIT }));
            let next = match events.next_notification() {
                Ok(n) => n,
                Err(e) => {
                    if !batch.is_empty() {
                        sink.events(&from, std::mem::take(&mut batch));
                    }
                    return e;
                }
            };
            match next {
                None => {
                    if !batch.is_empty() {
                        sink.events(&from, std::mem::take(&mut batch));
                    }
                }
                Some(mut n) => match n["method"].as_str() {
                    Some("event") => {
                        self.saw_turn(&n["params"]);
                        batch.push(n["params"].take());
                        if batch.len() >= BATCH_MAX {
                            sink.events(&from, std::mem::take(&mut batch));
                        }
                    }
                    // Anything that is not an event goes out after the events that came before it, so the window sees the
                    // daemon's order.
                    other => {
                        if !batch.is_empty() {
                            sink.events(&from, std::mem::take(&mut batch));
                        }
                        match other {
                            Some("delta.frame") => sink.frame(&from, n["params"].take()),
                            Some("resync_required") => sink.resync(),
                            _ => {}
                        }
                    }
                },
            }
        }
    }

    /// Whether the Delphi at `socket` is not there any more (spec 151 §14.6 item 6): nothing takes a connection. It says which of the two
    /// it was, and stops looking. One that is there and slow, or that came back, is looked for further. Starts nothing.
    fn is_gone(&self, sink: &dyn Sink, socket: &Path) -> bool {
        let Some(home) = socket.parent().and_then(Path::parent) else { return false };
        let (Some(hash), Some(uid)) = (self.current(), locate::operator_uid(home)) else { return false };
        let gone = match locate::look(home, uid, &hash) {
            None => "stopped",
            Some(f) if f.state == locate::State::Stopped => "crashed",
            Some(_) => return false,
        };
        // Not over a pick made meanwhile.
        let _picks = self.picks.lock().unwrap();
        if self.switch.load(Ordering::SeqCst) {
            return true;
        }
        self.held.store(true, Ordering::SeqCst);
        self.say(sink, Conn { gone: Some(gone), ..Conn::off(if gone == "stopped" { "Delphi was stopped" } else { "Delphi stopped unexpectedly" }) });
        true
    }

    /// Find the daemon, attach, forward, and when the connection is lost say so and try again, waiting a little longer each
    /// time up to five seconds. Returns only after [`Bridge::stop`].
    pub fn run(self: &Arc<Self>, sink: Arc<dyn Sink>) {
        *self.sink.lock().unwrap() = Some(sink.clone());
        let mut wait = Duration::from_millis(500);
        // Since when nothing answers, for [`GONE_AFTER`].
        let mut silent: Option<std::time::Instant> = None;
        while !self.stop.load(Ordering::SeqCst) {
            // A choice made from now on is seen by the pump; one made before this line is in `target`.
            self.attaching.store(self.switches.load(Ordering::SeqCst), Ordering::SeqCst);
            if self.switch.swap(false, Ordering::SeqCst) {
                silent = None;
                wait = Duration::from_millis(500);
            }
            if self.held.load(Ordering::SeqCst) {
                silent = None;
                // That it stopped is said until something is picked.
                if self.conn().gone.is_none() {
                    let why = self.pair_note.lock().unwrap().clone();
                    self.say(sink.as_ref(), Conn { unpaired_because: why, ..Conn::off(NOTHING_OPEN) });
                }
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            let target = self.target.lock().unwrap().clone();
            match target.or_else(|| (self.locate)()) {
                None => self.set_conn(sink.as_ref(), false, "Delphi is not set up on this computer"),
                Some((info, socket)) => {
                    // The app socket is the one `delphi daemon where` named, or the one the app worked out beside the narrator's.
                    let app = crate::locate::app_socket_in(&info);
                    *self.info.lock().unwrap() = info;
                    *self.current.lock().unwrap() = Some(socket.clone());
                    // Only a loss on the connection about to be made counts; no call can be under way, since `calls` is empty here.
                    self.calls_lost.store(false, Ordering::SeqCst);
                    match self.attach(&socket, app.as_deref()) {
                        Ok((mut events, mut conn)) => {
                            silent = None;
                            wait = Duration::from_millis(500);
                            conn.epoch = self.epochs.fetch_add(1, Ordering::SeqCst) + 1;
                            self.say(sink.as_ref(), conn.clone());
                            self.maybe_ask_to_pair(app.as_deref(), &conn, &sink);
                            let lost = self.pump(&mut events, sink.as_ref());
                            if !self.is_left() {
                                *self.calls.lock().unwrap() = Arc::default();
                            }
                            if self.reattach.swap(false, Ordering::SeqCst) {
                                self.set_conn(sink.as_ref(), false, "Approved; connecting again");
                                wait = Duration::from_millis(500);
                                continue;
                            }
                            if self.switch.load(Ordering::SeqCst) {
                                // `point` said so already.
                                continue;
                            }
                            if self.calls_lost.load(Ordering::SeqCst) {
                                self.say_lost(sink.as_ref(), CALLS_LOST);
                            } else {
                                self.say_lost(sink.as_ref(), &lost.to_string());
                            }
                        }
                        Err(e) => self.say_lost(sink.as_ref(), &e.to_string()),
                    }
                    let since = *silent.get_or_insert_with(std::time::Instant::now);
                    if since.elapsed() >= *self.gone_after.lock().unwrap() && self.is_gone(sink.as_ref(), &socket) {
                        continue;
                    }
                }
            }
            let mut slept = Duration::ZERO;
            while slept < wait && !self.stop.load(Ordering::SeqCst) && !self.switch.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(50));
                slept += Duration::from_millis(50);
            }
            wait = (wait * 2).min(Duration::from_secs(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::mpsc;

    /// What the fake daemon saw: every request line, in order.
    type Seen = Arc<Mutex<Vec<Value>>>;

    /// A daemon for tests: answers `auth.issue` and `hello`, `events.subscribe` (then pushes `after_subscribe`), refuses
    /// `kb.get` the way the real one refuses a method, and answers everything else with `{"echo": method}`.
    fn serve(stream: UnixStream, seen: Seen, after_subscribe: Vec<Value>, close_after_push: bool) {
        let mut out = stream.try_clone().unwrap();
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { return };
            let req: Value = serde_json::from_str(&line).unwrap();
            seen.lock().unwrap().push(req.clone());
            let id = req["id"].clone();
            let reply = match req["method"].as_str().unwrap() {
                "auth.issue" => json!({"jsonrpc": "2.0", "id": id, "result": {"token": "t0k", "scope": req["params"]["scope"]}}),
                "hello" => json!({"jsonrpc": "2.0", "id": id, "result": {"protocol_version": 1, "binary_version": "test", "scope": "narrator", "pid": 1}}),
                "kb.get" => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32001, "message": "refused for the test"}}),
                // The call connection closes with no answer; the event connection stays open.
                "approval.list" => return,
                m => json!({"jsonrpc": "2.0", "id": id, "result": {"echo": m}}),
            };
            writeln!(out, "{reply}").unwrap();
            if req["method"] == "events.subscribe" {
                for n in &after_subscribe {
                    writeln!(out, "{n}").unwrap();
                }
                if close_after_push {
                    return;
                }
            }
        }
    }

    fn daemon(path: &Path, seen: Seen, after_subscribe: Vec<Value>, close_after_push: bool) {
        let listener = UnixListener::bind(path).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (seen, push) = (seen.clone(), after_subscribe.clone());
                std::thread::spawn(move || serve(stream, seen, push, close_after_push));
            }
        });
    }

    #[derive(Debug, PartialEq)]
    enum Got {
        Conn(bool, String),
        /// Why the window reads without a key, before the `Conn` that says it. A connection may last a few milliseconds, so a test waits
        /// for this and never looks for it in [`Bridge::conn`].
        Unpaired(String),
        Events(Vec<Value>),
        /// The daemon the next `Events` came from.
        From(String),
        Frame(Value),
        Resync,
    }
    struct Chan(Mutex<mpsc::Sender<Got>>);
    impl Sink for Chan {
        fn conn(&self, c: &Conn) {
            let tx = self.0.lock().unwrap();
            if !c.unpaired_because.is_empty() {
                let _ = tx.send(Got::Unpaired(c.unpaired_because.clone()));
            }
            let _ = tx.send(Got::Conn(c.connected, c.detail.clone()));
        }
        fn events(&self, from: &str, batch: Vec<Value>) {
            let tx = self.0.lock().unwrap();
            let _ = tx.send(Got::From(from.to_string()));
            let _ = tx.send(Got::Events(batch));
        }
        fn frame(&self, _from: &str, frame: Value) {
            let _ = self.0.lock().unwrap().send(Got::Frame(frame));
        }
        fn resync(&self) {
            let _ = self.0.lock().unwrap().send(Got::Resync);
        }
    }

    fn start(socket: PathBuf) -> (Arc<Bridge>, mpsc::Receiver<Got>) {
        let (tx, rx) = mpsc::channel();
        let bridge = Bridge::new("9.9.9", Box::new(move || Some((json!({"roles": {}, "version": "test"}), socket.clone()))));
        let (b, sink): (Arc<Bridge>, Arc<dyn Sink>) = (bridge.clone(), Arc::new(Chan(Mutex::new(tx))));
        std::thread::spawn(move || b.run(sink));
        (bridge, rx)
    }

    fn wait_for(rx: &mpsc::Receiver<Got>, what: impl Fn(&Got) -> bool) -> Got {
        loop {
            let g = rx.recv_timeout(Duration::from_secs(10)).expect("the bridge said nothing in ten seconds");
            if what(&g) {
                return g;
            }
        }
    }

    #[test]
    fn it_attaches_as_narrator_with_protocol_one_and_forwards_what_the_daemon_sends() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("n.sock");
        let seen: Seen = Arc::default();
        let push = vec![
            json!({"jsonrpc": "2.0", "method": "event", "params": {"type": "change.recorded", "seq": 1}}),
            json!({"jsonrpc": "2.0", "method": "event", "params": {"type": "task.output", "seq": 2}}),
            json!({"jsonrpc": "2.0", "method": "delta.frame", "params": {"spans": {}}}),
            json!({"jsonrpc": "2.0", "method": "resync_required", "params": {}}),
        ];
        daemon(&sock, seen.clone(), push, false);
        let (bridge, rx) = start(sock);
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, "Connected to Delphi, read-only".into()));

        // Both events arrive, in order (in one batch or two), then the frame and the resync.
        let mut seqs = Vec::new();
        while seqs.len() < 2 {
            if let Got::Events(b) = wait_for(&rx, |g| matches!(g, Got::Events(_))) {
                seqs.extend(b.iter().map(|e| e["seq"].as_u64().unwrap()));
            }
        }
        assert_eq!(seqs, vec![1, 2]);
        wait_for(&rx, |g| matches!(g, Got::Frame(_)));
        wait_for(&rx, |g| *g == Got::Resync);

        // Every connection asked for the narrator scope and said hello with protocol 1 and the issued token; nothing else was asked for.
        let seen = seen.lock().unwrap().clone();
        let issues: Vec<&Value> = seen.iter().filter(|r| r["method"] == "auth.issue").collect();
        assert_eq!(issues.len(), 2, "one connection for calls, one for events");
        assert!(issues.iter().all(|r| r["params"] == json!({"scope": "narrator"})));
        let hellos: Vec<&Value> = seen.iter().filter(|r| r["method"] == "hello").collect();
        assert!(hellos.iter().all(|r| r["params"]["protocol_version"] == 1 && r["params"]["token"] == "t0k" && r["params"]["binary_version"] == "delphi-app 9.9.9"));

        // A read is answered; a refusal reaches the caller as an error, and the connection is kept.
        assert_eq!(bridge.call(Method::ObserveState, json!({})).unwrap(), json!({"echo": "observe.state"}));
        let refused = bridge.call(Method::KbGet, json!({"target": "/v1/doc"})).unwrap_err();
        assert!(refused.contains("-32001") && refused.contains("refused for the test"), "{refused}");
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));
        bridge.stop();
    }

    /// Spec 136 §3.4 item 7, AC-17 (b): every batch of events goes to the window tagged with the hash of the daemon it came from.
    #[test]
    fn specs_136_ac_17b_each_batch_is_tagged_with_the_daemon_it_came_from() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("a1b2c3d4e5f6.narrator.sock");
        daemon(&sock, Arc::default(), vec![json!({"jsonrpc": "2.0", "method": "event", "params": {"seq": 1}})], false);
        let (bridge, rx) = start(sock);
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::From(_))), Got::From("a1b2c3d4e5f6".into()));
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Events(_))), Got::Events(vec![json!({"seq": 1})]));
        bridge.stop();
    }

    /// Spec 138a §6, spike X1: a burst of 1,000 events reaches the window's sink whole, once each, in the daemon's order, in
    /// batches of at most `BATCH_MAX`, with no resync; a `resync_required` sent after it arrives after the last of them.
    /// (`examples/x1_channel.rs` measures the same path through a real window.)
    #[test]
    fn spec_138a_x1_a_burst_of_1000_events_arrives_whole_in_order_and_without_a_resync() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("a1b2c3d4e5f6.narrator.sock");
        let mut push: Vec<Value> = (1..=1000u64).map(|seq| json!({"jsonrpc": "2.0", "method": "event", "params": {"type": "approval.requested", "seq": seq}})).collect();
        push.push(json!({"jsonrpc": "2.0", "method": "resync_required", "params": {}}));
        daemon(&sock, Arc::default(), push, false);
        let (bridge, rx) = start(sock);
        let mut seqs = Vec::new();
        let mut biggest = 0;
        while let Got::Events(b) = wait_for(&rx, |g| matches!(g, Got::Events(_) | Got::Resync)) {
            biggest = biggest.max(b.len());
            seqs.extend(b.iter().map(|e| e["seq"].as_u64().unwrap()));
        }
        assert_eq!(seqs, (1..=1000).collect::<Vec<u64>>(), "every event once, in order, before the resync");
        assert!(biggest <= BATCH_MAX, "a batch of {biggest}");
        bridge.stop();
    }

    #[test]
    fn with_no_daemon_it_says_so_and_attaches_when_one_appears_and_again_after_it_goes() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("n.sock");
        let (bridge, rx) = start(sock.clone());
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(false, _))), Got::Conn(false, RECONNECTING.into()));
        assert!(bridge.call(Method::ObserveState, json!({})).unwrap_err().contains("not connected"));

        // A daemon that closes the event connection after one event: the bridge reports the loss, then attaches again.
        let seen: Seen = Arc::default();
        daemon(&sock, seen.clone(), vec![json!({"jsonrpc": "2.0", "method": "event", "params": {"seq": 7}})], true);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Events(_))), Got::Events(vec![json!({"seq": 7})]));
        let lost = wait_for(&rx, |g| matches!(g, Got::Conn(false, _)));
        assert!(matches!(&lost, Got::Conn(false, d) if d == RECONNECTING), "{lost:?}");
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        bridge.stop();
    }

    #[test]
    fn a_lost_call_connection_is_said_and_attached_again_while_the_event_connection_is_healthy() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("n.sock");
        let seen: Seen = Arc::default();
        daemon(&sock, seen.clone(), vec![], false);
        let (bridge, rx) = start(sock);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        // A refusal is an answer: the connection stays.
        assert!(bridge.call(Method::KbGet, json!({})).is_err());
        assert!(bridge.call(Method::ObserveState, json!({})).is_ok());
        assert!(bridge.call(Method::ApprovalList, json!({})).is_err());
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(false, _))), Got::Conn(false, RECONNECTING.into()));
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert!(bridge.call(Method::ObserveState, json!({})).is_ok(), "calls work again without a restart");
        let asked = seen.lock().unwrap().iter().filter(|r| r["method"] == "approval.list").count();
        assert_eq!(asked, 1, "the lost call is not sent again");
        bridge.stop();
    }

    #[test]
    fn a_token_for_another_scope_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("n.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut out = stream.try_clone().unwrap();
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    let req: Value = serde_json::from_str(&line).unwrap();
                    writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": req["id"], "result": {"token": "t", "scope": "console"}})).unwrap();
                }
            }
        });
        let err = Client::attach(&sock, "1").err().expect("a console token must not be accepted");
        assert!(err.to_string().contains("another scope"), "{err}");
    }

    #[test]
    fn only_the_listed_knowledge_base_reads_pass() {
        for ok in ["/v1/search?q=narrator+socket&limit=20&facets=1", "/v1/documents?limit=50", "/v1/doc?path=SPEC.md", "/v1/image?path=a.md&src=img/x.png", "/v1/kinds", "/v1/collections", "/v1/eval/history"] {
            assert!(kb_target_ok(ok), "{ok}");
        }
        for bad in ["/v1/images?path=x.png", "/v1/health", "/v1/eval", "/v1/eval/runs", "/v2/search?q=x", "/v1/searching", "/v1/doc/../x", "v1/doc?path=x", "/v1/doc?path=x\n/v1/health", "/v1/doc?path=x#frag", ""] {
            assert!(!kb_target_ok(bad), "{bad}");
        }
        assert!(!kb_target_ok(&format!("/v1/search?q={}", "x".repeat(2100))));
    }

    #[test]
    fn a_pictures_size_is_clamped_by_the_bridge_and_a_library_picture_is_one_plain_form() {
        let t = |s: &str| kb_target(s);
        // Not a picture: sent as written; not a listed read: refused as before.
        assert_eq!(t("/v1/doc?path=a.md&max=99999").as_deref(), Some("/v1/doc?path=a.md&max=99999"));
        assert_eq!(t("/v1/health?max=1"), None);
        assert_eq!(t("/v1/image?path=a.md&src=x.png").as_deref(), Some("/v1/image?path=a.md&src=x.png"), "no `max`: the daemon's default");
        assert_eq!(t("/v1/image?path=a.md&src=x.png&max=1200").as_deref(), Some("/v1/image?path=a.md&src=x.png&max=1200"));
        assert_eq!(t("/v1/image?max=99999&path=a.md&src=x.png").as_deref(), Some("/v1/image?path=a.md&src=x.png&max=1600"), "past the ceiling is the ceiling");
        assert_eq!(t("/v1/image?path=a.md&src=x.png&max=0").as_deref(), Some("/v1/image?path=a.md&src=x.png&max=1"));
        // Read as the daemon reads it: a percent-encoded name or value, and the last of several, are found and clamped.
        assert_eq!(t("/v1/image?path=a.md&src=x.png&m%61x=%39%39%39%39%39").as_deref(), Some("/v1/image?path=a.md&src=x.png&max=1600"));
        assert_eq!(t("/v1/image?path=a.md&max=10&src=x.png&max=7000").as_deref(), Some("/v1/image?path=a.md&src=x.png&max=1600"));
        assert_eq!(t("/v1/image?path=a.md&src=x.png&max=18446744073709551616").as_deref(), Some("/v1/image?path=a.md&src=x.png"), "too big to be a number: the default");
        for not_a_number in ["-5", "1e9", "+5", "12px", ""] {
            assert_eq!(t(&format!("/v1/image?path=a.md&src=x.png&max={not_a_number}")).as_deref(), Some("/v1/image?path=a.md&src=x.png"), "{not_a_number}");
        }
        // A library picture (spec 118 §4 item 4): the one form, rebuilt from its parts, with `max` clamped; the daemon serves it
        // only with its licence record.
        assert_eq!(t("/v1/image?src=lib:src1/a.png").as_deref(), Some("/v1/image?src=lib:src1/a.png"));
        assert_eq!(t("/v1/image?src=lib%3Asrc1/a.png&max=400").as_deref(), Some("/v1/image?src=lib:src1/a.png&max=400"));
        assert_eq!(t("/v1/image?max=99999&src=lib:s-1_x.y/0f.JPG").as_deref(), Some("/v1/image?src=lib:s-1_x.y/0f.JPG&max=1600"));
        assert_eq!(t("/v1/image?src=lib:src1/a.webp").as_deref(), Some("/v1/image?src=lib:src1/a.webp"), "a WebP is kept as it is (spec 118 §4 item 1)");
        // Anything else that names the library is refused: a second `src`, a `path`, another name, a path in the name, a file
        // that is not a picture, a part that is not plain.
        for lib in [
            "/v1/image?path=a.md&src=x.png&src=lib:s/a.png",
            "/v1/image?src=lib:s/a.png&src=lib:s/b.png",
            "/v1/image?src=lib:s/a.png&path=a.md",
            "/v1/image?src=lib:s/a.png&trusted_only=0",
            "/v1/image?src=lib:s/../meta.json",
            "/v1/image?src=lib:s/sub/a.png",
            "/v1/image?src=lib:../s/a.png",
            "/v1/image?src=lib:s/meta.json",
            "/v1/image?src=lib:s/source.md",
            "/v1/image?src=lib:s/a%20b.png",
            "/v1/image?src=lib:s",
            "/v1/image?src=lib:/a.png",
            "/v1/image?src=lib:s/.png%00.png",
            "/v1/image?src=lib:s/a.svg",
        ] {
            assert_eq!(t(lib), None, "{lib}");
        }
    }

    /// Spec 138b P8, red-team t_0015 P1-2: the daemon's hello names `app.settings_get`; the window is told it as `settings.get`, the
    /// word `settingsCannot` (`app/src/settings.ts`) looks for, so a current daemon is never said to need an update. The hello's list
    /// is built here from the daemon's own `OWED_READS` line, as `app_methods` sends it for a key holding `read`.
    #[test]
    fn spec_138b_p8_the_hello_s_app_settings_get_reaches_the_window_as_the_word_settings_checks() {
        let grants = include_str!("../../../crates/delphi-core/src/app_keys.rs");
        let owed = grants.lines().find(|l| l.contains("pub const OWED_READS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.to_string()).expect("the owed list is where it was");
        let hello: Vec<String> = owed.split('"').skip(1).step_by(2).map(String::from).collect();
        assert!(hello.contains(&"app.settings_get".to_string()), "{hello:?}");
        let words = window_names(Some(hello)).unwrap();
        assert!(words.contains(&"settings.get".to_string()), "{words:?}");
        let view = include_str!("../../src/settings.ts");
        assert!(view.contains("daemonLacks(conn, 'settings.get', 'read')"), "the view checks the word the bridge sends");
    }

    #[test]
    fn every_method_the_app_can_send_is_on_the_daemons_narrator_allowlist() {
        // The daemon's own list, read from its source, so a method removed there fails here.
        let server = include_str!("../../../crates/delphi-core/src/server.rs");
        let line = server.lines().find(|l| l.contains("pub const NARRATOR_METHODS")).expect("the allowlist is where it was");
        let narrator = |m: Method| line.contains(&format!("\"{}\"", m.name()));
        // Every method is exactly one of three: a narrator method; one of the encyclopedia's reads (spec 117 §3), which the
        // client sends only on a connection that proved a paired key (spec 120); or one of the four requests (spec 120 §4.2).
        for m in Method::ALL {
            assert_eq!([narrator(m), m.paired_only(), m.asks()].iter().filter(|x| **x).count(), 1, "{} must be a narrator method, a paired-only read or a request, and only one of them", m.name());
        }
        for m in Method::NARRATOR {
            assert!(narrator(m) && !m.paired_only() && !m.asks(), "{} is not a narrator method", m.name());
        }
        let names: std::collections::BTreeSet<&str> = Method::ALL.iter().map(|m| m.name()).collect();
        assert_eq!(names.len(), Method::ALL.len());
        // No read the app can name starts work, answers an approval or changes a setting. Spec 138b P1's three are reads by name
        // (the owed list, the notebook, the history), checked against their grants below.
        let reads: Vec<Method> = Method::ALL.iter().copied().filter(|m| !m.asks()).collect();
        let named = |m: &Method| Method::OWED.contains(m) || Method::PRIVATE.contains(m);
        for m in reads.iter().filter(|m| !named(m)) {
            let n = m.name();
            assert!(!["task.", "approval.resolve", "permissions.set", "settings.", "decision.", "ratify.", "budget.set", "shell.", "app.", "auth.", "pages.promote", "pages.dispute", "pages.save", "pages.refresh", "pages.open", "pages.search", "research."].iter().any(|p| n.starts_with(p)), "{n}");
        }
        // Spec 120 K3: pairing and the signed handshake are how a connection begins, and the list of what the app can call
        // did not grow by them. It is the nine reads of spec 111 §2.2, the encyclopedia's eleven (spec 117 E5), each a row
        // of the daemon's `read` grant; and, since spec 120 K5, the four requests of the daemon's `request` grant, which
        // are the only methods here that are not reads.
        // Spec 143 §2.8 item 2 adds the four methods of the daemon's `jobs` grant, sent as requests are.
        // Spec 138a §2.3 (C1) adds the two methods of the daemon's `control` grant, sent as requests are, and §2.5 (D1) its other two.
        // Spec 138b K1 adds `sources.cards`, a paired-only read of the daemon's `read` grant, listed in its `SOURCE_READS`; K1b adds
        // `sources.claims`, the same kind of read (its grant row is #1063), and K3 `sources.blocked`, another (granted in #1042).
        // Spec 138b P2 adds a private read (a decision's body), two answers, two controls (the Councils) and the `review` grant's one.
        // Spec 138b P4a adds a private read (the export) and a control (the pin); P3 two lists (`read`), two private reads (a handoff's
        // body, the context) and three controls, each seated. P7 adds `org.view`, a paired-only read of `read` (`ORG_READS`). P6 adds two
        // controls: resuming after a restart (seated) and leaving it paused. P4b adds one control, the save to the knowledge base. P8
        // (§18.2) adds `app.settings_get`, a paired-only read of `read` (`OWED_READS`): what `/settings` shows, proposals as a count.
        // Spec 138a §13.2 item 1 (D3) removes a control: `app.seat_release`. Spec 138b §19.5 (V1) adds an answer: `app.decision_snooze`.
        // Spec 138b §19.9 (R2) adds the `ratify` grant's two methods, sent as requests are (`ratify::tests` holds them to the daemon's list).
        // Spec 138b §2.3 C2 adds four of the `review` grant's (`/retro`'s answers, unteach, the typed lesson) and a private read (the rules).
        // C3 adds four more (a provisional decision's review, held research's ratify, discard and pass) and a private read (held research).
        assert_eq!((Method::NARRATOR.len(), Method::PAIRED_ONLY.len(), Method::SOURCE_READS.len(), Method::REQUESTS.len(), Method::JOBS.len(), Method::CONTROLS.len(), Method::ANSWERS.len(), Method::REVIEWS.len(), Method::RATIFY.len(), Method::ALL.len()), (9, 11, 3, 5, 4, 14, 4, 9, 2, 81));
        // Spec 138b §21.2 item 2 (A10-S2) adds a control, `app.project_open`; no act of the window sends it before spec 151 S13.
        // P9 (§18.2) adds `app.research_running` (`OWED_READS`, no topic) and `app.research_cancel`, a request.
        // Spec 138b §19.6 (V3) adds `app.councils_list` and `app.council_estimate`, both paired-only reads of `read` (`OWED_READS`).
        // V5 (§19.7) adds `app.history_timeline` (`OWED_READS`, fixed titles, no body).
        assert_eq!((reads.len(), Method::OWED.len(), Method::PRIVATE.len(), Method::ORG.len()), (42, 10, 8, 1));
        let grants = include_str!("../../../crates/delphi-core/src/app_keys.rs");
        let read = grants.split("name: \"read\"").nth(1).and_then(|s| s.split("Grant {").next()).expect("the grant table is where it was");
        // Spec 138b §3: the private reads are exactly the daemon's `PRIVATE_METHODS`, that list is the `private` grant's row, and none is
        // under `read`; the owed list is `read`'s.
        let private = grants.lines().find(|l| l.contains("pub const PRIVATE_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the private list is where it was");
        assert_eq!(private, format!("[{}]", Method::PRIVATE.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"private\", methods: &PRIVATE_METHODS }"), "the `private` grant is that list");
        for m in Method::PRIVATE {
            assert!(m.paired_only() && !m.asks() && !read.contains(&format!("\"{}\"", m.name())), "{} is a private read, not `read`'s", m.name());
        }
        for m in reads.iter().filter(|m| !Method::PRIVATE.contains(m)) {
            assert!(read.contains(&format!("\"{}\"", m.name())), "{} is not under the daemon's `read` grant", m.name());
        }
        // The requests are exactly the daemon's `REQUEST_METHODS`, in its order, and that list is the `request` grant's row.
        let asked = grants.lines().find(|l| l.contains("pub const REQUEST_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the request list is where it was");
        assert_eq!(asked, format!("[{}]", Method::REQUESTS.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"request\", methods: &REQUEST_METHODS }"), "the `request` grant is that list");
        // The update is the one method of the daemon's `update` grant (spec 120 §13.2), listed there and under no other grant.
        let updated = grants.lines().find(|l| l.contains("pub const UPDATE_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the update list is where it was");
        assert_eq!(updated, format!("[{}]", Method::UPDATES.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"update\", methods: &UPDATE_METHODS }"), "the `update` grant is that list");
        assert!(!read.contains("app.update_apply") && Method::UpdateApply.asks() && !Method::REQUESTS.contains(&Method::UpdateApply));
        assert_eq!((Method::UpdateApply.grant(), Method::PageRebuild.grant()), ("update", "request"));
        for m in Method::REQUESTS {
            assert!(!read.contains(&format!("\"{}\"", m.name())), "{} must not be a read", m.name());
        }
        // The jobs are exactly the daemon's `JOB_METHODS`, in its order, and that list is the `jobs` grant's row; none is a read.
        let jobs = grants.lines().find(|l| l.contains("pub const JOB_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the jobs list is where it was");
        assert_eq!(jobs, format!("[{}]", Method::JOBS.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"jobs\", methods: &JOB_METHODS }"), "the `jobs` grant is that list");
        for m in Method::JOBS {
            assert!(m.asks() && m.grant() == "jobs" && !read.contains(&format!("\"{}\"", m.name())), "{} must be a job, not a read", m.name());
        }
        // Spec 138a §2.3: the controls are exactly the daemon's `CONTROL_METHODS`, in its order, and that list is the `control` grant's row.
        let controls = grants.lines().find(|l| l.contains("pub const CONTROL_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the control list is where it was");
        assert_eq!(controls, format!("[{}]", Method::CONTROLS.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"control\", methods: &CONTROL_METHODS }"), "the `control` grant is that list");
        for m in Method::CONTROLS {
            assert!(m.asks() && m.grant() == "control" && !read.contains(&format!("\"{}\"", m.name())), "{} must be a control, not a read", m.name());
        }
        // Spec 138a §2.2 (A2): the answer is exactly the daemon's `ANSWER_METHODS`, and that list is the `answer` grant's row.
        let answers = grants.lines().find(|l| l.contains("pub const ANSWER_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the answer list is where it was");
        assert_eq!(answers, format!("[{}]", Method::ANSWERS.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"answer\", methods: &ANSWER_METHODS }"), "the `answer` grant is that list");
        assert!(Method::ApprovalResolve.asks() && Method::ApprovalResolve.grant() == "answer" && !read.contains("\"app.approval_resolve\""));
        // Spec 138b P2: the `review` grant's methods are exactly the daemon's `REVIEW_METHODS`, sent as requests are. Spec 138a §13.2:
        // no method this app sends is on the daemon's seat list.
        let reviews = grants.lines().find(|l| l.contains("pub const REVIEW_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the review list is where it was");
        assert_eq!(reviews, format!("[{}]", Method::REVIEWS.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"review\", methods: &REVIEW_METHODS }"), "the `review` grant is that list");
        assert!(Method::REVIEWS.iter().all(|m| m.asks() && m.grant() == "review"));
        let seat = include_str!("../../../crates/delphi-core/src/seat.rs");
        let seat_only = seat.split("pub const SEAT_ONLY").nth(1).and_then(|s| s.split("];").next()).expect("the seat list is where it was");
        for m in Method::ALL {
            assert!(!seat_only.contains(&format!("\"{}\"", m.name())), "{} needs no seat", m.name());
        }
        // The paired-only reads are exactly the daemon's `ENCYCLOPEDIA_READS`, in its order: one added there, or one here
        // that the daemon does not list, fails.
        let listed = grants.lines().find(|l| l.contains("pub const ENCYCLOPEDIA_READS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the encyclopedia's list is where it was");
        let ours = format!("[{}]", Method::PAIRED_ONLY.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", "));
        assert_eq!(listed, ours);
        let sources = grants.lines().find(|l| l.contains("pub const SOURCE_READS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().to_string()).expect("the source reads are where they were");
        for m in Method::SOURCE_READS {
            assert!(sources.contains(&format!("\"{}\"", m.name())) && m.paired_only() && !m.asks(), "{} is not one of the daemon's source reads", m.name());
        }
    }

    /// Spec 117 §3 with spec 120: an encyclopedia read is sent on a connection that proved a paired key and on no other.
    /// On the narrator socket the bridge answers for itself, and the daemon is not asked.
    #[test]
    fn an_encyclopedia_read_is_sent_only_on_a_paired_connection() {
        let t = tempfile::tempdir().unwrap();
        // No key: the narrator socket. Every paired-only read is refused by the client, and none reaches the daemon.
        let sock = t.path().join("n.sock");
        let seen: Seen = Arc::default();
        daemon(&sock, seen.clone(), vec![], false);
        let (bridge, rx) = start(sock);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        for m in Method::PAIRED_ONLY {
            let said = bridge.call(m, json!({})).unwrap_err();
            assert_eq!(said, crate::client::NOT_PAIRED, "{}", m.name());
        }
        // The connection is kept, and a narrator read still goes through.
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));
        let sent = methods(&seen);
        assert!(Method::PAIRED_ONLY.iter().all(|m| !sent.iter().any(|s| s == m.name())), "{sent:?}");
        bridge.stop();

        // A paired key: the same reads go over the app socket, and the narrator socket hears nothing.
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n2.sock"), t.path().join("a.sock"));
        let seed = [5u8; 32];
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, seed).unwrap()).unwrap();
        let narrator_seen: Seen = Arc::default();
        daemon(&nsock, narrator_seen.clone(), vec![], false);
        let app = app_socket(&asock, None, vec![(PAIRED_NAME.to_string(), key::public_hex(&seed))]);
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, None);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        for m in Method::PAIRED_ONLY {
            assert_eq!(bridge.call(m, json!({})).unwrap(), json!({"echo": m.name()}));
        }
        assert!(methods(&narrator_seen).is_empty());
        assert_eq!(methods(&app.seen)[3..], Method::PAIRED_ONLY.map(|m| m.name().to_string()));
        bridge.stop();
    }

    /// Spec 138b K1b (spec 098 §20.11 F1): a source card's claims are read over a paired connection with `{host}` and, for a later page,
    /// `{cursor}`, and nothing else; a host or a cursor not of the daemon's shape is refused by the bridge and the daemon is not asked;
    /// on the narrator socket the read is never sent.
    #[test]
    fn spec_138b_k1b_a_source_cards_claims_are_read_with_its_host_and_a_cursor_only() {
        assert_eq!(claims_params("farm.example", None).unwrap(), json!({"host": "farm.example"}));
        assert_eq!(claims_params("xn--mnchen-3ya.example", Some("")).unwrap(), json!({"host": "xn--mnchen-3ya.example"}));
        assert_eq!(claims_params("farm.example", Some("c50")).unwrap(), json!({"host": "farm.example", "cursor": "c50"}));
        let long = "a".repeat(254);
        for bad in ["", "Farm.example", "farm.example/x", "farm example", "-farm.example", ".farm.example", "farm.example\u{202e}", "g\u{456}thub.com", "farm.example:443", "javascript:alert(1)", long.as_str()] {
            assert!(claims_params(bad, None).is_err(), "{bad:?}");
        }
        for bad in ["50", "c", "c-1", "c5x", "c1 ", "c12345678901", "C50"] {
            assert!(claims_params("farm.example", Some(bad)).is_err(), "{bad:?}");
        }

        let t = tempfile::tempdir().unwrap();
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n.sock"), t.path().join("a.sock"));
        let seed = [7u8; 32];
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, seed).unwrap()).unwrap();
        daemon(&nsock, Arc::default(), vec![], false);
        let app = app_socket(&asock, None, vec![(PAIRED_NAME.to_string(), key::public_hex(&seed))]);
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, None);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert!(Method::SourcesClaims.paired_only() && !Method::SourcesClaims.asks());
        assert_eq!(bridge.call(Method::SourcesClaims, claims_params("farm.example", Some("c50")).unwrap()).unwrap(), json!({"echo": "sources.claims"}));
        let sent: Vec<Value> = app.seen.lock().unwrap().iter().filter(|r| r["method"] == "sources.claims").map(|r| r["params"].clone()).collect();
        assert_eq!(sent, vec![json!({"host": "farm.example", "cursor": "c50"})]);
        bridge.stop();

        // No key: the read never reaches the narrator socket.
        let sock = t.path().join("n2.sock");
        let seen: Seen = Arc::default();
        daemon(&sock, seen.clone(), vec![], false);
        let (bridge, rx) = start(sock);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert_eq!(bridge.call(Method::SourcesClaims, json!({"host": "farm.example"})).unwrap_err(), crate::client::NOT_PAIRED);
        assert!(!methods(&seen).iter().any(|m| m == "sources.claims"));
        bridge.stop();
    }

    /// Spec 138b P1 (AC-6, the bridge's half): the owed list goes over a paired connection as `read`'s other reads do; a private read
    /// on a key without `private` is answered by the bridge with what the grant is and how to give it, and the daemon is not asked; on
    /// the narrator socket neither is sent.
    #[test]
    fn spec_138b_ac_6_a_private_read_needs_private_and_the_daemon_is_not_asked_without_it() {
        let t = tempfile::tempdir().unwrap();
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n.sock"), t.path().join("a.sock"));
        let seed = [6u8; 32];
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, seed).unwrap()).unwrap();
        daemon(&nsock, Arc::default(), vec![], false);
        let app = app_socket(&asock, None, vec![(PAIRED_NAME.to_string(), key::public_hex(&seed))]);
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, None);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert_eq!(bridge.call(Method::OwedList, json!({})).unwrap(), json!({"echo": "app.owed_list"}));
        for m in Method::PRIVATE {
            // `app.decision_get` (138b P2) is read by its own call, with the decision's id; the refusal is the same.
            // P3's are read through `work_read`, by a fixed word.
            let said = match m {
                Method::DecisionGet => bridge.decision_read("raised:rd_001", Some("m-1")),
                Method::HandoffGet => bridge.work_read("handoff", &json!({"id": "ho_host_abcdef0123456789"})),
                Method::SessionContext => bridge.work_read("context", &json!({"full": true})),
                // C2's rules and lessons are read through `work_read` by the word `rules`.
                Method::RulesList => bridge.work_read("rules", &json!({})),
                Method::PendingList => bridge.work_read("held", &json!({})),
                // `app.export` (138b P4a) is read by its own call, with its scope; the refusal is the same.
                Method::Export => bridge.export_read("mission", Some("m-1"), None),
                _ => bridge.private_read(m, Some("m-1")),
            }
            .unwrap_err();
            assert!(said.starts_with(NO_PRIVATE) && said.ends_with(&format!("`delphi app grant '{PAIRED_NAME}' private` in a terminal gives it")), "{said}");
        }
        assert!(bridge.private_read(Method::OwedList, None).is_err() && bridge.private_read(Method::ApprovalList, None).is_err(), "only the private reads go this way");
        assert!(bridge.private_read(Method::DecisionGet, None).is_err(), "a decision is read with its id");
        for bad in ["ap_0001", "raised:../x", "digest:a b", "raised:", "digest:$(id)"] {
            assert_eq!(bridge.decision_read(bad, None).unwrap_err(), "that is not a decision id this app sends", "{bad}");
        }
        // The mission the window names (`app.notes_get {mission_id}`): an id of the daemon's form, or none; nothing else is sent.
        assert_eq!(mission_param(Some("m-2026-12-06")).unwrap(), json!({"mission_id": "m-2026-12-06"}));
        assert_eq!((mission_param(None).unwrap(), mission_param(Some("")).unwrap()), (json!({}), json!({})));
        for bad in ["../x", "M1", "-m", "m 1", "m\u{202e}", "m".repeat(65).as_str()] {
            assert!(mission_param(Some(bad)).is_err(), "{bad}");
        }
        // A key name not of the daemon's form never reaches the command (red-team read of #1049).
        for bad in ["app-0a1b2c; rm -rf ~", "$(id)", "app-0A1B2C", "app-0a1b2", "x'y"] {
            let w = grant_private_words(bad);
            assert!(!w.contains(bad) && w.contains("<name>"), "{w}");
        }
        let sent = methods(&app.seen);
        assert!(sent.iter().any(|m| m == "app.owed_list") && !sent.iter().any(|m| m == "history.view" || m == "app.notes_get" || m == "app.decision_get" || m == "app.handoff_get" || m == "app.session_context"), "{sent:?}");
        // The two lists of P3 are `read`'s, sent on the paired key; a handoff id not of the daemon's form is never sent.
        assert_eq!(bridge.work_read("handoffs", &json!({})).unwrap(), json!({"echo": "app.handoff_list"}));
        assert_eq!(bridge.work_read("missions", &json!({})).unwrap(), json!({"echo": "app.missions_list"}));
        // Spec 138b §18.2 P8: the settings read is `read`'s, sent on the paired key with no parameter.
        assert_eq!(bridge.work_read("settings", &json!({"key": "role_tier.builder"})).unwrap(), json!({"echo": "app.settings_get"}));
        assert!(bridge.work_read("handoff", &json!({"id": "latest"})).is_err() && bridge.private_read(Method::HandoffGet, None).is_err());
        bridge.stop();

        // No key: neither the owed list nor a private read reaches the narrator socket.
        let sock = t.path().join("n2.sock");
        let seen: Seen = Arc::default();
        daemon(&sock, seen.clone(), vec![], false);
        let (bridge, rx) = start(sock);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert_eq!(bridge.call(Method::OwedList, json!({})).unwrap_err(), crate::client::NOT_PAIRED);
        assert_eq!(bridge.work_read("settings", &json!({})).unwrap_err(), crate::client::NOT_PAIRED);
        assert_eq!(bridge.private_read(Method::NotesGet, None).unwrap_err(), NOT_PAIRED_TO_ASK);
        assert!(!methods(&seen).iter().any(|m| m == "app.owed_list" || m == "app.notes_get" || m == "history.view" || m == "app.settings_get"));
        bridge.stop();
    }

    // ── Spec 120 K3: the app socket. ──────────────────────────────────────────────────────────────────────────────────

    const INSTANCE: &str = "5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e";
    const PAIRED_NAME: &str = "app-0a1b2c";

    /// The daemon's app socket for tests, as `delphi-core` serves it (spec 120 §3): a challenge first; `app.pair` with the
    /// one ticket it was given records the public key; `app.hello` opens a session only with a signature by a recorded key
    /// over this connection's nonce, this instance and this socket's path. Anything else ends the connection.
    struct AppSocket {
        seen: Seen,
        keys: Recorded,
    }

    /// (name, public key as hex) of the keys the test daemon has recorded.
    type Recorded = Arc<Mutex<Vec<(String, String)>>>;

    fn signed_by(public_hex: &str, message: &str, signature_hex: &str) -> bool {
        use ed25519_dalek::{Signature, Verifier, VerifyingKey};
        let bytes = |s: &str| -> Option<Vec<u8>> { (0..s.len() / 2).map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()).collect() };
        let (Some(public), Some(sig)) = (bytes(public_hex).and_then(|b| <[u8; 32]>::try_from(b).ok()), bytes(signature_hex).and_then(|b| Signature::from_slice(&b).ok())) else { return false };
        VerifyingKey::from_bytes(&public).is_ok_and(|k| k.verify(message.as_bytes(), &sig).is_ok())
    }

    fn app_socket(path: &Path, ticket: Option<&str>, keys: Vec<(String, String)>) -> AppSocket {
        app_socket_with(path, ticket, keys, None)
    }

    /// [`app_socket`], and when `by_code` is `Some(code)` it also answers `app.pair_request` as the daemon does: it hands out that
    /// code, and a little later records the key and says the request was approved (an operator typed the code).
    fn app_socket_with(path: &Path, ticket: Option<&str>, keys: Vec<(String, String)>, by_code: Option<&'static str>) -> AppSocket {
        let listener = UnixListener::bind(path).unwrap();
        let (seen, keys): (Seen, Recorded) = (Arc::default(), Arc::new(Mutex::new(keys)));
        let ticket = Arc::new(Mutex::new(ticket.map(String::from)));
        let socket = path.to_str().unwrap().to_string();
        let out = AppSocket { seen: seen.clone(), keys: keys.clone() };
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().flatten().enumerate() {
                let (seen, keys, ticket, socket) = (seen.clone(), keys.clone(), ticket.clone(), socket.clone());
                std::thread::spawn(move || {
                    let mut out = stream.try_clone().unwrap();
                    let nonce = format!("{:064x}", n + 1);
                    writeln!(out, "{}", json!({"jsonrpc": "2.0", "method": "app.challenge", "params": {"nonce": nonce, "instance": INSTANCE, "protocol_version": 1}})).unwrap();
                    let mut proved = false;
                    for line in BufReader::new(stream).lines().map_while(Result::ok) {
                        let req: Value = serde_json::from_str(&line).unwrap();
                        seen.lock().unwrap().push(req.clone());
                        let (id, p) = (req["id"].clone(), &req["params"]);
                        let refuse = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32001, "message": "the app key was refused"}});
                        let reply = match req["method"].as_str().unwrap() {
                            "app.pair" if !proved => {
                                let good = ticket.lock().unwrap().take_if(|t| p["ticket"] == t.as_str()).is_some();
                                if !good {
                                    let _ = writeln!(out, "{refuse}");
                                    return;
                                }
                                keys.lock().unwrap().push((PAIRED_NAME.to_string(), p["public_key"].as_str().unwrap().to_string()));
                                json!({"jsonrpc": "2.0", "id": id, "result": {"name": PAIRED_NAME, "grants": ["read", "request"]}})
                            }
                            "app.pair_request" if !proved && by_code.is_some() => {
                                let result = json!({"jsonrpc": "2.0", "id": id, "result": {"code": by_code.unwrap(), "name": PAIRED_NAME, "expires_in": 120}});
                                writeln!(out, "{result}").unwrap();
                                std::thread::sleep(Duration::from_millis(400));
                                keys.lock().unwrap().push((PAIRED_NAME.to_string(), p["public_key"].as_str().unwrap().to_string()));
                                json!({"jsonrpc": "2.0", "method": "app.pair_result", "params": {"outcome": "approved", "name": PAIRED_NAME, "grants": ["read"]}})
                            }
                            "app.hello" if !proved => {
                                let name = p["name"].as_str().unwrap_or("");
                                let public = keys.lock().unwrap().iter().find(|(n, _)| n == name).map(|(_, k)| k.clone());
                                let message = format!("delphi-app/1\n{nonce}\n{INSTANCE}\n1\n{socket}");
                                if !public.is_some_and(|k| signed_by(&k, &message, p["signature"].as_str().unwrap_or(""))) {
                                    let _ = writeln!(out, "{refuse}");
                                    return;
                                }
                                proved = true;
                                json!({"jsonrpc": "2.0", "id": id, "result": {"protocol_version": 1, "binary_version": "test", "scope": "app", "pid": 1, "name": name, "grants": ["read", "request"], "methods": ["app.research_ask", "app.<b>x</b>", "kb.search"]}})
                            }
                            // No session, no answer: a token is no use here.
                            _ if !proved => return,
                            m => json!({"jsonrpc": "2.0", "id": id, "result": {"echo": m}}),
                        };
                        writeln!(out, "{reply}").unwrap();
                    }
                });
            }
        });
        out
    }

    fn methods(seen: &Seen) -> Vec<String> {
        seen.lock().unwrap().iter().map(|r| r["method"].as_str().unwrap().to_string()).collect()
    }

    /// A bridge with a key file under `home`, told of both sockets, as `delphi daemon where` tells the app.
    fn start_with_keys(home: &Path, narrator: PathBuf, app: &Path, ticket: Option<&str>) -> (Arc<Bridge>, mpsc::Receiver<Got>) {
        let (tx, rx) = mpsc::channel();
        let info = json!({"roles": {}, "version": "test", "app_socket": app});
        let bridge = Bridge::with_keys("9.9.9", Box::new(move || Some((info.clone(), narrator.clone()))), Box::new(key::FileStore::under(home)));
        bridge.offer_ticket(ticket.map(String::from));
        let (b, sink): (Arc<Bridge>, Arc<dyn Sink>) = (bridge.clone(), Arc::new(Chan(Mutex::new(tx))));
        std::thread::spawn(move || b.run(sink));
        (bridge, rx)
    }

    /// Spec 138a AC-22 and AC-25 through the bridge: with no daemon running, the first draw is the cache of the workspace and key the
    /// window showed last; once a daemon is there and refuses the key (it was unpaired), the workspace's cache folder is gone.
    #[test]
    fn spec_138a_ac_25_a_cold_start_draws_the_cache_and_a_refused_key_wipes_it() {
        let t = tempfile::tempdir().unwrap();
        let ws = "abcabcabcabc";
        let (home, root) = (t.path().join("home"), t.path().join("cache"));
        std::fs::create_dir_all(t.path().join("run")).unwrap();
        let (nsock, asock) = (t.path().join("run").join(format!("{ws}.narrator.sock")), t.path().join("run").join(format!("{ws}.app.sock")));
        let seed = [4u8; 32];
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, seed).unwrap()).unwrap();
        // What an earlier run kept.
        let earlier = crate::cache::AppCache::new(Some(root.clone()));
        earlier.select(ws, Some(&crate::cache::key_id(&key::public_hex(&seed))));
        earlier.put("read:state", &json!({"forget_epoch": 3, "cache_private_keys": [], "tasks": {"t1": {"prompt": "kept from the last run", "cache_private": false}}}));
        drop(earlier);

        let (tx, rx) = mpsc::channel();
        let info = json!({"roles": {}, "version": "test", "app_socket": asock});
        let narrator = nsock.clone();
        let bridge = Bridge::with_keys("9.9.9", Box::new(move || Some((info.clone(), narrator.clone()))), Box::new(key::FileStore::under(&home)));
        bridge.set_cache(Arc::new(crate::cache::AppCache::new(Some(root.clone()))));
        let (b, sink): (Arc<Bridge>, Arc<dyn Sink>) = (bridge.clone(), Arc::new(Chan(Mutex::new(tx))));
        std::thread::spawn(move || b.run(sink));
        let drawn = crate::first_draw(&bridge, Duration::from_secs(5), None);
        assert_eq!(drawn["cached"], true, "{drawn}");
        assert_eq!(drawn["state"]["tasks"]["t1"]["prompt"], "kept from the last run");
        assert!(root.join(format!("{ws}.noindex")).exists());
        // Every read the window makes while the daemon is away falls back to its cached view, marked as the cache's; a private read the
        // cache holds only as a placeholder is said in the private words; a read never kept stays the error it was.
        let state = crate::kept(&bridge, "read:state".into(), || Err("not connected to Delphi".into())).unwrap();
        assert_eq!((state["from_cache"].clone(), state["tasks"]["t1"]["prompt"].clone()), (json!(true), json!("kept from the last run")));
        bridge.cache().unwrap().put("private:history", &json!({"records": [{"text": "a private record"}]}));
        assert_eq!(crate::kept(&bridge, "private:history".into(), || Err("x".into())).unwrap()["records"][0]["text"], "a private record", "in this process's memory");
        let fresh = crate::cache::AppCache::new(Some(root.clone()));
        fresh.select(ws, Some(&crate::cache::key_id(&key::public_hex(&seed))));
        assert_eq!(fresh.get("private:history").map(|v| v["private_ref"].is_string()), Some(true), "on disk, a placeholder only");
        drop(fresh);
        bridge.set_cache(Arc::new(crate::cache::AppCache::new(Some(root.clone()))));
        assert_eq!(crate::kept(&bridge, "private:history".into(), || Err("x".into())), Err(crate::cache::PRIVATE_WORDS.to_string()));
        assert_eq!(crate::kept(&bridge, "read:owed".into(), || Err("not connected to Delphi".into())), Err("not connected to Delphi".to_string()));

        // The daemon comes up and refuses the key: the window reads, and keeps nothing of this workspace.
        daemon(&nsock, Arc::default(), vec![], false);
        let _app = app_socket(&asock, None, vec![(PAIRED_NAME.to_string(), key::public_hex(&[9u8; 32]))]);
        let said = wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert!(bridge.conn().unpaired_because.contains("this app's key was refused"), "{said:?}");
        assert!(!root.join(format!("{ws}.noindex")).exists(), "an unpaired key leaves no cache folder");
        // Reading without its key, the window keeps nothing on disk.
        bridge.select_cache();
        bridge.cache().unwrap().put("read:state", &json!({"forget_epoch": 3}));
        assert!(!root.join(format!("{ws}.noindex")).exists());
        bridge.stop();
    }

    /// Spec 120 §13.1 items 1, 2 and 7: with no key and no ticket the app asks, shows the code the daemon gave while it keeps
    /// reading, and when an operator typed it at a terminal keeps the key it made and attaches with it. The code is on the
    /// connection state and nowhere else; only the public half of the key is sent.
    #[test]
    fn with_no_key_it_shows_the_code_it_was_given_and_attaches_once_approved() {
        let t = tempfile::tempdir().unwrap();
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n.sock"), t.path().join("a.sock"));
        daemon(&nsock, Arc::default(), vec![], false);
        let app = app_socket_with(&asock, None, vec![], Some("K7Q-4M2"));
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, None);
        // Reading first, with the code on show while the request waits.
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while bridge.conn().pair_code.is_none() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let waiting = bridge.conn();
        assert_eq!((waiting.connected, waiting.paired, waiting.pair_code.as_deref()), (true, None, Some("K7Q-4M2")));
        assert!(!home.join("app/key.json").exists(), "no key is kept before it is approved");
        // Then the key, kept, and a session proved with it; the code is gone.
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, d) if d == "Connected to Delphi")), Got::Conn(true, "Connected to Delphi".to_string()));
        let conn = bridge.conn();
        assert_eq!((conn.paired.as_deref(), conn.pair_code), (Some(PAIRED_NAME), None));
        let kept = key::FileStore::under(&home).load().unwrap().unwrap();
        assert_eq!((kept.name.as_str(), key::public_hex(kept.seed())), (PAIRED_NAME, app.keys.lock().unwrap()[0].1.clone()));
        let seen = methods(&app.seen);
        assert_eq!(seen.iter().filter(|m| *m == "app.pair_request").count(), 1, "asked once: {seen:?}");
        assert!(!seen.contains(&"app.pair".to_string()));
        let ask = app.seen.lock().unwrap().iter().find(|r| r["method"] == "app.pair_request").unwrap()["params"].clone();
        assert_eq!((ask["app_version"].as_str(), ask["public_key"].as_str().map(str::len), ask.as_object().unwrap().len()), (Some("9.9.9"), Some(64), 2), "{ask}");
    }

    /// A daemon that does not take the request (it closes the connection) leaves the window reading, with the reason, and it
    /// does not ask again while the window is open.
    #[test]
    fn a_request_the_daemon_does_not_take_leaves_the_window_reading() {
        let t = tempfile::tempdir().unwrap();
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n.sock"), t.path().join("a.sock"));
        daemon(&nsock, Arc::default(), vec![], false);
        let app = app_socket(&asock, None, vec![]);
        let (bridge, _rx) = start_with_keys(&home, nsock, &asock, None);
        let until = std::time::Instant::now() + Duration::from_secs(5);
        while bridge.conn().unpaired_because.is_empty() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let conn = bridge.conn();
        assert_eq!((conn.connected, conn.paired.clone(), conn.pair_code.clone()), (true, None, None));
        assert!(conn.unpaired_because.contains("would not take a pairing request"), "{conn:?}");
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(methods(&app.seen).iter().filter(|m| *m == "app.pair_request").count(), 1);
        assert!(!home.join("app/key.json").exists());
    }

    /// Spec 138b AC-18: the daemon's methods reach the window in the window's own words, so the window names no daemon method;
    /// a daemon that sent no list stays `None` (older than the window).
    #[test]
    fn spec_138b_ac_18_methods_reach_the_window_in_its_words() {
        let names = |m: &[&str]| window_names(Some(m.iter().map(|s| s.to_string()).collect()));
        assert_eq!(names(&["app.approval_resolve", "app.task_cancel", "app.daemon_stop", "app.task_submit", "app.research_ask", "app.update_apply"]), Some(["answer", "task.cancel", "daemon.stop", "task.submit", "research.ask", "update.apply"].map(String::from).to_vec()));
        assert_eq!(names(&["kb.search"]), Some(vec![]), "only `app.*` methods are named");
        assert_eq!(window_names(None), None);
        let hello = crate::client::Hello::of(&json!({"grants": ["read"], "methods": ["app.research_ask", "app.<b>", "app.", 7, "app.ok_go"]}));
        assert_eq!(hello.methods, Some(vec!["app.research_ask".to_string(), "app.ok_go".to_string()]));
        assert_eq!(crate::client::Hello::of(&json!({"grants": ["read"]})).methods, None, "a daemon that predates the list");
        // Spec 138b §18.2 P9 item 3: the feature of a new question reaches the window as it is; another bare word does not.
        let hello = crate::client::Hello::of(&json!({"methods": ["app.research_ask", "research_ask.topic", "research_ask.other", "app.research_running", "app.research_cancel"]}));
        assert_eq!(window_names(hello.methods), Some(["research.ask", "research_ask.topic", "research.running", "research.cancel"].map(String::from).to_vec()));
    }

    /// Spec 120 §2 items 3 to 5: started with a ticket and no key, the app makes a key, pairs it, keeps it where only the
    /// operator reads, and opens its session with a signature. The ticket is used once and is written nowhere.
    #[test]
    fn with_a_ticket_and_no_key_it_pairs_keeps_the_key_and_opens_a_signed_session() {
        let t = tempfile::tempdir().unwrap();
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n.sock"), t.path().join("a.sock"));
        let ticket = "7a".repeat(32);
        let narrator_seen: Seen = Arc::default();
        daemon(&nsock, narrator_seen.clone(), vec![], false);
        let app = app_socket(&asock, Some(&ticket), vec![]);
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, Some(&ticket));
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, "Connected to Delphi".to_string()));
        let conn = bridge.conn();
        assert_eq!((conn.paired.as_deref(), conn.grants), (Some(PAIRED_NAME), vec!["read".to_string(), "request".to_string()]));
        // Spec 138b AC-18: the hello's `methods` reach the window, a name not of a method's form left out.
        assert_eq!(conn.methods, Some(vec!["research.ask".to_string()]));

        // On the wire: one pairing, with the ticket, the public key and the app's version; a signed hello on each of the two
        // connections; the subscription. No token was asked for anywhere, and the narrator socket was not touched.
        assert_eq!(methods(&app.seen), ["app.pair", "app.hello", "app.hello", "events.subscribe"]);
        let pair = app.seen.lock().unwrap()[0]["params"].clone();
        assert_eq!((pair["ticket"].as_str(), pair["app_version"].as_str(), pair["public_key"].as_str().map(str::len)), (Some(ticket.as_str()), Some("9.9.9"), Some(64)));
        assert!(pair.as_object().unwrap().len() == 3, "the private key is never sent: {pair}");
        assert!(methods(&narrator_seen).is_empty(), "{:?}", methods(&narrator_seen));

        // The key is kept under the home's `app/` folder, for the operator alone, under the name the daemon gave it; its
        // public half is the one the daemon recorded; the ticket is in no file.
        use std::os::unix::fs::PermissionsExt;
        let file = home.join("app/key.json");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        let kept = key::FileStore::under(&home).load().unwrap().unwrap();
        assert_eq!((kept.name.as_str(), key::public_hex(kept.seed())), (PAIRED_NAME, app.keys.lock().unwrap()[0].1.clone()));
        assert!(!std::fs::read_to_string(&file).unwrap().contains(&ticket));

        // The window's reads go over the session.
        assert_eq!(bridge.call(Method::ObserveState, json!({})).unwrap(), json!({"echo": "observe.state"}));
        bridge.stop();
    }

    /// AC-5: started from outside a terminal (no ticket) with a paired key, the app opens a session on the app socket; with
    /// no key it attaches on the narrator socket and reads, as it did before, and does not knock on the app socket at all.
    #[test]
    fn with_a_paired_key_it_opens_a_session_and_with_no_key_it_reads_on_the_narrator_socket() {
        let t = tempfile::tempdir().unwrap();
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n.sock"), t.path().join("a.sock"));
        let seed = [3u8; 32];
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, seed).unwrap()).unwrap();
        let narrator_seen: Seen = Arc::default();
        daemon(&nsock, narrator_seen.clone(), vec![], false);
        let app = app_socket(&asock, None, vec![(PAIRED_NAME.to_string(), key::public_hex(&seed))]);
        let (bridge, rx) = start_with_keys(&home, nsock.clone(), &asock, None);
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, "Connected to Delphi".to_string()));
        assert_eq!(methods(&app.seen), ["app.hello", "app.hello", "events.subscribe"], "the key is enough: no ticket, no pairing");
        let hello = app.seen.lock().unwrap()[0]["params"].clone();
        assert_eq!((hello["name"].as_str(), hello["protocol_version"].as_u64(), hello["signature"].as_str().map(str::len)), (Some(PAIRED_NAME), Some(1), Some(128)));
        assert!(hello.get("token").is_none() && methods(&narrator_seen).is_empty());
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));
        bridge.stop();

        // No key: read-only on the narrator socket.
        let empty = t.path().join("home2");
        let before = methods(&app.seen).len();
        let (bridge, rx) = start_with_keys(&empty, nsock, &asock, None);
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, "Connected to Delphi, read-only".into()));
        assert_eq!((bridge.conn().paired, bridge.conn().grants.len()), (None, 0));
        assert_eq!(methods(&narrator_seen), ["auth.issue", "hello", "auth.issue", "hello", "events.subscribe"]);
        assert_eq!(methods(&app.seen).len(), before, "an app with no key does not knock on the app socket");
        assert!(!empty.exists(), "and it writes nothing under the home");
        bridge.stop();
    }

    /// A key the daemon no longer holds (revoked), or a ticket it does not know, opens no session: the app reads on the
    /// narrator socket and says why. A refused key is offered once, not on every re-attach, and is not thrown away.
    #[test]
    fn a_refused_key_or_ticket_falls_back_to_reading_and_a_refused_key_is_offered_once() {
        let t = tempfile::tempdir().unwrap();
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n.sock"), t.path().join("a.sock"));
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, [4u8; 32]).unwrap()).unwrap();
        // The narrator daemon drops the event connection after one event, so the bridge attaches again and again.
        daemon(&nsock, Arc::default(), vec![json!({"jsonrpc": "2.0", "method": "event", "params": {"seq": 1}})], true);
        let app = app_socket(&asock, None, vec![(PAIRED_NAME.to_string(), key::public_hex(&[9u8; 32]))]);
        let (bridge, rx) = start_with_keys(&home, nsock.clone(), &asock, None);
        let why = wait_for(&rx, |g| matches!(g, Got::Unpaired(_)));
        assert!(matches!(&why, Got::Unpaired(w) if w.starts_with("this app's key was refused") && w.contains("delphi app")), "{why:?}");
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, "Connected to Delphi, read-only".into()));
        assert_eq!(bridge.conn().paired, None);
        wait_for(&rx, |g| matches!(g, Got::Conn(false, _)));
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert_eq!(methods(&app.seen), ["app.hello"], "one refusal, however often the bridge attaches again");
        assert!(key::FileStore::under(&home).load().unwrap().is_some(), "the key is kept: the operator may pair it again");
        bridge.stop();

        // A ticket the daemon does not know: nothing is kept, and the app reads.
        let home2 = t.path().join("home2");
        let (n2, a2) = (t.path().join("n2.sock"), t.path().join("a2.sock"));
        daemon(&n2, Arc::default(), vec![], false);
        let app2 = app_socket(&a2, Some(&"11".repeat(32)), vec![]);
        let (bridge, rx) = start_with_keys(&home2, n2, &a2, Some(&"22".repeat(32)));
        let said = wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert!(matches!(&said, Got::Conn(true, d) if d.contains("read-only")), "{said:?}");
        assert_eq!(methods(&app2.seen), ["app.pair"]);
        // The reason is the window's to show while it is connected (spec 120 §6 item 2), and a window with no key asks for nothing.
        assert!(bridge.conn().unpaired_because.contains("the pairing was refused"), "{:?}", bridge.conn());
        assert_eq!(bridge.request(Method::PageRebuild, json!({"slug": "tides"})).unwrap_err(), NOT_PAIRED_TO_ASK);
        assert_eq!(methods(&app2.seen), ["app.pair"]);
        assert!(!home2.join("app/key.json").exists(), "a key that was not paired is not kept");
        bridge.stop();
    }

    /// Spec 120 §4.2, §6 item 1 (K5): a request is sent only by a window that proved a key holding `request`, and then
    /// on the app socket with the parameters `ask::request` built. A window reading on the narrator socket, or one whose
    /// key holds only `read`, is told how to get there and the daemon is not asked. Nothing but the four is a request.
    #[test]
    fn a_request_is_sent_only_on_a_paired_connection_whose_key_holds_request() {
        let t = tempfile::tempdir().unwrap();
        // No key: the narrator socket hears no request, by the bridge's rule and again by the client's.
        let sock = t.path().join("n.sock");
        let seen: Seen = Arc::default();
        daemon(&sock, seen.clone(), vec![], false);
        let (bridge, rx) = start(sock);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        for m in Method::REQUESTS {
            assert_eq!(bridge.request(m, json!({"slug": "tides"})).unwrap_err(), NOT_PAIRED_TO_ASK, "{}", m.name());
            assert_eq!(bridge.call(m, json!({"slug": "tides"})).unwrap_err(), crate::client::NOT_PAIRED, "{}", m.name());
        }
        assert!(methods(&seen).iter().all(|m| !m.starts_with("app.")), "{:?}", methods(&seen));
        assert_eq!(bridge.conn().unpaired_because, "", "a window that never had a key has no reason to show");
        bridge.stop();

        // A paired key holding `request`: each of the four goes over the app socket as built, and the narrator hears nothing.
        let (home, nsock, asock) = (t.path().join("home"), t.path().join("n2.sock"), t.path().join("a.sock"));
        let seed = [6u8; 32];
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, seed).unwrap()).unwrap();
        let narrator_seen: Seen = Arc::default();
        daemon(&nsock, narrator_seen.clone(), vec![], false);
        let app = app_socket(&asock, None, vec![(PAIRED_NAME.to_string(), key::public_hex(&seed))]);
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, None);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        let window = json!({"mission": "m1", "topic_id": "tides-0123abcd", "section": "why-twice-a-day", "note": "in winter", "question": "why twice?", "follows": "tides-0123abcd", "slug": "tides", "claim": "c-1", "query": "free text", "text": "a page's words"});
        let mut sent = Vec::new();
        // Spec 138a §13.2 item 3 (since D3): a research question and a continue need no seat; they go as the other requests do.
        for what in ["research.continue", "research.ask", "page.rebuild", "page.dispute"] {
            let (method, params) = crate::ask::request(what, &window).unwrap();
            assert_eq!(bridge.request(method, params.clone()).unwrap(), json!({"echo": method.name()}));
            sent.push((method.name().to_string(), params));
        }
        let on_wire: Vec<(String, Value)> = app.seen.lock().unwrap()[3..].iter().map(|r| (r["method"].as_str().unwrap().to_string(), r["params"].clone())).collect();
        assert_eq!(on_wire, sent);
        assert_eq!(on_wire.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(), ["app.research_continue", "app.research_ask", "app.page_rebuild", "app.page_dispute"]);
        // Spec 138b §18.2 P9: the cancel goes as the run's id alone.
        let (m, p) = crate::ask::request("research.cancel", &json!({"run_id": "r-c1a2b-0", "topic": "free text", "mission": "m1"})).unwrap();
        assert_eq!((bridge.request(m, p).unwrap(), app.seen.lock().unwrap().last().unwrap()["params"].clone()), (json!({"echo": "app.research_cancel"}), json!({"run_id": "r-c1a2b-0", "mission": "m1"})));
        assert!(on_wire.iter().all(|(_, p)| p.get("query").is_none() && p.get("text").is_none()), "{on_wire:?}");
        assert!(methods(&narrator_seen).is_empty());
        // A read is not a request, whatever it is called with.
        for m in [Method::Ping, Method::KbGet, Method::PagesGet, Method::Subscribe] {
            assert_eq!(bridge.request(m, json!({})).unwrap_err(), "that is not a request this app makes");
        }
        // The same window once its key holds `read` alone: told which command gives the grant, and nothing more is sent.
        let before = app.seen.lock().unwrap().len();
        bridge.conn.lock().unwrap().grants = vec!["read".to_string()];
        let said = bridge.request(Method::PageRebuild, json!({"slug": "tides"})).unwrap_err();
        assert_eq!(said, format!("this app's key does not hold `request`: `delphi app grant '{PAIRED_NAME}' request` in a terminal gives it"));
        assert_eq!(app.seen.lock().unwrap().len(), before);
        // The update (spec 120 §13.2) needs its own grant: `request` is not enough, and nothing is sent without it.
        bridge.conn.lock().unwrap().grants = vec!["read".to_string(), "request".to_string()];
        let said = bridge.request(Method::UpdateApply, json!({})).unwrap_err();
        assert_eq!(said, format!("this app's key does not hold `update`: `delphi app grant '{PAIRED_NAME}' update` in a terminal gives it"));
        assert_eq!(app.seen.lock().unwrap().len(), before);
        // With it, the call goes over the app socket carrying no parameter at all, whatever the window handed over.
        bridge.conn.lock().unwrap().grants = vec!["read".to_string(), "update".to_string()];
        let (method, params) = crate::ask::request("update.apply", &json!({"version": "9.9.9", "url": "http://x", "channel": "dev"})).unwrap();
        assert_eq!(bridge.request(method, params).unwrap(), json!({"echo": "app.update_apply"}));
        let last = app.seen.lock().unwrap().last().cloned().unwrap();
        assert_eq!((last["method"].as_str(), last["params"].clone()), (Some("app.update_apply"), json!({})));
        bridge.stop();
    }
    #[test]
    fn attach_names_only_a_daemon_of_the_last_list_and_a_refusal_changes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        let (b, c, d) = ("bbbbbbbbbbbb", "cccccccccccc", "dddddddddddd");
        let instance = "0123456789abcdef0123456789abcdef";
        let run = home.join("run");
        std::fs::create_dir_all(&run).unwrap();
        // The locator's daemon: the start screen is showing, so it must never be contacted.
        let first = t.path().join("first.sock");
        let seen_first: Seen = Arc::default();
        daemon(&first, seen_first.clone(), vec![], false);
        // B and D are running (their sockets answer with pid 1, as the presence files say); C has a file and nothing behind it.
        let (seen_b, seen_d): (Seen, Seen) = (Arc::default(), Arc::default());
        for (hash, seen) in [(b, &seen_b), (d, &seen_d)] {
            crate::locate::write_presence(home, hash, instance, 1, hash);
            daemon(&run.join(format!("{hash}.narrator.sock")), seen.clone(), vec![], false);
        }
        crate::locate::write_presence(home, c, instance, 1, "stopped");

        let (tx, rx) = mpsc::channel();
        let socket = first.clone();
        let bridge = Bridge::new("9.9.9", Box::new(move || Some((json!({"roles": {}, "version": "test"}), socket.clone()))));
        bridge.hold();
        let (b2, sink): (Arc<Bridge>, Arc<dyn Sink>) = (bridge.clone(), Arc::new(Chan(Mutex::new(tx))));
        std::thread::spawn(move || b2.run(sink));
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(..))), Got::Conn(false, NOTHING_OPEN.into()));

        let nothing_changed = |bridge: &Bridge| {
            assert!(bridge.held() && bridge.target.lock().unwrap().is_none() && bridge.current().is_none());
            // Listing a daemon says hello to it and nothing more: no connection to B or D has subscribed or read.
            assert!(seen_first.lock().unwrap().is_empty());
            for seen in [&seen_b, &seen_d] {
                assert!(seen.lock().unwrap().iter().all(|r| matches!(r["method"].as_str(), Some("auth.issue" | "hello"))), "{:?}", seen.lock().unwrap());
            }
        };
        // Listing shows nothing.
        let listed = bridge.daemons(home, false);
        let states: Vec<(&str, bool)> = listed.iter().map(|f| (f.hash.as_str(), f.answers)).collect();
        assert_eq!(states, vec![(b, true), (d, true), (c, false)], "{states:?}");
        nothing_changed(&bridge);

        // A daemon of the list: attached, with what the window is told about it.
        assert!(bridge.adopt(1, &listed[0], |f| json!({"roles": {}, "workspace_name": "beta", "narrator_socket": f.narrator_socket})));
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert!(!bridge.held());
        assert_eq!(bridge.current().as_deref(), Some(b));
        assert_eq!(bridge.info()["workspace_name"], "beta");
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));
        assert!(seen_first.lock().unwrap().is_empty(), "the locator's daemon was never contacted");
        assert!(seen_b.lock().unwrap().iter().any(|r| r["method"] == "events.subscribe") && !seen_d.lock().unwrap().iter().any(|r| r["method"] == "events.subscribe"));

        // Another one: the connection to B is dropped and the bridge attaches to D, whose connection answers the next read.
        // The same one again is not attached to again.
        assert!(bridge.adopt(2, &listed[0], |_| panic!("nothing changes")));
        assert!(bridge.conn().connected);
        assert!(bridge.adopt(3, &listed[1], |f| json!({"roles": {}, "workspace_name": "delta", "narrator_socket": f.narrator_socket})));
        wait_for(&rx, |g| *g == Got::Conn(false, LOOKING.into()));
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert_eq!(bridge.current().as_deref(), Some(d));
        assert_eq!(bridge.info()["workspace_name"], "delta");
        let on_b = seen_b.lock().unwrap().len();
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));
        assert!(seen_d.lock().unwrap().iter().any(|r| r["method"] == "session.ping"));
        assert_eq!(seen_b.lock().unwrap().len(), on_b);
        bridge.stop();
    }

    /// Spec 151 §14.6 item 2: an attach that is slow to finish while the window goes elsewhere leaves nothing behind: its call connection is
    /// not kept, and what it says is not said. And a pick does not wait for the answer of the daemon it leaves, whose late answer still
    /// reaches the call that asked; a call that was waiting its turn behind that one is not sent.
    #[test]
    fn spec_151_nothing_of_the_daemon_left_behind_is_kept_or_said() {
        let t = tempfile::tempdir().unwrap();
        let (old, new) = (t.path().join("aaaaaaaaaaaa.narrator.sock"), t.path().join("bbbbbbbbbbbb.narrator.sock"));
        let (seen_old, seen_new): (Seen, Seen) = (Arc::default(), Arc::default());
        daemon(&old, seen_old.clone(), vec![], false);
        daemon(&new, seen_new.clone(), vec![], false);
        let found = |sock: &Path, hash: &str| Found { narrator_socket: sock.to_path_buf(), ..running_at(hash, sock) };
        let bridge = Bridge::new("9.9.9", Box::new(|| None));
        // The attach to the old one is under way (nothing runs the loop here), and the window is pointed at the new one.
        let late = Client::attach(&old, "9.9.9").unwrap();
        assert!(bridge.adopt(1, &found(&new, "bbbbbbbbbbbb"), |_| json!({"roles": {}})));
        assert!(!bridge.keep_calls(late));
        let (tx, rx) = mpsc::channel();
        bridge.say(&Chan(Mutex::new(tx)), Conn { connected: true, ..Conn::off("the old one") });
        assert!(rx.try_recv().is_err() && !bridge.conn().connected);
        assert!(bridge.call(Method::Ping, json!({})).unwrap_err().contains(NOT_CONNECTED));

        // A slow answer of the one it is on, and another call waiting behind it.
        let slow = t.path().join("cccccccccccc.narrator.sock");
        let listener = UnixListener::bind(&slow).unwrap();
        let sent: Seen = Arc::default();
        let log = sent.clone();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut out = stream.try_clone().unwrap();
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let req: Value = serde_json::from_str(&line).unwrap();
                log.lock().unwrap().push(req.clone());
                if req["method"] == "session.ping" {
                    std::thread::sleep(Duration::from_millis(800));
                }
                let _ = writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": req["id"], "result": {"token": "t", "scope": "narrator", "protocol_version": 1, "slow": true}}));
            }
        });
        bridge.attaching.store(bridge.switches.load(Ordering::SeqCst), Ordering::SeqCst);
        assert!(bridge.keep_calls(Client::attach(&slow, "9.9.9").unwrap()));
        std::thread::scope(|s| {
            let first = s.spawn(|| bridge.call(Method::Ping, json!({})));
            std::thread::sleep(Duration::from_millis(200));
            let second = s.spawn(|| bridge.call(Method::ObserveState, json!({})));
            std::thread::sleep(Duration::from_millis(200));
            let at = std::time::Instant::now();
            assert!(bridge.adopt(2, &found(&old, "aaaaaaaaaaaa"), |_| json!({"roles": {}})));
            assert!(at.elapsed() < Duration::from_millis(200), "a pick does not wait for the one it leaves");
            assert_eq!(first.join().unwrap().unwrap()["slow"], true);
            assert!(second.join().unwrap().unwrap_err().contains(NOT_CONNECTED));
        });
        assert!(!sent.lock().unwrap().iter().any(|r| r["method"] == "observe.state"));
    }

    /// A running daemon as `daemons` would find it, whose app socket is `app`.
    fn running_at(hash: &str, app: &Path) -> Found {
        Found {
            hash: hash.into(), state: locate::State::Running, answers: true, workspace_name: "other".into(), workspace: "/w/other".into(), home: String::new(), version: String::new(),
            pid: 1, started: String::new(), narrator_socket: app.with_extension("narrator"), app_socket: app.to_path_buf(), summary: None, update_available: None, restart_pending: false, started_from: "launchd".into(),
        }
    }

    // ── Spec 138a D3: turns without the driver seat, from the app's side (§13.2). ─────────────────────────────────────────────

    /// The app socket as a test daemon keeps it after D3's server: every connection's stream, and each mission's app turn sequence.
    #[derive(Default)]
    struct TurnState {
        streams: Vec<(usize, UnixStream)>,
        seq: std::collections::HashMap<String, u64>,
    }

    struct TurnSocket {
        seen: Seen,
        state: Arc<Mutex<TurnState>>,
    }

    impl TurnSocket {
        fn hellos(&self) -> Vec<Value> {
            self.seen.lock().unwrap().iter().filter(|r| r["method"] == "app.hello").map(|r| r["params"].clone()).collect()
        }
        fn claims(&self) -> Vec<Value> {
            self.hellos().into_iter().filter(|p| p.get("driver").is_some() || p.get("take").is_some()).collect()
        }
        fn submits(&self) -> Vec<Value> {
            self.seen.lock().unwrap().iter().filter(|r| r["method"] == "app.task_submit").map(|r| r["params"].clone()).collect()
        }
        /// Another sender's turn moved the mission on.
        fn moved_on(&self, mission: &str) {
            *self.state.lock().unwrap().seq.entry(mission.into()).or_insert(0) += 1;
        }
    }

    /// The daemon's app socket as D3 serves it: a challenge, then `app.hello` from the paired key (refused `driver_not_allowed` when it
    /// carries `driver` or `take`, for every key); `app.missions_list` naming the app's mission `m1`; `app.task_submit` committing when
    /// `expected_seq` is the mission's sequence (answering it risen by one), else `thread_seq_mismatch {current_seq}`. The key's
    /// signature is not checked here: `app_socket` above does that.
    fn turn_socket(path: &Path) -> TurnSocket {
        turn_socket_with(path, json!(["read", "request", "control"]))
    }

    /// [`turn_socket`] whose key holds `grants`; `app.ratify_preview` answers as the daemon does for a key of a ratified block, its
    /// value masked when the key's name holds a secret (spec 138b R2).
    fn turn_socket_with(path: &Path, grants: Value) -> TurnSocket {
        let listener = UnixListener::bind(path).unwrap();
        let (seen, state): (Seen, Arc<Mutex<TurnState>>) = (Arc::default(), Arc::default());
        let out = TurnSocket { seen: seen.clone(), state: state.clone() };
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().flatten().enumerate() {
                let (seen, state, grants) = (seen.clone(), state.clone(), grants.clone());
                state.lock().unwrap().streams.push((n, stream.try_clone().unwrap()));
                std::thread::spawn(move || {
                    let mut out = stream.try_clone().unwrap();
                    writeln!(out, "{}", json!({"jsonrpc": "2.0", "method": "app.challenge", "params": {"nonce": format!("{:064x}", n + 1), "instance": INSTANCE, "protocol_version": 1}})).unwrap();
                    let mut proved = false;
                    for line in BufReader::new(stream).lines().map_while(Result::ok) {
                        let req: Value = serde_json::from_str(&line).unwrap();
                        seen.lock().unwrap().push(req.clone());
                        let (id, p) = (req["id"].clone(), &req["params"]);
                        let err = |code: i64, reason: &str, data: Value| json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": reason, "data": data}});
                        let reply = match req["method"].as_str().unwrap() {
                            "app.hello" if !proved && (p.get("driver").is_some() || p.get("take").is_some()) => {
                                let _ = writeln!(out, "{}", err(-32012, "driver_not_allowed", json!({"reason": "driver_not_allowed"})));
                                return;
                            }
                            "app.hello" if !proved && p["name"] == PAIRED_NAME => {
                                proved = true;
                                json!({"jsonrpc": "2.0", "id": id, "result": {"protocol_version": 1, "binary_version": "test", "scope": "app", "pid": 1, "name": PAIRED_NAME, "grants": grants}})
                            }
                            _ if !proved => return,
                            "app.ratify_preview" => {
                                let t = p["target"].as_str().unwrap_or("");
                                let secret = t.split('.').any(crate::ratify::secret_key);
                                let shown = if secret { "(a secret)".to_string() } else { p["proposed"].as_str().unwrap_or("").to_string() };
                                json!({"jsonrpc": "2.0", "id": id, "result": {"preview_id": format!("rp_{}", "a".repeat(24)), "hash": "b".repeat(64), "kind": "setting", "target": t, "red": true, "apply": !secret, "diff": format!("+ {t} = {shown}\n"), "what_changes": ["Widens what agents can reach."], "expires_in": 600}})
                            }
                            "app.missions_list" => json!({"jsonrpc": "2.0", "id": id, "result": {"mission_id": "m1", "missions": []}}),
                            "observe.state" => {
                                let at = state.lock().unwrap().seq.get("m1").copied().unwrap_or(0);
                                json!({"jsonrpc": "2.0", "id": id, "result": {"mission_id": "m1", "app_seq": at, "tasks": {}}})
                            }
                            "app.task_submit" => {
                                let mut st = state.lock().unwrap();
                                let at = st.seq.entry(p["mission"].as_str().unwrap_or("").to_string()).or_insert(0);
                                if p["expected_seq"].as_u64() == Some(*at) {
                                    *at += 1;
                                    json!({"jsonrpc": "2.0", "id": id, "result": {"task_id": format!("t_{:04}", *at), "seq": *at}})
                                } else {
                                    let current = *at;
                                    err(-32014, "thread_seq_mismatch", json!({"reason": "thread_seq_mismatch", "current_seq": current}))
                                }
                            }
                            m => json!({"jsonrpc": "2.0", "id": id, "result": {"echo": m}}),
                        };
                        if writeln!(out, "{reply}").is_err() {
                            return;
                        }
                    }
                });
            }
        });
        out
    }

    /// `specs/138a AC-11` and §13.5 item 2 (D4): a fresh window on a mission that already has 3 app turns reads `observe.state` on
    /// attaching, is seeded with the mission's `app_seq`, and sends its first turn on the first try, with no `thread_seq_mismatch`.
    #[test]
    fn spec_138a_ac_11_a_fresh_window_sends_its_first_turn_on_the_first_try() {
        let t = tempfile::tempdir().unwrap();
        let (bridge, _rx, app) = turn_bridge(t.path(), "seed");
        for _ in 0..3 {
            app.moved_on("m1");
        }
        assert_eq!(bridge.state(None).unwrap()["app_seq"].as_u64(), Some(3));
        let r = bridge.request(Method::TaskSubmit, json!({"mission": "m1", "prompt": "@Hermes look"})).unwrap();
        assert_eq!(r["seq"].as_u64(), Some(4));
        let sent = app.submits();
        assert_eq!((sent.len(), sent[0]["expected_seq"].as_u64()), (1, Some(3)), "one send, with the mission's sequence");
        // An older read never moves the sequence back.
        bridge.saw_state(&json!({"mission_id": "m1", "app_seq": 1}));
        assert_eq!(bridge.turn_seq.lock().unwrap().get("m1"), Some(&4));
        bridge.stop();
    }

    /// Spec 138b §21.2 item 1, AC-A10-2 (the bridge's half): a turn drawn in one mission goes to that mission although the daemon's own
    /// (`m1`, as `app.missions_list` and `observe.state` name it) is another; the bridge never asks which is open, and sends nothing for a
    /// window that names none. Each mission keeps its own order.
    #[test]
    fn spec_138b_ac_a10_2_a_turn_goes_to_the_mission_the_window_drew_and_the_bridge_asks_for_none() {
        let t = tempfile::tempdir().unwrap();
        let (bridge, _rx, app) = turn_bridge(t.path(), "a10");
        bridge.state(None).unwrap();
        bridge.request(Method::TaskSubmit, json!({"mission": "m-drawn", "prompt": "one"})).unwrap();
        bridge.request(Method::TaskSubmit, json!({"mission": "m1", "prompt": "two"})).unwrap();
        bridge.request(Method::TaskSubmit, json!({"mission": "m-drawn", "prompt": "three"})).unwrap();
        let sent: Vec<_> = app.submits().iter().map(|p| (p["mission"].as_str().unwrap().to_string(), p["expected_seq"].as_u64().unwrap())).collect();
        assert_eq!(sent, [("m-drawn".to_string(), 0), ("m1".to_string(), 0), ("m-drawn".to_string(), 1)]);
        for none in [json!({"prompt": "x"}), json!({"mission": "", "prompt": "x"}), json!({"mission": "../m", "prompt": "x"})] {
            assert!(bridge.request(Method::TaskSubmit, none.clone()).unwrap_err().contains("nothing was sent"), "{none}");
        }
        assert_eq!(app.submits().len(), 3);
        assert!(!app.seen.lock().unwrap().iter().any(|r| r["method"] == "app.missions_list"), "the bridge asked the daemon which mission is open");
        // A read names the window's mission to the daemon.
        bridge.state(Some("m-drawn")).unwrap();
        assert_eq!(app.seen.lock().unwrap().last().unwrap()["params"], json!({"mission_id": "m-drawn"}));
        bridge.stop();
    }

    /// Spec 138b §21.2 item 1: a daemon from before it refuses the act by its parameter's name, so nothing runs in another mission; the
    /// window is told to update it. Another refusal keeps its words.
    #[test]
    fn spec_138b_a10_an_older_daemon_s_refusal_of_a_mission_says_to_update_it() {
        for older in ["`app.council_start` takes proposition, tier, seats and nothing else; `mission` is not one of them (code -32602)", "`app.research_cancel` takes `run_id` alone: a research run's id", "`app.task_cancel` takes a `task_id`, `all: true`, or a `mission`", "`app.task_cancel` takes task_id, all, mission and nothing else; `project_id` is not one of them"] {
            assert_eq!(said_of_mission(older.into()), CANNOT_NAME_MISSION, "{older}");
        }
        let other = "no open mission of this workspace has that id";
        assert_eq!(said_of_mission(other.into()), other);
    }

    /// A paired bridge with `control`, attached to a [`turn_socket`].
    fn turn_bridge(t: &Path, name: &str) -> (Arc<Bridge>, mpsc::Receiver<Got>, TurnSocket) {
        let (home, nsock, asock) = (t.join(format!("{name}-home")), t.join(format!("{name}-n.sock")), t.join(format!("{name}-a.sock")));
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, [9u8; 32]).unwrap()).unwrap();
        daemon(&nsock, Arc::default(), vec![], false);
        let app = turn_socket(&asock);
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, None);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        (bridge, rx, app)
    }

    /// Spec 138b §18.2 P9 (red-team read of #1165), at the transport boundary: the window's request as `app/src/research.ts` builds it
    /// (`{what, arg}`, serialised as `invoke` hands it over) goes through `ask::request` and the bridge to the app socket, and the frame
    /// the daemon reads is `app.research_ask` with `{topic}` and its mission, with no seat; a Cancel is `app.research_cancel` with `{run_id}` and its mission.
    /// A mixed form reaches no socket.
    #[test]
    fn spec_138b_p9_ask_and_cancel_reach_the_socket_as_the_daemon_reads_them() {
        let t = tempfile::tempdir().unwrap();
        let (bridge, _rx, app) = turn_bridge(t.path(), "p9");
        let send = |window: &str| -> Result<Value, String> {
            let w: Value = serde_json::from_str(window).unwrap();
            let (method, params) = crate::ask::request(w["what"].as_str().unwrap(), &w["arg"]).ok_or("not a request")?;
            bridge.request(method, params)
        };
        let last = || app.seen.lock().unwrap().last().cloned().unwrap();
        assert_eq!(send(r#"{"what":"research.ask","arg":{"topic":"why do  tides\nlag?","mission":"m-tides"}}"#).unwrap(), json!({"echo": "app.research_ask"}));
        let frame = last();
        assert_eq!((frame["jsonrpc"].as_str(), frame["method"].as_str(), frame["params"].clone()), (Some("2.0"), Some("app.research_ask"), json!({"topic": "why do tides lag?", "mission": "m-tides"})));
        assert_eq!(send(r#"{"what":"research.cancel","arg":{"run_id":"r-c1a2b-0","mission":"m-tides"}}"#).unwrap(), json!({"echo": "app.research_cancel"}));
        let frame = last();
        assert_eq!((frame["method"].as_str(), frame["params"].clone()), (Some("app.research_cancel"), json!({"run_id": "r-c1a2b-0", "mission": "m-tides"})));
        let before = app.seen.lock().unwrap().len();
        for mixed in [r#"{"what":"research.ask","arg":{"topic":"why","follows":"tides-0123abcd","mission":"m1"}}"#, r#"{"what":"research.ask","arg":{"topic":"why","question":"why","mission":"m1"}}"#] {
            assert!(send(mixed).is_err(), "{mixed}");
        }
        assert_eq!(app.seen.lock().unwrap().len(), before, "a mixed form reaches no socket");
        assert!(app.claims().is_empty(), "no seat was claimed");
        bridge.stop();
    }

    /// Spec 138b AC-28 (the bridge's traffic) and AC-25's refusal, at the transport boundary: a key without `ratify` sends neither method;
    /// with it, a preview reaches the app socket as `{kind, target, proposed}` alone, and a value typed for a secret-named setting is
    /// refused before a byte is written, so no frame the daemon reads, and nothing the window is handed, holds it.
    #[test]
    fn spec_138b_ac_28_a_secret_never_crosses_the_bridge() {
        let t = tempfile::tempdir().unwrap();
        let (bridge, _rx, app) = turn_bridge(t.path(), "r2-none");
        let ok = json!({"kind": "setting", "target": "routing.max_cost_class", "proposed": "\"3x\""});
        let before = app.seen.lock().unwrap().len();
        let e = bridge.ratify_call(Method::RatifyPreview, crate::ratify::preview_params(&ok).unwrap()).unwrap_err();
        assert!(e.contains("does not hold `ratify`") && e.contains("ratify"), "{e}");
        assert_eq!(app.seen.lock().unwrap().len(), before, "no ratify frame without the grant");
        assert!(bridge.ratify_call(Method::TaskCancel, json!({})).is_err(), "only the two ratify methods go this way");
        bridge.stop();

        let (home, nsock, asock) = (t.path().join("r2-home"), t.path().join("r2-n.sock"), t.path().join("r2-a.sock"));
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, [9u8; 32]).unwrap()).unwrap();
        daemon(&nsock, Arc::default(), vec![], false);
        let app = turn_socket_with(&asock, json!(["read", "ratify"]));
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, None);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        const SECRET: &str = "sk-live-0123456789abcdef";
        let mut handed = Vec::new();
        for target in ["endpoints.openai.api_key", "relay.token", "harness.claude.client_secret"] {
            let typed = json!({"kind": "setting", "target": target, "proposed": format!("\"{SECRET}\"")});
            let r = crate::ratify::preview_params(&typed).and_then(|p| bridge.ratify_call(Method::RatifyPreview, p));
            handed.push(format!("{r:?}"));
        }
        let shown = bridge.ratify_call(Method::RatifyPreview, crate::ratify::preview_params(&ok).unwrap()).unwrap();
        handed.push(shown.to_string());
        let frames: Vec<Value> = app.seen.lock().unwrap().iter().filter(|r| r["method"] == "app.ratify_preview").cloned().collect();
        assert_eq!(frames.len(), 1, "only the plain setting was sent");
        assert_eq!(frames[0]["params"], ok, "the preview is the three fields alone");
        let wire = app.seen.lock().unwrap().iter().map(|r| r.to_string()).collect::<String>();
        assert!(!wire.contains(SECRET) && !handed.concat().contains(SECRET), "the secret crossed the bridge");
        assert!(handed[..3].iter().all(|h| h.contains("ratify_secret")), "{handed:?}");
        assert_eq!((shown["red"].as_bool(), shown["apply"].as_bool()), (Some(true), Some(true)));
        bridge.stop();
    }

    /// Spec 138a AC-10 and AC-11 (the app's half; D3, D4): the bridge has no way to claim the driver seat and never sends `driver` or
    /// `take`, on opening or on a reconnect; a turn goes out as `app.task_submit` with the mission the window drew, the
    /// sequence last seen (0 before any: the first answer or mismatch teaches it), a fresh 32-hex `turn_id`, and the window's prompt
    /// unchanged, with a role only when the window named one; a `thread_seq_mismatch` is said and not retried, and the next send carries the daemon's `current_seq`; a `turn.accepted`
    /// event moves the sequence on.
    #[test]
    fn spec_138a_ac_10_the_app_never_drives_and_sends_turns_in_order() {
        let t = tempfile::tempdir().unwrap();
        let (bridge, _rx, app) = turn_bridge(t.path(), "a");
        assert_eq!(app.hellos().len(), 2);
        assert!(app.claims().is_empty(), "{:?}", app.hellos());
        // The window's connection state names no seat (spec 138a §13.5 item 1, D4).
        assert!(serde_json::to_value(bridge.conn()).unwrap().get("seat").is_none());

        let r = bridge.request(Method::TaskSubmit, json!({"mission": "m1", "target": "scout", "prompt": "  look\n"})).unwrap();
        assert_eq!((r["task_id"].as_str(), r["seq"].as_u64()), (Some("t_0001"), Some(1)));
        // The composer's turn names no target: the daemon routes by the mention in the text (§13.3).
        bridge.request(Method::TaskSubmit, json!({"mission": "m1", "prompt": "@Hermes again"})).unwrap();
        let sent = app.submits();
        assert_eq!(sent.len(), 2);
        assert_eq!((sent[0]["mission"].as_str(), sent[0]["expected_seq"].as_u64(), sent[0]["target"].as_str(), sent[0]["prompt"].as_str()), (Some("m1"), Some(0), Some("scout"), Some("  look\n")));
        assert_eq!((sent[1]["expected_seq"].as_u64(), sent[1].get("target"), sent[1]["prompt"].as_str()), (Some(1), None, Some("@Hermes again")));
        let ids: Vec<&str> = sent.iter().map(|p| p["turn_id"].as_str().unwrap()).collect();
        assert!(ids.iter().all(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_hexdigit()) && !i.contains(PAIRED_NAME)) && ids[0] != ids[1], "{ids:?}");

        // Another sender moved the thread on: the turn is refused and said, never retried; the next send carries the current sequence.
        app.moved_on("m1");
        assert_eq!(bridge.request(Method::TaskSubmit, json!({"mission": "m1", "target": "scout", "prompt": "late"})).unwrap_err(), TURN_MOVED_ON);
        assert_eq!(app.submits().len(), 3, "not retried");
        bridge.request(Method::TaskSubmit, json!({"mission": "m1", "target": "scout", "prompt": "late"})).unwrap();
        assert_eq!(app.submits()[3]["expected_seq"].as_u64(), Some(3));
        // A `turn.accepted` from the daemon (any sender's) moves the sequence on; an older one does not move it back.
        bridge.saw_turn(&json!({"type": "turn.accepted", "payload": {"mission": "m1", "seq": 9}}));
        bridge.saw_turn(&json!({"type": "turn.accepted", "payload": {"mission": "m1", "seq": 2}}));
        assert_eq!(bridge.turn_seq.lock().unwrap().get("m1"), Some(&9));
        assert!(app.claims().is_empty());
        bridge.stop();
    }
}
