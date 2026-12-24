//! The workspace step of `delphi update` (and of `update --rollback`): refresh the built-in agents, skills, themes and constitution in a
//! workspace after the binary changed (`specs/006` §4, the v1 `.upstream` mode, D-06).
//!
//! Only Zone 1 (`base/`) is touched. A file the operator customized is never overwritten and never gets
//! conflict markers: the new version is written beside it as `<file>.upstream-v<release>` for the operator to
//! accept, keep or merge. Running the update is the operator's approval of what the release ships (006-A6): the
//! files the workspace now holds byte-for-byte as the release has them are ratified at the end. Anything else
//! (a customized file, config, a spec) stays a pending proposal (`/ratify`), and `--review` ratifies nothing.

use crate::home::{hash, read_lock, write_lock};
use crate::seed;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A file new in this release.
    Added,
    /// Unchanged locally, so `base/` takes the new version.
    Updated,
    /// Gone from this release and unmodified, so removed.
    Removed,
    /// The operator's customization stays; the new version was written (or would be) at this path.
    Upstream(PathBuf),
    /// Gone from this release but customized, so kept.
    KeptCustom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub logical: String,
    pub action: Action,
}

pub type Seed = Vec<(String, Vec<u8>)>;

/// The Zone 1 files of the running release.
pub fn release_seed() -> Seed {
    seed::files().into_iter().filter(|f| f.zone == seed::Zone::Base).map(|f| (f.logical, f.bytes.to_vec())).collect()
}

fn lock_release(base: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&fs::read(base.join("manifest.lock")).ok()?).ok()?;
    v.get("release")?.as_str().map(String::from)
}

fn file_hash(p: &Path) -> Option<String> {
    fs::read(p).ok().map(|b| hash(&b))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("delphi-update-tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))
}

/// Merge `seed` (release `release`) into `base/`, with the operator's customizations in `core/`.
/// With `apply == false` nothing is written. A previous `base.prev/` is replaced by a copy of what this
/// update changes, which `rollback` restores.
pub fn merge(base: &Path, core: &Path, release: &str, seed: &Seed, apply: bool, allow_downgrade: bool) -> Result<Vec<Change>> {
    let mut manifest = read_lock(&base.join("manifest.lock")).with_context(|| format!("{} has no manifest.lock; run `delphi init` first", base.display()))?;
    if let (Some(installed), false) = (lock_release(base), allow_downgrade) {
        // The release a dev build grew from is not newer than the dev build (`0.2.6-dev.gabc` follows `0.2.6`).
        let core = |v: &str| crate::selfupdate::parse_version(v).map(|(a, b, c, _)| (a, b, c));
        if core(&installed) > core(release) {
            bail!("this binary is release {} but the workspace was updated to {}; refusing to downgrade (pass --allow-downgrade to override)", release, installed);
        }
    }
    let prev = base.with_file_name("base.prev");
    let mut changes = Vec::new();
    let mut backup: Vec<(String, Option<Vec<u8>>)> = Vec::new(); // (logical, original bytes or None if added)
    let mut writes: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut new_manifest = manifest.clone();
    let seed_paths: BTreeMap<&str, &Vec<u8>> = seed.iter().map(|(l, b)| (l.as_str(), b)).collect();

    for (logical, bytes) in seed {
        let new = hash(bytes);
        let (base_file, core_file) = (base.join(logical), core.join(logical));
        let base_hash = file_hash(&base_file);
        match manifest.get(logical).cloned() {
            None => match &base_hash {
                None => {
                    backup.push((logical.clone(), None));
                    writes.push((base_file, bytes.clone()));
                    new_manifest.insert(logical.clone(), new);
                    changes.push(Change { logical: logical.clone(), action: Action::Added });
                }
                Some(h) if *h == new => {
                    new_manifest.insert(logical.clone(), new);
                }
                Some(_) => {
                    let up = upstream_path(&base_file, release);
                    writes.push((up.clone(), bytes.clone()));
                    changes.push(Change { logical: logical.clone(), action: Action::Upstream(up) });
                }
            },
            Some(locked) if locked == new => {}
            Some(locked) => {
                let core_custom = core_file.exists();
                let base_edited = base_hash.as_ref().is_some_and(|h| *h != locked);
                if core_custom || base_edited {
                    // Both sides changed: keep the operator's file, put the release's beside it.
                    let beside = if core_custom { &core_file } else { &base_file };
                    let up = upstream_path(beside, release);
                    writes.push((up.clone(), bytes.clone()));
                    if core_custom && !base_edited {
                        // The ancestor advances; the customization lives in core/ and is untouched.
                        backup.push((logical.clone(), fs::read(&base_file).ok()));
                        writes.push((base_file, bytes.clone()));
                        new_manifest.insert(logical.clone(), new);
                    }
                    changes.push(Change { logical: logical.clone(), action: Action::Upstream(up) });
                } else {
                    backup.push((logical.clone(), fs::read(&base_file).ok()));
                    writes.push((base_file, bytes.clone()));
                    new_manifest.insert(logical.clone(), new);
                    changes.push(Change { logical: logical.clone(), action: Action::Updated });
                }
            }
        }
    }
    // Files the release no longer ships.
    let gone: Vec<String> = manifest.keys().filter(|k| !seed_paths.contains_key(k.as_str())).cloned().collect();
    let mut removals: Vec<PathBuf> = Vec::new();
    for logical in gone {
        let base_file = base.join(&logical);
        let untouched = file_hash(&base_file).as_ref() == manifest.get(&logical) && !core.join(&logical).exists();
        if untouched {
            backup.push((logical.clone(), fs::read(&base_file).ok()));
            removals.push(base_file);
            new_manifest.remove(&logical);
            changes.push(Change { logical, action: Action::Removed });
        } else {
            changes.push(Change { logical, action: Action::KeptCustom });
        }
    }
    manifest.clear();
    if !apply || changes.is_empty() && new_manifest == read_lock(&base.join("manifest.lock"))? {
        return Ok(changes);
    }

    // Keep what is about to change so `rollback` can put it back.
    if prev.exists() {
        fs::remove_dir_all(&prev)?;
    }
    fs::create_dir_all(&prev)?;
    fs::copy(base.join("manifest.lock"), prev.join("manifest.lock"))?;
    let mut added = String::new();
    for (logical, original) in &backup {
        match original {
            Some(bytes) => write_atomic(&prev.join("files").join(logical), bytes)?,
            None => added.push_str(&format!("{}\n", logical)),
        }
    }
    fs::write(prev.join("added.txt"), added)?;
    for (path, bytes) in writes {
        write_atomic(&path, bytes.as_slice())?;
    }
    for p in removals {
        let _ = fs::remove_file(p);
    }
    // `base/` now holds this release's files, so the lock carries this build's signature (or none, for a development build).
    let sig = crate::release::lock_signature();
    write_lock(&base.join("manifest.lock"), &new_manifest, &[("release", release.to_string()), ("signature", sig)])?;
    // Customized files that had to be set aside are the evidence for (or against) building the automatic diff3 merge.
    let root = base.parent().unwrap_or(base);
    let log = if root.join("local").is_dir() { root.join("local/update-conflicts.jsonl") } else { root.join("update-conflicts.jsonl") };
    for c in changes.iter().filter(|c| matches!(c.action, Action::Upstream(_))) {
        use std::io::Write;
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&log) {
            let _ = writeln!(f, "{}", serde_json::json!({"release": release, "file": c.logical}));
        }
    }
    Ok(changes)
}

