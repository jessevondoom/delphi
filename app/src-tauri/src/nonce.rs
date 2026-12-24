//! A per-item nonce for every bound act (spec 138b §2.5 H2, AC-17; A2 red-team #14).
//!
//! When the window draws an item that can be acted on (a card, later a decision, a rule, a handoff), or opens the typed-lesson or
//! settings form, it asks the bridge for a nonce bound to the item's id and the daemon's content hash, or to the form. The bridge
//! keeps 128 random bits in memory with what they are bound to and when they were issued; never on disk, never in a log, never in
//! a refusal's words. An act carries its nonce back; the bridge takes it out of the arguments ([`strip`]) and checks it
//! ([`Nonces::take`]) before anything reaches the daemon, which never sees it and binds by the content hash instead.
//!
//! The act is refused when the nonce is unknown or used, issued for another item or hash, past the item's deadline, or issued less
//! than [`GUARD`] before. A nonce is used once: presenting it spends it, whatever the outcome. [`Nonces::rearm`] (the window's
//! `guard_rearm`) voids an item's nonce and issues a new one after a layout change (a tick, a "show all"), so the 500 ms wait starts
//! again where the view cannot shorten it.
//!
//! **What it is not:** code running in the main window can ask for a nonce and wait. The nonce makes an act need a drawn item and a
//! wait; it does not prove a human clicked, and the daemon cannot tell (spec 138b §1.1, §3: hardening, not a boundary).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

/// The least time between a nonce's issue and the act it allows.
pub const GUARD: Duration = Duration::from_millis(500);

/// The longest a nonce lives when its item gives no nearer deadline (a form, a card without a timeout).
pub const LIFETIME: Duration = Duration::from_secs(60 * 60);

/// The most item nonces held at once; issuing past it drops the oldest item's. One per drawn item, so a window holds a few. The
/// forms' nonces (two at most) are not counted and never dropped for an item.
pub const MAX_LIVE: usize = 64;

/// The forms a nonce may be bound to (spec 138b §2.5 H2 item 1): the typed lesson and the settings form; and (spec 138b P4a) the export
/// buttons, an act with no item hash to bind.
pub const FORMS: [&str; 3] = ["lesson", "settings", "export"];

/// What a nonce is bound to.
#[derive(Clone, PartialEq, Eq)]
pub enum Bound {
    /// An item the daemon sent with its content hash: its id ([`of_mission`]) and that hash. `sel`: for a `fetch_request` card (spec 138b K2), the
    /// ticks the nonce was issued for, as [`selection_key`] writes them; `None` for every other item.
    Item { id: String, hash: String, sel: Option<String> },
    /// A form the operator types into, by its name in [`FORMS`].
    Form(&'static str),
}

/// The id a raised card's nonce is bound to: its own and its mission's. Raised ids are numbered in each mission, so two cards of two
/// missions share one, and with the same content share the hash too. Any other item's id is its own; so is one no mission was named for.
fn of_mission(id: &str, mission: Option<&str>) -> String {
    match mission {
        Some(m) if id.starts_with("raised:") => format!("{id}@{m}"),
        _ => id.to_string(),
    }
}

impl Bound {
    /// The item or form this is, without the hash: one live nonce each.
    fn slot(&self) -> String {
        match self {
            Bound::Item { id, .. } => format!("item:{id}"),
            Bound::Form(f) => format!("form:{f}"),
        }
    }

    /// What the window sent for the item: `{"id", "hash"}` (an id of letters, digits, `_`, `-` and `:`; 64 lower-case hex digits), or
    /// `{"form"}` from [`FORMS`]. Anything else is no item.
    pub fn of(arg: &Value) -> Option<Bound> {
        if let Some(f) = arg["form"].as_str() {
            return FORMS.iter().find(|n| **n == f).map(|n| Bound::Form(n));
        }
        let id = arg["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 96 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-:".contains(&b)))?;
        let hash = arg["hash"].as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))?;
        // A fetch card's ticks (red-team read of #1076, P1 1): a malformed set is no item at all.
        let sel = match &arg["selected"] {
            Value::Null => None,
            v => Some(selection_key(v)?),
        };
        let mission = match &arg["mission"] {
            Value::String(m) if id.starts_with("raised:") => Some(m.as_str()).filter(|m| !m.is_empty() && m.len() <= 64 && m.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).map(Some)?,
            _ => None,
        };
        Some(Bound::Item { id: of_mission(id, mission), hash: hash.into(), sel })
    }

    /// Whether a nonce issued for `issued` allows an act on `self`: the same item and hash, and for a fetch card the same ticks; a
    /// decline ([`ANY_TICKS`]) is allowed whatever the card's ticks were, since it fetches nothing.
    fn admits(&self, issued: &Bound) -> bool {
        match (self, issued) {
            (Bound::Item { id, hash, sel }, Bound::Item { id: i, hash: h, sel: s }) => {
                id == i && hash == h && (sel == s || (sel.as_deref() == Some(ANY_TICKS) && s.as_deref().is_some_and(|s| s != ANY_TICKS)))
            }
            (a, b) => a == b,
        }
    }
}

/// What a decline of a fetch card is bound to: any ticks, since it sends none and fetches nothing.
pub const ANY_TICKS: &str = "*";

/// The most items on a `fetch_request` card (the daemon's `fetch_request::MAX_ITEMS`).
pub const FETCH_MAX: usize = 10;

/// A fetch card's ticks as a key: `0,2,5`, or empty for none. `None` unless a list of at most [`FETCH_MAX`] whole numbers below it,
/// strictly ascending.
pub fn selection_key(v: &Value) -> Option<String> {
    let a = v.as_array().filter(|a| a.len() <= FETCH_MAX)?;
    let mut out: Vec<u64> = Vec::new();
    for x in a {
        let i = x.as_u64().filter(|i| *i < FETCH_MAX as u64)?;
        if out.last().is_some_and(|l| *l >= i) {
            return None;
        }
        out.push(i);
    }
    Some(out.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(","))
}

/// A host as the daemon writes one: lower-case ASCII labels of letters, digits and inner `-`, at most 253 in all, not an IPv4 address.
fn ascii_host(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && h.split('.').all(|l| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
        && !h.split('.').all(|l| l.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a `fetch_request` card is one the app draws whole (spec 138b K2; `card.ts`, `fetchCardOf`, checked again here so a nonce
/// is never issued for a card the window would refuse): 1 to [`FETCH_MAX`] items, each numbered by its place, each a web address (https
/// in printable ASCII with no quote, backslash, angle bracket, brace, caret or bar, whose authority is its lower-case ASCII host alone;
/// a registrable domain the host is or ends in at a label; marks from the known list) or a recall query (at most 1,000 characters, a
/// provider of `[a-z0-9_-]{1,64}`).
pub fn fetch_card_ok(card: &Value) -> bool {
    let Some(items) = card["items"].as_array().filter(|a| !a.is_empty() && a.len() <= FETCH_MAX) else { return false };
    items.iter().enumerate().all(|(i, it)| {
        if it["index"].as_u64() != Some(i as u64) {
            return false;
        }
        match it["type"].as_str() {
            Some("url") => {
                let (Some(url), Some(host), Some(reg)) = (it["url"].as_str(), it["host"].as_str(), it["registrable"].as_str()) else { return false };
                let printable = url.len() <= 2048 && url.bytes().all(|b| (0x21..=0x7e).contains(&b) && !b"\"'`<>\\^{|}".contains(&b));
                let authority = url.strip_prefix("https://").map(|r| r.split(['/', '?', '#']).next().unwrap_or(""));
                let marks = it["marks"].as_array().is_some_and(|m| m.iter().all(|x| x.as_str().is_some_and(|x| ["query_string", "fragment", "long_path"].contains(&x))));
                printable && authority == Some(host) && ascii_host(host) && ascii_host(reg) && (host == reg || host.ends_with(&format!(".{reg}"))) && marks
            }
            Some("query") => {
                let q = it["query"].as_str().unwrap_or("");
                let p = it["provider"].as_str().unwrap_or("");
                !q.is_empty() && q.chars().count() <= 1000 && !p.is_empty() && p.len() <= 64 && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
            }
            _ => false,
        }
    })
}

struct Issued {
    bound: Bound,
    at: Instant,
    until: Instant,
}

/// Why an act's nonce was refused. The words never hold the nonce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// No nonce came with the act.
    Missing,
    /// Never issued, already used, or voided by a re-arm.
    Unknown,
    /// Issued for another item, another hash of it, or another form.
    OtherItem,
    /// Past the item's deadline.
    Expired,
    /// Issued less than [`GUARD`] before the act.
    TooSoon,
}

impl Refused {
    pub fn words(self) -> &'static str {
        match self {
            Refused::Missing => "the act came without the nonce of a drawn item: the bridge refused it and asked the daemon nothing",
            Refused::Unknown => "the act's nonce is unknown or already used: the bridge refused it and asked the daemon nothing",
            Refused::OtherItem => "the act's nonce was issued for another item or another version of it: the bridge refused it and asked the daemon nothing",
            Refused::Expired => "the act's nonce is past the item's deadline: the bridge refused it and asked the daemon nothing",
            Refused::TooSoon => "the act came too soon after the item was drawn: the bridge refused it and asked the daemon nothing",
        }
    }
}

/// Why no nonce was issued. The two are told apart: a generator that failed is not an item that was never drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotIssued {
    /// The system's generator gave nothing. The item's last nonce is void all the same.
    Random(String),
    /// `guard_rearm` for an item or form that holds no live nonce: only a drawn item is re-armed.
    NotDrawn,
    /// A newer request for the same item's nonce began while this one waited on the daemon: the newer one issues, this one does not.
    Superseded,
}

impl NotIssued {
    pub fn words(&self) -> String {
        match self {
            NotIssued::Random(e) => format!("the system's random generator failed ({e}): no nonce was issued, and the item's last one is void"),
            NotIssued::NotDrawn => "that item holds no live nonce to re-arm: it was not drawn, or its nonce was used or expired".into(),
            NotIssued::Superseded => "a newer request for this item's nonce replaced this one".into(),
        }
    }
}

/// A request for an item's nonce that has begun: its slot's sequence number when it began. Only the newest request for a slot may
/// issue ([`Nonces::finish`]).
pub struct Ticket {
    slot: String,
    seq: u64,
}

struct State {
    live: HashMap<[u8; 16], Issued>,
    /// Each slot's newest request.
    seq: HashMap<String, u64>,
    next: u64,
}

/// The nonces the bridge holds: in this process's memory only.
pub struct Nonces {
    state: Mutex<State>,
    random: fn() -> Result<[u8; 16], String>,
}

impl Default for Nonces {
    fn default() -> Self {
        Nonces::new()
    }
}

/// 128 bits from the system's generator (`getentropy` on macOS, `getrandom` on Linux): no file descriptor, and an error, never a
/// weaker source, when it fails.
pub(crate) fn system_random() -> Result<[u8; 16], String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}

