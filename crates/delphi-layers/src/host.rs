//! The engine-bound checks the copied bundle crate asks for (`delphi_bundle::Host`), answered from files: no daemon and no engine.
//!
//! A role's built-in scope is read from the core release (`roles/<id>/AGENT.md`, `default_access_scope`), so a bundle skill is fitted
//! against what core ships and a skill adds no capability (LAYER-7). With no core directory the scope is unknown, and the copied crate
//! then refuses any `[extends]` skill it cannot fit.

use delphi_bundle::{Host, RoleScope};
use std::path::PathBuf;

#[derive(Debug, Clone, Default)]
pub struct LayerHost {
    pub core_dir: Option<PathBuf>,
}

impl Host for LayerHost {
    /// A page needs a title and nothing else (LAYER-5): the bundle's signature says whose it is, and its version says when.
    fn provenance(&self, text: &str) -> Vec<String> {
        if delphi_bundle::carry::title(text).is_some() { Vec::new() } else { vec!["it has no title: make its first line a `#`, a space and the title".into()] }
    }

    fn skill_errors(&self, fm: &serde_yaml::Mapping, dir: &str) -> Vec<String> {
        let mut out = Vec::new();
        if crate::scan::text(fm, "name").as_deref() != Some(dir) {
            out.push(format!("name must equal its directory `{}`", dir));
        }
        if crate::scan::text(fm, "description").is_none() {
            out.push("description is missing".into());
        }
        out
    }

    fn role_scope(&self, role: &str) -> Option<RoleScope> {
        if !crate::scan::safe_name(role) {
            return None;
        }
        let text = std::fs::read_to_string(self.core_dir.as_ref()?.join("roles").join(role).join("AGENT.md")).ok()?;
        let (fm, _) = crate::scan::split(&text).ok()?;
        let scope = fm?.get(serde_yaml::Value::String("default_access_scope".into()))?.as_mapping()?.clone();
        let list = |k: &str| crate::scan::list(&scope, k);
        Some(RoleScope { read: list("read"), write: list("write"), execute: list("execute"), tools: list("tools") })
    }
}