fn upstream_path(beside: &Path, release: &str) -> PathBuf {
    let name = beside.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    beside.with_file_name(format!("{}.upstream-v{}", name, release.trim_start_matches('v')))
}

/// Put `base/` back as it was before the last `merge`. Returns how many files were restored or removed.
pub fn rollback(base: &Path) -> Result<usize> {
    let prev = base.with_file_name("base.prev");
    if !prev.join("manifest.lock").exists() {
        bail!("there is nothing to roll back ({} does not exist)", prev.display());
    }
    let mut n = 0;
    let files = prev.join("files");
    for e in walkdir::WalkDir::new(&files).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let rel = e.path().strip_prefix(&files)?;
        write_atomic(&base.join(rel), &fs::read(e.path())?)?;
        n += 1;
    }
    for logical in fs::read_to_string(prev.join("added.txt")).unwrap_or_default().lines().filter(|l| !l.is_empty()) {
        if fs::remove_file(base.join(logical)).is_ok() {
            n += 1;
        }
    }
    write_atomic(&base.join("manifest.lock"), &fs::read(prev.join("manifest.lock"))?)?;
    fs::remove_dir_all(&prev)?;
    Ok(n)
}

fn describe(c: &Change) -> String {
    match &c.action {
        Action::Added => format!("  + {}", c.logical),
        Action::Updated => format!("  ~ {}", c.logical),
        Action::Removed => format!("  - {}", c.logical),
        Action::Upstream(p) => format!("  ! {} is customized: the new version is at {}", c.logical, p.display()),
        Action::KeptCustom => format!("  ! {} is no longer in this release but is customized; kept", c.logical),
    }
}

fn workspaces(home: &Path, only: Option<&str>) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = fs::read_dir(home.join("workspaces"))
        .map(|rd| rd.flatten().filter(|e| e.path().join("config.toml").exists()).map(|e| (e.file_name().to_string_lossy().to_string(), e.path())).collect())
        .unwrap_or_default();
    v.sort();
    v.retain(|(n, _)| only.is_none_or(|o| o == n));
    v
}

/// `delphi update --workspaces-only [--check] [--allow-downgrade] [--rollback] [--workspace <name>]`.
/// Ratify, in one workspace, every pending proposal that is a release file held exactly as the release (or, on
/// rollback, the restored release) has it: `release` maps each logical name to the blake3 of its bytes. Returns the
/// names ratified. A proposal for a customized file, a new file of the operator's, config or a spec never matches.
fn ratify_release(home: &Path, dir: &Path, release: &BTreeMap<String, String>) -> Vec<String> {
    use delphi_engine::ratify::{self, Kind, Scope};
    let mut done = Vec::new();
    for p in ratify::list(home, dir) {
        let (Some(live), true) = (p.live_blake3.as_deref(), p.scope == Scope::Workspace && matches!(p.kind, Kind::New | Kind::Changed)) else { continue };
        if release.get(&p.logical).map(String::as_str) == Some(live) && ratify::apply(home, dir, &p.id, live).is_ok() {
            done.push(p.logical);
        }
    }
    done
}

/// First start of a signed release over an older workspace (`specs/036`): do what `delphi update` does for this workspace, and
/// say so. Only a build whose release signature verifies does it; a development or local build leaves the workspace for the operator's
/// own `delphi update`, as before, and an invalid build never gets here. `DELPHI_NO_AUTO_UPDATE=1` turns it off. The trigger is the
/// operator starting a console or a run; no daemon, agent, hook, relay or timer calls this.
pub fn auto_refresh(home: &Path, ws_dir: &Path) -> Option<String> {
    auto_refresh_with(home, ws_dir, &crate::release::status(), std::env::var_os("DELPHI_NO_AUTO_UPDATE").is_some())
}

fn auto_refresh_with(home: &Path, ws_dir: &Path, status: &delphi_xenia::release_sig::Check, disabled: bool) -> Option<String> {
    if disabled {
        return None;
    }
    let current = env!("CARGO_PKG_VERSION");
    let was = lock_release(&ws_dir.join("base"))?;
    let delphi_xenia::release_sig::Check::Signed { kid, .. } = status else { return None };
    if !wants_refresh(true, current, &was) {
        return None;
    }
    let name = ws_dir.file_name()?.to_string_lossy().to_string();
    println!("delphi: release {current} is signed ({kid}); refreshing workspace `{name}` from {was}");
    let code = run(home, Some(&name), false, false, false, false, false);
    Some(if code == 0 { format!("delphi: workspace `{name}` is now at release {current}; its release files are ratified") } else { format!("delphi: could not refresh workspace `{name}` (see above); run `delphi update` to retry") })
}

