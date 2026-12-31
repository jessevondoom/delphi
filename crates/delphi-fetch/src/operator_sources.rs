//! The operator's own trusted-source file, `$DELPHI_HOME/operator/trusted-sources.toml`, as a live block and through one write path
//! (`specs/098` §20.3 R5-R7, §20.9 P1 1-3).
//!
//! - **The block is read live.** [`fetch_refusal`] rereads the file when it changed (by inode, modification time and size) and is asked
//!   by the daemon's fetcher before every request and every redirect hop ([`crate::fact_fetch`]), so a reject lands on a job already
//!   running. A file that does not parse refuses every source fetch until it is fixed. Corroboration ([`rejects`]) reads the last list
//!   that parsed, so a typo can neither bring a rejected host back nor demote every claim at once.
//! - **The last list that parsed is on disk** (`specs/098` §22.1, amendment 098-A3 Part F): `trusted-sources.last-good.toml`, written
//!   only under the home's lock from bytes read under it ([`standing`]). The host's own `WebFetch` hook falls back on it when the file
//!   is broken ([`host_fetch_refusal_reason`]): it denies only the hosts that list rejected, and every fetch when the snapshot is lost
//!   too or marked stale (`trusted-sources.last-good.stale`, written when a reader could not take the lock). A missing file is an
//!   empty list and leaves the snapshot as it was.
//! - **The boundary.** Only source fetches read the block: the daemon's fetcher and the library's corroboration. git and GitHub, release
//!   downloads and the model providers use other clients and never read this file, so a broken file or a broad reject cannot stop a
//!   merge, an update or a seat (`tests::only_source_fetches_and_corroboration_read_the_block`).
//! - **One write path.** [`apply`] is the only code that writes the file: under the home's lock, read-modify-write with `toml_edit` so
//!   hand edits and comments stay, the result parsed by the same reader the research job uses before it is renamed into place, and one
//!   line appended to `trusted-sources.log.jsonl`. Every change is idempotent, so a retry after a crash between the file and its log
//!   line completes the record. Who may call it is the caller's to check (`specs/098` §20.3 R7): the app's card answer and
//!   `delphi sources` at a terminal.

use crate::research::trusted::{entry_refusal, TrustedList, KINDS};
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub fn file(home: &Path) -> PathBuf {
    home.join("operator").join("trusted-sources.toml")
}

pub fn log_file(home: &Path) -> PathBuf {
    home.join("operator").join("trusted-sources.log.jsonl")
}

fn lock_file(home: &Path) -> PathBuf {
    home.join("operator").join(".trusted-sources.lock")
}

/// The words a refused fetch carries (`Refusal::Blocked`).
pub const REJECTED: &str = "host rejected by the operator";
pub const UNREADABLE: &str = "the operator's source list does not parse";

/// The home of the daemon (or command) in this process, set once at start, which [`crate::fact_fetch::FetchPolicy::default`] reads.
static HOME: OnceLock<PathBuf> = OnceLock::new();

/// Tie this process's fetches to `home`'s operator list. Called by the daemon at start and by a command that fetches; a test sets the
/// home on its policy instead, so tests with homes of their own never share one.
pub fn install(home: &Path) {
    let _ = HOME.set(home.to_path_buf());
}

pub fn installed() -> Option<PathBuf> {
    HOME.get().cloned()
}

/// The last list that parsed, kept on disk (`specs/098` §22.1 item 2): written only under the home's lock, from bytes read under it.
pub fn snapshot_file(home: &Path) -> PathBuf {
    home.join("operator").join("trusted-sources.last-good.toml")
}

/// The marker that says the snapshot may be missing a reject a reader already enforced (`specs/098` §22.1 item 2): written without
/// the lock when a reader could not take it, removed by the next clean refresh under the lock.
pub fn stale_file(home: &Path) -> PathBuf {
    home.join("operator").join("trusted-sources.last-good.stale")
}

/// How long a reader waits for the home's lock before it writes the stale marker instead (`specs/098` §22.1 item 2).
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_millis(750);

/// Why the operator's list cannot be used: it does not parse (with where and why, on one line), or it cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Broken {
    Parse(String),
    Read(String),
}

/// How the operator's list stands for a reader (`specs/098` §22.1).
#[derive(Clone)]
pub enum Standing {
    /// No file: an empty list. The snapshot is suspended, never cleared.
    Missing,
    /// The file parsed, and what it rejects is recorded (in the snapshot, or by the stale marker).
    Good(Arc<TrustedList>),
    /// The file does not parse or cannot be read. `last_good` is the snapshot, `None` when it is missing, unreadable, does not
    /// parse, or is marked stale: both are lost.
    Broken { why: Broken, last_good: Option<Arc<TrustedList>> },
}

enum Live {
    Missing,
    Good(Arc<TrustedList>, String),
    Broken(Broken),
}

/// The parse of the bytes last read at each path, and the last list that parsed there, in this process.
#[derive(Default)]
struct Memo {
    parsed: HashMap<PathBuf, (String, Result<Arc<TrustedList>, String>)>,
    last_good: HashMap<PathBuf, Arc<TrustedList>>,
}

fn memo() -> &'static Mutex<Memo> {
    static C: OnceLock<Mutex<Memo>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Memo::default()))
}

/// Forget what this process remembers of `home`'s list, as a restart does.
#[cfg(test)]
pub(crate) fn forget(home: &Path) {
    let mut m = memo().lock().unwrap_or_else(|e| e.into_inner());
    m.parsed.remove(&file(home));
    m.last_good.remove(&file(home));
}

fn one_line(s: &str) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().filter(|c| !c.is_control()).take(200).collect()
}

/// Why `text` does not parse, on one line: `<line>:<column>: <error>` for a TOML error, the reader's own words for an entry it
/// refuses.
fn parse_error(text: &str, reader: &str) -> String {
    match toml::from_str::<toml::Table>(text) {
        Err(e) => {
            let mut at = e.span().map(|s| s.start).unwrap_or(0).min(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            let before = &text[..at];
            let line = before.matches('\n').count() + 1;
            let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
            format!("{line}:{column}: {}", one_line(e.message()))
        }
        Ok(_) => one_line(reader.strip_prefix("operator/trusted-sources.toml: ").unwrap_or(reader)),
    }
}

fn parse(path: &Path, text: String) -> Live {
    let mut m = memo().lock().unwrap_or_else(|e| e.into_inner());
    let parsed = match m.parsed.get(path) {
        Some((t, p)) if *t == text => p.clone(),
        _ => {
            let p = TrustedList::parse("", Some(&text)).map(Arc::new).map_err(|e| parse_error(&text, &e));
            m.parsed.insert(path.to_path_buf(), (text.clone(), p.clone()));
            p
        }
    };
    match parsed {
        Ok(l) => {
            m.last_good.insert(path.to_path_buf(), l.clone());
            Live::Good(l, text)
        }
        Err(e) => Live::Broken(Broken::Parse(e)),
    }
}

/// The live file as it is now. A missing file is an empty list (`Missing`), never a broken one.
fn read_live(home: &Path) -> Live {
    let path = file(home);
    match std::fs::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Live::Missing,
        Err(e) => Live::Broken(Broken::Read(one_line(&e.to_string()))),
        Ok(b) => match String::from_utf8(b) {
            Ok(t) => parse(&path, t),
            Err(_) => Live::Broken(Broken::Parse("the file is not UTF-8 text".into())),
        },
    }
}

