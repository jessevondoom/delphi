//! The ratified policy snapshot of `propose_spec` (`specs/126` §15 rule 3).
//!
//! The write globs are the `architect`'s in the ratified manifest the daemon serves to `get_agent`
//! (`local/ratified/agents/architect/AGENT.md`, checked against `local/ratified.lock`). They are read once, when the daemon or
//! MCP server starts, and kept with their hash; a change to the manifest in a working checkout changes nothing until it is
//! ratified and the snapshot is taken again.

use crate::workspace::{LoadError, WorkspacePaths};

/// The only role whose policy the tool is taken from.
pub const ROLE: &str = "architect";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicySnapshot {
    write_globs: Vec<String>,
    /// blake3 of the ratified manifest's bytes the globs were read from.
    hash: String,
}

impl PolicySnapshot {
    /// Take the snapshot from the ratified manifest. A missing or tampered ratified copy is an error: the tool then writes nothing.
    pub fn take(ws: &WorkspacePaths) -> Result<PolicySnapshot, LoadError> {
        let logical = format!("agents/{}/AGENT.md", ROLE);
        let text = ws.ratified_workspace(&logical)?;
        let m = crate::workspace::AgentManifest::parse(&text)?;
        if m.id != ROLE {
            return Err(LoadError::Invalid(format!("the ratified manifest for `{}` declares id `{}`", ROLE, m.id)));
        }
        Ok(PolicySnapshot { write_globs: m.write, hash: blake3::hash(text.as_bytes()).to_hex().to_string() })
    }

    #[cfg(test)]
    pub(crate) fn for_test(write_globs: Vec<String>, hash: &str) -> PolicySnapshot {
        PolicySnapshot { write_globs, hash: hash.into() }
    }

    pub fn write_globs(&self) -> &[String] {
        &self.write_globs
    }

    pub fn hash(&self) -> &str {
        &self.hash
    }

    /// Whether `path` is one the snapshot lets the tool write. A `@worktree` or other zone glob never matches a project path.
    pub fn allows(&self, path: &str) -> bool {
        self.write_globs.iter().filter(|g| !g.starts_with('@')).any(|g| delphi_core::pathguard::glob_match(g, path))
    }
}
