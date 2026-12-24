//! `specs/041` §5 at the command line (slice S3): the caps across bundles at `add`, namespaced names at `add`, the disable
//! switches and the update that changes an `[extends]` table. Bundles are built from `bundle init`'s skeleton, so each test
//! states only what it is about.

use super::*;
use crate::bundle_add::{self, AddOpts, Mode};
use crate::bundle_cmd::Real;
use std::fs;
use std::path::PathBuf;

const NOW: &str = "2026-12-24T00:00:00Z";

fn yes(_: &Challenge) -> Result<bool, String> {
    Ok(true)
}
fn no(_: &Challenge) -> Result<bool, String> {
    Ok(false)
}
fn never(c: &Challenge) -> Result<bool, String> {
    panic!("asked when nothing called for it: {}", c.text)
}

fn opts() -> AddOpts {
    AddOpts { skill_roles: Default::default(), order: None, dry_run: false, yes: false, replace_publisher: false, no_vectors: false, embed_in_background: false, no_extends: false, extends_confirm: never }
}

/// A home with one empty workspace `w`.
fn home() -> (tempfile::TempDir, PathBuf) {
    let home = tempfile::tempdir().unwrap();
    let ws = home.path().join("workspaces/w");
    fs::create_dir_all(ws.join("local")).unwrap();
    (home, ws)
}

fn skill(name: &str, roles: &str) -> String {
    format!("---\nname: {name}\ndescription: \"Follow the {name} procedure.\"\nlicense: Proprietary\nmetadata:\n  delphi.authorized_agents: '{roles}'\n---\n# {name}\n\n1. Do it.\n")
}

fn guidance(bundle: &str, role: &str, body: &str) -> String {
    format!("---\nid: {bundle}/behavior/roles/{role}\ntitle: \"{role} guidance\"\nauthor: operator\ntimestamp: \"{NOW}\"\nsource_type: internal_generated\nconfidence: medium\nstatus: active\nsource_mission: {bundle}\ntags: [guidance]\nsummary: \"How to work.\"\nrole: {role}\n---\n{body}\n")
}

/// A bundle `org/name` from the skeleton, touching builder and architect, with `extra` appended to its `bundle.toml` and
/// `files` written into it, its manifest written.
fn bundle(org: &str, name: &str, extra: &str, files: &[(String, String)]) -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), org, name, "0.1.0", extra, files);
    t
}

/// [`write`], then signed with the key at `key` (made on first use) and naming it as the publisher, so `update` can follow it.
fn write_signed(dir: &Path, key: &Path, version: &str, extra: &str, files: &[(String, String)]) {
    write(dir, "acme", "plat", version, extra, files);
    let id = delphi_xenia::identity::Identity::load_or_create(key).unwrap();
    let toml = fs::read_to_string(dir.join("bundle.toml")).unwrap().replacen("[publisher]\n", &format!("[publisher]\ndid = \"{}\"\n", id.did()), 1);
    fs::write(dir.join("bundle.toml"), toml).unwrap();
    delphi_bundle::write_manifest(dir, false, &Real).unwrap();
    assert_eq!(crate::bundle_pack::sign(dir, key, None, &Real, &|_: &crate::bundle_pack::Challenge| Ok(true)), 0);
}

