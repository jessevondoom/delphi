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
    let r = compare_loose(&f, &set, &FirstShown).unwrap();
    assert_eq!(r.model, "stub-first-shown");
    assert_eq!(r.set(), &SetEvidence::Loose { kind: SetKind::ProvenanceUnknown });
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
/// For a decision, the set follows the strict schema of [`parse_decision_set`] (`{"task", "operator_label", "also_ok"?}`) and
/// `DELPHI_ROUTE_COMPARE_MANIFEST` names its manifest, written before the run with [`manifest_for`]; without a manifest the set
/// is read loosely and the report decides nothing. The workspace's examples are frozen for the run. It prints the report as JSON: per arm, the end-to-end hit rate, misses and wrong picks, and the model's name.
#[test]
#[ignore = "opt-in: spends a model's tokens through the operator's own command"]
fn matched_comparison_on_a_labelled_set() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("set {k}"));
    let dir = std::path::PathBuf::from(var("DELPHI_ROUTE_COMPARE_WS"));
    let home = dir.parent().and_then(|p| p.parent()).expect("a workspace dir is <home>/workspaces/<name>").to_path_buf();
    let ws = crate::workspace::WorkspacePaths { home: home.clone(), dir: dir.clone() };
    let reg = ar::registry(&ws);
    let roles = crate::route_any::role_rows(&crate::mcp_packs::Packs::new(ws.clone())).unwrap();
    let cards = crate::role_cards::bundle_cards(&ws, &reg.entries.iter().collect::<Vec<_>>());
    let examples = rx::load(&dir).unwrap();
    let emb = crate::embed::open_default(Some(&home)).ok().flatten();
    let listing = if reg.entries.len() > crate::bundle_load::CATALOG_MAX { ar::domain_index(&reg) } else { crate::bundle_load::catalog(&ws) };
    let prefix = format!("{listing}\nThe canonical roles stay dispatchable by name: {}.", roles.iter().map(|r| r.id.as_str()).collect::<Vec<_>>().join(", "));
    let f = Fixture { bundle: &reg.entries, cards: &cards, roles: &roles, examples: &examples, emb: emb.as_ref(), prefix };
    let mut known: Vec<String> = reg.entries.iter().map(|e| e.target.clone()).collect();
    known.extend(roles.iter().map(|r| format!("role:{}", r.id)));
    let picker = CommandPicker { command: var("DELPHI_ROUTE_COMPARE_PICKER"), model: var("DELPHI_ROUTE_COMPARE_MODEL"), known, roles: roles.clone() };
    // A decision needs the operator's manifest, written before this run (`DELPHI_ROUTE_COMPARE_MANIFEST`); without one the set is
    // read loosely and the report decides nothing.
    let r = match std::env::var("DELPHI_ROUTE_COMPARE_MANIFEST") {
        Ok(m) => {
            let ds = parse_decision_set(&std::fs::read_to_string(var("DELPHI_ROUTE_COMPARE_SET")).unwrap(), &std::fs::read_to_string(m).unwrap(), &picker.known).unwrap();
            // The provider-backed picker: the operator's command calls the model, and the operator vouches that it does.
            let command = picker.command.clone();
            let call = move |prompt: &str| -> Result<String, String> {
                use std::io::Write;
                let mut child = std::process::Command::new("/bin/sh").arg("-c").arg(&command).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
                child.stdin.take().ok_or("no stdin")?.write_all(prompt.as_bytes()).map_err(|e| e.to_string())?;
                let out = child.wait_with_output().map_err(|e| e.to_string())?;
                Ok(String::from_utf8_lossy(&out.stdout).into_owned())
            };
            let provider = ProviderPicker::new(&picker.model, Box::new(call), picker.known.clone(), picker.roles.clone());
            compare(&f, &ds, &provider).unwrap()
        }
        // Read loosely only without a manifest: a strict decision set (`operator_label`, no `target`) is not a loose set.
        Err(_) => {
            let set = parse_set(&std::fs::read_to_string(var("DELPHI_ROUTE_COMPARE_SET")).unwrap()).unwrap();
            compare_loose(&f, &set, &picker).unwrap()
        }
    };
    println!("{}", serde_json::to_string_pretty(&r.to_json()).unwrap());
    match decide(&r) {
        Ok(d) => println!("the report suggests (§14 item 6; the operator decides): cards default on {}, example scoring default on {}", d.cards_default_on(), d.examples_default_on()),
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
    // By content, whatever the file is called: a copy of a spent set, or a new set with one spent task in it, is still spent.
    assert_eq!(kind_of(None, &tune).unwrap(), SetKind::TunedOn);
    assert_eq!(kind_of(Some(std::path::Path::new("/tmp/x.json")), &holdout).unwrap(), SetKind::SeenSupporting);
    assert_eq!(kind_of(None, &scale).unwrap(), SetKind::DelegatedLabels);
    let mut mixed = parse_set(r#"[{"task": "a task nobody has labelled before", "target": "builder"}]"#).unwrap();
    assert_eq!(kind_of(None, &mixed).unwrap(), SetKind::ProvenanceUnknown, "unmatched is provenance unknown, not fresh");
    mixed.push(holdout[3].clone());
    assert_eq!(kind_of(None, &mixed).unwrap(), SetKind::SeenSupporting);
    // A loose report decides nothing, whatever its kind and however good its numbers.
    let arms: BTreeMap<Arm, ArmReport> = Arm::ALL.iter().map(|a| (*a, ArmReport { n: 1, hits: usize::from(*a != Arm::Today), ..Default::default() })).collect();
    for k in [SetKind::TunedOn, SetKind::SeenSupporting, SetKind::DelegatedLabels, SetKind::ProvenanceUnknown] {
        let r = Report { model: "m".into(), arms: arms.clone(), set: SetEvidence::Loose { kind: k }, run: RunProvenance { model: "m".into(), model_backed: true } };
        let e = decide(&r).unwrap_err();
        assert!(e.contains(k.label()) && e.contains("decides nothing"), "{e}");
    }
}

fn known_targets(bundle: &[RegEntry], roles: &[RoleRow]) -> Vec<String> {
    bundle.iter().map(|e| e.target.clone()).chain(roles.iter().map(|r| format!("role:{}", r.id))).collect()
}

/// A provider-backed picker whose "provider" answers locally, so `decide` can be reached in a test without spending tokens.
fn provider(known: Vec<String>, roles: Vec<RoleRow>) -> ProviderPicker {
    ProviderPicker::new("test-model", Box::new(|_| Ok("I pick `bundle:acme/cmake-fixer`.".to_string())), known, roles)
}

/// Red-team read t_0214: a decision set follows a strict schema (explicit operator labels, no `suggested`, no conflicting label
/// fields, labels and `also_ok` checked against the registry) and carries a manifest written before the run, whose hash must be
/// the set's; the decision comes from the evidence the report binds, never from the caller.
#[test]
fn a_decision_needs_a_strict_set_a_matching_manifest_and_a_model_run() {
    let bundle = vec![entry("cmake-fixer", "builder", &["cmake", "build"], "Fixes CMake builds")];
    let roles = crate::route_any::tests::real_roles();
    let known = known_targets(&bundle, &roles);
    let text = r#"[{"task": "the cmake build fails on a fresh toolchain", "operator_label": "bundle:acme/cmake-fixer", "also_ok": ["role:builder"]},
                   {"task": "threat model the payment webhook end to end", "operator_label": "role:red-team"}]"#;
    let loose = parse_set(&text.replace("operator_label", "target")).unwrap();
    let manifest = manifest_for(&loose, "2026-12-01").to_string();
    let ds = parse_decision_set(text, &manifest, &known).unwrap();
    assert_eq!(ds.manifest().labeller, "operator");
    // The strict schema.
    for (bad, why) in [
        (r#"[{"task": "t one", "suggested": "role:builder"}]"#, "suggested"),
        (r#"[{"task": "t one", "operator_label": "role:builder", "target": "role:writer"}]"#, "conflicts"),
        (r#"[{"task": "t one", "operator_label": "role:builder", "notes": "x"}]"#, "unknown field"),
        (r#"[{"task": "t one", "operator_label": "builder"}]"#, "not a known target"),
        (r#"[{"task": "t one", "operator_label": "role:builder", "also_ok": ["bundle:acme/nobody"]}]"#, "also_ok"),
        (r#"[{"task": "t one", "operator_label": "role:builder"}, {"task": "T  one", "operator_label": "role:writer"}]"#, "repeats"),
    ] {
        let e = parse_decision_set(bad, &manifest, &known).unwrap_err();
        assert!(e.contains(why), "{why}: {e}");
    }
    // The manifest: missing, not the operator's, or of other tasks.
    assert!(parse_decision_set(text, "", &known).unwrap_err().contains("manifest"));
    assert!(parse_decision_set(text, &json!({"labeller": "scout", "date": "2026-12-01", "sha256": set_hash(&loose)}).to_string(), &known).unwrap_err().contains("labeller"));
    let mut changed = loose.clone();
    changed[1].target = "role:strategist".into();
    assert!(parse_decision_set(text, &manifest_for(&changed, "2026-12-01").to_string(), &known).unwrap_err().contains("hash"));
    // A spent task cannot hide in a decision set.
    let spent = parse_set(include_str!("../tests/fixtures/route/real_holdout.json")).unwrap();
    let with_spent = json!([{"task": spent[0].task, "operator_label": "role:builder"}]).to_string();
    let l = vec![Labeled { task: spent[0].task.clone(), target: "role:builder".into(), also_ok: vec![] }];
    assert!(parse_decision_set(&with_spent, &manifest_for(&l, "2026-12-01").to_string(), &known).unwrap_err().contains("spent"));
    // Run and decide: the evidence is bound into the report.
    let cards: BTreeMap<String, Card> = bundle.iter().map(|e| (e.target.clone(), crate::role_cards::of_bundle_agent(None, e))).collect();
    let none = Examples::default();
    let f = Fixture { bundle: &bundle, cards: &cards, roles: &roles, examples: &none, emb: None, prefix: String::new() };
    let r = compare(&f, &ds, &provider(known.clone(), roles.clone())).unwrap();
    assert!(matches!(r.set(), SetEvidence::Frozen { tasks_sha256, .. } if *tasks_sha256 == ds.manifest().sha256));
    assert!(r.run().model_backed && r.model() == "test-model");
    assert!(decide(&r).is_ok(), "{:?}", decide(&r));
    // A generic picker runs only the loose comparison: diagnostic, never model-backed, decides nothing.
    let loose_run = compare_loose(&f, ds.tasks(), &FirstShown).unwrap();
    assert!(!loose_run.run().model_backed);
    assert!(decide(&loose_run).unwrap_err().contains("decides nothing"));
    let mut unbacked = r.clone();
    unbacked.run.model_backed = false;
    assert!(decide(&unbacked).unwrap_err().contains("not a model"));
    // A report whose tasks do not hash to its manifest, or a manifest dated after the run, decides nothing.
    let mut forged = r.clone();
    if let SetEvidence::Frozen { tasks_sha256, .. } = &mut forged.set {
        *tasks_sha256 = "0".repeat(64);
    }
    assert!(decide(&forged).unwrap_err().contains("do not match"));
    let late = parse_decision_set(text, &manifest_for(&loose, "2999-01-01").to_string(), &known).unwrap();
    assert!(compare(&f, &late, &provider(known.clone(), roles.clone())).unwrap_err().contains("dated after"));
    // Red-team read t_0218: a key repeated in a row or the manifest is refused before validation; dates are real dates.
    let dup_row = r#"[{"task": "the cmake build fails on a fresh toolchain", "operator_label": "role:builder", "operator_label": "bundle:acme/cmake-fixer"}]"#;
    assert!(parse_decision_set(dup_row, &manifest, &known).unwrap_err().contains("repeats"));
    let dup_manifest = format!(r#"{{"labeller": "scout", "labeller": "operator", "date": "2026-12-01", "sha256": "{}"}}"#, set_hash(&loose));
    assert!(parse_decision_set(text, &dup_manifest, &known).unwrap_err().contains("repeats"));
    for (date, ok) in [("2026-02-30", false), ("2027-02-29", false), ("2028-02-29", true), ("2026-04-31", false), ("2026-13-01", false), ("2026-12-31", true), ("0000-01-01", false)] {
        let got = parse_decision_set(text, &manifest_for(&loose, date).to_string(), &known);
        assert_eq!(got.is_ok(), ok, "{date}: {got:?}");
    }
}

/// Red-team read t_0214: `shown` is read from the prompt itself. A target written only in the prefix is shown (its miss is a
/// wrong pick, not a miss); a role named nowhere in the prompt is not.
#[test]
fn shown_comes_from_the_prefix_and_tool_results_in_the_prompt() {
    let bundle = vec![entry("cmake-fixer", "builder", &["cmake", "build"], "Fixes CMake builds"), entry("quiet-archivist", "scout", &["archive"], "Keeps archives")];
    let roles = crate::route_any::tests::real_roles();
    let cards: BTreeMap<String, Card> = bundle.iter().map(|e| (e.target.clone(), crate::role_cards::of_bundle_agent(None, e))).collect();
    let none = Examples::default();
    let f = Fixture { bundle: &bundle, cards: &cards, roles: &roles, examples: &none, emb: None, prefix: "- bundle:acme/quiet-archivist (runs as a scout)".into() };
    let v = view(&f, Arm::Today, "the cmake build fails");
    assert!(!v.results.contains(&"bundle:acme/quiet-archivist".to_string()), "{:?}", v.results);
    assert!(v.shown.contains(&"bundle:acme/quiet-archivist".to_string()), "named only in the prefix: {:?}", v.shown);
    assert!(v.shown.contains(&"bundle:acme/cmake-fixer".to_string()));
    assert!(v.shown.contains(&"role:scout".to_string()), "a bare role id in the prefix");
    assert!(!v.shown.contains(&"role:red-team".to_string()), "named nowhere: {:?}", v.shown);
    let set = parse_set(r#"[{"task": "the cmake build fails", "target": "bundle:acme/quiet-archivist"}]"#).unwrap();
    let r = compare_loose(&f, &set, &FirstShown).unwrap();
    assert_eq!((r.arms[&Arm::Today].wrong, r.arms[&Arm::Today].misses), (1, 0), "shown in the prefix and not chosen is a wrong pick");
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
        let kind = kind_of(None, set).unwrap();
        assert_ne!(kind, SetKind::ProvenanceUnknown, "{name} is spent");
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
