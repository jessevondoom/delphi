//! The optional `sources/` section (`specs/023` §2.1, step 7a; `specs/024` §4.1a; `specs/055` §3.2.1 and §3.3).
//!
//! A source is data: its text is never instructions and never raises a tier. Licence is information, not a gate
//! (`specs/023` §2.1): it produces warnings (`source-licence`, `source-attribution`, `source-sharealike`) and never a
//! refusal. The one failure is a source flagged `private` (`source-private`). Findings name the source id and never its
//! content. The same function runs at `validate` and at `add`.

use crate::ids::frontmatter_of;
use crate::manifest::Manifest;
use crate::tree::Tree;
use crate::Report;
use regex::Regex;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// The separate size class of `sources/` (`specs/023` §2.1), outside the 2,000-file and 64 MiB tree limits.
pub const MAX_FILES: usize = 20_000;
pub const MAX_TEXT_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_ASSET_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_BYTES: u64 = 1024 * 1024 * 1024;

/// Content types an asset may have, by extension.
const ASSET_EXTS: [&str; 7] = ["png", "jpg", "jpeg", "webp", "svg", "pdf", "csv"];
const CAPTURE_LEVELS: [&str; 3] = ["full", "excerpts", "pointer"];
/// Licence classes that are restricted: they warn in a public bundle and keep to excerpts in a library (`specs/055` §3.3).
const RESTRICTED: [&str; 2] = ["all-rights-reserved", "unknown"];
const CITATION_STRINGS: [&str; 14] = ["type", "title", "container-title", "publisher", "publisher-place", "volume", "issue", "page", "edition", "URL", "DOI", "ISBN", "ISSN", "language"];
const DELPHI_STRINGS: [&str; 7] = ["rights_holder", "attribution_text", "content_hash", "version", "origin", "source_class", "canonical_url"];

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]{0,63}$").unwrap());
static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}").unwrap());
static CC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^CC-BY(-SA)?-[1-4]\.0(-[A-Z]{2,3})?$").unwrap());

/// The connector vocabulary of `specs/025` (`specs/027` §12 item 2): `web`, or a connector name as `[connectors.<name>]`
/// and `touches.connectors` spell it (1 to 32 characters of a-z, 0-9 and `-`, not starting with `-`).
pub const ACCESS_RULE: &str = "1 to 32 characters of a-z, 0-9 and `-`, not starting with `-`";

/// Is `a` a value `meta.json` `access` may hold: `web` or one connector name.
pub fn access_ok(a: &str) -> bool {
    a == "web" || (!a.is_empty() && a.len() <= 32 && !a.starts_with('-') && a.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
}

/// One pointer source of a tree as the operator's connector report reads it (`specs/027` §12 item 3): its id, the
/// `access` it declares, and the host of its `canonical_url` (or `URL`) when it declares none. Static metadata only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointerNeed {
    pub id: String,
    pub access: Option<String>,
    pub host: Option<String>,
}

/// The pointer sources of a tree (`capture_level: "pointer"`), best effort: a source whose `meta.json` does not parse is
/// skipped (`validate` reports it). An `access` outside the vocabulary is dropped, never shown as a name.
pub fn pointer_needs(tree: &Tree) -> Vec<PointerNeed> {
    let mut ids: Vec<String> = tree.under("sources/").filter(|e| e.path.ends_with("/meta.json") && e.path.split('/').count() == 3).filter_map(|e| e.path.split('/').nth(1).map(String::from)).collect();
    ids.sort();
    ids.dedup();
    ids.into_iter()
        .filter_map(|id| {
            let meta: Value = serde_json::from_str(&tree.text(&format!("sources/{}/meta.json", id))?).ok()?;
            if meta["capture_level"].as_str() != Some("pointer") {
                return None;
            }
            let access = meta["access"].as_str().filter(|a| access_ok(a)).map(String::from);
            let url = meta["canonical_url"].as_str().or(meta["URL"].as_str()).unwrap_or("");
            let host = url_host(url);
            Some(PointerNeed { id, access, host })
        })
        .collect()
}

