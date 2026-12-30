//! Step 4 of `specs/023` §10 (`bundle.toml`), `plugin.json` generation (step 13 itself is `claude_plugin.rs`), step 14 (the evals
//! section) and the `--against` version-bump check of §9.

use crate::registry;
use crate::tree::Tree;
use crate::{Host, Options, Report, ROLES, SCHEMA};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use toml::{Table, Value};

/// The fields the rest of the crate reads. Anything else in the file was checked here and is not kept.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manifest {
    pub schema: u32,
    pub name: String,
    pub org: String,
    pub version: String,
    pub title: String,
    pub description: String,
    pub license: String,
    pub audience: String,
    /// `kind = "package"`: one person's findings (SHARE-13), held to [`package`]'s limits. Absent in an organisation's bundle.
    pub package: bool,
    /// How many of its texts went out without a final check, by an override (LAYER-5). None when every one had its check.
    pub unchecked: usize,
    /// `internal` (the default) or `public`: where the author intends the bundle to go (`specs/023` §2.1). A warning state, never a gate.
    pub distribution: String,
    pub review_by: String,
    pub publisher_name: String,
    pub publisher_contact: Option<String>,
    pub publisher_did: Option<String>,
    /// `publisher.predecessors`: earlier keys of this publisher, for continuity across a key change (`specs/024` §2.3).
    pub publisher_predecessors: Vec<String>,
    pub sections: BTreeMap<String, bool>,
    /// `[agents.<name>] role`: the host role of each bundle agent.
    pub agents: BTreeMap<String, String>,
    /// `[domains.<id>] summary` (`specs/041` §3.2).
    pub domains: BTreeMap<String, String>,
    /// Registry keys of each `[agents.<name>]` (`specs/041` §3.1).
    pub agent_meta: BTreeMap<String, crate::registry::AgentMeta>,
    pub touches_roles: Vec<String>,
    pub touches_connectors: Vec<String>,
    pub keywords: Vec<String>,
    /// `compat.delphi`: the semver requirement on the running program, if the bundle states one.
    pub compat_delphi: Option<String>,
    /// `overlays.depends_on`: `name@requirement`, bundles that must be added first.
    pub depends_on: Vec<String>,
    /// `overlays.supersedes`: bundle names this one replaces.
    pub supersedes: Vec<String>,
    /// `[extends.<role>]`: what the bundle adds to a canonical role (`specs/041` §5.1). Checked by `extends.rs`.
    pub extends: BTreeMap<String, Extension>,
    /// `[[tools]]`: optional org-bundle tools under `tools/` (LAYER-5, LAYER-9). Always empty in research packages (SHARE-13).
    pub tools: Vec<ToolDecl>,
}

/// Fixed disclosure label shown whenever `requested_access` is displayed (LAYER-5).
pub const REQUESTED_ACCESS_LABEL: &str = "Maker-declared access only; Delphi does not sandbox this executable.";

/// Allowed values for a tool's `requested_access` list (LAYER-5). `none` must appear alone.
pub const TOOL_ACCESS_VALUES: [&str; 8] = ["read-project", "write-project", "read-library", "write-library", "network", "env", "subprocess", "none"];

/// One `[[tools]]` entry declared in an org bundle's `bundle.toml` (LAYER-5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolDecl {
    pub name: String,
    pub purpose: String,
    pub entry: String,
    pub sha256: String,
    pub requested_access: Vec<String>,
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(bytes);
    let out = h.finalize();
    let mut s = String::with_capacity(64);
    for b in out {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// `MSG-9` refusal for single-line metadata fields (`name`, `entry`, `purpose`, `requested_access`).
pub fn msg9_bad_char(s: &str) -> Option<&'static str> {
    for c in s.chars() {
        if c.is_control() {
            return Some("a control character");
        }
        if matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}') {
            return Some("a format or line-separator character");
        }
        if matches!(c, '\u{e0000}'..='\u{e007f}') {
            return Some("a tag character");
        }
    }
    None
}

