//! `specs/058` A11 slice S2: the guarded relink, its locks and its journal. Every test names its criterion (`specs/133` §2.1).
//! The terminal rule itself is checked through the binary (`tests/cli.rs`, `tests/relink_pty.rs`); these call the forms after it.

use super::*;
use crate::home::{add_project_path, init, project_records, register_and_list, set_project_private, InitOptions};
use std::fs;

const OTHER: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

struct Fx {
    _t: tempfile::TempDir,
    base: PathBuf,
    home: PathBuf,
}

fn fx() -> Fx {
    let t = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(t.path()).unwrap();
    let home = base.join("home");
    Fx { _t: t, base, home }
}

impl Fx {
    fn ws(&self, name: &str) -> PathBuf {
        init(&InitOptions { home: self.home.clone(), workspace: name.into(), projects: vec![], theme: "greek".into() }).unwrap().dir
    }
    fn dir(&self, rel: &str) -> PathBuf {
        let d = self.base.join(rel);
        fs::create_dir_all(&d).unwrap();
        d
    }
    /// A registered project at `rel`, moved to `to`: the record still names `rel`.
    fn moved(&self, ws: &Path, rel: &str, to: &str) -> (ProjectRecord, PathBuf) {
        let rec = register_and_list(ws, &self.dir(rel)).unwrap();
        let new = self.base.join(to);
        fs::rename(&rec.root, &new).unwrap();
        (rec, new)
    }
}

/// The two registries' bytes, and whether a journal is pending.
fn files(ws: &Path) -> (Vec<u8>, Vec<u8>, bool) {
    (fs::read(ws.join("local/projects.json")).unwrap_or_default(), fs::read(ws.join("config.toml")).unwrap(), ws.join("local/relink.journal.json").exists())
}

fn root_of(ws: &Path, id: &str) -> PathBuf {
    project_records(ws).unwrap().into_iter().find(|r| r.project_id == id).unwrap().root
}

/// Point a record at another root, as an older registration or a hand edit would have it.
fn set_root(ws: &Path, id: &str, root: &Path) {
    let mut reg = home::read_registry(ws).unwrap();
    reg.projects.get_mut(id).unwrap().root = root.to_path_buf();
    home::write_registry(ws, &reg).unwrap();
}

fn err(r: Result<Vec<String>>) -> String {
    format!("{:#}", r.expect_err("refused"))
}