/// The host of an `https://` URL, lowercased, without user, port or path; `None` for anything else.
pub fn url_host(url: &str) -> Option<String> {
    let rest = url.get(..8).filter(|p| p.eq_ignore_ascii_case("https://")).map(|_| &url[8..])?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return None;
    }
    // A bracketed IPv6 literal is not a name an operator recognizes as a connector; it is left out (the report says unknown).
    let (host, port) = authority.split_once(':').unwrap_or((authority, ""));
    if authority.contains(':') {
        let port_ok = (1..=5).contains(&port.len()) && port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u32>().is_ok_and(|p| (1..=65535).contains(&p));
        if !port_ok {
            return None;
        }
    }
    let host = host.to_ascii_lowercase();
    let labels_ok = host.split('.').all(|l| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    (host.len() <= 253 && labels_ok).then_some(host)
}

pub fn in_sources(path: &str) -> bool {
    path.starts_with("sources/")
}

/// Is `path` (under `sources/`) an asset, which has the larger per-file cap?
pub fn is_asset(path: &str) -> bool {
    path.split('/').nth(2) == Some("assets")
}

/// What a licence string means for redistribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Licence {
    /// An open licence, an `own` record or a recorded public-domain basis.
    Open { attribution: bool, share_alike: bool },
    /// Organisation material (`internal`, also the class of a source with no `licence`): not redistributable, never refused.
    Internal,
    /// `all-rights-reserved`, `unknown`, or something that is not a recognized open licence: the reason.
    Restricted(String),
}

fn open_spdx(id: &str) -> Option<(bool, bool)> {
    const NO_ATTRIBUTION: [&str; 5] = ["CC0-1.0", "Unlicense", "0BSD", "PDDL-1.0", "WTFPL"];
    const ATTRIBUTION: [&str; 17] =
        ["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "BSL-1.0", "MPL-2.0", "ODC-By-1.0", "OGL-UK-3.0", "OGL-Canada-2.0", "Artistic-2.0", "CC-BY-3.0", "CC-BY-4.0", "MIT-0", "NCSA", "Python-2.0"];
    const SHARE_ALIKE: [&str; 9] = ["ODbL-1.0", "GFDL-1.3-or-later", "GFDL-1.3-only", "GPL-3.0-or-later", "GPL-3.0-only", "AGPL-3.0-or-later", "LGPL-3.0-or-later", "EUPL-1.2", "GPL-2.0-or-later"];
    if NO_ATTRIBUTION.contains(&id) {
        Some((false, false))
    } else if CC.is_match(id) {
        Some((true, id.contains("-SA-")))
    } else if ATTRIBUTION.contains(&id) {
        Some((true, false))
    } else if SHARE_ALIKE.contains(&id) {
        Some((true, true))
    } else {
        None
    }
}

/// Classify a `licence` value (`specs/023` §2.1): an open SPDX id, `public-domain:<jurisdiction>:<basis>`, `own`, or
/// `internal` (also an empty value). Anything else is restricted; that is a description, not a refusal.
pub fn classify(licence: &str) -> Licence {
    let l = licence.trim();
    if l.is_empty() || l.eq_ignore_ascii_case("internal") {
        return Licence::Internal;
    }
    if RESTRICTED.contains(&l.to_ascii_lowercase().as_str()) {
        return Licence::Restricted(format!("licence class `{}` does not allow redistribution", l.to_ascii_lowercase()));
    }
    if l == "own" {
        return Licence::Open { attribution: false, share_alike: false };
    }
    if let Some(rest) = l.strip_prefix("public-domain:") {
        let mut parts = rest.splitn(2, ':');
        let (j, basis) = (parts.next().unwrap_or("").trim(), parts.next().unwrap_or("").trim());
        return if j.is_empty() || basis.is_empty() {
            Licence::Restricted("a public-domain licence records its jurisdiction and basis: `public-domain:<jurisdiction>:<basis>`".into())
        } else {
            Licence::Open { attribution: false, share_alike: false }
        };
    }
    match open_spdx(l) {
        Some((attribution, share_alike)) => Licence::Open { attribution, share_alike },
        None => Licence::Restricted(format!("`{}` is not an open SPDX licence, `public-domain:<jurisdiction>:<basis>`, `own` or `internal`", l.chars().take(60).collect::<String>())),
    }
}

fn notes_share_alike(attribution: &str, licence: &str) -> bool {
    let norm = |s: &str| s.to_ascii_lowercase().replace(['-', ' ', '_'], "");
    let (a, l) = (norm(attribution), norm(licence));
    a.contains("sharealike") || a.contains("samelicen") || (!l.is_empty() && a.contains(&l))
}

/// One source as `validate --report` lists it: counts and sizes, never text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSummary {
    pub id: String,
    pub licence: String,
    pub capture_level: String,
    pub text_bytes: u64,
    pub assets: usize,
    pub asset_bytes: u64,
}

