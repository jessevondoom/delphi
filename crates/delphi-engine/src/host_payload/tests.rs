use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};

const L: Limits = Limits { entries: 64, bytes: 64 * 1024 };
const REL: &str = "plug/delphi";

fn src() -> Source {
    Source { path: "owner/repo".into(), git_ref: "stable".into(), tree_sha256: "t".into() }
}
fn src_b() -> Source {
    Source { path: "owner/repo".into(), git_ref: "stable".into(), tree_sha256: "t2".into() }
}
fn item<'a>(path: &'a str, bytes: &'a [u8]) -> dm::Item<'a> {
    dm::Item { path, bytes, mode: 0o644 }
}
fn sha(b: &[u8]) -> String {
    dm::sha256(b)
}

/// A data directory and a home folder whose plugin folder (`plug/delphi`) holds a verified old payload (`a`, `d/b`, `c`).
struct Fixture {
    data: tempfile::TempDir,
    _home: tempfile::TempDir,
    root: Root,
    real: PathBuf,
}

fn baseline() -> Fixture {
    let (data, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let real = std::fs::canonicalize(home.path()).unwrap().join(REL);
    std::fs::create_dir_all(&real).unwrap();
    dm::deliver(data.path(), "h", &real, src(), &[item("a", b"old a"), item("d/b", b"old b"), item("c", b"old c")]).unwrap();
    let root = Root { base: home.path().to_path_buf(), rel: PathBuf::from(REL) };
    Fixture { data, _home: home, root, real }
}

impl Fixture {
    fn prepare(&self, expected: &[(&str, &str)], limits: Limits) -> Result<Prepared, Stop> {
        prepare(self.data.path(), "h", &self.root, expected, limits)
    }
    fn list_path(&self) -> PathBuf {
        dm::manifest_path(self.data.path(), "h", &self.real).with_file_name(LIST)
    }
}

/// Spec 074-A1 (b) Tests: the host replaces an edited file with the exact release bytes; the edit is reported with its copy.
#[test]
fn an_edit_the_host_replaces_with_the_exact_release_bytes_is_reported_with_its_copy() {
    let f = baseline();
    std::fs::write(f.real.join("a"), b"my edit").unwrap();
    let (na, nb) = (sha(b"new a"), sha(b"new b"));
    let expected = [("a", na.as_str()), ("d/b", nb.as_str())];
    let mut prep = f.prepare(&expected, L).unwrap();
    assert!(prep.has_baseline());
    assert_eq!(prep.conflicts.len(), 1);
    // the copy is durable before the host command runs, owner-only, and listed beside the manifest
    let copy = prep.conflicts[0].copy.clone();
    assert_eq!(std::fs::read(&copy).unwrap(), b"my edit");
    assert_eq!(std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(f.list_path().exists());
    prep.refresh(&expected, L).unwrap();
    assert_eq!(prep.conflicts.len(), 1, "a refresh with nothing changed saves nothing twice");
    // the host writes the release's exact bytes over the edit
    std::fs::write(f.real.join("a"), b"new a").unwrap();
    let r = finish(prep, &expected, src(), L);
    assert_eq!(r.outcome, Outcome::Published);
    assert!(r.settled());
    assert_eq!(r.conflicts.len(), 1, "the edit is reported from the snapshot, though the final file is the release's");
    assert_eq!((r.conflicts[0].0.path.as_str(), r.conflicts[0].1), ("a", After::ReplacedWithRelease));
    assert_eq!(std::fs::read(&r.conflicts[0].0.copy).unwrap(), b"my edit", "the copy keeps the edit");
    let lines = r.lines().join("\n");
    assert!(lines.contains("changed before this update: a") && lines.contains(&copy.display().to_string()), "{lines}");
    assert!(!lines.contains("repair:"), "{lines}");
    let m = r.manifest.as_ref().expect("a new verified manifest");
    assert!(m.files.iter().any(|p| p.path == "a" && p.sha256 == na && p.source.is_none()));
    assert_eq!(&dm::authority(f.data.path(), "h", &f.real).unwrap(), m);
    assert!(f.list_path().exists(), "the list stays until the caller has shown the report");
    r.ack().expect("settled, with a list").clear().unwrap();
    assert!(!f.list_path().exists(), "the list is cleared once the report was shown");
    assert!(copy.exists(), "the copies stay");
}

#[test]
fn every_fate_of_an_edit_is_reported_and_only_release_or_old_verified_bytes_enter_the_manifest() {
    let f = baseline();
    std::fs::write(f.real.join("a"), b"edit a").unwrap();
    std::fs::write(f.real.join("d/b"), b"edit b").unwrap();
    std::fs::write(f.real.join("c"), b"edit c").unwrap();
    std::fs::write(f.real.join("mine"), b"unlisted").unwrap();
    let (ne, nb) = (sha(b"new e"), sha(b"new b"));
    let expected = [("e", ne.as_str()), ("d/b", nb.as_str())];
    let prep = f.prepare(&expected, L).unwrap();
    let paths: Vec<_> = prep.conflicts.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["a", "c", "d/b", "mine"], "an edit, and a file the old manifest does not list, are both copied");
    // the host keeps `a`, overwrites `d/b` with other bytes, removes `c`, adds the release's `e`, and leaves `mine`
    std::fs::write(f.real.join("d/b"), b"host other").unwrap();
    std::fs::remove_file(f.real.join("c")).unwrap();
    std::fs::write(f.real.join("e"), b"new e").unwrap();
    let r = finish(prep, &expected, src(), L);
    let fates: BTreeMap<_, _> = r.conflicts.iter().map(|(c, a)| (c.path.as_str(), *a)).collect();
    assert_eq!(fates["a"], After::Kept);
    assert_eq!(fates["d/b"], After::Replaced);
    assert_eq!(fates["c"], After::Gone);
    assert_eq!(fates["mine"], After::Kept);
    let m = r.manifest.as_ref().unwrap();
    let listed: Vec<_> = m.files.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(listed, ["e"], "only the release's bytes (and old verified bytes) are delivery inputs");
    assert_eq!(r.unlisted, ["a", "d/b", "mine"]);
    // Review round 2, P2 9: kept files are listed only; no command is printed
    assert!(r.lines().iter().any(|l| l.starts_with("kept: mine")));
    assert!(r.lines().iter().all(|l| !l.contains("rm ")), "{:?}", r.lines());
}

#[test]
fn an_update_that_changed_nothing_keeps_the_old_verified_files_removable() {
    let f = baseline();
    let prep = f.prepare(&[], L).unwrap();
    assert!(prep.conflicts.is_empty());
    let r = finish(prep, &[], src(), L);
    let m = r.manifest.unwrap();
    assert_eq!(m.files.len(), 3, "no removal capability is lost when the host published nothing new");
    assert!(m.files.iter().all(|p| p.source.is_none()), "same source: no separate provenance");
    assert_eq!(dm::removable(&m, &f.real).len(), 3);
}

/// Review of #1290, P2 10: old verified bytes keep their provenance when the source changes; they are never credited to the new one.
#[test]
fn a_source_change_keeps_old_entries_under_their_original_provenance() {
    let f = baseline();
    let na = sha(b"new a");
    let expected = [("a", na.as_str())];
    let prep = f.prepare(&expected, L).unwrap();
    std::fs::write(f.real.join("a"), b"new a").unwrap();
    let r = finish(prep, &expected, src_b(), L);
    let m = r.manifest.unwrap();
    assert_eq!(m.source, src_b());
    let by: BTreeMap<_, _> = m.files.iter().map(|p| (p.path.as_str(), p)).collect();
    assert_eq!(by["a"].source, None, "the release's bytes are the new source's");
    for old in ["c", "d/b"] {
        assert_eq!(by[old].source.as_ref(), Some(&src()), "{old} stays under the source it was verified from");
    }
    // a second update under the same new source carries them forward again, still under the old provenance
    let prep = f.prepare(&expected, L).unwrap();
    let m2 = finish(prep, &expected, src_b(), L).manifest.unwrap();
    assert_eq!(m2.files.iter().find(|p| p.path == "c").unwrap().source.as_ref(), Some(&src()));
}

/// Spec 074-A1 (b) Tests: a symlink in the tree is skipped (and listed), never followed or copied.
#[test]
fn a_symlink_in_the_tree_is_skipped_and_listed_never_followed_or_copied() {
    let f = baseline();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("secret"), b"outside").unwrap();
    symlink(outside.path().join("secret"), f.real.join("link-file")).unwrap();
    symlink(outside.path(), f.real.join("d/link-dir")).unwrap();
    let prep = f.prepare(&[], L).unwrap();
    assert!(prep.conflicts.is_empty(), "a link is not an edit to copy: {:?}", prep.conflicts);
    let r = finish(prep, &[], src(), L);
    let skipped: Vec<_> = r.skipped.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(skipped, ["d/link-dir", "link-file"]);
    assert!(r.skipped.iter().all(|(_, why)| why.contains("link")));
    assert!(r.manifest.as_ref().unwrap().files.iter().all(|p| !p.path.contains("link")));
    assert!(r.lines().iter().any(|l| l == "skipped: link-file (a link; not followed)"));
}

