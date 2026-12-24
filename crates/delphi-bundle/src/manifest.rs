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

/// The `[extends]` tables of a `bundle.toml`, read without judging them: `validate` has already refused a bad one at add,
/// and a reader of the cache only needs the names. A table that is not a table, or a key of the wrong type, is left out.
pub fn extends_of(root: &Table) -> BTreeMap<String, Extension> {
    let mut out = BTreeMap::new();
    let Some(Value::Table(x)) = root.get("extends") else { return out };
    let list = |t: &Table, k: &str| -> Vec<String> { t.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default() };
    for (role, v) in x {
        let Value::Table(t) = v else { continue };
        let s = |k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
        out.insert(role.clone(), Extension { skills: list(t, "skills"), guidance: s("guidance"), team: list(t, "team"), domain: s("domain") });
    }
    out
}

/// [`extends_of`] for the text of a `bundle.toml`; empty when it does not parse.
pub fn extends_of_text(text: &str) -> BTreeMap<String, Extension> {
    text.parse::<Table>().map(|t| extends_of(&t)).unwrap_or_default()
}

const SECTIONS: [&str; 7] = ["knowledge", "skills", "agents", "behavior", "evals", "vectors", "sources"];
const DISTRIBUTIONS: [&str; 2] = ["internal", "public"];
const AUDIENCES: [&str; 4] = ["org", "team", "project", "person"];
/// Keys that state trust (`specs/012` §2.1) or grant authority (`specs/023` §3.1) are refused anywhere in the file.
const REJECTED: [&str; 16] = [
    "tier", "trust", "source_type", "endorsed", "verified", "approved", "ratified", "permissions", "allow", "allowed_tools", "hooks", "env", "secrets", "user_config", "mcp_servers", "credentials",
];

/// A bundle whose `schema` is a major this build does not know is refused alone (AC-11).
pub fn unsupported_schema(dir: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("bundle.toml")).ok()?;
    let t: Table = text.parse().ok()?;
    let s = t.get("bundle")?.as_table()?.get("schema")?.as_integer()?;
    (s > SCHEMA as i64).then(|| format!("unsupported-schema: bundle.schema is {} and this build reads schema {} (keep the last added version loaded)", s, SCHEMA))
}

fn scan_rejected(v: &Value, path: &str, r: &mut Report) {
    if let Value::Table(t) = v {
        for (k, v) in t {
            let here = if path.is_empty() { k.clone() } else { format!("{}.{}", path, k) };
            if REJECTED.contains(&k.as_str()) {
                r.fail(4, "bundle.toml", format!("`{}` is not allowed: a bundle states no trust and grants nothing (specs/023 §3.1)", here));
            }
            scan_rejected(v, &here, r);
        }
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
fn today() -> String {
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
    let Some(c) = Regex::new(r"^(\d{4})-(\d{2})-(\d{2})$").unwrap().captures(s) else { return false };
    let (y, m, d): (u32, u32, u32) = (c[1].parse().unwrap(), c[2].parse().unwrap(), c[3].parse().unwrap());
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    (1..=12).contains(&m) && d >= 1 && d <= days[(m - 1) as usize]
}

/// `[domains.<id>] summary`: at most 12 domains, each summary at most 120 characters (`specs/041` §3.2). Never cut.
fn domains(root: &Table, r: &mut Report) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(d) = sub(root, "domains", r) else { return out };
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
    unknown_keys(&root, &["bundle", "compat", "publisher", "applies_to", "sections", "agents", "domains", "touches", "overlays", "extends"], "(top level)", r);

    let mut m = Manifest::default();
    let empty = Table::new();
    let b = sub(&root, "bundle", r).unwrap_or_else(|| {
        r.fail(4, "bundle.toml", "missing [bundle]");
        &empty
    });
    unknown_keys(b, &["schema", "name", "org", "version", "title", "description", "license", "homepage", "audience", "distribution", "review_by", "language"], "bundle", r);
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
    m.review_by = required(b, "review_by", "bundle", r);
    if !m.review_by.is_empty() {
        if !valid_date(&m.review_by) {
            r.fail(4, "bundle.toml", format!("review_by `{}` is not a YYYY-MM-DD date", m.review_by));
        } else if m.review_by < today() {
            let msg = format!("review_by {} is in the past", m.review_by);
            if opts.packaging { r.fail(4, "bundle.toml", msg) } else { r.warn(4, "bundle.toml", format!("{} (every surface will show the bundle as stale)", msg)) }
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
    let Some(qs) = v.as_array() else { return r.fail(14, path, "must be a JSON array of questions") };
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
    PREREG_HEADINGS
        .iter()
        .copied()
        .filter(|h| !text.lines().any(|l| l.starts_with('#') && l.trim_start_matches('#').trim().eq_ignore_ascii_case(h)))
        .collect()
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
    let (Ok(cur), Ok(old)) = (semver::Version::parse(&m.version), semver::Version::parse(&pm.version)) else { return };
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
        let why = if !removed.is_empty() { format!("removed or renamed ids: {}", removed.iter().take(5).map(|s| s.as_str()).collect::<Vec<_>>().join(", ")) } else if added > 0 { "new ids".into() } else { "changed files".into() };
        r.fail(4, "bundle.toml", format!("version {} is lower than the smallest honest bump from {}: {} ({})", m.version, pm.version, need, why));
    } else {
        r.note(4, "bundle.toml", format!("version {} is at least the smallest honest bump from {} ({})", m.version, pm.version, need));
    }
}

fn changed_files(a: &Tree, b: &Tree) -> bool {
    let h = |t: &Tree| -> BTreeSet<(String, [u8; 32])> {
        t.entries
            .iter()
            .filter(|e| !e.path.starts_with(".delphi-bundle/") && e.path != "bundle.toml")
            .filter_map(|e| Some((e.path.clone(), *blake3::hash(&t.read(&e.path)?).as_bytes())))
            .collect()
    };
    h(a) != h(b)
}
