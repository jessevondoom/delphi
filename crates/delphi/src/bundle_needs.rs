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
}

/// The connector names in a workspace's `config.toml` (`[connectors.*]`). Read as text, never ratified or connected here.
pub fn configured(ws: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(ws.join("config.toml"))
        .ok()
        .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
        .and_then(|v| v.get("connectors").and_then(|c| c.as_table()).map(|t| t.keys().cloned().collect()))
        .unwrap_or_default()
}

/// Compare what bundle `name` declares with the connectors configured here. One entry per name, in declaration order.
pub fn check(declared: &DeclaredNeeds, bundle: &str, have: &BTreeSet<String>) -> Vec<Need> {
    let mut out: Vec<Need> = Vec::new();
    let mut add = |name: String, state: State, from: String| match out.iter_mut().find(|n| n.name == name) {
        Some(n) => {
            if !n.from.contains(&from) {
                n.from.push(from);
            }
        }
        None => out.push(Need { name, state, from: vec![from] }),
    };
    let connector = |n: &str| {
        let mapped = crate::bundle_connect::connector_name(bundle, n);
        if have.contains(n) || mapped.is_some_and(|m| have.contains(&m)) { State::Present } else { State::Missing }
    };
    for c in &declared.connectors {
        add(c.clone(), connector(c), "touches.connectors".into());
    }
    for p in &declared.pointers {
        let from = format!("source {}", p.id);
        match (&p.access, &p.host) {
            (Some(a), _) if a == "web" => add("web".into(), State::Unknown, from),
            (Some(a), _) => add(a.clone(), connector(a), from),
            (None, Some(h)) => add(h.clone(), State::Unknown, from),
            (None, None) => add("(no access and no URL)".into(), State::Unknown, from),
        }
    }
    out
}

fn why(n: &Need) -> &'static str {
    match n.state {
        State::Present => "configured in config.toml",
        State::Missing => "no [connectors.*] entry here; one your host's own account provides is not visible to Delphi",
        State::Unknown => "a host this install cannot inspect",
    }
}

/// The report's lines for one bundle: empty when it declares nothing. `operator` is false inside an agent seat, where the
/// one fixed [`SEAT_LINE`] is all that is printed, whatever the bundle declares and whatever this install has.
pub fn lines(declared: &DeclaredNeeds, bundle: &str, have: &BTreeSet<String>, operator: bool) -> Vec<String> {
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

/// [`lines`] for a bundle directory and a workspace, deciding `operator` from the process (an agent seat is not).
pub fn lines_for(ws: &Path, bundle: &str, dir: &Path) -> Vec<String> {
    lines(&delphi_bundle::declared_needs(dir), bundle, &configured(ws), !crate::xenia_terminal::inside_an_agent_seat())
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
        let have: BTreeSet<String> = ["platform-drive".to_string()].into();
        let needs = check(&declared(), "platform", &have);
        let got: Vec<(&str, State, usize)> = needs.iter().map(|n| (n.name.as_str(), n.state, n.from.len())).collect();
        assert_eq!(got, vec![("slack", State::Missing, 2), ("drive", State::Present, 1), ("wiki.acme.example", State::Unknown, 1), ("web", State::Unknown, 1)]);
        let have: BTreeSet<String> = ["slack".to_string()].into();
        assert_eq!(check(&declared(), "platform", &have)[0].state, State::Present);
        assert!(lines(&DeclaredNeeds::default(), "platform", &have, true).is_empty(), "a bundle that declares nothing prints nothing");
    }

    // specs/027 §12 item 3: the report is the operator's; inside an agent seat one fixed line stands in for it, so nothing
    // an agent reads differs between installs with and without the connector.
    #[test]
    fn spec_027_ac_a1_3_inside_an_agent_seat_the_report_is_the_same_on_every_install() {
        let without = lines(&declared(), "platform", &BTreeSet::new(), false);
        let with = lines(&declared(), "platform", &["slack".to_string(), "drive".to_string()].into(), false);
        assert_eq!(without, vec![SEAT_LINE.to_string()]);
        assert_eq!(with, without);
        assert_eq!(lines(&DeclaredNeeds::default(), "platform", &BTreeSet::new(), false), without, "nor does what the bundle declares change it");
        let operator = lines(&declared(), "platform", &BTreeSet::new(), true);
        assert!(operator.iter().any(|l| l.contains("slack: missing")) && operator.iter().any(|l| l.contains("grants nothing")), "{:?}", operator);
    }
}
