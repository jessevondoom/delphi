//! The operator's own trusted-source file, `$DELPHI_HOME/operator/trusted-sources.toml`, as a live block and through one write path
//! (`specs/098` §20.3 R5-R7, §20.9 P1 1-3).
//!
//! - **The block is read live.** [`fetch_refusal`] rereads the file when it changed (by inode, modification time and size) and is asked
//!   by the daemon's fetcher before every request and every redirect hop ([`crate::fact_fetch`]), so a reject lands on a job already
//!   running. A file that does not parse refuses every source fetch until it is fixed. Corroboration ([`rejects`]) reads the last list
//!   that parsed, so a typo can neither bring a rejected host back nor demote every claim at once.
//! - **The boundary.** Only source fetches read the block: the daemon's fetcher and the library's corroboration. git and GitHub, release
//!   downloads and the model providers use other clients and never read this file, so a broken file or a broad reject cannot stop a
//!   merge, an update or a seat (`tests::only_source_fetches_and_corroboration_read_the_block`).
//! - **One write path.** [`apply`] is the only code that writes the file: under the home's lock, read-modify-write with `toml_edit` so
//!   hand edits and comments stay, the result parsed by the same reader the research job uses before it is renamed into place, and one
//!   line appended to `trusted-sources.log.jsonl`. Every change is idempotent, so a retry after a crash between the file and its log
//!   line completes the record. Who may call it is the caller's to check (`specs/098` §20.3 R7): the app's card answer and
//!   `delphi sources` at a terminal.

use delphi_adapter::research::trusted::{entry_refusal, TrustedList, KINDS};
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

/// What the file held when it was last parsed: `None` for no file. The file is small and read on every check, so the cache is keyed
/// by its content, never by metadata an in-place edit could leave unchanged.
type Stamp = Option<String>;

struct Seen {
    stamp: Stamp,
    now: Result<Arc<TrustedList>, ()>,
    last_good: Arc<TrustedList>,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, Seen>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, Seen>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn stamp(path: &Path) -> Result<Stamp, ()> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(()),
    }
}

/// The operator's list as it is now (`Err` when it cannot be read or does not parse) and the last one that parsed.
fn current(home: &Path) -> (Result<Arc<TrustedList>, ()>, Arc<TrustedList>) {
    let path = file(home);
    let st = stamp(&path);
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    if let (Ok(s), Some(seen)) = (&st, c.get(&path)) {
        if seen.stamp == *s {
            return (seen.now.clone(), seen.last_good.clone());
        }
    }
    let now: Result<Arc<TrustedList>, ()> = match &st {
        Err(()) => Err(()),
        Ok(None) => Ok(Arc::new(TrustedList::default())),
        Ok(Some(t)) => TrustedList::parse("", Some(t)).map_err(|_| ()).map(Arc::new),
    };
    let last_good = match (&now, c.get(&path)) {
        (Ok(l), _) => l.clone(),
        (Err(()), Some(seen)) => seen.last_good.clone(),
        (Err(()), None) => Arc::new(TrustedList::default()),
    };
    c.insert(path, Seen { stamp: st.ok().flatten(), now: now.clone(), last_good: last_good.clone() });
    (now, last_good)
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

/// Why a fetch to `host` must not go out, or `None`: the host or a parent the operator rejected, or a list that does not parse. Asked
/// before the network, for the first request and every redirect hop.
pub fn fetch_refusal(home: &Path, host: &str) -> Option<&'static str> {
    let h = canonical(host);
    match current(home).0 {
        Err(()) => Some(UNREADABLE),
        Ok(l) if l.blocks(&h) || overlay_covers(&h) => Some(REJECTED),
        Ok(_) => None,
    }
}

/// Does the operator's rejection cover `host`, for corroboration: the last list that parsed, plus a reject in progress on this thread.
pub fn rejects(home: &Path, host: &str) -> bool {
    let h = canonical(host);
    overlay_covers(&h) || current(home).1.blocks(&h)
}

/// Why a host tool's fetch of `url` must not go out (`specs/098` §20.11 F2), or `None`: its host or a parent the operator rejected, or
/// a list that does not parse (then every fetch is refused, OD-7). A URL with no host Delphi can read passes unless the list is
/// unreadable: there is no host to block, and the tool itself refuses such a URL.
pub fn url_refusal(home: &Path, url: &str) -> Option<&'static str> {
    match fetch_host(url) {
        Some(h) => fetch_refusal(home, &h),
        None => current(home).0.is_err().then_some(UNREADABLE),
    }
}

