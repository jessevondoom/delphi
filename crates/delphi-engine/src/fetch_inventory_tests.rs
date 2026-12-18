//! The daemon's fetch entry points, as an inventory that gates every merge (`specs/098` §22.1 item 5, AC 098-A3-17).
//!
//! A scan of this crate's sources finds every place that makes an HTTP client (the request builders): each must be registered below,
//! and a site that sends a source request must call the operator's block check (`fetch_refusal` in `operator_sources`) before its
//! first request and before each redirect hop. Then each source entry point is run with an unparseable and with an unreadable
//! operator list against a server that counts connections: it must refuse with none.
//!
//! The source entry points: `fact_fetch`'s fetcher (its first request and each redirect hop), which the validator and held-page
//! rechecks, the archive copy, the host-claim refetch and a one-shot grant all reach (their files are registered as callers); a
//! research run's pictures, through [`crate::operator_sources::Guarded`]; and corroboration's `rejects`, which sends nothing.

use std::collections::BTreeMap;
use std::path::Path;

/// The block check's call, spelled so this file is not itself counted as a reader of the block (`operator_sources`'s boundary test).
const BLOCK_CHECK: &str = concat!("operator_sources::", "fetch_refusal(");

/// What can open a connection to the web from the daemon's own code.
const MARKERS: [&str; 7] = ["Client::builder(", "HttpTransport::new(", "TcpStream::connect(", "reqwest::get(", "blocking::get(", "UdpSocket::bind(", "Client::new("];

/// The functions of the fetcher that send a source request; every caller outside it is registered in [`FETCHER_CALLERS`].
const FETCHER_ENTRIES: [&str; 3] = ["fetch_snapshot(", "fetch_snapshot_checked(", "fetch_catalog("];

type Files = BTreeMap<String, String>;
type Check = fn(&Files) -> Result<(), String>;

enum Kind {
    /// Sends source requests: the check must hold.
    Source(Check),
    /// Sends no source request (a provider, an identity service, a search engine): why. A transport made here may still carry a
    /// research run's pictures, which [`pictures_are_guarded`] checks wherever it is made.
    Other(&'static str),
}

struct Site {
    file: &'static str,
    marker: &'static str,
    count: usize,
    kind: Kind,
}

/// Every request builder in the daemon's code. A new one fails the scan until it is registered here.
const INVENTORY: &[Site] = &[
    Site { file: "fact_fetch.rs", marker: "Client::builder(", count: 1, kind: Kind::Source(fetcher_checks_first_and_every_hop) },
    Site { file: "quota.rs", marker: "Client::builder(", count: 1, kind: Kind::Other("a provider's usage endpoint, not a source") },
    Site { file: "boot.rs", marker: "Client::builder(", count: 1, kind: Kind::Other("the Google identity lookup for a connector, not a source") },
    Site { file: "fact_run.rs", marker: "HttpTransport::new(", count: 1, kind: Kind::Other("the DOI handle lookup at doi.org, not a source") },
    Site { file: "fact_serve.rs", marker: "HttpTransport::new(", count: 1, kind: Kind::Other("the contradiction search's engines, not a source") },
    Site { file: "page_run.rs", marker: "HttpTransport::new(", count: 2, kind: Kind::Other("search engines, not a source") },
    Site { file: "library.rs", marker: "HttpTransport::new(", count: 1, kind: Kind::Source(pictures_are_guarded) },
    Site { file: "service.rs", marker: "HttpTransport::new(", count: 6, kind: Kind::Source(pictures_are_guarded) },
];

/// The files that call the fetcher, each a registered source entry point: the research host's page reads and archive, the library's
/// add and recheck, the archive copy, the validator's source check, the validator run and acquisition.
const FETCHER_CALLERS: [&str; 6] = ["research_host.rs", "library.rs", "library_archive.rs", "verify_source.rs", "fact_run.rs", "library_acquire.rs"];

/// The production part of a source file: up to its test module.
fn production(text: &str) -> &str {
    let re = regex::Regex::new(r"#\[cfg\(test\)\]\s*\n\s*(pub(\(crate\))? )?mod \w+ \{").unwrap();
    re.find(text).map_or(text, |m| &text[..m.start()])
}

/// The body of the first function whose signature contains `sig`: from it to the next line that closes an item at the left margin.
fn body<'a>(text: &'a str, sig: &str) -> Option<&'a str> {
    let at = text.find(sig)?;
    let rest = &text[at..];
    Some(&rest[..rest.find("\n}\n").unwrap_or(rest.len())])
}

