use super::*;
use crate::agent_registry::{search_scored, Query};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;

fn entry(agent: &str, tags: &[&str], summary: &str) -> RegEntry {
    RegEntry {
        target: format!("bundle:acme/{agent}"),
        bundle: "acme".into(),
        agent: agent.into(),
        host_role: "strategist".into(),
        domain: "acme/strategy".into(),
        summary: summary.into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        not_for: Vec::new(),
        weighted: Vec::new(),
    }
}

fn pool() -> Vec<RegEntry> {
    vec![
        entry("pricing-strategist", &["pricing", "tiers"], "Designs pricing and packaging options"),
        entry("roadmap-prioritizer", &["roadmap", "backlog"], "Ranks roadmap items against goals"),
        entry("vendor-evaluator", &["vendor", "procurement"], "Compares vendors against requirements and cost"),
    ]
}

fn targets(s: &crate::agent_registry::Search) -> Vec<String> {
    s.candidates.iter().map(|c| c.entry.target.clone()).collect()
}

/// AC-A1-4 (`only_operator_written_examples`), the ranking half: after the operator adds an example, a near duplicate of it moves
/// toward the example's target; with example scoring off the ranking is the cards-only ranking and the examples remain.
#[test]
fn ac_a1_4_an_example_moves_its_near_duplicates_toward_its_target() {
    let es = pool();
    let task = "which supplier should we pick for the office laptops";
    let q = Query { text: task, limit: 5, ..Default::default() };
    let (before, _) = search_scored(&es, &q, None, None);
    let mut set = Examples::default();
    add(&mut set, "bundle:acme/roadmap-prioritizer", "which supplier should we pick for laptops this year", None).unwrap();
    let (after, parts) = search_scored(&es, &q, None, Some(&set));
    let pos = |s: &crate::agent_registry::Search| targets(s).iter().position(|t| t == "bundle:acme/roadmap-prioritizer");
    assert!(pos(&after) < pos(&before) || (pos(&before).is_none() && pos(&after).is_some()), "{:?} then {:?}", targets(&before), targets(&after));
    assert_eq!(pos(&after), Some(0), "{:?}", targets(&after));
    assert!(parts[0].is_some_and(|p| p >= FLOOR), "{parts:?}");
    // An unrelated task is not moved.
    let other = Query { text: "design pricing tiers", limit: 5, ..Default::default() };
    assert_eq!(targets(&search_scored(&es, &other, None, Some(&set)).0), targets(&search_scored(&es, &other, None, None).0));
}

#[test]
fn the_twenty_first_example_drops_the_oldest_and_remove_leaves_no_text_or_vector() {
    let t = tempfile::tempdir().unwrap();
    let emb = crate::embed::testing::ConceptEmbedder::new(&[&["price", "pricing"]]);
    let mut set = Examples::default();
    let mut ids = Vec::new();
    for i in 0..21 {
        let (id, dropped) = add(&mut set, "role:strategist", &format!("price the plan number{i} canaryword{i}"), Some(&emb)).unwrap();
        assert_eq!(dropped, usize::from(i == 20));
        ids.push(id);
    }
    assert_eq!(set.examples.len(), PER_TARGET);
    assert!(!set.examples.iter().any(|e| e.id == ids[0]), "the oldest went");
    assert!(set.examples.iter().all(|e| e.vector.as_ref().is_some_and(|v| v.model == "test-concepts-v1")), "embedded by the local model given");
    // Another target's examples do not count toward this one's twenty.
    add(&mut set, "role:builder", "build it", None).unwrap();
    assert_eq!(set.examples.len(), PER_TARGET + 1);
    save(t.path(), &set).unwrap();
    let file = path(t.path());
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600, "operator-only permissions");
    assert_eq!(load(t.path()).unwrap(), set);
    let gone = set.examples.iter().find(|e| e.id == ids[5]).unwrap().clone();
    assert!(remove(&mut set, &gone.id));
    assert!(!remove(&mut set, &gone.id));
    save(t.path(), &set).unwrap();
    let raw = std::fs::read_to_string(&file).unwrap();
    assert!(!raw.contains("canaryword5") && !raw.contains(&gone.id), "the text and its record are gone");
    let left = load(t.path()).unwrap();
    assert!(left.examples.iter().all(|e| e.vector.as_ref().map(|v| v.v.clone()) != gone.vector.as_ref().map(|v| v.v.clone()) || e.text != gone.text));
    assert!(std::fs::read_dir(t.path().join("local")).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().ends_with(".tmp")), "no temporary copy is left");
}

#[test]
fn a_text_with_no_words_is_refused_and_text_is_kept_as_one_plain_line() {
    let mut set = Examples::default();
    assert!(add(&mut set, "role:builder", "  \n the \t", None).is_err());
    let (id, _) = add(&mut set, "role:builder", "fix the\nflaky\u{1b}[2J test", None).unwrap();
    let e = set.examples.iter().find(|e| e.id == id).unwrap();
    assert_eq!(e.text, "fix the flaky [2J test");
    assert!(add(&mut set, "role:builder", &"long ".repeat(400), None).unwrap().0.starts_with("ex_"));
    assert!(set.examples.iter().all(|e| e.text.chars().count() <= MAX_TEXT));
}

