//! Display names and badges of the roles (ROLE-9, ROLE-10): `roles/NAMES.toml`, compiled in so a session's start and `role` agree.
//! A name is a label. It finds a role and heads its messages; it changes no pack and grants nothing.

use crate::roles::SERVED_ROLES;

pub const NAMES: &str = include_str!("../../../roles/NAMES.toml");
pub const DEFAULT_THEME: &str = "greek";

#[derive(Debug, Clone)]
pub struct Names {
    table: toml::Table,
    theme: String,
}

/// `Princess Celestia`, `@princess-celestia` and `princess_celestia` are one name.
fn key(s: &str) -> String {
    s.trim().trim_start_matches('@').to_lowercase().replace([' ', '_'], "-")
}

impl Names {
    /// The names under `theme`; a theme that does not exist gives the default one, so a typing slip never hides the team.
    pub fn new(theme: Option<&str>) -> Names {
        let table: toml::Table = NAMES.parse().expect("roles/NAMES.toml is checked by a test");
        let has = |t: &str| table["themes"].as_table().is_some_and(|x| x.contains_key(t));
        let theme = theme.filter(|t| has(t)).unwrap_or(DEFAULT_THEME).to_string();
        Names { table, theme }
    }

    fn at<'a>(&'a self, of: &'a toml::Value, id: &str) -> Option<&'a str> {
        of.get(id).and_then(|v| v.as_str())
    }

    pub fn name(&self, id: &str) -> Option<&str> {
        self.at(&self.table["themes"][self.theme.as_str()], id)
    }

    /// The literal badge from `[badges]` in `roles/NAMES.toml`.
    pub fn badge(&self, id: &str) -> Option<&str> {
        self.at(&self.table["badges"], id)
    }

    /// Every valid badge from `[badges]` in `roles/NAMES.toml`.
    pub fn valid_badges(&self) -> Vec<&str> {
        self.table["badges"]
            .as_table()
            .map(|t| t.values().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default()
    }

    /// `⟦•─•⟧ Athena (orchestrator, via delphi)`
    pub fn display(&self, id: &str) -> Option<String> {
        Some(format!("{} {} ({}, via delphi)", self.badge(id)?, self.name(id)?, id))
    }

    /// The role a person meant by an id, a display name of any theme (the chosen theme first), a short form, or `@delphi`.
    pub fn role(&self, said: &str) -> Option<String> {
        let said = key(said);
        if SERVED_ROLES.contains(&said.as_str()) {
            return Some(said);
        }
        if said == "delphi" {
            return Some("orchestrator".into());
        }
        let themes = self.table["themes"].as_table()?;
        let order = std::iter::once(&themes[self.theme.as_str()]).chain(themes.values());
        for theme in order {
            if let Some(id) = SERVED_ROLES.iter().find(|id| self.at(theme, id).is_some_and(|n| key(n) == said)) {
                return Some(id.to_string());
            }
        }
        let short = self.table["aliases"].as_table()?;
        short.iter().find(|(_, v)| v.as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(&said)))).map(|(id, _)| id.clone())
    }

    /// The lines a root session gets at its start (HOST-15): who the team is, and how a role's message is headed.
    pub fn team(&self) -> String {
        let list: Vec<String> = SERVED_ROLES.iter().filter_map(|id| Some(format!("{} {} ({id})", self.badge(id)?, self.name(id)?))).collect();
        let relay = match (self.badge("messenger"), self.name("messenger")) {
            (Some(b), Some(n)) => format!(" Relay: {b} {n}."),
            _ => String::new(),
        };
        format!(
            "Team: {}. Use with/without `@`. Badge headers open role text in bold, e.g. `**{}**`, never as footers or repeated on consecutive turns; own words carry none. Copy badges verbatim.{relay} Workers: `<name>: <task>`.",
            list.join(", "),
            self.display("orchestrator").unwrap_or_default()
        )
    }

    /// What follows a printed pack, outside its hash (ROLE-2).
    pub fn section(&self, id: &str) -> String {
        self.display(id).map(|d| format!("\n## Your name\n\nAlways open each update or reply you write as this role with this header line (never as a footer or signature), and put your text on the very next line:\n\n**{d}**\n")).unwrap_or_default()
    }
}

/// Find any `⟦...⟧` token outside fenced code blocks that is not one of the badges in `roles/NAMES.toml`.
/// Returns `(1-based line number, token)`.
pub fn invalid_badges(text: &str) -> Vec<(usize, String)> {
    let names = Names::new(None);
    let valid = names.valid_badges();
    let code_blocks = crate::markers::code_blocks(text);
    let in_code = |idx: usize| code_blocks.iter().any(|b| (b.first..=b.last).contains(&idx));
    let mut bad = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        if in_code(idx) {
            continue;
        }
        let mut rest = line;
        while let Some(open) = rest.find('⟦') {
            let from_open = &rest[open..];
            let Some(close) = from_open.find('⟧') else {
                break;
            };
            let end = close + '⟧'.len_utf8();
            let token = &from_open[..end];
            if !valid.contains(&token) {
                bad.push((idx + 1, token.to_string()));
            }
            rest = &from_open[end..];
        }
    }
    bad
}

/// Shared message for an invalid badge finding.
pub fn invalid_badge_message(badge: &str) -> String {
    format!("unknown role badge `{badge}`; check `roles/NAMES.toml` or `delphi role list`")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_badges_accepts_known_and_flags_invented() {
        let text = "**⟦•─•⟧ Athena (orchestrator, via delphi)**\n\n```md\n⟦◊⟧ inside code is ignored\n```\n\nBad: ⟦◊⟧\n";
        let bad = invalid_badges(text);
        assert_eq!(bad, vec![(7, "⟦◊⟧".to_string())]);
    }

    #[test]
    fn team_line_includes_messenger_relay_badge() {
        let team = Names::new(None).team();
        assert!(team.contains("⟦•w•⟧ Hermes"), "{team}");
        assert!(team.contains("⟦•─•⟧ Athena (orchestrator)"), "{team}");
        assert!(team.contains("Copy badges verbatim."), "{team}");
    }
}
