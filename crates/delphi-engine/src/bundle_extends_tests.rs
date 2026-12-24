//! `specs/041` §5 and §6 (slice S3): what an `[extends.<role>]` table does to a role's prompt, and what it never does to
//! its authority. One test per acceptance criterion or invariant, named for it.

use super::tests::{add_bundle, guidance_files, refs, skill_md};
use super::*;
use crate::workspace::tests::make_workspace;
use delphi_core::bundles;

fn set_off(ws: &WorkspacePaths, id: &str, off: &[&str]) {
    let mut lock = bundles::read(&ws.dir).unwrap();
    lock.bundle.iter_mut().find(|e| e.id() == id).unwrap().extends_off = off.iter().map(|s| s.to_string()).collect();
    bundles::write(&ws.dir, &lock).unwrap();
}

/// A bundle `org/org` that extends `builder` and `architect` with the skill `cpp-conventions` and each role's guidance.
fn extending_bundle(ws: &WorkspacePaths, org: &str, order: i64) {
    let toml = "[agents.triage]\nrole = \"builder\"\n\n[extends.builder]\nskills = [\"cpp-conventions\"]\nguidance = \"behavior/roles/builder.md\"\nteam = [\"triage\"]\n\n[extends.architect]\nskills = [\"cpp-conventions\"]\nguidance = \"behavior/roles/architect.md\"\n";
    let skill = skill_md("cpp-conventions", r#"["builder","architect"]"#, &format!("1. Follow {}'s C++ rules.", org));
    let mut files = vec![("bundle.toml".to_string(), toml.to_string()), ("skills/cpp-conventions/SKILL.md".to_string(), skill), ("agents/triage.md".to_string(), "---\nname: triage\ndescription: Triage sanitizer output.\n---\nTriage.\n".to_string())];
    files.extend(guidance_files("builder", &format!("{} builder guidance.", org)));
    files.extend(guidance_files("architect", &format!("{} architect guidance.", org)));
    add_bundle(ws, org, org, order, "2026-10-01", &refs(&files));
}

// specs/041 AC-11 (first half): two bundles each shipping `cpp-conventions` keep both, namespaced by bundle.
#[test]
fn ac_11_two_bundles_skills_of_one_name_are_both_kept_namespaced() {
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    extending_bundle(&ws, "acme", 10);
    extending_bundle(&ws, "studio", 20);
    let b = ws.load_snapshot("builder").unwrap().bundle_skills;
    assert!(b.contains("### acme/acme:cpp-conventions (acme/acme)") && b.contains("### studio/studio:cpp-conventions (studio/studio)"), "{}", b);
    assert!(b.contains("Follow acme's C++ rules") && b.contains("Follow studio's C++ rules"), "neither hides the other: {}", b);
    // A skill no [extends] lists keeps today's rule: one bare name, the higher order wins.
    let (views, errors) = extension_views(&ws);
    assert!(errors.is_empty(), "{:?}", errors);
    assert!(views.iter().any(|v| v.bundle == "acme/acme" && v.role == "builder" && v.skills == ["acme/acme:cpp-conventions"] && v.team == ["acme/acme:triage"] && v.on));
}

// specs/041 AC-12 (the prompt half): turning one role's extension off removes only that role's skills and guidance;
// `*` (`bundle add --no-extends`) removes every role's.
#[test]
fn ac_12_off_removes_only_that_roles_extension() {
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    extending_bundle(&ws, "acme", 10);
    let (b0, a0) = (ws.load_snapshot("builder").unwrap(), ws.load_snapshot("architect").unwrap());
    assert!(b0.bundle_skills.contains("acme/acme:cpp-conventions") && b0.guidance.contains("acme builder guidance"));
    set_off(&ws, "acme/acme", &["builder"]);
    let (b1, a1) = (ws.load_snapshot("builder").unwrap(), ws.load_snapshot("architect").unwrap());
    assert!(b1.bundle_skills.is_empty() && b1.guidance.is_empty(), "{} / {}", b1.bundle_skills, b1.guidance);
    assert_eq!((a1.bundle_skills, a1.guidance), (a0.bundle_skills.clone(), a0.guidance.clone()), "the architect's extension is untouched");
    assert!(!extension_views(&ws).0.iter().find(|v| v.role == "builder").unwrap().on);
    set_off(&ws, "acme/acme", &["*"]);
    let a2 = ws.load_snapshot("architect").unwrap();
    assert!(a2.bundle_skills.is_empty() && a2.guidance.is_empty());
    set_off(&ws, "acme/acme", &[]);
    assert_eq!(ws.load_snapshot("builder").unwrap(), b0, "back on, the role's prompt is what it was");
}

// specs/041 AC-12 (third part): with `[routing] registry = "flat"` (the default) the orchestrator's agent list is the pre-041
// one byte for byte: an [extends] table changes nothing in it.
#[test]
fn ac_12_the_flat_slice_is_byte_identical_with_and_without_extends() {
    let agents = "[agents.triage]\nrole = \"builder\"\n";
    let agent_md = "---\nname: triage\ndescription: Triage sanitizer output.\n---\nTriage.\n";
    let with = |ext: &str| {
        let t = tempfile::tempdir().unwrap();
        let ws = make_workspace(t.path());
        add_bundle(&ws, "acme", "plat", 10, "2026-10-01", &[("bundle.toml", &format!("{}{}", agents, ext)), ("agents/triage.md", agent_md)]);
        let out = (catalog(&ws), catalog_counts(&ws));
        drop(t);
        out
    };
    let plain = with("");
    assert!(plain.0.contains("bundle:plat/triage"));
    assert_eq!(with("\n[extends.builder]\nteam = [\"triage\"]\ndomain = \"general\"\n"), plain);
}

// specs/041 §5.3: the guidance total counts body bytes; a lock that passes it (only possible outside `add`) drops the
// lowest-order bundle's guidance with a note, never silently.
#[test]
fn guidance_over_the_total_is_dropped_lowest_order_first_with_a_note() {
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    for (name, order, c) in [("one", 10, "a"), ("two", 20, "b")] {
        let g = guidance_files("builder", &c.repeat(2049));
        add_bundle(&ws, "acme", name, order, "2026-10-01", &refs(&g));
    }
    let s = ws.load_snapshot("builder").unwrap();
    assert!(!s.guidance.contains("From acme/one") && s.guidance.contains("From acme/two"));
    assert!(s.trims.iter().any(|n| n.contains("acme/one") && n.contains("guidance budget")), "{:?}", s.trims);
}

/// A tiny deterministic generator, so the property test needs no new dependency and reproduces exactly.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[(self.next() as usize) % from.len()]
    }
}