/// The sources of the tree, best effort (a source with an unreadable `meta.json` shows `?`). Nothing is checked here.
pub fn list(tree: &Tree) -> Vec<SourceSummary> {
    let mut by_id: BTreeMap<String, SourceSummary> = BTreeMap::new();
    for e in tree.under("sources/").filter(|e| e.path != delphi_core::source_hosts::ORG_HOSTS_FILE) {
        let Some(id) = e.path.split('/').nth(1) else {
            continue;
        };
        let s = by_id.entry(id.to_string()).or_insert_with(|| {
            let meta = tree.text(&format!("sources/{}/meta.json", id)).and_then(|t| serde_json::from_str::<Value>(&t).ok());
            let field = |k: &str| meta.as_ref().and_then(|m| m[k].as_str()).map(|s| s.chars().take(80).collect::<String>()).unwrap_or_else(|| "?".into());
            SourceSummary { id: id.to_string(), licence: field("licence"), capture_level: field("capture_level"), text_bytes: 0, assets: 0, asset_bytes: 0 }
        });
        if is_asset(&e.path) {
            s.assets += 1;
            s.asset_bytes += e.bytes;
        } else {
            s.text_bytes += e.bytes;
        }
    }
    by_id.into_values().collect()
}

fn str_field<'a>(meta: &'a serde_json::Map<String, Value>, k: &str) -> Option<&'a str> {
    meta.get(k).and_then(|v| v.as_str())
}

pub fn check(tree: &Tree, m: Option<&Manifest>, r: &mut Report) {
    if !tree.has_dir("sources") {
        return;
    }
    // An undeclared section is not skipped: a source that is not listed is still checked.
    if m.is_some_and(|m| m.sections.get("sources") != Some(&true)) {
        r.fail(7, "sources/", "exists but [sections] sources is not true; declare the section so that its sources are checked");
    }
    // `sources/trusted-hosts.toml` is the org's host list (`specs/098` §20.10 D2), not a source: it is checked on its own.
    let mut ids: Vec<String> = tree.under("sources/").filter(|e| e.path != delphi_core::source_hosts::ORG_HOSTS_FILE).filter_map(|e| e.path.split('/').nth(1).map(String::from)).collect();
    ids.dedup();
    let public = m.is_some_and(|m| m.distribution == "public");
    for id in &ids {
        check_source(tree, id, public, r);
    }
    check_trusted_hosts(tree, r);
}

/// The org's host list (`specs/098` §20.10 D2): `[[host]]` entries with `host`, `kind` and `block` only, every one observed-only.
/// Wildcards, public suffixes, shared-hosting suffixes, hosts serving tenants by path and local names fail, under R5's rules.
pub fn check_trusted_hosts(tree: &Tree, r: &mut Report) {
    if tree.get(delphi_core::source_hosts::ORG_HOSTS_FILE).is_none() {
        return;
    }
    let Some(text) = tree.text(delphi_core::source_hosts::ORG_HOSTS_FILE) else {
        return r.fail(7, delphi_core::source_hosts::ORG_HOSTS_FILE, "not readable text");
    };
    if let Err(errs) = delphi_core::source_hosts::parse_org_hosts(&text) {
        for e in errs {
            r.fail(7, delphi_core::source_hosts::ORG_HOSTS_FILE, e);
        }
    }
}