/// The snapshot's bytes, or `None` when it is missing, cannot be read, or is a symbolic link.
fn snapshot_bytes(home: &Path) -> Option<String> {
    let p = snapshot_file(home);
    if std::fs::symlink_metadata(&p).ok()?.file_type().is_symlink() {
        return None;
    }
    std::fs::read_to_string(&p).ok()
}

fn is_stale(home: &Path) -> bool {
    std::fs::symlink_metadata(stale_file(home)).is_ok()
}

/// The snapshot as a fallback: `None` when it is missing, unreadable or does not parse, or when `honour_marker` and it is marked stale.
fn snapshot_list(home: &Path, honour_marker: bool) -> Option<Arc<TrustedList>> {
    if honour_marker && is_stale(home) {
        return None;
    }
    TrustedList::parse("", Some(&snapshot_bytes(home)?)).ok().map(Arc::new)
}

/// Write `bytes` to `path` with mode 0600, never through a symbolic link: a temporary file opened with `O_NOFOLLOW`, fsynced, renamed
/// into place (a link at `path` is replaced, not followed), the directory fsynced.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let tmp = dir.join(format!(".{}.tmp-{}-{nanos}", path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(), std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let written = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)?;
        std::fs::File::open(dir)?.sync_all()
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// Put `bytes` (read under the lock, and parsed) in the snapshot if it differs, then remove the stale marker. Called only while the
/// lock is held.
fn store_snapshot(home: &Path, bytes: &str) -> std::io::Result<()> {
    if snapshot_bytes(home).as_deref() != Some(bytes) {
        write_private(&snapshot_file(home), bytes.as_bytes())?;
    }
    match std::fs::remove_file(stale_file(home)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Holding the lock: read the live file again and, if those bytes parse, record them. Returns what was read under the lock.
fn refresh_locked(home: &Path) -> Live {
    let live = read_live(home);
    if let Live::Good(_, bytes) = &live {
        let _ = store_snapshot(home, bytes);
    }
    live
}

thread_local! {
    /// Set while [`apply`] holds the lock on this thread, so a reader it calls refreshes without taking the lock again.
    static HOLDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Record a clean parse before it is enforced (`specs/098` §22.1 item 2): refresh the snapshot under the lock, or, when the lock cannot
/// be had within [`LOCK_WAIT`], write the stale marker first. Returns the list to enforce: what was read under the lock, or, after a
/// timeout, what was parsed.
fn record(home: &Path, list: Arc<TrustedList>, bytes: String) -> Live {
    if HOLDING.with(|h| h.get()) {
        return refresh_locked(home);
    }
    match delphi_core::lock::with_lock_until(&lock_file(home), std::time::Instant::now() + LOCK_WAIT, || refresh_locked(home)) {
        Ok(under_lock) => under_lock,
        Err(_) => {
            let _ = write_private(&stale_file(home), delphi_core::lock::hash(bytes.as_bytes()).as_bytes());
            Live::Good(list, bytes)
        }
    }
}

/// How `home`'s operator list stands now (`specs/098` §22.1). A clean parse whose bytes the snapshot does not hold (or with the stale
/// marker on disk) is recorded first, so no reject is enforced before it is recorded. A missing file leaves the snapshot as it was.
pub fn standing(home: &Path) -> Standing {
    let live = match read_live(home) {
        Live::Good(l, bytes) if is_stale(home) || snapshot_bytes(home).as_deref() != Some(bytes.as_str()) => record(home, l, bytes),
        other => other,
    };
    match live {
        Live::Missing => Standing::Missing,
        Live::Good(l, _) => Standing::Good(l),
        Live::Broken(why) => Standing::Broken { why, last_good: snapshot_list(home, true) },
    }
}

/// The last list that parsed, for corroboration: this process's own memory of it, else the snapshot (marked stale or not), else empty.
fn last_good(home: &Path) -> Arc<TrustedList> {
    let mem = memo().lock().unwrap_or_else(|e| e.into_inner()).last_good.get(&file(home)).cloned();
    mem.or_else(|| snapshot_list(home, false)).unwrap_or_default()
}

fn canonical(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

thread_local! {
    /// Hosts a reject in progress treats as blocked before the file says so (see [`with_overlay`]).
    static OVERLAY: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Run `f` with `hosts` counted as rejected on this thread: how a reject lowers the claims it affects before the block is published,
/// so no reader sees a status more favourable than the block allows.
pub fn with_overlay<T>(hosts: &[String], f: impl FnOnce() -> T) -> T {
    let before = OVERLAY.with(|o| std::mem::replace(&mut *o.borrow_mut(), hosts.iter().map(|h| canonical(h)).collect()));
    let out = f();
    OVERLAY.with(|o| *o.borrow_mut() = before);
    out
}

fn overlay_covers(host: &str) -> bool {
    OVERLAY.with(|o| o.borrow().iter().any(|b| host == b || host.ends_with(&format!(".{b}"))))
}

/// Why a fetch to `host` must not go out, or `None`: the host or a parent the operator rejected, or a list that does not parse or
/// cannot be read (Delphi's own fetch paths keep R6's fail-closed rule, `specs/098` §22.1 item 1). Asked before the network, for the
/// first request and every redirect hop.
pub fn fetch_refusal(home: &Path, host: &str) -> Option<&'static str> {
    let h = canonical(host);
    match standing(home) {
        Standing::Broken { .. } => Some(UNREADABLE),
        Standing::Good(l) if l.blocks(&h) => Some(REJECTED),
        _ if overlay_covers(&h) => Some(REJECTED),
        _ => None,
    }
}

/// Does the operator's rejection cover `host`, for corroboration: the last list that parsed, plus a reject in progress on this thread.
pub fn rejects(home: &Path, host: &str) -> bool {
    let h = canonical(host);
    overlay_covers(&h)
        || match standing(home) {
            Standing::Good(l) => l.blocks(&h),
            Standing::Missing => false,
            Standing::Broken { .. } => last_good(home).blocks(&h),
        }
}

const BAD_URL: &str = "URL host could not be parsed";

/// Why a Delphi-run tool's fetch of `url` must not go out (`specs/098` §20.11 F2), or `None`: its host or a parent the operator
/// rejected, a list that does not parse or cannot be read (every fetch is refused: Delphi's own paths keep OD-7; the host's hook
/// reads [`host_fetch_refusal_reason`] instead), or an `http(s)` URL whose host cannot be parsed (fail closed).
pub fn url_refusal(home: &Path, url: &str) -> Option<&'static str> {
    match fetch_host(url) {
        Some(h) => fetch_refusal(home, &h),
        None if matches!(standing(home), Standing::Broken { .. }) => Some(UNREADABLE),
        None if is_http_like(url) => Some(BAD_URL),
        None => None,
    }
}

fn is_http_like(url: &str) -> bool {
    let cleaned: String = url.trim().chars().filter(|c| !matches!(c, '\t' | '\r' | '\n')).take(10).collect();
    let lower = cleaned.to_ascii_lowercase();
    lower.starts_with("http:") || lower.starts_with("https:")
}

/// The host a host tool's fetch of `url` reaches, parsed with WHATWG rules (`reqwest::Url::parse`, which strips `\t`, `\r`, `\n`,
/// handles `\` as `/`, drops `user:password@`, and normalizes case/IDNA).
fn fetch_host(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?;
    crate::hosts::host_of(&format!("https://{host}/")).or_else(|| Some(canonical(host)))
}

/// The usual reason for a rejected host: the entry of `hosts` that covers `h` and how to reverse it.
fn rejected_reason(hosts: &[String], h: &str) -> String {
    let entry = hosts.iter().filter(|b| h == b.as_str() || h.ends_with(&format!(".{b}"))).max_by_key(|b| b.len()).cloned().unwrap_or_else(|| h.to_string());
    format!("denied by Delphi: the operator rejected this host; `delphi sources unblock {entry}` reverses it")
}

/// The reason a Delphi-run tool is told when [`url_refusal`] refuses `url`: the rejected entry that covers it and how to reverse it,
/// an unparseable `http(s)` host, or the broken list.
pub fn url_refusal_reason(home: &Path, url: &str) -> Option<String> {
    let why = url_refusal(home, url)?;
    if why == UNREADABLE {
        return Some("denied by Delphi: the operator's source list does not parse, so every web fetch is denied until it is fixed".into());
    }
    if why == BAD_URL {
        return Some("denied by Delphi: the URL's host could not be parsed".into());
    }
    let h = fetch_host(url)?;
    Some(rejected_reason(&blocked_hosts(home).unwrap_or_default(), &h))
}

/// What the broken file is, for the advisory and the repair line: `does not parse (<where>: <why>)` or `cannot be read (<why>)`.
fn broken_words(why: &Broken) -> (&'static str, String) {
    match why {
        Broken::Parse(e) => ("does not parse", format!("does not parse ({e})")),
        Broken::Read(e) => ("cannot be read", format!("cannot be read ({e})")),
    }
}

/// The repair line when the list is broken and no list that parsed can be read or is known to be current (`specs/098` §22.1 item 4,
/// OD-A3-1): every web fetch is denied.
pub fn both_lost_line(home: &Path, why: &Broken) -> String {
    format!(
        "Denied by Delphi: the operator's source list ({}) {} and no earlier list that parsed can be read or is known to be current, so every web fetch is denied until it is fixed. Fix the file in an editor, or move it aside (no file is an empty list).",
        file(home).display(),
        broken_words(why).0
    )
}

/// The advisory for a broken list whose last good list is known (`specs/098` §22.1 item 4): what is wrong, the hosts still refused
/// (at most `cap`, then how many more), and a repair that works while [`apply`] refuses the file.
pub fn recoverable_line(home: &Path, why: &Broken, hosts: &[String], cap: usize) -> String {
    let named = if hosts.is_empty() { "none".to_string() } else { hosts.iter().take(cap).map(String::as_str).collect::<Vec<_>>().join(", ") };
    let more = hosts.len().saturating_sub(cap);
    let tail = if more > 0 { format!(", and {more} more") } else { String::new() };
    let fix = match why {
        Broken::Parse(_) => "Fix the file in an editor.",
        Broken::Read(_) => "Fix its permissions.",
    };
    format!("Advisory: the operator's source list ({}) {}; hosts rejected in the last list that parsed are still refused: {named}{tail}. {fix}", file(home).display(), broken_words(why).1)
}

/// The host's own `WebFetch` hook (`specs/098` §22.1): the reason to deny a fetch of `url`, or `None` to let it through untouched.
/// A list that parses denies the hosts it rejects; a missing list denies nothing; a broken list denies the hosts the last list that
/// parsed rejected, and every fetch when that list is lost too (OD-A3-1), with the repair line.
pub fn host_fetch_refusal_reason(home: &Path, url: &str) -> Option<String> {
    let deny = |l: &TrustedList| fetch_host(url).filter(|h| l.blocks(h)).map(|h| rejected_reason(&l.blocked_hosts(), &h));
    match standing(home) {
        Standing::Missing => None,
        Standing::Good(l) => deny(&l),
        Standing::Broken { last_good: Some(l), .. } => deny(&l),
        Standing::Broken { why, last_good: None } => Some(both_lost_line(home, &why)),
    }
}

/// The hosts the operator rejected (each covering its subdomains), for display: the app marks links to them (`sources.blocked`).
pub fn blocked_hosts(home: &Path) -> Result<Vec<String>, String> {
    match standing(home) {
        Standing::Good(l) => Ok(l.blocked_hosts()),
        Standing::Missing => Ok(Vec::new()),
        Standing::Broken { .. } => Err(UNREADABLE.to_string()),
    }
}

/// A transport that asks [`fetch_refusal`] before every request it sends, so each redirect hop its caller follows is checked too:
/// how a source fetch that does not go through [`crate::fact_fetch`] (a research run's pictures, `research_images`) reads the block.
/// With no home there is no operator list to read and nothing is refused.
pub struct Guarded<'a> {
    pub inner: &'a dyn crate::research::transport::Transport,
    pub home: Option<&'a Path>,
}

impl Guarded<'_> {
    fn refusal(&self, url: &str) -> Option<String> {
        let home = self.home?;
        match fetch_host(url) {
            Some(h) => fetch_refusal(home, &h).map(str::to_string),
            None => Some("the address has no host the operator's list can judge".into()),
        }
    }
}

impl crate::research::transport::Transport for Guarded<'_> {
    fn get(&self, url: &str, headers: &[(&str, &str)], max_bytes: usize, timeout: std::time::Duration) -> Result<crate::research::transport::Response, String> {
        if let Some(why) = self.refusal(url) {
            return Err(why);
        }
        self.inner.get(url, headers, max_bytes, timeout)
    }

    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str, max_bytes: usize, timeout: std::time::Duration) -> Result<crate::research::transport::Response, String> {
        if let Some(why) = self.refusal(url) {
            return Err(why);
        }
        self.inner.post_json(url, headers, body, max_bytes, timeout)
    }
}

