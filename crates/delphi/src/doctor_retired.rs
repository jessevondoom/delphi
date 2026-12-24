//! `delphi doctor`: role manifests whose ID a release retired (`specs/158` §3.3). Read-only: it reads files and locks and writes,
//! moves and deletes nothing. A role that is only "not bundled" (custom, team, core or bundle-supplied) is never reported.

use crate::home::{hash, Workspace};
use crate::report::Report;
use delphi_bundle::{Retired, RETIRED_ROLES};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const CHECK: &str = "3 retired-roles";

/// What doctor found for one retired ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A manifest a past release shipped and ratified (`ratified_by: release`, its hash matching the current bytes).
    Retired,
    /// A custom, team or bundle role that took a retired, and so reserved, ID.
    Reserved,
    /// A lock entry whose hash no longer matches the manifest beside it.
    StaleLock,
    /// A lock entry with no manifest file.
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub id: &'static str,
    pub replacement: &'static str,
    pub kind: Kind,
    pub location: String,
}

/// Where a manifest file of a retired ID can be held. `Base` is the release snapshot; every other place is someone's own role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    Base,
    Core,
    Team,
}

/// Every finding for the retired IDs, in list order.
pub(crate) fn scan(ws: &Workspace, home: &Path) -> Vec<Row> {
    let lock = delphi_core::lock::read(&ws.dir.join("local/ratified.lock")).ok();
    let release_ratified = lock.as_ref().and_then(|l| l.meta.get("ratified_by")).and_then(|v| v.as_str()) == Some("release");
    let bundles: Vec<(String, PathBuf)> = delphi_core::bundles::read(&ws.dir)
        .map(|l| l.bundle.iter().filter(|e| e.is_active()).map(|e| (e.id(), delphi_core::bundles::cache_dir(home, &e.org, &e.name, &e.hash))).collect())
        .unwrap_or_default();
    let mut out = Vec::new();
    for r in RETIRED_ROLES {
        let row = |kind: Kind, location: String| Row { id: r.id, replacement: r.replacement, kind, location };
        let logical = format!("agents/{}/AGENT.md", r.id);
        // The workspace's own files in overlay order: the last one held is the one in effect (`doctor::overlay`).
        let held: Vec<(Zone, String)> =
            [(Zone::Base, "base"), (Zone::Core, "core"), (Zone::Team, "team")].into_iter().map(|(z, d)| (z, format!("{d}/{logical}"))).filter(|(_, rel)| ws.dir.join(rel).is_file()).collect();
        for (zone, rel) in held.iter().filter(|(z, _)| *z != Zone::Base) {
            debug_assert!(matches!(zone, Zone::Core | Zone::Team));
            out.push(row(Kind::Reserved, rel.clone()));
        }
        let operator = format!("operator/core/{logical}");
        if home.join(&operator).is_file() {
            out.push(row(Kind::Reserved, operator));
        }
        for (id, cache) in &bundles {
            if cache.join("agents").join(format!("{}.md", r.id)).is_file() {
                out.push(row(Kind::Reserved, format!("bundle {id}: agents/{}.md", r.id)));
            }
        }
        let entry = lock.as_ref().and_then(|l| l.files.get(&logical));
        let effective = held.last();
        match (entry, effective) {
            (Some(_), None) => out.push(row(Kind::Missing, format!("local/ratified.lock: {logical}"))),
            (Some(h), Some((_, rel))) if fs::read(ws.dir.join(rel)).map(|b| hash(&b)).ok().as_ref() != Some(h) => out.push(row(Kind::StaleLock, format!("local/ratified.lock: {logical}"))),
            (Some(_), Some((Zone::Base, rel))) if release_ratified => out.push(row(Kind::Retired, rel.clone())),
            _ => {}
        }
    }
    out
}

fn message(r: &Row, retired: &Retired) -> String {
    let who = format!("`{}` is a retired role, replaced by `{}` in {}", r.id, r.replacement, retired.release);
    match r.kind {
        Kind::Retired => format!("{who}: a past release's manifest is still held. Doctor changes nothing; remove it by hand (the administrator may propose it on a card)"),
        Kind::Reserved => format!("{who}, and its ID is reserved: a custom, team or bundle role may not take it. This is a reserved-ID conflict, not a retirement; give the role another ID"),
        Kind::StaleLock => format!("{who}: this lock entry does not match the manifest beside it (a stale lock entry)"),
        Kind::Missing => format!("{who}: the lock ratifies a manifest that no file holds (a missing manifest)"),
    }
}