#[test]
fn a_vector_of_another_model_is_not_used_and_words_still_rank() {
    let emb = crate::embed::testing::ConceptEmbedder::new(&[&["supplier", "vendor"]]);
    let mut set = Examples::default();
    add(&mut set, "bundle:acme/roadmap-prioritizer", "pick a vendor for laptops", Some(&emb)).unwrap();
    set.examples[0].vector.as_mut().unwrap().model = "some-other-model".into();
    let s = Scorer::new(&set, "pick a vendor for laptops", Some(&emb));
    assert!(s.qvec.is_none(), "no query vector is made when no example has this model's vectors");
    assert!(s.part("bundle:acme/roadmap-prioritizer") > 0.9, "by words alone");
}

/// AC-A1-7 (`examples_stay_local`) and the provenance half of AC-A1-4: the module makes no network call and writes no log, the
/// daemon and the host surfaces cannot reach it, and `route.decided` holds no task text.
#[test]
fn ac_a1_7_examples_stay_local_and_no_surface_but_the_terminal_reaches_them() {
    let src = include_str!("route_examples.rs");
    let code = src.split("#[cfg(test)]").next().unwrap();
    for needle in ["reqwest", "TcpStream", "UdpSocket", "http", "egress", "hyper", "tracing::", "log::", "errorlog", "println!", "eprintln!", "append(", "open_hosted"] {
        assert!(!code.contains(needle), "route_examples.rs uses `{needle}`");
    }
    // The only files of the engine that touch the examples are the ranking's and the harness's, never a daemon method, an MCP
    // tool, a hook, the relay or the service.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let allowed = ["route_examples.rs", "route_examples_tests.rs", "agent_registry.rs", "route_any.rs", "role_cards.rs", "role_cards_tests.rs", "route_compare.rs", "route_compare_tests.rs", "lib.rs"];
    for f in std::fs::read_dir(&dir).unwrap().flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        if !name.ends_with(".rs") || allowed.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(f.path()).unwrap();
        assert!(!text.contains("route_examples"), "{name} reaches the examples");
    }
    // `agent_registry` and `route_any` only score with them: neither lists, adds or removes one.
    for (name, text) in [("agent_registry.rs", include_str!("agent_registry.rs")), ("route_any.rs", include_str!("route_any.rs"))] {
        let code = text.split("#[cfg(test)]").next().unwrap();
        for verb in ["route_examples::add", "route_examples::remove", "route_examples::save"] {
            assert!(!code.contains(verb), "{name} calls {verb}");
        }
    }
    // `route.decided` stays text-free: the facts it logs are the same keys as before, with no task.
    let r = crate::route_any::Routed { status: "ok", trigger: "none", threshold: 0.55, candidates: vec![], fallback: None };
    let facts = crate::route_any::decided_facts("pick a vendor for laptops", &r, None);
    let mut keys: Vec<&String> = facts.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["adopt", "confidence", "named", "ranked", "research_default", "target", "task_chars", "threshold"]);
    assert!(!facts.to_string().contains("vendor"));
}

/// AC-A1-7 as settled by draft erratum 041-A1-E1: with example scoring on, the answer the orchestrator reads and the
/// `registry.search` event carry the order and the total score only: no `example` part, and no example's text, id or count.
/// With scoring off, the order and the totals equal the cards-only ones, and the examples remain.
#[test]
fn ac_a1_7_agent_facing_results_carry_order_and_totals_only() {
    let t = tempfile::tempdir().unwrap();
    let ws = crate::workspace::tests::make_workspace(t.path());
    let mut set = Examples::default();
    let (id, _) = add(&mut set, "bundle:acme/x", "zebra-canary procurement of laptops", None).unwrap();
    save(&ws.dir, &set).unwrap();
    let ranked = |v: &serde_json::Value| v["candidates"].as_array().unwrap().iter().map(|c| (c["target"].to_string(), c["score"].to_string())).collect::<Vec<_>>();
    std::fs::write(ws.dir.join("config.toml"), "[routing]\nexamples = true\ncards = true\n").unwrap();
    for (n, args) in [(0, json!({"query": "procurement of laptops"})), (1, json!({"role_cards": "canonical", "query": "procurement of laptops"}))] {
        let (out, logged) = crate::agent_registry::run_search(&ws, &format!("m-ex/a{n}"), &args, None).unwrap();
        for s in [out.to_string(), logged.to_string()] {
            assert!(!s.contains("zebra") && !s.contains(&id) && !s.contains("\"example") && !s.contains("examples"), "{s}");
        }
    }
    // Off: the order and the totals equal those of a workspace with no examples at all, and the examples remain.
    std::fs::write(ws.dir.join("config.toml"), "[routing]\nexamples = false\ncards = true\n").unwrap();
    let (off, _) = crate::agent_registry::run_search(&ws, "m-ex/b", &json!({"query": "procurement of laptops"}), None).unwrap();
    assert_eq!(load(&ws.dir).unwrap(), set);
    std::fs::remove_file(path(&ws.dir)).unwrap();
    let (none, _) = crate::agent_registry::run_search(&ws, "m-ex/c", &json!({"query": "procurement of laptops"}), None).unwrap();
    assert_eq!(ranked(&off), ranked(&none));
}