fn before(text: &str, first: &str, then: &str) -> bool {
    matches!((text.find(first), text.find(then)), (Some(a), Some(b)) if a < b)
}

/// `fact_fetch`: `vet` reads the block before it resolves a name, `fetch_raw` vets before its first request and vets each redirect
/// target before it follows it, and every public entry goes through `fetch_raw`.
fn fetcher_checks_first_and_every_hop(files: &Files) -> Result<(), String> {
    let text = files.get("fact_fetch.rs").ok_or("fact_fetch.rs is missing")?;
    let vet = body(text, "async fn vet(").ok_or("fact_fetch.rs has no `vet`")?;
    if !before(vet, BLOCK_CHECK, "lookup_host") {
        return Err("fact_fetch.rs: `vet` does not call the block check before it resolves the host".into());
    }
    let raw = body(text, "async fn fetch_raw(").ok_or("fact_fetch.rs has no `fetch_raw`")?;
    if !before(raw, "vet(", ".send()") {
        return Err("fact_fetch.rs: `fetch_raw` does not call the block check before its first request".into());
    }
    let hop = raw.split_once("is_redirection()").map(|(_, r)| r.split_once("continue;").map_or(r, |(h, _)| h)).ok_or("fact_fetch.rs: `fetch_raw` has no redirect branch")?;
    if !hop.contains("vet(policy, &next)") {
        return Err("fact_fetch.rs: `fetch_raw` follows a redirect hop without the block check".into());
    }
    if raw.matches(".send()").count() != 1 || text.matches(".send()").count() != 1 {
        return Err("fact_fetch.rs: a request is sent outside `fetch_raw`'s checked loop".into());
    }
    for entry in FETCHER_ENTRIES {
        let b = body(text, &format!("pub async fn {entry}")).ok_or_else(|| format!("fact_fetch.rs: no `{entry}`"))?;
        if !b.contains("fetch_raw(") && !FETCHER_ENTRIES.iter().any(|e| *e != entry && b.contains(e)) {
            return Err(format!("fact_fetch.rs: `{entry}` does not go through `fetch_raw`"));
        }
    }
    if files.iter().any(|(_, t)| t.contains("operator_home: None") || t.contains("operator_home = None")) {
        return Err("a fetch policy is made with no operator home".into());
    }
    for (name, t) in files {
        let calls = |e: &str| t.match_indices(e).any(|(i, _)| !t[..i].ends_with("fn ") && !t[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_'));
        if name != "fact_fetch.rs" && t.contains("fact_fetch") && FETCHER_ENTRIES.iter().any(|e| calls(e)) && !FETCHER_CALLERS.contains(&name.as_str()) {
            return Err(format!("{name} calls the fetcher and is not registered as an entry point"));
        }
    }
    Ok(())
}

/// A transport may carry a research run's pictures: every picture request goes through `research_images::process_some`, and every
/// call of it is given the guard, which reads the block before each request (so before each redirect hop `get_bytes` follows).
fn pictures_are_guarded(files: &Files) -> Result<(), String> {
    let images = files.get("research_images.rs").ok_or("research_images.rs is missing")?;
    for (name, t) in files {
        let n = t.matches("images::get_bytes(").count() + t.matches("images::resolve(").count();
        if n > 0 && name != "research_images.rs" {
            return Err(format!("{name} fetches pictures outside `research_images`"));
        }
    }
    let calls: Vec<&str> = images.match_indices("process_some(").filter(|(i, _)| !images[..*i].ends_with("fn ")).map(|(i, _)| &images[i..]).collect();
    if calls.is_empty() || calls.iter().any(|c| !c.starts_with("process_some(&guarded,")) {
        return Err("research_images.rs: a picture capture is not given the operator's guard".into());
    }
    if images.matches("operator_sources::Guarded {").count() != calls.len() {
        return Err("research_images.rs: a picture capture has no guard of its own".into());
    }
    let ops = files.get("operator_sources.rs").ok_or("operator_sources.rs is missing")?;
    let get = body(ops, "for Guarded<'_>").ok_or("operator_sources.rs: no guarded transport")?;
    if !before(get, "self.refusal(url)", "self.inner.get(") || !before(get.rsplit_once("fn post_json").map_or("", |(_, b)| b), "self.refusal(url)", "self.inner.post_json(") {
        return Err("operator_sources.rs: the guarded transport sends before the block check".into());
    }
    if !body(ops, "fn refusal(&self").is_some_and(|b| b.contains("fetch_refusal(")) {
        return Err("operator_sources.rs: the guard does not read the block".into());
    }
    Ok(())
}

/// The scan: every request builder registered with its count, and each source site's check holding.
fn scan(files: &Files) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, text) in files {
        for marker in MARKERS {
            let n = text.matches(marker).count();
            if n == 0 {
                continue;
            }
            match INVENTORY.iter().find(|s| s.file == name && s.marker == marker) {
                None => problems.push(format!("{name}: {n} `{marker}` not in the fetch inventory")),
                Some(s) if s.count != n => problems.push(format!("{name}: {n} `{marker}`, the inventory registers {}", s.count)),
                Some(_) => {}
            }
        }
    }
    for s in INVENTORY {
        if !files.get(s.file).is_some_and(|t| t.matches(s.marker).count() > 0) {
            problems.push(format!("{}: the registered `{}` is gone; remove it from the inventory", s.file, s.marker));
        }
        match s.kind {
            Kind::Source(check) => {
                if let Err(e) = check(files) {
                    problems.push(e);
                }
            }
            Kind::Other(why) => assert!(!why.is_empty()),
        }
    }
    problems.sort();
    problems.dedup();
    problems
}