pub(crate) fn hex(b: &[u8; 16]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<[u8; 16]> {
    if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    let mut out = [0u8; 16];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

impl Nonces {
    pub fn new() -> Nonces {
        Nonces { state: Mutex::new(State { live: HashMap::new(), seq: HashMap::new(), next: 0 }), random: system_random }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Begin a request for `bound`'s nonce, before the daemon is read: the slot's nonce is voided now, so none is spendable while
    /// the read is under way, and this request becomes the slot's newest. `rearm` (`guard_rearm`): refused for a slot that holds no
    /// live nonce (never drawn, used, voided or expired); an expired slot is dropped, never revived.
    pub fn begin(&self, bound: &Bound, rearm: bool, now: Instant) -> Result<Ticket, NotIssued> {
        let mut st = self.lock();
        let slot = bound.slot();
        st.live.retain(|_, v| v.until > now);
        if rearm && !st.live.values().any(|v| v.bound.slot() == slot) {
            return Err(NotIssued::NotDrawn);
        }
        st.live.retain(|_, v| v.bound.slot() != slot);
        st.next += 1;
        let seq = st.next;
        st.seq.insert(slot.clone(), seq);
        Ok(Ticket { slot, seq })
    }

    /// Issue the nonce a [`Nonces::begin`] asked for, as 32 hex digits, living until `deadline` or [`LIFETIME`], whichever is nearer.
    /// `now` is taken after the daemon was read, so the 500 ms count from here. Refused when a newer request for the slot began
    /// meanwhile, so an older request that finishes last never replaces the newer one's nonce.
    pub fn finish(&self, ticket: Ticket, bound: Bound, deadline: Option<Instant>, now: Instant) -> Result<String, NotIssued> {
        let mut st = self.lock();
        let slot = bound.slot();
        if slot != ticket.slot || st.seq.get(&slot) != Some(&ticket.seq) {
            return Err(NotIssued::Superseded);
        }
        let live = &mut st.live;
        // Void the slot and every expired nonce before anything can fail.
        live.retain(|_, v| v.bound.slot() != slot && v.until > now);
        let bits = (self.random)().map_err(NotIssued::Random)?;
        // Items make room among items, oldest first; a form's slot (two at most) is never evicted by drawing items. An evicted
        // nonce is simply gone: an act that presents it is refused as unknown.
        if matches!(bound, Bound::Item { .. }) {
            while live.values().filter(|v| matches!(v.bound, Bound::Item { .. })).count() >= MAX_LIVE {
                let Some(oldest) = live.iter().filter(|(_, v)| matches!(v.bound, Bound::Item { .. })).min_by_key(|(_, v)| v.at).map(|(k, _)| *k) else { break };
                live.remove(&oldest);
            }
        }
        let until = deadline.map_or(now + LIFETIME, |d| d.min(now + LIFETIME));
        live.insert(bits, Issued { bound, at: now, until });
        Ok(hex(&bits))
    }

    /// A fresh nonce for `bound` with nothing to read in between: [`Nonces::begin`] then [`Nonces::finish`].
    pub fn issue(&self, bound: Bound, deadline: Option<Instant>, now: Instant) -> Result<String, NotIssued> {
        let t = self.begin(&bound, false, now)?;
        self.finish(t, bound, deadline, now)
    }

    /// `guard_rearm {item}` with nothing to read in between: the item's nonce is void and a new one waits its own 500 ms.
    pub fn rearm(&self, bound: Bound, deadline: Option<Instant>, now: Instant) -> Result<String, NotIssued> {
        let t = self.begin(&bound, true, now)?;
        self.finish(t, bound, deadline, now)
    }

    /// Spend `nonce` on an act on `bound`: it is gone after this call, whatever the answer.
    pub fn take(&self, nonce: Option<&str>, bound: &Bound, now: Instant) -> Result<(), Refused> {
        let key = unhex(nonce.ok_or(Refused::Missing)?).ok_or(Refused::Unknown)?;
        let issued = self.lock().live.remove(&key).ok_or(Refused::Unknown)?;
        if !bound.admits(&issued.bound) {
            return Err(Refused::OtherItem);
        }
        if now >= issued.until {
            return Err(Refused::Expired);
        }
        if now.saturating_duration_since(issued.at) < GUARD {
            return Err(Refused::TooSoon);
        }
        Ok(())
    }
}

/// Which list the daemon is read again from before a nonce is issued: a broker card's (`approval.list`), a raised `source` or
/// `fetch_request` card's (`sources.cards`, its `cards` or its `fetch_requests`, spec 138b §2.4 K1 and K2), or one decision of the generic card (`app.decision_get`, spec 138b §2.2 P2), by the item's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListOf {
    Approvals,
    SourceCards,
    Decision,
    /// A Council's verdict (`council:<task id>`), read again from `observe.state`, whose Councils carry the daemon's `verdict_blake3`.
    Council,
    /// A finished reply to pin (`reply:<mission>:<task id>`, spec 138b P4a) or to save (`save:<mission>:<task id>`, P4b), read again
    /// from `observe.state`, whose tasks carry `output_blake3`; the state must be of that mission.
    Reply,
    /// A document to pin (`doc:<mission>:<hash of the pointer>`, spec 138b P4a), read again with `kb.get`, whose reply carries the
    /// document's `blake3`. The bridge builds the id ([`crate::export::pin_item`]), so a nonce names one mission and one pointer.
    Doc,
    /// A host handoff the window opened (`handoff:<handoff id>`, spec 138b P3), read again with `app.handoff_get`.
    Handoff,
    /// The app's session (`session:<mission id>`) or a mission's row (`mission:<mission id>`), spec 138b P3, read again with
    /// `app.missions_list`, which carries the daemon's `session_blake3` and each row's `mission_blake3`.
    Missions,
    /// The restart banner (`recovery:<mission id>`, spec 138b P6), read again with `session.snapshot`, whose `recovery` carries the
    /// daemon's `recovery_blake3` of the tasks it lists; the snapshot must be of that mission.
    Recovery,
    /// A ratification preview (`ratify:<preview id>`, spec 138b §19.9, R2), read from the bridge's own record of the previews it relayed
    /// with Apply offered (`crate::ratify::Previews`): the daemon has no read of a preview. Its deadline is the preview's.
    Ratify,
    /// A proposed rule (`rule:<key>`, spec 138b §2.3 C2), read again with `app.rules_list`: a rule whose reference has that key
    /// (`crate::review::rule_key`) and that hash. No timeout.
    Rule,
    /// A provisional decision (`provisional:<id>`, spec 138b §2.3 C3), read again with `app.owed_list`. No timeout.
    Provisional,
    /// A held research entry (`held:<entry id>`, C3), read again with `app.pending_list`. No timeout.
    Held,
}

/// The list an item's id is read again from, or `None` for an id of no kind this app draws an act for (and for a form). A `raised:` id
/// is a source card's unless the window drew it on the generic decision card ([`list_for`]); a `digest:` id is always the card's.
pub fn list_of(bound: &Bound) -> Option<ListOf> {
    match bound {
        Bound::Item { id, .. } if id.starts_with("ap_") => Some(ListOf::Approvals),
        Bound::Item { id, .. } if id.starts_with("raised:") => Some(ListOf::SourceCards),
        Bound::Item { id, .. } if id.starts_with("digest:") => Some(ListOf::Decision),
        Bound::Item { id, .. } if id.starts_with("council:") => Some(ListOf::Council),
        // A reply to pin (P4a) or to save to the knowledge base (P4b): the same read, under its own prefix so neither's nonce is the other's.
        Bound::Item { id, .. } if id.starts_with("reply:") || id.starts_with("save:") => Some(ListOf::Reply),
        Bound::Item { id, .. } if id.starts_with("doc:") => Some(ListOf::Doc),
        Bound::Item { id, .. } if id.starts_with("handoff:") => Some(ListOf::Handoff),
        Bound::Item { id, .. } if id.starts_with("session:") || id.starts_with("mission:") => Some(ListOf::Missions),
        Bound::Item { id, .. } if id.starts_with("recovery:") => Some(ListOf::Recovery),
        Bound::Item { id, .. } if id.starts_with("ratify:") => Some(ListOf::Ratify),
        Bound::Item { id, .. } if id.starts_with("rule:") => Some(ListOf::Rule),
        Bound::Item { id, .. } if id.starts_with("provisional:") => Some(ListOf::Provisional),
        Bound::Item { id, .. } if id.starts_with("held:") => Some(ListOf::Held),
        _ => None,
    }
}

/// The mission an item's own id names: `session:<m>`, `recovery:<m>`, `reply:<m>:<task>`, `save:<m>:<task>`. `None` for any other item,
/// a `mission:<m>` row included: that names the row, not the mission the window shows.
pub fn mission_of(item: &Value) -> Option<&str> {
    let (kind, rest) = item["id"].as_str()?.split_once(':')?;
    match kind {
        "session" | "recovery" => Some(rest),
        "reply" | "save" => rest.split_once(':').map(|(m, _)| m),
        _ => None,
    }
}

/// The list for the item the window sent: [`list_of`], except that a `raised:` item drawn on the generic decision card (`"of":
/// "decision"`) is read again with `app.decision_get`. Nothing else the window sends picks the read.
pub fn list_for(item: &Value, bound: &Bound) -> Option<ListOf> {
    match (bound, item["of"].as_str()) {
        (Bound::Item { id, .. }, Some("decision")) if id.starts_with("raised:") || id.starts_with("digest:") => Some(ListOf::Decision),
        _ => list_of(bound),
    }
}

/// The deadline of the card `bound` names, from the list the daemon sent (`approval.list`, or `sources.cards` for a `raised:` id):
/// refused unless the daemon still holds a card with that id and that hash, so a nonce is issued only for what the daemon would bind
/// the act to. A broker card's age is not on the list, so its timeout counts from now: a bound the daemon's own expiry tightens. A
/// source card carries no timeout, and a form has no deadline: [`LIFETIME`] for both.
pub fn deadline_of(list: &Value, bound: &Bound, now: Instant) -> Result<Option<Instant>, &'static str> {
    deadline_in(list, bound, list_of(bound), now)
}

/// [`deadline_of`] for the list `which` was read from. A decision (`app.decision_get`'s reply) is vouched for when the daemon names that
/// id with that hash; it carries no timeout.
pub fn deadline_in(list: &Value, bound: &Bound, which: Option<ListOf>, now: Instant) -> Result<Option<Instant>, &'static str> {
    let Bound::Item { id, hash, sel } = bound else { return Ok(None) };
    let (id, mission) = match id.split_once('@') {
        Some((i, m)) if i.starts_with("raised:") => (i, Some(m)),
        _ => (id.as_str(), None),
    };
    let one = || list.get("decision").map(std::slice::from_ref);
    if which == Some(ListOf::Council) {
        let task = id.strip_prefix("council:").unwrap_or("");
        let c = list["councils"].as_array().and_then(|a| a.iter().find(|c| c["task_id"].as_str() == Some(task)));
        let Some(c) = c else { return Err("the daemon no longer holds that Council") };
        if c["verdict_blake3"].as_str() != Some(hash) {
            return Err("the Council's verdict changed since it was drawn");
        }
        return Ok(None);
    }
    // Spec 138b P3: a handoff is vouched for when the daemon's read names that id with that hash; the session and a mission's row when
    // the missions list carries that hash for that mission. None carries a timeout.
    if which == Some(ListOf::Handoff) {
        let h = &list["handoff"];
        if h["handoff_id"].as_str() != id.strip_prefix("handoff:") {
            return Err("the daemon no longer holds that handoff");
        }
        if h["payload_blake3"].as_str() != Some(hash) {
            return Err("the handoff changed since it was drawn");
        }
        return Ok(None);
    }
    if which == Some(ListOf::Missions) {
        let ok = match (id.strip_prefix("session:"), id.strip_prefix("mission:")) {
            (Some(m), _) => list["mission_id"].as_str() == Some(m) && list["session_blake3"].as_str() == Some(hash),
            (_, Some(m)) => list["missions"].as_array().is_some_and(|a| a.iter().any(|r| r["mission_id"].as_str() == Some(m) && r["mission_blake3"].as_str() == Some(hash))),
            _ => false,
        };
        return if ok { Ok(None) } else { Err("the session or the mission changed since it was drawn") };
    }
    // The restart banner (spec 138b P6): the snapshot is of that mission and carries that hash of the tasks it lists.
    if which == Some(ListOf::Recovery) {
        let ok = list["mission_id"].as_str() == id.strip_prefix("recovery:") && list["recovery"]["recovery_blake3"].as_str() == Some(hash);
        return if ok { Ok(None) } else { Err("the restart banner changed since it was drawn") };
    }
    // A ratification preview (spec 138b R2): the bridge relayed that preview with that hash, and it has not expired; its deadline is
    // the preview's.
    if which == Some(ListOf::Ratify) {
        if list["preview_id"].as_str() != id.strip_prefix("ratify:") || list["hash"].as_str() != Some(hash) {
            return Err("the preview changed since it was drawn; preview again");
        }
        return Ok(Some(now + Duration::from_millis(list["remaining_ms"].as_u64().unwrap_or(0))));
    }
    // A proposed rule (spec 138b C2): `app.rules_list` still lists it with that hash. No deadline.
    if which == Some(ListOf::Rule) {
        return crate::review::rule_listed(list, id, hash).map(|()| None);
    }
    // A provisional decision or a held entry (C3): still listed with that hash. No deadline.
    if which == Some(ListOf::Provisional) {
        return crate::review::provisional_listed(list, id, hash).map(|()| None);
    }
    if which == Some(ListOf::Held) {
        return crate::review::held_listed(list, id, hash).map(|()| None);
    }
    // A reply (spec 138b P4a): the task the daemon holds must carry that hash of its reply as shown. No deadline.
    if which == Some(ListOf::Reply) {
        let (mission, task) = id.strip_prefix("reply:").or_else(|| id.strip_prefix("save:")).and_then(|r| r.split_once(':')).unwrap_or(("", ""));
        if list["mission_id"].as_str() != Some(mission) {
            return Err("the daemon's open mission is not the one the reply was drawn in");
        }
        return match list["tasks"][task]["output_blake3"].as_str() {
            None | Some("") => Err("the daemon holds no finished reply for that task"),
            Some(h) if h != hash => Err("the reply changed since it was drawn"),
            Some(_) => Ok(None),
        };
    }
    // A document (spec 138b P4a): `kb.get` served it, and with that hash.
    if which == Some(ListOf::Doc) {
        return match (list["status"].as_u64(), list["body"]["blake3"].as_str()) {
            (Some(200), Some(h)) if h == hash => Ok(None),
            (Some(200), Some(_)) => Err("the document changed since it was drawn"),
            _ => Err("the knowledge base no longer serves that document"),
        };
    }
    let (cards, id_key) = match which {
        Some(ListOf::Approvals) => (list.as_array().map(|a| a.as_slice()), "approval_id"),
        Some(ListOf::SourceCards) => (list["cards"].as_array().map(|a| a.as_slice()), "id"),
        Some(ListOf::Decision) => (one(), "id"),
        Some(ListOf::Council | ListOf::Reply | ListOf::Doc | ListOf::Handoff | ListOf::Missions | ListOf::Recovery | ListOf::Ratify | ListOf::Rule | ListOf::Provisional | ListOf::Held) | None => return Err("this app draws no item of that kind yet"),
    };
    // `sources.cards` lists the raised `fetch_request` cards beside the source cards (spec 138b K2, 098 A1-S6a): a `raised:` id is
    // vouched for by either list, by its id and its hash alike. The two share the daemon's one numbering of raised decisions.
    // A fetch card's nonce is bound to its ticks and issued only for a card the app draws whole (red-team read of #1076, P1 1); every
    // other card's carries no ticks.
    let fetches = if which == Some(ListOf::SourceCards) { list["fetch_requests"].as_array().map(|a| a.as_slice()) } else { None };
    if which == Some(ListOf::Decision) && mission.is_some() && list["mission_id"].as_str() != mission {
        return Err("the daemon's reply is of another mission than the one the decision was drawn in");
    }
    let named = |c: &&Value| c[id_key].as_str() == Some(id) && (which == Some(ListOf::Decision) || mission.is_none() || c["mission_id"].as_str() == mission);
    let mut found = fetches.into_iter().flatten().filter(named);
    let fetch = found.next();
    let mut others = cards.into_iter().flatten().filter(named);
    let card = others.next().or(fetch);
    let Some(card) = card else { return Err("the daemon no longer holds that card") };
    if mission.is_none() && which == Some(ListOf::SourceCards) && (found.next().is_some() || others.next().is_some()) {
        return Err("cards of several missions have that id, and none was named");
    }
    if card["payload_blake3"].as_str() != Some(hash) {
        return Err("the card changed since it was drawn");
    }
    match (fetch.is_some_and(|f| std::ptr::eq(f, card)), sel.as_deref()) {
        (false, None) => {}
        (false, Some(_)) => return Err("ticks go with a card that asks for pages to be fetched only"),
        (true, None) | (true, Some(ANY_TICKS)) => return Err("a card that asks for pages to be fetched is bound to its ticks"),
        (true, Some(s)) => {
            if !fetch_card_ok(card) {
                return Err("this card holds an item the app cannot draw whole");
            }
            let n = card["items"].as_array().map_or(0, |a| a.len());
            if s.split(',').filter(|x| !x.is_empty()).any(|x| x.parse::<usize>().map_or(true, |i| i >= n)) {
                return Err("a tick is not an item of this card");
            }
        }
    }
    Ok(card["timeout_secs"].as_u64().filter(|s| *s > 0).map(|s| now + Duration::from_secs(s)))
}