/// Does this workspace ask for signed releases only (`[update] require_signed = true` in `config.toml`)? The live file and the ratified
/// copy are both read and either one asking is enough: adding the line takes effect at once, and taking it out takes effect only when
/// the removal is ratified (`/ratify`), because `[update]` is one of the ratified access blocks (`lock::ACCESS_KEYS`). So the setting
/// can be tightened by an edit and loosened only by the operator.
pub fn config_requires_signed(ws_dir: &Path) -> bool {
    ["config.toml", "local/ratified/config.access.toml"].iter().any(|f| {
        fs::read_to_string(ws_dir.join(f)).ok().and_then(|t| t.parse::<toml::Table>().ok()).and_then(|t| t.get("update")?.get("require_signed")?.as_bool()).unwrap_or(false)
    })
}

/// Is a workspace at release `was` due a refresh by a build of release `current`? Only a signed build refreshes; not when it is
/// already there, and not when the workspace is newer than this binary (the downgrade guard says so on `delphi update`). A
/// development build of the release a workspace grew from is not older than it.
fn wants_refresh(signed: bool, current: &str, was: &str) -> bool {
    let core = |v: &str| crate::selfupdate::parse_version(v).map(|(a, b, c, _)| (a, b, c));
    signed && was != current && core(was) <= core(current)
}