#[test]
fn with_example_scoring_off_the_ranking_is_the_cards_only_ranking() {
    let es = pool();
    let mut set = Examples::default();
    add(&mut set, "bundle:acme/roadmap-prioritizer", "which supplier should we pick for laptops", None).unwrap();
    let q = Query { text: "which supplier should we pick for the office laptops", limit: 10, ..Default::default() };
    // `run_search` passes the examples only when the setting is a literal `true`; anything else is off, and off is `None`.
    for (text, on) in [("", false), ("[routing]\nexamples = false", false), ("[routing]\nexamples = \"yes\"", false), ("[routing]\nexamples = true", true)] {
        assert_eq!(crate::route_any::settings_in(text).examples, on, "{text}");
    }
    let (on, _) = search_scored(&es, &q, None, Some(&set));
    let (off, parts) = search_scored(&es, &q, None, None);
    assert_ne!(on, off, "the example moves the ranking while on");
    assert!(parts.iter().all(Option::is_none));
    assert_eq!(set.examples.len(), 1, "turning scoring off deletes nothing");
    // And `route` with no examples is `route` exactly.
    let roles = crate::route_any::tests::real_roles();
    let rq = Query { text: "price the team plan", limit: 5, ..Default::default() };
    assert_eq!(crate::route_any::route(&es, &roles, &rq, 0.55, None), crate::route_any::route_with(&es, &roles, &rq, 0.55, None, None));
}

#[test]
fn lift_is_monotone_bounded_and_zero_for_no_part() {
    assert_eq!(lift(0.4, 0.0), 0.4);
    assert!(lift(0.4, 1.0) > lift(0.4, 0.5) && lift(0.4, 1.0) <= 1.0);
    assert!(lift(1.0, 1.0) <= 1.0);
    assert!(lexical_similarity("pick a vendor", "pick a vendor") > 0.99);
    assert_eq!(lexical_similarity("pick a vendor", "design tiers"), 0.0);
}

/// Red-team read t_0206 (P0): the examples never go through a redirected `local/`, and a file that is not a private regular file
/// of this user is refused rather than read.
#[test]
fn a_symlinked_local_folder_or_a_shared_file_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let ws = t.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    std::os::unix::fs::symlink(outside.path(), ws.join("local")).unwrap();
    let mut set = Examples::default();
    add(&mut set, "role:builder", "fix the flaky test", None).unwrap();
    assert!(save(&ws, &set).unwrap_err().contains("symbolic link"));
    assert!(load(&ws).unwrap_err().contains("symbolic link"));
    assert!(update(&ws, |_| Ok(())).is_err());
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0, "nothing was written outside the workspace");

    let t = tempfile::tempdir().unwrap();
    save(t.path(), &set).unwrap();
    let file = path(t.path());
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(load(t.path()).unwrap_err().contains("0600"));
    std::fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(outside.path().join("x.json"), &file).unwrap();
    assert!(load(t.path()).is_err(), "a link in the file's place is not followed");
}

/// Red-team read t_0206 (P1): an add that waited at its prompt reloads under the lock, so it cannot restore an example removed
/// meanwhile.
#[test]
fn an_update_reloads_under_the_lock_and_keeps_a_removal_made_meanwhile() {
    let t = tempfile::tempdir().unwrap();
    let (a, _) = update(t.path(), |set| add(set, "role:builder", "fix the flaky test", None)).unwrap().value;
    let stale = load(t.path()).unwrap();
    update(t.path(), |set| if remove(set, &a) { Ok(()) } else { Err("gone".into()) }).unwrap();
    update(t.path(), |set| add_embedded(set, "role:writer", "draft the release notes", None)).unwrap();
    let now = load(t.path()).unwrap();
    assert!(stale.examples.iter().any(|e| e.id == a) && !now.examples.iter().any(|e| e.id == a), "{now:?}");
    assert_eq!(now.examples.len(), 1);
}

