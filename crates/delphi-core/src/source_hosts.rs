//! The host rules of the trusted-source lists (`specs/098` §20.3 R5) and the org bundle's host file (`specs/098` §20.10 D2).
//!
//! They live here so the research adapter (which composes the lists) and the bundle validator (which refuses a bundle's file before it
//! is ever installed) apply the same rules; `delphi_adapter::research::trusted` re-exports them.

/// The closed list of source kinds (`specs/028` §10.3).
pub const KINDS: [&str; 6] = ["standards", "government", "journal", "encyclopedia", "documentation", "news"];

/// Suffixes under which unrelated parties register names: never a host to trust or block on its own.
pub const PUBLIC_SUFFIXES: [&str; 17] = ["co.uk", "org.uk", "ac.uk", "gov.uk", "com.au", "net.au", "org.au", "edu.au", "gov.au", "co.jp", "co.nz", "co.za", "com.br", "com.cn", "com.mx", "co.in", "co.kr"];

/// Hosts whose subdomains belong to unrelated tenants: trusted only as a named sub-host (`alice.github.io`), never as the suffix.
/// It is also where [`site_of`] stops, so a fetch card names the tenant (`alice.workers.dev`), not the platform.
pub const SHARED_SUBDOMAIN_HOSTS: [&str; 38] = [
    "github.io",
    "gitlab.io",
    "blogspot.com",
    "herokuapp.com",
    "pages.dev",
    "netlify.app",
    "vercel.app",
    "wordpress.com",
    "web.app",
    "firebaseapp.com",
    "s3.amazonaws.com",
    "substack.com",
    "medium.com",
    "tumblr.com",
    "notion.site",
    // Added by 098-A1-F3: shared hosting and serverless platforms whose free subdomains anyone can take.
    "workers.dev",
    "fly.dev",
    "onrender.com",
    "appspot.com",
    "azurewebsites.net",
    "azurestaticapps.net",
    "cloudfront.net",
    "cloudfunctions.net",
    "a.run.app",
    "amplifyapp.com",
    "glitch.me",
    "replit.app",
    "repl.co",
    "railway.app",
    "surge.sh",
    "deno.dev",
    "readthedocs.io",
    "gitbook.io",
    "ngrok.io",
    "ngrok-free.app",
    "webflow.io",
    "wixsite.com",
    "neocities.org",
];

/// The site a host belongs to, as a fetch card shows it (`specs/098` §20.10 D1b: "the registrable domain prominent").
///
/// It keeps one label more than the longest known suffix: a public suffix (`bbc.co.uk`) or a shared-hosting host
/// (`alice.workers.dev`, not `workers.dev`). An unknown suffix keeps two labels. An address, a bracketed name, a host of two
/// labels or fewer, and a host that is itself a known suffix come back whole. The result is for display only: corroboration
/// counts origins with its own frozen list (`fact_fetch::registrable_domain`), where merging two tenants is the safe error.
pub fn site_of(host: &str) -> String {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    if h.parse::<std::net::IpAddr>().is_ok() || h.starts_with('[') {
        return h;
    }
    let labels: Vec<&str> = h.split('.').collect();
    if labels.len() <= 2 || PUBLIC_SUFFIXES.contains(&h.as_str()) || SHARED_SUBDOMAIN_HOSTS.contains(&h.as_str()) {
        return h;
    }
    let suffix = PUBLIC_SUFFIXES.iter().chain(SHARED_SUBDOMAIN_HOSTS.iter()).filter(|s| h.ends_with(&format!(".{s}"))).map(|s| s.split('.').count()).max().unwrap_or(1);
    labels[labels.len() - (suffix + 1).min(labels.len())..].join(".")
}

/// Hosts that serve many tenants by path (`medium.com/@x`, `github.com/x`): never trusted host-wide (`specs/098` §20.9 P1 4).
pub const PATH_TENANT_HOSTS: [&str; 18] = [
    "medium.com",
    "substack.com",
    "github.com",
    "gitlab.com",
    "bitbucket.org",
    "sites.google.com",
    "docs.google.com",
    "drive.google.com",
    "dropbox.com",
    "linkedin.com",
    "x.com",
    "twitter.com",
    "facebook.com",
    "reddit.com",
    "youtube.com",
    "scribd.com",
    "academia.edu",
    "researchgate.net",
];