pub fn run(home: &Path, only: Option<&str>, check: bool, allow_downgrade: bool, rollback_instead: bool, review: bool, require_signed: bool) -> i32 {
    // A build whose signature does not hold ratifies nothing, and neither does an unsigned one when a signed release was required.
    if let Some(why) = crate::release::refusal(require_signed) {
        eprintln!("delphi update: refusing: {why}");
        return 1;
    }
    let list = workspaces(home, only);
    if list.is_empty() {
        eprintln!("delphi update: no workspace found in {}{}", home.display(), only.map(|o| format!(" named `{}`", o)).unwrap_or_default());
        return 2;
    }
    let release = env!("CARGO_PKG_VERSION");
    let seed = release_seed();
    let (mut code, mut rolled_back) = (0, 0);
    // The operator-wide Zone 1 snapshot is shared by every workspace.
    let mut targets: Vec<(String, PathBuf, PathBuf, PathBuf)> = vec![("operator".into(), home.join("operator/base"), home.join("operator/core"), home.to_path_buf())];
    for (n, dir) in &list {
        targets.push((n.clone(), dir.join("base"), dir.join("core"), dir.clone()));
    }
    let release_hashes: BTreeMap<String, String> = seed.iter().map(|(l, b)| (l.clone(), hash(b))).collect();
    for (name, base, core, dir) in &targets {
        if !base.join("manifest.lock").exists() {
            continue;
        }
        if rollback_instead {
            match rollback(base) {
                Ok(n) => {
                    rolled_back += 1;
                    println!("{}: rolled back ({} file(s))", name, n);
                    // The restored release is the one that was ratified before the update, so ratify it again.
                    if !review && name != "operator" {
                        let restored: BTreeMap<String, String> = read_lock(&base.join("manifest.lock")).unwrap_or_default();
                        ratify_release(home, dir, &restored);
                    }
                }
                Err(e) => eprintln!("{}: {}", name, e),
            }
            continue;
        }
        // The workspace's own config can ask for signed releases only; a rollback restores a release that was already ratified, so it is not held to it.
        if name != "operator" && config_requires_signed(dir) {
            if let Some(why) = crate::release::refusal_of(&crate::release::status(), true) {
                eprintln!("{}: refusing: {} (`[update] require_signed = true` in this workspace's config.toml)", name, why);
                code = 1;
                continue;
            }
        }
        match merge(base, core, release, &seed, !check, allow_downgrade) {
            Ok(changes) => {
                if changes.is_empty() {
                    println!("{}: already at release {}", name, release);
                } else {
                    println!("{}: {} {} change(s) for release {}", name, if check { "would make" } else { "made" }, changes.len(), release);
                    for c in &changes {
                        println!("{}", describe(c));
                    }
                }
                // Running the update is the operator's approval of what this release ships (006-A6).
                if !check && !review && name != "operator" {
                    let done = ratify_release(home, dir, &release_hashes);
                    if !done.is_empty() {
                        println!("{}: ratified {} file(s) from release {}: {}", name, done.len(), release, done.join(", "));
                    }
                }
            }
            Err(e) => {
                eprintln!("delphi update: {}: {:#}", name, e);
                code = 1;
            }
        }
    }
    if rollback_instead && rolled_back == 0 {
        code = 1; // nothing anywhere to roll back
    }
    if !check && !rollback_instead && code == 0 {
        for (name, dir) in &list {
            let pending = delphi_engine::ratify::list(home, dir).len();
            if pending > 0 {
                println!("{}: {} pending proposal(s). Agents keep running the ratified copies until you review them: `delphi chat`, then /ratify.", name, pending);
            }
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let (base, core) = (t.path().join("base"), t.path().join("core"));
        let mut m = BTreeMap::new();
        for (l, c) in files {
            fs::create_dir_all(base.join(l).parent().unwrap()).unwrap();
            fs::write(base.join(l), c).unwrap();
            m.insert(l.to_string(), hash(c.as_bytes()));
        }
        fs::create_dir_all(&core).unwrap();
        write_lock(&base.join("manifest.lock"), &m, &[("release", "0.1.0".into()), ("signature", "unsigned-dev-build".into())]).unwrap();
        (t, base, core)
    }

    fn seed(files: &[(&str, &str)]) -> Seed {
        files.iter().map(|(l, c)| (l.to_string(), c.as_bytes().to_vec())).collect()
    }

    fn snap(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().strip_prefix(dir).unwrap().to_string_lossy().to_string(), fs::read(e.path()).unwrap())).collect()
    }

    #[test]
    fn the_config_can_require_signed_releases_and_only_ratifying_can_take_it_out() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path();
        assert!(!config_requires_signed(ws), "no config at all");
        fs::create_dir_all(ws.join("local/ratified")).unwrap();
        fs::write(ws.join("config.toml"), "[theme]\nname = \"greek\"\n").unwrap();
        assert!(!config_requires_signed(ws), "a config without the table");
        fs::write(ws.join("config.toml"), "[update]\nrequire_signed = true\n").unwrap();
        assert!(config_requires_signed(ws), "adding the line takes effect at once");
        fs::write(ws.join("local/ratified/config.access.toml"), "[update]\nrequire_signed = true\n").unwrap();
        fs::write(ws.join("config.toml"), "[theme]\nname = \"greek\"\n").unwrap();
        assert!(config_requires_signed(ws), "taking it out of the live file changes nothing while the ratified copy has it");
        fs::write(ws.join("local/ratified/config.access.toml"), "").unwrap();
        assert!(!config_requires_signed(ws), "ratifying the removal does");
        fs::write(ws.join("config.toml"), "[update]\nrequire_signed = \"yes\"\n").unwrap();
        assert!(!config_requires_signed(ws), "only the boolean true counts");
        fs::write(ws.join("config.toml"), "not toml [[[").unwrap();
        assert!(!config_requires_signed(ws), "a broken file does not count either way");
    }

    #[test]
    fn a_workspace_that_requires_signed_releases_refuses_an_unsigned_build_and_changes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = older_workspace(&t);
        fs::write(ws.dir.join("config.toml"), format!("{}\n[update]\nrequire_signed = true\n", fs::read_to_string(ws.dir.join("config.toml")).unwrap())).unwrap();
        assert_eq!(run(&home, Some("w"), false, false, false, false, false), 1, "this checkout is unsigned");
        assert_eq!(fs::read_to_string(ws.dir.join("base/GOVERNANCE.md")).unwrap(), "older", "nothing was refreshed");
        assert_eq!(lock_release(&ws.dir.join("base")).as_deref(), Some("0.0.1"));
        assert_eq!(run(&home, Some("w"), true, false, false, false, false), 1, "--check says so too");
    }

    #[test]
    fn a_rollback_restores_an_already_ratified_release_so_it_is_not_held_to_require_signed() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = older_workspace(&t);
        assert_eq!(run(&home, Some("w"), false, false, false, false, false), 0, "updated before the setting existed");
        fs::write(ws.dir.join("config.toml"), format!("{}\n[update]\nrequire_signed = true\n", fs::read_to_string(ws.dir.join("config.toml")).unwrap())).unwrap();
        assert_eq!(run(&home, Some("w"), false, false, true, false, false), 0, "rollback");
        assert_eq!(fs::read_to_string(ws.dir.join("base/GOVERNANCE.md")).unwrap(), "older");
    }

    #[test]
    fn only_a_signed_build_refreshes_and_only_forward() {
        assert!(wants_refresh(true, "0.2.8", "0.2.7"));
        assert!(wants_refresh(true, "0.2.8-dev.gabc1234", "0.2.8-dev.gdef5678"), "another build of the same release");
        assert!(wants_refresh(true, "0.2.8", "0.2.8-dev.gabc1234"), "the release a development build grew into");
        assert!(!wants_refresh(true, "0.2.8", "0.2.8"), "already there");
        assert!(!wants_refresh(true, "0.2.7", "0.2.8"), "the workspace is newer than this binary");
        assert!(!wants_refresh(false, "0.2.8", "0.2.7"), "an unsigned build leaves it to `delphi update`");
    }

    #[test]
    fn an_unsigned_checkout_never_refreshes_by_itself_and_a_workspace_with_no_lock_is_left_alone() {
        let (t, _base, _core) = setup(&[("a.md", "1")]);
        assert_eq!(auto_refresh(t.path(), t.path()), None, "this build is unsigned");
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(auto_refresh(empty.path(), empty.path()), None, "no base/manifest.lock: not a workspace");
    }

    #[test]
    fn untouched_files_fast_forward_new_ones_arrive_and_dropped_ones_leave() {
        let (_t, base, core) = setup(&[("GOVERNANCE.md", "v1"), ("agents/a/AGENT.md", "a1"), ("old.md", "gone")]);
        let new = seed(&[("GOVERNANCE.md", "v2"), ("agents/a/AGENT.md", "a1"), ("agents/b/AGENT.md", "b1")]);
        let c = merge(&base, &core, "0.2.0", &new, true, false).unwrap();
        let actions: BTreeMap<&str, &Action> = c.iter().map(|c| (c.logical.as_str(), &c.action)).collect();
        assert_eq!((actions["GOVERNANCE.md"], actions["agents/b/AGENT.md"], actions["old.md"]), (&Action::Updated, &Action::Added, &Action::Removed));
        assert_eq!(fs::read_to_string(base.join("GOVERNANCE.md")).unwrap(), "v2");
        assert!(base.join("agents/b/AGENT.md").exists() && !base.join("old.md").exists());
        let lock = read_lock(&base.join("manifest.lock")).unwrap();
        assert_eq!(lock["GOVERNANCE.md"], hash(b"v2"));
        assert!(!lock.contains_key("old.md") && lock.contains_key("agents/b/AGENT.md"));
        assert_eq!(lock_release(&base).as_deref(), Some("0.2.0"));
        // Running it again changes nothing.
        assert!(merge(&base, &core, "0.2.0", &new, true, false).unwrap().is_empty());
    }

    #[test]
    fn a_customized_file_is_never_overwritten_and_gets_an_upstream_copy_beside_it() {
        let (_t, base, core) = setup(&[("agents/a/AGENT.md", "a1")]);
        fs::create_dir_all(core.join("agents/a")).unwrap();
        fs::write(core.join("agents/a/AGENT.md"), "my customization").unwrap();
        let new = seed(&[("agents/a/AGENT.md", "a2")]);
        let c = merge(&base, &core, "0.2.0", &new, true, false).unwrap();
        let up = core.join("agents/a/AGENT.md.upstream-v0.2.0");
        assert_eq!(c[0].action, Action::Upstream(up.clone()));
        assert_eq!(fs::read_to_string(core.join("agents/a/AGENT.md")).unwrap(), "my customization");
        assert_eq!(fs::read_to_string(&up).unwrap(), "a2");
        assert_eq!(fs::read_to_string(base.join("agents/a/AGENT.md")).unwrap(), "a2", "the pristine ancestor advances");
        let logged = fs::read_to_string(base.parent().unwrap().join("update-conflicts.jsonl")).unwrap();
        assert!(logged.contains("agents/a/AGENT.md") && logged.contains("0.2.0"), "a set-aside file is recorded as evidence for diff3: {}", logged);
        // An edit made directly in base/ is kept too, with the manifest left alone so the next update still sees it.
        let (_t2, base2, core2) = setup(&[("x.md", "x1")]);
        fs::write(base2.join("x.md"), "edited in place").unwrap();
        let c = merge(&base2, &core2, "0.2.0", &seed(&[("x.md", "x2")]), true, false).unwrap();
        assert!(matches!(c[0].action, Action::Upstream(_)));
        assert_eq!(fs::read_to_string(base2.join("x.md")).unwrap(), "edited in place");
        assert_eq!(read_lock(&base2.join("manifest.lock")).unwrap()["x.md"], hash(b"x1"));
    }

    #[test]
    fn check_mode_writes_nothing_and_rollback_restores_the_previous_release_exactly() {
        let (_t, base, core) = setup(&[("GOVERNANCE.md", "v1"), ("old.md", "gone")]);
        let new = seed(&[("GOVERNANCE.md", "v2"), ("fresh.md", "f")]);
        let before = snap(&base);
        let planned = merge(&base, &core, "0.2.0", &new, false, false).unwrap();
        assert_eq!(planned.len(), 3);
        assert_eq!(snap(&base), before, "--check changes nothing");
        assert!(!base.with_file_name("base.prev").exists());
        merge(&base, &core, "0.2.0", &new, true, false).unwrap();
        assert_ne!(snap(&base), before);
        assert_eq!(rollback(&base).unwrap(), 3);
        assert_eq!(snap(&base), before, "byte for byte");
        assert!(rollback(&base).is_err(), "only one step back");
    }

    #[test]
    fn a_workspace_is_not_downgraded_by_an_older_binary() {
        let (_t, base, core) = setup(&[("a.md", "1")]);
        merge(&base, &core, "0.3.0", &seed(&[("a.md", "2")]), true, false).unwrap();
        let err = merge(&base, &core, "0.2.0", &seed(&[("a.md", "1")]), true, false).unwrap_err().to_string();
        assert!(err.contains("downgrade"), "{}", err);
        assert_eq!(fs::read_to_string(base.join("a.md")).unwrap(), "2");
        assert!(merge(&base, &core, "0.2.0", &seed(&[("a.md", "1")]), true, true).is_ok());
    }

    #[test]
    fn a_dev_build_updates_the_workspace_of_the_release_it_grew_from() {
        let (_t, base, core) = setup(&[("a.md", "1")]);
        merge(&base, &core, "0.3.0", &seed(&[("a.md", "2")]), true, false).unwrap();
        merge(&base, &core, "0.3.0-dev.gabc1234", &seed(&[("a.md", "3")]), true, false).unwrap();
        assert_eq!(fs::read_to_string(base.join("a.md")).unwrap(), "3");
    }

    #[test]
    fn zone_three_is_never_touched() {
        let t = tempfile::tempdir().unwrap();
        let (home, proj) = (t.path().join("home"), t.path().join("proj"));
        fs::create_dir_all(&proj).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&proj).status().unwrap().success());
        let ws = crate::home::init(&crate::home::InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![proj], theme: "greek".into() }).unwrap();
        fs::write(ws.dir.join("local/memory/agents/builder/lessons.md"), "canary lesson").unwrap();
        fs::create_dir_all(ws.dir.join("local/missions/m1")).unwrap();
        fs::write(ws.dir.join("local/missions/m1/notes.md"), "canary mission").unwrap();
        let zone3 = |d: &Path| (snap(&d.join("local/memory")), snap(&d.join("local/missions")), snap(&d.join("team")), fs::read(d.join("config.toml")).unwrap());
        let before = zone3(&ws.dir);
        // Pretend the workspace was installed from an older release: change a lock entry, so the seed differs.
        let lock_path = ws.dir.join("base/manifest.lock");
        let mut lock = read_lock(&lock_path).unwrap();
        lock.insert("GOVERNANCE.md".into(), hash(b"older"));
        fs::write(ws.dir.join("base/GOVERNANCE.md"), "older").unwrap();
        write_lock(&lock_path, &lock, &[("release", "0.0.1".into()), ("signature", "unsigned-dev-build".into())]).unwrap();
        // ...and ratified under that older text, as it would have been.
        fs::write(ws.dir.join("local/ratified/GOVERNANCE.md"), "older").unwrap();
        let rl_path = ws.dir.join("local/ratified.lock");
        let mut rl = read_lock(&rl_path).unwrap();
        rl.insert("GOVERNANCE.md".into(), hash(b"older"));
        write_lock(&rl_path, &rl, &[("release", "0.0.1".into()), ("ratified_by", "release".into())]).unwrap();
        let pending_before: Vec<String> = delphi_engine::ratify::list(&home, &ws.dir).into_iter().map(|p| p.id).collect();
        assert!(!pending_before.iter().any(|p| p.contains("GOVERNANCE")), "{:?}", pending_before);
        assert_eq!(run(&home, Some("w"), false, false, false, false, false), 0);
        assert_eq!(zone3(&ws.dir), before, "Zone 2 and 3 are byte-identical after an update");
        assert_ne!(fs::read_to_string(ws.dir.join("base/GOVERNANCE.md")).unwrap(), "older", "Zone 1 was refreshed");
        // Running the update ratified the constitution as shipped: no proposal, and the ratified copy is the release's.
        let pending = delphi_engine::ratify::list(&home, &ws.dir);
        assert!(!pending.iter().any(|p| p.logical == "GOVERNANCE.md"), "{:?}", pending.iter().map(|p| &p.id).collect::<Vec<_>>());
        let shipped = fs::read_to_string(ws.dir.join("base/GOVERNANCE.md")).unwrap();
        assert_eq!(fs::read_to_string(ws.dir.join("local/ratified/GOVERNANCE.md")).unwrap(), shipped);
        assert_eq!(run(&home, Some("w"), false, false, true, false, false), 0, "rollback");
        assert_eq!(fs::read_to_string(ws.dir.join("base/GOVERNANCE.md")).unwrap(), "older");
    }

    /// A workspace installed from an older release, with the older constitution ratified.
    fn older_workspace(t: &tempfile::TempDir) -> (PathBuf, crate::home::Workspace) {
        let (home, proj) = (t.path().join("home"), t.path().join("proj"));
        fs::create_dir_all(&proj).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&proj).status().unwrap().success());
        let ws = crate::home::init(&crate::home::InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![proj], theme: "greek".into() }).unwrap();
        let lock_path = ws.dir.join("base/manifest.lock");
        let mut lock = read_lock(&lock_path).unwrap();
        lock.insert("GOVERNANCE.md".into(), hash(b"older"));
        fs::write(ws.dir.join("base/GOVERNANCE.md"), "older").unwrap();
        write_lock(&lock_path, &lock, &[("release", "0.0.1".into()), ("signature", "unsigned-dev-build".into())]).unwrap();
        fs::write(ws.dir.join("local/ratified/GOVERNANCE.md"), "older").unwrap();
        let rl_path = ws.dir.join("local/ratified.lock");
        let mut rl = read_lock(&rl_path).unwrap();
        rl.insert("GOVERNANCE.md".into(), hash(b"older"));
        write_lock(&rl_path, &rl, &[("release", "0.0.1".into()), ("ratified_by", "release".into())]).unwrap();
        (home, ws)
    }

    #[test]
    fn review_ratifies_nothing_and_leaves_the_release_pending() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = older_workspace(&t);
        assert_eq!(run(&home, Some("w"), false, false, false, true, false), 0);
        let pending = delphi_engine::ratify::list(&home, &ws.dir);
        assert!(pending.iter().any(|p| p.logical == "GOVERNANCE.md"));
        assert_eq!(fs::read_to_string(ws.dir.join("local/ratified/GOVERNANCE.md")).unwrap(), "older", "the ratified copy still governs");
    }

    #[test]
    fn a_customized_file_and_the_operators_own_edits_are_not_ratified_by_an_update() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = older_workspace(&t);
        // The operator customized the constitution in core/ and wrote a new file of their own in team/.
        fs::write(ws.dir.join("core/GOVERNANCE.md"), "my edit").unwrap();
        fs::create_dir_all(ws.dir.join("team")).unwrap();
        fs::write(ws.dir.join("team/REVIEW.md"), "team rubric").unwrap();
        assert_eq!(run(&home, Some("w"), false, false, false, false, false), 0);
        let pending: Vec<String> = delphi_engine::ratify::list(&home, &ws.dir).into_iter().map(|p| p.logical).collect();
        assert!(pending.contains(&"GOVERNANCE.md".to_string()), "{:?}", pending);
        assert!(pending.contains(&"REVIEW.md".to_string()), "{:?}", pending);
        assert_eq!(fs::read_to_string(ws.dir.join("local/ratified/GOVERNANCE.md")).unwrap(), "older");
    }

    #[test]
    fn a_signed_build_refreshes_an_older_workspace_on_its_first_start_ratifies_the_release_and_does_it_once() {
        use delphi_xenia::release_sig::Check;
        let signed = Check::Signed { kid: "did:key:zmaintainers".into(), signed_at: "2026-10-26T12:00:00Z".into() };
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = older_workspace(&t);
        // The operator customized the constitution and wrote a file of their own: the refresh leaves both pending, as `delphi update` does.
        fs::write(ws.dir.join("core/agents-note.md"), "mine").unwrap();
        let said = auto_refresh_with(&home, &ws.dir, &signed, false).expect("an older workspace is refreshed");
        assert!(said.contains("now at release") && said.contains("ratified"), "{said}");
        let shipped = fs::read_to_string(ws.dir.join("base/GOVERNANCE.md")).unwrap();
        assert_ne!(shipped, "older");
        assert_eq!(fs::read_to_string(ws.dir.join("local/ratified/GOVERNANCE.md")).unwrap(), shipped, "the release's file is ratified without anyone being asked");
        assert_eq!(lock_release(&ws.dir.join("base")).as_deref(), Some(env!("CARGO_PKG_VERSION")));
        assert_eq!(auto_refresh_with(&home, &ws.dir, &signed, false), None, "the second start finds nothing to do");
    }

    #[test]
    fn a_customized_file_is_still_left_for_the_operator_by_a_start_time_refresh() {
        use delphi_xenia::release_sig::Check;
        let signed = Check::Signed { kid: "did:key:zmaintainers".into(), signed_at: "2026-10-26T12:00:00Z".into() };
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = older_workspace(&t);
        fs::write(ws.dir.join("core/GOVERNANCE.md"), "my edit").unwrap();
        fs::create_dir_all(ws.dir.join("team")).unwrap();
        fs::write(ws.dir.join("team/REVIEW.md"), "team rubric").unwrap();
        auto_refresh_with(&home, &ws.dir, &signed, false).expect("refreshed");
        let pending: Vec<String> = delphi_engine::ratify::list(&home, &ws.dir).into_iter().map(|p| p.logical).collect();
        assert!(pending.contains(&"GOVERNANCE.md".to_string()) && pending.contains(&"REVIEW.md".to_string()), "{pending:?}");
        assert_eq!(fs::read_to_string(ws.dir.join("local/ratified/GOVERNANCE.md")).unwrap(), "older", "the customized constitution keeps its ratified copy");
        assert_eq!(fs::read_to_string(ws.dir.join("core/GOVERNANCE.md")).unwrap(), "my edit", "and the operator's file is untouched");
    }

    #[test]
    fn nothing_refreshes_for_an_unsigned_or_invalid_build_or_when_the_operator_turned_it_off() {
        use delphi_xenia::release_sig::Check;
        let signed = Check::Signed { kid: "did:key:zmaintainers".into(), signed_at: "2026-10-26T12:00:00Z".into() };
        for (status, disabled) in [(Check::Unsigned, false), (Check::Invalid("tampered".into()), false), (signed, true)] {
            let t = tempfile::tempdir().unwrap();
            let (home, ws) = older_workspace(&t);
            assert_eq!(auto_refresh_with(&home, &ws.dir, &status, disabled), None, "{status:?} {disabled}");
            assert_eq!(fs::read_to_string(ws.dir.join("base/GOVERNANCE.md")).unwrap(), "older", "the workspace is untouched");
            assert_eq!(lock_release(&ws.dir.join("base")).as_deref(), Some("0.0.1"));
        }
    }

    #[test]
    fn check_mode_ratifies_nothing() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = older_workspace(&t);
        assert_eq!(run(&home, Some("w"), true, false, false, false, false), 0);
        assert_eq!(fs::read_to_string(ws.dir.join("local/ratified/GOVERNANCE.md")).unwrap(), "older");
    }

    // `specs/158` §3.2 item 2 and §6 (S2): the administrator's manifest as the previous release shipped it, before the narrowing.
    const ADMIN: &str = "agents/administrator/AGENT.md";

    fn admin_previous() -> String {
        let shipped = include_str!("../../../agents/administrator/AGENT.md");
        assert!(shipped.contains("\n  write: []\n"), "this release ships the narrowed manifest");
        shipped.replace("\n  write: []\n", "\n  write: [\"missions/**/roadmap.md\", \"missions/**/councils/**\"]\n")
    }

    /// A workspace installed from the previous release: its release snapshot, ratified copy and both lock entries hold the
    /// administrator manifest before the narrowing, ratified by that release.
    fn previous_admin_workspace(t: &tempfile::TempDir) -> (PathBuf, crate::home::Workspace) {
        previous_workspace(t, ADMIN, &admin_previous())
    }

    /// A workspace installed from the previous release, whose snapshot, ratified copy and both lock entries hold `old` at `logical`.
    fn previous_workspace(t: &tempfile::TempDir, logical: &str, old: &str) -> (PathBuf, crate::home::Workspace) {
        let (home, proj) = (t.path().join("home"), t.path().join("proj"));
        fs::create_dir_all(&proj).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&proj).status().unwrap().success());
        let ws = crate::home::init(&crate::home::InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![proj], theme: "greek".into() }).unwrap();
        let lock_path = ws.dir.join("base/manifest.lock");
        let mut lock = read_lock(&lock_path).unwrap();
        lock.insert(logical.into(), hash(old.as_bytes()));
        fs::write(ws.dir.join("base").join(logical), old).unwrap();
        write_lock(&lock_path, &lock, &[("release", "0.0.1".into()), ("signature", "unsigned-dev-build".into())]).unwrap();
        fs::write(ws.dir.join("local/ratified").join(logical), old).unwrap();
        let rl_path = ws.dir.join("local/ratified.lock");
        let mut rl = read_lock(&rl_path).unwrap();
        rl.insert(logical.into(), hash(old.as_bytes()));
        write_lock(&rl_path, &rl, &[("release", "0.0.1".into()), ("ratified_by", "release".into())]).unwrap();
        (home, ws)
    }

    /// The administrator manifest the daemon serves, its ratified copy, and the workspace lock (entry and `ratified_by`).
    fn admin_state(home: &Path, ws: &crate::home::Workspace) -> (Vec<String>, String, Option<String>, Option<String>) {
        let served = delphi_engine::workspace::WorkspacePaths { home: home.to_path_buf(), dir: ws.dir.clone() }.load_manifest("administrator").unwrap().write;
        let copy = fs::read_to_string(ws.dir.join("local/ratified").join(ADMIN)).unwrap();
        let lock = delphi_core::lock::read(&ws.dir.join("local/ratified.lock")).unwrap();
        (served, copy, lock.files.get(ADMIN).cloned(), lock.meta.get("ratified_by").and_then(|v| v.as_str()).map(String::from))
    }

    fn admin_pending(home: &Path, ws: &crate::home::Workspace) -> Option<delphi_engine::ratify::Proposal> {
        delphi_engine::ratify::list(home, &ws.dir).into_iter().find(|p| p.logical == ADMIN)
    }

    #[test]
    fn spec_158_an_update_serves_the_narrowed_administrator_as_approved_with_no_card_and_a_seats_edit_stays_a_draft() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = previous_admin_workspace(&t);
        let old = admin_previous();
        assert_eq!(admin_state(&home, &ws).0, ["missions/**/roadmap.md", "missions/**/councils/**"]);
        assert_eq!(run(&home, Some("w"), false, false, false, false, false), 0);
        let shipped = include_str!("../../../agents/administrator/AGENT.md");
        let (served, copy, entry, by) = admin_state(&home, &ws);
        assert!(served.is_empty(), "the narrowed manifest is served: {served:?}");
        assert_eq!((copy.as_str(), entry.as_deref(), by.as_deref()), (shipped, Some(hash(shipped.as_bytes())).as_deref(), Some("release")));
        assert!(admin_pending(&home, &ws).is_none(), "no card: the update is the approval");
        // A seat's unmerged edit to the manifest is a draft: it is pending, and the approved copy is what is served.
        fs::create_dir_all(ws.dir.join("core/agents/administrator")).unwrap();
        fs::write(ws.dir.join("core").join(ADMIN), &old).unwrap();
        assert!(admin_pending(&home, &ws).is_some());
        assert!(admin_state(&home, &ws).0.is_empty());
    }

    #[test]
    fn spec_158_an_update_leaves_a_customized_administrator_as_it_was_with_no_new_record() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = previous_admin_workspace(&t);
        let old = admin_previous();
        let mine = old.replace("max_turn_budget: 30", "max_turn_budget: 31");
        fs::create_dir_all(ws.dir.join("core/agents/administrator")).unwrap();
        fs::write(ws.dir.join("core").join(ADMIN), &mine).unwrap();
        let before = admin_state(&home, &ws);
        assert_eq!(run(&home, Some("w"), false, false, false, false, false), 0);
        assert_eq!(fs::read_to_string(ws.dir.join("core").join(ADMIN)).unwrap(), mine, "the customization is kept");
        assert_eq!(admin_state(&home, &ws), before, "the approved copy and its lock record are unchanged");
        assert_eq!(before.2.as_deref(), Some(hash(old.as_bytes())).as_deref());
    }

    #[test]
    fn spec_158_under_review_the_previous_administrator_is_served_until_an_approval_and_a_denial_changes_nothing() {
        // Pending, then denied: the previous approved copy and its lock record are unchanged throughout. (A pending
        // proposal has no expiry in this build: unanswered is the pending case.)
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = previous_admin_workspace(&t);
        let before = admin_state(&home, &ws);
        assert_eq!(run(&home, Some("w"), false, false, false, true, false), 0);
        assert_eq!(admin_state(&home, &ws), before, "pending under --review");
        let p = admin_pending(&home, &ws).expect("the release's manifest waits for the operator");
        delphi_engine::ratify::reject(&home, &ws.dir, &p.id, p.live_blake3.as_deref().unwrap()).unwrap();
        assert_eq!(admin_state(&home, &ws), before, "a denial leaves the approved manifest and its record");
        // Approved through the review: the narrowed manifest is served, with a matching entry in a lock ratified by the release.
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = previous_admin_workspace(&t);
        assert_eq!(run(&home, Some("w"), false, false, false, true, false), 0);
        let p = admin_pending(&home, &ws).unwrap();
        delphi_engine::ratify::apply(&home, &ws.dir, &p.id, p.live_blake3.as_deref().unwrap()).unwrap();
        let shipped = include_str!("../../../agents/administrator/AGENT.md");
        let (served, copy, entry, by) = admin_state(&home, &ws);
        assert!(served.is_empty());
        assert_eq!((copy.as_str(), entry.as_deref(), by.as_deref()), (shipped, Some(hash(shipped.as_bytes())).as_deref(), Some("release")));
    }

    // `specs/158` §10 item 4 (erratum E3): the messenger's manifest as the previous release shipped it, before its tier rose.
    const MESSENGER: &str = "agents/messenger/AGENT.md";

    fn messenger_previous() -> String {
        let shipped = include_str!("../../../agents/messenger/AGENT.md");
        assert!(shipped.contains("\ndefault_tier: workhorse\n"), "this release ships the raised manifest");
        shipped.replace("\ndefault_tier: workhorse\n", "\ndefault_tier: fast\n")
    }

    /// The tier the served messenger manifest starts on, its ratified copy, and the workspace lock (entry and `ratified_by`).
    fn messenger_state(home: &Path, ws: &crate::home::Workspace) -> (String, String, Option<String>, Option<String>) {
        let served = delphi_engine::workspace::WorkspacePaths { home: home.to_path_buf(), dir: ws.dir.clone() }.load_manifest("messenger").unwrap().tier().to_string();
        let copy = fs::read_to_string(ws.dir.join("local/ratified").join(MESSENGER)).unwrap();
        let lock = delphi_core::lock::read(&ws.dir.join("local/ratified.lock")).unwrap();
        (served, copy, lock.files.get(MESSENGER).cloned(), lock.meta.get("ratified_by").and_then(|v| v.as_str()).map(String::from))
    }

    fn messenger_pending(home: &Path, ws: &crate::home::Workspace) -> Option<delphi_engine::ratify::Proposal> {
        delphi_engine::ratify::list(home, &ws.dir).into_iter().find(|p| p.logical == MESSENGER)
    }

    #[test]
    fn spec_158_e3_an_update_serves_the_workhorse_messenger_as_approved_with_no_card() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = previous_workspace(&t, MESSENGER, &messenger_previous());
        assert_eq!(messenger_state(&home, &ws).0, "fast");
        assert_eq!(run(&home, Some("w"), false, false, false, false, false), 0);
        let shipped = include_str!("../../../agents/messenger/AGENT.md");
        let (served, copy, entry, by) = messenger_state(&home, &ws);
        assert_eq!(served, "workhorse", "the raised manifest is served");
        assert_eq!((copy.as_str(), entry.as_deref(), by.as_deref()), (shipped, Some(hash(shipped.as_bytes())).as_deref(), Some("release")));
        assert!(messenger_pending(&home, &ws).is_none(), "no card: the update is the approval");
    }

    #[test]
    fn spec_158_e3_an_update_leaves_a_customized_messenger_as_it_was_with_no_new_record() {
        let t = tempfile::tempdir().unwrap();
        let old = messenger_previous();
        let (home, ws) = previous_workspace(&t, MESSENGER, &old);
        let mine = old.replace("max_turn_budget: 15", "max_turn_budget: 16");
        assert_ne!(mine, old);
        fs::create_dir_all(ws.dir.join("core/agents/messenger")).unwrap();
        fs::write(ws.dir.join("core").join(MESSENGER), &mine).unwrap();
        let before = messenger_state(&home, &ws);
        assert_eq!(run(&home, Some("w"), false, false, false, false, false), 0);
        assert_eq!(fs::read_to_string(ws.dir.join("core").join(MESSENGER)).unwrap(), mine, "the customization is kept");
        assert_eq!(messenger_state(&home, &ws), before, "the approved copy and its lock record are unchanged");
        assert_eq!((before.0.as_str(), before.2.as_deref()), ("fast", Some(hash(old.as_bytes())).as_deref()));
    }

    #[test]
    fn spec_158_e3_under_review_the_previous_messenger_is_served_until_an_approval_and_a_denial_changes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = previous_workspace(&t, MESSENGER, &messenger_previous());
        let before = messenger_state(&home, &ws);
        assert_eq!(run(&home, Some("w"), false, false, false, true, false), 0);
        assert_eq!(messenger_state(&home, &ws), before, "pending under --review: the fast messenger is still served");
        let p = messenger_pending(&home, &ws).expect("the release's manifest waits for the operator");
        delphi_engine::ratify::reject(&home, &ws.dir, &p.id, p.live_blake3.as_deref().unwrap()).unwrap();
        assert_eq!(messenger_state(&home, &ws), before, "a denial leaves the approved manifest and its record");
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = previous_workspace(&t, MESSENGER, &messenger_previous());
        assert_eq!(run(&home, Some("w"), false, false, false, true, false), 0);
        let p = messenger_pending(&home, &ws).unwrap();
        delphi_engine::ratify::apply(&home, &ws.dir, &p.id, p.live_blake3.as_deref().unwrap()).unwrap();
        let shipped = include_str!("../../../agents/messenger/AGENT.md");
        let (served, copy, entry, by) = messenger_state(&home, &ws);
        assert_eq!(served, "workhorse");
        assert_eq!((copy.as_str(), entry.as_deref(), by.as_deref()), (shipped, Some(hash(shipped.as_bytes())).as_deref(), Some("release")));
    }
}
