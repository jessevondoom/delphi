//! Source triage (`specs/098` §20.3 R4 and R8): at the end of a research run, each untrusted host whose pages the run kept is noted,
//! so the operator can trust it, reject it, or leave it for now.
//!
//! **List or cards (`specs/098` §22.2, amendment 098-A3 Part T).** By default (`[research] triage = "list"`, [`Mode::List`]) a run
//! raises no card: a host past R8's thresholds is listed by `delphi sources pending` and on one line of the weekly digest, and the
//! operator answers it with `delphi sources trust|reject|not-now <host>` at a terminal. `triage = "cards"` raises one `source` card
//! per such host, at most [`CARDS_PER_RUN`] a run, as before. In list mode a `source` card's answer is refused from every surface.
//!
//! Everything a card shows is computed here by code: the host as the daemon fetched it (its ASCII form, with the Unicode form beside
//! it for an internationalised name) and counts. No title, snippet or quote from a page reaches a card. Pure functions over the run's
//! counts and a small state file; the daemon raises the cards (`service`), and answering one is the operator's act alone.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The key a run's result carries its per-host counts under, for the daemon only: removed before any reader sees the result.
pub const TRIAGE: &str = "source_triage";
/// Cards one run may raise (`specs/098` §20.3 R4).
pub const CARDS_PER_RUN: usize = 5;
/// Days an unanswered card stays open (R8); the host stays noted after it.
pub const EXPIRY_DAYS: i64 = 14;
/// What a caller that is not an operator keystroke is told when it answers trust or reject (`specs/098` §20.3 R7).
pub const KEYSTROKE_ONLY: &str = "trusting or rejecting a source is the operator's keystroke: answer it in the app's card view, or run `delphi sources trust <host>` or `delphi sources reject <host>` at a terminal. Here a source card takes `not now` only.";
/// What an answer to a `source` card is told in list mode (`specs/098` §22.2 item 2): refused, nothing written.
pub const LIST_MODE: &str = "source triage is a list here (`[research] triage = \"list\"`), so a source card is not answered: run `delphi sources pending` at a terminal, then `delphi sources trust <host> --kind <kind>`, `delphi sources reject <host>` or `delphi sources not-now <host>`. Nothing was written.";
/// Hosts the weekly digest's line names (`specs/098` §22.2 item 3).
pub const DIGEST_HOSTS: usize = 5;

/// `[research] triage` (`specs/098` §22.2 item 1): how hosts awaiting triage reach the operator. Read when the daemon starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The default: no card; `delphi sources pending` and the weekly digest list the hosts.
    #[default]
    List,
    /// One card of kind `source` per host, at most [`CARDS_PER_RUN`] a run (§20.3 R4).
    Cards,
}

impl Mode {
    /// `"list"` or `"cards"`; anything else is `None` (the caller keeps the default).
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "list" => Some(Mode::List),
            "cards" => Some(Mode::Cards),
            _ => None,
        }
    }
}

/// The card's choices, in order: id and label.
pub const CHOICES: [(&str, &str); 3] = [("trust", "Trust this source"), ("reject", "Reject this source"), ("not_now", "Not now")];
const HOSTS_MAX: usize = 2000;

/// `[research] triage_min_runs`, `triage_min_claims` and `triage_snooze_days` (R8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thresholds {
    pub min_runs: u32,
    pub min_claims: u32,
    pub snooze_days: i64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds { min_runs: 2, min_claims: 3, snooze_days: 30 }
    }
}

/// What one run kept from one host, counted by code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostCount {
    /// Distinct pages of the host that a kept claim cites.
    pub pages: u32,
    /// Kept claims citing the host.
    pub claims: u32,
    /// Of those, claims whose quote the run found in the host's page.
    pub quotes_found: u32,
    /// Of those, claims another claim disagrees with.
    pub contested: u32,
    /// Of those, claims the validator found false.
    pub disproved: u32,
}

/// One kept claim, as the counts need it: its source addresses, which of them had the quote found, and how it reads.
pub struct KeptClaim<'a> {
    pub urls: &'a [String],
    pub quotes: &'a [String],
    pub contested: bool,
    pub disproved: bool,
}