/// specs/058 A11 AC-7 (R3): a live root holding the same id at another identity, in this workspace or another, is a copy, refused by
/// both forms with or without `--workspace`; a link left at the old path, and a case-only rename, are the same folder.
#[test]
fn ac_7_a_live_copy_is_refused_in_any_workspace_and_a_link_or_case_rename_is_the_same_folder() {
    let f = fx();
    let a = f.ws("a");
    let b = f.ws("b");
    let rec = register_and_list(&a, &f.dir("p")).unwrap();
    let copy = f.dir("copy");
    fs::copy(rec.root.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
    let before = (files(&a), files(&b));
    for ws in [None, Some("a".to_string())] {
        let e = err(short(&f.home, &copy, ws.clone()));
        assert!(e.contains("is a copy") && e.contains("delphi project clone"), "{e}");
    }
    let e = err(long(&f.home, Some("a".into()), &rec.project_id, &copy));
    assert!(e.contains("is a copy"), "{e}");
    // The original moves away, but workspace b holds the same id at a live folder: still a copy, even naming workspace a.
    fs::rename(&rec.root, f.base.join("p-moved")).unwrap();
    let live_b = f.dir("live-in-b");
    delphi_core::project_marker::write(&live_b, &rec.project_id).unwrap();
    let mut reg_b = home::read_registry(&b).unwrap();
    reg_b.projects.insert(rec.project_id.clone(), ProjectRecord { root: live_b.clone(), ..rec.clone() });
    home::write_registry(&b, &reg_b).unwrap();
    let before_b = files(&b);
    for r in [short(&f.home, &copy, Some("a".into())), long(&f.home, Some("a".into()), &rec.project_id, &copy)] {
        let e = err(r);
        assert!(e.contains("is a copy") && e.contains("workspace `b`"), "{e}");
    }
    assert_eq!((files(&a), files(&b)), (before.0, before_b), "nothing was written");

    // A link left at the old path to the moved folder is the same folder: the record is rewritten to the canonical path.
    let g = fx();
    let ws = g.ws("w");
    let (rec, new) = g.moved(&ws, "q", "q2");
    std::os::unix::fs::symlink(&new, &rec.root).unwrap();
    let lines = short(&g.home, &new, None).unwrap();
    assert!(lines.iter().any(|l| l.starts_with("relinked project")), "{lines:?}");
    assert_eq!(root_of(&ws, &rec.project_id), new);
    // A case-only rename: the same folder on a case-insensitive disk, a move on a case-sensitive one. Never a copy.
    let h = fx();
    let ws = h.ws("w");
    let (rec, upper) = h.moved(&ws, "case", "CASE");
    let out = short(&h.home, &upper, None).unwrap();
    assert!(out.iter().any(|l| l.contains("relinked project") || l.contains("nothing to do")), "{out:?}");
    assert_eq!(root_of(&ws, &rec.project_id), fs::canonicalize(&upper).unwrap());
}

/// specs/058 A11 AC-8 (R3): an unreadable old root, a missing parent, an absent mount location and a changed marker make
/// `delphi relink` refuse and say which; the long form, naming the id, relinks all but the unreadable one and still refuses a copy.
#[test]
fn ac_8_ambiguous_old_roots_are_refused_by_the_short_form_and_relinked_by_the_long_form() {
    // A missing parent.
    let f = fx();
    let ws = f.ws("w");
    let (rec, new) = f.moved(&ws, "x/p", "new");
    fs::remove_dir(f.base.join("x")).unwrap();
    let e = err(short(&f.home, &new, None));
    assert!(e.contains("parent folder") && e.contains("is missing") && e.contains("delphi project relink"), "{e}");
    assert_eq!(root_of(&ws, &rec.project_id), rec.root);
    long(&f.home, None, &rec.project_id, &new).unwrap();
    assert_eq!(root_of(&ws, &rec.project_id), new);

    // An absent mount location.
    let mount_parent = ["/Volumes", "/mnt", "/media"].into_iter().map(Path::new).find(|p| fs::read_dir(p).is_ok());
    if let Some(parent) = mount_parent {
        let f = fx();
        let ws = f.ws("w");
        let (rec, new) = f.moved(&ws, "m", "m-new");
        set_root(&ws, &rec.project_id, &parent.join(format!("delphi-absent-{}", std::process::id())));
        let e = err(short(&f.home, &new, None));
        assert!(e.contains("mount location"), "{e}");
        long(&f.home, None, &rec.project_id, &new).unwrap();
        assert_eq!(root_of(&ws, &rec.project_id), new);
    }

    // A changed marker: the old root is still there and names another id (or none).
    let f = fx();
    let ws = f.ws("w");
    let rec = register_and_list(&ws, &f.dir("c")).unwrap();
    let new = f.dir("c-new");
    fs::copy(rec.root.join(".delphi-project"), new.join(".delphi-project")).unwrap();
    delphi_core::project_marker::write(&rec.root, OTHER).unwrap();
    let e = err(short(&f.home, &new, None));
    assert!(e.contains("names another project") && e.contains("delphi project relink"), "{e}");
    fs::remove_file(rec.root.join(".delphi-project")).unwrap();
    let e = err(short(&f.home, &new, None));
    assert!(e.contains("holds no .delphi-project marker"), "{e}");
    long(&f.home, None, &rec.project_id, &new).unwrap();
    assert_eq!(root_of(&ws, &rec.project_id), new);

    // An unreadable old root: refused by both forms. (Root reads anything, so the check needs an ordinary user.)
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } != 0 {
        use std::os::unix::fs::PermissionsExt;
        let f = fx();
        let ws = f.ws("w");
        let (rec, new) = f.moved(&ws, "locked/p", "u-new");
        let locked = f.base.join("locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let before = files(&ws);
        let short_e = err(short(&f.home, &new, None));
        let long_e = err(long(&f.home, None, &rec.project_id, &new));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(short_e.contains("cannot see the registered root") && long_e.contains("cannot see the registered root"), "{short_e} / {long_e}");
        assert_eq!(files(&ws), before);
    }
}

/// specs/058 A11 AC-11 (R2): a change between the binding and the commit (the record's root, the marker's id, the new root's
/// identity, a new destination conflict) makes `relink_commit` refuse with "changed since you ran it", writing nothing.
#[test]
fn ac_11_a_binding_that_changed_before_the_commit_is_refused_and_nothing_is_written() {
    type Change = fn(&Fx, &Path, &str, &Path);
    let changes: [(&str, Change); 4] = [
        ("the record's root", |f, ws, id, _| set_root(ws, id, &f.base.join("elsewhere"))),
        ("the marker's id", |_, _, _, new| delphi_core::project_marker::write(new, OTHER).unwrap()),
        ("the new root's identity", |_, _, id, new| {
            fs::rename(new, new.with_extension("bak")).unwrap();
            fs::create_dir(new).unwrap();
            delphi_core::project_marker::write(new, id).unwrap();
        }),
        ("a destination conflict", |f, _, _, new| {
            let other = f.ws("other");
            add_project_path(&other, new).unwrap();
        }),
    ];
    for (what, change) in changes {
        let f = fx();
        let ws = f.ws("w");
        let (rec, new) = f.moved(&ws, "p", "p-new");
        let b = bind(&f.home, "w", &rec.project_id, &new, false).unwrap();
        change(&f, &ws, &rec.project_id, &new);
        let before = files(&ws);
        let e = format!("{:#}", relink_commit(&f.home, &b).unwrap_err());
        assert!(e.contains("changed since you ran it"), "{what}: {e}");
        assert_eq!(files(&ws), before, "{what}: nothing was written");
    }
}

/// specs/058 A11 AC-12 (R9): `/`, the user's home and its ancestors, the Delphi home, its ancestors and anything inside it, a root
/// registered in another workspace, and another project's root in this workspace are refused as a new root.
#[test]
fn ac_12_a_new_root_outside_the_destination_bounds_is_refused() {
    let f = fx();
    let a = f.ws("a");
    let b = f.ws("b");
    let p = register_and_list(&a, &f.dir("p")).unwrap();
    let q = register_and_list(&a, &f.dir("q")).unwrap();
    let r = register_and_list(&b, &f.dir("r")).unwrap();
    let every = every_workspace(&f.home).unwrap();
    let check = |root: &Path| bounds(&f.home, &every, "a", &p.project_id, root, scope::identity(root).unwrap()).map_err(|e| e.to_string());
    let mut refused: Vec<PathBuf> = vec![PathBuf::from("/"), f.home.clone(), f.base.clone(), f.home.join("workspaces"), q.root.clone(), r.root.clone()];
    if let Some(h) = user_home() {
        refused.push(h.clone());
        refused.extend(h.parent().map(Path::to_path_buf));
    }
    for root in &refused {
        assert!(check(root).is_err(), "{} must be refused", root.display());
    }
    assert!(check(&f.dir("fine")).is_ok() && check(&p.root).is_ok(), "an ordinary folder, and the project's own root, are not");
    // End to end: a folder inside the Delphi home holding the project's marker is refused, and nothing is written.
    let inside = f.home.join("inside");
    fs::create_dir_all(&inside).unwrap();
    delphi_core::project_marker::write(&inside, &p.project_id).unwrap();
    fs::rename(&p.root, f.base.join("p-gone")).unwrap();
    let before = files(&a);
    let e = err(short(&f.home, &inside, None));
    assert!(e.contains("Delphi home"), "{e}");
    assert_eq!(files(&a), before);
}

/// specs/058 A11 AC-13 (R3): an id in two workspaces is refused without `--workspace`; with it, only that workspace's files change.
#[test]
fn ac_13_an_id_in_two_workspaces_needs_workspace_and_only_that_one_changes() {
    let f = fx();
    let a = f.ws("a");
    let b = f.ws("b");
    let (rec, new) = f.moved(&a, "p", "p-new");
    let mut reg_b = home::read_registry(&b).unwrap();
    reg_b.projects.insert(rec.project_id.clone(), rec.clone());
    home::write_registry(&b, &reg_b).unwrap();
    add_project_path(&b, &rec.root).unwrap();
    let (before_a, before_b) = (files(&a), files(&b));
    let e = err(short(&f.home, &new, None));
    assert!(e.contains("several workspaces (a, b)") && e.contains("--workspace"), "{e}");
    assert_eq!((files(&a), files(&b)), (before_a.clone(), before_b.clone()));
    let lines = short(&f.home, &new, Some("b".into())).unwrap();
    assert!(lines[0].contains("in workspace b:"), "{lines:?}");
    assert_eq!(files(&a), before_a, "the other workspace is byte-identical");
    assert_eq!(root_of(&b, &rec.project_id), new);
    assert!(home::projects(&b).contains(&new));
}

/// specs/058 A11 AC-14 (R6): `config.toml` entries written as `~/…`, through a symbolic link and with a missing tail are matched by
/// normalized text and rewritten; a missing entry is added and a stale one left and named; registries made to disagree fail the
/// commit and keep the journal.
#[test]
fn ac_14_config_entries_match_by_normalized_text_and_a_disagreement_keeps_the_journal() {
    // `~/` expands to the user's home, the deepest existing ancestor is canonicalized and the missing tail appended.
    if let Some(h) = user_home() {
        assert_eq!(home::normalize_entry("~/delphi-no-such-folder/p"), h.join("delphi-no-such-folder/p"));
    }
    let f = fx();
    let ws = f.ws("w");
    let (rec, new) = f.moved(&ws, "p", "p-new");
    std::os::unix::fs::symlink(&f.base, f.base.join("link")).unwrap();
    let via_link = f.base.join("link/p").to_string_lossy().into_owned();
    let stale = f.base.join("never-registered").to_string_lossy().into_owned();
    write_config_entries(&ws, |a| {
        a.clear();
        a.push(via_link.clone());
        a.push(stale.clone());
    })
    .unwrap();
    assert_eq!(home::normalize_entry(&via_link), rec.root, "a link and a missing tail normalize to the recorded root");
    let lines = short(&f.home, &new, None).unwrap();
    assert_eq!(config_entries(&ws).unwrap(), vec![new.to_string_lossy().into_owned(), stale.clone()]);
    assert!(lines.iter().any(|l| l.contains("match no registered project") && l.contains(&stale)), "{lines:?}");

    // No entry at all: the new root is added.
    let f = fx();
    let ws = f.ws("w");
    let (rec, new) = f.moved(&ws, "p", "p-new");
    write_config_entries(&ws, |a| a.clear()).unwrap();
    short(&f.home, &new, None).unwrap();
    assert_eq!(config_entries(&ws).unwrap(), vec![new.to_string_lossy().into_owned()]);
    assert_eq!(root_of(&ws, &rec.project_id), new);

    // A fault makes the two disagree after the writes: the commit fails and the journal stays.
    let f = fx();
    let ws = f.ws("w");
    let (_, new) = f.moved(&ws, "p", "p-new");
    FAULT.with(|x| x.set(Some(Fault::Disagree)));
    let e = err(short(&f.home, &new, None));
    FAULT.with(|x| x.set(None));
    assert!(e.contains("disagree") && e.contains("journal"), "{e}");
    assert!(ws.join("local/relink.journal.json").exists());
    // The next relink finishes it.
    let lines = short(&f.home, &new, None).unwrap();
    assert!(lines[0].contains("Finishing an interrupted relink"), "{lines:?}");
    assert!(!ws.join("local/relink.journal.json").exists() && home::projects(&ws).contains(&new));
}

/// specs/058 A11 AC-15 (R6): a crash after the `projects.json` step leaves a journal with the full binding; other registry writers
/// refuse while it is pending; the next relink of the id re-runs every check and finishes it, or rolls it back when a check fails;
/// a journal whose first step never landed is discarded.
#[test]
fn ac_15_a_partial_write_is_finished_or_rolled_back_by_the_next_relink() {
    let f = fx();
    let ws = f.ws("w");
    let (rec, new) = f.moved(&ws, "p", "p-new");
    FAULT.with(|x| x.set(Some(Fault::AfterRegistry)));
    assert!(short(&f.home, &new, None).is_err());
    FAULT.with(|x| x.set(None));
    let journal: serde_json::Value = serde_json::from_slice(&fs::read(ws.join("local/relink.journal.json")).unwrap()).unwrap();
    assert_eq!(journal["step"], "registry");
    let b = &journal["binding"];
    assert_eq!((b["id"].as_str(), b["workspace"].as_str()), (Some(rec.project_id.as_str()), Some("w")));
    assert_eq!(b["old_root"].as_str().map(PathBuf::from), Some(rec.root.clone()));
    assert_eq!(b["new_root"].as_str().map(PathBuf::from), Some(new.clone()));
    assert!(b["new_dev"].is_u64() && b["new_ino"].is_u64() && b["old_state"] == "gone");
    assert_eq!(root_of(&ws, &rec.project_id), new, "the first step landed");
    assert!(!home::projects(&ws).contains(&new), "the second did not");
    // Every other registry writer refuses, naming the journal.
    let other = f.dir("other");
    let refusals = [
        set_project_private(&ws, "p", true).map(|_| ()),
        add_project_path(&ws, &other),
        home::register_project(&ws, &other).map(|_| ()),
        register_and_list(&ws, &other).map(|_| ()),
    ];
    for r in refusals {
        let e = format!("{:#}", r.unwrap_err());
        assert!(e.contains(&rec.project_id) && e.contains("relink.journal.json"), "{e}");
    }
    let lines = short(&f.home, &new, None).unwrap();
    assert!(lines[0].starts_with("Finishing an interrupted relink") && lines.iter().any(|l| l.contains("both registries agree")), "{lines:?}");
    assert!(!ws.join("local/relink.journal.json").exists());
    verify(&ws, &bind_like(&rec, &new)).unwrap();

    // A failed check on finishing rolls the landed step back: the old root comes back holding the marker, so the folder is a copy.
    let f = fx();
    let ws = f.ws("w");
    let (rec, new) = f.moved(&ws, "p", "p-new");
    let config_before = fs::read(ws.join("config.toml")).unwrap();
    FAULT.with(|x| x.set(Some(Fault::AfterRegistry)));
    assert!(short(&f.home, &new, None).is_err());
    FAULT.with(|x| x.set(None));
    fs::create_dir(&rec.root).unwrap();
    delphi_core::project_marker::write(&rec.root, &rec.project_id).unwrap();
    let e = err(short(&f.home, &new, None));
    assert!(e.contains("was undone") && e.contains("is a copy"), "{e}");
    assert_eq!(root_of(&ws, &rec.project_id), rec.root, "rolled back");
    assert_eq!(fs::read(ws.join("config.toml")).unwrap(), config_before);
    assert!(!ws.join("local/relink.journal.json").exists());

    // A journal whose first step never landed is discarded, and the relink goes on.
    let f = fx();
    let ws = f.ws("w");
    let (rec, new) = f.moved(&ws, "p", "p-new");
    let before = files(&ws);
    FAULT.with(|x| x.set(Some(Fault::AfterJournal)));
    assert!(short(&f.home, &new, None).is_err());
    FAULT.with(|x| x.set(None));
    assert_eq!((files(&ws).0, files(&ws).1, files(&ws).2), (before.0, before.1, true));
    let lines = short(&f.home, &new, None).unwrap();
    assert!(lines[0].contains("had written nothing was discarded"), "{lines:?}");
    assert_eq!(root_of(&ws, &rec.project_id), new);

    // The same, when the folder is moved back first: nothing to do, and the empty journal does not keep blocking the writers.
    let f = fx();
    let ws = f.ws("w");
    let (rec, new) = f.moved(&ws, "p", "p-new");
    FAULT.with(|x| x.set(Some(Fault::AfterJournal)));
    assert!(short(&f.home, &new, None).is_err());
    FAULT.with(|x| x.set(None));
    fs::rename(&new, &rec.root).unwrap();
    let lines = short(&f.home, &rec.root, None).unwrap();
    assert!(lines[0].contains("was discarded") && lines[1].contains("nothing to do"), "{lines:?}");
    assert!(set_project_private(&ws, "p", true).is_ok());
}

fn bind_like(rec: &ProjectRecord, new: &Path) -> Binding {
    let (new_dev, new_ino) = scope::identity(new).unwrap();
    Binding { workspace: "w".into(), id: rec.project_id.clone(), old_root: rec.root.clone(), new_root: new.to_path_buf(), new_dev, new_ino, old_state: OldRoot::Gone, explicit: false }
}

/// specs/058 A11 AC-16 (R7): a markerless registration keeps resolving at its path; `delphi relink` there says there is no marker,
/// and nothing writes one. A subfolder of a marked project names the folder that holds the marker.
#[test]
fn ac_16_a_markerless_registration_keeps_its_path_and_relink_writes_no_marker() {
    let f = fx();
    let ws = f.ws("w");
    let rec = register_and_list(&ws, &f.dir("plain")).unwrap();
    fs::remove_file(rec.root.join(".delphi-project")).unwrap();
    assert_eq!(scope::resolve(&ws, &rec.root).project.map(|p| p.as_str().to_string()), Some(rec.project_id.clone()));
    let before = files(&ws);
    let e = err(short(&f.home, &rec.root, None));
    assert!(e.starts_with("no .delphi-project marker in"), "{e}");
    assert!(!rec.root.join(".delphi-project").exists() && files(&ws) == before);
    let marked = register_and_list(&ws, &f.dir("marked")).unwrap();
    let sub = f.dir("marked/src/deep");
    let e = err(short(&f.home, &sub, None));
    assert!(e.contains(&format!("the marker is in {}: run `delphi relink {}`", marked.root.display(), marked.root.display())), "{e}");
}

/// specs/058 A11 AC-21 (R6): a registry writer waits for the locks a relink holds; a concurrent `private on` and a concurrent register
/// keep their writes; a writer in another workspace waits on the home-level lock, so the copy check sees one consistent view.
#[test]
fn ac_21_writers_wait_for_the_locks_and_concurrent_writes_are_kept() {
    let f = fx();
    let a = f.ws("a");
    let b = f.ws("b");
    let q = register_and_list(&a, &f.dir("q")).unwrap();
    let held = home::lock_registries(&a).unwrap();
    let (a2, b2, r_dir, s_dir) = (a.clone(), b.clone(), f.dir("r"), f.dir("s"));
    let private = std::thread::spawn(move || set_project_private(&a2, "q", true).map(|_| ()));
    let other_ws = std::thread::spawn(move || register_and_list(&b2, &s_dir).map(|_| ()));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!private.is_finished() && !other_ws.is_finished(), "both wait while the locks are held");
    assert!(!home::project_records(&a).unwrap()[0].private);
    drop(held);
    private.join().unwrap().unwrap();
    other_ws.join().unwrap().unwrap();

    // A relink of p, `private on` for q and a register of r, all at once: every write is kept.
    let (rec, new) = f.moved(&a, "p", "p-new");
    set_project_private(&a, "q", false).unwrap();
    let (home2, new2) = (f.home.clone(), new.clone());
    let relink = std::thread::spawn(move || short(&home2, &new2, None).map(|_| ()));
    let a3 = a.clone();
    let private = std::thread::spawn(move || set_project_private(&a3, "q", true).map(|_| ()));
    let a4 = a.clone();
    let register = std::thread::spawn(move || register_and_list(&a4, &r_dir).map(|_| ()));
    relink.join().unwrap().unwrap();
    private.join().unwrap().unwrap();
    register.join().unwrap().unwrap();
    let records = project_records(&a).unwrap();
    assert!(records.iter().any(|r| r.project_id == q.project_id && r.private), "the private flag is kept");
    assert!(records.iter().any(|r| r.root == f.base.join("r")), "the registration is kept");
    assert_eq!(root_of(&a, &rec.project_id), new, "and the relink");
    assert!(home::projects(&a).contains(&new) && home::projects(&a).contains(&f.base.join("r")));
}

