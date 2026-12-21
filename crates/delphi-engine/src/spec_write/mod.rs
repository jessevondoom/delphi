//! The write side of `propose_spec` (`specs/126` §15 Amendment A2, slice A2-S1): the validator, the rooted create-exclusive
//! writer with staged revisions, the ratified policy snapshot and the provenance-first record (rules 3, 5, 6 and 9).
//!
//! Nothing here is a tool yet: the MCP tool, the capability that binds a call to one invocation and the worker files are
//! A2-S2, and no worker or span reaches [`propose`] before A2-S1, A2-S3 and A2-S4 have merged. The caller supplies the
//! [`Binding`]: the project root from the daemon's project record, never the process's folder, the host's `cwd` or an
//! argument.

pub mod overlap;
pub mod policy;
pub mod record;
pub mod rooted;
pub mod validate;

#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod tests;

pub use policy::PolicySnapshot;
pub use record::{Record, Store, Trust};

use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Instant;

/// The governed globs (rule 7): every write to one goes through this validator and writer.
pub const GOVERNED_GLOBS: [&str; 2] = delphi_core::pathguard::GOVERNED_GLOBS;

/// Whether rule 9's read side is built: a file under a governed glob with no record is untrusted in retrieval, indexing and
/// `delphi specs compile`. A2-S1 builds only the write side ([`Store::trust`] is not wired anywhere), so `propose_spec` must not
/// be registered as a tool while this is `false`; a test fails if any source outside this module names the tool.
pub const PROPOSE_SPEC_READ_SIDE_BUILT: bool = false;

/// What the caller asks to write (rule 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    NewSpec,
    /// A staged amendment of the spec named by `amends`, under `missions/<mission>/specs/amendments/`; never applied here.
    Amendment { amends: String },
    /// A revision of a file the same capability created, staged as a new file under `missions/<mission>/specs/revisions/`.
    Revision,
    ResearchNote,
}

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::NewSpec => "new_spec",
            Kind::Amendment { .. } => "amendment",
            Kind::Revision => "revision",
            Kind::ResearchNote => "research_note",
        }
    }
}

/// What a call is bound to, as the daemon knows it. A2-S2 fills it from the capability; nothing here reads a model's argument
/// for it.
#[derive(Debug, Clone)]
pub struct Binding {
    /// The project's name in the daemon's record, and its root from that record.
    pub project: String,
    pub project_root: PathBuf,
    pub mission: String,
    pub capability: String,
    pub invocation: String,
}

/// What the tool wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The project-relative path of the published file (for a revision, the staged file).
    pub path: String,
    pub sha256: String,
    /// Always `external_untrusted` (rule 9).
    pub tier: &'static str,
    /// A revision's generation and the hash of the bytes it revises.
    pub generation: Option<u32>,
    pub base_sha256: Option<String>,
}