/// The exact host of a fetched address, as a trust entry would name it: lower case, ASCII (punycode for an internationalised name),
/// without a trailing dot. A numeric port and a `user@` part are dropped, never kept or shown (`specs/098` §22.2 item 1). `None` for
/// an address with no host, an IP address, an internal name, or a name that after IDNA holds anything but lower-case letters, digits,
/// `.` and `-` (a control character included).
pub fn host_of(url: &str) -> Option<String> {
    let authority = crate::verify_source::authority_of(url)?;
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if authority.is_empty() || authority.starts_with('[') {
        return None;
    }
    let name = match authority.rsplit_once(':') {
        Some((h, port)) if port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => authority,
    };
    let name = name.trim_end_matches('.');
    let h = if name.is_ascii() { name.to_ascii_lowercase() } else { idna::domain_to_ascii(name).ok()? };
    let shaped = !h.is_empty() && h.len() <= 253 && h.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-') && !h.starts_with('.') && !h.contains("..");
    (shaped && !delphi_adapter::research::trusted::is_internal_host(&h)).then_some(h)
}

/// The Unicode form of an internationalised host, when it differs from the ASCII form.
pub fn unicode_of(ascii: &str) -> Option<String> {
    if !ascii.split('.').any(|l| l.starts_with("xn--")) {
        return None;
    }
    let (u, r) = idna::domain_to_unicode(ascii);
    (r.is_ok() && u != ascii).then_some(u)
}

/// The run's counts by exact host.
pub fn count(claims: &[KeptClaim<'_>]) -> BTreeMap<String, HostCount> {
    let mut out: BTreeMap<String, HostCount> = BTreeMap::new();
    let mut pages: BTreeMap<String, std::collections::BTreeSet<String>> = BTreeMap::new();
    for c in claims {
        let mut seen: Vec<String> = Vec::new();
        for (i, url) in c.urls.iter().enumerate() {
            let Some(h) = host_of(url) else { continue };
            pages.entry(h.clone()).or_default().insert(url.clone());
            let e = out.entry(h.clone()).or_default();
            if !seen.contains(&h) {
                e.claims += 1;
                e.contested += u32::from(c.contested);
                e.disproved += u32::from(c.disproved);
                seen.push(h.clone());
            }
            if c.quotes.get(i).is_some_and(|q| !q.trim().is_empty()) {
                e.quotes_found += 1;
            }
        }
    }
    for (h, p) in pages {
        if let Some(e) = out.get_mut(&h) {
            e.pages = p.len() as u32;
        }
    }
    for e in out.values_mut() {
        e.quotes_found = e.quotes_found.min(e.claims);
    }
    out
}

/// The counts as the result carries them under [`TRIAGE`].
pub fn to_json(counts: &BTreeMap<String, HostCount>) -> Value {
    json!(counts.iter().map(|(h, c)| json!({"host": h, "pages": c.pages, "claims": c.claims, "quotes_found": c.quotes_found, "contested": c.contested, "disproved": c.disproved})).collect::<Vec<_>>())
}

/// The counts back from [`to_json`]; an entry that is not one is skipped.
pub fn from_json(v: &Value) -> BTreeMap<String, HostCount> {
    let n = |e: &Value, k: &str| e[k].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32;
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let h = e["host"].as_str().and_then(|h| host_of(&format!("https://{h}/")))?;
            Some((h, HostCount { pages: n(e, "pages"), claims: n(e, "claims"), quotes_found: n(e, "quotes_found"), contested: n(e, "contested"), disproved: n(e, "disproved") }))
        })
        .collect()
}

/// What the daemon remembers of one host between runs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    pub runs: u32,
    pub claims: u32,
    pub last_run: String,
    pub snoozed_until: Option<String>,
    /// The open card: its decision id, its mission and when it was raised.
    pub card: Option<(String, String, String)>,
}

/// The triage state of a workspace: `research/source-triage.json`, written by the daemon only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub hosts: BTreeMap<String, Seen>,
}

pub fn path(ws_dir: &Path) -> PathBuf {
    ws_dir.join("research/source-triage.json")
}