/// One change to the operator's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Trust the exact host, reached only through the observed set; `kind` from the closed list (028 §10.3), never defaulted.
    Trust { host: String, kind: String },
    /// Block the host and its subdomains, removing the operator's own trust entries for it.
    Reject { host: String },
    /// Remove the operator's trust entries for exactly this host.
    Untrust { host: String },
    /// Remove the operator's block on exactly this host.
    Unblock { host: String },
}

impl Change {
    pub fn host(&self) -> &str {
        match self {
            Change::Trust { host, .. } | Change::Reject { host } | Change::Untrust { host } | Change::Unblock { host } => host,
        }
    }

    pub fn word(&self) -> &'static str {
        match self {
            Change::Trust { .. } => "trust",
            Change::Reject { .. } => "reject",
            Change::Untrust { .. } => "untrust",
            Change::Unblock { .. } => "unblock",
        }
    }
}

/// Who made the change, for the log: `app:<key id>` for the app's card answer, `terminal` for `delphi sources` at a terminal; the card
/// it answered, if any.
pub struct Via<'a> {
    pub by: &'a str,
    pub card: Option<&'a str>,
    /// The mission of `card`: a card's id is one of its mission's, and another mission has a card of the same id.
    pub mission: Option<&'a str>,
}

/// What [`apply`] did: whether the file changed, and how many claims the corroboration recompute looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    pub changed: bool,
    pub claims: usize,
}