/// specs/058 A11 AC-20 (R5): `clone` reads through the one reader. A hardlinked marker is accepted (it is replaced by rename); a FIFO
/// or a link to a device is refused at once instead of hanging the clone, and a dangling link is refused.
#[test]
fn ac_20_clone_reads_through_the_one_reader_and_a_fifo_or_device_link_cannot_hang_it() {
    let f = fx();
    let ws = f.ws("w");
    register_and_list(&ws, &f.dir("p")).unwrap();
    let copy = f.dir("copy");
    let marker = copy.join(".delphi-project");
    let path = std::ffi::CString::new(marker.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: a valid C path; mkfifo has no other preconditions.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o644) }, 0);
    let started = std::time::Instant::now();
    let e = format!("{:#}", home::clone_project(&ws, &copy).unwrap_err());
    assert!(e.contains("not a regular file") && started.elapsed() < std::time::Duration::from_secs(5), "{e}");
    fs::remove_file(&marker).unwrap();
    std::os::unix::fs::symlink("/dev/zero", &marker).unwrap();
    assert!(format!("{:#}", home::clone_project(&ws, &copy).unwrap_err()).contains("symbolic link"));
    fs::remove_file(&marker).unwrap();
    std::os::unix::fs::symlink(f.base.join("nowhere"), &marker).unwrap();
    assert!(format!("{:#}", home::clone_project(&ws, &copy).unwrap_err()).contains("symbolic link"));
    assert!(!f.base.join("nowhere").exists());
    assert_eq!(project_records(&ws).unwrap().len(), 1, "nothing was registered");
}