impl State {
    /// The state on disk; an absent or unreadable file is an empty state (triage starts again; nothing is trusted by it).
    pub fn load(ws_dir: &Path) -> State {
        let Ok(text) = std::fs::read_to_string(path(ws_dir)) else { return State::default() };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return State::default() };
        let mut st = State::default();
        for (h, e) in v["hosts"].as_object().into_iter().flatten() {
            let Some(h) = host_of(&format!("https://{h}/")) else { continue };
            let s = |k: &str| e[k].as_str().map(str::to_string);
            let card = match (e["card"]["id"].as_str(), e["card"]["mission"].as_str(), e["card"]["raised"].as_str()) {
                (Some(i), Some(m), Some(r)) => Some((i.to_string(), m.to_string(), r.to_string())),
                _ => None,
            };
            st.hosts.insert(h, Seen { runs: e["runs"].as_u64().unwrap_or(0) as u32, claims: e["claims"].as_u64().unwrap_or(0) as u32, last_run: s("last_run").unwrap_or_default(), snoozed_until: s("snoozed_until"), card });
        }
        st
    }

    pub fn to_json(&self) -> Value {
        let hosts: serde_json::Map<String, Value> = self
            .hosts
            .iter()
            .map(|(h, s)| {
                (h.clone(), json!({"runs": s.runs, "claims": s.claims, "last_run": s.last_run, "snoozed_until": s.snoozed_until, "card": s.card.as_ref().map(|(i, m, r)| json!({"id": i, "mission": m, "raised": r}))}))
            })
            .collect();
        json!({"version": 1, "hosts": hosts})
    }

    pub fn save(&self, ws_dir: &Path) -> std::io::Result<()> {
        let p = path(ws_dir);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        delphi_core::lock::write_atomic(&p, &serde_json::to_vec_pretty(&self.to_json()).unwrap_or_default())
    }

    /// The operator answered `not now` (or the card was otherwise closed without a trust choice): the host is silent for the snooze.
    pub fn snooze(&mut self, host: &str, now: &str, t: &Thresholds) {
        let e = self.hosts.entry(host.to_string()).or_default();
        e.card = None;
        e.snoozed_until = Some(add_days(now, t.snooze_days));
    }

    /// The card for `host` was answered with trust or reject: it is closed, and the host is not offered again (its entry decides).
    pub fn answered(&mut self, host: &str) {
        if let Some(e) = self.hosts.get_mut(host) {
            e.card = None;
        }
    }

    /// Every open card is closed as R8's 14-day expiry closes one: the host stays noted (`specs/098` §22.2 item 2, a daemon that
    /// starts in list mode). How many were closed.
    pub fn expire_cards(&mut self) -> usize {
        let mut n = 0;
        for e in self.hosts.values_mut() {
            n += usize::from(e.card.take().is_some());
        }
        n
    }
}

/// The lock a process holds while it reads, changes and writes the triage state: the daemon and `delphi sources not-now` are
/// separate processes (the daemon's own writers also hold `service::SOURCE_TRIAGE`).
pub fn lock_path(ws_dir: &Path) -> PathBuf {
    ws_dir.join("research/.source-triage.lock")
}

/// Load the state, let `f` change it, and save it when `f` says so, holding [`lock_path`] throughout (given up after 5 seconds).
pub fn update<T>(ws_dir: &Path, f: impl FnOnce(&mut State) -> (bool, T)) -> std::io::Result<T> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    delphi_core::lock::with_lock_until(&lock_path(ws_dir), deadline, || {
        let mut st = State::load(ws_dir);
        let (save, out) = f(&mut st);
        if save {
            st.save(ws_dir)?;
        }
        Ok(out)
    })?
}

/// One host awaiting triage, as `delphi sources pending` and the digest show it: the host and counts, never page text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub host: String,
    pub runs: u32,
    pub claims: u32,
}