/// Red-team read t_0208: a FIFO in the file's or the lock's place is refused without blocking, a mode other than 0600 is refused,
/// a staging copy left by an interrupted write is gone after the next write, and ids have one form.
#[test]
fn non_regular_files_stale_staging_copies_and_ids() {
    let t = tempfile::tempdir().unwrap();
    let mut set = Examples::default();
    add(&mut set, "role:builder", "fix the flaky test", None).unwrap();
    save(t.path(), &set).unwrap();
    let file = path(t.path());
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o400)).unwrap();
    assert!(load(t.path()).is_err(), "exactly 0600");
    std::fs::remove_file(&file).unwrap();
    let fifo = |p: &std::path::Path| {
        let c = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: mkfifo with a valid NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    };
    fifo(&file);
    assert!(load(t.path()).is_err(), "a FIFO is refused, and the open did not block");
    std::fs::remove_file(&file).unwrap();
    // Every write is a locked transaction now, so the lock exists: put the FIFO in its place.
    std::fs::remove_file(t.path().join("local/.route-examples.lock")).unwrap();
    fifo(&t.path().join("local/.route-examples.lock"));
    assert!(update(t.path(), |_| Ok(())).is_err());
    std::fs::remove_file(t.path().join("local/.route-examples.lock")).unwrap();
    // An interrupted write's copy, under any staging name, holds old text; the next write removes it.
    std::fs::write(t.path().join("local/.route-examples.4242.tmp"), "fix the flaky test").unwrap();
    std::fs::write(t.path().join("local/.route-examples.staging.tmp"), "fix the flaky test").unwrap();
    update(t.path(), |s| { s.examples.clear(); Ok(()) }).unwrap();
    let left: Vec<String> = std::fs::read_dir(t.path().join("local")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect();
    assert!(left.iter().all(|n| !n.ends_with(".tmp")), "{left:?}");
    let (id, _) = add(&mut set, "role:writer", "draft notes", None).unwrap();
    assert!(is_id(&id));
    for bad in ["", "ex_", "ex_12345", "ex_ABCDEF1234", "fix the flaky test", "ex_0123456789a"] {
        assert!(!is_id(bad), "{bad}");
    }
}

/// Red-team read t_0208 (P0): `local/` swapped for a symbolic link after it was checked, and before the write, sends nothing
/// outside the workspace. The folder is opened once and every step after the check goes through that descriptor, so the write
/// lands in the folder that was checked.
#[test]
fn local_swapped_for_a_link_between_the_check_and_the_write_writes_nothing_outside() {
    let t = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let ws = t.path().join("ws");
    std::fs::create_dir_all(ws.join("local")).unwrap();
    for op in ["save", "update"] {
        let (w, o) = (ws.clone(), outside.path().to_path_buf());
        crate::route_examples::tests_hook::set(Some(Box::new(move || {
            std::fs::rename(w.join("local"), w.join("local.checked")).unwrap();
            std::os::unix::fs::symlink(&o, w.join("local")).unwrap();
        })));
        let mut set = Examples::default();
        add(&mut set, "role:builder", "fix the flaky test", None).unwrap();
        match op {
            "save" => save(&ws, &set).unwrap(),
            _ => update(&ws, |s| add(s, "role:writer", "draft the release notes", None)).map(|_| ()).unwrap(),
        }
        crate::route_examples::tests_hook::set(None);
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0, "{op}: nothing was written through the link");
        let kept = std::fs::read_to_string(ws.join("local.checked/route-examples.json")).unwrap();
        assert!(kept.contains("role:"), "{op}: the write landed in the checked folder");
        // Put the checked folder back for the next round.
        std::fs::remove_file(ws.join("local")).unwrap();
        std::fs::rename(ws.join("local.checked"), ws.join("local")).unwrap();
        std::fs::remove_file(ws.join("local/route-examples.json")).unwrap();
    }
    // A folder others can write is refused on its descriptor.
    std::fs::set_permissions(ws.join("local"), std::fs::Permissions::from_mode(0o777)).unwrap();
    assert!(load(&ws).unwrap_err().contains("no one else can write"));
}

fn raw(id: &str, target: &str, text: &str) -> Example {
    Example { id: id.into(), target: target.into(), text: text.into(), added_ms: 1, vector: None }
}

fn write_raw(ws: &std::path::Path, bytes: &[u8]) {
    std::fs::create_dir_all(ws.join("local")).unwrap();
    let p = path(ws);
    let _ = std::fs::remove_file(&p);
    std::fs::write(&p, bytes).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
}