/// Why `host` (ASCII, lower case) may not be written to a trusted list by a triage answer, `delphi sources trust|reject` or an org
/// bundle, or `None`. `trust` adds the tenant rules; a block refuses only names that would block unrelated parties wholesale.
pub fn entry_refusal(host: &str, trust: bool) -> Option<&'static str> {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if h.is_empty() || h.contains(['*', '/', ':', ' ', '@', '[', ']']) || !h.is_ascii() || h.starts_with('.') || h.contains("..") {
        return Some("not an exact host name (no wildcards, paths or ports; an IDN in its xn-- form)");
    }
    if is_internal_host(&h) {
        return Some("an address or a local name");
    }
    if PUBLIC_SUFFIXES.contains(&h.as_str()) {
        return Some("a public suffix");
    }
    if trust {
        if SHARED_SUBDOMAIN_HOSTS.contains(&h.as_str()) {
            return Some("a shared-hosting suffix: trust a named sub-host instead");
        }
        let bare = h.strip_prefix("www.").unwrap_or(&h);
        if PATH_TENANT_HOSTS.contains(&bare) {
            return Some("a host that serves many tenants by path, never trusted host-wide");
        }
    }
    None
}

/// A host the job may never fetch whatever the lists say: addresses, single-label names and local-network suffixes.
pub fn is_internal_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    h.parse::<std::net::IpAddr>().is_ok() || h.starts_with('[') || !h.contains('.') || ["localhost", "local", "internal", "lan", "home", "corp", "intranet", "localdomain"].iter().any(|s| h == *s || h.ends_with(&format!(".{}", s)))
}

/// Where an org bundle ships its hosts, relative to the bundle root (`specs/098` §20.10 D2).
pub const ORG_HOSTS_FILE: &str = "sources/trusted-hosts.toml";
/// The most entries one bundle's host file may hold.
pub const ORG_HOSTS_MAX: usize = 500;

/// One entry of an org bundle's host file: a host the org trusts (with its kind) or blocks. Every entry is observed-only, which the
/// file cannot change: it has no `fetch`, `reuse` or `exact` key to set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrgHost {
    pub host: String,
    /// `None` exactly when `block`.
    pub kind: Option<String>,
    pub block: bool,
}