/// The hosts awaiting triage (`specs/098` §22.2 item 1): noted, past R8's thresholds, not snoozed by `not now`, with no open card,
/// and still `untrusted` (not on a trusted list, not rejected). Most claims first, then by host.
pub fn pending(st: &State, now: &str, t: &Thresholds, untrusted: &dyn Fn(&str) -> bool) -> Vec<Pending> {
    let mut out: Vec<Pending> = st
        .hosts
        .iter()
        .filter(|(h, e)| {
            let card_open = e.card.as_ref().is_some_and(|(_, _, raised)| !later(now, &add_days(raised, EXPIRY_DAYS)));
            let snoozed = e.snoozed_until.as_deref().is_some_and(|until| later(until, now));
            (e.runs >= t.min_runs || e.claims >= t.min_claims) && !card_open && !snoozed && host_of(&format!("https://{h}/")).as_deref() == Some(h.as_str()) && untrusted(h)
        })
        .map(|(h, e)| Pending { host: h.clone(), runs: e.runs, claims: e.claims })
        .collect();
    out.sort_by(|a, b| b.claims.cmp(&a.claims).then_with(|| a.host.cmp(&b.host)));
    out
}

/// Text drawn inert: every control, bidirectional-formatting and zero-width character written as `\u{..}`, so a name cannot reorder
/// or hide what is shown beside it.
pub fn inert(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let hidden = c.is_control() || matches!(c, '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}');
        if hidden {
            out.push_str(&format!("\\u{{{:04X}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// A host as the pending list and the digest show it: the ASCII form, and its Unicode form beside it, inert, only when they differ.
pub fn shown(host: &str) -> String {
    match unicode_of(host) {
        Some(u) => format!("{host} ({})", inert(&u)),
        None => host.to_string(),
    }
}

/// The lines of `delphi sources pending`: one per host, counts only.
pub fn pending_lines(list: &[Pending]) -> Vec<String> {
    list.iter().map(|p| format!("{}  seen in {} run(s), {} claim(s) kept", shown(&p.host), p.runs, p.claims)).collect()
}

/// The weekly digest's line (`specs/098` §22.2 item 3), or `None` when no host awaits triage.
pub fn digest_line(list: &[Pending]) -> Option<String> {
    if list.is_empty() {
        return None;
    }
    let named: Vec<String> = list.iter().take(DIGEST_HOSTS).map(|p| format!("{} ({})", shown(&p.host), p.claims)).collect();
    let (n, verb) = (list.len(), if list.len() == 1 { "host awaits" } else { "hosts await" });
    Some(format!("{n} {verb} triage: {}; `delphi sources pending` lists them.", named.join(", ")))
}

/// `at` plus `days`, as RFC 3339; `at` unreadable gives `at` itself, which never silences anything.
fn add_days(at: &str, days: i64) -> String {
    use delphi_core::time::{format_unix_millis, parse_rfc3339};
    parse_rfc3339(at).map(|t| format_unix_millis(t + days * 86_400, 0)).unwrap_or_else(|| at.to_string())
}

/// Whether `a` is later than `b`, both RFC 3339; unreadable compares as not later.
fn later(a: &str, b: &str) -> bool {
    use delphi_core::time::parse_rfc3339;
    match (parse_rfc3339(a), parse_rfc3339(b)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// One card to raise: the host and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub host: String,
    pub runs: u32,
    pub count: HostCount,
}

/// A run ended: count each untrusted host it kept pages from as seen once more, close cards past their expiry, and return the hosts
/// to offer, most claims first, at most [`CARDS_PER_RUN`]. `untrusted` says whether a host may be offered at all (not on the trusted
/// list and not blocked). A host is offered once it has been seen in `min_runs` runs or kept `min_claims` claims in all, unless it is
/// snoozed or already has an open card.
pub fn after_run(st: &mut State, run_id: &str, counts: &BTreeMap<String, HostCount>, now: &str, t: &Thresholds, untrusted: &dyn Fn(&str) -> bool) -> Vec<Offer> {
    let mut offers: Vec<Offer> = Vec::new();
    for (h, c) in counts {
        if c.claims == 0 || !untrusted(h) {
            continue;
        }
        if !st.hosts.contains_key(h) && st.hosts.len() >= HOSTS_MAX {
            continue;
        }
        let e = st.hosts.entry(h.clone()).or_default();
        if e.last_run != run_id {
            e.runs = e.runs.saturating_add(1);
            e.claims = e.claims.saturating_add(c.claims);
            e.last_run = run_id.to_string();
        }
        if let Some((_, _, raised)) = &e.card {
            if later(now, &add_days(raised, EXPIRY_DAYS)) {
                e.card = None;
            } else {
                continue;
            }
        }
        if e.snoozed_until.as_deref().is_some_and(|until| later(until, now)) {
            continue;
        }
        if e.runs >= t.min_runs || e.claims >= t.min_claims {
            offers.push(Offer { host: h.clone(), runs: e.runs, count: c.clone() });
        }
    }
    offers.sort_by(|a, b| b.count.claims.cmp(&a.count.claims).then_with(|| a.host.cmp(&b.host)));
    offers.truncate(CARDS_PER_RUN);
    offers
}

/// The arguments of `decision.raised` for one offer: counts and fixed words only. `related` is the exact host, which the answer
/// acts on.
pub fn card(o: &Offer) -> Value {
    let shown = match unicode_of(&o.host) {
        Some(u) => format!("{} ({})", o.host, u),
        None => o.host.clone(),
    };
    let c = &o.count;
    json!({
        "kind": "source",
        "title": format!("Trust {} as a source?", o.host),
        "summary": format!(
            "{shown} is not on the trusted list. Seen in {} research run(s). This run kept {} claim(s) from {} page(s) of it; the quote was found in the page for {}; {} contested; {} disproved. Its claims open in their own view, as untrusted text.",
            o.runs, c.claims, c.pages, c.quotes_found, c.contested, c.disproved
        ),
        "choices": CHOICES.iter().map(|(i, l)| json!({"id": i, "label": l, "reversible": true})).collect::<Vec<_>>(),
        "related": o.host,
    })
}

/// What a `source` card's list entry carries beside its text, for a client that shows the counts as fields (`specs/098` §20.3 R4).
pub fn evidence(o: &Offer) -> Value {
    let c = &o.count;
    json!({"host": o.host, "host_unicode": unicode_of(&o.host), "runs": o.runs, "pages": c.pages, "claims": c.claims, "quotes_found": c.quotes_found, "contested": c.contested, "disproved": c.disproved})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn counts_are_by_exact_host_and_a_claim_counts_once_per_host() {
        let (u1, q1) = (s(&["https://pub.example/a", "https://pub.example/b", "https://other.example/x"]), s(&["found", "", "found"]));
        let (u2, q2) = (s(&["https://Pub.Example./a"]), s(&["found"]));
        let (u3, q3) = (s(&["https://www.pub.example/c", "http://10.0.0.1/x"]), s(&["", "x"]));
        let claims = [
            KeptClaim { urls: &u1, quotes: &q1, contested: true, disproved: false },
            KeptClaim { urls: &u2, quotes: &q2, contested: false, disproved: true },
            KeptClaim { urls: &u3, quotes: &q3, contested: false, disproved: false },
        ];
        let c = count(&claims);
        assert_eq!(c["pub.example"], HostCount { pages: 3, claims: 2, quotes_found: 2, contested: 1, disproved: 1 }, "two addresses of one page differ only in case and the trailing dot, but the URL text differs");
        assert_eq!(c["www.pub.example"].claims, 1, "an exact host: www. is its own entry");
        assert_eq!(c["other.example"], HostCount { pages: 1, claims: 1, quotes_found: 1, contested: 1, disproved: 0 });
        assert!(!c.contains_key("10.0.0.1"), "an address is never offered");
        assert_eq!(host_of("https://Bücher.Example:8443/x"), Some("xn--bcher-kva.example".to_string()), "an IDN is kept in its ASCII form, without the port");
        assert_eq!((host_of("https://[::1]/x"), host_of("https://localhost/")), (None, None));
        assert_eq!(host_of("https://u@pub.example/").as_deref(), Some("pub.example"), "a user part is dropped (specs/098 §22.2)");
        assert_eq!(from_json(&to_json(&c)), c);
    }

    #[test]
    fn a_host_is_offered_after_two_runs_or_three_claims_and_never_twice_while_its_card_is_open() {
        let t = Thresholds::default();
        let mut st = State::default();
        let one = BTreeMap::from([("a.example".to_string(), HostCount { pages: 1, claims: 1, ..Default::default() })]);
        let none = |_: &str| true;
        assert!(after_run(&mut st, "r-1", &one, "2026-12-05T00:00:00Z", &t, &none).is_empty(), "one run, one claim: not yet");
        assert!(after_run(&mut st, "r-1", &one, "2026-12-05T00:00:00Z", &t, &none).is_empty(), "the same run counts once");
        let o = after_run(&mut st, "r-2", &one, "2026-12-06T00:00:00Z", &t, &none);
        assert_eq!((o.len(), o[0].runs), (1, 2), "the second run offers it");
        st.hosts.get_mut("a.example").unwrap().card = Some(("rd_001".into(), "m".into(), "2026-12-06T00:00:00Z".into()));
        assert!(after_run(&mut st, "r-3", &one, "2026-12-10T00:00:00Z", &t, &none).is_empty(), "an open card is not raised again");
        assert_eq!(after_run(&mut st, "r-4", &one, "2026-12-21T00:00:00Z", &t, &none).len(), 1, "after 14 days the card expired and the host is offered again");
        let many = BTreeMap::from([("b.example".to_string(), HostCount { claims: 3, ..Default::default() })]);
        assert_eq!(after_run(&mut st, "r-5", &many, "2026-12-21T00:00:00Z", &t, &none).len(), 1, "three claims in one run is enough");
        let trusted = |h: &str| h != "b.example";
        assert!(after_run(&mut st, "r-6", &many, "2026-12-21T00:00:00Z", &t, &trusted).is_empty(), "a trusted or blocked host is never offered");
    }

    #[test]
    fn not_now_silences_a_host_for_the_snooze_and_a_run_offers_at_most_five() {
        let t = Thresholds::default();
        let mut st = State::default();
        let all = |_: &str| true;
        let counts: BTreeMap<String, HostCount> = (0..8).map(|i| (format!("h{i}.example"), HostCount { claims: 3 + i, ..Default::default() })).collect();
        let o = after_run(&mut st, "r-1", &counts, "2026-12-05T00:00:00Z", &t, &all);
        assert_eq!(o.len(), CARDS_PER_RUN);
        assert_eq!(o[0].host, "h7.example", "most claims first");
        st.snooze("h7.example", "2026-12-05T00:00:00Z", &t);
        assert_eq!(st.hosts["h7.example"].snoozed_until.as_deref(), Some("2027-01-04T00:00:00.000Z"));
        let only = BTreeMap::from([("h7.example".to_string(), counts["h7.example"].clone())]);
        assert!(after_run(&mut st, "r-2", &only, "2026-12-20T00:00:00Z", &t, &all).is_empty(), "snoozed for 30 days");
        assert_eq!(after_run(&mut st, "r-3", &only, "2027-01-05T00:00:00Z", &t, &all).len(), 1, "and offered after it");
        let ws = tempfile::tempdir().unwrap();
        st.save(ws.path()).unwrap();
        assert_eq!(State::load(ws.path()), st, "the state reads back whole");
    }

    /// `specs/098` AC 098-A3-10: the pending list shows counts only; an address with a port or a user part is listed by its host name;
    /// an IP address, an internal name or a host with a control character is not listed; an IDN is shown in punycode with its Unicode
    /// form beside it, drawn inert, in the pending list and the digest alike.
    #[test]
    fn pending_list_shows_counts_and_normalized_hosts_only() {
        let u = |v: &[&str]| s(v);
        let (u1, q1) = (u(&["https://user:pw@pub.example:8443/a", "https://evil.example@pub.example/b"]), u(&["found", ""]));
        let (u2, q2) = (u(&["https://10.0.0.1/x", "https://[::1]/y", "https://localhost/z", "https://intranet/w", "https://bad\u{7}host.example/v", "https://ctl\u{202E}name.example/"]), u(&["", "", "", "", "", ""]));
        let (u3, q3) = (u(&["https://Bücher.Example/p"]), u(&["found"]));
        let claims = [
            KeptClaim { urls: &u1, quotes: &q1, contested: false, disproved: false },
            KeptClaim { urls: &u1, quotes: &q1, contested: false, disproved: false },
            KeptClaim { urls: &u1, quotes: &q1, contested: false, disproved: false },
            KeptClaim { urls: &u2, quotes: &q2, contested: false, disproved: false },
            KeptClaim { urls: &u3, quotes: &q3, contested: false, disproved: false },
        ];
        let counts = count(&claims);
        assert_eq!(counts.keys().collect::<Vec<_>>(), ["pub.example", "xn--bcher-kva.example"], "the port and user part dropped; addresses, internal names and control characters never noted");
        let t = Thresholds::default();
        let mut st = State::default();
        let now = "2026-12-18T00:00:00Z";
        after_run(&mut st, "r-1", &counts, now, &t, &|_| true);
        let list = pending(&st, now, &t, &|_| true);
        assert_eq!(list, vec![Pending { host: "pub.example".into(), runs: 1, claims: 3 }], "only the host past R8's thresholds (3 claims); the IDN with one claim in one run is not yet");
        after_run(&mut st, "r-2", &counts, now, &t, &|_| true);
        let list = pending(&st, now, &t, &|_| true);
        assert_eq!(list.iter().map(|p| (p.host.as_str(), p.runs, p.claims)).collect::<Vec<_>>(), [("pub.example", 2, 6), ("xn--bcher-kva.example", 2, 2)]);
        let lines = pending_lines(&list);
        assert_eq!(lines, ["pub.example  seen in 2 run(s), 6 claim(s) kept", "xn--bcher-kva.example (bücher.example)  seen in 2 run(s), 2 claim(s) kept"]);
        assert!(lines.iter().all(|l| !l.contains("found") && !l.contains("8443") && !l.contains("user") && !l.contains("evil")), "counts and the host only: {lines:?}");
        let digest = digest_line(&list).unwrap();
        assert!(digest.contains("xn--bcher-kva.example (bücher.example) (2)"), "the digest draws the host the same way: {digest}");
        // A trusted or rejected host, a snoozed one and one with an open card are not listed.
        assert!(pending(&st, now, &t, &|h| h != "pub.example").iter().all(|p| p.host != "pub.example"));
        st.snooze("pub.example", now, &t);
        st.hosts.get_mut("xn--bcher-kva.example").unwrap().card = Some(("rd_001".into(), "m".into(), now.into()));
        assert!(pending(&st, now, &t, &|_| true).is_empty());
        assert_eq!(st.expire_cards(), 1);
        assert_eq!(pending(&st, now, &t, &|_| true).len(), 1, "an expired card leaves the host listed");
        // Inert: a Unicode form is drawn with its control, bidirectional and zero-width characters escaped.
        assert_eq!(inert("a\u{202E}b\u{7}c\u{200B}d"), "a\\u{202E}b\\u{0007}c\\u{200B}d");
        assert_eq!(shown("plain.example"), "plain.example", "no Unicode form when the two are the same");
    }

    #[test]
    fn the_card_shows_counts_and_the_exact_host_with_its_unicode_form_and_no_page_text() {
        let o = Offer { host: "xn--bcher-kva.example".into(), runs: 2, count: HostCount { pages: 2, claims: 4, quotes_found: 3, contested: 1, disproved: 0 } };
        let c = card(&o);
        let raise = crate::decision_raised::parse(&c).unwrap();
        assert_eq!((raise.kind.as_str(), raise.related.as_str()), ("source", "xn--bcher-kva.example"));
        assert_eq!(raise.choices.iter().map(|(i, _, _)| i.as_str()).collect::<Vec<_>>(), ["trust", "reject", "not_now"]);
        assert!(raise.summary.starts_with("xn--bcher-kva.example (bücher.example) is not on the trusted list. Seen in 2 research run(s). This run kept 4 claim(s) from 2 page(s)"), "{}", raise.summary);
        assert_eq!(evidence(&o)["host_unicode"], "bücher.example");
        assert_eq!(unicode_of("plain.example"), None);
        // Nothing but the host and counts goes in: the card is built from an `Offer`, which has no field for page text.
        assert_eq!(c.as_object().unwrap().keys().collect::<Vec<_>>(), ["choices", "kind", "related", "summary", "title"]);
    }
}