/// Whether a tool name matches `^[a-z0-9][a-z0-9_-]{0,63}$` (LAYER-5).
pub fn valid_tool_name(name: &str) -> bool {
    let b = name.as_bytes();
    (1..=64).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// Validate a tool `entry` path (LAYER-5): relative POSIX path under `tools/`, no leading `/`,
/// no `..`, no empty/`//`, no `\`, no hidden segment leading `.`, no NUL.
pub fn valid_tool_entry(entry: &str) -> Result<(), String> {
    if entry.is_empty() {
        return Err("entry is empty".into());
    }
    if entry.contains('\0') {
        return Err("entry contains a NUL byte".into());
    }
    if entry.starts_with('/') {
        return Err("entry must be a relative path under tools/, not absolute".into());
    }
    if entry.contains('\\') {
        return Err("entry must use POSIX `/` separators, not `\\`".into());
    }
    let Some(rest) = entry.strip_prefix("tools/") else {
        return Err("entry must be under `tools/`".into());
    };
    if rest.is_empty() {
        return Err("entry must name a file under `tools/`".into());
    }
    for seg in rest.split('/') {
        if seg.is_empty() {
            return Err("entry contains an empty path segment (`//` or trailing `/`)".into());
        }
        if seg == "." || seg == ".." {
            return Err(format!("entry contains `{seg}` segment"));
        }
        if seg.starts_with('.') {
            return Err(format!("entry contains hidden segment `{seg}`"));
        }
    }
    Ok(())
}

fn is_lower_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Parse and validate `[[tools]]` from a `bundle.toml` string (LAYER-5, SHARE-13).
/// Returns `(decls, errors)`.
pub fn parse_tools(manifest_toml: &str) -> (Vec<ToolDecl>, Vec<String>) {
    let mut errors = Vec::new();
    let root: Table = match manifest_toml.parse() {
        Ok(t) => t,
        Err(_) => return (Vec::new(), errors),
    };
    let is_pkg = root.get("bundle").and_then(|b| b.get("kind")).and_then(|k| k.as_str()) == Some("package");
    let Some(v) = root.get("tools") else {
        return (Vec::new(), errors);
    };
    if is_pkg {
        errors.push("a research package may not declare [[tools]] (SHARE-13)".into());
        return (Vec::new(), errors);
    }
    let Some(arr) = v.as_array() else {
        errors.push("[[tools]] must be an array of tables".into());
        return (Vec::new(), errors);
    };
    let mut out = Vec::new();
    let mut seen_names = BTreeSet::new();
    let mut seen_entries = BTreeSet::new();
    for (i, item) in arr.iter().enumerate() {
        let what = format!("tools[{i}]");
        let Some(t) = item.as_table() else {
            errors.push(format!("{what} must be a table"));
            continue;
        };
        let mut ok = true;
        for k in t.keys() {
            if !["name", "purpose", "entry", "sha256", "requested_access"].contains(&k.as_str()) {
                errors.push(format!("{what}: unknown key `{k}`"));
                ok = false;
            }
        }
        let get_s = |k: &str, errs: &mut Vec<String>| -> Option<String> {
            match t.get(k) {
                Some(Value::String(s)) => {
                    if let Some(why) = msg9_bad_char(s) {
                        errs.push(format!("{what}.{k} contains {why} (MSG-9)"));
                        None
                    } else {
                        Some(s.clone())
                    }
                }
                Some(_) => {
                    errs.push(format!("{what}.{k} must be a string"));
                    None
                }
                None => {
                    errs.push(format!("{what} is missing required `{k}`"));
                    None
                }
            }
        };
        let name = get_s("name", &mut errors);
        let purpose = get_s("purpose", &mut errors);
        let entry = get_s("entry", &mut errors);
        let sha256 = get_s("sha256", &mut errors);
        let mut requested_access = Vec::new();
        let mut seen_access = BTreeSet::new();
        match t.get("requested_access") {
            Some(Value::Array(a)) if !a.is_empty() => {
                for (j, x) in a.iter().enumerate() {
                    match x.as_str() {
                        Some(s) => {
                            if let Some(why) = msg9_bad_char(s) {
                                errors.push(format!("{what}.requested_access[{j}] contains {why} (MSG-9)"));
                                ok = false;
                            } else if !TOOL_ACCESS_VALUES.contains(&s) {
                                errors.push(format!("{what}.requested_access[{j}] `{s}` is not one of {:?}", TOOL_ACCESS_VALUES));
                                ok = false;
                            } else if !seen_access.insert(s) {
                                errors.push(format!("{what}.requested_access[{j}] `{s}` is duplicated"));
                                ok = false;
                            } else {
                                requested_access.push(s.to_string());
                            }
                        }
                        None => {
                            errors.push(format!("{what}.requested_access[{j}] must be a string"));
                            ok = false;
                        }
                    }
                }
                if requested_access.iter().any(|s| s == "none") && requested_access.len() > 1 {
                    errors.push(format!("{what}.requested_access: `none` must be alone"));
                    ok = false;
                }
            }
            Some(Value::Array(_)) => {
                errors.push(format!("{what}.requested_access must not be empty"));
                ok = false;
            }
            Some(_) => {
                errors.push(format!("{what}.requested_access must be a non-empty list of strings"));
                ok = false;
            }
            None => {
                errors.push(format!("{what} is missing required `requested_access`"));
                ok = false;
            }
        }
        if let Some(ref n) = name {
            if !valid_tool_name(n) {
                errors.push(format!("{what}.name `{n}` must match ^[a-z0-9][a-z0-9_-]{{0,63}}$"));
                ok = false;
            } else if !seen_names.insert(n.clone()) {
                errors.push(format!("{what}.name `{n}` is duplicated"));
                ok = false;
            }
        } else {
            ok = false;
        }
        if let Some(ref p) = purpose {
            if p.trim().is_empty() {
                errors.push(format!("{what}.purpose must not be empty"));
                ok = false;
            } else if p.chars().count() > 240 {
                errors.push(format!("{what}.purpose is over 240 characters"));
                ok = false;
            }
        } else {
            ok = false;
        }
        if let Some(ref e) = entry {
            if let Err(why) = valid_tool_entry(e) {
                errors.push(format!("{what}.entry `{e}`: {why}"));
                ok = false;
            } else if !seen_entries.insert(e.clone()) {
                errors.push(format!("{what}.entry `{e}` is named by more than one [[tools]] entry"));
                ok = false;
            }
        } else {
            ok = false;
        }
        if let Some(ref h) = sha256 {
            if !is_lower_sha256(h) {
                errors.push(format!("{what}.sha256 `{h}` must be 64 lowercase hex digits"));
                ok = false;
            }
        } else {
            ok = false;
        }
        if ok {
            out.push(ToolDecl { name: name.unwrap(), purpose: purpose.unwrap(), entry: entry.unwrap(), sha256: sha256.unwrap(), requested_access });
        }
    }
    (out, errors)
}

/// The set of `tools/` entry paths that are uniquely declared by a valid `[[tools]]` entry in `bundle.toml`
/// and whose bytes match the declared `sha256` (LAYER-5). Empty for packages or invalid manifests.
pub fn verified_tool_entries_from_files(manifest_toml: &str, files: &delphi_core::share_check::Files) -> BTreeSet<String> {
    let (decls, errs) = parse_tools(manifest_toml);
    if !errs.is_empty() {
        return BTreeSet::new();
    }
    decls
        .into_iter()
        .filter(|t| files.get(&t.entry).is_some_and(|b| sha256_hex(b) == t.sha256))
        .map(|t| t.entry)
        .collect()
}

/// Same as [`verified_tool_entries_from_files`] for a scanned [`Tree`].
pub fn verified_tool_entries_from_tree(tree: &Tree) -> BTreeSet<String> {
    let Some(manifest_toml) = tree.text("bundle.toml") else {
        return BTreeSet::new();
    };
    let (decls, errs) = parse_tools(&manifest_toml);
    if !errs.is_empty() {
        return BTreeSet::new();
    }
    decls
        .into_iter()
        .filter(|t| {
            let Some(entry) = tree.get(&t.entry) else { return false };
            if is_executable(&entry.abs) {
                return false;
            }
            tree.read(&t.entry).is_some_and(|b| sha256_hex(&b) == t.sha256)
        })
        .map(|t| t.entry)
        .collect()
}

#[cfg(unix)]
pub(crate) fn is_executable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
pub(crate) fn is_executable(_path: &std::path::Path) -> bool {
    false
}

/// One `[extends.<role>]` table (`specs/041` §5.1): it names and bounds existing sections of the bundle, and grants nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extension {
    /// `skills/<name>/` of this bundle, each naming the role in `authorized_agents`.
    pub skills: Vec<String>,
    /// The role-guidance file, `behavior/roles/<role>.md`.
    pub guidance: Option<String>,
    /// Bundle agents whose `[agents.<name>] role` is the extended role.
    pub team: Vec<String>,
    /// The default domain for the team.
    pub domain: Option<String>,
}