/// Report each finding as a warning. A home with none gets no line.
pub(crate) fn check(ws: &Workspace, home: &Path, report: &mut Report) {
    for r in scan(ws, home) {
        let retired = RETIRED_ROLES.iter().find(|x| x.id == r.id).expect("scanned from the list");
        report.warn(CHECK, r.location.clone(), message(&r, retired));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::{init, read_lock, write_lock, InitOptions};
    use std::collections::BTreeMap;

    const LOGICAL: &str = "agents/integrator/AGENT.md";
    const RELEASE_MANIFEST: &str = "---\nid: integrator\ntitle: \"Integrator\"\ndefault_tier: fast\n---\n\n# Agent: Integrator\n";

    fn setup() -> (tempfile::TempDir, PathBuf, Workspace) {
        let t = tempfile::tempdir().unwrap();
        let (home, proj) = (t.path().join("home"), t.path().join("proj"));
        fs::create_dir_all(&proj).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&proj).status().unwrap().success());
        let ws = init(&InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![proj], theme: "greek".into() }).unwrap();
        (t, home, ws)
    }

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn ratify_entry(ws: &Workspace, text: &str) {
        let path = ws.dir.join("local/ratified.lock");
        let mut lock = read_lock(&path).unwrap();
        lock.insert(LOGICAL.into(), hash(text.as_bytes()));
        let release = delphi_core::lock::read(&path).unwrap().meta.get("release").and_then(|v| v.as_str()).unwrap().to_string();
        write_lock(&path, &lock, &[("release", release), ("ratified_by", "release".into())]).unwrap();
        put(&ws.dir.join("local/ratified").join(LOGICAL), text);
    }

    /// A home a past release left an `integrator` in: the release snapshot holds it, and the release ratified it.
    fn release_integrator(ws: &Workspace) {
        put(&ws.dir.join("base").join(LOGICAL), RELEASE_MANIFEST);
        let path = ws.dir.join("base/manifest.lock");
        let mut lock = read_lock(&path).unwrap();
        lock.insert(LOGICAL.into(), hash(RELEASE_MANIFEST.as_bytes()));
        write_lock(&path, &lock, &[("release", "0.5.0".into()), ("signature", "unsigned-dev-build".into())]).unwrap();
        ratify_entry(ws, RELEASE_MANIFEST);
    }

    /// An active bundle `acme/kit` whose cache holds one agent file named `agent`.
    fn bundle_agent(ws: &Workspace, home: &Path, agent: &str) {
        let lock = "[[bundle]]\norg = \"acme\"\nname = \"kit\"\nversion = \"1.0.0\"\nhash = \"blake3:h1\"\npublisher_kid = \"unsigned\"\nprovenance = \"unsigned\"\nadded_at = \"2026-12-24\"\norder = 0\nstatus = \"active\"\nreview_by = \"2099-01-01\"\ntitle = \"Kit\"\n[bundle.source]\nkind = \"directory\"\npath = \"/nonexistent/kit\"\n";
        put(&ws.dir.join("local/bundles.lock"), lock);
        assert_eq!(delphi_core::bundles::read(&ws.dir).unwrap().bundle.len(), 1);
        put(&delphi_core::bundles::cache_dir(home, "acme", "kit", "blake3:h1").join("agents").join(format!("{agent}.md")), "---\nname: x\n---\nbundle agent\n");
    }

    fn kinds(ws: &Workspace, home: &Path) -> Vec<(Kind, String)> {
        scan(ws, home).into_iter().map(|r| (r.kind, r.location)).collect()
    }

    fn home_hashes(home: &Path) -> BTreeMap<String, String> {
        walkdir::WalkDir::new(home).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().display().to_string(), hash(&fs::read(e.path()).unwrap()))).collect()
    }

    #[test]
    fn the_retired_list_names_integrator_and_no_live_role() {
        assert_eq!(RETIRED_ROLES, &[Retired { id: "integrator", replacement: "messenger", release: "0.5.1" }]);
        let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agents");
        for r in RETIRED_ROLES {
            assert!(!delphi_bundle::ROLES.contains(&r.id) && !crate::frontmatter::ROLES.contains(&r.id), "{} is retired and built in", r.id);
            assert!(!agents.join(r.id).exists(), "{} is retired and still shipped", r.id);
            assert!(delphi_bundle::ROLES.contains(&r.replacement), "{} replaces it", r.replacement);
        }
    }

    // `specs/158` §6 (S3): a temp home holding a release's `integrator` gets one report, and it names `messenger`.
    #[test]
    fn doctor_reports_a_release_integrator_once_naming_messenger() {
        let (_t, home, ws) = setup();
        release_integrator(&ws);
        let r = crate::doctor::run(&home, &ws, &crate::doctor::Options::default());
        let mine: Vec<_> = r.findings.iter().filter(|f| f.check == CHECK).collect();
        assert_eq!(mine.len(), 1, "{mine:?}");
        assert_eq!(mine[0].location, format!("base/{LOGICAL}"));
        assert!(mine[0].message.contains("`integrator` is a retired role, replaced by `messenger`") && mine[0].message.contains("changes nothing"), "{}", mine[0].message);
    }

    // `specs/158` §6 (S3, provenance): release-ratified is retired; custom is a reserved-ID conflict; a stale release entry beside a
    // custom file is stale and the file a conflict; a lock entry with no file is a missing manifest.
    #[test]
    fn doctor_tells_a_retirement_from_a_reserved_id_a_stale_entry_and_a_missing_manifest() {
        let (_t, home, ws) = setup();
        release_integrator(&ws);
        assert_eq!(kinds(&ws, &home), [(Kind::Retired, format!("base/{LOGICAL}"))]);

        let (_t, home, ws) = setup();
        let custom = "---\nid: integrator\ntitle: \"Mine\"\n---\nmine\n";
        put(&ws.dir.join("core").join(LOGICAL), custom);
        assert_eq!(kinds(&ws, &home), [(Kind::Reserved, format!("core/{LOGICAL}"))], "a custom role, unratified");
        ratify_entry(&ws, custom);
        assert_eq!(kinds(&ws, &home), [(Kind::Reserved, format!("core/{LOGICAL}"))], "a custom role is never a retirement, ratified or not");

        let (_t, home, ws) = setup();
        release_integrator(&ws);
        put(&ws.dir.join("core").join(LOGICAL), custom);
        assert_eq!(kinds(&ws, &home), [(Kind::Reserved, format!("core/{LOGICAL}")), (Kind::StaleLock, format!("local/ratified.lock: {LOGICAL}"))]);

        let (_t, home, ws) = setup();
        ratify_entry(&ws, RELEASE_MANIFEST);
        assert_eq!(kinds(&ws, &home), [(Kind::Missing, format!("local/ratified.lock: {LOGICAL}"))]);

        let (_t, home, ws) = setup();
        put(&ws.dir.join("team").join(LOGICAL), custom);
        put(&home.join("operator/core").join(LOGICAL), custom);
        bundle_agent(&ws, &home, "integrator");
        assert_eq!(
            kinds(&ws, &home),
            [(Kind::Reserved, format!("team/{LOGICAL}")), (Kind::Reserved, format!("operator/core/{LOGICAL}")), (Kind::Reserved, "bundle acme/kit: agents/integrator.md".to_string())]
        );
    }

    // `specs/158` §6 (S3): a custom role and a bundle role that are not bundled get no report, and doctor writes nothing.
    #[test]
    fn doctor_leaves_unbundled_roles_alone_and_writes_nothing() {
        let (_t, home, ws) = setup();
        put(&ws.dir.join("core/agents/quartermaster/AGENT.md"), "---\nid: quartermaster\ntitle: \"Q\"\n---\nmine\n");
        bundle_agent(&ws, &home, "curator");
        release_integrator(&ws);
        // This check alone writes nothing.
        let before = home_hashes(&home);
        check(&ws, &home, &mut Report::default());
        assert_eq!(home_hashes(&home), before, "the retired-role check writes, moves and deletes nothing");
        // Nor does a whole doctor run. (Its first run in a fresh workspace creates `local/state.db`, which is another check's
        // and older than this one; so the comparison is over a second run.)
        crate::doctor::run(&home, &ws, &crate::doctor::Options::default());
        let before = home_hashes(&home);
        let r = crate::doctor::run(&home, &ws, &crate::doctor::Options::default());
        assert_eq!(home_hashes(&home), before, "doctor writes, moves and deletes nothing");
        let mine: Vec<_> = r.findings.iter().filter(|f| f.check == CHECK).map(|f| f.location.clone()).collect();
        assert_eq!(mine, [format!("base/{LOGICAL}")], "only the retired ID is reported");
        assert!(r.findings.iter().all(|f| !f.message.contains("quartermaster") && !f.message.contains("curator") || f.check != CHECK));
    }
}