fn write(dir: &Path, org: &str, name: &str, version: &str, extra: &str, files: &[(String, String)]) {
    for (rel, text) in crate::bundle_init::skeleton(org, name, NOW, "0.1.0") {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    let mut sections = String::from("[sections]\nknowledge = true\nbehavior = true\n");
    if files.iter().any(|(r, _)| r.starts_with("skills/")) {
        sections.push_str("skills = true\n");
    }
    let toml = fs::read_to_string(dir.join("bundle.toml")).unwrap().replace("version = \"0.1.0\"", &format!("version = \"{}\"", version)).replace("[sections]\nknowledge = true\nbehavior = true\n", &sections).replace("roles = []", "roles = [\"builder\", \"architect\"]");
    fs::write(dir.join("bundle.toml"), format!("{}\n{}", toml, extra)).unwrap();
    for (rel, text) in files {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    let _ = fs::remove_dir_all(dir.join(".delphi-bundle"));
    delphi_bundle::write_manifest(dir, false, &Real).unwrap();
}

fn entry(ws: &Path, id: &str) -> Option<Entry> {
    bundles::read(ws).unwrap().bundle.into_iter().find(|e| e.is_active() && e.id() == id)
}

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn extends(home: &Path, ws: &Path, a: &[&str], confirm: &dyn Fn(&Challenge) -> Result<bool, String>) -> i32 {
    let a = args(a);
    let p = crate::bundle_cmd::positionals(&a);
    run(home, ws, &a, &p, confirm)
}

// specs/041 AC-9: guidance totalling 4 KiB + 1 byte across two bundles refuses the second add, naming the bundle and the
// bytes over; the first bundle is unchanged. Exactly 4 KiB fits.
#[test]
fn ac_9_guidance_over_4_kib_across_bundles_refuses_the_second_add() {
    let (h, ws) = home();
    let g = |name: &str, n: usize| vec![("behavior/roles/builder.md".to_string(), guidance(name, "builder", &"a".repeat(n)))];
    let ext = "[extends.builder]\nguidance = \"behavior/roles/builder.md\"\n";
    let one = bundle("acme", "one", ext, &g("one", 2048));
    assert_eq!(bundle_add::add(h.path(), &ws, one.path(), &opts(), &Real), 0);
    let first = entry(&ws, "acme/one").unwrap();
    let over = bundle("studio", "two", ext, &g("two", 2049));
    assert_eq!(bundle_add::add(h.path(), &ws, over.path(), &opts(), &Real), 1);
    assert!(entry(&ws, "studio/two").is_none(), "nothing was added");
    assert_eq!(entry(&ws, "acme/one").unwrap(), first, "the first bundle's entry, and so its role text, is unchanged");
    let fits = bundle("studio", "three", ext, &g("three", 2048));
    assert_eq!(bundle_add::add(h.path(), &ws, fits.path(), &opts(), &Real), 0, "exactly 4096 bytes fits");
}

// specs/041 §5.2: 24 extension skills per role across bundles; the add that tips it is refused.
#[test]
fn extension_skills_are_capped_at_24_per_role_across_bundles() {
    let (h, ws) = home();
    for b in 0..4 {
        let n = if b < 3 { 8 } else { 1 };
        let names: Vec<String> = (0..n).map(|i| format!("s{}-{}", b, i)).collect();
        let files: Vec<(String, String)> = names.iter().map(|s| (format!("skills/{}/SKILL.md", s), skill(s, "[\"builder\"]"))).collect();
        let list: Vec<String> = names.iter().map(|s| format!("\"{}\"", s)).collect();
        let src = bundle(&format!("o{}", b), &format!("b{}", b), &format!("[extends.builder]\nskills = [{}]\n", list.join(", ")), &files);
        let want = if b < 3 { 0 } else { 1 };
        assert_eq!(bundle_add::add(h.path(), &ws, src.path(), &opts(), &Real), want, "bundle {}", b);
    }
    assert!(entry(&ws, "o3/b3").is_none());
}

// specs/041 AC-11 at add: two bundles each listing `cpp-conventions` in [extends] are both added (the names are namespaced);
// a bare skill of the same name outside [extends] still clashes, as before.
#[test]
fn ac_11_two_bundles_extension_skills_of_one_name_are_both_added() {
    let (h, ws) = home();
    let files = vec![("skills/cpp-conventions/SKILL.md".to_string(), skill("cpp-conventions", "[\"builder\"]"))];
    let ext = "[extends.builder]\nskills = [\"cpp-conventions\"]\n";
    let acme = bundle("acme", "acme", ext, &files);
    let studio = bundle("studio", "studio", ext, &files);
    assert_eq!(bundle_add::add(h.path(), &ws, acme.path(), &opts(), &Real), 0);
    assert_eq!(bundle_add::add(h.path(), &ws, studio.path(), &opts(), &Real), 0, "both kept");
    let plain = bundle("other", "plain", "", &files);
    assert_eq!(bundle_add::add(h.path(), &ws, plain.path(), &opts(), &Real), 1, "a bare clash outside [extends] is still refused");
}

// specs/041 AC-12: `add --no-extends` applies no [extends]; `extends <b> --role builder off` removes only that role's; turning
// one back on asks for the bundle name typed back, and a refusal changes nothing.
#[test]
fn ac_12_the_disable_switches() {
    let (h, ws) = home();
    let files = vec![
        ("skills/cpp/SKILL.md".to_string(), skill("cpp", "[\"builder\",\"architect\"]")),
    ];
    let ext = "[extends.builder]\nskills = [\"cpp\"]\n\n[extends.architect]\nskills = [\"cpp\"]\n";
    let src = bundle("acme", "plat", ext, &files);
    assert_eq!(bundle_add::add(h.path(), &ws, src.path(), &AddOpts { no_extends: true, ..opts() }, &Real), 0);
    let e = entry(&ws, "acme/plat").unwrap();
    assert_eq!(e.extends_off, vec!["*"]);
    assert!(!e.extends_on("builder") && !e.extends_on("architect"));
    // on: asked, refused, nothing changes
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "on", "--role", "builder"], &no), 1);
    assert_eq!(entry(&ws, "acme/plat").unwrap().extends_off, vec!["*"]);
    // on: confirmed; only builder comes back
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "on", "--role", "builder"], &yes), 0);
    let e = entry(&ws, "acme/plat").unwrap();
    assert!(e.extends_on("builder") && !e.extends_on("architect"), "{:?}", e.extends_off);
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "on", "--role", "architect"], &yes), 0);
    assert!(entry(&ws, "acme/plat").unwrap().extends_off.is_empty());
    // off: no confirmation, and only that role
    assert_eq!(extends(h.path(), &ws, &["extends", "acme/plat", "off", "--role", "builder"], &never), 0);
    let e = entry(&ws, "acme/plat").unwrap();
    assert!(!e.extends_on("builder") && e.extends_on("architect"));
    // a role the bundle does not extend is still recorded off (it only narrows); a role that is not canonical, a missing
    // bundle and a bad state are refused
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "off", "--role", "writer"], &never), 0);
    assert!(!entry(&ws, "acme/plat").unwrap().extends_on("writer"));
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "off", "--role", "nobody"], &never), 1);
    assert_eq!(extends(h.path(), &ws, &["extends", "nope", "off", "--role", "builder"], &never), 1);
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "maybe", "--role", "builder"], &never), 2);
    // a new version keeps the operator's switch
    write(src.path(), "acme", "plat", "0.1.1", ext, &files);
    assert_eq!(bundle_add::add(h.path(), &ws, src.path(), &opts(), &Real), 0);
    let e = entry(&ws, "acme/plat").unwrap();
    assert!(e.version == "0.1.1" && !e.extends_on("builder") && e.extends_on("architect"));
}