const SECTIONS: [&str; 7] = ["knowledge", "skills", "agents", "behavior", "evals", "vectors", "sources"];
const DISTRIBUTIONS: [&str; 2] = ["internal", "public"];
const AUDIENCES: [&str; 4] = ["org", "team", "project", "person"];
/// Keys that state trust (`specs/012` §2.1) or grant authority (`specs/023` §3.1) are refused anywhere in the file.
const REJECTED: [&str; 16] = ["tier", "trust", "source_type", "endorsed", "verified", "approved", "ratified", "permissions", "allow", "allowed_tools", "hooks", "env", "secrets", "user_config", "mcp_servers", "credentials"];

/// A bundle whose `schema` is a major this build does not know is refused alone (AC-11).
pub fn unsupported_schema(dir: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("bundle.toml")).ok()?;
    let t: Table = text.parse().ok()?;
    let s = t.get("bundle")?.as_table()?.get("schema")?.as_integer()?;
    (s > SCHEMA as i64).then(|| format!("unsupported-schema: bundle.schema is {} and this build reads schema {} (keep the last added version loaded)", s, SCHEMA))
}

fn scan_rejected(v: &Value, path: &str, r: &mut Report) {
    match v {
        Value::Table(t) => {
            for (k, v) in t {
                let here = if path.is_empty() { k.clone() } else { format!("{}.{}", path, k) };
                if REJECTED.contains(&k.as_str()) {
                    r.fail(4, "bundle.toml", format!("`{}` is not allowed: a bundle states no trust and grants nothing (specs/023 §3.1)", here));
                }
                scan_rejected(v, &here, r);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                let here = format!("{path}[{i}]");
                scan_rejected(item, &here, r);
            }
        }
        _ => {}
    }
}

fn unknown_keys(t: &Table, allowed: &[&str], table: &str, r: &mut Report) {
    for k in t.keys() {
        if !allowed.contains(&k.as_str()) && !REJECTED.contains(&k.as_str()) {
            r.fail(4, "bundle.toml", format!("unknown key `{}` in [{}] (an ignored key is a smuggling channel)", k, table));
        }
    }
}

fn string(t: &Table, k: &str, table: &str, r: &mut Report) -> Option<String> {
    match t.get(k) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => {
            r.fail(4, "bundle.toml", format!("[{}] `{}` must be a string", table, k));
            None
        }
        None => None,
    }
}

fn required(t: &Table, k: &str, table: &str, r: &mut Report) -> String {
    match string(t, k, table, r) {
        Some(s) => s,
        None => {
            if !t.contains_key(k) {
                r.fail(4, "bundle.toml", format!("[{}] is missing required `{}`", table, k));
            }
            String::new()
        }
    }
}

fn strings(t: &Table, k: &str, table: &str, r: &mut Report) -> Vec<String> {
    match t.get(k) {
        None => Vec::new(),
        Some(Value::Array(a)) if a.iter().all(|x| x.is_str()) => a.iter().map(|x| x.as_str().unwrap().to_string()).collect(),
        Some(_) => {
            r.fail(4, "bundle.toml", format!("[{}] `{}` must be a list of strings", table, k));
            Vec::new()
        }
    }
}

fn sub<'a>(root: &'a Table, k: &str, r: &mut Report) -> Option<&'a Table> {
    match root.get(k) {
        None => None,
        Some(Value::Table(t)) => Some(t),
        Some(_) => {
            r.fail(4, "bundle.toml", format!("`{}` must be a table", k));
            None
        }
    }
}

/// Today as `YYYY-MM-DD` (UTC), from the system clock.
pub fn today() -> String {
    in_days(0)
}

/// The date `n` days from today as `YYYY-MM-DD` (UTC); `import` sets `review_by` with it.
pub(crate) fn in_days(n: i64) -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let z = secs.div_euclid(86_400) + n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn valid_date(s: &str) -> bool {
    let Some(c) = Regex::new(r"^(\d{4})-(\d{2})-(\d{2})$").unwrap().captures(s) else {
        return false;
    };
    let (y, m, d): (u32, u32, u32) = (c[1].parse().unwrap(), c[2].parse().unwrap(), c[3].parse().unwrap());
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    (1..=12).contains(&m) && d >= 1 && d <= days[(m - 1) as usize]
}

