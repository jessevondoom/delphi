//! The address check of the `fetch_request` card (`specs/098` §20.10 D1b, slice A1-S6a), moved with the fetcher (delphi).
//!
//! - **What an item is.** A page address re-validated here: https only, no credentials, no explicit port, a host that passes triage's
//!   shape rules and is not an IP address, internal or rejected by the operator. Each is shown in full and in ASCII (the form that would
//!   be fetched), with both forms of its host, its registrable domain, and a mark for a query string, a fragment or a path over 120
//!   characters.
//!
//! Cut (notes/PROVENANCE.md, "Fetch and readers"): the card itself (raising, storing, answering, the continuation and its grant), the
//! recall-query items, and the daemon service they ran in. They depended on `decision_raised`, `mission`, `research_method`,
//! `research_run`, `research_record` and the daemon's RPC server, none of which moved.

use serde_json::{json, Value};
use std::path::Path;

/// At most this many items on one card (§20.10 D1b).
pub const MAX_ITEMS: usize = 10;
/// The fixed marks an item may carry.
pub const MARKS: [&str; 3] = ["query_string", "fragment", "long_path"];
const LONG_PATH: usize = 120;

/// The fetch key of an https URL: the address without its fragment, or `None` when it is not https or its authority is empty or carries
/// a user part or a space. Moved from the engine's `research_observed::key`.
fn key(url: &str) -> Option<String> {
    let u = url.trim();
    let rest = u.strip_prefix("https://")?;
    let auth = rest.split(['/', '?', '#']).next()?;
    if auth.is_empty() || auth.contains('@') || auth.contains(' ') {
        return None;
    }
    let no_fragment = u.split('#').next().unwrap_or(u);
    Some(no_fragment.to_string())
}

/// One item of the card for `url` at `index`, or `None` when the URL cannot be shown unambiguously or must not be fetched.
pub fn item(index: usize, url: &str, home: Option<&Path>) -> Option<Value> {
    // Parsed only, as the fetcher will read it (`fact_fetch::Address`); nothing here sends.
    let u = crate::fact_fetch::Address::parse(url.trim()).ok()?;
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() || u.port().is_some() {
        return None;
    }
    let ascii = u.as_str().to_string();
    let host = crate::hosts::host_of(&ascii)?;
    if host.parse::<std::net::Ipv4Addr>().is_ok() {
        return None;
    }
    if let Some(h) = home {
        if crate::operator_sources::fetch_refusal(h, &host).is_some() {
            return None;
        }
    }
    let (unicode, _) = idna::domain_to_unicode(&host);
    let mut marks: Vec<&str> = Vec::new();
    if u.query().is_some_and(|q| !q.is_empty()) {
        marks.push(MARKS[0]);
    }
    if u.fragment().is_some() {
        marks.push(MARKS[1]);
    }
    if u.path().chars().count() > LONG_PATH {
        marks.push(MARKS[2]);
    }
    Some(json!({"index": index, "type": "url", "url": ascii, "host": host, "host_unicode": unicode, "registrable": delphi_core::source_hosts::site_of(&host), "marks": marks}))
}

/// The card's items from a run's refused addresses, in order, deduplicated by fetch key, at most [`MAX_ITEMS`].
pub fn items(urls: &[String], home: Option<&Path>) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for u in urls {
        if out.len() >= MAX_ITEMS {
            break;
        }
        let Some(probe) = item(out.len(), u, home) else {
            continue;
        };
        let Some(k) = probe["url"].as_str().and_then(key) else {
            continue;
        };
        if seen.insert(k) {
            out.push(probe);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_ascii_with_both_host_forms_its_registrable_domain_and_its_marks() {
        let i = item(0, "https://a.b.foo.co.uk/p?q=1#f", None).unwrap();
        assert_eq!((i["host"].as_str(), i["registrable"].as_str()), (Some("a.b.foo.co.uk"), Some("foo.co.uk")));
        assert_eq!(i["marks"], json!(["query_string", "fragment"]));
        assert_eq!(item(0, "https://foo.co.uk/", None).unwrap()["registrable"], "foo.co.uk");
        // 098-A1-F3: on a shared-hosting platform the card names the tenant, never the platform.
        assert_eq!(item(0, "https://cdn.evil.workers.dev/x", None).unwrap()["registrable"], "evil.workers.dev");
        assert_eq!(item(0, "https://proj.appspot.com/", None).unwrap()["registrable"], "proj.appspot.com");
        let idn = item(1, "https://bücher.example/ä", None).unwrap();
        assert_eq!((idn["host"].as_str(), idn["host_unicode"].as_str()), (Some("xn--bcher-kva.example"), Some("bücher.example")));
        assert_eq!(idn["url"], "https://xn--bcher-kva.example/%C3%A4", "shown as it would be fetched");
        let raw = item(2, "https://xn--bcher-kva.example/", None).unwrap();
        assert_eq!(raw["host_unicode"], "bücher.example");
        assert_eq!(item(3, &format!("https://long.example/{}", "a".repeat(130)), None).unwrap()["marks"], json!(["long_path"]));
        assert_eq!(item(4, "https://plain.example/a", None).unwrap()["marks"], json!([]));
    }

    #[test]
    fn what_cannot_be_shown_unambiguously_or_fetched_is_left_off() {
        for u in
            ["http://plain.example/", "https://user:pw@plain.example/", "https://plain.example@evil.example/", "https://1.2.3.4/", "https://[::1]/", "https://localhost/", "https://plain.example:8443/", "ftp://plain.example/", "not a url"]
        {
            assert!(item(0, u, None).is_none(), "{u}");
        }
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        std::fs::write(crate::operator_sources::file(home.path()), "[[source]]\nhost = \"bad.example\"\nreuse = \"full\"\nblock = true\n").unwrap();
        assert!(item(0, "https://www.bad.example/", Some(home.path())).is_none(), "a rejected host is never offered");
        assert!(item(0, "https://good.example/", Some(home.path())).is_some());
    }

    #[test]
    fn items_are_deduplicated_indexed_in_order_and_capped_at_ten() {
        let urls: Vec<String> = ["https://a.example/1", "https://a.example/1#x", "http://skip.example/"].iter().map(|s| s.to_string()).chain((0..20).map(|i| format!("https://n{i}.example/"))).collect();
        let got = items(&urls, None);
        assert_eq!(got.len(), MAX_ITEMS);
        assert_eq!(got.iter().map(|i| i["index"].as_u64().unwrap()).collect::<Vec<_>>(), (0..10).collect::<Vec<u64>>());
        assert_eq!((got[0]["url"].as_str(), got[1]["url"].as_str()), (Some("https://a.example/1"), Some("https://n0.example/")), "a fragment does not make a second page");
    }
}