#[test]
fn switching_one_role_keeps_the_others() {
    let roles = vec!["architect".to_string(), "builder".to_string()];
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(switched(&s(&["*"]), &roles, "builder", true), s(&["architect"]));
    assert_eq!(switched(&s(&["*"]), &roles, "builder", false), s(&["*"]));
    assert_eq!(switched(&s(&[]), &roles, "builder", false), s(&["builder"]));
    assert_eq!(switched(&s(&["builder"]), &roles, "builder", true), s(&[]));
}

// specs/041 AC-13: an update that changes an [extends] table lists the changed skills, team and guidance per role and asks;
// a refusal changes nothing. An update that changes no [extends] table shows no list and asks nothing.
#[test]
fn ac_13_an_update_that_changes_extends_lists_the_changes_and_asks() {
    let (h, ws) = home();
    let keys = tempfile::tempdir().unwrap();
    let key = keys.path().join("identity.key");
    let mut files = vec![("skills/cpp/SKILL.md".to_string(), skill("cpp", "[\"builder\"]"))];
    let src = tempfile::tempdir().unwrap();
    write_signed(src.path(), &key, "0.1.0", "[extends.builder]\nskills = [\"cpp\"]\n", &files);
    assert_eq!(bundle_add::add(h.path(), &ws, src.path(), &opts(), &Real), 0);
    let before = entry(&ws, "acme/plat").unwrap();
    files.push(("skills/cmake/SKILL.md".to_string(), skill("cmake", "[\"builder\"]")));
    files.push(("behavior/roles/builder.md".to_string(), guidance("plat", "builder", "Build with the house toolchain.")));
    write_signed(src.path(), &key, "0.2.0", "[extends.builder]\nskills = [\"cpp\", \"cmake\"]\nguidance = \"behavior/roles/builder.md\"\n", &files);
    let fj = fs::read_to_string(src.path().join(".delphi-bundle/files.json")).unwrap();
    assert_eq!(bundle_add::extends_lines(h.path(), &before, src.path(), &fj).unwrap(), vec!["builder: skills added: cmake; guidance added: behavior/roles/builder.md"]);
    assert_eq!(bundle_add::apply(h.path(), &ws, src.path(), &AddOpts { extends_confirm: no, ..opts() }, Mode::Update("acme/plat"), &Real), 1);
    assert_eq!(entry(&ws, "acme/plat").unwrap(), before, "refused: nothing changed");
    assert_eq!(bundle_add::apply(h.path(), &ws, src.path(), &AddOpts { extends_confirm: yes, ..opts() }, Mode::Update("acme/plat"), &Real), 0);
    let after = entry(&ws, "acme/plat").unwrap();
    assert!(after.hash != before.hash && after.version == "0.2.0");
    // no [extends] change: no list and no question (`never` panics if asked)
    fs::write(src.path().join("README.md"), "# plat\n\nAdding this gives the builder Acme's C++ habits.\n").unwrap();
    write_signed(src.path(), &key, "0.2.1", "[extends.builder]\nskills = [\"cpp\", \"cmake\"]\nguidance = \"behavior/roles/builder.md\"\n", &files);
    let fj = fs::read_to_string(src.path().join(".delphi-bundle/files.json")).unwrap();
    assert!(bundle_add::extends_lines(h.path(), &after, src.path(), &fj).unwrap().is_empty());
    assert_eq!(bundle_add::apply(h.path(), &ws, src.path(), &opts(), Mode::Update("acme/plat"), &Real), 0);
}