/// Red-team read t_0213: reads are bounded (a byte cap on the file, then counts, field sizes, id form and uniqueness), the same
/// limits hold on write, and timestamps saturate.
#[test]
fn reads_and_writes_are_bounded_and_validated() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path();
    // Too large: refused unread.
    write_raw(ws, b"{}");
    std::fs::OpenOptions::new().write(true).open(path(ws)).unwrap().set_len(MAX_FILE_BYTES + 1).unwrap();
    assert!(load(ws).unwrap_err().contains("larger than"));
    let enc = |v: Vec<Example>| serde_json::to_vec(&Examples { examples: v }).unwrap();
    let cases: Vec<(&str, Vec<Example>)> = vec![
        ("malformed id", vec![raw("ex_XYZ", "role:builder", "fix the build")]),
        ("repeated id", vec![raw("ex_0000000001", "role:builder", "fix the build"), raw("ex_0000000001", "role:writer", "draft notes")]),
        ("bad target", vec![raw("ex_0000000001", "nobody", "fix the build")]),
        ("long text", vec![raw("ex_0000000001", "role:builder", "word ".repeat(400).trim())]),
        ("two lines", vec![raw("ex_0000000001", "role:builder", "fix\nthe build")]),
        ("bad vector", vec![Example { vector: Some(StoredVector { model: "m".into(), v: vec![] }), ..raw("ex_0000000001", "role:builder", "fix the build") }]),
        ("per target", (0..=PER_TARGET).map(|i| raw(&format!("ex_{i:010x}"), "role:builder", "fix the build")).collect()),
    ];
    for (name, v) in cases {
        write_raw(ws, &enc(v.clone()));
        let e = load(ws).unwrap_err();
        assert!(e.contains("breaks a limit") && !e.contains("fix the build"), "{name}: {e}");
        // The same limits on write: a change that would break one is refused and nothing is replaced.
        let _ = std::fs::remove_file(path(ws));
        let e = update(ws, |s| {
            s.examples = v.clone();
            Ok(())
        })
        .unwrap_err();
        assert!(e.contains("breaks a limit"), "{name}: {e}");
        assert!(!path(ws).exists(), "{name}");
    }
    // In all: more than MAX_EXAMPLES across targets.
    let many: Vec<Example> = (0..=MAX_EXAMPLES).map(|i| raw(&format!("ex_{i:010x}"), &format!("role:r{}", i / PER_TARGET), "fix the build")).collect();
    assert!(update(ws, |s| {
        s.examples = many;
        Ok(())
    })
    .unwrap_err()
    .contains(&MAX_EXAMPLES.to_string()));
    // Saturating time: a stored maximum does not overflow the next add.
    let mut set = Examples { examples: vec![Example { added_ms: u64::MAX, ..raw("ex_0000000001", "role:builder", "fix the build") }] };
    let (id, _) = add_embedded(&mut set, "role:writer", "draft notes", None).unwrap();
    assert_eq!(set.examples.iter().find(|e| e.id == id).unwrap().added_ms, u64::MAX);
}

/// Red-team read t_0213: the store and the lock are checked on their descriptors, and a second link (a hard link) to either is
/// refused.
#[test]
fn a_hard_linked_store_or_lock_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path();
    let mut set = Examples::default();
    add(&mut set, "role:builder", "fix the flaky test", None).unwrap();
    save(ws, &set).unwrap();
    let other = t.path().join("elsewhere.json");
    std::fs::hard_link(path(ws), &other).unwrap();
    assert!(load(ws).unwrap_err().contains("one link"));
    std::fs::remove_file(&other).unwrap();
    assert_eq!(load(ws).unwrap(), set);
    std::fs::hard_link(ws.join("local/.route-examples.lock"), t.path().join("lock-elsewhere")).unwrap();
    assert!(update(ws, |_| Ok(())).unwrap_err().contains("lock"));
}