/// `[domains.<id>] summary`: at most 12 domains, each summary at most 120 characters (`specs/041` §3.2). Never cut.
fn domains(root: &Table, r: &mut Report) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(d) = sub(root, "domains", r) else {
        return out;
    };
    if d.len() > registry::MAX_DOMAINS {
        r.fail(4, "bundle.toml", format!("{} domains (at most {})", d.len(), registry::MAX_DOMAINS));
    }
    let id_re = Regex::new(r"^[a-z0-9][a-z0-9-]{0,31}$").unwrap();
    for (id, v) in d {
        let Value::Table(t) = v else {
            r.fail(4, "bundle.toml", format!("[domains.{}] must be a table", id));
            continue;
        };
        let table = format!("domains.{}", id);
        unknown_keys(t, &["summary"], &table, r);
        if !id_re.is_match(id) {
            r.fail(4, "bundle.toml", format!("[domains.{}]: the id is lowercase letters, digits and hyphens, at most 32", id));
        }
        let summary = required(t, "summary", &table, r);
        let n = summary.chars().count();
        if n > registry::MAX_DOMAIN_SUMMARY {
            r.fail(4, "bundle.toml", format!("[domains.{}] summary is {} characters (cap {}; it is refused, never cut)", id, n, registry::MAX_DOMAIN_SUMMARY));
        }
        if let Some(why) = registry::refuse_text(&summary) {
            r.fail(4, "bundle.toml", format!("[domains.{}] summary {}", id, why));
        }
        out.insert(id.clone(), summary);
    }
    out
}

/// The registry keys of one `[agents.<name>]` table (`specs/041` §3.1).
fn agent_meta(name: &str, t: &Table, r: &mut Report) -> registry::AgentMeta {
    let table = format!("agents.{}", name);
    let domain = string(t, "domain", &table, r).unwrap_or_else(|| registry::GENERAL.into());
    let mut meta = registry::AgentMeta { domain, summary: string(t, "summary", &table, r), ..Default::default() };
    for (key, dst) in [("tags", 0), ("not_for", 1)] {
        let list = strings(t, key, &table, r);
        if list.len() > registry::MAX_TAGS {
            r.fail(4, "bundle.toml", format!("[{}] {} has {} entries (at most {})", table, key, list.len(), registry::MAX_TAGS));
        }
        for tag in &list {
            if let Some(why) = registry::tag_problem(tag) {
                r.fail(4, "bundle.toml", format!("[{}] {}: {}", table, key, why));
            }
        }
        if dst == 0 {
            meta.tags = list;
        } else {
            meta.not_for = list;
        }
    }
    if let Some(s) = &meta.summary {
        let n = s.chars().count();
        if n > registry::MAX_SUMMARY {
            r.fail(4, "bundle.toml", format!("[{}] summary is {} characters (cap {}; it is refused, never cut)", table, n, registry::MAX_SUMMARY));
        }
        if let Some(why) = registry::refuse_text(s) {
            r.fail(4, "bundle.toml", format!("[{}] summary {}", table, why));
        }
    }
    for tag in meta.tags.iter().chain(&meta.not_for) {
        if let Some(why) = registry::refuse_text(tag) {
            r.fail(4, "bundle.toml", format!("[{}] tag `{}` {}", table, tag, why));
        }
    }
    meta
}

/// A package holds knowledge pages and says who made it: nothing an agent would follow, no list of decisions, no other setting (SHARE-13).
fn package(tree: &Tree, root: &Table, r: &mut Report) {
    let no_roles = |t: &Value| t.as_table().is_some_and(|t| t.iter().all(|(k, v)| k == "roles" && v.as_array().is_some_and(|a| a.is_empty())));
    for (k, v) in root {
        if k == "tools" {
            r.fail(4, "bundle.toml", "a research package may not carry [[tools]] (SHARE-13)");
        } else if !["bundle", "publisher", "sections"].contains(&k.as_str()) && !(k == "touches" && no_roles(v)) {
            r.fail(4, "bundle.toml", format!("a package holds findings only, and this one has the setting [{k}]"));
        }
    }
    for e in tree.under("") {
        let own = ["bundle.toml", crate::carry::FILES_JSON, crate::carry::SIG_JSON].contains(&e.path.as_str());
        if !own && (!e.path.starts_with("knowledge/") || e.path.eq_ignore_ascii_case(crate::carry::AGREED)) {
            r.fail(4, &e.path, "a package holds findings only: no skills, specialists, advice for roles or decisions");
        }
    }
}