/// Coordinator items 1 and 5 share this: bundle `one` holds 4000 bytes of builder guidance; `two` would add 200 through its
/// [extends.builder].
fn near_the_guidance_cap(h: &Path, ws: &Path) -> tempfile::TempDir {
    let ext = "[extends.builder]\nguidance = \"behavior/roles/builder.md\"\n";
    let one = bundle("acme", "one", ext, &[("behavior/roles/builder.md".to_string(), guidance("one", "builder", &"a".repeat(4000)))]);
    assert_eq!(bundle_add::add(h, ws, one.path(), &opts(), &Real), 0);
    bundle("studio", "two", ext, &[("behavior/roles/builder.md".to_string(), guidance("two", "builder", &"b".repeat(200)))])
}

// Coordinator item 1: disabled contributions do not count, so `--no-extends` is not refused for content that will not be
// active; a new version keeps the switch and is checked on that same set; re-enabling is checked and refused over the cap.
#[test]
fn the_caps_count_the_proposed_active_set_at_add_re_add_and_re_enable() {
    let (h, ws) = home();
    let two = near_the_guidance_cap(h.path(), &ws);
    assert_eq!(bundle_add::add(h.path(), &ws, two.path(), &opts(), &Real), 1, "active, it passes the cap");
    assert!(entry(&ws, "studio/two").is_none());
    assert_eq!(bundle_add::add(h.path(), &ws, two.path(), &AddOpts { no_extends: true, ..opts() }, &Real), 0, "disabled, it counts nothing");
    let ext = "[extends.builder]\nguidance = \"behavior/roles/builder.md\"\n";
    write(two.path(), "studio", "two", "0.1.1", ext, &[("behavior/roles/builder.md".to_string(), guidance("two", "builder", &"b".repeat(300)))]);
    assert_eq!(bundle_add::add(h.path(), &ws, two.path(), &AddOpts { extends_confirm: yes, ..opts() }, &Real), 0, "a re-add (its guidance changed, so it asks) keeps the switch off, so it still counts nothing");
    assert_eq!(entry(&ws, "studio/two").unwrap().extends_off, vec!["*"]);
    let before = bundles::read(&ws).unwrap();
    assert_eq!(extends(h.path(), &ws, &["extends", "two", "on", "--role", "builder"], &yes), 1, "re-enabling would pass the cap");
    assert_eq!(bundles::read(&ws).unwrap(), before, "a refusal leaves the lock as it was");
}

