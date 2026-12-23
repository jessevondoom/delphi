//! The connectors a bundle needs, checked against this install (`specs/027` §12 item 3).
//!
//! A bundle declares what it will need: `touches.connectors`, and on each pointer source an optional `access` (a connector
//! name or `web`; with none, the host of its URL). `delphi doctor`, `delphi bundle list` and `bundle add --dry-run` compare
//! those with the `[connectors.*]` this workspace has and say, for each, present, missing or unknown. Nothing is refused for
//! a missing connector and a declaration grants nothing (`specs/025` §2, D-21).
//!
//! These reports are the operator's alone. Inside an agent seat the same commands print one fixed line in their place, so
//! nothing an agent can read (a line, a name, a count) differs between an install that has the connector and one that has
//! not. What an agent sees of a pointer is its static bundle metadata, the same everywhere.

use delphi_bundle::DeclaredNeeds;
use std::collections::BTreeSet;
use std::path::Path;

/// The line every report prints in place of its list inside an agent seat: fixed words, identical on every install.
pub const SEAT_LINE: &str = "connector report: shown to the operator only, at a terminal (not inside an agent seat)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// A `[connectors.<name>]` (or the mapped `[connectors.<bundle>-<name>]`) is in this workspace's `config.toml`.
    Present,
    /// No such entry. A connector the host's own account provides is not visible to Delphi, so this is about Delphi's catalog.
    Missing,
    /// Nothing this install can inspect: `web`, or a pointer's URL host.
    Unknown,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Present => "present",
            State::Missing => "missing",
            State::Unknown => "unknown",
        }
    }
}

/// One thing a bundle needs, with where it was declared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    pub name: String,
    pub state: State,
    /// `touches.connectors`, or `source <id>` for a pointer source.
    pub from: Vec<String>,
    /// What the name is: a connector name, or a URL host or `web` (never compared with the catalog). Two needs with the same
    /// name and different kinds are two rows, so a host never takes a connector's state.
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Connector,
    Host,
}

/// The `[connectors.*]` names of a workspace, or `None` when its `config.toml` exists but cannot be read or parsed: then
/// nothing is called missing, every connector is unknown.
pub type Catalog = Option<BTreeSet<String>>;

/// The connector names in a workspace's `config.toml` (`[connectors.*]`). Read as text, never ratified or connected here.
/// No file is an empty catalog. A file that cannot be read, does not parse, or whose `connectors` is not a table is `None`
/// (not inspectable): its connectors are unknown, never missing.
pub fn configured(ws: &Path) -> Catalog {
    let text = match std::fs::read_to_string(ws.join("config.toml")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(BTreeSet::new()),
        Err(_) => return None,
    };
    let v = toml::from_str::<toml::Value>(&text).ok()?;
    match v.get("connectors") {
        None => Some(BTreeSet::new()),
        Some(c) => c.as_table().map(|t| t.keys().cloned().collect()),
    }
}

/// Compare what bundle `name` declares with the connectors configured here. One entry per name, in declaration order.
pub fn check(declared: &DeclaredNeeds, bundle: &str, have: &Catalog) -> Vec<Need> {
    let mut out: Vec<Need> = Vec::new();
    let mut add = |name: String, kind: Kind, state: State, from: String| match out.iter_mut().find(|n| n.name == name && n.kind == kind) {
        Some(n) => {
            if !n.from.contains(&from) {
                n.from.push(from);
            }
        }
        None => out.push(Need { name, state, from: vec![from], kind }),
    };
    let connector = |n: &str| match have {
        None => State::Unknown,
        Some(have) => {
            let mapped = crate::bundle_connect::connector_name(bundle, n);
            if have.contains(n) || mapped.is_some_and(|m| have.contains(&m)) { State::Present } else { State::Missing }
        }
    };
    for c in &declared.connectors {
        add(c.clone(), Kind::Connector, connector(c), "touches.connectors".into());
    }
    for p in &declared.pointers {
        let from = format!("source {}", p.id);
        match (&p.access, &p.host) {
            (Some(a), _) if a == "web" => add("web".into(), Kind::Host, State::Unknown, from),
            (Some(a), _) => add(a.clone(), Kind::Connector, connector(a), from),
            (None, Some(h)) => add(h.clone(), Kind::Host, State::Unknown, from),
            (None, None) => add("(no access and no URL)".into(), Kind::Host, State::Unknown, from),
        }
    }
    out
}

fn why(n: &Need) -> &'static str {
    match n.state {
        State::Present => "configured in config.toml",
        State::Missing => "no [connectors.*] entry here; one your host's own account provides is not visible to Delphi",
        State::Unknown if n.kind == Kind::Connector => "this workspace's config.toml could not be read, so it is not known",
        State::Unknown => "a host this install cannot inspect",
    }
}

/// The report's lines for one bundle: empty when it declares nothing. `operator` is false inside an agent seat, where the
/// one fixed [`SEAT_LINE`] is all that is printed, whatever the bundle declares and whatever this install has.
pub fn lines(declared: &DeclaredNeeds, bundle: &str, have: &Catalog, operator: bool) -> Vec<String> {
    if !operator {
        return vec![SEAT_LINE.to_string()];
    }
    let needs = check(declared, bundle, have);
    if needs.is_empty() {
        return Vec::new();
    }
    let mut out = vec!["connectors it needs (a declaration: it grants nothing, and nothing is refused for a missing one):".to_string()];
    for n in &needs {
        out.push(format!("  {}: {} ({}; {})", n.name, n.state.as_str(), n.from.join(", "), why(n)));
    }
    out
}