/// The host a host tool's fetch of `url` reaches, read as a browser reads it: an `http` or `https` scheme in any case, the authority
/// up to the first `/`, `\\`, `?` or `#`, any `user:password@` dropped, then the same shape rules as triage (IDNA, no port).
fn fetch_host(url: &str) -> Option<String> {
    let u = url.trim();
    let (scheme, rest) = u.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let authority = rest.split(['/', '\\', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    crate::source_triage::host_of(&format!("https://{host}/"))
}

/// The reason a host tool is told when [`url_refusal`] refuses `url`: the rejected entry that covers it and how to reverse it, or
/// the unreadable list.
pub fn url_refusal_reason(home: &Path, url: &str) -> Option<String> {
    let why = url_refusal(home, url)?;
    if why == UNREADABLE {
        return Some("denied by Delphi: the operator's source list does not parse, so every web fetch is denied until it is fixed".into());
    }
    let h = fetch_host(url)?;
    let entry = blocked_hosts(home).ok().and_then(|bs| bs.into_iter().filter(|b| h == *b || h.ends_with(&format!(".{b}"))).max_by_key(String::len)).unwrap_or(h);
    Some(format!("denied by Delphi: the operator rejected this host; `delphi sources unblock {entry}` reverses it"))
}

/// The hosts the operator rejected (each covering its subdomains), for display: the app marks links to them (`sources.blocked`).
pub fn blocked_hosts(home: &Path) -> Result<Vec<String>, String> {
    current(home).0.map(|l| l.blocked_hosts()).map_err(|()| UNREADABLE.to_string())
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
        if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{} is a symbolic link; it was left alone", path.display()));
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let before = TrustedList::parse("", Some(&text)).map_err(|e| format!("{e}; fix the file by hand first"))?;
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
        append_log(home, &json!({"at": delphi_core::time::now_rfc3339(), "host": host, "choice": change.word(), "kind": match change { Change::Trust { kind, .. } => json!(kind), _ => json!(null) }, "by": via.by, "card": via.card, "changed": changed}))?;
        // A reject or an unblock always recomputes, changed or not: a retry after a crash finishes what the first attempt began.
        if rejecting {
            recompute(std::slice::from_ref(&host), &host);
        }
        if changed {
            delphi_core::lock::write_atomic(&path, new.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        debug_assert!(!rejecting || after.blocks(&host));
        let claims = if matches!(change, Change::Reject { .. } | Change::Unblock { .. }) { recompute(&[], &host) } else { 0 };
        Ok(Applied { changed, claims })
    })
    .map_err(|e| format!("{}: {e}", lock_file(home).display()))?
}

/// The choice (and kind) the log records for a card, if one was applied: a card is answered once, so a later answer to the same card
/// may only finish this one.
pub fn recorded_for_card(home: &Path, card: &str) -> Option<(String, Option<String>)> {
    let text = std::fs::read_to_string(log_file(home)).ok()?;
    text.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).filter(|v| v["card"] == card).map(|v| (v["choice"].as_str().unwrap_or("").to_string(), v["kind"].as_str().map(str::to_string))).next()
}

fn append_log(home: &Path, line: &serde_json::Value) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let p = log_file(home);
    let mut f = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    f.write_all(format!("{line}\n").as_bytes()).and_then(|()| f.sync_all()).map_err(|e| format!("{}: {e}", p.display()))
}

/// [`apply`] with the library's own recompute: what the app's card answer and `delphi sources` call.
pub fn apply_to_home(home: &Path, change: &Change, via: &Via) -> Result<Applied, String> {
    let lib = crate::library::Library::in_home(home);
    apply(home, change, via, &|extra, host| lib.recheck_rejected(extra, host))
}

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
        let via = Via { by: "terminal", card: None };
        let t = Change::Trust { host: "Journal.Example.".into(), kind: "journal".into() };
        assert_eq!(apply(home.path(), &t, &via, NONE).unwrap(), Applied { changed: true, claims: 0 });
        let text = std::fs::read_to_string(file(home.path())).unwrap();
        assert!(text.contains("# my own notes") && text.contains("# kept"), "{text}");
        let l = TrustedList::parse("", Some(&text)).unwrap();
        let e = l.allows_url("https://journal.example/a").unwrap();
        assert_eq!((e.kind.as_str(), e.licence.as_str(), e.fetch, e.exact), ("journal", "unknown", delphi_adapter::research::trusted::Fetch::Observed, true));
        assert!(l.reach_url("https://journal.example/a").is_none() && l.allows_url("https://sub.journal.example/").is_none());
        assert!(!apply(home.path(), &t, &via, NONE).unwrap().changed, "idempotent");
        let log = log_lines(home.path());
        assert_eq!(log.len(), 2);
        assert_eq!((log[0]["host"].as_str(), log[0]["choice"].as_str(), log[0]["kind"].as_str(), log[0]["by"].as_str()), (Some("journal.example"), Some("trust"), Some("journal"), Some("terminal")));
    }

    #[test]
    fn a_trust_needs_a_kind_from_the_closed_list_and_refuses_suffixes_tenants_and_a_rejected_host() {
        let home = tempfile::tempdir().unwrap();
        let via = Via { by: "terminal", card: None };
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
        let via = Via { by: "app:k1", card: Some("raised:abc") };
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
        let e = apply(home.path(), &Change::Reject { host: "b.example".into() }, &Via { by: "terminal", card: None }, NONE).unwrap_err();
        assert!(e.contains("fix the file"), "{e}");
    }

    #[test]
    fn a_symlinked_file_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        let elsewhere = home.path().join("elsewhere.toml");
        std::fs::write(&elsewhere, "").unwrap();
        std::os::unix::fs::symlink(&elsewhere, file(home.path())).unwrap();
        assert!(apply(home.path(), &Change::Reject { host: "b.example".into() }, &Via { by: "terminal", card: None }, NONE).is_err());
        assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "");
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
        assert!(found.iter().any(|f| f == "fact_fetch.rs") && found.iter().any(|f| f == "library_claims.rs"), "{found:?}");
    }
}