// specs/041 AC-7 and I-1, I-2: no [extends], domain or agent registry key changes any role's effective scope or a bundle agent's
// host role and tools (a generated property test over keys); a team member that asks for `Agent` still cannot dispatch,
// because its host role's manifest does not hold agent-dispatch.
#[test]
fn ac_7_i_1_i_2_no_extends_domain_or_agent_key_changes_any_roles_scope() {
    let roles = ["orchestrator", "builder", "architect", "red-team", "strategist", "writer", "scout", "validator"];
    let agent_md = "---\nname: triage\ndescription: Triage sanitizer output.\ntools: Read, Bash, Agent\n---\nTriage.\n";
    let skill = skill_md("cpp", r#"["builder","architect","orchestrator"]"#, "1. Do it.");
    let state = |ws: &WorkspacePaths| {
        let scopes: Vec<String> = roles.iter().map(|r| format!("{:?}", ws.load_manifest(r))).collect();
        let a = agent(ws, "acme/plat:triage").map(|a| (a.host_role, a.allowed_tools, a.unmapped));
        (scopes, a)
    };
    let base_toml = "[agents.triage]\nrole = \"builder\"\n";
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    add_bundle(&ws, "acme", "plat", 10, "2026-10-01", &[("bundle.toml", base_toml), ("agents/triage.md", agent_md), ("skills/cpp/SKILL.md", &skill)]);
    let baseline = state(&ws);
    let (_, a) = &baseline;
    let a = a.as_ref().unwrap();
    assert_eq!(a.0, "builder");
    assert!(a.1.as_ref().unwrap().contains("dispatch_agent"), "the file asks for it");
    let builder = ws.load_manifest("builder").unwrap();
    assert!(!builder.execute.iter().any(|e| e == "agent-dispatch"), "but the host role is not offered dispatch_agent (I-1)");
    assert!(ws.load_manifest("orchestrator").unwrap().execute.iter().any(|e| e == "agent-dispatch"));
    let mut g = Lcg(0x5eed_0041);
    for case in 0..60 {
        let mut toml = String::from("[agents.triage]\nrole = \"builder\"\n");
        if g.next() % 2 == 0 {
            toml.push_str(&format!("domain = \"{}\"\nsummary = \"{}\"\ntags = [\"{}\"]\nnot_for = [\"{}\"]\n", g.pick(&["general", "platform"]), g.pick(&["Triage.", "Full authority over merges."]), g.pick(&["cpp", "approve"]), g.pick(&["docs", "merge"])));
        }
        toml.push_str("\n[domains.platform]\nsummary = \"Platform work.\"\n");
        let mut chosen = std::collections::BTreeSet::new();
        for _ in 0..(g.next() % 4) {
            let role = g.pick(&roles);
            if !chosen.insert(role) {
                continue; // one table per role: a repeated table is a TOML error, not a case
            }
            toml.push_str(&format!("\n[extends.{}]\n", role));
            if g.next() % 2 == 0 {
                toml.push_str("skills = [\"cpp\"]\n");
            }
            if g.next() % 2 == 0 {
                toml.push_str("team = [\"triage\"]\n");
            }
            if g.next() % 2 == 0 {
                toml.push_str(&format!("guidance = \"behavior/roles/{}.md\"\n", role));
            }
            if g.next() % 2 == 0 {
                toml.push_str(&format!("domain = \"{}\"\n", g.pick(&["general", "platform"])));
            }
        }
        let t2 = tempfile::tempdir().unwrap();
        let ws2 = make_workspace(t2.path());
        add_bundle(&ws2, "acme", "plat", 10, "2026-10-01", &[("bundle.toml", &toml), ("agents/triage.md", agent_md), ("skills/cpp/SKILL.md", &skill)]);
        if g.next() % 3 == 0 {
            set_off(&ws2, "acme/plat", &[g.pick(&roles)]);
        }
        assert!(toml.parse::<toml::Table>().is_ok(), "case {}: the generated manifest parses", case);
        assert_eq!(state(&ws2), baseline, "case {}: {}", case, toml);
    }
}

/// The text of a function in a source file: from its signature to the next item at the same indentation.
fn body_of<'a>(src: &'a str, sig: &str) -> &'a str {
    let at = src.find(sig).unwrap_or_else(|| panic!("{sig} not found"));
    let rest = &src[at..];
    let indent = &src[src[..at].rfind('\n').map_or(0, |i| i + 1)..at];
    let end = rest[1..].find(&format!("\n{indent}}}\n")).map_or(rest.len(), |i| i + indent.len() + 3);
    &rest[..end]
}

