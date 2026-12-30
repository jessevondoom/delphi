//! `[extends.<role>]` (`specs/041` §5): a bundle adds skills, guidance and a team to a canonical role without copying it.
//!
//! The table names and bounds sections the bundle already has; it is never an input to a permission, tool, scope or approval
//! (I-2). Every conflict fails closed here, at `validate` and so again at `add` (I-7): a skill that does not name the role or
//! asks for more than the role's built-in scope (I-3), guidance that is not the role's own file, a team member whose host
//! role differs, or a duplicate bare name. No count or size is limited here (LAYER-6). Step 9, after the agents check (`specs/041` §8).

use crate::ids::frontmatter_of;
use crate::manifest::{Extension, Manifest};
use crate::tree::Tree;
use crate::{registry, Host, Report, ROLES};
use delphi_core::bundles::{self, Entry, Lock};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The `[extends]` tables of a bundle, by role.
pub type Extends = BTreeMap<String, Extension>;

/// The `[extends]` tables of a `bundle.toml`, strictly: a manifest that does not parse, an `[extends]` that is not a table of
/// tables, or a key of the wrong type is an error, never "no extensions". Only a valid manifest without the table is empty.
pub fn parse(text: &str) -> Result<Extends, String> {
    let root: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("bundle.toml does not parse: {}", e.message()))?;
    let mut out = Extends::new();
    let Some(x) = root.get("extends") else {
        return Ok(out);
    };
    let x = x.as_table().ok_or("[extends] is not a table")?;
    for (role, v) in x {
        let t = v.as_table().ok_or_else(|| format!("[extends.{}] is not a table", role))?;
        let list = |k: &str| -> Result<Vec<String>, String> {
            match t.get(k) {
                None => Ok(Vec::new()),
                Some(v) => v.as_array().and_then(|a| a.iter().map(|x| x.as_str().map(String::from)).collect::<Option<Vec<_>>>()).ok_or_else(|| format!("[extends.{}] {} is not a list of strings", role, k)),
            }
        };
        let s = |k: &str| -> Result<Option<String>, String> {
            match t.get(k) {
                None => Ok(None),
                Some(v) => v.as_str().map(|x| Some(x.to_string())).ok_or_else(|| format!("[extends.{}] {} is not a string", role, k)),
            }
        };
        out.insert(role.clone(), Extension { skills: list("skills")?, guidance: s("guidance")?, team: list("team")?, domain: s("domain")? });
    }
    Ok(out)
}

/// The `[extends]` tables of a cached bundle, from its verified `bundle.toml`. A missing or changed manifest is an error.
pub fn of_cache(cache: &Path, hash: &str) -> Result<Extends, String> {
    parse(&crate::load::read_verified(cache, hash, "bundle.toml")?)
}

/// The body bytes of a cached bundle's guidance for `role`: 0 when it has no such file, an error when the file is there but
/// does not verify.
pub fn guidance_of_cache(cache: &Path, hash: &str, role: &str) -> Result<usize, String> {
    let rel = guidance_path(role);
    if !cache.join(&rel).is_file() {
        return Ok(0);
    }
    Ok(crate::load::body(&crate::load::read_verified(cache, hash, &rel)?).trim().len())
}

/// Whether an extension of `role` applies under a lock entry's `extends_off` (`*` is every role).
pub fn on(off: &[String], role: &str) -> bool {
    !off.iter().any(|r| r == "*" || r == role)
}

/// One active bundle as the role caps count it (`specs/041` §5.2, §5.3).
#[derive(Debug, Clone)]
pub struct Contribution {
    /// `org/name`.
    pub bundle: String,
    pub off: Vec<String>,
    pub extends: Extends,
    /// Guidance body bytes by role.
    pub guidance: BTreeMap<String, usize>,
}

impl Contribution {
    /// Extension skills this bundle makes active for `role`: none when its extension of the role is off.
    pub fn skills(&self, role: &str) -> usize {
        if !on(&self.off, role) {
            return 0;
        }
        self.extends.get(role).map(|x| x.skills.len()).unwrap_or(0)
    }

    /// Guidance bytes this bundle makes active for `role`: none when an extension that names the guidance is off.
    pub fn guidance(&self, role: &str) -> usize {
        if !on(&self.off, role) && self.extends.get(role).is_some_and(|x| x.guidance.is_some()) {
            return 0;
        }
        self.guidance.get(role).copied().unwrap_or(0)
    }
}

/// What one added bundle contributes, read from its verified cache entry. Any read or verify error is an error.
pub fn contribution(home: &Path, e: &Entry) -> Result<Contribution, String> {
    let cache = bundles::cache_dir(home, &e.org, &e.name, &e.hash);
    let extends = of_cache(&cache, &e.hash).map_err(|w| format!("{}: its [extends] cannot be read ({})", e.id(), w))?;
    let mut guidance = BTreeMap::new();
    for role in ROLES {
        let n = guidance_of_cache(&cache, &e.hash, role).map_err(|w| format!("{}: its {} guidance cannot be read ({})", e.id(), role, w))?;
        if n > 0 {
            guidance.insert(role.to_string(), n);
        }
    }
    Ok(Contribution { bundle: e.id(), off: e.extends_off.clone(), extends, guidance })
}