/// Review of #1290, P2 2: a link in the path from the trusted base to the plugin folder is never followed: the snapshot refuses
/// before the host command, and a folder the host turned into a link is never published.
#[test]
fn a_link_on_the_way_to_the_plugin_folder_is_refused_before_and_after_the_host_command() {
    // before: `plug` is a link to a folder holding a `delphi` folder
    let (data, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(elsewhere.path().join("delphi")).unwrap();
    symlink(elsewhere.path(), home.path().join("plug")).unwrap();
    let root = Root { base: home.path().to_path_buf(), rel: PathBuf::from(REL) };
    assert!(matches!(prepare(data.path(), "h", &root, &[], L), Err(Stop::Incomplete(_))));
    // after: the host replaces the verified folder with a link to a folder holding the release's bytes
    let f = baseline();
    let before = std::fs::read(dm::manifest_path(f.data.path(), "h", &f.real)).unwrap();
    let na = sha(b"new a");
    let expected = [("a", na.as_str())];
    let prep = f.prepare(&expected, L).unwrap();
    let swap = tempfile::tempdir().unwrap();
    std::fs::write(swap.path().join("a"), b"new a").unwrap();
    std::fs::remove_dir_all(&f.real).unwrap();
    symlink(swap.path(), &f.real).unwrap();
    let r = finish(prep, &expected, src(), L);
    assert_eq!(r.outcome, Outcome::NotPublished);
    assert!(!r.settled() && r.manifest.is_none());
    assert!(r.lines().iter().any(|l| l.starts_with("repair: delphi connect h --update")), "{:?}", r.lines());
    assert_eq!(std::fs::read(dm::manifest_path(f.data.path(), "h", &f.real)).unwrap(), before, "the old manifest stays");
}

#[test]
fn a_fifo_is_skipped_without_blocking() {
    let f = baseline();
    let c = std::ffi::CString::new(f.real.join("fifo").to_str().unwrap()).unwrap();
    // SAFETY: valid C string.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let prep = f.prepare(&[], L).unwrap();
    assert!(prep.conflicts.is_empty());
    let r = finish(prep, &[], src(), L);
    assert_eq!(r.skipped, vec![("fifo".to_string(), "not a regular file")]);
}

/// Spec 074-A1 (b) Tests: a tree above the cap stops before the host command; review of #1290, P2 7: the entry cap is enforced
/// while a folder is read, so an oversized folder is never collected whole.
#[test]
fn a_tree_above_the_cap_stops_before_the_host_command_and_copies_nothing() {
    // too many entries, in one folder
    let f = baseline();
    for i in 0..8 {
        std::fs::write(f.real.join(format!("extra{i}")), b"x").unwrap();
    }
    let few = Limits { entries: 8, bytes: 1 << 20 };
    let stop = f.prepare(&[], few).unwrap_err();
    assert!(matches!(stop, Stop::OverCap { .. }));
    let msg = stop.message("copilot");
    assert!(msg.contains("nothing was run") && msg.contains("delphi connect copilot --update"), "{msg}");
    let folder = dm::manifest_path(f.data.path(), "h", &f.real).parent().unwrap().to_path_buf();
    assert!(!folder.join("conflicts").exists(), "nothing was copied");
    // the budget reaches `names` itself: one folder of 9 entries against a budget of 8 stops inside the read
    let fd = dm::open_dir(&f.real).unwrap();
    assert!(matches!(names(&fd, 8), Err(WalkError::OverCap)));
    assert_eq!(names(&fd, 64).unwrap().len(), 3 + 8);
    // too many bytes
    let f = baseline();
    std::fs::write(f.real.join("big"), vec![b'x'; 2048]).unwrap();
    let small = Limits { entries: 64, bytes: 1024 };
    assert!(matches!(f.prepare(&[], small), Err(Stop::OverCap { .. })));
}

/// Spec 074-A1 (b) Tests: a host writer that changes a file to match the new payload mid-update: the file is not removable until
/// the new manifest is published.
#[test]
fn a_concurrent_writer_matching_the_new_payload_is_not_removable_until_the_new_manifest_is_published() {
    let f = baseline();
    let na = sha(b"new a");
    let prep = f.prepare(&[("a", na.as_str())], L).unwrap();
    // mid-update, a writer (the host's own updater, or anyone) makes `a` match the new payload exactly
    std::fs::write(f.real.join("a"), b"new a").unwrap();
    let old = dm::authority(f.data.path(), "h", &f.real).unwrap();
    assert!(!dm::removable(&old, &f.real).contains(&"a".to_string()), "matching bytes confer no removal authority before publication");
    let r = finish(prep, &[("a", na.as_str())], src(), L);
    let now = dm::authority(f.data.path(), "h", &f.real).unwrap();
    assert_eq!(Some(&now), r.manifest.as_ref());
    assert!(dm::removable(&now, &f.real).contains(&"a".to_string()), "once the new manifest is published it is removable");
}

/// Review of #1290, P2 5: an interruption after the host overwrote an edit with the release's bytes and before publication. The
/// rerun reports the original edit with its copy (from the list saved before the host ran), does not save the release's bytes as
/// a new edit, and the list never conferred removal authority.
#[test]
fn a_rerun_after_an_interruption_before_publication_reports_the_saved_edit_with_no_authority_from_the_list() {
    let f = baseline();
    std::fs::write(f.real.join("a"), b"my edit").unwrap();
    let na = sha(b"new a");
    let expected = [("a", na.as_str())];
    let first = f.prepare(&expected, L).unwrap();
    let copy = first.conflicts[0].copy.clone();
    // the host overwrites the edit with the release's bytes; then the run is interrupted before `finish`
    std::fs::write(f.real.join("a"), b"new a").unwrap();
    drop(first);
    assert!(f.list_path().exists(), "the list of saved changes outlives the interruption");
    let old = dm::authority(f.data.path(), "h", &f.real).unwrap();
    assert!(!dm::removable(&old, &f.real).contains(&"a".to_string()), "the list confers no removal authority");
    // the rerun
    let again = f.prepare(&expected, L).unwrap();
    assert_eq!(again.conflicts.len(), 1, "the saved edit, and no second copy of the release's bytes: {:?}", again.conflicts);
    assert_eq!(again.conflicts[0].copy, copy);
    let r = finish(again, &expected, src(), L);
    assert_eq!(r.outcome, Outcome::Published);
    assert_eq!((r.conflicts[0].0.path.as_str(), r.conflicts[0].1), ("a", After::ReplacedWithRelease));
    assert_eq!(std::fs::read(&r.conflicts[0].0.copy).unwrap(), b"my edit");
    r.ack().unwrap().clear().unwrap();
    assert!(!f.list_path().exists());
}

/// Review round 2, P2 4: an edit made after the first snapshot (during an earlier host step) is copied durably by the refresh
/// right before the next step, and reported; a folder replaced, or a record changed, stops the update there.
#[test]
fn a_change_after_the_snapshot_is_saved_by_the_refresh_and_a_replaced_folder_stops() {
    let f = baseline();
    let mut prep = f.prepare(&[], L).unwrap();
    assert!(prep.conflicts.is_empty());
    std::fs::write(f.real.join("c"), b"late edit").unwrap();
    prep.refresh(&[], L).unwrap();
    assert_eq!(prep.conflicts.len(), 1);
    assert_eq!(std::fs::read(&prep.conflicts[0].copy).unwrap(), b"late edit", "saved before the next step runs");
    assert!(read_list(&dm::manifest_folder(f.data.path(), "h", &f.real).unwrap()).unwrap().iter().any(|s| s.path == "c"), "and listed durably");
    std::fs::remove_file(f.real.join("c")).unwrap();
    let r = finish(prep, &[], src(), L);
    assert_eq!((r.conflicts[0].0.path.as_str(), r.conflicts[0].1), ("c", After::Gone));
    // the folder replaced by another one with the same files
    let f = baseline();
    let mut prep = f.prepare(&[], L).unwrap();
    let moved = f.real.with_file_name("moved");
    std::fs::rename(&f.real, &moved).unwrap();
    std::fs::create_dir(&f.real).unwrap();
    for p in ["a", "c"] {
        std::fs::copy(moved.join(p), f.real.join(p)).unwrap();
    }
    std::fs::create_dir(f.real.join("d")).unwrap();
    std::fs::copy(moved.join("d/b"), f.real.join("d/b")).unwrap();
    let stop = prep.refresh(&[], L).unwrap_err();
    assert!(matches!(stop, Stop::Changed(_)) && stop.message("h").contains("nothing was run"), "{stop:?}");
    // the record changed under the update
    let f = baseline();
    let mut prep = f.prepare(&[], L).unwrap();
    dm::deliver(f.data.path(), "h", &f.real, src_b(), &[item("a", b"old a")]).unwrap();
    assert!(matches!(prep.refresh(&[], L), Err(Stop::Changed(_))));
}

/// Review round 2, P2 3: a host step that replaces the plugin folder with a real folder holding a file with an old-only digest
/// (bytes only the old manifest vouched for) takes over no removal authority: nothing is published, and the old record stays.
#[test]
fn a_folder_replaced_by_the_host_is_never_published() {
    let f = baseline();
    let na = sha(b"new a");
    let expected = [("a", na.as_str())];
    let prep = f.prepare(&expected, L).unwrap();
    let path = dm::manifest_path(f.data.path(), "h", &f.real);
    let before = std::fs::read(&path).unwrap();
    std::fs::rename(&f.real, f.real.with_file_name("gone")).unwrap();
    std::fs::create_dir(&f.real).unwrap();
    std::fs::write(f.real.join("a"), b"new a").unwrap();
    std::fs::write(f.real.join("c"), b"old c").unwrap();
    let r = finish(prep, &expected, src(), L);
    assert_eq!(r.outcome, Outcome::NotPublished, "{:?}", r.note);
    assert!(r.manifest.is_none() && !r.settled() && r.ack().is_none());
    assert!(r.note.as_deref().unwrap().contains("replaced"));
    assert_eq!(std::fs::read(&path).unwrap(), before, "the previous record stays as it was");
    let old = dm::authority(f.data.path(), "h", &f.real);
    assert!(old.is_none_or(|m| dm::removable(&m, &f.real).is_empty()), "the old record grants nothing over the new folder");
}

/// Review round 2, P2 6: a list above the reader's limit is never written; the previous list stays.
#[test]
fn a_list_above_the_readers_limit_is_refused_and_the_previous_one_stays() {
    let f = baseline();
    let one = vec![Saved { path: "a".into(), sha256: sha(b"x"), run: "r".into() }];
    write_list(f.data.path(), "h", &f.real, &one).unwrap();
    let big: Vec<Saved> = (0..40_000).map(|i| Saved { path: format!("some/long/path/to/a/file/number/{i:08}"), sha256: sha(b"x"), run: "20991231T000000Z-1".into() }).collect();
    assert!(list_json(&big, dm::MAX_BYTES).is_err());
    assert!(write_list(f.data.path(), "h", &f.real, &big).is_err());
    let folder = dm::manifest_folder(f.data.path(), "h", &f.real).unwrap();
    assert_eq!(read_list(&folder).unwrap().len(), 1, "the previous list stays");
}

/// Review round 2, P2 7: on a rerun every saved copy is verified again under the pinned folder. A copy altered or made readable
/// to others is saved again from the folder while the file still holds the change; otherwise the update stops with its path.
#[test]
fn a_saved_copy_that_no_longer_verifies_is_saved_again_or_stops() {
    let f = baseline();
    std::fs::write(f.real.join("a"), b"my edit").unwrap();
    let first = f.prepare(&[], L).unwrap();
    let copy = first.conflicts[0].copy.clone();
    drop(first);
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o644)).unwrap();
    let again = f.prepare(&[], L).unwrap();
    assert_eq!(again.conflicts.len(), 1, "{:?}", again.conflicts);
    let saved = &again.conflicts[0].copy;
    assert_eq!(std::fs::read(saved).unwrap(), b"my edit");
    assert_eq!(std::fs::metadata(saved).unwrap().permissions().mode() & 0o777, 0o600, "a private copy again");
    drop(again);
    // the copy altered, and the file no longer holds the change
    let f = baseline();
    std::fs::write(f.real.join("a"), b"my edit").unwrap();
    let first = f.prepare(&[], L).unwrap();
    let copy = first.conflicts[0].copy.clone();
    drop(first);
    std::fs::write(&copy, b"tampered").unwrap();
    std::fs::write(f.real.join("a"), b"old a").unwrap();
    let stop = f.prepare(&[], L).unwrap_err();
    assert!(matches!(&stop, Stop::Unusable { path, .. } if *path == copy), "{stop:?}");
}

