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
    /// Where this window stands with the workspace's driver seat (spec 138a §2.5, slice D2). `None`: it reads and has not claimed
    /// the seat since it attached (it never claims on attaching, on a reconnect or on a refusal; only on the operator's act).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
    /// Which attachment this is (spec 138b P6, red-team re-read of #1129): a new number each time the bridge attaches, so a window
    /// that sees `connected` stay true across a reconnect (both changes drawn at once) still knows it is another connection. 0 while
    /// detached.
    pub epoch: u64,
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
        Conn { connected: false, detail: detail.to_string(), paired: None, grants: Vec::new(), methods: None, unpaired_because: String::new(), pair_code: None, seat: None, epoch: 0 }
    }
}

/// The driver seat as the composer shows it (spec 138a §2.5 App items 1-3).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Seat {
    /// `driving`: this window holds it. `held`: a claim was refused because someone else holds it. `lost`: this window held it and
    /// a console (or another copy of this app) took it.
    pub state: &'static str,
    /// The holder as the daemon named it (a console's terminal, or `app:<key name>`); empty when it was not named.
    pub holder: String,
    /// When the holder claimed it (RFC 3339), as the daemon said; empty when it was not said.
    pub since: String,
}

impl Seat {
    fn driving() -> Seat {
        Seat { state: "driving", holder: String::new(), since: String::new() }
    }
    fn held(data: &Value) -> Seat {
        Seat { state: "held", holder: data["tty"].as_str().unwrap_or("").chars().take(64).collect(), since: data["since"].as_str().unwrap_or("").chars().take(40).collect() }
    }
    fn lost() -> Seat {
        Seat { state: "lost", holder: String::new(), since: String::new() }
    }
}

/// The daemon's seat refusals (`delphi_core::proto::code`).
pub const DRIVER_SEAT_HELD: i64 = -32010;
pub const DRIVER_SEAT_LOST: i64 = -32011;
pub const DRIVER_NOT_ALLOWED: i64 = -32012;
pub const DRIVER_SEAT_REQUIRED: i64 = -32013;
/// A method outside the key's grants, read again at the call (`delphi_core::proto::code::FORBIDDEN`).
const FORBIDDEN: i64 = -32001;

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

/// What the window is told when it asks for something to be started without a paired key.
pub const NOT_PAIRED_TO_ASK: &str = "asking from this window needs a paired key: run `delphi app` in a terminal once";
/// The parameters of a private read for the mission the window names: `{mission_id}` when it is a mission id (lowercase letters, digits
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

pub struct Bridge {
    version: String,
    locate: Locator,
    conn: Mutex<Conn>,
    info: Mutex<Value>,
    calls: Mutex<Option<Client>>,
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
    /// Where `attach_to` pointed the bridge (spec 130 §3.2): that daemon's info and narrator socket. `None` until it is, and
    /// the locator decides. It stays, so a daemon that goes away is looked for again where it was.
    target: Mutex<Option<(Value, PathBuf)>>,
    /// The narrator socket the bridge is attached, or trying to attach, to.
    current: Mutex<Option<PathBuf>>,
    /// Nothing is attached until `attach_to` names a daemon: the start screen is showing (spec 130 §3.2).
    held: AtomicBool,
    /// `attach_to` was called: the connection that is open is dropped and the bridge attaches again, to the new target.
    switch: AtomicBool,
    /// What the last `daemons` call returned: the only daemons `attach_to` will name.
    listed: Mutex<Vec<Found>>,
    summaries: Mutex<SummaryCache>,
    /// This process's id as a driver (spec 138a §2.5 item 1): random, made once when the app starts, never derived from the key or
    /// its name, so two copies of the app holding the same key are two holders.
    instance: String,
    /// How many times the bridge has attached: the next [`Conn::epoch`].
    epochs: std::sync::atomic::AtomicU64,
    /// The app socket the paired session is on, while it is: where a claim of the seat is made, and a reading connection reopened.
    app_path: Mutex<Option<PathBuf>>,
    /// Where the window is told what changed, once [`Bridge::run`] has it: a claim, a refusal and a lost seat change the connection's state.
    sink: Mutex<Option<Arc<dyn Sink>>>,
    /// The calls connection could not be reopened: the pump drops the session and the bridge attaches again, as a reader.
    redo: AtomicBool,
}