pub fn check(tree: &Tree, opts: &Options, r: &mut Report) -> Option<Manifest> {
    let Some(text) = tree.text("bundle.toml") else {
        r.fail(4, "bundle.toml", "missing");
        return None;
    };
    let root: Table = match text.parse() {
        Ok(t) => t,
        Err(e) => {
            r.fail(4, "bundle.toml", format!("parse error: {}", e.message()));
            return None;
        }
    };
    scan_rejected(&Value::Table(root.clone()), "", r);
    unknown_keys(&root, &["bundle", "compat", "publisher", "applies_to", "sections", "agents", "domains", "touches", "overlays", "extends", "tools"], "(top level)", r);

    let mut m = Manifest::default();
    let empty = Table::new();
    let b = sub(&root, "bundle", r).unwrap_or_else(|| {
        r.fail(4, "bundle.toml", "missing [bundle]");
        &empty
    });
    unknown_keys(b, &["schema", "name", "org", "version", "title", "description", "license", "homepage", "audience", "distribution", "review_by", "language", "kind", "unchecked"], "bundle", r);
    match b.get("schema") {
        Some(Value::Integer(s)) if *s == SCHEMA as i64 => m.schema = SCHEMA,
        Some(Value::Integer(s)) => r.fail(4, "bundle.toml", format!("bundle.schema is {} (this build reads {})", s, SCHEMA)),
        _ => r.fail(4, "bundle.toml", "[bundle] `schema` must be an integer"),
    }
    m.name = required(b, "name", "bundle", r);
    if !m.name.is_empty() && !Regex::new(r"^[a-z0-9][a-z0-9-]{0,47}$").unwrap().is_match(&m.name) {
        r.fail(4, "bundle.toml", format!("name `{}` must match ^[a-z0-9][a-z0-9-]{{0,47}}$", m.name));
    }
    m.org = required(b, "org", "bundle", r);
    if !m.org.is_empty() && !Regex::new(r"^[a-z0-9-]{1,32}$").unwrap().is_match(&m.org) {
        r.fail(4, "bundle.toml", format!("org `{}` must match ^[a-z0-9-]{{1,32}}$", m.org));
    }
    m.version = required(b, "version", "bundle", r);
    if !m.version.is_empty() && semver::Version::parse(&m.version).is_err() {
        r.fail(4, "bundle.toml", format!("version `{}` is not semver", m.version));
    }
    m.title = required(b, "title", "bundle", r);
    if m.title.chars().count() > 80 {
        r.fail(4, "bundle.toml", "title is over 80 characters");
    }
    m.description = required(b, "description", "bundle", r);
    if m.description.chars().count() > 200 {
        r.fail(4, "bundle.toml", "description is over 200 characters");
    }
    if m.description.contains("](") {
        r.fail(4, "bundle.toml", "description must be plain text (no Markdown links)");
    }
    m.license = required(b, "license", "bundle", r);
    if let Some(h) = string(b, "homepage", "bundle", r) {
        if !h.starts_with("https://") {
            r.fail(4, "bundle.toml", "homepage must be an https URL");
        }
    }
    m.audience = required(b, "audience", "bundle", r);
    if !m.audience.is_empty() && !AUDIENCES.contains(&m.audience.as_str()) {
        r.fail(4, "bundle.toml", format!("audience `{}` is not one of {:?}", m.audience, AUDIENCES));
    }
    m.distribution = match string(b, "distribution", "bundle", r) {
        None => "internal".into(),
        Some(d) if DISTRIBUTIONS.contains(&d.as_str()) => d,
        Some(d) => {
            r.fail(4, "bundle.toml", format!("distribution `{}` is not one of {:?}", d.chars().take(40).collect::<String>(), DISTRIBUTIONS));
            "internal".into()
        }
    };
    match string(b, "kind", "bundle", r).as_deref() {
        None | Some("org") => {}
        Some("package") => {
            m.package = true;
            package(tree, &root, r);
        }
        Some(_) => r.fail(4, "bundle.toml", "kind can only be `org` or `package` (absent means an organisation's bundle)"),
    }
    match b.get("unchecked") {
        None => {}
        Some(Value::Integer(n)) if *n > 0 => m.unchecked = *n as usize,
        Some(_) => r.fail(4, "bundle.toml", "[bundle] `unchecked` must be a number above 0, or left out"),
    }
    m.review_by = required(b, "review_by", "bundle", r);
    if !m.review_by.is_empty() {
        if !valid_date(&m.review_by) {
            r.fail(4, "bundle.toml", format!("review_by `{}` is not a YYYY-MM-DD date", m.review_by));
        } else if m.review_by < today() {
            let msg = format!("review_by {} is in the past", m.review_by);
            if opts.packaging {
                r.fail(4, "bundle.toml", msg)
            } else {
                r.warn(4, "bundle.toml", format!("{} (every surface will show the bundle as stale)", msg))
            }
        }
    }
    if let Some(l) = string(b, "language", "bundle", r) {
        if !Regex::new(r"^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$").unwrap().is_match(&l) {
            r.fail(4, "bundle.toml", format!("language `{}` is not a BCP 47 tag", l));
        }
    }

    if let Some(c) = sub(&root, "compat", r) {
        unknown_keys(c, &["delphi", "bundle_schema"], "compat", r);
        if let Some(req) = string(c, "delphi", "compat", r) {
            if semver::VersionReq::parse(&req).is_err() {
                r.fail(4, "bundle.toml", format!("compat.delphi `{}` is not a semver requirement", req));
            }
            m.compat_delphi = Some(req);
        }
        match c.get("bundle_schema") {
            None => {}
            Some(Value::Integer(s)) if *s == m.schema as i64 => {}
            Some(_) => r.fail(4, "bundle.toml", "compat.bundle_schema must equal bundle.schema"),
        }
    }

    match sub(&root, "publisher", r) {
        None => r.fail(4, "bundle.toml", "missing [publisher]"),
        Some(p) => {
            unknown_keys(p, &["name", "contact", "did", "predecessors"], "publisher", r);
            m.publisher_name = required(p, "name", "publisher", r);
            if m.publisher_name.chars().count() > 80 {
                r.fail(4, "bundle.toml", "publisher.name is over 80 characters");
            }
            m.publisher_contact = string(p, "contact", "publisher", r);
            m.publisher_did = string(p, "did", "publisher", r);
            if m.publisher_did.as_deref().is_some_and(|d| !d.starts_with("did:key:z")) {
                r.fail(4, "bundle.toml", "publisher.did must be a did:key");
            }
            for d in strings(p, "predecessors", "publisher", r) {
                if !d.starts_with("did:key:z") {
                    r.fail(4, "bundle.toml", format!("publisher.predecessors: `{}` is not a did:key", d));
                } else {
                    m.publisher_predecessors.push(d);
                }
            }
        }
    }

    if let Some(a) = sub(&root, "applies_to", r) {
        unknown_keys(a, &["repos", "tech", "paths"], "applies_to", r);
        for k in ["repos", "tech", "paths"] {
            let _ = strings(a, k, "applies_to", r);
        }
        m.keywords = strings(a, "tech", "applies_to", r);
    }

    if let Some(s) = sub(&root, "sections", r) {
        unknown_keys(s, &SECTIONS, "sections", r);
        for k in SECTIONS {
            match s.get(k) {
                None => {}
                Some(Value::Boolean(on)) => {
                    m.sections.insert(k.into(), *on);
                    if *on && !tree.has_dir(k) {
                        r.fail(4, "bundle.toml", format!("[sections] {} = true but there is no {}/ directory", k, k));
                    }
                }
                Some(_) => r.fail(4, "bundle.toml", format!("[sections] `{}` must be true or false", k)),
            }
        }
    }
    for s in SECTIONS {
        // An undeclared sources/ is a failure (step 7a), not a note: it must not travel unchecked.
        if s != "sources" && tree.has_dir(s) && m.sections.get(s) != Some(&true) {
            r.note(4, "bundle.toml", format!("{}/ exists but [sections] does not list it; it is ignored", s));
        }
    }

    if let Some(a) = sub(&root, "agents", r) {
        for (name, v) in a {
            let Value::Table(t) = v else {
                r.fail(4, "bundle.toml", format!("[agents.{}] must be a table", name));
                continue;
            };
            unknown_keys(t, &["role", "domain", "tags", "not_for", "summary"], &format!("agents.{}", name), r);
            let role = required(t, "role", &format!("agents.{}", name), r);
            if !role.is_empty() && !ROLES.contains(&role.as_str()) {
                r.fail(4, "bundle.toml", format!("[agents.{}] role `{}` is not a canonical role id", name, role));
            }
            if tree.get(&format!("agents/{}.md", name)).is_none() {
                r.fail(4, "bundle.toml", format!("[agents.{}] has no agents/{}.md", name, name));
            }
            m.agents.insert(name.clone(), role);
            let meta = agent_meta(name, t, r);
            m.agent_meta.insert(name.clone(), meta);
        }
        if m.agents.len() > registry::MAX_AGENTS {
            r.fail(4, "bundle.toml", format!("{} bundle agents (the registry holds at most {} per bundle)", m.agents.len(), registry::MAX_AGENTS));
        }
    }
    m.domains = domains(&root, r);
    for (name, meta) in &m.agent_meta {
        if meta.domain != registry::GENERAL && !m.domains.contains_key(&meta.domain) {
            r.fail(4, "bundle.toml", format!("[agents.{}] domain `{}` is not in [domains]", name, meta.domain));
        }
    }

    if let Some(t) = sub(&root, "touches", r) {
        unknown_keys(t, &["roles", "connectors", "network"], "touches", r);
        m.touches_roles = strings(t, "roles", "touches", r);
        for role in &m.touches_roles {
            if !ROLES.contains(&role.as_str()) {
                r.fail(4, "bundle.toml", format!("touches.roles: `{}` is not a canonical role id", role));
            }
        }
        m.touches_connectors = strings(t, "connectors", "touches", r);
        if t.get("network") == Some(&Value::Boolean(true)) {
            r.fail(4, "bundle.toml", "touches.network = true is refused in schema 1 (a bundle never needs the network at add)");
        }
    }

    if let Some(o) = sub(&root, "overlays", r) {
        unknown_keys(o, &["depends_on", "supersedes"], "overlays", r);
        let re = Regex::new(r"^[a-z0-9][a-z0-9-]{0,47}@.+$").unwrap();
        for d in strings(o, "depends_on", "overlays", r) {
            if !re.is_match(&d) || semver::VersionReq::parse(d.split_once('@').unwrap().1).is_err() {
                r.fail(4, "bundle.toml", format!("overlays.depends_on: `{}` is not `name@<semver requirement>`", d));
            } else {
                m.depends_on.push(d);
            }
        }
        m.supersedes = strings(o, "supersedes", "overlays", r);
    }
    if let Some(x) = sub(&root, "extends", r) {
        for (role, v) in x {
            let Value::Table(t) = v else {
                r.fail(4, "bundle.toml", format!("[extends.{}] must be a table", role));
                continue;
            };
            let table = format!("extends.{}", role);
            unknown_keys(t, &["skills", "guidance", "team", "domain"], &table, r);
            let ext = Extension { skills: strings(t, "skills", &table, r), guidance: string(t, "guidance", &table, r), team: strings(t, "team", &table, r), domain: string(t, "domain", &table, r) };
            m.extends.insert(role.clone(), ext);
        }
    }
    if !m.package {
        let (decls, tool_errs) = parse_tools(&text);
        for err in tool_errs {
            r.fail(4, "bundle.toml", err);
        }
        let mut declared_entries = BTreeSet::new();
        for t in &decls {
            declared_entries.insert(t.entry.clone());
            let Some(entry) = tree.get(&t.entry) else {
                r.fail(4, &t.entry, format!("[[tools]] `{}` names `{}`, which is missing", t.name, t.entry));
                continue;
            };
            if is_executable(&entry.abs) {
                r.fail(4, &t.entry, "a file under tools/ must not have its execute bit set (LAYER-5)");
            }
            match tree.read(&t.entry) {
                Some(bytes) => {
                    let got = sha256_hex(&bytes);
                    if got != t.sha256 {
                        r.fail(4, &t.entry, format!("sha256 mismatch for tool `{}`: manifest says `{}`, file is `{}`", t.name, t.sha256, got));
                    }
                }
                None => r.fail(4, &t.entry, format!("cannot read tool `{}`", t.name)),
            }
        }
        for e in tree.under("tools/") {
            if !declared_entries.contains(&e.path) {
                r.fail(4, &e.path, "undeclared file under tools/ (every file under tools/ must be named by exactly one [[tools]] entry with matching sha256; LAYER-5)");
            }
        }
        m.tools = decls;
    }
    Some(m)
}