/// What one added bundle contributes to the skill caps only: its verified `[extends]` metadata, with no guidance read. The
/// loader's skill path counts with this, so a corrupt guidance file costs that guidance alone, never the bundle's skills.
/// Unreadable `[extends]` metadata is still an error.
pub fn skill_contribution(home: &Path, e: &Entry) -> Result<Contribution, String> {
    let cache = bundles::cache_dir(home, &e.org, &e.name, &e.hash);
    let extends = of_cache(&cache, &e.hash).map_err(|w| format!("{}: its [extends] cannot be read ({})", e.id(), w))?;
    Ok(Contribution { bundle: e.id(), off: e.extends_off.clone(), extends, guidance: BTreeMap::new() })
}

/// The active set of a (proposed) lock: every active entry's contribution. A bundle whose contribution cannot be read makes
/// the set unknown, which is an error.
pub fn active_set(home: &Path, lock: &Lock) -> Result<Vec<Contribution>, String> {
    lock.bundle.iter().filter(|e| e.is_active()).map(|e| contribution(home, e)).collect()
}

/// The role-guidance file an `[extends.<role>] guidance` must name: the existing one (`specs/023` §6.3).
pub fn guidance_path(role: &str) -> String {
    format!("behavior/roles/{}.md", role)
}

pub fn check(tree: &Tree, m: Option<&Manifest>, host: &dyn Host, r: &mut Report) {
    let Some(m) = m else { return };
    for (role, ext) in &m.extends {
        let at = format!("[extends.{}]", role);
        if !ROLES.contains(&role.as_str()) {
            r.fail(9, "bundle.toml", format!("{}: `{}` is not a canonical role id (a theme name is refused outside themes/; a team member has no team)", at, role));
            continue;
        }
        if ext.skills.is_empty() && ext.guidance.is_none() && ext.team.is_empty() {
            r.warn(9, "bundle.toml", format!("{} names no skills, guidance or team: it extends nothing", at));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for name in ext.skills.iter().chain(&ext.team) {
            if !seen.insert(name.as_str()) {
                r.fail(9, "bundle.toml", format!("{}: `{}` is named twice (a bare name is listed once per role)", at, name));
            }
        }
        let scope = host.role_scope(role);
        for skill in &ext.skills {
            skill_fits(tree, role, skill, scope.as_ref(), &at, r);
        }
        if let Some(g) = &ext.guidance {
            let want = guidance_path(role);
            if g != &want {
                r.fail(9, "bundle.toml", format!("{} guidance is `{}`: it must be the role's own guidance file, `{}`", at, g, want));
            } else if tree.text(g).is_none() {
                r.fail(9, "bundle.toml", format!("{} guidance names `{}`, which the bundle does not have", at, g));
            }
        }
        for member in &ext.team {
            match m.agents.get(member) {
                None => r.fail(9, "bundle.toml", format!("{} team: `{}` is not an [agents.{}] of this bundle", at, member, member)),
                Some(host_role) if host_role != role => r.fail(9, "bundle.toml", format!("{} team: `{}` runs as `{}` ([agents.{}] role), not as the extended role `{}`", at, member, host_role, member, role)),
                Some(_) => {}
            }
        }
        if let Some(d) = &ext.domain {
            if d != registry::GENERAL && !m.domains.contains_key(d) {
                r.fail(9, "bundle.toml", format!("{} domain `{}` is not in [domains]", at, d));
            }
        }
    }
}

/// A listed skill must exist, name the extended role in `authorized_agents`, and ask for nothing the role's built-in scope
/// lacks (I-3). A role whose built-in scope this host does not know cannot be fitted, so the skill is refused.
fn skill_fits(tree: &Tree, role: &str, skill: &str, scope: Option<&crate::RoleScope>, at: &str, r: &mut Report) {
    let path = format!("skills/{}/SKILL.md", skill);
    let Some(fm) = tree.text(&path).and_then(|t| frontmatter_of(&t)) else {
        return r.fail(9, "bundle.toml", format!("{} skills: `{}` has no {} with frontmatter", at, skill, path));
    };
    let list = |k: &str| -> Vec<String> { crate::skills::delphi_field(&fm, k).and_then(|v| v.as_sequence().map(|s| s.iter().filter_map(|x| x.as_str().map(String::from)).collect())).unwrap_or_default() };
    if !list("authorized_agents").iter().any(|x| x == role) {
        r.fail(9, &path, format!("{} lists it, but its authorized_agents do not name `{}` (a skill for another role does not extend this one)", at, role));
    }
    let Some(scope) = scope else {
        return r.fail(9, &path, format!("{} lists it, but the built-in scope of `{}` is unknown to this host, so its required_permissions cannot be fitted", at, role));
    };
    for p in list("required_permissions") {
        if !crate::skills::fits(scope, &p) {
            r.fail(9, &path, format!("{} lists it, but it requires `{}`, which the built-in {} role's scope does not allow (a skill adds no capability)", at, p, role));
        }
    }
}