fn host_matches(t: &toml_edit::Table, host: &str) -> bool {
    t.get("host").and_then(|v| v.as_str()).is_some_and(|h| canonical(h) == host)
}

fn is_block(t: &toml_edit::Table) -> bool {
    t.get("block").and_then(|v| v.as_bool()) == Some(true)
}

/// Apply `change` to the operator's list under the home's lock (see the module notes), then recompute corroboration with `recompute`
/// (given the hosts to treat as rejected ahead of the file). A reject lowers the claims first, publishes the block, and recomputes
/// again for any capture that landed between; an unblock publishes and then recomputes.
/// `recompute(overlay, host)` looks again at every claim citing `host` (or a subdomain), with `overlay` counted as rejected.
pub fn apply(home: &Path, change: &Change, via: &Via, recompute: &dyn Fn(&[String], &str) -> usize) -> Result<Applied, String> {
    let host = canonical(change.host());
    let trust = matches!(change, Change::Trust { .. });
    // Removing an entry is always allowed (the file may hold hand-written ones); adding one passes the host rules (R5).
    if matches!(change, Change::Trust { .. } | Change::Reject { .. }) {
        if let Some(why) = entry_refusal(&host, trust) {
            return Err(format!("{host}: {why}"));
        }
    }
    if let Change::Trust { kind, .. } = change {
        if !KINDS.contains(&kind.as_str()) {
            return Err(format!("kind `{kind}` is not one of {}", KINDS.join(", ")));
        }
    }
    let path = file(home);
    delphi_core::lock::with_lock(&lock_file(home), || -> Result<Applied, String> {
        let was = HOLDING.with(|h| h.replace(true));
        let out = apply_locked(home, &path, &host, change, via, recompute);
        HOLDING.with(|h| h.set(was));
        out
    })
    .map_err(|e| format!("{}: {e}", lock_file(home).display()))?
}

