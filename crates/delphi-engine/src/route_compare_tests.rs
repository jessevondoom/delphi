use super::*;
use crate::route_examples as rx;

fn entry(agent: &str, role: &str, tags: &[&str], summary: &str) -> RegEntry {
    RegEntry {
        target: format!("bundle:acme/{agent}"),
        bundle: "acme".into(),
        agent: agent.into(),
        host_role: role.into(),
        domain: "acme/general".into(),
        summary: summary.into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        not_for: Vec::new(),
        weighted: Vec::new(),
    }
}

/// Picks the first candidate of the first tool result, as a stand-in for a model: it spends nothing.
struct FirstShown;

impl Picker for FirstShown {
    fn model(&self) -> String {
        "stub-first-shown".into()
    }
    fn pick(&self, v: &View) -> Result<Option<String>, String> {
        Ok(v.results.first().cloned())
    }
}

#[test]
fn every_arm_is_reported_with_misses_and_wrong_picks_apart_and_the_model_named() {
    let bundle = vec![entry("cmake-fixer", "builder", &["cmake", "build"], "Fixes CMake builds"), entry("pricing-analyst", "strategist", &["pricing"], "Prices plans")];
    let roles = crate::route_any::tests::real_roles();
    let cards: BTreeMap<String, Card> = bundle.iter().map(|e| (e.target.clone(), crate::role_cards::of_bundle_agent(None, e))).collect();
    let mut examples = Examples::default();
    rx::add(&mut examples, "bundle:acme/pricing-analyst", "how much should the starter tier cost", None).unwrap();
    let f = Fixture { bundle: &bundle, cards: &cards, roles: &roles, examples: &examples, emb: None, prefix: "- bundle:acme/cmake-fixer (runs as builder)\n- bundle:acme/pricing-analyst (runs as strategist)".into() };
    let set = parse_set(r#"[
        {"task": "the cmake build fails on the toolchain", "target": "bundle:acme/cmake-fixer"},
        {"task": "write a sonnet about autumn", "target": "bundle:acme/poet"},
        {"task": "the cmake build fails on linking", "target": "builder"},
        {"task": "threat model the webhook", "target": "red-team"}
    ]"#)
    .unwrap();
    assert_eq!(set[3].target, "role:red-team", "a bare role id is a role target");
    let r = compare(&f, &set, &FirstShown).unwrap();
    assert_eq!(r.model, "stub-first-shown");
    assert_eq!(r.arms.len(), 4);
    for (arm, a) in &r.arms {
        assert_eq!(a.n, 4, "{arm:?}");
        assert_eq!(a.hits + a.misses + a.wrong, a.n, "{arm:?}");
    }
    let today = &r.arms[&Arm::Today];
    assert_eq!(today.hits, 1, "{today:?}");
    assert!(today.missed_tasks.iter().any(|t| t.contains("sonnet")), "an agent no arm shows is a miss: {today:?}");
    assert!(today.wrong_tasks.iter().any(|(t, _)| t.contains("linking")), "shown and not chosen is a wrong pick: {today:?}");
    let j = r.to_json();
    assert_eq!(j["model"], "stub-first-shown");
    assert!(j["arms"].as_array().unwrap().iter().all(|a| a["misses"].is_number() && a["wrong_picks"].is_number() && a["end_to_end_hit_rate"].is_number()));
}