/// specs/058 A11 AC-24's relink part (built with S2): the `origin` remote of a git folder is read as text, without running git, and
/// credentials in the URL are not shown.
#[test]
fn the_git_origin_is_read_from_the_config_text_without_credentials() {
    let f = fx();
    let root = f.dir("g");
    assert_eq!(git_origin(&root), None);
    fs::create_dir(root.join(".git")).unwrap();
    fs::write(root.join(".git/config"), "[core]\n\turl = nope\n[remote \"upstream\"]\n\turl = https://u/x\n[remote \"origin\"]\n\turl = https://me:tok3n@github.com/acme/app.git\n").unwrap();
    assert_eq!(git_origin(&root).as_deref(), Some("https://github.com/acme/app.git"));
    // Red-team P3 #9: no userinfo of any form, no query, no fragment.
    for (url, shown) in [
        ("git@github.com:acme/app.git", "github.com:acme/app.git"),
        ("https://x-access-token@github.com/acme/app.git?token=abc#frag", "https://github.com/acme/app.git"),
        ("ssh://me@host:22/acme/app", "ssh://host:22/acme/app"),
        ("https://host?secret=1", "https://host"),
    ] {
        fs::write(root.join(".git/config"), format!("[remote \"origin\"]\n  url = {url}\n")).unwrap();
        assert_eq!(git_origin(&root).as_deref(), Some(shown), "{url}");
    }
    // `.git/config` as a link, and `.git` as a link, are not followed.
    fs::rename(root.join(".git/config"), f.base.join("elsewhere-config")).unwrap();
    std::os::unix::fs::symlink(f.base.join("elsewhere-config"), root.join(".git/config")).unwrap();
    assert_eq!(git_origin(&root), None);
    let other = f.dir("other-repo");
    fs::create_dir(other.join(".git")).unwrap();
    fs::write(other.join(".git/config"), "[remote \"origin\"]\n  url = https://h/p\n").unwrap();
    let linked = f.dir("linked");
    std::os::unix::fs::symlink(other.join(".git"), linked.join(".git")).unwrap();
    assert_eq!(git_origin(&linked), None);
}