#[cfg(test)]
thread_local! {
    /// Tests only: where [`apply`] stops as a crash would (`specs/098` AC 098-A3-16): 1 after the snapshot write, 2 after the live write.
    static CRASH_AT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

fn crashed_at(_point: u8) -> bool {
    #[cfg(test)]
    if CRASH_AT.with(|c| c.get()) == _point {
        return true;
    }
    false
}

/// [`apply`]'s work, holding the lock.
fn apply_locked(home: &Path, path: &Path, host: &str, change: &Change, via: &Via, recompute: &dyn Fn(&[String], &str) -> usize) -> Result<Applied, String> {
    let host = host.to_string();
    {
        if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{} is a symbolic link; it was left alone", path.display()));
        }
        let (text, exists) = match std::fs::read_to_string(path) {
            Ok(t) => (t, true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), false),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let before = TrustedList::parse("", Some(&text)).map_err(|e| format!("{e}; fix the file by hand first"))?;
        // `specs/098` §22.1 item 2: the bytes read here, under the lock, parsed, so they are the last good list. A missing file is not a
        // list and leaves the snapshot as it was.
        if exists {
            store_snapshot(home, &text).map_err(|e| format!("{}: {e}", snapshot_file(home).display()))?;
        }
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
        if doc.get("source").is_some_and(|s| s.as_array_of_tables().is_none()) {
            return Err(format!("{}: `source` is not an array of tables", path.display()));
        }
        if doc.get("source").is_none() {
            doc.insert("source", toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
        }
        let today = delphi_core::time::now_rfc3339().get(..10).unwrap_or_default().to_string();
        let arr = doc["source"].as_array_of_tables_mut().expect("checked above");
        let n = arr.len();
        let mut changed = false;
        match change {
            Change::Trust { kind, .. } => {
                if before.blocks(&host) {
                    return Err(format!("{host} is rejected; `delphi sources unblock {host}` first"));
                }
                if !arr.iter().any(|t| host_matches(t, &host) && !is_block(t)) {
                    let mut t = toml_edit::Table::new();
                    t["host"] = toml_edit::value(host.as_str());
                    t["kind"] = toml_edit::value(kind.as_str());
                    t["licence"] = toml_edit::value("unknown");
                    t["reuse"] = toml_edit::value("summary-only");
                    t["fetch"] = toml_edit::value("observed");
                    t["exact"] = toml_edit::value(true);
                    t["added"] = toml_edit::value(today.as_str());
                    arr.push(t);
                    changed = true;
                }
            }
            Change::Reject { .. } => {
                arr.retain(|t| !(host_matches(t, &host) && !is_block(t)));
                changed = arr.len() != n;
                if !arr.iter().any(|t| host_matches(t, &host) && is_block(t)) {
                    let mut t = toml_edit::Table::new();
                    t["host"] = toml_edit::value(host.as_str());
                    t["reuse"] = toml_edit::value("summary-only");
                    t["block"] = toml_edit::value(true);
                    t["added"] = toml_edit::value(today.as_str());
                    arr.push(t);
                    changed = true;
                }
            }
            Change::Untrust { .. } => {
                arr.retain(|t| !(host_matches(t, &host) && !is_block(t)));
                changed = arr.len() != n;
            }
            Change::Unblock { .. } => {
                arr.retain(|t| !(host_matches(t, &host) && is_block(t)));
                changed = arr.len() != n;
                if !changed && before.blocks(&host) {
                    return Err(format!("{host} is covered by a reject of a parent host; unblock that host instead"));
                }
            }
        }
        let new = doc.to_string();
        // Parsed by the reader the research job uses before it replaces anything.
        let after = TrustedList::parse("", Some(&new)).map_err(|e| format!("the change would not parse, so nothing was written: {e}"))?;
        let rejecting = matches!(change, Change::Reject { .. });
        // A card's answer is recorded before the file changes, so a crash between the two leaves the answer on record: answering the
        // card again finishes that choice ([`recorded_for_card`]) and no other.
        append_log(
            home,
            &json!({"at": delphi_core::time::now_rfc3339(), "host": host, "choice": change.word(), "kind": match change { Change::Trust { kind, .. } => json!(kind), _ => json!(null) }, "by": via.by, "card": via.card, "mission": via.mission, "changed": changed}),
        )?;
        // A reject or an unblock always recomputes, changed or not: a retry after a crash finishes what the first attempt began.
        if rejecting {
            recompute(std::slice::from_ref(&host), &host);
        }
        if changed {
            // `specs/098` §22.1 item 2: the snapshot first, the live file second, so a crash between them leaves the snapshot stricter
            // than the file, never laxer; the next clean reader under the lock puts the live bytes back in it.
            write_private(&snapshot_file(home), new.as_bytes()).map_err(|e| format!("{}: {e}", snapshot_file(home).display()))?;
            if crashed_at(1) {
                return Err("crashed after the snapshot write".into());
            }
            delphi_core::lock::write_atomic(path, new.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
            if crashed_at(2) {
                return Err("crashed after the live write".into());
            }
            store_snapshot(home, &new).map_err(|e| format!("{}: {e}", stale_file(home).display()))?;
        }
        debug_assert!(!rejecting || after.blocks(&host));
        let claims = if matches!(change, Change::Reject { .. } | Change::Unblock { .. }) { recompute(&[], &host) } else { 0 };
        Ok(Applied { changed, claims })
    }
}

/// The choice (and kind) the log records for a card, if one was applied: a card is answered once, so a later answer to the same card
/// may only finish this one. A line from before the mission was recorded is this card's when it names its `host`.
pub fn recorded_for_card(home: &Path, mission: &str, card: &str, host: &str) -> Option<(String, Option<String>)> {
    let text = std::fs::read_to_string(log_file(home)).ok()?;
    text.lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v["card"] == card && if v["mission"].is_null() { v["host"] == host } else { v["mission"] == mission })
        .map(|v| (v["choice"].as_str().unwrap_or("").to_string(), v["kind"].as_str().map(str::to_string)))
        .next()
}

fn append_log(home: &Path, line: &serde_json::Value) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let p = log_file(home);
    let mut f = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    f.write_all(format!("{line}\n").as_bytes()).and_then(|()| f.sync_all()).map_err(|e| format!("{}: {e}", p.display()))
}

// Cut (delphi): `apply_to_home`, which recomputed through the engine's `library` (`Library::recheck_rejected`); a caller passes its
// own recompute to [`apply`].

#[cfg(test)]
mod tests {
    use super::*;

    fn log_lines(home: &Path) -> Vec<serde_json::Value> {
        std::fs::read_to_string(log_file(home)).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    const NONE: &dyn Fn(&[String], &str) -> usize = &|_, _| 0;

    #[test]
    fn a_trust_writes_an_exact_observed_entry_keeps_hand_edits_and_logs_it_and_a_retry_changes_nothing() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        std::fs::write(file(home.path()), "# my own notes\n[[source]]\nhost = \"hand.example\" # kept\nreuse = \"full\"\n").unwrap();
        let via = Via { by: "terminal", card: None, mission: None };
        let t = Change::Trust { host: "Journal.Example.".into(), kind: "journal".into() };
        assert_eq!(apply(home.path(), &t, &via, NONE).unwrap(), Applied { changed: true, claims: 0 });
        let text = std::fs::read_to_string(file(home.path())).unwrap();
        assert!(text.contains("# my own notes") && text.contains("# kept"), "{text}");
        let l = TrustedList::parse("", Some(&text)).unwrap();
        let e = l.allows_url("https://journal.example/a").unwrap();
        assert_eq!((e.kind.as_str(), e.licence.as_str(), e.fetch, e.exact), ("journal", "unknown", crate::research::trusted::Fetch::Observed, true));
        assert!(l.reach_url("https://journal.example/a").is_none() && l.allows_url("https://sub.journal.example/").is_none());
        assert!(!apply(home.path(), &t, &via, NONE).unwrap().changed, "idempotent");
        let log = log_lines(home.path());
        assert_eq!(log.len(), 2);
        assert_eq!((log[0]["host"].as_str(), log[0]["choice"].as_str(), log[0]["kind"].as_str(), log[0]["by"].as_str()), (Some("journal.example"), Some("trust"), Some("journal"), Some("terminal")));
    }

    #[test]
    fn a_trust_needs_a_kind_from_the_closed_list_and_refuses_suffixes_tenants_and_a_rejected_host() {
        let home = tempfile::tempdir().unwrap();
        let via = Via { by: "terminal", card: None, mission: None };
        for (h, k) in [("journal.example", ""), ("journal.example", "blog"), ("github.io", "journal"), ("medium.com", "news"), ("*.example.org", "news"), ("co.uk", "news")] {
            assert!(apply(home.path(), &Change::Trust { host: h.into(), kind: k.into() }, &via, NONE).is_err(), "{h} {k}");
        }
        apply(home.path(), &Change::Reject { host: "bad.example".into() }, &via, NONE).unwrap();
        let e = apply(home.path(), &Change::Trust { host: "bad.example".into(), kind: "news".into() }, &via, NONE).unwrap_err();
        assert!(e.contains("unblock"), "{e}");
        assert!(!file(home.path()).with_extension("toml.tmp").exists());
    }