#[test]
fn the_same_candidate_run_shows_todays_candidates_in_todays_order_with_cards() {
    let mut bundle: Vec<RegEntry> = (0..8).map(|i| entry(&format!("build-agent-{i}"), "builder", &["build"], "Builds things")).collect();
    // Unrelated agents, so the word `build` tells the builders apart from the rest.
    bundle.extend((0..24).map(|i| entry(&format!("poet-{i}"), "writer", &["poem"], "Writes verse")));
    let roles = crate::route_any::tests::real_roles();
    let cards: BTreeMap<String, Card> = bundle.iter().map(|e| (e.target.clone(), crate::role_cards::of_bundle_agent(None, e))).collect();
    let examples = Examples::default();
    let f = Fixture { bundle: &bundle, cards: &cards, roles: &roles, examples: &examples, emb: None, prefix: String::new() };
    let a = view(&f, Arm::Today, "fix the build");
    let same = view(&f, Arm::SameWithCards, "fix the build");
    let b = view(&f, Arm::Cards, "fix the build");
    assert_eq!(a.results, same.results, "same candidates, same order");
    assert_eq!(a.results.len(), TODAY_LIMIT);
    assert!(!a.prompt.contains("\"card\"") && same.prompt.contains("\"card\""));
    assert!(same.prompt.contains(&ar::tool_def_for(false).description), "the same tool as today");
    assert!(b.results.len() > a.results.len(), "arm (b) shows more: bundle candidates and the canonical roles' cards");
    assert!(b.prompt.contains("\"role_cards\":\"canonical\""));
}