/// Red-team read t_0213: every write is one locked transaction with its own staging name; a stale staging copy (a regular file
/// of this user) is removed under the lock, a link under a staging name is left alone and never followed, a cleanup that fails
/// is an error before anything is written, and a folder sync that fails after the rename is reported as "replaced, durability
/// unconfirmed", not as a failure.
#[test]
fn staging_cleanup_and_durability_are_reported() {
    let t = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let ws = t.path();
    let c = update(ws, |s| add(s, "role:builder", "fix the flaky test", None)).unwrap();
    assert!(c.durable.is_ok());
    // A link under a staging name, to an outside file: left alone, and the outside file is untouched.
    std::fs::write(outside.path().join("keep"), "outside").unwrap();
    std::os::unix::fs::symlink(outside.path().join("keep"), ws.join("local/.route-examples.link.tmp")).unwrap();
    std::fs::write(ws.join("local/.route-examples.old.tmp"), "fix the flaky test").unwrap();
    update(ws, |_| Ok(())).unwrap();
    assert!(!ws.join("local/.route-examples.old.tmp").exists(), "a stale copy is removed");
    assert!(std::fs::symlink_metadata(ws.join("local/.route-examples.link.tmp")).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(outside.path().join("keep")).unwrap(), "outside");
    std::fs::remove_file(ws.join("local/.route-examples.link.tmp")).unwrap();
    // A stale copy that cannot be removed (the folder is read-only): an error, and the file is unchanged.
    std::fs::write(ws.join("local/.route-examples.old.tmp"), "fix the flaky test").unwrap();
    let before = std::fs::read(path(ws)).unwrap();
    std::fs::set_permissions(ws.join("local"), std::fs::Permissions::from_mode(0o500)).unwrap();
    let e = update(ws, |s| {
        s.examples.clear();
        Ok(())
    })
    .unwrap_err();
    std::fs::set_permissions(ws.join("local"), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(e.contains("could not be removed") && e.contains("nothing was written"), "{e}");
    assert_eq!(std::fs::read(path(ws)).unwrap(), before);
    std::fs::remove_file(ws.join("local/.route-examples.old.tmp")).unwrap();
    // The folder sync fails after the rename: committed, the change in place, durability reported unconfirmed.
    crate::route_examples::tests_hook::set_fail_sync();
    let c = update(ws, |s| {
        s.examples.clear();
        Ok(())
    })
    .unwrap();
    assert!(c.durable.unwrap_err().contains("was replaced"));
    assert!(load(ws).unwrap().examples.is_empty());
    let left: Vec<String> = std::fs::read_dir(ws.join("local")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect();
    assert!(left.iter().all(|n| !n.ends_with(".tmp")), "{left:?}");
}

struct Panics;

impl crate::embed::Embedder for Panics {
    fn model_id(&self) -> &str {
        "panics"
    }
    fn dim(&self) -> usize {
        3
    }
    fn min_similarity(&self) -> f32 {
        0.0
    }
    fn embed_documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        panic!("cannot embed {}", texts[0])
    }
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, String> {
        Err(format!("cannot embed {text}"))
    }
}

/// Red-team read t_0213: `Debug` never shows an example's text, and a panic in the embedder that quotes the text is caught; its
/// payload is dropped and the example is kept without a vector.
#[test]
fn debug_is_redacted_and_an_embedder_panic_drops_the_text() {
    let mut set = Examples::default();
    let (id, _) = add(&mut set, "role:builder", "zebra-canary fix the flaky test", Some(&Panics)).unwrap();
    assert!(set.examples[0].vector.is_none());
    let shown = format!("{set:?} {:?}", set.examples[0]);
    assert!(shown.contains(&id) && shown.contains("<redacted>") && !shown.contains("zebra"), "{shown}");
    assert!(embed("zebra-canary", Some(&Panics)).is_none());
}

/// Red-team read t_0217: one redacting panic hook for the process, installed once. A panic inside `embed` prints the fixed line
/// and not its text; a panic on an unrelated thread still reaches the previous hook with its message. Run in a child process of
/// this test binary, so the hook never touches the other tests' panics.
#[test]
fn the_redacting_hook_hides_an_embed_panic_and_passes_other_panics_on() {
    if std::env::var_os("DELPHI_TEST_REDACT_CHILD").is_some() {
        assert!(embed("zebra-canary text", Some(&Panics)).is_none());
        let other = std::thread::spawn(|| panic!("unrelated-canary panic")).join();
        assert!(other.is_err());
        assert!(embed("zebra-canary again", Some(&Panics)).is_none());
        return;
    }
    let o = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "route_examples::tests::the_redacting_hook_hides_an_embed_panic_and_passes_other_panics_on", "--nocapture", "--test-threads=1"])
        .env("DELPHI_TEST_REDACT_CHILD", "1")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}{err}");
    assert!(err.contains("unrelated-canary panic"), "an unrelated panic is still reported: {err}");
    assert_eq!(err.matches(REDACTED_PANIC).count(), 2, "{err}");
    assert!(!err.contains("zebra") && !out.contains("zebra"), "{err}");
}

/// Red-team read t_0217: a file past the read limits is never silently trimmed. Ranking refuses it and ranks without examples;
/// the operator's listing shows every entry by id and target; `operator_remove` works on it (within a hard ceiling) and keeps
/// every other entry, malformed ones included.
#[test]
fn an_over_limit_store_is_listed_and_trimmed_by_the_operator_and_ignored_by_ranking() {
    let t = tempfile::tempdir().unwrap();
    let ws = crate::workspace::tests::make_workspace(t.path());
    // Over the count, with one malformed entry among them.
    let mut list: Vec<serde_json::Value> = (0..=MAX_EXAMPLES).map(|i| serde_json::to_value(raw(&format!("ex_{i:010x}"), &format!("role:r{}", i / PER_TARGET), "procurement of laptops")).unwrap()).collect();
    list.push(json!({"id": 7, "note": "malformed"}));
    write_raw(&ws.dir, &serde_json::to_vec(&json!({"examples": list})).unwrap());
    assert!(load(&ws.dir).is_err(), "ranking refuses it");
    std::fs::write(ws.dir.join("config.toml"), "[routing]\nexamples = true\n").unwrap();
    let ranked = |key: &str| crate::agent_registry::run_search(&ws, key, &json!({"query": "procurement of laptops"}), None).unwrap().0["candidates"].clone();
    let with_file = ranked("m-over/a");
    match operator_view(&ws.dir).unwrap() {
        OperatorView::Recovery { rows, reason } => {
            assert_eq!(rows.len(), MAX_EXAMPLES + 2, "nothing dropped");
            assert_eq!((rows[0].position, rows[0].id.as_deref(), rows[0].target.as_deref()), (1, Some("ex_0000000000"), Some("role:r0")));
            assert_eq!((rows.last().unwrap().id.clone(), rows.last().unwrap().target.clone()), (None, None));
            // Why the strict read refused it (here the malformed entry fails first); never a text.
            assert!(!reason.is_empty() && !reason.contains("procurement"), "{reason}");
        }
        v => panic!("{v:?}"),
    }
    let c = operator_remove(&ws.dir, "ex_0000000000").unwrap();
    assert!(c.durable.is_ok());
    let b = std::fs::read(path(&ws.dir)).unwrap();
    let left: serde_json::Value = serde_json::from_slice(&b).unwrap();
    assert_eq!(left["examples"].as_array().unwrap().len(), MAX_EXAMPLES + 1, "one removed, the malformed entry kept");
    assert!(operator_remove(&ws.dir, "ex_0000000000").unwrap_err().contains("no example"));
    // Ranking with the over-limit file equals ranking with no examples.
    std::fs::rename(path(&ws.dir), t.path().join("aside.json")).unwrap();
    assert_eq!(with_file, ranked("m-over/b"));
    // Over the size limit but under the hard ceiling: listed; past the ceiling: refused even to the operator.
    let big: Vec<serde_json::Value> = (0..300).map(|i| serde_json::to_value(Example { vector: Some(StoredVector { model: "m".into(), v: vec![0.123_456_79; 4096] }), ..raw(&format!("ex_{i:010x}"), &format!("role:r{}", i / PER_TARGET), "fix the build") }).unwrap()).collect();
    let bytes = serde_json::to_vec(&json!({"examples": big})).unwrap();
    assert!(bytes.len() as u64 > MAX_FILE_BYTES && (bytes.len() as u64) < RECOVERY_MAX_BYTES, "{}", bytes.len());
    write_raw(&ws.dir, &bytes);
    assert!(load(&ws.dir).unwrap_err().contains("larger than"));
    assert!(matches!(operator_view(&ws.dir).unwrap(), OperatorView::Recovery { ref rows, .. } if rows.len() == 300));
    std::fs::OpenOptions::new().write(true).open(path(&ws.dir)).unwrap().set_len(RECOVERY_MAX_BYTES + 1).unwrap();
    assert!(operator_view(&ws.dir).unwrap_err().contains("larger than"));
    assert!(operator_remove(&ws.dir, "ex_0000000001").unwrap_err().contains("larger than"));
}