impl Written {
    /// The line the tool's result carries.
    pub fn summary(&self) -> String {
        format!("wrote {} (sha256 {}); it is recorded as external_untrusted: Delphi cannot see what the writer read", self.path, self.sha256)
    }
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn now() -> String {
    delphi_core::time::now_rfc3339()
}

fn governed(path: &str) -> bool {
    GOVERNED_GLOBS.iter().any(|g| delphi_core::pathguard::glob_match(g, path))
}

/// The mission a `missions/<mission>/…` path names.
fn mission_of(path: &str) -> Option<&str> {
    path.strip_prefix("missions/").and_then(|r| r.split('/').next())
}

/// The one way a governed file is published: take the destination's per-path lock (waiting until `deadline`), then write it
/// create-exclusive (rule 5). The lock is part of this call, not a duty of its callers, so no caller can publish without it; each
/// call stages its bytes in a private temporary file ([`rooted::create_exclusive`]).
#[allow(clippy::too_many_arguments)] // the one publication API: the lock, the record and the hook are all its own
pub(crate) fn publish(store: &Store, project: &str, root: &std::path::Path, rel: &str, bytes: &[u8], deadline: Option<Instant>, record: impl FnOnce() -> Result<(), String>, between: rooted::Between) -> Result<(), rooted::WriteError> {
    let _lock = store.lock(project, rel, deadline).map_err(|e| rooted::WriteError::Io(format!("the per-path lock could not be taken: {}", e)))?;
    rooted::create_exclusive(root, rel, bytes, deadline, record, between)
}

/// Validate and write one file (rules 3, 5, 6 and 9). Refusals are plain sentences for the tool's result.
pub fn propose(store: &Store, policy: &PolicySnapshot, b: &Binding, path: &str, content: &str, kind: &Kind, deadline: Option<Instant>) -> Result<Written, String> {
    propose_with(store, policy, b, path, content, kind, deadline, None)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn propose_with(store: &Store, policy: &PolicySnapshot, b: &Binding, path: &str, content: &str, kind: &Kind, deadline: Option<Instant>, between: rooted::Between) -> Result<Written, String> {
    validate::check_path(path)?;
    if let Some(why) = delphi_core::pathguard::never_writable(path) {
        return Err(format!("`{}` is never writable by an agent: {}", path, why));
    }
    if let Some(m) = mission_of(path) {
        if m != b.mission {
            return Err(format!("the path names mission `{}`; this call is bound to mission `{}`", m, b.mission));
        }
    }
    let status = match kind {
        Kind::NewSpec | Kind::Revision => validate::StatusRule::Draft,
        Kind::Amendment { .. } | Kind::ResearchNote => validate::StatusRule::DraftIfPresent,
    };
    validate::check_content(content, status)?;
    let staged = |sub: &str| path.starts_with(&format!("missions/{}/specs/{}/", b.mission, sub));
    match kind {
        Kind::NewSpec if !governed(path) || staged("amendments") || staged("revisions") => {
            return Err("a new spec is written under `specs/` or `missions/<mission>/specs/`, outside `amendments/` and `revisions/`".into());
        }
        Kind::Amendment { amends } => {
            if !staged("amendments") {
                return Err(format!("an amendment is staged under `missions/{}/specs/amendments/`; it is never applied to the spec", b.mission));
            }
            if amends.is_empty() || amends.len() > 128 || !amends.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-' | '_' | '.')) {
                return Err("an amendment names the spec it amends by its number or file name".into());
            }
        }
        Kind::ResearchNote if !path.starts_with(&format!("missions/{}/research/", b.mission)) || governed(path) => {
            return Err(format!("a research note is written under `missions/{}/research/`, outside the spec paths", b.mission));
        }
        _ => {}
    }
    if *kind == Kind::Revision {
        // The revised file's lock keeps its bytes still while they are read; the staged file's own lock is taken by [`publish`].
        let _lock = store.lock(&b.project, path, deadline).map_err(|e| format!("the per-path lock could not be taken: {}", e))?;
        return revise(store, policy, b, path, content, deadline, between);
    }
    if !policy.allows(path) {
        return Err(format!("`{}` is outside the architect's ratified write globs", path));
    }
    let digest = sha256(content.as_bytes());
    let rec = Record {
        project: b.project.clone(),
        path: path.into(),
        sha256: digest.clone(),
        tier: record::TIER.into(),
        capability: b.capability.clone(),
        invocation: b.invocation.clone(),
        kind: kind.name().into(),
        amends: match kind {
            Kind::Amendment { amends } => Some(amends.clone()),
            _ => None,
        },
        revises: None,
        base_sha256: None,
        policy: policy.hash().into(),
        at: now(),
    };
    publish(store, &b.project, &b.project_root, path, content.as_bytes(), deadline, || store.append(&rec).map_err(|e| e.to_string()), between).map_err(|e| e.to_string())?;
    Ok(Written { path: path.into(), sha256: digest, tier: record::TIER, generation: None, base_sha256: None })
}

/// A revision: a new staged file `<name>.rev-<n>.md` under `missions/<mission>/specs/revisions/`, naming the file it revises,
/// its generation and the hash of the bytes it revises. The revised file is never touched (rule 5).
fn revise(store: &Store, policy: &PolicySnapshot, b: &Binding, path: &str, content: &str, deadline: Option<Instant>, between: rooted::Between) -> Result<Written, String> {
    // The bytes on disk must be the ones this capability's latest record names: a create that lost a race recorded bytes that
    // were never published, and gives no right to revise the other writer's file.
    let mine = "a revision is only of a file this capability created, with the bytes it recorded";
    let base = rooted::read(&b.project_root, path, validate::MAX_BYTES).map_err(|_| mine.to_string())?;
    match store.trust(&b.project, path, &base) {
        Trust::Recorded(r) if r.capability == b.capability => {}
        _ => return Err(mine.into()),
    }
    let base_sha = sha256(&base);
    let file = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".md");
    let stem = match file.rsplit_once(".rev-") {
        Some((s, n)) if n.parse::<u32>().is_ok() => s,
        _ => file,
    };
    let dir = format!("missions/{}/specs/revisions", b.mission);
    let prefix = format!("{}.rev-", stem);
    let mut n = std::fs::read_dir(b.project_root.join(&dir))
        .map(|rd| rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter_map(|f| f.strip_prefix(&prefix)?.strip_suffix(".md")?.parse::<u32>().ok()).max().unwrap_or(0))
        .unwrap_or(0);
    for _ in 0..64 {
        n += 1;
        let staged = format!("{}/{}{}.md", dir, prefix, n);
        validate::check_path(&staged)?;
        if !policy.allows(&staged) {
            return Err(format!("`{}` is outside the architect's ratified write globs", staged));
        }
        let bytes = format!("---\nrevises: {}\nrevision: {}\nbase_sha256: {}\n{}", path, n, base_sha, &content[4..]);
        if bytes.len() > validate::MAX_BYTES {
            return Err(format!("the revision with its header is {} bytes, over the limit of {} (512 KiB)", bytes.len(), validate::MAX_BYTES));
        }
        let digest = sha256(bytes.as_bytes());
        let rec = Record {
            project: b.project.clone(),
            path: staged.clone(),
            sha256: digest.clone(),
            tier: record::TIER.into(),
            capability: b.capability.clone(),
            invocation: b.invocation.clone(),
            kind: Kind::Revision.name().into(),
            amends: None,
            revises: Some(path.into()),
            base_sha256: Some(base_sha.clone()),
            policy: policy.hash().into(),
            at: now(),
        };
        match publish(store, &b.project, &b.project_root, &staged, bytes.as_bytes(), deadline, || store.append(&rec).map_err(|e| e.to_string()), between) {
            Ok(()) => return Ok(Written { path: staged, sha256: digest, tier: record::TIER, generation: Some(n), base_sha256: Some(base_sha) }),
            Err(rooted::WriteError::Exists) => continue, // another revision took this generation: take the next
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("no free revision generation was found".into())
}