    #[test]
    fn a_reject_lowers_claims_before_it_publishes_the_block_and_recomputes_after() {
        let home = tempfile::tempdir().unwrap();
        let via = Via { by: "app:k1", card: Some("raised:abc"), mission: Some("m1") };
        apply(home.path(), &Change::Trust { host: "farm.example".into(), kind: "news".into() }, &via, NONE).unwrap();
        let seen = std::sync::Mutex::new(Vec::new());
        let h = home.path().to_path_buf();
        let rec = |extra: &[String], _host: &str| {
            seen.lock().unwrap().push((extra.to_vec(), fetch_refusal(&h, "www.farm.example").is_some(), rejects(&h, "www.farm.example")));
            0
        };
        let a = apply(home.path(), &Change::Reject { host: "farm.example".into() }, &via, &rec).unwrap();
        assert!(a.changed);
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].0, vec!["farm.example".to_string()]);
        assert!(!seen[0].1, "the first pass runs before the block is published");
        assert!(seen[1].0.is_empty() && seen[1].1 && seen[1].2, "the second, after: live");
        let l = TrustedList::parse("", Some(&std::fs::read_to_string(file(home.path())).unwrap())).unwrap();
        assert!(l.allows_url("https://farm.example/").is_none() && l.blocks("a.farm.example"), "the trust entry is gone and the block covers subdomains");
        assert_eq!(log_lines(home.path())[1]["card"].as_str(), Some("raised:abc"));
        // The card is its mission's: another mission's of the same id was not answered by this. A line with no mission is told by its host.
        assert!(recorded_for_card(home.path(), "m1", "raised:abc", "farm.example").is_some() && recorded_for_card(home.path(), "m2", "raised:abc", "farm.example").is_none());
        apply(home.path(), &Change::Reject { host: "old.example".into() }, &Via { by: "app:k1", card: Some("raised:abc"), mission: None }, NONE).unwrap();
        assert!(recorded_for_card(home.path(), "m2", "raised:abc", "old.example").is_some() && recorded_for_card(home.path(), "m2", "raised:abc", "new.example").is_none());
        // Unblock reverses it; a host under a rejected parent is not unblocked on its own.
        apply(home.path(), &Change::Reject { host: "parent.example".into() }, &via, NONE).unwrap();
        assert!(apply(home.path(), &Change::Unblock { host: "child.parent.example".into() }, &via, NONE).unwrap_err().contains("parent"));
        assert!(apply(home.path(), &Change::Unblock { host: "farm.example".into() }, &via, NONE).unwrap().changed);
        assert!(fetch_refusal(home.path(), "farm.example").is_none());
    }

    #[test]
    fn a_host_tools_fetch_is_refused_for_a_rejected_host_or_a_subdomain_and_every_fetch_while_the_list_is_broken() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(url_refusal(home.path(), "https://a.example/x"), None, "no file blocks nothing");
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        std::fs::write(crate::operator_sources::file(home.path()), "[[source]]\nhost = \"a.example\"\nreuse = \"full\"\nblock = true\n").unwrap();
        for u in ["https://a.example/x", "http://WWW.A.Example./y?q", "https://a.example:8443/", " https://deep.www.a.example/#f"] {
            assert_eq!(url_refusal(home.path(), u), Some(REJECTED), "{u}");
        }
        assert_eq!(url_refusal_reason(home.path(), "https://www.a.example/").as_deref(), Some("denied by Delphi: the operator rejected this host; `delphi sources unblock a.example` reverses it"));
        for u in ["HTTPS://a.example/", "https://user:pw@a.example/", "https://x.example@www.a.example/", "https://a.example\\@b.example/"] {
            assert_eq!(url_refusal(home.path(), u), Some(REJECTED), "{u}");
        }
        // WHATWG strips \t, \r, \n inside URLs; these must still resolve to a.example and be refused.
        for u in ["https://a.\texample/x", "https://a.e\rx\nample/x", "https://\ta.example/"] {
            assert_eq!(url_refusal(home.path(), u), Some(REJECTED), "{u}");
        }
        // Unparseable http(s) URLs fail closed even while the list is valid.
        for u in ["https://[invalid]/", "https://bad host/", "http://"] {
            assert_eq!(url_refusal(home.path(), u), Some(BAD_URL), "{u}");
            assert!(url_refusal_reason(home.path(), u).unwrap().contains("could not be parsed"), "{u}");
        }
        for u in ["https://aa.example/", "https://a.example.org/", "https://a.example@b.example/", "https://b.example/?a.example", "not a url", ""] {
            assert_eq!(url_refusal(home.path(), u), None, "{u}");
        }
        std::fs::write(file(home.path()), "[[source]\nthis is not toml").unwrap();
        for u in ["https://b.example/", "not a url"] {
            assert_eq!(url_refusal(home.path(), u), Some(UNREADABLE), "OD-7: {u}");
        }
        assert!(url_refusal_reason(home.path(), "https://b.example/").unwrap().contains("does not parse"));
    }

    #[test]
    fn the_block_is_read_live_and_a_broken_file_refuses_fetches_but_not_corroboration() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(fetch_refusal(home.path(), "a.example"), None, "no file blocks nothing");
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        std::fs::write(file(home.path()), "[[source]]\nhost = \"a.example\"\nreuse = \"full\"\nblock = true\n").unwrap();
        assert_eq!(fetch_refusal(home.path(), "X.A.Example."), Some(REJECTED));
        assert!(rejects(home.path(), "a.example") && !rejects(home.path(), "aa.example"));
        std::fs::write(file(home.path()), "[[source]\nthis is not toml").unwrap();
        assert_eq!(fetch_refusal(home.path(), "other.example"), Some(UNREADABLE));
        assert!(rejects(home.path(), "a.example"), "corroboration keeps the last list that parsed");
        assert!(blocked_hosts(home.path()).is_err());
        let e = apply(home.path(), &Change::Reject { host: "b.example".into() }, &Via { by: "terminal", card: None, mission: None }, NONE).unwrap_err();
        assert!(e.contains("fix the file"), "{e}");
    }

    #[test]
    fn a_symlinked_file_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        let elsewhere = home.path().join("elsewhere.toml");
        std::fs::write(&elsewhere, "").unwrap();
        std::os::unix::fs::symlink(&elsewhere, file(home.path())).unwrap();
        assert!(apply(home.path(), &Change::Reject { host: "b.example".into() }, &Via { by: "terminal", card: None, mission: None }, NONE).is_err());
        assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "");
    }

    // ---- `specs/098` §22.1 (amendment 098-A3 Part F): the last list that parsed, on disk ----

    fn put(home: &Path, text: &str) {
        std::fs::create_dir_all(home.join("operator")).unwrap();
        std::fs::write(file(home), text).unwrap();
    }

    fn rejecting(hosts: &[&str]) -> String {
        hosts.iter().map(|h| format!("[[source]]\nhost = \"{h}\"\nreuse = \"full\"\nblock = true\n")).collect()
    }

    const BROKEN: &str = "[[source]\nnot toml";

    fn hook(home: &Path, host: &str) -> Option<String> {
        host_fetch_refusal_reason(home, &format!("https://{host}/page"))
    }

    fn snapshot(home: &Path) -> Option<String> {
        std::fs::read_to_string(snapshot_file(home)).ok()
    }

    /// Hold the home's lock on another thread until the returned sender is dropped or sent to.
    fn hold_lock(home: &Path) -> std::sync::mpsc::Sender<()> {
        let (held_tx, held_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let lock = lock_file(home);
        std::thread::spawn(move || {
            delphi_core::lock::with_lock(&lock, || {
                held_tx.send(()).unwrap();
                let _ = release_rx.recv();
            })
            .unwrap();
        });
        held_rx.recv().unwrap();
        release_tx
    }

    /// AC 098-A3-5: a reject typed by hand, once parsed, is written to the snapshot under the lock from the bytes read there, mode
    /// 0600, never through a symbolic link, and is still denied after the file breaks.
    #[test]
    fn last_good_snapshot_keeps_a_hand_made_reject() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        let hand = format!("# typed by hand\n{}", rejecting(&["hand.example"]));
        put(h, &hand);
        assert!(snapshot(h).is_none(), "nothing has read it yet");
        assert!(matches!(standing(h), Standing::Good(_)));
        assert_eq!(snapshot(h).as_deref(), Some(hand.as_str()), "the clean parse is recorded");
        assert_eq!(std::fs::metadata(snapshot_file(h)).unwrap().permissions().mode() & 0o777, 0o600);
        // A symbolic link planted at the snapshot's name is replaced, never written through.
        let elsewhere = h.join("elsewhere.toml");
        std::fs::write(&elsewhere, "untouched").unwrap();
        std::fs::remove_file(snapshot_file(h)).unwrap();
        std::os::unix::fs::symlink(&elsewhere, snapshot_file(h)).unwrap();
        let newer = format!("{hand}{}", rejecting(&["second.example"]));
        put(h, &newer);
        assert!(matches!(standing(h), Standing::Good(_)));
        assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "untouched");
        assert!(!std::fs::symlink_metadata(snapshot_file(h)).unwrap().file_type().is_symlink());
        assert_eq!(snapshot(h).as_deref(), Some(newer.as_str()));
        put(h, BROKEN);
        for host in ["hand.example", "www.hand.example", "second.example"] {
            assert!(hook(h, host).is_some_and(|r| r.contains("the operator rejected this host")), "{host}");
        }
        assert_eq!(hook(h, "other.example"), None);
        assert!(rejects(h, "hand.example"), "corroboration keeps it too");
    }

    /// AC 098-A3-5, OD-A3-1: with the list broken and the snapshot missing, unreadable, not parsing or marked stale, every WebFetch is
    /// denied with the repair line; a snapshot that parses with no rejects passes every fetch.
    #[test]
    fn both_lost_denies_every_fetch_with_a_repair_line() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        let lost = |h: &Path, why: &str| {
            for host in ["a.example", "b.example"] {
                let r = hook(h, host).unwrap_or_else(|| panic!("{why}: {host} passed"));
                assert!(r.starts_with("Denied by Delphi: the operator's source list (") && r.contains("every web fetch is denied until it is fixed") && r.contains("move it aside (no file is an empty list)"), "{why}: {r}");
            }
            assert!(host_fetch_refusal_reason(h, "not a url").is_some(), "{why}: even with no host");
        };
        // Never written: a broken file with no earlier clean read.
        put(h, BROKEN);
        lost(h, "never written");
        assert!(hook(h, "a.example").unwrap().contains(") does not parse and no earlier list"));
        // Unreadable.
        std::fs::create_dir_all(snapshot_file(h)).unwrap();
        lost(h, "unreadable");
        std::fs::remove_dir(snapshot_file(h)).unwrap();
        // Not parsing.
        std::fs::write(snapshot_file(h), BROKEN).unwrap();
        lost(h, "not parsing");
        // Parses, but marked stale.
        std::fs::write(snapshot_file(h), rejecting(&["a.example"])).unwrap();
        assert!(hook(h, "a.example").is_some() && hook(h, "b.example").is_none(), "a current snapshot is the fallback");
        std::fs::write(stale_file(h), "x").unwrap();
        lost(h, "stale");
        // A snapshot that parses and rejects nothing is a known-empty policy.
        std::fs::remove_file(stale_file(h)).unwrap();
        std::fs::write(snapshot_file(h), "# nothing rejected\n").unwrap();
        assert_eq!((hook(h, "a.example"), hook(h, "b.example")), (None, None));
        // Delphi's own fetch paths stay fail-closed throughout (R6).
        assert_eq!(fetch_refusal(h, "b.example"), Some(UNREADABLE));
    }

    /// AC 098-A3-14: a reader that parsed an older list and takes the lock after a newer reject was saved writes the newer bytes; a
    /// lock timeout leaves the snapshot as it was and writes the stale marker before the reject is enforced; the next clean reader
    /// refreshes the snapshot and removes the marker; after a restart the snapshot still denies the reject.
    #[test]
    fn a_stale_reader_cannot_roll_the_snapshot_back() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        let older = "# older\n".to_string();
        put(h, &older);
        let Live::Good(old_list, old_bytes) = read_live(h) else { panic!("parses") };
        let newer = rejecting(&["x.example"]);
        put(h, &newer);
        // The slow reader records what it reads under the lock, not what it parsed before.
        assert!(matches!(record(h, old_list, old_bytes), Live::Good(..)));
        assert_eq!(snapshot(h).as_deref(), Some(newer.as_str()), "never the older bytes");
        // A lock timeout: the snapshot is left as it was, the marker is written, and the reject is enforced.
        let newest = rejecting(&["x.example", "z.example"]);
        put(h, &newest);
        let release = hold_lock(h);
        assert_eq!(fetch_refusal(h, "z.example"), Some(REJECTED));
        assert_eq!(snapshot(h).as_deref(), Some(newer.as_str()));
        assert_eq!(std::fs::read_to_string(stale_file(h)).unwrap(), delphi_core::lock::hash(newest.as_bytes()));
        release.send(()).unwrap();
        // The next clean reader takes the lock, refreshes, and removes the marker.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while is_stale(h) && std::time::Instant::now() < deadline {
            let _ = standing(h);
        }
        assert!(!is_stale(h));
        assert_eq!(snapshot(h).as_deref(), Some(newest.as_str()));
        // A restart: this process forgets, the file breaks, and the snapshot still denies.
        forget(h);
        put(h, BROKEN);
        assert!(hook(h, "z.example").is_some_and(|r| r.contains("unblock z.example")));
        assert_eq!(hook(h, "y.example"), None);
    }

    /// AC 098-A3-15: a reject parsed while the lock cannot be had is marked stale before it is enforced; the file then breaks before
    /// any other clean read: every WebFetch is denied with the repair line, the rejected host included. A later clean refresh removes
    /// the marker.
    #[test]
    fn a_lock_timeout_marks_the_snapshot_stale_before_enforcing() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        put(h, "# nothing yet\n");
        assert!(matches!(standing(h), Standing::Good(_)));
        put(h, &rejecting(&["x.example"]));
        let release = hold_lock(h);
        assert!(hook(h, "x.example").is_some_and(|r| r.contains("the operator rejected this host")), "enforced");
        assert!(is_stale(h), "only after the marker is on disk");
        assert_eq!(snapshot(h).as_deref(), Some("# nothing yet\n"), "the snapshot was left as it was");
        put(h, BROKEN);
        for host in ["x.example", "other.example"] {
            assert!(hook(h, host).is_some_and(|r| r.contains("every web fetch is denied")), "{host}");
        }
        release.send(()).unwrap();
        put(h, &rejecting(&["x.example"]));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while is_stale(h) && std::time::Instant::now() < deadline {
            let _ = standing(h);
        }
        assert!(!is_stale(h), "a clean refresh under the lock removes the marker");
        put(h, BROKEN);
        assert!(hook(h, "x.example").is_some_and(|r| r.contains("the operator rejected this host")));
        assert_eq!(hook(h, "other.example"), None);
    }

    /// AC 098-A3-16: `apply` writes the snapshot first. Interrupted after the snapshot write and before the live write, then a restart:
    /// with the file broken the snapshot denies the host, and the next clean read replaces the snapshot with the live bytes.
    /// Interrupted after both writes: the host is denied.
    #[test]
    fn interrupted_apply_leaves_the_snapshot_stricter_never_laxer() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        let via = Via { by: "terminal", card: None, mission: None };
        let clean = "# mine\n".to_string();
        put(h, &clean);
        let _ = standing(h);
        CRASH_AT.with(|c| c.set(1));
        assert!(apply(h, &Change::Reject { host: "x.example".into() }, &via, NONE).unwrap_err().contains("after the snapshot"));
        CRASH_AT.with(|c| c.set(0));
        assert_eq!(std::fs::read_to_string(file(h)).unwrap(), clean, "the live file was not written");
        assert!(snapshot(h).unwrap().contains("x.example"), "the snapshot was");
        forget(h);
        put(h, BROKEN);
        assert!(hook(h, "x.example").is_some_and(|r| r.contains("unblock x.example")), "stricter, never laxer");
        put(h, &clean);
        assert!(matches!(standing(h), Standing::Good(_)));
        assert_eq!(snapshot(h).as_deref(), Some(clean.as_str()), "the next clean read puts the live bytes back");
        assert_eq!(hook(h, "x.example"), None);
        CRASH_AT.with(|c| c.set(2));
        assert!(apply(h, &Change::Reject { host: "x.example".into() }, &via, NONE).unwrap_err().contains("after the live"));
        CRASH_AT.with(|c| c.set(0));
        forget(h);
        assert!(hook(h, "x.example").is_some(), "the live file holds it");
        put(h, BROKEN);
        assert!(hook(h, "x.example").is_some_and(|r| r.contains("unblock x.example")), "and so does the snapshot");
        // A finished apply leaves the snapshot equal to the live file and no marker.
        put(h, &clean);
        apply(h, &Change::Reject { host: "y.example".into() }, &via, NONE).unwrap();
        assert_eq!(snapshot(h), std::fs::read_to_string(file(h)).ok());
        assert!(!is_stale(h));
    }

    /// A missing file is an empty list: it suspends the snapshot and never clears it, even through `apply` with nothing to change.
    #[test]
    fn a_missing_list_suspends_the_snapshot_and_never_clears_it() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        put(h, &rejecting(&["x.example"]));
        let _ = standing(h);
        let kept = snapshot(h);
        std::fs::remove_file(file(h)).unwrap();
        assert!(matches!(standing(h), Standing::Missing));
        assert_eq!(hook(h, "x.example"), None, "nothing is denied while it is absent");
        assert!(!apply(h, &Change::Unblock { host: "nothing.example".into() }, &Via { by: "terminal", card: None, mission: None }, NONE).unwrap().changed);
        assert_eq!(snapshot(h), kept);
        assert!(!file(h).exists());
    }

    /// A picture's transport reads the block before every request: a rejected host and a broken list send nothing.
    #[test]
    fn a_guarded_transport_refuses_before_any_request() {
        use crate::research::transport::{Response, Transport};
        struct Fails;
        impl Transport for Fails {
            fn get(&self, url: &str, _: &[(&str, &str)], _: usize, _: std::time::Duration) -> Result<Response, String> {
                panic!("a request was sent to {url}")
            }
        }
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        let g = Guarded { inner: &Fails, home: Some(h) };
        let t = std::time::Duration::from_secs(1);
        put(h, &rejecting(&["x.example"]));
        assert_eq!(g.get("https://img.x.example/a.png", &[], 10, t).unwrap_err(), REJECTED);
        put(h, BROKEN);
        assert_eq!(g.get("https://other.example/a.png", &[], 10, t).unwrap_err(), UNREADABLE);
        std::fs::remove_file(file(h)).unwrap();
        std::fs::create_dir(file(h)).unwrap();
        assert_eq!(g.get("https://other.example/a.png", &[], 10, t).unwrap_err(), UNREADABLE);
    }

    /// The boundary the module notes state: the block reader is called from source fetches and corroboration only, so infrastructure
    /// (git and GitHub, updates, model providers) never depends on the operator's list.
    #[test]
    fn only_source_fetches_and_corroboration_read_the_block() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        // `fetch_request.rs` (`specs/098` §20.10 D1b) chooses which pages a source fetch may be offered for: a rejected host is never put
        // on the operator's card. It is a source fetch's own step, not infrastructure.
        let allowed = ["operator_sources.rs", "fact_fetch.rs", "library_archive.rs", "library_claims.rs", "service.rs", "fetch_request.rs"];
        let mut found = Vec::new();
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            if ["operator_sources::fetch_refusal", "operator_sources::rejects", "operator_sources::with_overlay"].iter().any(|n| text.contains(n)) {
                found.push(name);
            }
        }
        for f in &found {
            assert!(allowed.contains(&f.as_str()), "{f} reads the operator's block; only source fetches and corroboration may");
        }
        // Cut (delphi): the second half asked for `library_claims.rs`, the corroboration reader, which stayed in the engine.
        assert!(found.iter().any(|f| f == "fact_fetch.rs"), "{found:?}");
    }
}