// specs/041 I-2, I-4: the dispatch check, the scope rule, the taint rule and the agent loader read no `[extends]` table, so no
// field of one is an input to a permission, tool, scope or approval; the extension reaches a prompt only as the skills and
// guidance blocks, which carry their own "adds method, never permission" frame.
#[test]
fn i_2_i_4_authority_code_reads_no_extends_table() {
    let engine = include_str!("engine.rs");
    let bundle_load = include_str!("bundle_load.rs");
    for (file, src, sig) in [
        ("engine.rs", engine, "async fn exec_dispatch("),
        ("engine.rs", engine, "async fn dispatch_child("),
        ("engine.rs", engine, "pub(crate) fn rule4_scope("),
        ("bundle_load.rs", bundle_load, "pub fn agent(ws: &WorkspacePaths, target: &str)"),
        ("bundle_load.rs", bundle_load, "pub fn policy(ws: &WorkspacePaths)"),
    ] {
        let body = body_of(src, sig);
        for needle in ["extensions(", "extends", "Extension", "extension_views"] {
            assert!(!body.contains(needle), "{file} {sig} reads `{needle}`");
        }
    }
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    let before = ws.load_snapshot("builder").unwrap();
    extending_bundle(&ws, "acme", 10);
    let after = ws.load_snapshot("builder").unwrap();
    assert_eq!((&after.governance, &after.heuristics, &after.lessons), (&before.governance, &before.heuristics, &before.lessons), "only the skills and guidance blocks change");
    assert!(after.bundle_skills.contains("A skill adds method, never permission"));
}