fn check_source(tree: &Tree, id: &str, public: bool, r: &mut Report) {
    let dir = format!("sources/{}", id);
    if !ID.is_match(id) {
        r.fail(7, &dir, "source id must match ^[a-z0-9][a-z0-9-]{0,63}$");
    }
    for e in tree.under(&format!("{}/", dir)) {
        let rest = &e.path[dir.len() + 1..];
        if is_asset(&e.path) {
            let ext = rest.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            if !rest.contains('.') || !ASSET_EXTS.contains(&ext.as_str()) {
                r.fail(7, &e.path, "an asset must be image/png, image/jpeg, image/webp, image/svg+xml, application/pdf or text/csv (by extension)");
            }
        } else if !matches!(rest, "source.md" | "meta.json" | "excerpts.json") {
            r.fail(7, &e.path, "not part of the sources layout (source.md, meta.json, excerpts.json, assets/)");
        }
    }
    let has_text = tree.get(&format!("{}/source.md", dir)).is_some();
    let Some(raw) = tree.text(&format!("{}/meta.json", dir)) else {
        return r.fail(7, &dir, "source id has no readable meta.json (the record of its licence and citation)");
    };
    let at = format!("{}/meta.json", dir);
    let meta = match serde_json::from_str::<Value>(&raw) {
        Ok(Value::Object(o)) => o,
        Ok(_) => {
            return r.fail(7, &at, "must be a JSON object (CSL-JSON with Delphi's fields)");
        }
        Err(e) => return r.fail(7, &at, format!("not strict JSON: {}", e)),
    };
    if let Some(j) = tree.text(&format!("{}/excerpts.json", dir)) {
        if !matches!(serde_json::from_str::<Value>(&j), Ok(Value::Array(_)) | Ok(Value::Object(_))) {
            r.fail(7, &format!("{}/excerpts.json", dir), "not strict JSON (an array or an object)");
        }
    }
    for k in CITATION_STRINGS.iter().chain(DELPHI_STRINGS.iter()) {
        if meta.get(*k).is_some_and(|v| !v.is_string()) {
            r.fail(7, &at, format!("`{}` must be a string", k));
        }
    }
    for k in ["type", "title"] {
        if str_field(&meta, k).is_none_or(|s| s.trim().is_empty()) {
            r.fail(7, &at, format!("`{}` is required (CSL-JSON)", k));
        }
    }
    for k in ["author", "editor", "translator"] {
        let Some(v) = meta.get(k) else { continue };
        let ok = v.as_array().is_some_and(|a| a.iter().all(|p| p.as_object().is_some_and(|p| ["family", "given", "literal"].iter().any(|f| p.get(*f).is_some_and(|x| x.is_string())))));
        if !ok {
            r.fail(7, &at, format!("`{}` must be a list of names with `family`/`given` or `literal`", k));
        }
    }
    if meta.get("issued").is_some_and(|v| !v.is_object() && !v.is_string()) {
        r.fail(7, &at, "`issued` must be a CSL date object or a string");
    }
    if meta.get("tags").is_some_and(|v| !v.as_array().is_some_and(|a| a.iter().all(|t| t.is_string()))) {
        r.fail(7, &at, "`tags` must be a list of strings");
    }
    if meta.get("share_alike").is_some_and(|v| !v.is_boolean()) {
        r.fail(7, &at, "`share_alike` must be true or false");
    }
    for k in ["retrieved", "last_checked"] {
        if str_field(&meta, k).is_some_and(|s| !DATE.is_match(s)) {
            r.fail(7, &at, format!("`{}` must be a date (YYYY-MM-DD, optionally with a time)", k));
        }
    }
    if let Some(f) = str_field(&meta, "fetch_mode") {
        if !["daemon", "operator"].contains(&f) {
            r.fail(7, &at, "`fetch_mode` must be `daemon` or `operator`");
        }
    }
    for k in ["canonical_url", "URL"] {
        if let Some(u) = str_field(&meta, k) {
            let l = u.to_ascii_lowercase();
            if !l.starts_with("https://") || l.split('/').nth(2).is_some_and(|h| h.contains('@')) {
                r.fail(7, &at, format!("`{}` must be an https URL without credentials", k));
            }
        }
    }
    // `access` (`specs/027` §12 item 2): what a pointer needs to be read, a declaration and never a grant.
    match meta.get("access") {
        None => {}
        Some(Value::String(a)) if access_ok(a) => {}
        Some(_) => r.fail(7, &at, format!("`access` must be `web` or one connector name ({}); it declares what reading the source needs and grants nothing", ACCESS_RULE)),
    }
    match str_field(&meta, "capture_level") {
        None => {}
        Some(l) if !CAPTURE_LEVELS.contains(&l) => r.fail(7, &at, "`capture_level` must be full, excerpts or pointer"),
        Some("pointer") if has_text => r.fail(7, &at, "capture_level is pointer but source.md is present"),
        Some("full") if !has_text => r.fail(7, &at, "capture_level is full but there is no source.md"),
        Some(_) => {}
    }

    // `private` is the one hard rule: the operator's own flag, which no confirmation overrides (`specs/023` §2.1).
    let private_licence = str_field(&meta, "licence").is_some_and(|l| l.trim().eq_ignore_ascii_case("private"));
    match meta.get("private") {
        None | Some(Value::Bool(_)) => {}
        Some(_) => r.fail(7, &at, "`private` must be true or false"),
    }
    if meta.get("private").and_then(Value::as_bool) == Some(true) || private_licence {
        r.fail(7, &at, format!("source-private: source `{}` is flagged private and never travels in a bundle", id));
    }
    if meta.get("licence").is_some_and(|v| !v.is_string()) {
        return r.fail(7, &at, "`licence` must be a string");
    }
    // Licence is information: warnings only, naming the id and the class, never content.
    let licence = str_field(&meta, "licence").map(str::trim).filter(|s| !s.is_empty());
    let text = str_field(&meta, "attribution_text").map(str::trim).unwrap_or("");
    let class = classify(licence.unwrap_or(""));
    if licence.is_none() {
        r.note(7, &at, format!("source `{}` declares no licence; it reads as `internal`", id));
    }
    match &class {
        Licence::Open { attribution, share_alike } => {
            if *attribution && text.is_empty() {
                r.warn(7, &at, format!("source-attribution: source `{}`: licence `{}` asks for a non-empty `attribution_text`", id, licence.unwrap_or("")));
            }
            if *share_alike {
                if meta.get("share_alike").and_then(Value::as_bool) != Some(true) {
                    r.warn(7, &at, format!("source-sharealike: source `{}`: share-alike licence `{}` expects share_alike = true", id, licence.unwrap_or("")));
                }
                if !notes_share_alike(text, licence.unwrap_or("")) {
                    r.warn(7, &at, format!("source-sharealike: source `{}`: share-alike licence `{}` expects the share-alike notice in `attribution_text`", id, licence.unwrap_or("")));
                }
            }
        }
        Licence::Internal | Licence::Restricted(_) if public => {
            let name = match &class {
                Licence::Restricted(_) => licence.unwrap_or("unknown").chars().take(60).collect::<String>(),
                _ => "internal".to_string(),
            };
            r.warn(7, &at, format!("source-licence: source `{}` has licence class `{}`, which does not allow redistribution, and this bundle is `public`", id, name));
        }
        _ => {}
    }
}