/// A fresh driver instance id: 16 random bytes as 32 hex digits. Should the system's generator fail, the time and the pid stand
/// in: still never derived from the key.
fn new_instance() -> String {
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
            conn: Mutex::new(Conn::off("Looking for the daemon")),
            info: Mutex::new(json!({ "roles": {} })),
            calls: Mutex::new(None),
            stop: AtomicBool::new(false),
            keys,
            key: Mutex::new(None),
            ticket: Mutex::new(None),
            pairing: Mutex::new(None),
            pair_note: Mutex::new(String::new()),
            pair_tried: AtomicBool::new(false),
            reattach: AtomicBool::new(false),
            target: Mutex::new(None),
            current: Mutex::new(None),
            held: AtomicBool::new(false),
            switch: AtomicBool::new(false),
            listed: Mutex::new(Vec::new()),
            summaries: Mutex::new(SummaryCache::new()),
            instance: new_instance(),
            epochs: std::sync::atomic::AtomicU64::new(0),
            app_path: Mutex::new(None),
            sink: Mutex::new(None),
            redo: AtomicBool::new(false),
        })
    }

    /// Give the bridge the ticket a terminal handed this app (spec 120 §2 item 3). It is used once, at the next attach.
    pub fn offer_ticket(&self, ticket: Option<String>) {
        if let Some(t) = ticket.filter(|t| key::is_ticket(t)) {
            *self.ticket.lock().unwrap() = Some(t);
        }
    }

    pub fn conn(&self) -> Conn {
        self.conn.lock().unwrap().clone()
    }

    pub fn info(&self) -> Value {
        self.info.lock().unwrap().clone()
    }

    /// Attach to nothing until `attach_to` names a daemon (the start screen is showing).
    pub fn hold(&self) {
        self.held.store(true, Ordering::SeqCst);
    }

    pub fn held(&self) -> bool {
        self.held.load(Ordering::SeqCst)
    }

    /// The hash of the daemon the bridge is attached to or looking for, when it has one.
    pub fn current(&self) -> Option<String> {
        let sock = self.current.lock().unwrap().clone()?;
        sock.file_name()?.to_str()?.strip_suffix(".narrator.sock").filter(|h| locate::is_hash(h)).map(String::from)
    }

    /// The daemons of `home` (spec 130 §3.1), with a summary for each running one when `summaries` is asked for (§3.3: no
    /// daemon is read more than once in five seconds). What this returns is the list `attach_to` is held to.
    pub fn daemons(&self, home: &Path, summaries: bool) -> Vec<Found> {
        let mut found = locate::discover(home);
        if summaries {
            locate::add_summaries(&mut found, &mut self.summaries.lock().unwrap());
        }
        *self.listed.lock().unwrap() = found.clone();
        found
    }

    /// The list of workspaces (spec 136 §3.4): the daemons as [`Bridge::daemons`] finds them (and remembers, so a running one can be
    /// attached to), merged with the folders of `<home>/workspaces/`. Reads files and sockets; starts nothing.
    pub fn workspaces(&self, home: &Path, summaries: bool) -> locate::WorkspaceList {
        let found = self.daemons(home, summaries);
        let uid = locate::operator_uid(home);
        match uid {
            Some(uid) => locate::workspaces_from(home, locate::default_home().as_deref(), uid, &found),
            None => locate::WorkspaceList { home: home.to_string_lossy().into_owned(), workspaces: Vec::new(), not_shown: 0, overflow: None },
        }
    }

    /// Point the bridge at a daemon of the last list and attach again (spec 130 §3.2). A hash that is not in that list, or
    /// names a daemon that is not running, is refused and nothing changes. `info_for` makes what the window is told about
    /// the daemon (`locate::info_for`); it is not called for a refused hash.
    pub fn attach_to(&self, hash: &str, info_for: impl FnOnce(&Found) -> Value) -> Result<(), String> {
        let found = self.listed.lock().unwrap().iter().find(|f| f.hash == hash).cloned().ok_or("that is not a daemon in the list this window was given")?;
        if !found.answers {
            return Err("that daemon is not running; start it in a terminal".into());
        }
        *self.target.lock().unwrap() = Some((info_for(&found), found.narrator_socket.clone()));
        // A key paired with one daemon is refused by another (spec 130 §3.2): what was learned about it is not carried over.
        *self.key.lock().unwrap() = None;
        *self.calls.lock().unwrap() = None;
        *self.app_path.lock().unwrap() = None;
        *self.pairing.lock().unwrap() = None;
        self.pair_note.lock().unwrap().clear();
        self.pair_tried.store(false, Ordering::SeqCst);
        self.held.store(false, Ordering::SeqCst);
        self.switch.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// Stop on a workspace this window is not attached to (spec 138b §2.5 H4, AC-19): a running daemon of the last list, named by
    /// its hash. A short-lived connection to that daemon's app socket proves the home's key with a plain `app.hello` (no `driver`, so
    /// no seat is claimed), sends `app.daemon_stop {}` and nothing else, and is closed when this returns. Refused, with nothing sent,
    /// for a hash not in the list, a daemon that is not running, the one this window is attached to (its Stop workspace is on the
    /// session it has), with no key, and when the key does not hold `control` there (the grants that daemon's hello gave). The
    /// confirmation naming the running tasks (OD-5) is the window's, before this is called. Not a bound act (§3: stops or narrows),
    /// so no nonce; the daemon reads the key's grants again at the call.
    pub fn stop_elsewhere(&self, hash: &str) -> Result<Value, String> {
        let found = self.listed.lock().unwrap().iter().find(|f| f.hash == hash).cloned().ok_or("that is not a workspace in the list this window was given")?;
        if found.state != locate::State::Running || !found.answers {
            return Err("that workspace's daemon is not running".into());
        }
        if self.current().as_deref() == Some(hash) {
            return Err("this window is attached to that workspace: use Stop workspace".into());
        }
        let key = self.home_key().ok_or(NOT_PAIRED_TO_ASK)?;
        let (mut c, hello) = Client::attach_app(&found.app_socket, &self.version, &key).map_err(|e| format!("that workspace's daemon did not take this app's key ({e})"))?;
        if !hello.grants.iter().any(|g| g == "control") {
            return Err(format!("this app's key does not hold `control` there: {}", grant_words(&key.name, "control")));
        }
        c.set_read_timeout(Some(CALL_TIMEOUT));
        c.call(Method::DaemonStop, json!({})).map_err(|e| e.to_string())
        // `c` is dropped here: the connection closes.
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

    /// One allowed read. A refusal from the daemon is an error the window shows; a lost connection also drops the call
    /// connection, and the event loop notices the same loss and re-attaches.
    pub fn call(&self, method: Method, params: Value) -> Result<Value, String> {
        self.call_err(method, params).map_err(|e| e.to_string())
    }

    /// [`Bridge::call`], keeping the daemon's error whole (its code and data), for the seat's refusals.
    fn call_err(&self, method: Method, params: Value) -> Result<Value, Error> {
        let mut guard = self.calls.lock().unwrap();
        let client = guard.as_mut().ok_or_else(|| Error::Protocol("not connected to the daemon".to_string()))?;
        match client.call(method, params) {
            Ok(v) => Ok(v),
            Err(e) => {
                if e.is_disconnect() {
                    *guard = None;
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
            Method::SeatRelease => self.release(),
            m if Method::SEATED.contains(&m) => self.seated(m, params),
            _ => self.call(method, params),
        }
    }

    /// Claim the driver seat (spec 138a §2.5, slice D2): a new connection to the app socket whose signed `app.hello` carries
    /// `driver` with this process's instance id, and `take` when `take` is set. Called from the window on the operator's act
    /// alone (OD-6): "Drive here", sending a turn without the seat, or "Take over" (the only call with `take`). The bridge never
    /// calls it itself: not on attaching, not on a reconnect, not in reply to `driver_seat_required` or any other refusal. One
    /// call sends one `app.hello` and is never retried. With the seat, the new connection replaces the calls connection, so the
    /// seat lasts until the app quits, the operator releases it, or a console takes it.
    pub fn drive(&self, take: bool) -> Result<Conn, String> {
        let conn = self.conn();
        let Some(name) = conn.paired.clone().filter(|_| conn.connected) else { return Err(NOT_PAIRED_TO_ASK.into()) };
        if !conn.grants.iter().any(|g| g == "control") {
            return Err(format!("this app's key does not hold `control`: {}", grant_words(&name, "control")));
        }
        if !take && conn.seat.as_ref().is_some_and(|s| s.state == "driving") {
            return Ok(conn);
        }
        let app = self.app_path.lock().unwrap().clone().ok_or("this window is not attached on the daemon's app socket")?;
        let key = match self.key.lock().unwrap().clone() {
            Some(Ok(Some(k))) => k,
            _ => return Err(NOT_PAIRED_TO_ASK.into()),
        };
        let claimed = Client::knock(&app).and_then(|(mut c, challenge)| c.prove_driving(&key, &challenge, &app, &self.version, &self.instance, take).map(|(hello, _)| (c, hello)));
        match claimed {
            Ok((calls, hello)) => {
                calls.set_read_timeout(Some(CALL_TIMEOUT));
                *self.calls.lock().unwrap() = Some(calls);
                self.set_seat(Some(Seat::driving()), Some(hello));
                Ok(self.conn())
            }
            Err(Error::Rpc { code: DRIVER_SEAT_HELD, data, .. }) => {
                self.set_seat(Some(Seat::held(&data)), None);
                Err("someone else holds the driver seat".into())
            }
            Err(Error::Rpc { code: DRIVER_SEAT_LOST, .. }) => {
                self.set_seat(Some(Seat::lost()), None);
                Err("someone else took the driver seat".into())
            }
            Err(Error::Rpc { code: DRIVER_NOT_ALLOWED, .. }) => Err(format!("this app's key does not hold `control`: {}", grant_words(&name, "control"))),
            Err(e) => Err(format!("the driver seat could not be claimed: {e}")),
        }
    }

    /// Send a turn (`app.task_submit`, spec 138a §2.5 item 5) on the connection that holds the seat. Without the seat it is not sent:
    /// the window claims it first, on the operator's act. A refusal changes the seat's state and claims nothing: `driver_seat_lost`
    /// or a closed connection is a seat a console took; `driver_seat_held` names the holder; `driver_seat_required` leaves the window
    /// reading (never a cue to claim, OD-6). A refusal for want of `control` (P3-5: the grant was taken at another daemon of the home)
    /// gives the seat back by closing the connection that holds it.
    fn seated(&self, method: Method, params: Value) -> Result<Value, String> {
        if !self.conn().seat.as_ref().is_some_and(|s| s.state == "driving") {
            return Err(if method == Method::TaskSubmit { "this app does not hold the driver seat: press Drive here, or send the turn from the composer" } else { "this app does not hold the driver seat: press Drive here in the Work view first" }.into());
        }
        match self.call_err(method, params) {
            Ok(v) => Ok(v),
            Err(e) => {
                let text = e.to_string();
                match &e {
                    Error::Rpc { code: DRIVER_SEAT_LOST, .. } => self.drop_seat(Some(Seat::lost())),
                    Error::Rpc { code: DRIVER_SEAT_HELD, data, .. } => self.drop_seat(Some(Seat::held(data))),
                    Error::Rpc { code: DRIVER_SEAT_REQUIRED, .. } => self.drop_seat(None),
                    // A refusal of the grant drops the seat only when the grant refused is `control`, the seat's own (red-team read of
                    // #1068): a key without `review` keeps the seat it holds.
                    Error::Rpc { code: FORBIDDEN, .. } if method.grant() == "control" => self.drop_seat(None),
                    e if e.is_disconnect() => self.drop_seat(Some(Seat::lost())),
                    _ => {}
                }
                Err(text)
            }
        }
    }

    /// Give the seat back (`app.seat_release`, spec 138a §2.5 item 6): the connection stays open as a reader.
    fn release(&self) -> Result<Value, String> {
        if self.conn().seat.as_ref().is_none_or(|s| s.state != "driving") {
            self.set_seat(None, None);
            return Ok(json!({ "released": false }));
        }
        let r = self.call_err(Method::SeatRelease, json!({}));
        match r {
            Ok(v) => {
                self.set_seat(None, None);
                Ok(v)
            }
            Err(e) => {
                // Whatever the daemon said, this window no longer counts on the seat: the connection that held it is closed.
                self.drop_seat(None);
                Err(e.to_string())
            }
        }
    }

    /// The seat is gone from this window: close the connection that held it, open a reading one in its place, and say so.
    fn drop_seat(&self, seat: Option<Seat>) {
        let reader = self.reader();
        let failed = reader.is_none();
        *self.calls.lock().unwrap() = reader;
        if failed {
            self.redo.store(true, Ordering::SeqCst);
        }
        self.set_seat(seat, None);
    }

    /// A new reading connection on the app socket, with the paired key and no `driver`.
    fn reader(&self) -> Option<Client> {
        let app = self.app_path.lock().unwrap().clone()?;
        let key = match self.key.lock().unwrap().clone() {
            Some(Ok(Some(k))) => k,
            _ => return None,
        };
        let (c, _) = Client::attach_app(&app, &self.version, &key).ok()?;
        c.set_read_timeout(Some(CALL_TIMEOUT));
        Some(c)
    }

    /// Change the seat on the connection's state (and the grants, when a claim read them), and tell the window.
    fn set_seat(&self, seat: Option<Seat>, hello: Option<Hello>) {
        let mut c = self.conn();
        if !c.connected || c.paired.is_none() {
            return;
        }
        c.seat = seat;
        if let Some(h) = hello {
            c.grants = h.grants;
            c.methods = window_names(h.methods);
        }
        let sink = self.sink.lock().unwrap().clone();
        match sink {
            Some(sink) => self.say(sink.as_ref(), c),
            None => *self.conn.lock().unwrap() = c,
        }
    }

    /// While this window holds the seat, whether the daemon closed the connection that holds it (a console took it): then the
    /// seat is lost, and a reading connection takes its place. Looked at by the pump between notifications; a call in progress
    /// holds the connection, and is left alone.
    fn watch_seat(&self) {
        if !self.conn().seat.as_ref().is_some_and(|s| s.state == "driving") {
            return;
        }
        let gone = match self.calls.try_lock() {
            Ok(mut g) => match g.as_mut() {
                Some(c) => c.gone(CALL_TIMEOUT),
                None => true,
            },
            Err(_) => false,
        };
        if gone {
            self.drop_seat(Some(Seat::lost()));
        }
    }

    fn set_conn(&self, sink: &dyn Sink, connected: bool, detail: &str) {
        self.say(sink, Conn { connected, detail: detail.to_string(), paired: None, grants: Vec::new(), methods: None, unpaired_because: String::new(), pair_code: None, seat: None, epoch: 0 });
    }

    fn say(&self, sink: &dyn Sink, mut c: Conn) {
        // A window that is reading while a request waits for its code (or after one ran out) says so.
        if c.connected && c.paired.is_none() {
            c.pair_code = self.pairing.lock().unwrap().clone();
            if c.unpaired_because.is_empty() {
                c.unpaired_because = self.pair_note.lock().unwrap().clone();
            }
        }
        let changed = {
            let mut cur = self.conn.lock().unwrap();
            let changed = *cur != c;
            *cur = c.clone();
            changed
        };
        if changed {
            sink.conn(&c);
        }
    }

    /// Attach: on the app socket with the paired key when there is one (or a ticket to pair with), otherwise, and whenever
    /// that does not open a session, on the narrator socket to read. Returns the event connection and what to tell the window.
    fn attach(&self, narrator: &Path, app: Option<&Path>) -> Result<(Client, Conn), Error> {
        let mut why_not_paired = String::new();
        *self.app_path.lock().unwrap() = None;
        if let (Some(app), Some(keys)) = (app, self.keys.as_deref()) {
            match self.attach_paired(app, keys) {
                Ok(Some((events, name, hello))) => {
                    let detail = format!("Connected to the daemon, paired as {name}");
                    return Ok((events, Conn { connected: true, detail, paired: Some(name), grants: hello.grants, methods: window_names(hello.methods), unpaired_because: String::new(), pair_code: None, seat: None, epoch: 0 }));
                }
                Ok(None) => {}
                Err(why) => why_not_paired = why,
            }
        }
        let calls = Client::attach(narrator, &self.version)?;
        calls.set_read_timeout(Some(CALL_TIMEOUT));
        let mut events = Client::attach(narrator, &self.version)?;
        events.call(Method::Subscribe, json!({}))?;
        *self.calls.lock().unwrap() = Some(calls);
        let detail = if why_not_paired.is_empty() { "Connected to the daemon, read-only".to_string() } else { format!("Connected to the daemon, read-only ({why_not_paired})") };
        Ok((events, Conn { connected: true, detail, paired: None, grants: Vec::new(), methods: None, unpaired_because: why_not_paired, pair_code: None, seat: None, epoch: 0 }))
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
        let Some(keys) = self.keys.as_deref() else { return };
        let Ok(seed) = key::new_seed() else { return end("the app could not make a key to ask with") };
        let asked = Client::knock(app).and_then(|(mut c, _)| {
            let asked = c.pair_request(&key::public_hex(&seed), &self.version)?;
            Ok((c, asked))
        });
        let (mut c, asked) = match asked {
            Ok(x) => x,
            Err(Error::Rpc { message, .. }) => return end(&format!("the daemon would not take a pairing request ({message}); `delphi app` in a terminal pairs this app")),
            Err(_) => return end("the daemon would not take a pairing request; `delphi app` in a terminal pairs this app"),
        };
        *self.pairing.lock().unwrap() = Some(asked.code.clone());
        self.say(sink, self.conn());
        c.set_read_timeout(Some(Duration::from_secs(1)));
        let until = std::time::Instant::now() + Duration::from_secs(asked.expires_in + 10);
        let outcome = loop {
            if self.stop.load(Ordering::SeqCst) || self.switch.load(Ordering::SeqCst) {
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
        let Some(key) = AppKey::new(&asked.name, seed) else { return end("the daemon approved a key this app cannot use") };
        if let Err(why) = keys.save(&key) {
            return end(&format!("approved as {}, but the key could not be kept ({why}); `delphi app revoke {}` removes it", asked.name, asked.name));
        }
        *self.key.lock().unwrap() = Some(Ok(Some(key)));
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
            Error::Closed => "the daemon closed the app socket; it does for a minute after five refusals".to_string(),
            Error::Io(_) => "the daemon's app socket did not answer".to_string(),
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
                let key = AppKey::new(&name, seed).ok_or("not paired: the daemon did not name the key")?;
                if stored.as_ref().is_none_or(|k| k.name != key.name) {
                    // A key that cannot be kept is not used: the daemon's record of it is left for the operator to remove.
                    keys.save(&key).map_err(|why| format!("paired as {name}, but the key could not be kept ({why}); `delphi app revoke {name}` removes it"))?;
                    *self.key.lock().unwrap() = Some(Ok(Some(key.clone())));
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
        *self.calls.lock().unwrap() = Some(calls);
        // A session opens as a reader: no `driver`, here or on any reconnect (spec 138a §2.5 item 3, OD-6).
        *self.app_path.lock().unwrap() = Some(app.to_path_buf());
        Ok(Some((events, key.name, hello)))
    }

    /// Read notifications until the connection is lost. Events that arrive close together go to the window as one batch.
    fn pump(&self, events: &mut Client, sink: &dyn Sink) -> Error {
        let mut batch: Vec<Value> = Vec::new();
        // The daemon this connection is to: every batch it forwards is tagged with it, so the window can drop one that arrives
        // after it switched away (spec 136 §3.4 item 7).
        let from = self.current().unwrap_or_default();
        loop {
            if self.stop.load(Ordering::SeqCst) || self.switch.load(Ordering::SeqCst) || self.reattach.load(Ordering::SeqCst) || self.redo.swap(false, Ordering::SeqCst) {
                return Error::Closed;
            }
            self.watch_seat();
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

    /// Find the daemon, attach, forward, and when the connection is lost say so and try again, waiting a little longer each
    /// time up to five seconds. Returns only after [`Bridge::stop`].
    pub fn run(self: &Arc<Self>, sink: Arc<dyn Sink>) {
        *self.sink.lock().unwrap() = Some(sink.clone());
        let mut wait = Duration::from_millis(500);
        while !self.stop.load(Ordering::SeqCst) {
            // A choice made from now on is seen by the pump; one made before this line is in `target`.
            self.switch.store(false, Ordering::SeqCst);
            if self.held.load(Ordering::SeqCst) {
                self.set_conn(sink.as_ref(), false, "Choose a daemon to show");
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            let target = self.target.lock().unwrap().clone();
            match target.or_else(|| (self.locate)()) {
                None => self.set_conn(sink.as_ref(), false, "No Delphi home was found on this machine"),
                Some((info, socket)) => {
                    // The app socket is the one `delphi daemon where` named, or the one the app worked out beside the narrator's.
                    let app = crate::locate::app_socket_in(&info);
                    *self.info.lock().unwrap() = info;
                    *self.current.lock().unwrap() = Some(socket.clone());
                    match self.attach(&socket, app.as_deref()) {
                        Ok((mut events, mut conn)) => {
                            wait = Duration::from_millis(500);
                            conn.epoch = self.epochs.fetch_add(1, Ordering::SeqCst) + 1;
                            self.say(sink.as_ref(), conn.clone());
                            self.maybe_ask_to_pair(app.as_deref(), &conn, &sink);
                            let lost = self.pump(&mut events, sink.as_ref());
                            *self.calls.lock().unwrap() = None;
                            if self.reattach.swap(false, Ordering::SeqCst) {
                                self.set_conn(sink.as_ref(), false, "Approved; attaching with the new key");
                                wait = Duration::from_millis(500);
                                continue;
                            }
                            if self.switch.load(Ordering::SeqCst) {
                                self.set_conn(sink.as_ref(), false, "Switching to another daemon");
                                wait = Duration::from_millis(500);
                                continue;
                            }
                            self.set_conn(sink.as_ref(), false, &format!("The daemon went away ({lost}); trying again"));
                        }
                        Err(Error::Io(_)) => self.set_conn(sink.as_ref(), false, "No daemon is running"),
                        Err(e) => self.set_conn(sink.as_ref(), false, &format!("Could not attach to the daemon: {e}")),
                    }
                }
            }
            let mut slept = Duration::ZERO;
            while slept < wait && !self.stop.load(Ordering::SeqCst) {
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
        Events(Vec<Value>),
        /// The daemon the next `Events` came from.
        From(String),
        Frame(Value),
        Resync,
    }
    struct Chan(Mutex<mpsc::Sender<Got>>);
    impl Sink for Chan {
        fn conn(&self, c: &Conn) {
            let _ = self.0.lock().unwrap().send(Got::Conn(c.connected, c.detail.clone()));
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
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, "Connected to the daemon, read-only".into()));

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
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(false, _))), Got::Conn(false, "No daemon is running".into()));
        assert!(bridge.call(Method::ObserveState, json!({})).unwrap_err().contains("not connected"));

        // A daemon that closes the event connection after one event: the bridge reports the loss, then attaches again.
        let seen: Seen = Arc::default();
        daemon(&sock, seen.clone(), vec![json!({"jsonrpc": "2.0", "method": "event", "params": {"seq": 7}})], true);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Events(_))), Got::Events(vec![json!({"seq": 7})]));
        let lost = wait_for(&rx, |g| matches!(g, Got::Conn(false, _)));
        assert!(matches!(&lost, Got::Conn(false, d) if d.contains("went away")), "{lost:?}");
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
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
        assert_eq!((Method::NARRATOR.len(), Method::PAIRED_ONLY.len(), Method::SOURCE_READS.len(), Method::REQUESTS.len(), Method::JOBS.len(), Method::CONTROLS.len(), Method::ANSWERS.len(), Method::REVIEWS.len(), Method::ALL.len()), (9, 11, 3, 5, 4, 14, 3, 1, 65));
        // P9 (§18.2) adds `app.research_running` (`OWED_READS`, no topic) and `app.research_cancel`, a request.
        assert_eq!((reads.len(), Method::OWED.len(), Method::PRIVATE.len(), Method::ORG.len()), (37, 7, 6, 1));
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
        // Spec 138b P2: the `review` grant's methods are exactly the daemon's `REVIEW_METHODS`, sent as requests are; each method the daemon
        // refuses without the seat is on the bridge's `SEATED` list, and no other.
        let reviews = grants.lines().find(|l| l.contains("pub const REVIEW_METHODS")).and_then(|l| l.split_once('=')).map(|(_, r)| r.trim().trim_end_matches(';').to_string()).expect("the review list is where it was");
        assert_eq!(reviews, format!("[{}]", Method::REVIEWS.iter().map(|m| format!("\"{}\"", m.name())).collect::<Vec<_>>().join(", ")));
        assert!(grants.contains("Grant { name: \"review\", methods: &REVIEW_METHODS }"), "the `review` grant is that list");
        assert!(Method::REVIEWS.iter().all(|m| m.asks() && m.grant() == "review"));
        let seat = include_str!("../../../crates/delphi-core/src/seat.rs");
        let seat_only = seat.split("pub const SEAT_ONLY").nth(1).and_then(|s| s.split("];").next()).expect("the seat list is where it was");
        for m in Method::ALL {
            assert_eq!(seat_only.contains(&format!("\"{}\"", m.name())), Method::SEATED.contains(&m), "{} and the seat", m.name());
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
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, d) if d.contains("paired as"))), Got::Conn(true, format!("Connected to the daemon, paired as {PAIRED_NAME}")));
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
        assert_eq!(names(&["app.approval_resolve", "app.task_cancel", "app.daemon_stop", "app.task_submit", "app.seat_release", "app.research_ask", "app.update_apply"]), Some(["answer", "task.cancel", "daemon.stop", "task.submit", "seat.release", "research.ask", "update.apply"].map(String::from).to_vec()));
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
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, format!("Connected to the daemon, paired as {PAIRED_NAME}")));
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
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, format!("Connected to the daemon, paired as {PAIRED_NAME}")));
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
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(true, _))), Got::Conn(true, "Connected to the daemon, read-only".into()));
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
        let first = wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert!(matches!(&first, Got::Conn(true, d) if d.starts_with("Connected to the daemon, read-only (this app's key was refused") && d.contains("delphi app")), "{first:?}");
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
        assert!(matches!(&said, Got::Conn(true, d) if d.contains("read-only") && d.contains("the pairing was refused")), "{said:?}");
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
        let window = json!({"topic_id": "tides-0123abcd", "section": "why-twice-a-day", "note": "in winter", "question": "why twice?", "follows": "tides-0123abcd", "slug": "tides", "claim": "c-1", "query": "free text", "text": "a page's words"});
        let mut sent = Vec::new();
        // Spec 138b §18.2 P9: a research question and a continue need the seat; without it the bridge sends neither.
        for what in ["research.continue", "research.ask"] {
            let (method, params) = crate::ask::request(what, &window).unwrap();
            assert!(bridge.request(method, params).unwrap_err().contains("driver seat"), "{what}");
        }
        for what in ["page.rebuild", "page.dispute"] {
            let (method, params) = crate::ask::request(what, &window).unwrap();
            assert_eq!(bridge.request(method, params.clone()).unwrap(), json!({"echo": method.name()}));
            sent.push((method.name().to_string(), params));
        }
        let on_wire: Vec<(String, Value)> = app.seen.lock().unwrap()[3..].iter().map(|r| (r["method"].as_str().unwrap().to_string(), r["params"].clone())).collect();
        assert_eq!(on_wire, sent);
        assert_eq!(on_wire.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>(), ["app.page_rebuild", "app.page_dispute"]);
        // Spec 138b §18.2 P9: the cancel goes as the run's id alone.
        let (m, p) = crate::ask::request("research.cancel", &json!({"run_id": "r-c1a2b-0", "topic": "free text"})).unwrap();
        assert_eq!((bridge.request(m, p).unwrap(), app.seen.lock().unwrap().last().unwrap()["params"].clone()), (json!({"echo": "app.research_cancel"}), json!({"run_id": "r-c1a2b-0"})));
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
        assert_eq!(wait_for(&rx, |g| matches!(g, Got::Conn(..))), Got::Conn(false, "Choose a daemon to show".into()));

        let never = |_: &Found| -> Value { panic!("a refused hash is not resolved") };
        let nothing_changed = |bridge: &Bridge| {
            assert!(bridge.held() && bridge.target.lock().unwrap().is_none() && bridge.current().is_none());
            // Listing a daemon says hello to it and nothing more: no connection to B or D has subscribed or read.
            assert!(seen_first.lock().unwrap().is_empty());
            for seen in [&seen_b, &seen_d] {
                assert!(seen.lock().unwrap().iter().all(|r| matches!(r["method"].as_str(), Some("auth.issue" | "hello"))), "{:?}", seen.lock().unwrap());
            }
        };
        // Before any list, after one for a hash that is not in it, for one that is not a hash at all, and for a stopped daemon.
        assert!(bridge.attach_to(b, never).is_err());
        nothing_changed(&bridge);
        let listed = bridge.daemons(home, false);
        let states: Vec<(&str, bool)> = listed.iter().map(|f| (f.hash.as_str(), f.answers)).collect();
        assert_eq!(states, vec![(b, true), (d, true), (c, false)], "{states:?}");
        for refused in ["aaaaaaaaaaaa", "../etc/passwd", "", "BBBBBBBBBBBB", c] {
            assert!(bridge.attach_to(refused, never).is_err(), "{refused}");
        }
        nothing_changed(&bridge);
        assert_eq!(bridge.attach_to(c, never).unwrap_err(), "that daemon is not running; start it in a terminal");

        // A daemon of the list: attached, with what the window is told about it.
        bridge.attach_to(b, |f| json!({"roles": {}, "workspace_name": "beta", "narrator_socket": f.narrator_socket})).unwrap();
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert!(!bridge.held());
        assert_eq!(bridge.current().as_deref(), Some(b));
        assert_eq!(bridge.info()["workspace_name"], "beta");
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));
        assert!(seen_first.lock().unwrap().is_empty(), "the locator's daemon was never contacted");
        assert!(seen_b.lock().unwrap().iter().any(|r| r["method"] == "events.subscribe") && !seen_d.lock().unwrap().iter().any(|r| r["method"] == "events.subscribe"));

        // Another one: the connection to B is dropped and the bridge attaches to D, whose connection answers the next read.
        bridge.daemons(home, false);
        bridge.attach_to(d, |f| json!({"roles": {}, "workspace_name": "delta", "narrator_socket": f.narrator_socket})).unwrap();
        wait_for(&rx, |g| *g == Got::Conn(false, "Switching to another daemon".into()));
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        assert_eq!(bridge.current().as_deref(), Some(d));
        assert_eq!(bridge.info()["workspace_name"], "delta");
        let on_b = seen_b.lock().unwrap().len();
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));
        assert!(seen_d.lock().unwrap().iter().any(|r| r["method"] == "session.ping"));
        assert_eq!(seen_b.lock().unwrap().len(), on_b);
        bridge.stop();
    }

    // ── Spec 138a D2: the driver seat from the app's side. ─────────────────────────────────────────────────────────────

    /// The seat as a test daemon keeps it, after D1's server: who holds it (a connection of this socket, or a console's terminal),
    /// every connection's stream (so a take can close the holder's), and switches for the refusals a test wants.
    #[derive(Default)]
    struct SeatState {
        /// `(connection, holder's tty)`; a console's connection is `usize::MAX`.
        holder: Option<(usize, String)>,
        streams: Vec<(usize, UnixStream)>,
        /// Every `app.task_submit` is refused for want of `control` (P3-5: the grant was taken at another daemon of the home).
        no_control: bool,
    }

    struct SeatSocket {
        seen: Seen,
        state: Arc<Mutex<SeatState>>,
    }

    impl SeatSocket {
        /// A console takes the seat (`delphi --take`): the daemon closes the connection that held it (spec 138a §2.5 item 3).
        fn console_takes(&self) {
            let mut st = self.state.lock().unwrap();
            let was = st.holder.replace((usize::MAX, "ttys009".into())).map(|(n, _)| n);
            if let Some(n) = was {
                st.streams.iter().filter(|(m, _)| *m == n).for_each(|(_, s)| { let _ = s.shutdown(std::net::Shutdown::Both); });
            }
        }
        /// The seat is free and nobody was told: the next submit from a connection that held it is `driver_seat_required`.
        fn forget(&self) {
            self.state.lock().unwrap().holder = None;
        }
        /// Every connection closes, as when the daemon restarts or the machine wakes from sleep: the seat is freed.
        fn close_all(&self) {
            let mut st = self.state.lock().unwrap();
            st.holder = None;
            st.streams.iter().for_each(|(_, s)| { let _ = s.shutdown(std::net::Shutdown::Both); });
        }
        fn hellos(&self) -> Vec<Value> {
            self.seen.lock().unwrap().iter().filter(|r| r["method"] == "app.hello").map(|r| r["params"].clone()).collect()
        }
        fn claims(&self) -> Vec<Value> {
            self.hellos().into_iter().filter_map(|p| p.get("driver").cloned()).collect()
        }
        fn count(&self, method: &str) -> usize {
            self.seen.lock().unwrap().iter().filter(|r| r["method"] == method).count()
        }
    }

    /// The daemon's app socket as D1 serves it, for the seat: a challenge, then `app.hello` from the paired key (a reader, or with
    /// `driver` a claim that is admitted, refused `driver_seat_held` naming the holder, or with `take` admitted whoever holds it,
    /// closing the holder's connection); `app.task_submit` from the holder's connection, else `driver_seat_held` or
    /// `driver_seat_required`; `app.seat_release`. The key's signature is not checked here: `app_socket` above does that.
    fn seat_socket(path: &Path) -> SeatSocket {
        let listener = UnixListener::bind(path).unwrap();
        let (seen, state): (Seen, Arc<Mutex<SeatState>>) = (Arc::default(), Arc::default());
        let out = SeatSocket { seen: seen.clone(), state: state.clone() };
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().flatten().enumerate() {
                let (seen, state) = (seen.clone(), state.clone());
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
                            "app.hello" if !proved && p["name"] == PAIRED_NAME => {
                                let mut result = json!({"protocol_version": 1, "binary_version": "test", "scope": "app", "pid": 1, "name": PAIRED_NAME, "grants": ["read", "request", "control"]});
                                if let Some(d) = p.get("driver") {
                                    let mut st = state.lock().unwrap();
                                    match st.holder.clone() {
                                        Some((_, tty)) if d["take"] != true => {
                                            let _ = writeln!(out, "{}", err(-32010, "driver_seat_held", json!({"pid": 77, "tty": tty, "since": "2026-12-05T09:14:00Z"})));
                                            return;
                                        }
                                        was => {
                                            if let Some((m, _)) = was {
                                                st.streams.iter().filter(|(k, _)| *k == m).for_each(|(_, s)| { let _ = s.shutdown(std::net::Shutdown::Both); });
                                            }
                                            st.holder = Some((n, format!("app:{PAIRED_NAME}")));
                                            result["seat"] = json!({"instance": d["instance"], "generation": n});
                                        }
                                    }
                                }
                                proved = true;
                                json!({"jsonrpc": "2.0", "id": id, "result": result})
                            }
                            _ if !proved => return,
                            "app.task_submit" => {
                                let st = state.lock().unwrap();
                                match st.holder.clone() {
                                    _ if st.no_control => err(-32001, "the key does not hold `control`", Value::Null),
                                    Some((m, _)) if m == n => json!({"jsonrpc": "2.0", "id": id, "result": {"task_id": "t_1"}}),
                                    Some((_, tty)) => err(-32010, "driver_seat_held", json!({"pid": 77, "tty": tty, "since": "2026-12-05T09:14:00Z"})),
                                    None => err(-32013, "driver_seat_required", json!({})),
                                }
                            }
                            "app.seat_release" => {
                                let mut st = state.lock().unwrap();
                                let mine = st.holder.as_ref().is_some_and(|(m, _)| *m == n);
                                if mine {
                                    st.holder = None;
                                }
                                json!({"jsonrpc": "2.0", "id": id, "result": {"released": mine}})
                            }
                            m => json!({"jsonrpc": "2.0", "id": id, "result": {"echo": m}}),
                        };
                        if writeln!(out, "{reply}").is_err() {
                            return;
                        }
                    }
                    // The connection closed: a seat it held is free (136 §3.2 item 4).
                    let mut st = state.lock().unwrap();
                    if st.holder.as_ref().is_some_and(|(m, _)| *m == n) {
                        st.holder = None;
                    }
                });
            }
        });
        out
    }

    fn until(what: impl Fn() -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while !what() {
            assert!(std::time::Instant::now() < end, "not within ten seconds");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn seat_of(b: &Bridge) -> Option<(&'static str, String, String)> {
        b.conn().seat.map(|s| (s.state, s.holder, s.since))
    }

    /// A paired bridge with `control`, attached to a [`seat_socket`].
    fn seat_bridge(t: &Path, name: &str) -> (Arc<Bridge>, mpsc::Receiver<Got>, SeatSocket) {
        let (home, nsock, asock) = (t.join(format!("{name}-home")), t.join(format!("{name}-n.sock")), t.join(format!("{name}-a.sock")));
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, [9u8; 32]).unwrap()).unwrap();
        daemon(&nsock, Arc::default(), vec![], false);
        let app = seat_socket(&asock);
        let (bridge, rx) = start_with_keys(&home, nsock, &asock, None);
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        (bridge, rx, app)
    }

    /// Spec 138b §18.2 P9 (red-team read of #1165), at the transport boundary: the window's request as `app/src/research.ts` builds it
    /// (`{what, arg}`, serialised as `invoke` hands it over) goes through `ask::request` and the bridge to the app socket, and the frame
    /// the daemon reads is `app.research_ask` with `{topic}` alone, on the connection that holds the seat; a Cancel is
    /// `app.research_cancel` with `{run_id}` alone. A mixed form reaches no socket.
    #[test]
    fn spec_138b_p9_ask_and_cancel_reach_the_socket_as_the_daemon_reads_them() {
        let t = tempfile::tempdir().unwrap();
        let (bridge, _rx, app) = seat_bridge(t.path(), "p9");
        bridge.drive(false).unwrap();
        let holder = app.state.lock().unwrap().holder.clone().map(|(n, _)| n);
        let send = |window: &str| -> Result<Value, String> {
            let w: Value = serde_json::from_str(window).unwrap();
            let (method, params) = crate::ask::request(w["what"].as_str().unwrap(), &w["arg"]).ok_or("not a request")?;
            bridge.request(method, params)
        };
        let last = || app.seen.lock().unwrap().last().cloned().unwrap();
        assert_eq!(send(r#"{"what":"research.ask","arg":{"topic":"why do  tides\nlag?"}}"#).unwrap(), json!({"echo": "app.research_ask"}));
        let frame = last();
        assert_eq!((frame["jsonrpc"].as_str(), frame["method"].as_str(), frame["params"].clone()), (Some("2.0"), Some("app.research_ask"), json!({"topic": "why do tides lag?"})));
        assert_eq!(app.state.lock().unwrap().holder.clone().map(|(n, _)| n), holder, "sent while the seat is held, on its connection");
        assert_eq!(send(r#"{"what":"research.cancel","arg":{"run_id":"r-c1a2b-0"}}"#).unwrap(), json!({"echo": "app.research_cancel"}));
        let frame = last();
        assert_eq!((frame["method"].as_str(), frame["params"].clone()), (Some("app.research_cancel"), json!({"run_id": "r-c1a2b-0"})));
        let before = app.seen.lock().unwrap().len();
        for mixed in [r#"{"what":"research.ask","arg":{"topic":"why","follows":"tides-0123abcd"}}"#, r#"{"what":"research.ask","arg":{"topic":"why","question":"why"}}"#] {
            assert!(send(mixed).is_err(), "{mixed}");
        }
        assert_eq!(app.seen.lock().unwrap().len(), before, "a mixed form reaches no socket");
        bridge.stop();
    }

    /// Spec 138a AC-10 (the app's half, D2): the bridge sends no `driver` on opening or on a reconnect; the operator's "Drive here"
    /// claims with this process's instance id and no `take`; a console's take closes the app's connection and the seat is shown lost,
    /// with no claim sent in reply; "Take over" sends `take` once; after the daemon goes away and comes back (as after sleep or a
    /// restart) nothing is claimed until the operator acts again; `app.seat_release` gives the seat back.
    #[test]
    fn spec_138a_ac_10_the_app_claims_only_on_the_operators_act_and_take_over_sends_take_once() {
        let t = tempfile::tempdir().unwrap();
        let (bridge, rx, app) = seat_bridge(t.path(), "a");
        // Opening: two signed hellos (calls and events), neither carrying `driver`; the window reads.
        assert_eq!(app.hellos().len(), 2);
        assert!(app.claims().is_empty(), "{:?}", app.hellos());
        assert_eq!(seat_of(&bridge), None);
        // A turn without the seat is not sent: the window claims first, on the operator's act.
        assert!(bridge.request(Method::TaskSubmit, json!({"target": "scout", "prompt": "x"})).unwrap_err().contains("does not hold the driver seat"));
        assert_eq!(app.count("app.task_submit"), 0);
        assert!(app.claims().is_empty());

        // "Drive here": one claim, with a 32-hex instance and no `take`; the turn then goes on the connection that holds the seat.
        let c = bridge.drive(false).unwrap();
        assert_eq!(c.seat.as_ref().map(|s| s.state), Some("driving"));
        let claims = app.claims();
        assert_eq!(claims.len(), 1);
        let instance = claims[0]["instance"].as_str().unwrap().to_string();
        assert!(instance.len() == 32 && instance.bytes().all(|b| b.is_ascii_hexdigit()) && claims[0].get("take").is_none(), "{claims:?}");
        assert!(!instance.contains(PAIRED_NAME));
        assert_eq!(bridge.request(Method::TaskSubmit, json!({"target": "scout", "prompt": "look"})).unwrap(), json!({"task_id": "t_1"}));
        // Drive here again while driving claims nothing more.
        bridge.drive(false).unwrap();
        assert_eq!(app.claims().len(), 1);

        // A console takes it: the daemon closes the app's connection; the bridge sees it, shows the seat lost and claims nothing.
        app.console_takes();
        until(|| seat_of(&bridge).is_some_and(|s| s.0 == "lost"));
        assert_eq!(app.claims().len(), 1, "a lost seat is never claimed back by the bridge");
        assert!(bridge.request(Method::TaskSubmit, json!({"target": "scout", "prompt": "again"})).is_err());
        assert_eq!(app.count("app.task_submit"), 1);
        // The window still reads, on a new reading connection.
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));

        // "Take over": exactly one hello with `take`, the same instance; the seat is the app's again.
        assert_eq!(bridge.drive(true).unwrap().seat.map(|s| s.state), Some("driving"));
        let claims = app.claims();
        assert_eq!(claims.iter().filter(|d| d["take"] == true).count(), 1, "{claims:?}");
        assert_eq!(claims.len(), 2);
        assert!(claims.iter().all(|d| d["instance"] == instance.as_str()));

        // Release: `app.seat_release` on the holding connection; the window reads on.
        assert_eq!(bridge.request(Method::SeatRelease, json!({})).unwrap(), json!({"released": true}));
        assert_eq!(seat_of(&bridge), None);
        assert!(app.state.lock().unwrap().holder.is_none());

        // Drive again, then the daemon closes every connection (a restart, or the machine slept): the bridge attaches again as a
        // reader and sends no `driver` until the operator acts.
        bridge.drive(false).unwrap();
        let before = app.claims().len();
        app.close_all();
        wait_for(&rx, |g| matches!(g, Got::Conn(false, _)));
        wait_for(&rx, |g| matches!(g, Got::Conn(true, _)));
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(app.claims().len(), before, "no claim on a reconnect");
        assert!(app.hellos().len() >= 2 + 2 + 2, "{:?}", app.hellos());
        assert_eq!(seat_of(&bridge), None);
        bridge.stop();
    }

    /// Spec 138a §2.5 App item 2 and D1's notes: a claim refused `driver_seat_held` shows the holder and since, from the refusal,
    /// and is not retried; a turn refused `driver_seat_required` leaves the window reading with no claim sent (OD-6); a turn refused
    /// for want of `control` (P3-5) gives the seat back by closing the connection that held it. Two bridges (two processes) holding the
    /// same key have different instance ids.
    #[test]
    fn spec_138a_ac_10_refusals_are_shown_and_never_answered_with_a_claim() {
        let t = tempfile::tempdir().unwrap();
        let (bridge, _rx, app) = seat_bridge(t.path(), "b");
        app.console_takes();
        assert!(bridge.drive(false).is_err());
        assert_eq!(seat_of(&bridge), Some(("held", "ttys009".to_string(), "2026-12-05T09:14:00Z".to_string())));
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(app.claims().len(), 1, "a refused claim is not retried");
        assert_eq!(app.count("app.task_submit"), 0);

        // The seat is the app's, then the daemon forgets it: the turn is refused `driver_seat_required`, and nothing is claimed.
        app.forget();
        bridge.drive(false).unwrap();
        app.forget();
        let said = bridge.request(Method::TaskSubmit, json!({"target": "scout", "prompt": "x"})).unwrap_err();
        assert!(said.contains("-32013"), "{said}");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(app.claims().len(), 2);
        assert_eq!(seat_of(&bridge), None);

        // P3-5: `control` taken away at another daemon of the home: the turn is refused, and the connection holding the seat is closed.
        bridge.drive(false).unwrap();
        app.state.lock().unwrap().no_control = true;
        assert!(bridge.request(Method::TaskSubmit, json!({"target": "scout", "prompt": "x"})).is_err());
        until(|| app.state.lock().unwrap().holder.is_none());
        assert_eq!(seat_of(&bridge), None);
        assert_eq!(app.claims().len(), 3);
        assert_eq!(bridge.call(Method::Ping, json!({})).unwrap(), json!({"echo": "session.ping"}));
        bridge.stop();

        // A second process with the same key is another holder: its instance is its own.
        let (other, _rx2, app2) = seat_bridge(t.path(), "c");
        other.drive(false).unwrap();
        assert_ne!(app2.claims()[0]["instance"], app.claims()[0]["instance"]);
        assert_ne!(other.instance, bridge.instance);
        other.stop();
    }

    // ── Spec 138b H4: Stop on a workspace the window is not attached to. ─────────────────────────────────────────────────────

    /// A running daemon of the list, as `daemons` would find it, whose app socket is `app`.
    fn running_at(hash: &str, app: &Path) -> Found {
        Found {
            hash: hash.into(), state: locate::State::Running, answers: true, workspace_name: "other".into(), workspace: "/w/other".into(), home: String::new(), version: String::new(),
            pid: 1, started: String::new(), narrator_socket: app.with_extension("narrator"), app_socket: app.to_path_buf(), summary: None, update_available: None, restart_pending: false, started_from: "launchd".into(),
        }
    }

    /// Spec 138b AC-19: Stop on a running workspace the window is not attached to opens one connection to that daemon's app socket,
    /// proves the home's key with a hello that carries no `driver` (no seat is claimed), sends `app.daemon_stop {}` and nothing else,
    /// and closes it. A hash not in the list, one that is not running, the attached one, no key, and a key without `control` there are
    /// refused with nothing sent.
    #[test]
    fn spec_138b_ac_19_stop_elsewhere_sends_daemon_stop_only_and_claims_no_seat() {
        let t = tempfile::tempdir().unwrap();
        let (home, asock) = (t.path().join("home"), t.path().join("other-a.sock"));
        key::FileStore::under(&home).save(&AppKey::new(PAIRED_NAME, [9u8; 32]).unwrap()).unwrap();
        let app = seat_socket(&asock);
        let bridge = Bridge::with_keys("9.9.9", Box::new(|| None), Box::new(key::FileStore::under(&home)));
        let (other, attached, gone) = ("eeeeeeeeeeee", "ffffffffffff", "dddddddddddd");
        let mut stopped = running_at(gone, &t.path().join("gone.sock"));
        stopped.state = locate::State::Stopped;
        stopped.answers = false;

        // Before any list, nothing is reached.
        assert!(bridge.stop_elsewhere(other).is_err());
        *bridge.listed.lock().unwrap() = vec![running_at(other, &asock), running_at(attached, &asock), stopped];
        *bridge.current.lock().unwrap() = Some(PathBuf::from(format!("/run/{attached}.narrator.sock")));
        for refused in ["aaaaaaaaaaaa", "../etc/passwd", "", gone, attached] {
            assert!(bridge.stop_elsewhere(refused).is_err(), "{refused}");
        }
        assert!(app.seen.lock().unwrap().is_empty(), "a refused stop opens no connection");

        // The stop: one hello without `driver`, then `app.daemon_stop` with nothing in it; no seat is held after it.
        assert_eq!(bridge.stop_elsewhere(other).unwrap(), json!({"echo": "app.daemon_stop"}));
        let seen = app.seen.lock().unwrap().clone();
        assert_eq!(seen.iter().map(|r| r["method"].as_str().unwrap()).collect::<Vec<_>>(), ["app.hello", "app.daemon_stop"]);
        assert!(seen[0]["params"].get("driver").is_none(), "{seen:?}");
        assert_eq!(seen[1]["params"], json!({}));
        assert!(app.claims().is_empty() && app.state.lock().unwrap().holder.is_none());
        // The connection is closed once the stop is answered: the daemon's side reads its end.
        let (_, stream) = app.state.lock().unwrap().streams.remove(0);
        // macOS refuses a socket option (EINVAL) once the other end has gone, which is itself the sign; the read below must then end.
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut rest = String::new();
        assert_eq!(std::io::Read::read_to_string(&mut &stream, &mut rest).unwrap(), 0, "{rest}");
        // Nothing of this touched the window's own session: no calls connection, no seat, still attached to the same daemon.
        assert!(bridge.calls.lock().unwrap().is_none() && bridge.conn().seat.is_none());
        assert_eq!(bridge.current().as_deref(), Some(attached));

        // A key without `control` at that daemon: the hello is made, and nothing after it.
        let (lsock, seed) = (t.path().join("low-a.sock"), [9u8; 32]);
        let low = app_socket(&lsock, None, vec![(PAIRED_NAME.to_string(), key::public_hex(&seed))]);
        *bridge.listed.lock().unwrap() = vec![running_at(other, &lsock)];
        assert!(bridge.stop_elsewhere(other).unwrap_err().contains("does not hold `control`"));
        assert_eq!(methods(&low.seen), ["app.hello"]);

        // No key in the home: refused before any connection.
        let bare = Bridge::with_keys("9.9.9", Box::new(|| None), Box::new(key::FileStore::under(&t.path().join("empty"))));
        *bare.listed.lock().unwrap() = vec![running_at(other, &lsock)];
        assert_eq!(bare.stop_elsewhere(other).unwrap_err(), NOT_PAIRED_TO_ASK);
        assert_eq!(methods(&low.seen), ["app.hello"]);
    }
}