/// [`lines`] for a bundle directory and a workspace, deciding `operator` from the process environment (an agent seat is
/// not the operator: `xenia_terminal::seat_env`, the markers the daemon and the bridge set on every seat they start).
pub fn lines_for(ws: &Path, bundle: &str, dir: &Path) -> Vec<String> {
    lines_for_env(ws, bundle, dir, |k| std::env::var_os(k).is_some())
}

/// [`lines_for`] over an environment lookup, so the seat boundary is tested without changing the process environment.
/// The seat gate comes first: inside a seat nothing is read (no `config.toml`, no bundle file), so neither the output nor the
/// time it takes depends on what this install has.
pub fn lines_for_env(ws: &Path, bundle: &str, dir: &Path, has: impl Fn(&str) -> bool) -> Vec<String> {
    if crate::xenia_terminal::seat_env(has) {
        return vec![SEAT_LINE.to_string()];
    }
    lines(&delphi_bundle::declared_needs(dir), bundle, &configured(ws), true)
}

/// [`crate::xenia_terminal::inside_an_agent_seat`] over a lookup, for the doctor's own use and its tests.
pub fn operator_env(has: impl Fn(&str) -> bool) -> bool {
    !crate::xenia_terminal::seat_env(has)
}

#[cfg(test)]
mod tests {
    use super::*;
    use delphi_bundle::sources::PointerNeed;

    fn declared() -> DeclaredNeeds {
        DeclaredNeeds {
            connectors: vec!["slack".into(), "drive".into()],
            pointers: vec![
                PointerNeed { id: "runbook".into(), access: Some("slack".into()), host: Some("acme.slack.com".into()) },
                PointerNeed { id: "style".into(), access: None, host: Some("wiki.acme.example".into()) },
                PointerNeed { id: "public".into(), access: Some("web".into()), host: None },
            ],
        }
    }

    #[test]
    fn each_need_is_present_missing_or_unknown_and_a_mapped_connector_counts() {
        let have: Catalog = Some(["platform-drive".to_string()].into());
        let needs = check(&declared(), "platform", &have);
        let got: Vec<(&str, State, usize)> = needs.iter().map(|n| (n.name.as_str(), n.state, n.from.len())).collect();
        assert_eq!(got, vec![("slack", State::Missing, 2), ("drive", State::Present, 1), ("wiki.acme.example", State::Unknown, 1), ("web", State::Unknown, 1)]);
        let have: Catalog = Some(["slack".to_string()].into());
        assert_eq!(check(&declared(), "platform", &have)[0].state, State::Present);
        assert!(lines(&DeclaredNeeds::default(), "platform", &have, true).is_empty(), "a bundle that declares nothing prints nothing");
        // a config.toml that cannot be read calls nothing missing
        assert!(check(&declared(), "platform", &None).iter().all(|n| n.state == State::Unknown));
    }

    // red-team t_0177: a pointer's URL host never takes the state of a connector with the same name
    #[test]
    fn a_host_and_a_connector_with_the_same_name_are_two_rows() {
        let d = DeclaredNeeds { connectors: vec!["wiki".into()], pointers: vec![PointerNeed { id: "p".into(), access: None, host: Some("wiki".into()) }] };
        let needs = check(&d, "platform", &Some(["wiki".to_string()].into()));
        let got: Vec<(Kind, State)> = needs.iter().map(|n| (n.kind, n.state)).collect();
        assert_eq!(got, vec![(Kind::Connector, State::Present), (Kind::Host, State::Unknown)]);
    }

    #[test]
    fn an_unreadable_config_is_not_inspectable_and_no_file_is_an_empty_catalog() {
        let ws = tempfile::tempdir().unwrap();
        assert_eq!(configured(ws.path()), Some(BTreeSet::new()));
        std::fs::write(ws.path().join("config.toml"), "not toml [").unwrap();
        assert_eq!(configured(ws.path()), None);
        // parseable, but `connectors` is not a table: not inspectable either
        std::fs::write(ws.path().join("config.toml"), "connectors = \"invalid\"\n").unwrap();
        assert_eq!(configured(ws.path()), None);
        std::fs::write(ws.path().join("config.toml"), "[workspace]\nname = \"w\"\n").unwrap();
        assert_eq!(configured(ws.path()), Some(BTreeSet::new()), "no connectors table is an empty catalog");
        // a config.toml that exists but cannot be read (here a directory: the read fails with an error other than NotFound)
        let dir_ws = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir_ws.path().join("config.toml")).unwrap();
        assert_eq!(configured(dir_ws.path()), None);
        std::fs::write(ws.path().join("config.toml"), "[connectors.slack]\nurl = \"https://x.example\"\n").unwrap();
        assert_eq!(configured(ws.path()), Some(["slack".to_string()].into()));
    }

    // specs/027 §12 item 3: the report is the operator's; inside an agent seat one fixed line stands in for it, so nothing
    // an agent reads differs between installs with and without the connector.
    #[test]
    fn spec_027_ac_a1_3_inside_an_agent_seat_the_report_is_the_same_on_every_install() {
        let without = lines(&declared(), "platform", &Some(BTreeSet::new()), false);
        let with = lines(&declared(), "platform", &Some(["slack".to_string(), "drive".to_string()].into()), false);
        assert_eq!(without, vec![SEAT_LINE.to_string()]);
        assert_eq!(with, without);
        assert_eq!(lines(&DeclaredNeeds::default(), "platform", &Some(BTreeSet::new()), false), without, "nor does what the bundle declares change it");
        let operator = lines(&declared(), "platform", &Some(BTreeSet::new()), true);
        assert!(operator.iter().any(|l| l.contains("slack: missing")) && operator.iter().any(|l| l.contains("grants nothing")), "{:?}", operator);
    }
}