/// The `nonce` and `guard_rearm` commands: `item` as the window sent it, `read` the daemon's list for it ([`list_of`]; called for a
/// card only), `clock` the time. The slot's nonce is void from the start, the 500 ms count from when the read returned, and a card the
/// daemon cannot vouch for (the read failed, the card is gone or changed) is left with no nonce at all.
pub fn issue_for(nonces: &Nonces, item: &Value, rearm: bool, read: impl FnOnce(ListOf) -> Result<Value, String>, clock: &dyn Fn() -> Instant) -> Result<String, String> {
    let bound = Bound::of(item).ok_or("that is not an item or a form this app binds an act to")?;
    let ticket = nonces.begin(&bound, rearm, clock()).map_err(|e| e.words())?;
    let which = list_for(item, &bound);
    let list = match (&bound, which) {
        (Bound::Form(_), _) => Value::Null,
        (Bound::Item { .. }, Some(which)) => read(which)?,
        (Bound::Item { .. }, None) => return Err("this app draws no item of that kind yet".into()),
    };
    let now = clock();
    let deadline = deadline_in(&list, &bound, which, now)?;
    nonces.finish(ticket, bound, deadline, now).map_err(|e| e.words())
}

/// The card an answer's arguments name, as they came (not yet checked for shape): what its nonce is spent against before the
/// parameters are built, so a malformed answer uses its nonce up too.
pub fn answer_bound(arg: &Value) -> Bound {
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    // A fetch card's answer (spec 138b K2): an approve is bound to exactly the ticks it sends, a decline to any ticks. A malformed set
    // of ticks matches no nonce.
    let sel = match (s("approval_id").starts_with("raised:"), arg["choice"].as_str()) {
        (true, Some("approve")) => Some(selection_key(&arg["selected"]).unwrap_or_else(|| "!".into())),
        (true, Some("decline")) => Some(ANY_TICKS.to_string()),
        _ => None,
    };
    Bound::Item { id: of_mission(&s("approval_id"), arg["mission_id"].as_str()), hash: s("payload_blake3"), sel }
}

/// The decision a decision card's answer names (spec 138b §2.2 P2), as it came: its `id` and `payload_blake3`, what its nonce is spent
/// against before the parameters are built.
pub fn decision_bound(arg: &Value) -> Bound {
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    Bound::Item { id: of_mission(&s("id"), arg["mission_id"].as_str()), hash: s("payload_blake3"), sel: None }
}

/// The Council a follow's arguments name (spec 138b P2), as they came: `council:<council_id>` and its `verdict_blake3`.
pub fn council_bound(arg: &Value) -> Bound {
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    Bound::Item { id: format!("council:{}", s("council_id")), hash: s("verdict_blake3"), sel: None }
}