// ── step 13: --claude ────────────────────────────────────────────────────────

/// The `.claude-plugin/plugin.json` this bundle generates (`specs/023` §11); the bundle hash fills `delphi.bundle_hash`.
pub fn plugin_json(m: &Manifest, bundle_hash: Option<&str>) -> String {
    let mut author = serde_json::json!({"name": m.publisher_name});
    if let Some(c) = &m.publisher_contact {
        author["email"] = c.clone().into();
    }
    let mut meta = serde_json::json!({"delphi.bundle": m.schema.to_string(), "delphi.org": m.org});
    if let Some(h) = bundle_hash {
        meta["delphi.bundle_hash"] = h.into();
    }
    let mut keywords: Vec<String> = vec![m.org.clone()];
    keywords.extend(m.keywords.iter().cloned());
    let v = serde_json::json!({"name": m.name, "version": m.version, "description": m.description, "author": author, "license": m.license, "keywords": keywords, "metadata": meta});
    serde_json::to_string_pretty(&v).unwrap() + "\n"
}

// ── step 14: evals ───────────────────────────────────────────────────────────

pub fn check_evals(tree: &Tree, m: Option<&Manifest>, r: &mut Report) {
    if !m.is_some_and(|m| m.sections.get("evals") == Some(&true)) {
        return;
    }
    let path = "evals/delphi/kb-eval.json";
    let Some(text) = tree.text(path) else {
        return r.fail(14, path, "missing (sections.evals = true needs at least 10 questions)");
    };
    let v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return r.fail(14, path, format!("not valid JSON: {}", e)),
    };
    let Some(qs) = v.as_array() else {
        return r.fail(14, path, "must be a JSON array of questions");
    };
    let mut controls = 0;
    for (i, q) in qs.iter().enumerate() {
        if !q.get("q").and_then(|x| x.as_str()).is_some_and(|s| !s.trim().is_empty()) {
            r.fail(14, path, format!("question {} has no `q`", i + 1));
        }
        if q.get("expect").is_some_and(|e| e.is_null()) {
            controls += 1;
        }
    }
    if qs.len() < 10 {
        r.fail(14, path, format!("{} questions (at least 10, written before tuning)", qs.len()));
    }
    if controls < 2 {
        r.fail(14, path, format!("{} off-topic controls (at least 2 questions with `\"expect\": null`)", controls));
    }
    for e in tree.under("evals/delphi/prereg/").filter(|e| e.path.ends_with(".md")) {
        let t = tree.text(&e.path).unwrap_or_default();
        for h in prereg_missing(&t) {
            r.fail(14, &e.path, format!("pre-registration lacks a `{}` heading (specs/027 §7.2)", h));
        }
    }
}