/// specs/058 A11 S2 (red-team P2-1): when `config.toml` lost the new root after a relink (a whole-document writer raced it), a
/// relink in the folder repairs it under the locks, though the record is already right, and both registries agree again.
#[test]
fn a_relink_with_nothing_to_do_repairs_a_project_list_that_disagrees() {
    let f = fx();
    let ws = f.ws("w");
    let (rec, new) = f.moved(&ws, "p", "p-new");
    short(&f.home, &new, None).unwrap();
    let old_text = rec.root.to_string_lossy().into_owned();
    write_config_entries(&ws, |a| {
        a.clear();
        a.push(old_text.clone());
    })
    .unwrap();
    assert!(agree(&ws, &rec.project_id, &new).is_err(), "the two disagree");
    let lines = short(&f.home, &new, None).unwrap();
    assert!(lines[0].contains("it does now, so both registries agree") && lines[1].contains(&old_text) && lines[2].contains("nothing to do"), "{lines:?}");
    agree(&ws, &rec.project_id, &new).unwrap();
    assert_eq!(config_entries(&ws).unwrap(), vec![old_text.clone(), new.to_string_lossy().into_owned()], "the new root is added; the stale entry is named and left");
    // Run again: nothing to repair, nothing written.
    let before = files(&ws);
    let lines = short(&f.home, &new, None).unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(files(&ws), before);
}