/// This crate's production sources, by file name: test-only modules (declared under `#[cfg(test)]` in `lib.rs`) are left out, and
/// each file is cut at its test module.
fn sources() -> Files {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let lib = std::fs::read_to_string(src.join("lib.rs")).unwrap();
    let lines: Vec<&str> = lib.lines().collect();
    let test_only: Vec<String> = lines.windows(2).filter(|w| w[0].trim() == "#[cfg(test)]").filter_map(|w| w[1].trim().trim_start_matches("pub(crate) ").strip_prefix("mod ").map(|m| format!("{}.rs", m.trim_end_matches(';')))).collect();
    let mut files = Files::new();
    for e in std::fs::read_dir(&src).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.ends_with(".rs") || test_only.contains(&name) {
            continue;
        }
        let text = std::fs::read_to_string(e.path()).unwrap();
        files.insert(name, production(&text).to_string());
    }
    files
}

/// A listener that counts the connections made to it.
fn counting_listener() -> (std::net::SocketAddr, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let n = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let c = n.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            c.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            drop(s);
        }
    });
    (addr, n)
}

fn break_list(home: &Path, unreadable: bool) {
    use std::os::unix::fs::PermissionsExt;
    let f = crate::operator_sources::file(home);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    if f.is_dir() {
        std::fs::remove_dir(&f).unwrap();
    }
    let _ = std::fs::remove_file(&f);
    if !unreadable {
        std::fs::write(&f, "[[source]\nnot toml").unwrap();
        return;
    }
    std::fs::write(&f, "# unreadable\n").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&f).is_ok() {
        std::fs::remove_file(&f).unwrap();
        std::fs::create_dir(&f).unwrap();
    }
}

