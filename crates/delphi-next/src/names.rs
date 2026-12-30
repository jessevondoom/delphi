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

    /// `⟦•─•⟧ Athena (orchestrator, via delphi)`
    pub fn display(&self, id: &str) -> Option<String> {
        Some(format!("{} {} ({}, via delphi)", self.at(&self.table["badges"], id)?, self.name(id)?, id))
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
        let list: Vec<String> = SERVED_ROLES.iter().filter_map(|id| Some(format!("{} {} ({id})", self.at(&self.table["badges"], id)?, self.name(id)?))).collect();
        format!(
            "Delphi's team: {}. A person may call them by name, with or without `@`. Open every message you write as a role, or pass on from one, with its line in bold, such as `**{}**`, and put the text on the very next line; your own words as yourself carry none (for orchestrator, use it mid-message/end for dispatch, multi-role status, conflicts, or escalations). Describe a worker you start as `<name>: <task>`.",
            list.join(", "),
            self.display("orchestrator").unwrap_or_default()
        )
    }

    /// What follows a printed pack, outside its hash (ROLE-2).
    pub fn section(&self, id: &str) -> String {
        self.display(id).map(|d| format!("\n## Your name\n\nOpen each message you write as this role with this line, and put the text on the very next line:\n\n**{d}**\n")).unwrap_or_default()
    }
}