/// specs/058 A11 S2 (red-team P2-3, P3 #10): a clone of a private project is private; a clone that fails after listing its path
/// removes that `config.toml` entry again and puts the original marker back.
#[test]
fn a_clone_keeps_the_private_flag_and_its_undo_removes_the_entry_it_added() {
    let f = fx();
    let ws = f.ws("w");
    let rec = register_and_list(&ws, &f.dir("p")).unwrap();
    set_project_private(&ws, "p", true).unwrap();
    let copy = f.dir("copy");
    fs::copy(rec.root.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
    let cloned = home::clone_project(&ws, &copy).unwrap();
    assert!(cloned.private && project_records(&ws).unwrap().iter().find(|r| r.project_id == cloned.project_id).unwrap().private);

    let copy2 = f.dir("copy2");
    fs::copy(rec.root.join(".delphi-project"), copy2.join(".delphi-project")).unwrap();
    let (before, entries) = (files(&ws), config_entries(&ws).unwrap());
    home::CLONE_REGISTRY_FAULT.with(|x| x.set(true));
    let e = home::clone_project(&ws, &copy2);
    home::CLONE_REGISTRY_FAULT.with(|x| x.set(false));
    assert!(e.is_err());
    assert_eq!(files(&ws).0, before.0, "the registry is unchanged");
    assert_eq!(config_entries(&ws).unwrap(), entries, "the entry it added is removed");
    assert_eq!(delphi_core::project_marker::read(&copy2), delphi_core::project_marker::Marker::Id(rec.project_id.clone()));
}

/// specs/058 A11 S2 (red-team P3 #7): a malformed marker at a live old root is refused by both forms, as a copy is.
#[test]
fn a_malformed_marker_at_the_old_root_is_refused_by_both_forms() {
    let f = fx();
    let ws = f.ws("w");
    let rec = register_and_list(&ws, &f.dir("p")).unwrap();
    let new = f.dir("p-new");
    fs::copy(rec.root.join(".delphi-project"), new.join(".delphi-project")).unwrap();
    fs::write(rec.root.join(".delphi-project"), "{oops").unwrap();
    let before = files(&ws);
    for e in [err(short(&f.home, &new, None)), err(long(&f.home, None, &rec.project_id, &new))] {
        assert!(e.contains("cannot judge the registered root") && e.contains("malformed"), "{e}");
    }
    assert_eq!(files(&ws), before);
}

/// specs/058 A11 S2 (red-team P3 #6): a journal is read without following a link and only from a small regular file, and one that
/// names another workspace finishes nothing here; either way it still holds the writers, named.
#[test]
fn a_journal_that_is_a_link_or_names_another_workspace_is_refused() {
    let f = fx();
    let ws = f.ws("w");
    let (_, new) = f.moved(&ws, "p", "p-new");
    FAULT.with(|x| x.set(Some(Fault::AfterRegistry)));
    assert!(short(&f.home, &new, None).is_err());
    FAULT.with(|x| x.set(None));
    let journal = ws.join("local/relink.journal.json");
    let text = fs::read_to_string(&journal).unwrap();
    assert!(text.contains("\"workspace\": \"w\""), "{text}");
    fs::write(&journal, text.replace("\"workspace\": \"w\"", "\"workspace\": \"x\"")).unwrap();
    let e = err(short(&f.home, &new, None));
    assert!(e.contains("names workspace `x`, not `w`"), "{e}");
    let elsewhere = f.base.join("journal-elsewhere.json");
    fs::write(&elsewhere, &text).unwrap();
    fs::remove_file(&journal).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &journal).unwrap();
    let e = err(short(&f.home, &new, None));
    assert!(e.contains("cannot be read"), "{e}");
    let e = format!("{:#}", set_project_private(&ws, "p", true).unwrap_err());
    assert!(e.contains("unreadable journal"), "a link still holds the writers: {e}");
}

/// specs/138b AC-45 (audit: `delphi relink`): under both registry locks, a relink refuses while the app's commit journal or keep
/// record is pending and writes nothing, not even its own journal; once the entry is gone the same binding commits.
#[test]
fn spec_138b_ac_45_audit_relink_honours_the_commit_journal_and_writes_nothing() {
    for pending in [delphi_core::registry_lock::COMMIT_JOURNAL, delphi_core::registry_lock::KEEP_RECORD] {
        let f = fx();
        let ws = f.ws("w");
        let (rec, new) = f.moved(&ws, "p", "p-new");
        let b = bind(&f.home, "w", &rec.project_id, &new, false).unwrap();
        fs::write(ws.join(pending), "{}").unwrap();
        let before = files(&ws);
        let e = format!("{:#}", relink_commit(&f.home, &b).unwrap_err());
        assert!(e.contains("delphi doctor --fix"), "{pending}: {e}");
        assert_eq!(files(&ws), before, "{pending}: nothing was written");
        assert_eq!(fs::read(ws.join(pending)).unwrap(), b"{}");
        fs::remove_file(ws.join(pending)).unwrap();
        relink_commit(&f.home, &b).unwrap();
        assert_eq!(root_of(&ws, &rec.project_id), new);
    }
}