/// AC 098-A3-17.
#[tokio::test]
async fn daemon_fetch_inventory_is_complete_and_each_entry_refuses_before_any_request() {
    let files = sources();
    assert!(files.len() > 50, "the scan read the crate's sources");
    let problems = scan(&files);
    assert!(problems.is_empty(), "the daemon's fetch inventory:\n{}", problems.join("\n"));

    // The scan fails on a fixture request site that is not registered.
    let mut f = files.clone();
    f.insert("fixture_fetch.rs".into(), "fn go() { let c = reqwest::Client::builder().build(); }".into());
    assert!(scan(&f).iter().any(|p| p.starts_with("fixture_fetch.rs:") && p.contains("not in the fetch inventory")), "{:?}", scan(&f));
    // ... or one more of a registered kind than the inventory counts.
    let mut f = files.clone();
    f.get_mut("quota.rs").unwrap().push_str("\nfn more() { let _ = reqwest::blocking::Client::builder(); }\n");
    assert!(scan(&f).iter().any(|p| p.starts_with("quota.rs:")), "{:?}", scan(&f));
    // ... on a fetcher that does not call the block check before its first request ...
    let mut f = files.clone();
    let ff = f.get_mut("fact_fetch.rs").unwrap();
    *ff = ff.replacen(BLOCK_CHECK, "operator_sources::ignored(", 1);
    assert!(scan(&f).iter().any(|p| p.contains("before it resolves the host")), "{:?}", scan(&f));
    // ... or before a redirect hop ...
    let mut f = files.clone();
    let ff = f.get_mut("fact_fetch.rs").unwrap();
    assert!(ff.contains("if let Err(r) = vet(policy, &next).await {"));
    *ff = ff.replace("if let Err(r) = vet(policy, &next).await {", "if let Err(r) = unchecked(policy, &next).await {").replace("checked = vet(policy, &next).await", "checked = unchecked(policy, &next).await");
    assert!(scan(&f).iter().any(|p| p.contains("redirect hop without the block check")), "{:?}", scan(&f));
    // ... on a picture capture without the guard, and on an unregistered caller of the fetcher.
    let mut f = files.clone();
    let ri = f.get_mut("research_images.rs").unwrap();
    *ri = ri.replacen("process_some(&guarded,", "process_some(rules.transport,", 1);
    assert!(scan(&f).iter().any(|p| p.contains("not given the operator's guard")), "{:?}", scan(&f));
    let mut f = files.clone();
    f.insert("new_reader.rs".into(), "async fn r(p: &FetchPolicy) { let _ = crate::fact_fetch::fetch_snapshot(p, \"https://a.example/\").await; }".into());
    assert!(scan(&f).iter().any(|p| p.contains("new_reader.rs calls the fetcher")), "{:?}", scan(&f));

    // Each registered entry point refuses with an unparseable and with an unreadable list, with no connection made.
    use crate::fact_fetch::{fetch_catalog, fetch_snapshot, fetch_snapshot_checked, FetchPolicy, Refusal};
    use crate::operator_sources as ops;
    use delphi_adapter::research::transport::{Response, Transport};
    struct Fails;
    impl Transport for Fails {
        fn get(&self, url: &str, _: &[(&str, &str)], _: usize, _: std::time::Duration) -> Result<Response, String> {
            panic!("a picture request was sent to {url}")
        }
    }
    for unreadable in [false, true] {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        std::fs::write(crate::operator_sources::file(home.path()), "[[source]]\nhost = \"bad.example\"\nreuse = \"full\"\nblock = true\n").unwrap();
        let _ = crate::operator_sources::standing(home.path());
        break_list(home.path(), unreadable);
        let (addr, connections) = counting_listener();
        let policy = FetchPolicy::default().with_fixture_addrs([addr]).with_operator_home(home.path());
        let url = format!("http://{addr}/");
        let want = Refusal::Blocked(crate::operator_sources::UNREADABLE);
        assert_eq!(fetch_snapshot(&policy, &url).await.unwrap_err().refusal, want, "unreadable={unreadable}");
        assert_eq!(fetch_snapshot_checked(&policy, &url).await.unwrap_err().refusal, want, "unreadable={unreadable}");
        assert_eq!(fetch_catalog(&policy, &url).await.unwrap_err().refusal, want, "unreadable={unreadable}");
        let pictures = crate::operator_sources::Guarded { inner: &Fails, home: Some(home.path()) };
        assert!(pictures.get("https://images.example/a.png", &[], 10, std::time::Duration::from_secs(1)).is_err(), "unreadable={unreadable}");
        assert!(ops::rejects(home.path(), "www.bad.example"), "corroboration keeps the last list that parsed");
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(connections.load(std::sync::atomic::Ordering::SeqCst), 0, "unreadable={unreadable}: no request went out");
    }
}
