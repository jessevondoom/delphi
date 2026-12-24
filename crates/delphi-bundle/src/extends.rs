//! `[extends.<role>]` (`specs/041` §5): a bundle adds skills, guidance and a team to a canonical role without copying it.
//!
//! The table names and bounds sections the bundle already has; it is never an input to a permission, tool, scope or approval
//! (I-2). Every conflict fails closed here, at `validate` and so again at `add` (I-7): a skill that does not name the role or
//! asks for more than the role's built-in scope (I-3), guidance that is not the role's own file, a team member whose host
//! role differs, a duplicate bare name, or a list over its cap. Step 9, after the agents check (`specs/041` §8).

use crate::ids::frontmatter_of;
use crate::manifest::Manifest;
use crate::tree::Tree;
use crate::{registry, Host, Report, ROLES};
use std::collections::BTreeSet;

/// Skills one bundle may add to one role (`specs/041` §5.2, OD-3, provisional).
pub const MAX_SKILLS: usize = 8;
/// Skills all bundles together may add to one role (`specs/041` §5.2); checked at add, across the lock.
pub const MAX_SKILLS_PER_ROLE: usize = 24;
/// Team members one bundle may attach to one role (`specs/041` §5.4).
pub const MAX_TEAM: usize = 8;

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
        if ext.skills.len() > MAX_SKILLS {
            r.fail(9, "bundle.toml", format!("{} lists {} skills (at most {} per bundle per role)", at, ext.skills.len(), MAX_SKILLS));
        }
        if ext.team.len() > MAX_TEAM {
            r.fail(9, "bundle.toml", format!("{} lists {} team members (at most {} per bundle per role)", at, ext.team.len(), MAX_TEAM));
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
                Some(host_role) if host_role != role => {
                    r.fail(9, "bundle.toml", format!("{} team: `{}` runs as `{}` ([agents.{}] role), not as the extended role `{}`", at, member, host_role, member, role))
                }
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