/// Review round 2, P2 8: an interruption after publication and before the report was shown: the list is still there, so the rerun
/// reports the saved change again with a valid copy; only once that report is shown is the list cleared.
#[test]
fn an_interruption_after_publication_reports_the_saved_change_again() {
    let f = baseline();
    std::fs::write(f.real.join("a"), b"my edit").unwrap();
    let na = sha(b"new a");
    let expected = [("a", na.as_str())];
    let prep = f.prepare(&expected, L).unwrap();
    std::fs::write(f.real.join("a"), b"new a").unwrap();
    let r = finish(prep, &expected, src(), L);
    assert_eq!(r.outcome, Outcome::Published);
    drop(r); // interrupted before the report was shown
    let again = f.prepare(&expected, L).unwrap();
    assert_eq!(again.conflicts.len(), 1);
    assert_eq!(std::fs::read(&again.conflicts[0].copy).unwrap(), b"my edit");
    let r = finish(again, &expected, src(), L);
    assert_eq!((r.conflicts[0].0.path.as_str(), r.conflicts[0].1), ("a", After::ReplacedWithRelease));
    r.ack().unwrap().clear().unwrap();
    assert!(f.prepare(&expected, L).unwrap().conflicts.is_empty(), "reported once more, then settled");
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_refuses_the_snapshot() {
    use std::os::unix::ffi::OsStrExt;
    let f = baseline();
    std::fs::write(f.real.join(OsStr::from_bytes(b"bad\xff")), b"x").unwrap();
    assert!(matches!(f.prepare(&[], L), Err(Stop::Incomplete(_))));
}

/// Review of #1290, P2 3: only real absence is "no baseline". A manifest that is present but malformed or not private refuses
/// before the host command, with the path to move aside.
#[test]
fn a_present_but_unusable_manifest_refuses_and_only_absence_is_no_baseline() {
    let f = baseline();
    let path = dm::manifest_path(f.data.path(), "h", &f.real);
    std::fs::write(&path, b"{ not json").unwrap();
    let stop = f.prepare(&[], L).unwrap_err();
    assert!(matches!(&stop, Stop::Unusable { path: p, .. } if *p == path), "{stop:?}");
    assert!(stop.message("h").contains("move that file or folder aside"));
    let f = baseline();
    let path = dm::manifest_path(f.data.path(), "h", &f.real);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(f.prepare(&[], L), Err(Stop::Unusable { .. })));
    // a list of saved changes that is malformed refuses too
    let f = baseline();
    std::fs::write(f.list_path(), b"[]").unwrap();
    std::fs::set_permissions(f.list_path(), std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(matches!(f.prepare(&[], L), Err(Stop::Unusable { .. })));
}

#[test]
fn with_no_verified_baseline_nothing_is_copied_and_no_manifest_is_made_from_the_tree() {
    let (data, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let real = home.path().join(REL);
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("a"), b"whatever").unwrap();
    let root = Root { base: home.path().to_path_buf(), rel: PathBuf::from(REL) };
    let a = sha(b"whatever");
    let prep = prepare(data.path(), "h", &root, &[("a", a.as_str())], L).unwrap();
    assert!(!prep.has_baseline() && prep.conflicts.is_empty());
    let mut prep = prep;
    prep.refresh(&[("a", a.as_str())], L).unwrap();
    let r = finish(prep, &[("a", a.as_str())], src(), L);
    assert_eq!(r.outcome, Outcome::NoBaseline);
    assert!(r.settled() && r.manifest.is_none() && r.note.is_some());
    assert!(dm::authority(data.path(), "h", &real).is_none());
    assert_eq!(std::fs::read_dir(data.path()).unwrap().count(), 0, "nothing written to the data directory");
}

/// A manifest of a folder since replaced (the same path, another folder) confers no authority: no baseline, said so, nothing copied.
#[test]
fn a_manifest_of_a_replaced_folder_is_no_baseline() {
    let f = baseline();
    std::fs::remove_dir_all(&f.real).unwrap();
    std::fs::create_dir(&f.real).unwrap();
    std::fs::write(f.real.join("a"), b"edit").unwrap();
    let prep = f.prepare(&[], L).unwrap();
    assert!(!prep.has_baseline() && prep.conflicts.is_empty());
    let r = finish(prep, &[], src(), L);
    assert_eq!(r.outcome, Outcome::NoBaseline);
    assert!(r.note.as_deref().unwrap().contains("was replaced"));
}

/// Review round 2, P2 9: a kept file is listed, escaped, and never with a command.
#[test]
fn a_kept_file_is_listed_without_a_command() {
    for odd in ["it's", "new\nline", "tab\there", "bidi\u{202e}txt"] {
        let r = Report { host: "h".into(), data_dir: PathBuf::new(), real: PathBuf::new(), listed: false, conflicts: Vec::new(), skipped: Vec::new(), unlisted: vec![odd.into()], manifest: None, outcome: Outcome::Published, note: None };
        let l = &r.lines()[0];
        assert!(l.starts_with("kept: ") && !l.contains("rm ") && !l.contains('\n') && !l.contains('\u{202e}'), "{l:?}");
    }
}

/// Review of #1290, P2 6: a conflicts copy passes the manifest's own file rule; an inherited access list that would let another
/// user read it stops the update before the host command, and no readable copy is left.
#[cfg(target_os = "macos")]
#[test]
fn a_conflicts_copy_that_would_inherit_an_access_list_is_refused() {
    let f = baseline();
    std::fs::write(f.real.join("a"), b"my edit").unwrap();
    let folder = dm::manifest_path(f.data.path(), "h", &f.real).parent().unwrap().to_path_buf();
    let ok = std::process::Command::new("chmod").arg("+a").arg("everyone allow read,file_inherit,directory_inherit").arg(&folder).status().unwrap().success();
    assert!(ok);
    let stop = f.prepare(&[], L).unwrap_err();
    assert!(matches!(stop, Stop::Incomplete(_)), "{stop:?}");
    let leftover: Vec<_> = walkdir::WalkDir::new(folder.join("conflicts")).into_iter().flatten().filter(|e| e.file_type().is_file()).collect();
    assert!(leftover.is_empty(), "no copy, staged or renamed, is left: {leftover:?}");
    assert!(std::process::Command::new("chmod").arg("-N").arg(&folder).status().unwrap().success());
}

#[test]
fn the_table_digest_ignores_order() {
    assert_eq!(table_sha256(&[("a", "1"), ("b", "2")]), table_sha256(&[("b", "2"), ("a", "1")]));
    assert_ne!(table_sha256(&[("a", "1")]), table_sha256(&[("a", "2")]));
}