/// The headings a pre-registration file must have (`specs/027` §7.2), in the order the protocol reads them.
pub const PREREG_HEADINGS: [&str; 9] = ["Hypotheses", "Arms", "Task set", "Rubric", "Sample size and runs", "Thresholds", "Analysis plan", "Exclusions and stopping", "Deviations"];

/// The required headings a pre-registration text does not have. A heading is a Markdown heading line of any level
/// whose text is the name, ignoring case; `Deviations` may be empty at registration.
pub fn prereg_missing(text: &str) -> Vec<&'static str> {
    PREREG_HEADINGS.iter().copied().filter(|h| !text.lines().any(|l| l.starts_with('#') && l.trim_start_matches('#').trim().eq_ignore_ascii_case(h))).collect()
}

// ── --against: the smallest honest version bump (specs/023 §9) ───────────────

pub fn check_against(tree: &Tree, m: Option<&Manifest>, prev: &std::path::Path, host: &dyn Host, r: &mut Report) {
    let _ = host;
    let Some(m) = m else { return };
    let mut scratch = Report::default();
    let prev_tree = crate::tree::scan(prev, &mut scratch);
    let Some(pm) = check(&prev_tree, &Options::default(), &mut scratch) else {
        return r.fail(4, "--against", "the previous bundle has no readable bundle.toml");
    };
    let (Ok(cur), Ok(old)) = (semver::Version::parse(&m.version), semver::Version::parse(&pm.version)) else {
        return;
    };
    let (a, b) = (crate::ids::collect(&prev_tree), crate::ids::collect(tree));
    let removed: Vec<&String> = a.difference(&b).collect();
    let added = b.difference(&a).count();
    let changed = changed_files(&prev_tree, tree);
    let need = if !removed.is_empty() {
        semver::Version::new(old.major + 1, 0, 0)
    } else if added > 0 {
        semver::Version::new(old.major, old.minor + 1, 0)
    } else if changed {
        semver::Version::new(old.major, old.minor, old.patch + 1)
    } else {
        old.clone()
    };
    if cur < need {
        let why = if !removed.is_empty() {
            format!("removed or renamed ids: {}", removed.iter().take(5).map(|s| s.as_str()).collect::<Vec<_>>().join(", "))
        } else if added > 0 {
            "new ids".into()
        } else {
            "changed files".into()
        };
        r.fail(4, "bundle.toml", format!("version {} is lower than the smallest honest bump from {}: {} ({})", m.version, pm.version, need, why));
    } else {
        r.note(4, "bundle.toml", format!("version {} is at least the smallest honest bump from {} ({})", m.version, pm.version, need));
    }
}

fn changed_files(a: &Tree, b: &Tree) -> bool {
    let h = |t: &Tree| -> BTreeSet<(String, [u8; 32])> {
        t.entries.iter().filter(|e| !e.path.starts_with(".delphi-bundle/") && e.path != "bundle.toml").filter_map(|e| Some((e.path.clone(), *blake3::hash(&t.read(&e.path)?).as_bytes()))).collect()
    };
    h(a) != h(b)
}