/// Take the nonce out of an act's arguments, so it never reaches the daemon.
pub fn strip(arg: &mut Value) -> Option<String> {
    let n = arg.as_object_mut()?.remove("nonce")?;
    n.as_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const H2: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

    fn card(id: &str, hash: &str) -> Bound {
        Bound::Item { id: id.into(), hash: hash.into(), sel: None }
    }

    fn ticks(id: &str, hash: &str, sel: &str) -> Bound {
        Bound::Item { id: id.into(), hash: hash.into(), sel: Some(sel.into()) }
    }

    #[test]
    fn spec_138b_ac_17_an_act_needs_a_fresh_nonce_for_its_item_used_once() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let later = t0 + GUARD;
        let a = n.issue(card("ap_1", H), None, t0).unwrap();
        assert_eq!(a.len(), 32);
        // Without a nonce, with one never issued, or one not of the shape: refused.
        assert_eq!(n.take(None, &card("ap_1", H), later), Err(Refused::Missing));
        assert_eq!(n.take(Some("00112233445566778899aabbccddeeff"), &card("ap_1", H), later), Err(Refused::Unknown));
        assert_eq!(n.take(Some("not a nonce"), &card("ap_1", H), later), Err(Refused::Unknown));
        // The right one works once.
        assert_eq!(n.take(Some(&a), &card("ap_1", H), later), Ok(()));
        assert_eq!(n.take(Some(&a), &card("ap_1", H), later), Err(Refused::Unknown), "a replayed nonce");
        // Another item, another hash of it, or a form: refused, and the nonce is spent by the try.
        for other in [card("ap_2", H), card("ap_1", H2), Bound::Form("lesson")] {
            let b = n.issue(card("ap_1", H), None, t0).unwrap();
            assert_eq!(n.take(Some(&b), &other, later), Err(Refused::OtherItem));
            assert_eq!(n.take(Some(&b), &card("ap_1", H), later), Err(Refused::Unknown));
        }
        // Past the item's deadline.
        let c = n.issue(card("ap_1", H), Some(t0 + Duration::from_secs(2)), t0).unwrap();
        assert_eq!(n.take(Some(&c), &card("ap_1", H), t0 + Duration::from_secs(2)), Err(Refused::Expired));
        let d = n.issue(Bound::Form("settings"), None, t0).unwrap();
        assert_eq!(n.take(Some(&d), &Bound::Form("settings"), t0 + LIFETIME), Err(Refused::Expired));
        // One live nonce per item: a new issue voids the last.
        let e = n.issue(card("ap_1", H), None, t0).unwrap();
        let f = n.issue(card("ap_1", H), None, t0).unwrap();
        assert_ne!(e, f);
        assert_eq!(n.take(Some(&e), &card("ap_1", H), later), Err(Refused::Unknown));
        assert_eq!(n.take(Some(&f), &card("ap_1", H), later), Ok(()));
        // The window names an item as an id and a hash, or a form from the list, and nothing else.
        assert!(Bound::of(&json!({"id": "ap_1", "hash": H})) == Some(card("ap_1", H)));
        assert!(Bound::of(&json!({"form": "lesson"})) == Some(Bound::Form("lesson")));
        for bad in [json!({"id": "ap_1"}), json!({"id": "../x", "hash": H}), json!({"id": "ap_1", "hash": H.to_uppercase()}), json!({"form": "rules"}), json!(null)] {
            assert!(Bound::of(&bad).is_none(), "{bad}");
        }
        // A failed generator issues nothing, and says so as a generator failure.
        let dead = Nonces { random: || Err("no entropy".into()), ..Nonces::new() };
        assert!(matches!(dead.issue(card("ap_1", H), None, t0), Err(NotIssued::Random(_))));
    }

    /// Red-team read of #1029, P1: a generator that fails on a re-arm or a re-issue leaves the item with no spendable nonce, and is
    /// reported as a generator failure, not as an item that was never drawn.
    #[test]
    fn spec_138b_ac_17_a_generator_failure_on_rearm_leaves_no_spendable_nonce() {
        fn fails() -> Result<[u8; 16], String> {
            Err("getentropy failed".into())
        }
        fn works() -> Result<[u8; 16], String> {
            system_random()
        }
        let mut n = Nonces::new();
        let t0 = Instant::now();
        let a = n.issue(card("ap_1", H), None, t0).unwrap();
        let b = n.issue(Bound::Form("lesson"), None, t0).unwrap();
        n.random = fails;
        let t1 = t0 + Duration::from_secs(2);
        let r = n.rearm(card("ap_1", H), None, t1);
        assert!(matches!(&r, Err(NotIssued::Random(_))), "{r:?}");
        assert!(r.unwrap_err().words().contains("random generator failed"));
        assert!(matches!(n.issue(Bound::Form("lesson"), None, t1), Err(NotIssued::Random(_))));
        n.random = works;
        assert_eq!(n.take(Some(&a), &card("ap_1", H), t1 + GUARD), Err(Refused::Unknown), "the aged nonce was voided before the generator failed");
        assert_eq!(n.take(Some(&b), &Bound::Form("lesson"), t1 + GUARD), Err(Refused::Unknown), "the same for a re-issue");
        assert_eq!(n.rearm(card("ap_1", H), None, t1), Err(NotIssued::NotDrawn), "nothing is left to re-arm: the view asks afresh");
        // A card the daemon no longer vouches for (the read failed, the card is gone or changed) is left with no nonce.
        let item = json!({"id": "ap_2", "hash": H});
        let clock = move || t1;
        let list = json!([{"approval_id": "ap_2", "payload_blake3": H, "timeout_secs": 60}]);
        for read in [Err("not connected to the daemon".to_string()), Ok(json!([])), Ok(json!([{"approval_id": "ap_2", "payload_blake3": H2}]))] {
            let c = issue_for(&n, &item, false, |_| Ok(list.clone()), &clock).unwrap();
            assert!(issue_for(&n, &item, true, |_| read.clone(), &clock).is_err());
            assert_eq!(n.take(Some(&c), &card("ap_2", H), t1 + GUARD), Err(Refused::Unknown), "{read:?}");
            assert_eq!(n.rearm(card("ap_2", H), None, t1), Err(NotIssued::NotDrawn));
        }
        // `issue_nonce` is `issue_for` with the daemon's list (or, for a ratification preview, the bridge's own record) and the real clock.
        let lib = include_str!("lib.rs");
        let body = lib.split("fn issue_nonce(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        assert!(body.contains("nonce::issue_for(nonces, &item, rearm, |which| read_list(bridge, previews, which, &for_read), &std::time::Instant::now)"), "{body}");
        let read_list = lib.split("fn read_list(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        assert!(read_list.contains("nonce::ListOf::Approvals => bridge.call(Method::ApprovalList, json!({}))") && read_list.contains("nonce::ListOf::SourceCards => bridge.call(Method::SourcesCards, json!({}))") && read_list.contains("nonce::ListOf::Decision => bridge.decision_read("), "{read_list}");
    }

    /// Second red-team read of #1029, P2-2: the 500 ms count from when the daemon's read returned, not from when it was asked, and a
    /// re-arm voids the old nonce before the read, not after.
    #[test]
    fn spec_138b_ac_17_the_guard_counts_from_after_a_slow_read_and_rearm_voids_before_it() {
        use std::cell::Cell;
        let n = Nonces::new();
        let t0 = Instant::now();
        let now = Cell::new(t0);
        let clock = || now.get();
        let item = json!({"id": "ap_1", "hash": H});
        let list = json!([{"approval_id": "ap_1", "payload_blake3": H, "timeout_secs": 60}]);
        // A read that takes 600 ms: the nonce is not spendable the moment it comes back.
        let slow = |_| {
            now.set(now.get() + Duration::from_millis(600));
            Ok(list.clone())
        };
        let a = issue_for(&n, &item, false, slow, &clock).unwrap();
        assert_eq!(n.take(Some(&a), &card("ap_1", H), now.get()), Err(Refused::TooSoon));
        let b = issue_for(&n, &item, false, |_| Ok(list.clone()), &clock).unwrap();
        now.set(now.get() + GUARD);
        // During a re-arm's read, the old nonce is already void.
        let during = Cell::new(None);
        let c = issue_for(&n, &item, true, |_| {
            during.set(Some(n.take(Some(&b), &card("ap_1", H), now.get())));
            Ok(list.clone())
        }, &clock)
        .unwrap();
        assert_eq!(during.get(), Some(Err(Refused::Unknown)));
        now.set(now.get() + GUARD);
        assert_eq!(n.take(Some(&c), &card("ap_1", H), now.get()), Ok(()));
    }

    /// Second red-team read of #1029, P2-1: of two requests for one card's nonce, an older one that finishes last does not replace
    /// the newer one's nonce.
    #[test]
    fn spec_138b_ac_17_an_older_request_finishing_last_never_replaces_the_newer_nonce() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let first = n.issue(card("ap_1", H), None, t0).unwrap();
        let older = n.begin(&card("ap_1", H), true, t0).unwrap();
        // The older request's read is slow; a newer re-arm begins: the slot is still drawn (its sequence), so it may.
        let newer = n.begin(&card("ap_1", H), false, t0).unwrap();
        let fresh = n.finish(newer, card("ap_1", H), None, t0).unwrap();
        assert_eq!(n.finish(older, card("ap_1", H), None, t0), Err(NotIssued::Superseded));
        assert_eq!(n.take(Some(&first), &card("ap_1", H), t0 + GUARD), Err(Refused::Unknown));
        assert_eq!(n.take(Some(&fresh), &card("ap_1", H), t0 + GUARD), Ok(()), "the newer nonce survives the older request's finish");
        // Sequences are per slot: another card's request is not superseded by this one's.
        let other = n.begin(&card("ap_2", H), false, t0).unwrap();
        n.issue(card("ap_1", H), None, t0).unwrap();
        assert!(n.finish(other, card("ap_2", H), None, t0).is_ok());
    }

    /// Red-team read of #1029, P2 (a) and (b): drawing many items never evicts a form's nonce; an evicted item's nonce is refused;
    /// and an expired slot is not revived by a re-arm.
    #[test]
    fn spec_138b_ac_17_eviction_spares_forms_and_fails_closed_and_rearm_never_revives_an_expired_slot() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let lesson = n.issue(Bound::Form("lesson"), None, t0).unwrap();
        let settings = n.issue(Bound::Form("settings"), None, t0).unwrap();
        let first = n.issue(card("ap_first", H), None, t0).unwrap();
        for i in 0..(MAX_LIVE * 2) {
            n.issue(card(&format!("ap_{i}"), H), None, t0 + Duration::from_millis(1 + i as u64)).unwrap();
        }
        let items = n.lock().live.values().filter(|v| matches!(v.bound, Bound::Item { .. })).count();
        assert_eq!(items, MAX_LIVE);
        let later = t0 + Duration::from_secs(1);
        assert_eq!(n.take(Some(&first), &card("ap_first", H), later), Err(Refused::Unknown), "an evicted nonce is refused");
        assert_eq!(n.take(Some(&lesson), &Bound::Form("lesson"), later), Ok(()));
        assert_eq!(n.take(Some(&settings), &Bound::Form("settings"), later), Ok(()));
        // An expired slot: a re-arm refuses it rather than issue a fresh nonce for it.
        let deadline = t0 + Duration::from_secs(2);
        n.issue(card("ap_x", H), Some(deadline), t0).unwrap();
        assert_eq!(n.rearm(card("ap_x", H), Some(deadline), deadline), Err(NotIssued::NotDrawn));
        assert!(n.rearm(card("ap_x", H), Some(deadline), t0 + Duration::from_secs(1)).is_err(), "and the slot stays gone");
    }

    /// Red-team read of #1029, (d): no command but `answer` names the daemon's answer method, so nothing reaches it without the nonce.
    #[test]
    fn spec_138b_ac_17_only_the_answer_command_reaches_the_answer_method() {
        // Every source file of the bridge, present and future (second read: not a fixed list). `client.rs` defines the method.
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        walk(&dir, &mut files);
        assert!(files.len() >= 13, "the bridge's sources were found: {files:?}");
        for f in files {
            let file = f.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/");
            if file == "client.rs" {
                continue;
            }
            let src = std::fs::read_to_string(&f).unwrap();
            let prod = &src[..src.find("#[cfg(test)]").unwrap_or(src.len())];
            let uses = prod.matches("ApprovalResolve").count() + prod.matches("\"app.approval_resolve\"").count();
            assert_eq!(uses, usize::from(file == "lib.rs"), "{file} names the answer method");
        }
        let lib = include_str!("lib.rs");
        let at = lib.find("Method::ApprovalResolve").unwrap();
        assert!(lib[..at].rfind("\nfn ").is_some_and(|f| lib[f..].starts_with("\nfn answer(")), "the one use is in `answer`");
    }

    #[test]
    fn spec_138b_ac_17_a_nonce_under_500_ms_is_refused() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let a = n.issue(card("ap_1", H), None, t0).unwrap();
        assert_eq!(n.take(Some(&a), &card("ap_1", H), t0 + GUARD - Duration::from_millis(1)), Err(Refused::TooSoon));
        assert_eq!(n.take(Some(&a), &card("ap_1", H), t0 + GUARD), Err(Refused::Unknown), "a too-early try spends the nonce");
        // `guard_rearm`: after a layout change the item's nonce is void and the new one waits its own 500 ms.
        let b = n.issue(card("ap_1", H), None, t0).unwrap();
        let t1 = t0 + Duration::from_secs(3);
        let c = n.rearm(card("ap_1", H), None, t1).unwrap();
        assert_eq!(n.take(Some(&b), &card("ap_1", H), t1 + GUARD), Err(Refused::Unknown));
        assert_eq!(n.take(Some(&c), &card("ap_1", H), t1 + Duration::from_millis(100)), Err(Refused::TooSoon));
        // The too-early try spent `c`, so the item holds none to re-arm: the view asks afresh.
        assert_eq!(n.rearm(card("ap_1", H), None, t1), Err(NotIssued::NotDrawn));
        let d = n.issue(card("ap_1", H), None, t1).unwrap();
        let e = n.rearm(card("ap_1", H), None, t1 + Duration::from_millis(400)).unwrap();
        assert_eq!(n.take(Some(&d), &card("ap_1", H), t1 + GUARD), Err(Refused::Unknown), "re-armed: the old nonce is void");
        assert_eq!(n.take(Some(&e), &card("ap_1", H), t1 + GUARD), Err(Refused::TooSoon), "the wait starts again at the re-arm");
        let f = n.issue(card("ap_1", H), None, t1).unwrap();
        assert_eq!(n.take(Some(&f), &card("ap_1", H), t1 + GUARD), Ok(()));
        // Only a drawn item is re-armed.
        assert_eq!(n.rearm(card("ap_9", H), None, t1), Err(NotIssued::NotDrawn));
    }

    #[test]
    fn spec_138b_ac_17_a_nonce_is_issued_only_for_a_card_the_daemon_holds_with_that_hash() {
        let t0 = Instant::now();
        let list = json!([{"approval_id": "ap_1", "payload_blake3": H, "timeout_secs": 30}, {"approval_id": "ap_2", "payload_blake3": H, "timeout_secs": 0}]);
        assert_eq!(deadline_of(&list, &card("ap_1", H), t0), Ok(Some(t0 + Duration::from_secs(30))));
        assert_eq!(deadline_of(&list, &card("ap_2", H), t0), Ok(None));
        assert!(deadline_of(&list, &card("ap_1", H2), t0).is_err(), "a changed card");
        assert!(deadline_of(&list, &card("ap_3", H), t0).is_err(), "a card that is gone");
        assert!(deadline_of(&list, &card("raised:x", H), t0).is_err(), "a source card is not on the broker's list");
        assert!(deadline_of(&list, &card("rd_1", H), t0).is_err(), "a kind this app does not draw yet");
        assert_eq!(deadline_of(&json!("not a list"), &Bound::Form("lesson"), t0), Ok(None));
    }

    /// Spec 138b K1 (AC-14): a `source` card's nonce is issued only after `sources.cards` is read again and holds the card with that
    /// id and hash; `approval.list` is never what vouches for it, and a broker card is never vouched for by `sources.cards`.
    #[test]
    fn spec_138b_ac_14_a_source_cards_nonce_needs_the_card_on_sources_cards() {
        let t0 = Instant::now();
        let cards = json!({"cards": [{"id": "raised:rd_001", "mission_id": "m-1", "payload_blake3": H}]});
        assert_eq!(list_of(&card("raised:rd_001", H)), Some(ListOf::SourceCards));
        assert_eq!(list_of(&card("ap_1", H)), Some(ListOf::Approvals));
        assert_eq!(list_of(&Bound::Form("lesson")), None);
        assert_eq!(deadline_of(&cards, &card("raised:rd_001", H), t0), Ok(None), "no timeout: the lifetime bounds it");
        assert!(deadline_of(&cards, &card("raised:rd_001", H2), t0).is_err(), "the counts changed");
        assert!(deadline_of(&cards, &card("raised:rd_002", H), t0).is_err(), "answered, or never raised");
        assert!(deadline_of(&json!([{"approval_id": "raised:rd_001", "payload_blake3": H}]), &card("raised:rd_001", H), t0).is_err(), "only `sources.cards` vouches");
        assert!(deadline_of(&cards, &card("ap_1", H), t0).is_err(), "a broker card is not a source card");
        // The bridge reads the list the id names, and issues nothing when the read fails.
        let n = Nonces::new();
        let item = json!({"id": "raised:rd_001", "hash": H});
        let clock = move || t0;
        let asked = std::cell::Cell::new(None);
        let a = issue_for(&n, &item, false, |w| { asked.set(Some(w)); Ok(cards.clone()) }, &clock).unwrap();
        assert_eq!(asked.get(), Some(ListOf::SourceCards));
        assert!(issue_for(&n, &item, true, |_| Err("unknown method".to_string()), &clock).is_err());
        assert_eq!(n.take(Some(&a), &card("raised:rd_001", H), t0 + GUARD), Err(Refused::Unknown), "voided by the failed re-arm");
        let b = issue_for(&n, &item, false, |_| Ok(cards.clone()), &clock).unwrap();
        assert_eq!(n.take(Some(&b), &card("raised:rd_001", H), t0 + Duration::from_millis(499)), Err(Refused::TooSoon), "the 500 ms guard holds");
        let c = issue_for(&n, &item, false, |_| Ok(cards.clone()), &clock).unwrap();
        assert_eq!(n.take(Some(&c), &card("raised:rd_001", H), t0 + GUARD), Ok(()));
        assert_eq!(n.take(Some(&c), &card("raised:rd_001", H), t0 + GUARD), Err(Refused::Unknown), "used once");
        // The answer command spends the nonce against the card its arguments name, a source card's as any other's (red-team read of
        // #1047): the id and the hash, before the parameters are built.
        assert!(answer_bound(&json!({"approval_id": "raised:rd_001", "mission_id": "m-1", "payload_blake3": H, "choice": "reject", "nonce": "x"})) == card("raised:rd_001@m-1", H));
        let lib = include_str!("lib.rs");
        let answer = lib.split("fn answer(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        let (strip, take, build) = (answer.find("nonce::strip(&mut arg)").unwrap(), answer.find("nonces.take(presented.as_deref(), &nonce::answer_bound(&arg)").unwrap(), answer.find("answer::params(&arg)").unwrap());
        assert!(strip < take && take < build && !answer.contains("raised:"), "one path for every card: {answer}");
        // An item of no kind this app acts on is not read for at all.
        assert!(issue_for(&n, &json!({"id": "rd_001", "hash": H}), false, |_| panic!("no read for an unknown kind"), &clock).is_err());
    }

    /// Spec 138b AC-A10-6: raised ids are numbered in each mission. A nonce is of one mission's card: it is issued for the card that
    /// mission holds, answers no other mission's of the same id and hash, and drawing one leaves the other's alone.
    #[test]
    fn spec_138b_ac_a10_6_a_nonce_of_one_missions_card_answers_no_other_missions() {
        let (n, t0) = (Nonces::new(), Instant::now());
        let clock = move || t0;
        let later = t0 + GUARD;
        let list = json!({"cards": [{"id": "raised:rd_001", "mission_id": "m-a", "payload_blake3": H}, {"id": "raised:rd_001", "mission_id": "m-b", "payload_blake3": H}, {"id": "raised:rd_001", "mission_id": "m-c", "payload_blake3": H2}], "fetch_requests": []});
        let item = |m: &str| json!({"id": "raised:rd_001", "hash": H, "mission": m});
        let issue = |m: &str| issue_for(&n, &item(m), false, |_| Ok(list.clone()), &clock);
        let answer = |m: &str| answer_bound(&json!({"approval_id": "raised:rd_001", "mission_id": m, "payload_blake3": H, "decision": "reject"}));
        let (a, b) = (issue("m-a").unwrap(), issue("m-b").unwrap());
        assert_eq!(n.take(Some(&a), &answer("m-b"), later), Err(Refused::OtherItem));
        assert_eq!(n.take(Some(&b), &answer("m-b"), later), Ok(()), "drawing two cards of one id leaves each its nonce");
        assert!(issue("m-c").unwrap_err().contains("changed"), "its own mission's card, whose hash is another");
        assert!(issue("m-z").is_err() && issue("../m").is_err() && issue("").is_err());
        // With no mission named the id says one card only when one card has it.
        let bare = json!({"id": "raised:rd_001", "hash": H});
        assert!(issue_for(&n, &bare, false, |_| Ok(list.clone()), &clock).unwrap_err().contains("several missions"));
        assert!(issue_for(&n, &bare, false, |_| Ok(json!({"cards": [list["cards"][0]]})), &clock).is_ok());
        // A decision is read of its mission.
        let decision = |m: &str| json!({"id": "raised:rd_001", "hash": H, "mission": m, "of": "decision"});
        let of_b = json!({"mission_id": "m-b", "decision": {"id": "raised:rd_001", "payload_blake3": H}});
        assert!(issue_for(&n, &decision("m-a"), false, |_| Ok(of_b.clone()), &clock).is_err());
        let d = issue_for(&n, &decision("m-b"), false, |_| Ok(of_b.clone()), &clock).unwrap();
        assert_eq!(n.take(Some(&d), &decision_bound(&json!({"id": "raised:rd_001", "mission_id": "m-b", "payload_blake3": H})), later), Ok(()));
    }

    /// Spec 138b K2 (AC-15): a `fetch_request` card's nonce is issued only when `sources.cards` lists it under `fetch_requests` with that
    /// id and hash (a later run that updated the card in place changed its hash), and each tick re-arms: `guard_rearm` voids the nonce
    /// the window held and the new one, bound to the new ticks, waits its 500 ms, so the act after a tick waits too.
    #[test]
    fn spec_138b_ac_15_a_tick_rearms_the_guard() {
        let t0 = Instant::now();
        let items = json!([
            {"index": 0, "type": "url", "url": "https://www.a.example/x", "host": "www.a.example", "host_unicode": "www.a.example", "registrable": "a.example", "marks": []},
            {"index": 1, "type": "url", "url": "https://b.example/y?q=1", "host": "b.example", "host_unicode": "b.example", "registrable": "b.example", "marks": ["query_string"]},
            {"index": 2, "type": "query", "query": "\"Tide tables\" site:a.example", "provider": "brave"},
        ]);
        let listed = json!({"cards": [], "fetch_requests": [{"id": "raised:rd_002", "mission_id": "m-1", "topic_id": "tp_1", "payload_blake3": H, "items": items}]});
        assert_eq!(list_of(&card("raised:rd_002", H)), Some(ListOf::SourceCards));
        assert_eq!(deadline_of(&listed, &ticks("raised:rd_002", H, ""), t0), Ok(None), "no timeout: the lifetime bounds it");
        assert!(deadline_of(&listed, &ticks("raised:rd_002", H2, ""), t0).is_err(), "a later run updated the card: the hash changed");
        assert!(deadline_of(&listed, &ticks("raised:rd_003", H, ""), t0).is_err(), "answered, or never raised");
        assert!(deadline_in(&listed, &ticks("raised:rd_002", H, ""), Some(ListOf::Approvals), t0).is_err(), "only `sources.cards` vouches");
        assert!(deadline_of(&json!({"cards": [], "fetch_requests": [{"approval_id": "raised:rd_002", "payload_blake3": H}]}), &ticks("raised:rd_002", H, ""), t0).is_err(), "by its `id` only");
        // The window draws the card: a nonce bound to no ticks, good after 500 ms.
        let n = Nonces::new();
        let item = |sel: Value| json!({"id": "raised:rd_002", "hash": H, "selected": sel});
        let at = std::cell::Cell::new(t0);
        let clock = || at.get();
        let first = issue_for(&n, &item(json!([])), false, |w| { assert_eq!(w, ListOf::SourceCards); Ok(listed.clone()) }, &clock).unwrap();
        // A tick, 2 s later: the window calls `guard_rearm` with the new ticks. The nonce it held is void, and the new one is refused
        // until 500 ms pass.
        at.set(t0 + Duration::from_secs(2));
        let after_tick = issue_for(&n, &item(json!([0])), true, |_| Ok(listed.clone()), &clock).unwrap();
        assert_eq!(n.take(Some(&first), &ticks("raised:rd_002", H, ""), t0 + Duration::from_secs(3)), Err(Refused::Unknown), "the tick voided it");
        // A second tick: the nonce of the first is void in turn.
        at.set(t0 + Duration::from_secs(4));
        let again = issue_for(&n, &item(json!([0, 2])), true, |_| Ok(listed.clone()), &clock).unwrap();
        assert_eq!(n.take(Some(&after_tick), &ticks("raised:rd_002", H, "0"), t0 + Duration::from_secs(5)), Err(Refused::Unknown), "the second tick voided it");
        // The act right after a tick waits 500 ms: one sent sooner is refused, and its nonce is spent.
        assert_eq!(n.take(Some(&again), &ticks("raised:rd_002", H, "0,2"), t0 + Duration::from_secs(4) + Duration::from_millis(499)), Err(Refused::TooSoon), "the next act waits 500 ms");
        assert!(issue_for(&n, &item(json!([0, 2])), true, |_| Ok(listed.clone()), &clock).is_err(), "a spent nonce is not re-armed: the window asks for a new one");
        let fresh = issue_for(&n, &item(json!([0, 2])), false, |_| Ok(listed.clone()), &clock).unwrap();
        assert_eq!(n.take(Some(&fresh), &ticks("raised:rd_002", H, "0,2"), t0 + Duration::from_secs(4) + GUARD), Ok(()));
        // A re-arm for a card the daemon no longer lists as drawn leaves no nonce at all.
        let gone = json!({"cards": [], "fetch_requests": []});
        assert!(issue_for(&n, &item(json!([0])), true, |_| Ok(gone.clone()), &clock).is_err());
    }

    /// Red-team read of #1076, P1 1: a fetch card's nonce is bound to the ticks it was issued for. An approve that sends other ticks is
    /// refused (an old unticked nonce cannot approve any set), a decline is allowed whatever was ticked, and a nonce is never issued
    /// without ticks, with ticks past the card's items, or for a card the app would not draw whole.
    #[test]
    fn spec_138b_ac_15_a_fetch_nonce_is_bound_to_its_ticks_and_to_a_drawable_card() {
        let t0 = Instant::now();
        let url = |i: u64, over: Value| {
            let mut v = json!({"index": i, "type": "url", "url": "https://pub.example/a", "host": "pub.example", "host_unicode": "pub.example", "registrable": "pub.example", "marks": []});
            v.as_object_mut().unwrap().extend(over.as_object().unwrap().clone());
            v
        };
        let with = |items: Value| json!({"cards": [], "fetch_requests": [{"id": "raised:rd_002", "mission_id": "m-1", "payload_blake3": H, "items": items}]});
        let good = with(json!([url(0, json!({})), url(1, json!({}))]));
        let n = Nonces::new();
        let clock = move || t0;
        let issue = |list: &Value, sel: Value| issue_for(&n, &json!({"id": "raised:rd_002", "hash": H, "mission": "m-1", "selected": sel}), false, |_| Ok(list.clone()), &clock);
        let approve = |sel: Value| answer_bound(&json!({"approval_id": "raised:rd_002", "mission_id": "m-1", "payload_blake3": H, "choice": "approve", "selected": sel}));
        let decline = answer_bound(&json!({"approval_id": "raised:rd_002", "mission_id": "m-1", "payload_blake3": H, "choice": "decline"}));
        // An unticked nonce approves nothing; a nonce for [0] approves [0] only.
        let unticked = issue(&good, json!([])).unwrap();
        assert_eq!(n.take(Some(&unticked), &approve(json!([0, 1])), t0 + GUARD), Err(Refused::OtherItem));
        let zero = issue(&good, json!([0])).unwrap();
        assert_eq!(n.take(Some(&zero), &approve(json!([1])), t0 + GUARD), Err(Refused::OtherItem));
        let zero = issue(&good, json!([0])).unwrap();
        assert_eq!(n.take(Some(&zero), &approve(json!([0])), t0 + GUARD), Ok(()));
        let malformed = issue(&good, json!([1])).unwrap();
        assert_eq!(n.take(Some(&malformed), &approve(json!([1, 1])), t0 + GUARD), Err(Refused::OtherItem), "malformed ticks match no nonce");
        // A decline is allowed whatever was ticked, and with an unticked nonce.
        let some = issue(&good, json!([0, 1])).unwrap();
        assert_eq!(n.take(Some(&some), &decline, t0 + GUARD), Ok(()));
        let none = issue(&good, json!([])).unwrap();
        assert_eq!(n.take(Some(&none), &decline, t0 + GUARD), Ok(()));
        // No ticks at all, ticks past the items, or malformed ticks: no nonce.
        assert!(issue_for(&n, &json!({"id": "raised:rd_002", "hash": H}), false, |_| Ok(good.clone()), &clock).is_err(), "a fetch card's nonce needs its ticks");
        assert!(issue(&good, json!([2])).is_err(), "a tick past the items");
        assert!(issue(&good, json!([1, 0])).is_err() && issue(&good, json!(["0"])).is_err() && issue(&good, json!([10])).is_err());
        // A source card's nonce carries no ticks, and ticks never vouch for one.
        let source = json!({"cards": [{"id": "raised:rd_002", "payload_blake3": H}], "fetch_requests": []});
        assert!(issue(&source, json!([])).is_err());
        assert!(issue_for(&n, &json!({"id": "raised:rd_002", "hash": H}), false, |_| Ok(source.clone()), &clock).is_ok());
        // A card the app would not draw whole gets no nonce: what `card.ts` refuses, refused here too.
        let bad: Vec<Value> = vec![
            json!([]),
            json!((0..11).map(|i| url(i, json!({}))).collect::<Vec<_>>()),
            json!([url(1, json!({}))]),
            json!([url(0, json!({"url": "http://pub.example/a"}))]),
            json!([url(0, json!({"url": "https://user@pub.example/a"}))]),
            json!([url(0, json!({"url": "https://pub.example@evil.example/a", "host": "evil.example", "registrable": "evil.example"}))]),
            json!([url(0, json!({"url": "https://pub.example:444/a"}))]),
            json!([url(0, json!({"url": "https://pub.example/\u{202e}x"}))]),
            json!([url(0, json!({"url": "https://pub.example/<script>"}))]),
            json!([url(0, json!({"url": "https://g\u{456}thub.com/", "host": "g\u{456}thub.com", "registrable": "g\u{456}thub.com"}))]),
            json!([url(0, json!({"registrable": "other.example"}))]),
            json!([url(0, json!({"url": "https://xpub.example/a", "host": "xpub.example"}))]),
            json!([url(0, json!({"url": "https://1.2.3.4/a", "host": "1.2.3.4", "registrable": "1.2.3.4"}))]),
            json!([url(0, json!({"marks": ["tracking"]}))]),
            json!([{"index": 0, "type": "query", "query": "x", "provider": "Brave Search"}]),
            json!([{"index": 0, "type": "query", "query": "x".repeat(1001), "provider": "brave"}]),
            json!([{"index": 0, "type": "file", "url": "file:///etc/passwd"}]),
        ];
        for items in bad {
            assert!(!fetch_card_ok(&with(items.clone())["fetch_requests"][0]), "{items}");
            assert!(issue(&with(items.clone()), json!([])).is_err(), "{items}");
        }
        assert!(fetch_card_ok(&json!({"items": [url(0, json!({"url": "https://www.pub.example/a?b#c", "host": "www.pub.example"})), {"index": 1, "type": "query", "query": "\"x\" site:pub.example", "provider": "brave_2"}]})));
        // Parsing the window's item: ticks must be well formed, or it is no item.
        assert!(Bound::of(&json!({"id": "raised:rd_002", "hash": H, "selected": [3, 1]})).is_none());
        assert!(Bound::of(&json!({"id": "raised:rd_002", "hash": H, "selected": "0"})).is_none());
        assert!(Bound::of(&json!({"id": "raised:rd_002", "hash": H, "selected": [0, 3]})) == Some(ticks("raised:rd_002", H, "0,3")));
    }

    #[test]
    fn spec_138b_ac_17_the_nonce_is_stripped_and_never_reaches_disk_or_a_log() {
        let n = Nonces::new();
        let t0 = Instant::now();
        let a = n.issue(card("ap_1", H), None, t0).unwrap();
        let mut arg = json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow", "nonce": a});
        assert_eq!(strip(&mut arg).as_deref(), Some(a.as_str()));
        assert!(arg.get("nonce").is_none());
        assert!(!arg.to_string().contains(&a));
        // The daemon's parameters never carry it, even when it is left in.
        let left = json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow", "nonce": a});
        assert!(!crate::answer::params(&left).unwrap().to_string().contains(&a));
        // No refusal's words hold it.
        for r in [Refused::Missing, Refused::Unknown, Refused::OtherItem, Refused::Expired, Refused::TooSoon] {
            assert!(!r.words().contains(&a) && !r.words().is_empty());
        }
        // Nothing in this file or in the commands that handle a nonce opens a file or writes a log line.
        let own = include_str!("nonce.rs");
        let own = &own[..own.find("#[cfg(test)]").unwrap()];
        for w in ["println!", "eprintln!", "dbg!", "log::", "tracing::", "std::fs", "File::", "OpenOptions", "Debug for Nonces", "derive(Debug)]\npub struct Nonces"] {
            assert!(!own.contains(w), "nonce.rs: {w}");
        }
        let lib = include_str!("lib.rs");
        for name in ["nonce", "guard_rearm", "answer"] {
            let body = lib.split(&format!("fn {name}(")).nth(1).and_then(|s| s.split("\n}\n").next()).unwrap_or_else(|| panic!("fn {name} is gone"));
            for w in ["println!", "eprintln!", "dbg!", "log::", "std::fs", "{:?}"] {
                assert!(!body.contains(w), "lib.rs fn {name}: {w}");
            }
        }
    }

    #[test]
    fn spec_138b_ac_17_a_decision_or_digest_answer_without_a_fresh_nonce_is_refused() {
        // The answer command (the one bound act on main; decisions and digest answers take this path from P2) strips the nonce and
        // spends it before it builds the daemon's parameters, and refuses without asking the daemon.
        let lib = include_str!("lib.rs");
        let body = lib.split("fn answer(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        let at = |s: &str| body.find(s).unwrap_or_else(|| panic!("`{s}` is gone from answer"));
        let (strip_at, take_at, params_at, call_at) = (at("nonce::strip("), at(".take("), at("answer::params("), at("bridge.request("));
        // Red-team P2 (c): the nonce is spent before the arguments are checked, so a malformed answer still uses it up.
        assert!(strip_at < take_at && take_at < params_at && params_at < call_at, "the nonce is stripped and spent before the parameters are built and the daemon is asked");
        // An answer with each kind of bad nonce is refused; a fresh one for the same card and hash passes once.
        let n = Nonces::new();
        let t0 = Instant::now();
        let ok = n.issue(card("ap_1", H), None, t0).unwrap();
        let other = n.issue(card("ap_2", H), None, t0).unwrap();
        let arg = |nonce: Option<&str>| {
            let mut a = json!({"approval_id": "ap_1", "workspace": "ws_test", "payload_blake3": H, "decision": "allow"});
            if let Some(x) = nonce {
                a["nonce"] = json!(x);
            }
            a
        };
        // As `answer` does it: strip, spend against the card the arguments name, then build the parameters.
        let act = |mut a: Value, now: Instant| {
            let nonce = strip(&mut a);
            n.take(nonce.as_deref(), &answer_bound(&a), now).map_err(|r| r.words().to_string())?;
            crate::answer::params(&a).ok_or_else(|| "not an answer".to_string())
        };
        assert_eq!(act(arg(None), t0 + GUARD), Err(Refused::Missing.words().into()));
        assert_eq!(act(arg(Some(&other)), t0 + GUARD), Err(Refused::OtherItem.words().into()));
        assert!(act(arg(Some(&ok)), t0 + GUARD).is_ok());
        assert_eq!(act(arg(Some(&ok)), t0 + GUARD), Err(Refused::Unknown.words().into()));
        // A malformed answer still spends the nonce it carried.
        let fresh = n.issue(card("ap_1", H), None, t0).unwrap();
        let mut bad = arg(Some(&fresh));
        bad["decision"] = json!("approve");
        assert_eq!(act(bad, t0 + GUARD), Err("not an answer".into()));
        assert_eq!(act(arg(Some(&fresh)), t0 + GUARD), Err(Refused::Unknown.words().into()));
    }

    /// Spec 138b AC-17 and AC-24 (P2): a decision card's nonce is issued only when `app.decision_get` still names the decision with the
    /// hash drawn; a `raised:` id is read there only when the window drew it on the generic card; the decide command spends the nonce
    /// against the decision its arguments name, before the parameters are built.
    #[test]
    fn spec_138b_ac_17_a_decision_cards_nonce_needs_the_decision_on_app_decision_get() {
        let t0 = Instant::now();
        let one = |id: &str, h: &str| json!({"mission_id": "m-1", "decision": {"id": id, "payload_blake3": h}, "answer": {"method": "app.decision_resolve"}});
        assert_eq!(list_for(&json!({"id": "raised:rd_001", "hash": H, "of": "decision"}), &card("raised:rd_001", H)), Some(ListOf::Decision));
        assert_eq!(list_for(&json!({"id": "raised:rd_001", "hash": H}), &card("raised:rd_001", H)), Some(ListOf::SourceCards), "a source card stays K1's");
        assert_eq!(list_for(&json!({"id": "digest:ln_1", "hash": H}), &card("digest:ln_1", H)), Some(ListOf::Decision));
        assert_eq!(list_for(&json!({"id": "ap_1", "hash": H, "of": "decision"}), &card("ap_1", H)), Some(ListOf::Approvals), "`of` picks nothing else");
        let d = Some(ListOf::Decision);
        assert_eq!(deadline_in(&one("raised:rd_001", H), &card("raised:rd_001", H), d, t0), Ok(None));
        assert!(deadline_in(&one("raised:rd_001", H2), &card("raised:rd_001", H), d, t0).is_err(), "changed since it was drawn");
        assert!(deadline_in(&one("raised:rd_002", H), &card("raised:rd_001", H), d, t0).is_err(), "another decision");
        assert!(deadline_in(&json!({"cards": [{"id": "raised:rd_001", "payload_blake3": H}]}), &card("raised:rd_001", H), d, t0).is_err(), "only the decision read vouches");
        let n = Nonces::new();
        let item = json!({"id": "digest:ln_1", "hash": H, "mission": "m-1"});
        let clock = move || t0;
        let asked = std::cell::Cell::new(None);
        let a = issue_for(&n, &item, false, |w| { asked.set(Some(w)); Ok(one("digest:ln_1", H)) }, &clock).unwrap();
        assert_eq!(asked.get(), Some(ListOf::Decision));
        let spend = |nonce: &str, at: Instant| n.take(Some(nonce), &decision_bound(&json!({"act": "answer", "id": "digest:ln_1", "payload_blake3": H, "choice_id": "keep"})), at);
        assert_eq!(spend(&a, t0 + Duration::from_millis(499)), Err(Refused::TooSoon));
        assert_eq!(spend(&a, t0 + GUARD), Err(Refused::Unknown), "a refused act spent it");
        let b = issue_for(&n, &item, false, |_| Ok(one("digest:ln_1", H)), &clock).unwrap();
        assert_eq!(n.take(Some(&b), &decision_bound(&json!({"id": "digest:ln_1", "payload_blake3": H2})), t0 + GUARD), Err(Refused::OtherItem), "another hash");
        let c = issue_for(&n, &item, false, |_| Ok(one("digest:ln_1", H)), &clock).unwrap();
        assert_eq!(spend(&c, t0 + GUARD), Ok(()));
        assert!(issue_for(&n, &item, false, |_| Err("no digest item is waiting".into()), &clock).is_err(), "a decision the daemon no longer names gets no nonce");
        // The decide command: strip, spend against the named decision, then build the parameters.
        let lib = include_str!("lib.rs");
        let decide = lib.split("fn decide(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        let (strip, take, build) = (decide.find("nonce::strip(&mut arg)").unwrap(), decide.find("nonces.take(presented.as_deref(), &nonce::decision_bound(&arg)").unwrap(), decide.find("answer::decision_params(&arg)").unwrap());
        assert!(strip < take && take < build, "{decide}");
    }

    /// Red-team read of #1068 (P1): following a Council is bound like an answer: its nonce is issued only while `observe.state` holds that
    /// Council with the verdict's hash drawn, and the request command spends it, against the Council the arguments name, before it checks
    /// the parameters.
    #[test]
    fn spec_138b_a_council_follow_needs_a_fresh_nonce_for_the_verdict_drawn() {
        let t0 = Instant::now();
        let state = |h: &str| json!({"councils": [{"task_id": "t_0001", "verdict_blake3": h}]});
        let c = card("council:t_0001", H);
        assert_eq!(list_of(&c), Some(ListOf::Council));
        assert_eq!(deadline_in(&state(H), &c, Some(ListOf::Council), t0), Ok(None));
        assert!(deadline_in(&state(H2), &c, Some(ListOf::Council), t0).is_err(), "the verdict changed");
        assert!(deadline_in(&json!({"councils": []}), &c, Some(ListOf::Council), t0).is_err(), "no such Council");
        let n = Nonces::new();
        let clock = move || t0;
        let a = issue_for(&n, &json!({"id": "council:t_0001", "hash": H}), false, |_| Ok(state(H)), &clock).unwrap();
        let follow = json!({"council_id": "t_0001", "verdict_blake3": H, "option": 1});
        assert!(council_bound(&follow) == c);
        assert_eq!(n.take(Some(&a), &council_bound(&json!({"council_id": "t_0001", "verdict_blake3": H2})), t0 + GUARD), Err(Refused::OtherItem));
        let b = issue_for(&n, &json!({"id": "council:t_0001", "hash": H}), false, |_| Ok(state(H)), &clock).unwrap();
        assert_eq!(n.take(Some(&b), &council_bound(&follow), t0 + Duration::from_millis(100)), Err(Refused::TooSoon));
        let lib = include_str!("lib.rs");
        let request = lib.split("fn request(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        let (strip, take, build) = (request.find("nonce::strip(&mut arg)").unwrap(), request.find("nonces.take(presented.as_deref(), &nonce::council_bound(&arg)").unwrap(), request.find("ask::request(&what, &arg)").unwrap());
        assert!(strip < take && take < build, "{request}");
    }

    /// Spec 138b P4a (AC-17, AC-24): a pin of a reply or a document is bound like an answer. Its nonce is issued only while the daemon holds
    /// that reply in that mission (`observe.state`'s `mission_id` and `output_blake3`) or serves that document (`kb.get`'s `blake3`) with
    /// the hash drawn; the export is a form, and there is no typed-pin form (red-team read of #1071). The `pin` and `export_mission`
    /// commands spend the nonce before they check anything else.
    #[test]
    fn spec_138b_p4a_a_pin_needs_a_fresh_nonce_for_the_reply_or_document_drawn() {
        let t0 = Instant::now();
        let state = |m: &str, h: &str| json!({"mission_id": m, "tasks": {"t_0003": {"output_blake3": h}}});
        let r = card("reply:m-1:t_0003", H);
        assert_eq!(list_of(&r), Some(ListOf::Reply));
        assert_eq!(deadline_in(&state("m-1", H), &r, Some(ListOf::Reply), t0), Ok(None));
        assert!(deadline_in(&state("m-1", H2), &r, Some(ListOf::Reply), t0).is_err(), "the reply changed");
        assert!(deadline_in(&state("m-2", H), &r, Some(ListOf::Reply), t0).is_err(), "another mission");
        assert!(deadline_in(&state("m-1", ""), &r, Some(ListOf::Reply), t0).is_err(), "no finished reply");
        let d = card("doc:m-1:0123456789abcdef01234567", H);
        assert_eq!(list_of(&d), Some(ListOf::Doc));
        assert_eq!(deadline_in(&json!({"status": 200, "body": {"blake3": H}}), &d, Some(ListOf::Doc), t0), Ok(None));
        assert!(deadline_in(&json!({"status": 200, "body": {"blake3": H2}}), &d, Some(ListOf::Doc), t0).is_err());
        assert!(deadline_in(&json!({"status": 404, "body": {}}), &d, Some(ListOf::Doc), t0).is_err());
        assert!(Bound::of(&json!({"form": "export"})) == Some(Bound::Form("export")));
        assert!(Bound::of(&json!({"form": "pin"})).is_none(), "no typed-pin form");
        let n = Nonces::new();
        let clock = move || t0;
        let a = issue_for(&n, &json!({"id": "reply:m-1:t_0003", "hash": H}), false, |_| Ok(state("m-1", H)), &clock).unwrap();
        assert_eq!(n.take(Some(&a), &card("reply:m-2:t_0003", H), t0 + GUARD), Err(Refused::OtherItem), "a reply's nonce names its mission");
        assert!(issue_for(&n, &json!({"id": "reply:m-1:t_0003", "hash": H}), false, |_| Ok(state("m-1", H2)), &clock).is_err(), "no nonce for a changed reply");
        let lib = include_str!("lib.rs");
        for (cmd, bound) in [("fn pin(", "nonces.take(presented.as_deref(), &export::pin_bound(&arg)"), ("fn export_mission(", "nonces.take(presented.as_deref(), &nonce::Bound::Form(\"export\")")] {
            let body = lib.split(cmd).nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
            let (strip, take) = (body.find("nonce::strip(&mut arg)").unwrap(), body.find(bound).unwrap_or_else(|| panic!("{cmd}: {body}")));
            let first_check = ["export::pin_params(", "arg[\"scope\"]"].iter().filter_map(|c| body.find(c)).min().unwrap();
            assert!(strip < take && take < first_check, "{cmd}: {body}");
        }
        // The window's pin item is rebuilt by the bridge before a nonce is issued: the id is never the window's.
        let issue = lib.split("fn issue_nonce(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        assert!(issue.contains("export::pin_item(&item)"), "{issue}");
    }

    /// Spec 138b P3 (AC-17 on its acts): a handoff's, the session's and a mission's nonce is issued only for what the daemon names with
    /// that hash now, the act spends it before its parameters are built, and a nonce for one item does not serve another.
    #[test]
    fn spec_138b_p3_handoff_session_and_mission_acts_are_bound_and_guarded() {
        let t0 = Instant::now();
        let h = card("handoff:ho_host_abcdef0123456789", H);
        assert_eq!(list_of(&h), Some(ListOf::Handoff));
        let got = |hash: &str| json!({"handoff": {"handoff_id": "ho_host_abcdef0123456789", "payload_blake3": hash}});
        assert_eq!(deadline_in(&got(H), &h, Some(ListOf::Handoff), t0), Ok(None));
        assert!(deadline_in(&got(H2), &h, Some(ListOf::Handoff), t0).is_err(), "the handoff changed");
        assert!(deadline_in(&json!({"handoff": {"handoff_id": "ho_host_ffffffff", "payload_blake3": H}}), &h, Some(ListOf::Handoff), t0).is_err(), "another handoff");
        let missions = json!({"mission_id": "m-now", "session_blake3": H, "missions": [{"mission_id": "m-earlier", "mission_blake3": H2}]});
        let (s, m) = (card("session:m-now", H), card("mission:m-earlier", H2));
        assert_eq!((list_of(&s), list_of(&m)), (Some(ListOf::Missions), Some(ListOf::Missions)));
        assert_eq!(deadline_in(&missions, &s, Some(ListOf::Missions), t0), Ok(None));
        assert_eq!(deadline_in(&missions, &m, Some(ListOf::Missions), t0), Ok(None));
        assert!(deadline_in(&missions, &card("session:m-now", H2), Some(ListOf::Missions), t0).is_err(), "another session began");
        assert!(deadline_in(&missions, &card("mission:m-earlier", H), Some(ListOf::Missions), t0).is_err(), "the row changed");
        assert!(deadline_in(&missions, &card("mission:m-gone", H2), Some(ListOf::Missions), t0).is_err(), "no such mission");
        let n = Nonces::new();
        let clock = move || t0;
        let a = issue_for(&n, &json!({"id": "mission:m-earlier", "hash": H2}), false, |_| Ok(missions.clone()), &clock).unwrap();
        let open = json!({"act": "open_mission", "mission_id": "m-earlier", "payload_blake3": H2});
        assert_eq!(n.take(Some(&a), &crate::work::bound(&json!({"act": "resume", "handoff_id": "m-earlier", "payload_blake3": H2})).unwrap(), t0 + GUARD), Err(Refused::OtherItem), "another kind of item");
        let b = issue_for(&n, &json!({"id": "mission:m-earlier", "hash": H2}), false, |_| Ok(missions.clone()), &clock).unwrap();
        assert_eq!(n.take(Some(&b), &crate::work::bound(&open).unwrap(), t0 + Duration::from_millis(100)), Err(Refused::TooSoon));
        let c = issue_for(&n, &json!({"id": "mission:m-earlier", "hash": H2}), false, |_| Ok(missions.clone()), &clock).unwrap();
        assert_eq!(n.take(Some(&c), &crate::work::bound(&open).unwrap(), t0 + GUARD), Ok(()));
        // The command is the window check and then `work::act`, which spends the nonce before the parameters are checked (its behaviour is
        // tested in `spec_138b_p6_the_bridge_sends_no_rpc_without_the_banner_s_nonce`).
        let lib = include_str!("lib.rs");
        let cmd = lib.split("fn work_act(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
        assert!(cmd.contains("work::act(&nonces, arg.unwrap_or(Value::Null), std::time::Instant::now(), |method, params| bridge.request(method, params))"), "{cmd}");
        assert!(!cmd.contains("bridge.call") && cmd.matches("bridge.").count() == 1, "the one send is through `work::act`: {cmd}");
        assert_eq!(crate::work::UNBOUND, ["recovery_pause"]);
    }

    /// Spec 138b P6 (AC-17, AC-24): Resume's nonce is issued only for the banner the daemon still lists with that hash, in that mission;
    /// there is no timer form (no app timers, the operator's decision of 2026-12-11).
    #[test]
    fn spec_138b_p6_the_restart_banner_is_bound_by_its_hash() {
        let t0 = Instant::now();
        let b = card("recovery:m-tides", H);
        assert_eq!(list_of(&b), Some(ListOf::Recovery));
        let snap = |m: &str, h: &str| serde_json::json!({"mission_id": m, "recovery": {"recovery_blake3": h, "tasks": []}});
        assert_eq!(deadline_in(&snap("m-tides", H), &b, Some(ListOf::Recovery), t0), Ok(None));
        assert!(deadline_in(&snap("m-tides", H2), &b, Some(ListOf::Recovery), t0).is_err(), "the banner changed");
        assert!(deadline_in(&snap("m-other", H), &b, Some(ListOf::Recovery), t0).is_err(), "another mission's banner");
        assert!(Bound::of(&serde_json::json!({"form": "timer"})).is_none(), "no timer form");
    }

    /// Red-team read of #1129, P1 (g): at the bridge's entry for acts (`work_act`'s body, `work::act`), a Resume with a missing, early,
    /// reused or wrong-item nonce, or a hash that does not match its nonce's, sends no RPC; one with the banner's nonce after 500 ms sends exactly the ids drawn. "Leave paused"
    /// sends with no nonce, and a nonce passed with it is taken out and never sent.
    #[test]
    fn spec_138b_p6_the_bridge_sends_no_rpc_without_the_banner_s_nonce() {
        use std::cell::RefCell;
        let t0 = Instant::now();
        let n = Nonces::new();
        let snap = serde_json::json!({"mission_id": "m-tides", "recovery": {"recovery_blake3": H, "tasks": [{"task_id": "t_0001"}, {"task_id": "t_0002"}]}});
        let clock = move || t0;
        let issue = |id: &str, h: &str| issue_for(&n, &serde_json::json!({"id": id, "hash": h}), false, |_| Ok(snap.clone()), &clock);
        let sent: RefCell<Vec<(crate::client::Method, Value)>> = RefCell::new(vec![]);
        let send = |m, p| {
            sent.borrow_mut().push((m, p));
            Ok(serde_json::json!({"ok": true}))
        };
        let resume = |nonce: Option<&str>| {
            let mut a = serde_json::json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_0001", "t_0002"]});
            if let Some(x) = nonce {
                a["nonce"] = serde_json::json!(x);
            }
            a
        };
        assert!(crate::work::act(&n, resume(None), t0 + GUARD, send).is_err(), "missing");
        let early = issue("recovery:m-tides", H).unwrap();
        assert!(crate::work::act(&n, resume(Some(&early)), t0 + Duration::from_millis(100), send).is_err(), "early");
        let used = issue("recovery:m-tides", H).unwrap();
        assert!(crate::work::act(&n, resume(Some(&used)), t0 + GUARD, send).is_ok(), "the banner's nonce, after 500 ms");
        assert!(crate::work::act(&n, resume(Some(&used)), t0 + GUARD, send).is_err(), "reused");
        assert!(issue("recovery:m-other", H).is_err(), "no nonce for another mission's banner");
        let other = issue_for(&n, &serde_json::json!({"id": "mission:m-old", "hash": H}), false, |_| Ok(serde_json::json!({"missions": [{"mission_id": "m-old", "mission_blake3": H}]})), &clock).unwrap();
        assert!(crate::work::act(&n, resume(Some(&other)), t0 + GUARD, send).is_err(), "wrong item: a mission row's nonce");
        // A hash other than the one the nonce was issued for (a mismatch at the bridge). A nonce and hash that matched when issued but
        // went stale afterwards pass here and are refused by the daemon, with nothing marked or started:
        // `app_restart::tests::spec_138b_ac_24_a_banner_changed_after_the_draw_resumes_nothing`.
        let issued_for_h = issue("recovery:m-tides", H).unwrap();
        let mut mismatch = resume(Some(&issued_for_h));
        mismatch["payload_blake3"] = serde_json::json!(H2);
        assert!(crate::work::act(&n, mismatch, t0 + GUARD, send).is_err(), "a hash mismatch: another banner's hash than the nonce's");
        let malformed = issue("recovery:m-tides", H).unwrap();
        let mut bad = resume(Some(&malformed));
        bad["task_ids"] = serde_json::json!(["t_0001", "../x"]);
        assert!(crate::work::act(&n, bad, t0 + GUARD, send).is_err(), "a malformed act");
        assert!(crate::work::act(&n, resume(Some(&malformed)), t0 + GUARD, send).is_err(), "its nonce was spent all the same");
        assert_eq!(sent.borrow().len(), 1, "one RPC only: {:?}", sent.borrow());
        assert_eq!(sent.borrow()[0], (crate::client::Method::RecoveryResume, serde_json::json!({"mission": "m-tides", "payload_blake3": H, "task_ids": ["t_0001", "t_0002"]})));
        let pause = serde_json::json!({"act": "recovery_pause", "mission_id": "m-tides", "nonce": "ab".repeat(16)});
        assert!(crate::work::act(&n, pause, t0, send).is_ok());
        assert_eq!(sent.borrow()[1], (crate::client::Method::RecoveryPause, serde_json::json!({"mission_id": "m-tides"})), "no nonce sent");
    }
}