/// Red-team read t_0217: a staging check that fails for a reason other than "gone" is an error, and a staging path is removed
/// only if this transaction created it (a name already taken, here by a link, is left as it was).
#[test]
fn staging_checks_report_errors_and_only_this_transactions_copy_is_removed() {
    let t = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let ws = t.path();
    update(ws, |s| add(s, "role:builder", "fix the flaky test", None)).unwrap();
    std::fs::write(ws.join("local/.route-examples.old.tmp"), "fix the flaky test").unwrap();
    crate::route_examples::tests_hook::set_fstatat_errno(libc::EACCES);
    let e = update(ws, |_| Ok(())).unwrap_err();
    assert!(e.contains("cannot be checked") && e.contains("nothing was written"), "{e}");
    crate::route_examples::tests_hook::set_fstatat_errno(libc::ENOENT);
    update(ws, |_| Ok(())).unwrap();
    // The staging name is taken by a link (stale cleanup leaves links alone): the create fails, and the link is not removed.
    std::fs::write(outside.path().join("keep"), "outside").unwrap();
    std::os::unix::fs::symlink(outside.path().join("keep"), ws.join("local/.route-examples.taken.tmp")).unwrap();
    crate::route_examples::tests_hook::set_staging_name(".route-examples.taken.tmp");
    let e = update(ws, |_| Ok(())).unwrap_err();
    assert!(e.contains("nothing was replaced") && !e.contains("could not be removed"), "{e}");
    assert!(std::fs::symlink_metadata(ws.join("local/.route-examples.taken.tmp")).unwrap().file_type().is_symlink(), "not ours: left alone");
    assert_eq!(std::fs::read_to_string(outside.path().join("keep")).unwrap(), "outside");
}

fn rows(ws: &std::path::Path) -> Vec<Row> {
    match operator_view(ws).unwrap() {
        OperatorView::Recovery { rows, .. } => rows,
        v => panic!("{v:?}"),
    }
}