// Coordinator item 5: the switch is bound to what the prompt showed. If the entry changes between the preview and the
// commit, nothing changes and the operator is asked to look again.
#[test]
fn re_enable_changes_nothing_when_the_entry_changed_after_the_preview() {
    let (h, ws) = home();
    let files = vec![("skills/cpp/SKILL.md".to_string(), skill("cpp", "[\"builder\",\"architect\"]"))];
    let src = bundle("acme", "plat", "[extends.builder]\nskills = [\"cpp\"]\n\n[extends.architect]\nskills = [\"cpp\"]\n", &files);
    assert_eq!(bundle_add::add(h.path(), &ws, src.path(), &AddOpts { no_extends: true, ..opts() }, &Real), 0);
    let w = ws.clone();
    let meddle = move |_: &Challenge| -> Result<bool, String> {
        let mut lock = bundles::read(&w).unwrap();
        lock.bundle[0].extends_off = vec!["architect".into()];
        bundles::write(&w, &lock).unwrap();
        Ok(true)
    };
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "on", "--role", "builder"], &meddle), 1);
    assert_eq!(entry(&ws, "acme/plat").unwrap().extends_off, vec!["architect"], "the command changed nothing past the meddling");
}

// Coordinator items 3 and 4: an [extends] that cannot be read is an error. A re-add whose added version cannot be compared
// stops before writing; an add next to a bundle whose manifest cannot be read is refused.
#[test]
fn an_unreadable_extends_stops_the_comparison_and_the_cap_check() {
    let (h, ws) = home();
    let files = vec![("skills/cpp/SKILL.md".to_string(), skill("cpp", "[\"builder\"]"))];
    let src = bundle("acme", "plat", "[extends.builder]\nskills = [\"cpp\"]\n", &files);
    assert_eq!(bundle_add::add(h.path(), &ws, src.path(), &opts(), &Real), 0);
    let e = entry(&ws, "acme/plat").unwrap();
    let cached = bundles::cache_dir(h.path(), "acme", "plat", &e.hash).join("bundle.toml");
    fs::write(&cached, fs::read_to_string(&cached).unwrap() + "\n# edited after add\n").unwrap();
    write(src.path(), "acme", "plat", "0.1.1", "[extends.builder]\nskills = [\"cpp\"]\n", &files);
    let before = bundles::read(&ws).unwrap();
    assert_eq!(bundle_add::add(h.path(), &ws, src.path(), &opts(), &Real), 1, "the comparison failed: no prompt-free path");
    assert_eq!(bundles::read(&ws).unwrap(), before);
    let other = bundle("studio", "other", "[extends.builder]\nskills = [\"cpp\"]\n", &files);
    assert_eq!(bundle_add::add(h.path(), &ws, other.path(), &opts(), &Real), 1, "the active set is unknown, so the add is refused");
    assert!(entry(&ws, "studio/other").is_none());
}

// Coordinator round 3 item 4: `off` only narrows, so it works on a bundle whose [extends] cannot be read; it is recorded
// against the locked entry and the canonical role, without a prompt. `on` stays strict.
#[test]
fn off_works_when_the_extends_cannot_be_read_and_on_stays_strict() {
    let (h, ws) = home();
    let files = vec![("skills/cpp/SKILL.md".to_string(), skill("cpp", "[\"builder\"]"))];
    let src = bundle("acme", "plat", "[extends.builder]\nskills = [\"cpp\"]\n", &files);
    assert_eq!(bundle_add::add(h.path(), &ws, src.path(), &opts(), &Real), 0);
    let e = entry(&ws, "acme/plat").unwrap();
    let cached = bundles::cache_dir(h.path(), "acme", "plat", &e.hash).join("bundle.toml");
    fs::write(&cached, "not = [toml").unwrap();
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "off", "--role", "builder"], &never), 0);
    let e = entry(&ws, "acme/plat").unwrap();
    assert_eq!(e.extends_off, vec!["builder"]);
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "off", "--role", "builder"], &never), 0, "already off");
    assert_eq!(extends(h.path(), &ws, &["extends", "plat", "on", "--role", "builder"], &yes), 1, "on needs a readable [extends]");
    assert_eq!(entry(&ws, "acme/plat").unwrap().extends_off, vec!["builder"]);
}