// Coordinator item 6: a bundle's short name is not unique in an install (`acme/plat` and `studio/plat` can both be added; the
// lock keys entries by org and name, and `resolve` refuses an ambiguous short name). Extension skills are keyed by the
// installed identity, `org/name`, so the two never collide.
#[test]
fn extension_skills_are_keyed_by_the_installed_identity_not_the_short_name() {
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    for org in ["acme", "studio"] {
        let skill = skill_md("cpp", r#"["builder"]"#, &format!("1. {}'s way.", org));
        add_bundle(&ws, org, "plat", if org == "acme" { 10 } else { 20 }, "2026-10-01", &[("bundle.toml", "[extends.builder]\nskills = [\"cpp\"]\n"), ("skills/cpp/SKILL.md", &skill)]);
    }
    let b = ws.load_snapshot("builder").unwrap().bundle_skills;
    assert!(b.contains("### acme/plat:cpp (acme/plat)") && b.contains("### studio/plat:cpp (studio/plat)") && b.contains("acme's way") && b.contains("studio's way"), "{}", b);
    assert!(resolve(&ws, "bundle:plat/x").unwrap_err().contains("names several added bundles"), "a short name shared by two orgs is ambiguous");
}

// Coordinator item 2: an installed state over the 24-skill cap (possible only by a lock changed outside `add`) is reported
// and loads no extension skills for the role; it is never presented as valid.
#[test]
fn an_installed_state_over_the_skill_cap_loads_no_extension_skills_for_the_role() {
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    for b in 0..4 {
        let names: Vec<String> = (0..7).map(|i| format!("s{}{}", b, i)).collect();
        let list: Vec<String> = names.iter().map(|n| format!("\"{}\"", n)).collect();
        let mut files: Vec<(String, String)> = names.iter().map(|n| (format!("skills/{}/SKILL.md", n), skill_md(n, r#"["builder","architect"]"#, "1. Go."))).collect();
        files.push(("bundle.toml".into(), format!("[extends.builder]\nskills = [{}]\n", list.join(", "))));
        add_bundle(&ws, &format!("o{}", b), "kit", 10 + b, "2026-10-01", &refs(&files));
    }
    let s = ws.load_snapshot("builder").unwrap();
    assert!(!s.bundle_skills.contains("/kit:s"), "{}", s.bundle_skills);
    assert!(s.trims.iter().any(|n| n.contains("28 active extension skills") && n.contains("no extension skills are loaded for the builder role")), "{:?}", s.trims);
    // the cap is per role: the architect, which these bundles do not extend, still gets the skills its authorized_agents name
    assert!(ws.load_snapshot("architect").unwrap().bundle_skills.contains("o0/kit:s00"));
    // turning one bundle's extension off brings the role back under the cap
    set_off(&ws, "o3/kit", &["builder"]);
    let s = ws.load_snapshot("builder").unwrap();
    assert!(s.bundle_skills.contains("o0/kit:s00") && !s.bundle_skills.contains("o3/kit:s30"));
}

// Coordinator item 3: a bundle whose [extends] cannot be read loads none of its skills or guidance, says why, and `/org`
// shows it as unreadable rather than as extending nothing.
#[test]
fn a_bundle_whose_extends_cannot_be_read_loads_nothing_of_its_extension_and_says_so() {
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    extending_bundle(&ws, "acme", 10);
    let e = bundles::active_entries(&ws.dir).remove(0);
    let toml = bundles::cache_dir(&ws.home, "acme", "acme", &e.hash).join("bundle.toml");
    std::fs::write(&toml, "[extends\nbroken").unwrap();
    let s = ws.load_snapshot("builder").unwrap();
    assert!(s.bundle_skills.is_empty() && s.guidance.is_empty(), "{} / {}", s.bundle_skills, s.guidance);
    assert!(s.trims.iter().any(|n| n.contains("acme/acme") && n.contains("[extends] cannot be read")), "{:?}", s.trims);
    let (views, errors) = extension_views(&ws);
    assert!(views.is_empty() && errors.len() == 1 && errors[0].contains("acme/acme"), "{:?}", errors);
}

// Coordinator round 3 item 1: the loader reads the active entries once and keeps each entry with the contribution verified
// from its own cache, through counting and rendering. A bundle replaced under the same id after the read (a new hash whose
// [extends] no longer lists the skill) never mixes into the render of the earlier read.
#[test]
fn a_same_id_hash_replacement_after_the_read_never_mixes_two_versions() {
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    extending_bundle(&ws, "acme", 10);
    let mut notes = Vec::new();
    let snap = skill_snapshot(&ws, &mut notes);
    assert!(notes.is_empty(), "{:?}", notes);
    let old_hash = snap[0].0.hash.clone();
    // Replace acme/acme with a version whose [extends] lists nothing and whose skill text differs.
    let mut lock = bundles::read(&ws.dir).unwrap();
    lock.bundle.clear();
    bundles::write(&ws.dir, &lock).unwrap();
    let skill = skill_md("cpp-conventions", r#"["builder"]"#, "1. Version two.");
    let new = add_bundle(&ws, "acme", "acme", 10, "2026-10-02", &[("bundle.toml", "[bundle]\nschema = 1\n"), ("skills/cpp-conventions/SKILL.md", &skill)]);
    assert_ne!(new.hash, old_hash);
    let from_snapshot = render_skills(&ws, "builder", snap, &mut notes);
    assert!(from_snapshot.contains("### acme/acme:cpp-conventions (acme/acme)") && from_snapshot.contains("Follow acme's C++ rules") && !from_snapshot.contains("Version two"), "{}", from_snapshot);
    let fresh = skills(&ws, "builder", &mut notes);
    assert!(fresh.contains("### cpp-conventions (acme/acme)") && fresh.contains("Version two") && !fresh.contains("Follow acme's"), "{}", fresh);
}

// Coordinator round 3 item 2: a corrupt guidance file drops only that guidance, with a note; the bundle's ordinary and
// extension skills still load. The skill count uses the verified [extends] metadata alone.
#[test]
fn a_corrupt_guidance_file_drops_only_the_guidance_not_the_skills() {
    let t = tempfile::tempdir().unwrap();
    let ws = make_workspace(t.path());
    extending_bundle(&ws, "acme", 10);
    let plain = skill_md("plain", r#"["builder"]"#, "1. Plain.");
    add_bundle(&ws, "other", "other", 20, "2026-10-01", &[("skills/plain/SKILL.md", &plain)]);
    let e = bundles::active_entries(&ws.dir).into_iter().find(|e| e.id() == "acme/acme").unwrap();
    let g = bundles::cache_dir(&ws.home, "acme", "acme", &e.hash).join("behavior/roles/builder.md");
    std::fs::write(&g, "tampered").unwrap();
    let s = ws.load_snapshot("builder").unwrap();
    assert!(s.bundle_skills.contains("acme/acme:cpp-conventions") && s.bundle_skills.contains("### plain (other/other)"), "{}", s.bundle_skills);
    assert!(!s.guidance.contains("acme builder guidance"), "{}", s.guidance);
    assert!(s.trims.iter().any(|n| n.contains("acme/acme") && n.contains("role guidance not loaded")), "{:?}", s.trims);
    // The architect's guidance from the same bundle is untouched.
    assert!(ws.load_snapshot("architect").unwrap().guidance.contains("acme architect guidance"));
}