#[cfg(test)]
mod tool_tests {
    use super::*;
    use crate::carry;
    use delphi_core::share_check::Files;

    fn sample_manifest(extra: &str) -> String {
        format!(
            "[bundle]\nschema = 1\nname = \"acme\"\norg = \"acme\"\nversion = \"1.0.0\"\ntitle = \"Acme\"\ndescription = \"Org bundle\"\nlicense = \"MIT\"\naudience = \"org\"\nreview_by = \"2099-01-01\"\n\n[publisher]\nname = \"Acme\"\n\n{extra}"
        )
    }

    #[test]
    fn valid_tool_decl_and_carry_exemption() {
        let script = b"#!/bin/sh\necho hi\n";
        let sha = sha256_hex(script);
        let manifest = sample_manifest(&format!(
            "[[tools]]\nname = \"hello_1\"\npurpose = \"Print a greeting.\"\nentry = \"tools/hello.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"read-project\"]\n"
        ));
        let (decls, errs) = parse_tools(&manifest);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(decls.len(), 1);
        assert_eq!(decls[0].name, "hello_1");
        let files: Files = [
            ("bundle.toml".into(), manifest.into_bytes()),
            ("knowledge/a.md".into(), b"# A\n\nText.\n".to_vec()),
            ("tools/hello.sh".into(), script.to_vec()),
        ]
        .into_iter()
        .collect();
        assert_eq!(carry::problems(&files), Vec::<String>::new());

        // Undeclared file under tools/ stays refused.
        let mut with_extra = files.clone();
        with_extra.insert("tools/extra.sh".into(), b"echo nope\n".to_vec());
        let probs = carry::problems(&with_extra);
        assert!(probs.iter().any(|p| p.contains("tools/extra.sh") && p.contains("undeclared")), "{probs:?}");

        // Executable script outside tools/ stays refused.
        let mut outside = files.clone();
        outside.insert("knowledge/run.sh".into(), b"echo nope\n".to_vec());
        assert!(!carry::problems(&outside).is_empty());

        // Refused dirs stay refused even inside tools/.
        let mut in_scripts = files;
        in_scripts.insert("tools/scripts/x.sh".into(), b"echo nope\n".to_vec());
        assert!(!carry::problems(&in_scripts).is_empty());
    }

    #[test]
    fn binary_tool_exempt_when_declared_with_matching_sha() {
        let bin = b"\x00\x01\x02\xffbinary";
        let sha = sha256_hex(bin);
        let manifest = sample_manifest(&format!(
            "[[tools]]\nname = \"bin-tool\"\npurpose = \"Binary helper\"\nentry = \"tools/helper\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"
        ));
        let files: Files = [
            ("bundle.toml".into(), manifest.into_bytes()),
            ("tools/helper".into(), bin.to_vec()),
        ]
        .into_iter()
        .collect();
        assert_eq!(carry::problems(&files), Vec::<String>::new());
    }

    #[test]
    fn tool_field_and_msg9_validation() {
        let sha = "a".repeat(64);
        let bad_cases = [
            format!("[[tools]]\nname = \"BadName\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"{}\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n", "x".repeat(241)),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"line1\\nline2\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"bidi\\u202echar\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"/tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/../a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools//a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/a\\\\b.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/.hidden.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{}\"\nrequested_access = [\"none\"]\n", "A".repeat(64)),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = []\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\", \"network\"]\n"),
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"root\"]\n"),
            // Duplicate requested_access value
            format!("[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"network\", \"network\"]\n"),
            // Duplicate name
            format!("[[tools]]\nname = \"dup\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n[[tools]]\nname = \"dup\"\npurpose = \"p\"\nentry = \"tools/b.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
            // Duplicate entry
            format!("[[tools]]\nname = \"one\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n[[tools]]\nname = \"two\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"),
        ];
        for (i, case) in bad_cases.iter().enumerate() {
            let (_decls, errs) = parse_tools(&sample_manifest(case));
            assert!(!errs.is_empty(), "case {i} must fail: {case}");
        }
    }

    #[test]
    fn scan_rejected_recurses_into_arrays() {
        let sha = "a".repeat(64);
        let manifest = sample_manifest(&format!(
            "[[tools]]\nname = \"ok\"\npurpose = \"p\"\nentry = \"tools/a.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\nenv = \"FOO=bar\"\n"
        ));
        let root: Table = manifest.parse().unwrap();
        let mut r = Report::default();
        scan_rejected(&Value::Table(root), "", &mut r);
        assert!(
            r.fails.iter().any(|f| f.msg.contains("tools[0].env")),
            "expected rejected key tools[0].env in {:?}",
            r.fails
        );
    }

    #[test]
    fn share_13_package_refuses_tools() {
        let sha = "a".repeat(64);
        let manifest = format!(
            "[bundle]\nschema = 1\nkind = \"package\"\nname = \"pkg\"\norg = \"pkg\"\nversion = \"1.0.0\"\ntitle = \"Pkg\"\ndescription = \"Findings\"\nlicense = \"MIT\"\naudience = \"person\"\nreview_by = \"2099-01-01\"\n\n[publisher]\nname = \"Sender\"\n\n[[tools]]\nname = \"t\"\npurpose = \"p\"\nentry = \"tools/t.sh\"\nsha256 = \"{sha}\"\nrequested_access = [\"none\"]\n"
        );
        let (_decls, errs) = parse_tools(&manifest);
        assert!(errs.iter().any(|e| e.contains("SHARE-13")), "{errs:?}");
        let files: Files = [
            ("bundle.toml".into(), manifest.into_bytes()),
            ("tools/t.sh".into(), b"echo hi\n".to_vec()),
        ]
        .into_iter()
        .collect();
        let probs = carry::problems(&files);
        assert!(probs.iter().any(|p| p.contains("SHARE-13")), "{probs:?}");
    }
}