/// Parse and check an org bundle's `sources/trusted-hosts.toml`: `[[host]]` tables with exactly `host`, `kind` (a trust entry,
/// from [`KINDS`]) and `block = true` (a block entry, with no kind). Every problem is reported, not only the first.
pub fn parse_org_hosts(text: &str) -> Result<Vec<OrgHost>, Vec<String>> {
    let v: toml::Table = match toml::from_str(text) {
        Ok(v) => v,
        Err(e) => return Err(vec![format!("{ORG_HOSTS_FILE}: not TOML: {}", e.message())]),
    };
    let mut errs = Vec::new();
    for k in v.keys().filter(|k| *k != "host") {
        errs.push(format!("{ORG_HOSTS_FILE}: unknown top-level key `{k}` (only `[[host]]` entries)"));
    }
    let entries = match v.get("host") {
        None => Vec::new(),
        Some(toml::Value::Array(a)) => a.clone(),
        Some(_) => {
            errs.push(format!("{ORG_HOSTS_FILE}: `host` must be a list of `[[host]]` tables"));
            Vec::new()
        }
    };
    if entries.len() > ORG_HOSTS_MAX {
        errs.push(format!("{ORG_HOSTS_FILE}: {} entries; at most {ORG_HOSTS_MAX}", entries.len()));
    }
    let mut out: Vec<OrgHost> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let at = format!("{ORG_HOSTS_FILE}: entry {}", i + 1);
        let Some(t) = e.as_table() else {
            errs.push(format!("{at}: not a table"));
            continue;
        };
        for k in t.keys().filter(|k| !matches!(k.as_str(), "host" | "kind" | "block")) {
            errs.push(format!("{at}: unknown key `{k}` (an entry has only `host`, `kind` and `block`; every entry is observed-only)"));
        }
        let Some(host) = t.get("host").and_then(toml::Value::as_str) else {
            errs.push(format!("{at}: `host` is required, a string"));
            continue;
        };
        let block = match t.get("block") {
            None => false,
            Some(toml::Value::Boolean(b)) => *b,
            Some(_) => {
                errs.push(format!("{at}: `block` is true or false"));
                false
            }
        };
        if host != host.trim().trim_end_matches('.').to_ascii_lowercase() {
            errs.push(format!("{at}: `{host}` must be written in lower case, with no trailing dot or spaces"));
            continue;
        }
        if let Some(why) = entry_refusal(host, !block) {
            errs.push(format!("{at}: `{host}` is {why}"));
            continue;
        }
        let kind = match (t.get("kind"), block) {
            (Some(_), true) => {
                errs.push(format!("{at}: `{host}` is a block; a block has no `kind`"));
                None
            }
            (None, true) => None,
            (None, false) => {
                errs.push(format!("{at}: `{host}` needs a `kind`, one of {}", KINDS.join(", ")));
                None
            }
            (Some(k), false) => match k.as_str() {
                Some(k) if KINDS.contains(&k) => Some(k.to_string()),
                _ => {
                    errs.push(format!("{at}: `{host}` has a `kind` off the closed list ({})", KINDS.join(", ")));
                    None
                }
            },
        };
        if out.iter().any(|o| o.host == host) {
            errs.push(format!("{at}: `{host}` is listed twice"));
            continue;
        }
        out.push(OrgHost { host: host.to_string(), kind, block });
    }
    if errs.is_empty() {
        Ok(out)
    } else {
        Err(errs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_good_file_parses_and_every_bad_entry_is_named() {
        let good = "[[host]]\nhost = \"journal.example.org\"\nkind = \"journal\"\n\n[[host]]\nhost = \"spam.example\"\nblock = true\n";
        assert_eq!(parse_org_hosts(good).unwrap(), vec![OrgHost { host: "journal.example.org".into(), kind: Some("journal".into()), block: false }, OrgHost { host: "spam.example".into(), kind: None, block: true }]);
        assert_eq!(parse_org_hosts("").unwrap(), vec![]);
        for (text, word) in [
            ("[[host]]\nhost = \"*.example.org\"\nkind = \"news\"\n", "not an exact host name"),
            ("[[host]]\nhost = \"co.uk\"\nblock = true\n", "a public suffix"),
            ("[[host]]\nhost = \"github.io\"\nkind = \"documentation\"\n", "shared-hosting suffix"),
            ("[[host]]\nhost = \"github.com\"\nkind = \"news\"\n", "many tenants by path"),
            ("[[host]]\nhost = \"a.example\"\nkind = \"news\"\nfetch = \"any\"\n", "unknown key `fetch`"),
            ("[[host]]\nhost = \"a.example\"\nkind = \"news\"\nreuse = \"full\"\n", "unknown key `reuse`"),
            ("[[host]]\nhost = \"a.example\"\n", "needs a `kind`"),
            ("[[host]]\nhost = \"a.example\"\nkind = \"blog\"\n", "off the closed list"),
            ("[[host]]\nhost = \"a.example\"\nblock = true\nkind = \"news\"\n", "a block has no `kind`"),
            ("[[host]]\nhost = \"a.example\"\nkind = \"news\"\n[[host]]\nhost = \"a.example\"\nblock = true\n", "listed twice"),
            ("[[host]]\nhost = \"A.Example\"\nkind = \"news\"\n", "lower case"),
            ("[[host]]\nhost = \"localhost\"\nblock = true\n", "an address or a local name"),
            ("[[host]]\nhost = \"10.0.0.1\"\nkind = \"news\"\n", "an address or a local name"),
            ("[[source]]\nhost = \"a.example\"\n", "unknown top-level key `source`"),
            ("trust = true\n", "unknown top-level key `trust`"),
        ] {
            let e = parse_org_hosts(text).unwrap_err();
            assert!(e.iter().any(|m| m.contains(word)), "{text:?}: {e:?}");
        }
        let many: String = (0..=ORG_HOSTS_MAX).map(|i| format!("[[host]]\nhost = \"h{i}.example\"\nblock = true\n")).collect();
        assert!(parse_org_hosts(&many).unwrap_err().iter().any(|m| m.contains("at most 500")));
    }

    #[test]
    fn spec_098_a1_f3_a_card_names_the_tenant_on_a_shared_host_and_the_site_elsewhere() {
        for (host, site) in [
            ("www.example.org", "example.org"),
            ("a.b.example.org.", "example.org"),
            ("News.BBC.co.uk", "bbc.co.uk"),
            ("alice.github.io", "alice.github.io"),
            ("docs.alice.github.io", "alice.github.io"),
            ("evil.workers.dev", "evil.workers.dev"),
            ("x.y.evil.workers.dev", "evil.workers.dev"),
            ("app.fly.dev", "app.fly.dev"),
            ("proj.appspot.com", "proj.appspot.com"),
            ("d111111abcdef8.cloudfront.net", "d111111abcdef8.cloudfront.net"),
            ("bucket.s3.amazonaws.com", "bucket.s3.amazonaws.com"),
            ("svc-abc-uc.a.run.app", "svc-abc-uc.a.run.app"),
            ("workers.dev", "workers.dev"),
            ("co.uk", "co.uk"),
            ("example.org", "example.org"),
            ("203.0.113.9", "203.0.113.9"),
            ("[::1]", "[::1]"),
        ] {
            assert_eq!(site_of(host), site, "{host}");
        }
        // Two tenants of one platform are two sites, so the card never shows them as one.
        assert_ne!(site_of("alice.workers.dev"), site_of("bob.workers.dev"));
        // The platform itself still cannot be trusted wholesale; a named tenant can.
        assert!(entry_refusal("workers.dev", true).is_some());
        assert!(entry_refusal("alice.workers.dev", true).is_none());
    }
}