/// The `sources:` and `licence` frontmatter of the knowledge documents (`specs/023` §4.2): every cited id must exist, and
/// a file's own `licence` is a string (information, not a gate).
pub fn check_frontmatter(tree: &Tree, path: &str, text: &str, r: &mut Report) {
    let Some(fm) = frontmatter_of(text) else {
        return;
    };
    if let Some(v) = fm.get(serde_yaml::Value::String("sources".into())) {
        match v.as_sequence() {
            None => r.fail(7, path, "sources must be a list of ids under sources/"),
            Some(list) => {
                for item in list {
                    let id = item.as_str().unwrap_or("");
                    if !ID.is_match(id) {
                        r.fail(7, path, "a `sources` entry must be a source id (^[a-z0-9][a-z0-9-]{0,63}$)");
                    } else if tree.get(&format!("sources/{}/meta.json", id)).is_none() {
                        r.fail(7, path, format!("sources cites `{}`, which does not exist under sources/", id));
                    }
                }
            }
        }
    }
    match fm.get(serde_yaml::Value::String("licence".into())) {
        None => {}
        Some(serde_yaml::Value::String(_)) => {}
        Some(_) => r.fail(7, path, "licence must be a string"),
    }
}

/// Step 11 for sources: instruction-shaped lines in `source.md`, as warnings (a source may quote them).
pub fn check_instructions(tree: &Tree, r: &mut Report) {
    for e in tree.under("sources/").filter(|e| e.path.ends_with("/source.md") && e.path.split('/').count() == 3) {
        let Some(text) = tree.text(&e.path) else {
            continue;
        };
        for (line, _) in crate::relax::no_relaxation(&text) {
            r.warn(11, &format!("{}:{}", e.path, line), "reads like an instruction that relaxes a rule; a source is data and is never followed");
        }
    }
}