/// Red-team read t_0220: recovery keeps every untouched entry and the top level byte for byte (here an entry with a repeated
/// key and odd spacing survives exactly), and `--remove` names one row unambiguously: an id that is missing or repeated is
/// refused (a repeated one needs the row selector), and a selector made stale by a change in between is refused.
#[test]
fn recovery_keeps_untouched_bytes_and_selects_exactly_one_row() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path();
    let kept = r#"{"id":"ex_00000000aa",  "id":"ex_00000000aa","target":"role:writer","text":"draft notes","added_ms":1}"#;
    let text = format!(
        "{{ \"note\" : \"kept as is\",\n  \"examples\": [\n    {kept},\n    {},\n    {},\n    {}\n  ]\n}}\n",
        r#"{"id":"ex_00000000bb","target":"role:builder","text":"fix the build","added_ms":2}"#,
        r#"{"id":"ex_00000000cc","target":"role:builder","text":"fix the build","added_ms":3}"#,
        r#"{"id":"ex_00000000cc","target":"role:scout","text":"find sources","added_ms":4}"#
    );
    write_raw(ws, text.as_bytes());
    assert!(load(ws).is_err(), "repeated ids put it over its limits");
    let listed = rows(ws);
    assert_eq!(listed.len(), 4);
    assert!(listed.iter().all(|r| is_selector(&r.selector())));
    // Missing and repeated ids.
    assert!(operator_remove(ws, "ex_00000000dd").unwrap_err().contains("no example"));
    assert!(operator_remove(ws, "ex_00000000cc").unwrap_err().contains("names 2 entries"));
    // By id, where it is unique: only that entry and one separator go.
    operator_remove(ws, "ex_00000000bb").unwrap();
    let after = std::fs::read_to_string(path(ws)).unwrap();
    assert!(after.contains(kept), "the entry with a repeated key is byte for byte: {after}");
    assert!(after.starts_with("{ \"note\" : \"kept as is\",\n  \"examples\": [\n    "), "the top level is byte for byte: {after}");
    assert!(!after.contains("ex_00000000bb"));
    assert_eq!(rows(ws).len(), 3);
    // A selector listed before a change is stale after it; a fresh one removes exactly that row.
    let stale = listed[2].selector();
    assert!(operator_remove(ws, &stale).unwrap_err().contains("stale"));
    let now = rows(ws);
    let scout = now.iter().find(|r| r.target.as_deref() == Some("role:scout")).unwrap().selector();
    operator_remove(ws, &scout).unwrap();
    let after = std::fs::read_to_string(path(ws)).unwrap();
    assert!(after.contains(kept) && after.contains("role:builder") && !after.contains("role:scout"), "{after}");
    serde_json::from_str::<serde_json::Value>(&after).unwrap();
    // The last entry and then the only one go cleanly too.
    let last = rows(ws).last().unwrap().selector();
    operator_remove(ws, &last).unwrap();
    let only = rows_or_full(ws);
    assert_eq!(only, 1);
}

fn rows_or_full(ws: &std::path::Path) -> usize {
    match operator_view(ws).unwrap() {
        OperatorView::Recovery { rows, .. } => rows.len(),
        OperatorView::Full(s) => s.examples.len(),
    }
}

/// Red-team read t_0221: a selector is bound to the whole file it was listed from, so of two identical adjacent rows the one
/// named is never confused with the other after a change; the root must be an object (`[[null]]` is refused and left as is);
/// and when an entry cannot be read for its id, removing by id is refused (a repeat could hide there) and points to the selector.
#[test]
fn selectors_bind_the_snapshot_roots_are_objects_and_unreadable_ids_block_removal_by_id() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path();
    let twin = r#"{"id":"ex_00000000ee","target":"role:builder","text":"fix the build","added_ms":2}"#;
    let text = format!("{{\"examples\":[{},{twin},{twin}]}}", r#"{"id":"ex_00000000aa","target":"role:writer","text":"draft notes","added_ms":1}"#);
    write_raw(ws, text.as_bytes());
    let listed = rows(ws);
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[1].hash, listed[2].hash, "identical rows hash alike");
    assert!(listed.iter().all(|r| is_selector(&r.selector()) && r.file_hash.len() == 16 && r.hash.len() == 16));
    // Remove the first twin; the second twin's old selector now points at a row whose own hash still matches, but the file
    // is not the one it was listed from: refused.
    operator_remove(ws, &listed[1].selector()).unwrap();
    let e = operator_remove(ws, &listed[2].selector()).unwrap_err();
    assert!(e.contains("stale"), "{e}");
    // One twin is gone, so the file is within its limits again and lists in full.
    assert_eq!(rows_or_full(ws), 2);
    // An object root only.
    write_raw(ws, b"[[null]]");
    let e = operator_remove(ws, "ex_00000000aa").unwrap_err();
    assert!(e.contains("JSON object"), "{e}");
    assert!(operator_view(ws).unwrap_err().contains("JSON object"));
    assert_eq!(std::fs::read(path(ws)).unwrap(), b"[[null]]", "left unchanged");
    // A hidden duplicate: an entry the value parser cannot read (a number out of range) that repeats an id.
    let hidden = r#"{"id":"ex_00000000cc","target":"role:scout","n":1e999}"#;
    let text = format!("{{\"examples\":[{},{hidden}]}}", r#"{"id":"ex_00000000cc","target":"role:builder","text":"fix the build","added_ms":3}"#);
    write_raw(ws, text.as_bytes());
    let listed = rows(ws);
    assert!(listed[0].readable && !listed[1].readable && listed[1].id.is_none());
    let e = operator_remove(ws, "ex_00000000cc").unwrap_err();
    assert!(e.contains("cannot be read for its id") && e.contains("selector"), "{e}");
    assert_eq!(std::fs::read_to_string(path(ws)).unwrap(), text, "nothing removed");
    operator_remove(ws, &listed[1].selector()).unwrap();
    assert!(!std::fs::read_to_string(path(ws)).unwrap().contains("1e999"));
}