#[test]
fn a_task_that_is_an_example_or_a_near_duplicate_refuses_the_run() {
    let mut examples = Examples::default();
    rx::add(&mut examples, "role:builder", "fix the flaky console test", None).unwrap();
    let set = parse_set(r#"[{"task": "fix the flaky console test now", "target": "builder"}]"#).unwrap();
    let e = check_frozen(&set, &examples).unwrap_err();
    assert!(e.contains("row 0") && !e.contains("flaky"), "names the row, not the text: {e}");
    assert!(check_frozen(&parse_set(r#"[{"task": "price the team plan", "target": "strategist"}]"#).unwrap(), &examples).is_ok());
    assert!(parse_set(r#"[{"task": ""}]"#).is_err());
}

#[test]
fn a_reply_is_read_for_the_first_target_it_names() {
    let roles = crate::route_any::tests::real_roles();
    let known = vec!["bundle:acme/cmake-fixer".to_string()];
    assert_eq!(target_in("I would pick `bundle:acme/cmake-fixer`.", &known, &roles).as_deref(), Some("bundle:acme/cmake-fixer"));
    assert_eq!(target_in("strategist", &known, &roles).as_deref(), Some("role:strategist"));
    assert_eq!(target_in("no idea", &known, &roles), None);
}

/// A picker that runs the operator's command with the prompt on stdin and reads the target from its stdout.
struct CommandPicker {
    command: String,
    model: String,
    known: Vec<String>,
    roles: Vec<RoleRow>,
}

impl Picker for CommandPicker {
    fn model(&self) -> String {
        self.model.clone()
    }
    fn pick(&self, v: &View) -> Result<Option<String>, String> {
        use std::io::Write;
        let mut child = std::process::Command::new("/bin/sh").arg("-c").arg(&self.command).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        child.stdin.take().ok_or("no stdin")?.write_all(v.prompt.as_bytes()).map_err(|e| e.to_string())?;
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        Ok(target_in(&String::from_utf8_lossy(&out.stdout), &self.known, &self.roles))
    }
}

/// The matched comparison of `specs/041` §14 item 6, on the operator's labelled set. **Opt-in and ignored**: it spends the
/// tokens of whatever model the operator's command calls, so it runs only by hand:
///
/// ```sh
/// DELPHI_ROUTE_COMPARE_WS=<workspace dir> DELPHI_ROUTE_COMPARE_SET=<labelled.json> \
/// DELPHI_ROUTE_COMPARE_MODEL=<model name> DELPHI_ROUTE_COMPARE_PICKER='<command: prompt on stdin, target on stdout>' \
/// cargo test -p delphi-engine --lib route_compare::tests::matched_comparison_on_a_labelled_set -- --ignored --nocapture
/// ```
///
/// The set is a JSON list of `{"task", "target", "also_ok"?}`, labelled before any arm runs; the workspace's examples are frozen
/// for the run. It prints the report as JSON: per arm, the end-to-end hit rate, misses and wrong picks, and the model's name.
#[test]
#[ignore = "opt-in: spends a model's tokens through the operator's own command"]
fn matched_comparison_on_a_labelled_set() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
    let dir = std::path::PathBuf::from(var("DELPHI_ROUTE_COMPARE_WS"));
    let home = dir.parent().and_then(|p| p.parent()).expect("a workspace dir is <home>/workspaces/<name>").to_path_buf();
    let ws = crate::workspace::WorkspacePaths { home: home.clone(), dir: dir.clone() };
    let set = parse_set(&std::fs::read_to_string(var("DELPHI_ROUTE_COMPARE_SET")).unwrap()).unwrap();
    let reg = ar::registry(&ws);
    let roles = crate::route_any::role_rows(&crate::mcp_packs::Packs::new(ws.clone())).unwrap();
    let cards = crate::role_cards::bundle_cards(&ws, &reg.entries.iter().collect::<Vec<_>>());
    let examples = rx::load(&dir).unwrap();
    let emb = crate::embed::open_default(Some(&home)).ok().flatten();
    let listing = if reg.entries.len() > crate::bundle_load::CATALOG_MAX { ar::domain_index(&reg) } else { crate::bundle_load::catalog(&ws) };
    let prefix = format!("{listing}\nThe canonical roles stay dispatchable by name: {}.", roles.iter().map(|r| r.id.as_str()).collect::<Vec<_>>().join(", "));
    let f = Fixture { bundle: &reg.entries, cards: &cards, roles: &roles, examples: &examples, emb: emb.as_deref(), prefix };
    let mut known: Vec<String> = reg.entries.iter().map(|e| e.target.clone()).collect();
    known.extend(roles.iter().map(|r| format!("role:{}", r.id)));
    let picker = CommandPicker { command: var("DELPHI_ROUTE_COMPARE_PICKER"), model: var("DELPHI_ROUTE_COMPARE_MODEL"), known, roles: roles.clone() };
    let set_path = std::path::PathBuf::from(var("DELPHI_ROUTE_COMPARE_SET"));
    let kind = kind_of(Some(&set_path), &set);
    let r = compare(&f, &set, &picker).unwrap();
    println!("set kind: {}", kind.label());
    println!("{}", serde_json::to_string_pretty(&r.to_json()).unwrap());
    match decide(kind, &r) {
        Ok(d) => println!("decision (§14 item 6): cards default on {}, example scoring default on {}", d.cards_default_on, d.examples_default_on),
        Err(e) => println!("no decision: {e}"),
    }
}

fn repo(p: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(p)
}

#[test]
fn the_spent_sets_are_recognised_and_the_decision_refuses_them() {
    let tune = parse_set(&std::fs::read_to_string(repo("crates/delphi-engine/tests/fixtures/route/real_tune.json")).unwrap()).unwrap();
    let holdout = parse_set(&std::fs::read_to_string(repo("crates/delphi-engine/tests/fixtures/route/real_holdout.json")).unwrap()).unwrap();
    let scale = parse_set(&std::fs::read_to_string(repo("dev/bundles/scale-research-org/evals/routing-tasks.json")).unwrap()).unwrap();
    assert!(tune.len() >= 70 && holdout.len() >= 70 && scale.len() >= 40, "{} {} {}", tune.len(), holdout.len(), scale.len());
    assert!(scale[0].target.starts_with("bundle:scale-research-org/"), "{:?}", scale[0]);
    // By content, whatever the file is called: a copy of a spent set, or a fresh set with one spent task in it, is still spent.
    assert_eq!(kind_of(None, &tune), SetKind::TunedOn);
    assert_eq!(kind_of(Some(std::path::Path::new("/tmp/x.json")), &holdout), SetKind::SeenSupporting);
    assert_eq!(kind_of(None, &scale), SetKind::DelegatedLabels);
    let mut mixed = parse_set(r#"[{"task": "a task nobody has labelled before", "target": "builder"}]"#).unwrap();
    assert_eq!(kind_of(None, &mixed), SetKind::Fresh);
    mixed.push(holdout[3].clone());
    assert_eq!(kind_of(None, &mixed), SetKind::SeenSupporting);
    let r = Report { model: "m".into(), arms: Arm::ALL.iter().map(|a| (*a, ArmReport { n: 1, hits: usize::from(*a != Arm::Today), ..Default::default() })).collect() };
    for k in [SetKind::TunedOn, SetKind::SeenSupporting, SetKind::DelegatedLabels] {
        let e = decide(k, &r).unwrap_err();
        assert!(e.contains(k.label()) && e.contains("decides nothing"), "{e}");
    }
    let d = decide(SetKind::Fresh, &r).unwrap();
    assert!(d.cards_default_on && !d.examples_default_on, "(c) must beat (b) as well: {d:?}");
}

/// The retrieval half of the arms on the existing labelled sets, with no model (the coordinator's addition to S5, 2026-12-23):
/// who is shown, where, and at what size. Each set is labelled for what it is; none decides on or off. Printed with
/// `--nocapture`; `DELPHI_ROUTE_LABELS=<operator labels file>` takes the tune split, with its `also_ok`, from that file.
#[test]
fn retrieval_on_the_existing_labelled_sets() {
    let roles = crate::route_any::tests::real_roles();
    let none = Examples::default();
    let empty = BTreeMap::new();
    let tune = match std::env::var("DELPHI_ROUTE_LABELS") {
        Ok(p) => parse_set_split(&std::fs::read_to_string(p).unwrap(), Some("tune")).unwrap(),
        Err(_) => parse_set(&std::fs::read_to_string(repo("crates/delphi-engine/tests/fixtures/route/real_tune.json")).unwrap()).unwrap(),
    };
    let holdout = parse_set(&std::fs::read_to_string(repo("crates/delphi-engine/tests/fixtures/route/real_holdout.json")).unwrap()).unwrap();
    let scale = parse_set(&std::fs::read_to_string(repo("dev/bundles/scale-research-org/evals/routing-tasks.json")).unwrap()).unwrap();
    let (bundle, cards) = entries_from_dir(&repo("dev/bundles/scale-research-org")).unwrap();
    assert_eq!(bundle.len(), 80);
    let canonical = Fixture { bundle: &[], cards: &empty, roles: &roles, examples: &none, emb: None, prefix: String::new() };
    let scaled = Fixture { bundle: &bundle, cards: &cards, roles: &roles, examples: &none, emb: None, prefix: String::new() };
    for (name, set, f) in [("S4 tune split", &tune, &canonical), ("S4 holdout", &holdout, &canonical), ("scale bundle", &scale, &scaled)] {
        let kind = kind_of(None, set);
        assert_ne!(kind, SetKind::Fresh, "{name} is spent");
        let r = retrieval(f, set);
        assert_eq!(r.len(), 4);
        for (arm, x) in &r {
            assert_eq!(x.n, set.len());
            assert!(x.at1 <= x.at3 && x.at3 <= x.at5 && x.at5 <= x.shown && x.shown <= x.n, "{name} {arm:?} {x:?}");
        }
        // Arm (a) shows bundle agents only, so a canonical label is never in its results; arm (b) adds every canonical card.
        if f.bundle.is_empty() {
            assert_eq!(r[&Arm::Today].shown, 0);
            assert_eq!(r[&Arm::Cards].shown, set.len());
        }
        assert_eq!(r[&Arm::Today].shown, r[&Arm::SameWithCards].shown, "the same candidates");
        println!("{name} [{}]: {}", kind.label(), serde_json::to_string(&r.iter().map(|(a, x)| (a.name(), x.to_json())).collect::<BTreeMap<_, _>>()).unwrap());
    }
}
