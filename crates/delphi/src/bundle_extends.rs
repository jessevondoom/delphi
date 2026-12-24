//! `delphi bundle extends <bundle> --role <role> off|on` (`specs/041` §5.7): turn one bundle's extension of one role off or
//! back on. Turning off only removes and needs no confirmation; turning on adds skills, guidance and a team to a role, so it
//! asks as a trust raise does: a terminal on both ends and the bundle name typed back. The switch lives in the lock entry
//! (`extends_off`), which only the operator's commands write; nothing a bundle ships can set it.

use crate::bundle_add::{fail, matches};
use crate::bundle_cmd::flag;
use delphi_core::bundle_trust::Challenge;
use delphi_core::bundles::{self, Entry};
use std::path::Path;

pub fn run(home: &Path, ws: &Path, args: &[String], positional: &[&String], confirm: &dyn Fn(&Challenge) -> Result<bool, String>) -> i32 {
    let usage = "usage: delphi bundle extends <bundle> --role <role> off|on";
    let (Some(name), Some(state), Some(role)) = (positional.get(1), positional.get(2), flag(args, "--role")) else {
        eprintln!("{}", usage);
        return 2;
    };
    let on = match state.as_str() {
        "on" => true,
        "off" => false,
        _ => {
            eprintln!("{}", usage);
            return 2;
        }
    };
    let lock = match bundles::read(ws) {
        Ok(l) => l,
        Err(e) => return fail(e),
    };
    let found: Vec<&Entry> = lock.bundle.iter().filter(|e| e.is_active() && matches(e, name)).collect();
    let e = match found.as_slice() {
        [] => return fail(format!("no added bundle named `{}`", name)),
        [e] => *e,
        many => return fail(format!("`{}` is ambiguous ({}); use org/name", name, many.iter().map(|e| e.id()).collect::<Vec<_>>().join(", "))),
    };
    if !delphi_bundle::ROLES.contains(&role.as_str()) {
        return fail(format!("`{}` is not a canonical role", role));
    }
    if !on {
        return turn_off(ws, e, &role);
    }
    let cache = bundles::cache_dir(home, &e.org, &e.name, &e.hash);
    let ext = match delphi_bundle::extends::of_cache(&cache, &e.hash) {
        Ok(x) => x,
        Err(why) => return fail(format!("{}: its [extends] cannot be read ({}); nothing changed", e.id(), why)),
    };
    let Some(x) = ext.get(&role) else {
        return fail(format!("{} has no [extends.{}]", e.id(), role));
    };
    if e.extends_on(&role) == on {
        println!("{}'s extension of the {} role is already {}", e.id(), role, state);
        return 0;
    }
    if on {
        let c = Challenge {
            text: format!(
                "Turn on {}'s extension of the {} role (bundle {}, extensions now off for: {}): skills {}; guidance {}; team {}. It adds method, never permission.",
                e.id(),
                role,
                crate::bundle_add::short(&e.hash),
                e.extends_off.join(", "),
                if x.skills.is_empty() { "none".into() } else { x.skills.join(", ") },
                x.guidance.as_deref().unwrap_or("none"),
                if x.team.is_empty() { "none".into() } else { x.team.join(", ") }
            ),
            expect: e.name.clone(),
            what: "the bundle name".into(),
        };
        match confirm(&c) {
            Err(why) => return fail(why),
            Ok(false) => {
                println!("cancelled: nothing changed");
                return 1;
            }
            Ok(true) => {}
        }
    }
    let (id, roles): (String, Vec<String>) = (e.id(), ext.keys().cloned().collect());
    // What the prompt showed: the revision and the switch state. Under the lock both must still hold, or nothing changes.
    let (shown_hash, shown_off) = (e.hash.clone(), e.extends_off.clone());
    let done = bundles::update(ws, |lock| {
        let entry = lock.bundle.iter_mut().find(|x| x.is_active() && x.id() == id).ok_or_else(|| format!("{} was removed meanwhile; nothing changed", id))?;
        if entry.hash != shown_hash || entry.extends_off != shown_off {
            return Err(format!("{} changed since it was shown (its version or its extension switches); nothing changed: run the command again to see it as it is now", id));
        }
        entry.extends_off = switched(&entry.extends_off, &roles, &role, on);
        // Turning an extension on is checked against the role caps over the proposed active set, like an add.
        if on {
            delphi_bundle::extends::check_proposed(home, lock, &id, Some(std::slice::from_ref(&role)))?;
        }
        Ok(())
    });
    match done {
        Ok(()) => {
            println!("{}'s extension of the {} role is {} (from the next task)", id, role, state);
            0
        }
        Err(e) => fail(e),
    }
}

/// Turning an extension off only narrows, so it needs neither the bundle's `[extends]` nor a prompt: the opt-out is recorded
/// against the locked entry and the canonical role even when the manifest cannot be read (a bundle the operator cannot
/// inspect can still be silenced). An opt-out for a role the bundle does not extend today is kept, so a later version that
/// adds one starts off.
fn turn_off(ws: &Path, e: &Entry, role: &str) -> i32 {
    let id = e.id();
    let done = bundles::update(ws, |lock| {
        let entry = lock.bundle.iter_mut().find(|x| x.is_active() && x.id() == id).ok_or_else(|| format!("{} was removed meanwhile; nothing changed", id))?;
        if !entry.extends_on(role) {
            return Ok(false);
        }
        entry.extends_off = switched(&entry.extends_off, &[], role, false);
        Ok(true)
    });
    match done {
        Ok(true) => {
            println!("{}'s extension of the {} role is off (from the next task)", id, role);
            0
        }
        Ok(false) => {
            println!("{}'s extension of the {} role is already off", id, role);
            0
        }
        Err(w) => fail(w),
    }
}

/// The new `extends_off` list: `off` adds the role; `on` removes it, and replaces a `*` (every role off) by the bundle's
/// other extended roles, so turning one back on leaves the rest off.
pub(crate) fn switched(now: &[String], roles: &[String], role: &str, on: bool) -> Vec<String> {
    let mut out: Vec<String> = if now.iter().any(|r| r == "*") { roles.to_vec() } else { now.to_vec() };
    out.retain(|r| r != role);
    if !on {
        out.push(role.to_string());
    }
    if !on && now.iter().any(|r| r == "*") {
        return vec!["*".into()];
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
#[path = "bundle_extends_tests.rs"]
mod tests;
