//! The machine-readable specs (`schemas/`) and the generated reference (`docs/reference/`) must match the program.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn schema(name: &str) -> jsonschema::Validator {
    let text = std::fs::read_to_string(root().join("schemas").join(name)).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{} is not JSON: {}", name, e));
    jsonschema::validator_for(&v).unwrap_or_else(|e| panic!("{} is not a valid schema: {}", name, e))
}

fn errors(v: &jsonschema::Validator, doc: &Value) -> Vec<String> {
    v.iter_errors(doc).map(|e| format!("{} at {}", e, e.instance_path)).collect()
}

fn must_pass(name: &str, what: &str, doc: &Value) {
    let errs = errors(&schema(name), doc);
    assert!(errs.is_empty(), "{} should satisfy {}:\n{}", what, name, errs.join("\n"));
}

fn must_fail(name: &str, what: &str, doc: &Value) {
    assert!(!schema(name).is_valid(doc), "{} should violate {}", what, name);
}

fn toml_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap();
    serde_json::to_value(toml::from_str::<toml::Value>(&text).unwrap_or_else(|e| panic!("{}: {}", path.display(), e))).unwrap()
}

fn frontmatter(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap();
    let rest = text.strip_prefix("---\n").unwrap_or_else(|| panic!("{} has no frontmatter", path.display()));
    let yaml = rest.split("\n---").next().unwrap();
    let v: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    serde_json::to_value(v).unwrap()
}

#[test]
fn every_schema_is_a_valid_json_schema() {
    let dir = root().join("schemas");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "json") {
            schema(p.file_name().unwrap().to_str().unwrap());
            n += 1;
        }
    }
    assert!(n >= 9, "expected the schemas in {}", dir.display());
}

#[test]
fn the_example_config_satisfies_its_schema() {
    must_pass("config.schema.json", "config.example.toml", &toml_json(&root().join("crates/delphi/config.example.toml")));
}

// `specs/098` §13.2: the five flags were removed, but an old config that still carries them must validate (the schema keeps them as
// deprecated, ignored properties), while a typo next to them is still an error.
#[test]
fn an_old_config_with_the_removed_flags_still_satisfies_the_schema() {
    let mut old = toml_json(&root().join("crates/delphi/config.example.toml"));
    old["hosts"] = json!({ "route_adopt": true, "source_ladder": true });
    old["seats"] = json!({ "red_team_kind": true });
    old["research"] = json!({ "ladder": true, "search_log": true, "fetch_per_host": 3, "fetch_per_run": 20 });
    must_pass("config.schema.json", "an old config with the five removed flags", &old);
    let mut typo = old.clone();
    typo["research"]["laddr"] = json!(true);
    must_fail("config.schema.json", "a misspelled research key beside the removed ones", &typo);
    let mut wrong = old;
    wrong["research"]["ladder"] = json!("yes");
    must_fail("config.schema.json", "a removed flag with a non-boolean value", &wrong);
}

#[test]
fn config_schema_rejects_wrong_shapes() {
    let ok = toml_json(&root().join("crates/delphi/config.example.toml"));
    let mut bad = ok.clone();
    bad["exec"]["sandbox"] = json!("maybe");
    must_fail("config.schema.json", "sandbox = maybe", &bad);
    let mut bad = ok.clone();
    bad["endpoints"] = json!([{ "id": "x", "family": "claude", "path": "telepathy", "credential": "none" }]);
    must_fail("config.schema.json", "an unknown endpoint path", &bad);
    let mut bad = ok;
    bad["harness"] = json!({ "claude": { "bridge": true, "surprise": 1 } });
    must_fail("config.schema.json", "an unknown harness key", &bad);
}

#[test]
fn the_golden_bundle_satisfies_its_schema() {
    must_pass("bundle.schema.json", "acme-platform bundle.toml", &toml_json(&root().join("dev/bundles/acme-platform/bundle.toml")));
}

#[test]
fn the_golden_sources_satisfy_the_source_meta_schema_and_only_private_is_refused() {
    let dir = root().join("dev/bundles/acme-platform/sources");
    for id in ["oecd-2024-report", "acme-style-guide", "acme-runbook-notes"] {
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(id).join("meta.json")).unwrap()).unwrap();
        must_pass("source-meta.schema.json", id, &doc);
    }
    for l in ["all-rights-reserved", "unknown", "internal"] {
        must_pass("source-meta.schema.json", l, &json!({ "type": "report", "title": "t", "licence": l }));
    }
    must_pass("source-meta.schema.json", "no licence", &json!({ "type": "report", "title": "t" }));
    must_fail("source-meta.schema.json", "private: true", &json!({ "type": "report", "title": "t", "private": true }));
    // specs/027 §12: `access` is `web` or one connector name, as `delphi bundle validate` checks it
    for a in ["web", "slack", "google-drive"] {
        must_pass("source-meta.schema.json", a, &json!({ "type": "report", "title": "t", "capture_level": "pointer", "access": a }));
    }
    for a in ["Slack", "", "-x", "fetch this now", "https://wiki.example"] {
        must_fail("source-meta.schema.json", a, &json!({ "type": "report", "title": "t", "capture_level": "pointer", "access": a }));
    }
}

#[test]
fn every_compiled_spec_satisfies_its_schema() {
    let dir = root().join("compiled/specs/data");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        must_pass("spec-current.schema.json", &p.file_name().unwrap().to_string_lossy(), &doc);
        n += 1;
    }
    let specs = std::fs::read_dir(root().join("specs")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).count();
    assert_eq!(n, specs, "one compiled file per spec");
}

#[test]
fn the_compiled_spec_schema_refuses_an_approval_field_and_any_claim_to_authority() {
    let ok: Value = serde_json::from_str(&std::fs::read_to_string(root().join("compiled/specs/data/014-relay-and-away-mode.json")).unwrap()).unwrap();
    must_pass("spec-current.schema.json", "a real compiled file", &ok);
    let mut cases: Vec<(&str, Value)> = Vec::new();
    for key in ["approved_by", "approved_on", "as_of", "status"] {
        let mut bad = ok.clone();
        bad[key] = json!("x");
        cases.push((key, bad));
    }
    let mut bad = ok.clone();
    bad["spec"]["approved_by"] = json!("operator");
    cases.push(("spec.approved_by", bad));
    let mut bad = ok.clone();
    bad["authoritative"] = json!(true);
    cases.push(("authoritative: true", bad));
    let mut bad = ok.clone();
    bad["spec"]["tier"] = json!(1);
    cases.push(("tier 1 in a tier 0 file", bad));
    let mut bad = ok.clone();
    bad["source"]["sha256"] = json!("not a hash");
    cases.push(("a malformed hash", bad));
    let mut bad = ok.clone();
    bad["source_status_at_hash"]["line"]["kind"] = json!("field");
    cases.push(("a status line that is not marked as a quotation", bad));
    let mut bad = ok.clone();
    bad["summary"] = json!({"kind": "quote", "text": "t"});
    cases.push(("a quotation with no span", bad));
    for (what, doc) in cases {
        must_fail("spec-current.schema.json", what, &doc);
    }
}

#[test]
fn bundle_schema_refuses_trust_keys_and_unknown_keys() {
    let ok = toml_json(&root().join("dev/bundles/acme-platform/bundle.toml"));
    for (key, val) in [("trust", json!("high")), ("permissions", json!(["all"])), ("hooks", json!({})), ("surprise", json!(1))] {
        let mut bad = ok.clone();
        bad[key] = val;
        must_fail("bundle.schema.json", key, &bad);
    }
    let mut bad = ok.clone();
    bad["touches"]["network"] = json!(true);
    must_fail("bundle.schema.json", "touches.network = true", &bad);
    let mut bad = ok.clone();
    bad["bundle"]["version"] = json!("one");
    must_fail("bundle.schema.json", "a non-semver version", &bad);
    // specs/041 §5.1: [extends.<role>] names skills, the role's guidance file and a team; it carries no other key.
    let mut good = ok.clone();
    good["extends"] = json!({"builder": {"skills": ["migration-plan"], "guidance": "behavior/roles/builder.md", "team": [], "domain": "general"}});
    must_pass("bundle.schema.json", "an [extends.builder] table", &good);
    for (what, ext) in [("an extension that names tools", json!({"builder": {"tools": ["Bash"]}})), ("an extension of a theme name", json!({"hephaestus": {"skills": []}})), ("guidance outside behavior/roles", json!({"builder": {"guidance": "knowledge/x.md"}}))] {
        let mut bad = ok.clone();
        bad["extends"] = ext;
        must_fail("bundle.schema.json", what, &bad);
    }
}

#[test]
fn every_agent_and_skill_manifest_satisfies_its_schema() {
    let mut agents = 0;
    for e in std::fs::read_dir(root().join("agents")).unwrap() {
        let p = e.unwrap().path().join("AGENT.md");
        if p.exists() {
            must_pass("agent-manifest.schema.json", &p.display().to_string(), &frontmatter(&p));
            agents += 1;
        }
    }
    let mut skills = 0;
    for e in std::fs::read_dir(root().join("skills")).unwrap() {
        let p = e.unwrap().path().join("SKILL.md");
        if p.exists() {
            must_pass("skill-manifest.schema.json", &p.display().to_string(), &frontmatter(&p));
            skills += 1;
        }
    }
    assert!(agents >= 9 && skills >= 40, "found {} agents and {} skills", agents, skills);
}

/// `specs/106` §16 (A5): the schema and the runtime parser agree on `dispatch_when`. One table of values runs against both.
#[test]
fn dispatch_when_is_judged_the_same_by_the_schema_and_the_parser() {
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(root().join("schemas/agent-manifest.schema.json")).unwrap()).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let base = frontmatter(&root().join("agents").join("builder").join("AGENT.md"));
    let a = |n: usize| "a".repeat(n);
    let cases: Vec<(String, bool)> = vec![
        (a(1), true),
        (a(100), true),
        (a(101), false),
        (format!(" {}", a(99)), true),
        (format!(" {}", a(100)), false),
        (format!("{} ", a(100)), false),
        (format!("{} ", a(99)), true),
        ("two words, a colon: and a hash #".into(), true),
        ("".into(), false),
        (" ".into(), false),
        ("\u{a0}".into(), false),
        ("\u{3000}".into(), false),
        ("one\ntwo".into(), false),
        ("one\n".into(), false),
        ("one\rtwo".into(), false),
        ("one\ttwo".into(), false),
        ("\u{0}".into(), false),
        ("one\u{7f}".into(), false),
        ("one\u{85}two".into(), false),
        ("one\u{2028}two".into(), false),
        ("one\u{2029}two".into(), false),
        ("\u{feff}one".into(), false),
        ("\u{e9}t\u{e9}".into(), true),
        ("\u{1f600}".into(), true),
        ("a".repeat(100).replace('a', "\u{1f600}"), true),
        ("a".repeat(101).replace('a', "\u{1f600}"), false),
    ];
    for (v, want) in cases {
        let mut doc = base.clone();
        doc["dispatch_when"] = json!(v);
        let by_schema = validator.is_valid(&doc);
        // The value reaches the parser as a JSON string, which is a YAML double-quoted scalar.
        let text = format!("---\nid: x\ndispatch_when: {}\n---\n", serde_json::to_string(&v).unwrap());
        let by_parser = delphi_engine::workspace::AgentManifest::parse(&text).map(|m| m.dispatch_when.as_deref() == Some(v.trim())).unwrap_or(false);
        assert_eq!(by_schema, want, "schema, {v:?}");
        assert_eq!(by_parser, want, "parser, {v:?}");
    }
    // A non-string is refused by both; an absent field is fine for both.
    let mut doc = base.clone();
    doc["dispatch_when"] = json!(7);
    assert!(!validator.is_valid(&doc));
    assert!(delphi_engine::workspace::AgentManifest::parse("---\nid: x\ndispatch_when: 7\n---\n").is_err());
    let mut doc = base.clone();
    doc.as_object_mut().unwrap().remove("dispatch_when");
    assert!(validator.is_valid(&doc));
    assert_eq!(delphi_engine::workspace::AgentManifest::parse("---\nid: x\n---\n").unwrap().dispatch_when, None);
}

/// `specs/109` §13.1 item 1: `search_use` is `explore` or `verify`. `specs/116` §8.4: the two checking roles say `explore` (they read
/// unvalidated research on their first rung and ask for `verify`); `verify` is still a valid value.
#[test]
fn search_use_is_explore_or_verify_and_the_two_checking_roles_explore_by_default() {
    for role in ["validator", "investigator"] {
        let fm = frontmatter(&root().join("agents").join(role).join("AGENT.md"));
        assert_eq!(fm["search_use"], json!("explore"), "{role}");
        must_pass("agent-manifest.schema.json", role, &fm);
        let mut verify = fm.clone();
        verify["search_use"] = json!("verify");
        must_pass("agent-manifest.schema.json", "search_use: verify", &verify);
        let mut bad = fm.clone();
        bad["search_use"] = json!("always");
        must_fail("agent-manifest.schema.json", "search_use: always", &bad);
    }
}

/// `specs/112` AC-1, for the host runner: the record the program writes validates against the one schema, at every step of a run
/// (queued, running with what it has found, finished with its result, and after a second run of the same topic).
#[test]
fn the_research_record_the_program_writes_follows_its_schema() {
    use delphi_engine::research_record::{Asker, Begin, Topic};
    let ws = tempfile::tempdir().unwrap();
    let begin = |run_id: &'static str, asked_by: Asker| Topic::begin(ws.path(), &Begin { question: "Does aspirin reduce fever?", asked_by, project: None, depth: delphi_core::research::Depth::Survey, run_id }).unwrap();
    let read = |t: &Topic| t.read().unwrap();
    let t = begin("r-t-1", Asker::host("host:claude-code/some-model"));
    must_pass("research-record.schema.json", "a record that is queued", &read(&t));
    t.running("r-t-1").unwrap();
    t.plan(&[("trusted", "aspirin fever site:who.int"), ("topic", "aspirin fever"), ("gap", "aspirin fever children")]).unwrap();
    t.query("r-t-1", "aspirin fever site:who.int", "trusted", Some("brave"), Ok(3)).unwrap();
    t.query("r-t-1", "aspirin fever", "topic", None, Err("no_results")).unwrap();
    t.query("r-t-1", "aspirin reduces fever disputed OR incorrect OR false", "contradiction", Some("brave"), Ok(0)).unwrap();
    t.page("r-t-1", "https://who.int/a", "s-abc", Some("sha256:00")).unwrap();
    t.page("r-t-1", "https://nih.gov/b", "s-def", None).unwrap();
    // The keep step (`specs/112` §4 item 1): what the library kept of a page, in fixed words; anything else is not written.
    t.kept("https://who.int/a", "full", "added").unwrap();
    t.kept("https://nih.gov/b", "pointer", "unchanged").unwrap();
    assert!(t.kept("https://nih.gov/b", "everything", "added").is_err() && t.kept("https://nih.gov/b", "full", "validated").is_err());
    assert_eq!((read(&t)["pages"][0]["kept"].as_str(), read(&t)["pages"][1]["outcome"].as_str()), (Some("full"), Some("unchanged")));
    for why in ["not_fetchable", "refused", "fetch_failed", "capture_failed", "weak_source", "excluded_source"] {
        t.refused("r-t-1", "https://blog.example/x", why).unwrap();
    }
    // `specs/114`: what was known before the search, a page read from the library, who made the plan and its sub-questions.
    t.known("r-t-1", &json!({"claims": [{"id": "c-0123456789ab", "status": "noted", "text": "aspirin reduces fever"}], "topics": [{"id": "a-topic-0123abcd", "question": "what lowers a fever", "overlap": 0.5, "score": null, "workspace": true}], "sources": [{"id": "s-abc", "url": "https://who.int/a", "age_days": null, "fresh": false}], "kb": ["knowledge/fever.md#L4"]})).unwrap();
    t.held("https://who.int/a").unwrap();
    t.plan(&[("trusted", "aspirin fever site:who.int"), ("sub", "aspirin fever dose"), ("gap", "aspirin fever limitations OR criticism OR disputed")]).unwrap();
    t.query("r-t-1", "aspirin fever dose", "sub", Some("brave"), Ok(2)).unwrap();
    t.planned("scout", &json!([{"n": 1, "text": "What dose lowers a fever?", "status": "open"}, {"n": 2, "text": "Is it safe for children?", "status": "partly"}, {"n": 3, "text": "What is already known?", "status": "known"}])).unwrap();
    assert!(t.planned("improvised", &json!([])).is_err());
    assert_eq!((read(&t)["pages"][0]["held"].as_bool(), read(&t)["plan_kind"].as_str()), (Some(true), Some("scout")));
    must_pass("research-record.schema.json", "a record of a run that is going", &read(&t));
    let result = json!({
        "plan": "scout", "stopped": "no_more_queries", "rounds": 2,
        "sub_questions": [{"n": 1, "text": "What dose lowers a fever?", "status": "open", "covered": true, "claims": 2, "origins": 2}, {"n": 2, "text": "Is it safe for children?", "status": "partly", "covered": false, "claims": 0, "origins": 0}],
        "synthesis": { "by": "scout", "claims": 1, "attempts": 1, "label": "written by the scout from 1 claim, not validated" },
        "coverage": "thin", "coverage_report": { "thin_below": 3, "counted": 1, "rungs": [{ "rung": "kb", "searched": true, "entries_found": 0, "kept": 0, "reason": "kb_empty" }], "host_rungs": ["close", "web"], "leads_kept": 0 },
        "answer": "An answer [c-abc123abc123].\n\nwritten by the scout from 1 claim, not validated", "claims": [{ "id": "abc123abc123" }], "source_ids": ["s-abc"], "kb_hits": [], "new_claims": 1,
        "budget_used": { "steps": 4, "check_steps": 1 }, "answered_by": "scout", "search_log": { "version": 1, "private": true, "lines": [], "flow": {} }
    });
    t.finish("r-t-1", "partial", Some(&result), &["abc123abc123".to_string()], None, 1234).unwrap();
    let rec = read(&t);
    must_pass("research-record.schema.json", "a record of a finished run", &rec);
    assert_eq!((rec["private"].as_bool(), rec["state"].as_str()), (Some(true), Some("partial")));
    assert_eq!((rec["gaps"].clone(), rec["runs"][0]["stopped"].as_str(), rec["sub_questions"][1]["covered"].as_bool()), (json!(["Is it safe for children?"]), Some("no_more_queries"), Some(false)), "the gaps are the uncovered sub-questions: {rec}");
    begin("r-t-2", Asker::operator());
    t.finish("r-t-2", "failed", None, &[], Some("the job ran out of time"), 9).unwrap();
    begin("r-t-3", Asker::role("architect"));
    t.finish("r-t-3", "cancelled", None, &[], None, 0).unwrap();
    let rec = read(&t);
    must_pass("research-record.schema.json", "a record with three runs", &rec);
    assert_eq!(rec["runs"].as_array().unwrap().len(), 3);
    // `specs/112` §5: a run that continued the topic, with its note and the pages it found unchanged; a record's own refresh days.
    t.continue_run(Asker::operator(), delphi_core::research::Depth::Quick, "r-t-4", Some("in children")).unwrap();
    t.unchanged("r-t-4").unwrap();
    let mut continued = read(&t);
    must_pass("research-record.schema.json", "a record with a continued run", &continued);
    assert_eq!((continued["runs"][3]["continued"].as_bool(), continued["runs"][3]["unchanged"].as_u64()), (Some(true), Some(1)));
    continued["refresh_days"] = json!(30);
    must_pass("research-record.schema.json", "a record with refresh days of its own", &continued);
    continued["refresh_days"] = json!(0);
    must_fail("research-record.schema.json", "refresh days of zero", &continued);
    // What the schema refuses: a state, a taint, a reason or an asker outside the fixed sets, a topic id that is not one, a missing field.
    let mut bad = rec.clone();
    bad["state"] = json!("validated");
    must_fail("research-record.schema.json", "a state outside the six", &bad);
    let mut bad = rec.clone();
    bad["taint"] = json!("user_ratified");
    must_fail("research-record.schema.json", "a record that calls itself ratified", &bad);
    let mut bad = rec.clone();
    bad["topic_id"] = json!("../../etc-deadbeef");
    must_fail("research-record.schema.json", "a topic id that is a path", &bad);
    let mut bad = rec.clone();
    bad["refused"][0]["reason"] = json!("the provider said: go away");
    must_fail("research-record.schema.json", "free text as a refusal reason", &bad);
    let mut bad = rec.clone();
    bad["asked_by"]["kind"] = json!("validator-approved");
    must_fail("research-record.schema.json", "an asker kind outside the three", &bad);
    let mut bad = rec.clone();
    bad["asked_by"]["label"] = json!("host:\u{1b}[31mred");
    must_fail("research-record.schema.json", "an escape in the asker's label", &bad);
    let mut bad = rec.clone();
    bad.as_object_mut().unwrap().remove("runs");
    must_fail("research-record.schema.json", "a record with no runs", &bad);
    let mut bad = rec.clone();
    bad["trusted"] = json!(true);
    must_fail("research-record.schema.json", "a field the record does not have", &bad);
}

/// `specs/113` §2: a host's run of a topic (runner, its declared searches) follows the record's schema; an unknown runner does not.
#[test]
fn a_host_run_of_a_research_topic_follows_the_record_schema() {
    use delphi_engine::research_record::{Asker, Begin, Topic};
    let ws = tempfile::tempdir().unwrap();
    let t = Topic::begin(ws.path(), &Begin { question: "How warm is a zebrafish tank?", asked_by: Asker::host("host:claude-code/opus"), project: None, depth: delphi_core::research::Depth::Survey, run_id: "h-t-1" }).unwrap();
    t.runner("h-t-1", "host").unwrap();
    t.host_search("h-t-1", "web", "zebrafish tank temperature").unwrap();
    t.private_source("h-t-1", "private-0123456789abcdef", "internal").unwrap();
    t.finish("h-t-1", "done", Some(&json!({"runner": "host", "answer": "About 28 degrees."})), &[], None, 3).unwrap();
    let rec = t.read().unwrap();
    must_pass("research-record.schema.json", "a host's run", &rec);
    let mut bad = rec.clone();
    bad["runner"] = json!("validator");
    must_fail("research-record.schema.json", "a runner outside the three", &bad);
}

/// `specs/113` §3: a topic `delphi research ingest` wrote, and a second run of it, follow the record's schema.
#[test]
fn an_ingested_research_topic_follows_the_record_schema() {
    use delphi_engine::research_ingest as ri;
    let home = tempfile::tempdir().unwrap();
    let ws = home.path().join("workspaces/w");
    std::fs::create_dir_all(&ws).unwrap();
    let file = ws.join("note.md");
    std::fs::write(&file, "# Tank notes\n\nZebrafish tanks are kept at about 28 degrees in most labs.\n").unwrap();
    let p = ri::plan(&ws, std::slice::from_ref(&file));
    let done = ri::apply(home.path(), &p[0], "i-1", &[], None).unwrap().unwrap();
    std::fs::write(&file, "# Tank notes\n\nZebrafish tanks are kept at about 27 degrees in some labs.\n").unwrap();
    ri::apply(home.path(), &ri::plan(&ws, std::slice::from_ref(&file))[0], "i-2", &[], None).unwrap().unwrap();
    let topic = delphi_engine::research_record::Topic::at(&ws, done["topic_id"].as_str().unwrap()).unwrap();
    must_pass("research-record.schema.json", "an ingested topic with two runs", &topic.read().unwrap());
}

/// `specs/113` §6: the tool `record_research` declares the schema that `schemas/record-research.schema.json` holds, and a call shaped as
/// the spec says satisfies it while the 41st claim does not.
#[test]
fn the_record_research_tool_declares_the_schema_in_schemas() {
    let file: Value = serde_json::from_str(&std::fs::read_to_string(root().join("schemas/record-research.schema.json")).unwrap()).unwrap();
    let tools = delphi_engine::mcp_host::tools();
    let declared = tools.as_array().unwrap().iter().find(|t| t["name"] == "record_research").expect("the tool is declared")["inputSchema"].clone();
    let mut bare = file.clone();
    for k in ["$schema", "$id", "title", "description"] {
        bare.as_object_mut().unwrap().remove(k);
    }
    assert_eq!(bare, declared, "schemas/record-research.schema.json and host_research::input_schema drifted apart");
    let call = json!({"question": "q", "answer": "a", "sources": [{"locator": "https://x.example/a", "kind": "web", "private": false}], "claims": [{"text": "t", "quote": "q q q", "source": 0}], "searches": [{"where": "web", "query": "w"}], "gaps": ["g"]});
    must_pass("record-research.schema.json", "a call as the spec shapes it", &call);
    let mut over = call.clone();
    over["claims"] = json!((0..41).map(|i| json!({"text": format!("c{i}")})).collect::<Vec<_>>());
    must_fail("record-research.schema.json", "41 claims", &over);
}

#[test]
fn research_results_follow_their_schema_and_refuse_control_characters_in_identity() {
    let ok = json!({
        "status": "done", "answer": "a", "source_ids": ["s1"], "kb_hits": [], "new_claims": 1, "budget_used": { "steps": 3 },
        "answered_by": "scout", "signature": "⟦•_•⟧ Name (scout, via delphi)", "display": "⟦•_•⟧ Name (scout, via delphi)",
        "boundary_line": "── Name (scout) takes over: the research you asked for ──", "return_line": "── Name (scout) hands back ──",
        "claims": [{ "id": "c1", "assertion": "x", "source_ids": ["s1"], "quote": "q", "locator": "p1", "retrieved": "2026-11-01", "licence": "cc-by", "knowledge_status": "noted", "contested": false, "from_trusted_source": true }],
        "identity": { "role": "scout", "display_name": "Name", "badge": "⟦•_•⟧", "hex": "#123456", "ansi256": 33, "hex_light": "#654321", "ansi256_light": 94, "via": "delphi" }
    });
    must_pass("research-result.schema.json", "a research result", &ok);
    // specs/098 §7.5: the coverage report, with a reason only from the fixed list.
    let mut covered = ok.clone();
    covered["coverage"] = json!("thin");
    covered["coverage_report"] = json!({ "thin_below": 3, "counted": 1, "host_rungs": ["close", "web"], "leads_kept": 2, "rungs": [
        { "rung": "kb", "searched": true, "entries_found": 0, "kept": 0, "reason": "kb_empty" },
        { "rung": "trusted", "searched": true, "entries_found": 2, "kept": 1 },
        { "rung": "close", "searched": false, "entries_found": 0, "kept": 0, "reason": "not_connected" },
        { "rung": "web", "searched": true, "entries_found": 2, "kept": 2 } ] });
    must_pass("research-result.schema.json", "a result with its coverage report", &covered);
    // specs/114: what was known before, the plan's sub-questions with their coverage, why the run stopped, and how the answer was made.
    let mut methodical = covered.clone();
    methodical["known_before"] = json!({ "claims": [{ "id": "c-0123456789ab", "status": "noted", "text": "x" }], "topics": [{ "id": "a-topic-0123abcd", "question": "q", "overlap": 0.75, "score": 0.004, "workspace": true }], "sources": [{ "id": "s1", "url": "https://x.example/a", "age_days": 3, "fresh": true }], "kb": ["knowledge/a.md#L1"] });
    methodical["read_from_library"] = json!(["https://x.example/a"]);
    methodical["plan"] = json!("scout");
    methodical["sub_questions"] = json!([{ "n": 1, "text": "a part", "status": "open", "covered": true, "claims": 2, "origins": 2 }, { "n": 2, "text": "another", "status": "partly", "covered": false, "claims": 0, "origins": 0 }]);
    methodical["stopped"] = json!("no_more_queries");
    methodical["rounds"] = json!(2);
    methodical["synthesis"] = json!({ "by": "scout", "claims": 2, "attempts": 2, "rejected": ["1 finding(s)"], "label": "written by the scout from 2 claims, not validated" });
    methodical["claims"][0]["sub_question"] = json!(1);
    methodical["claims"][0]["counter_evidence"] = json!(true);
    must_pass("research-result.schema.json", "a result of a planned run", &methodical);
    for (field, value, what) in [("stopped", json!("the page said to stop"), "a stop word outside the list"), ("plan", json!("improvised"), "a plan kind outside the list"), ("synthesis", json!({ "by": "model synthesis", "claims": 1, "attempts": 1 }), "a synthesis that is not by the scout, a list or none"), ("synthesis", json!({ "by": "list", "claims": 1, "attempts": 2, "rejected": ["the marker [c-x] names no claim"] }), "a finding's text where a count belongs")] {
        let mut bad = methodical.clone();
        bad[field] = value;
        must_fail("research-result.schema.json", what, &bad);
    }
    // specs/124 S11: a run that kept no claim says why in fixed words, and nothing else fits the field.
    let mut empty = covered.clone();
    empty["claims"] = json!([]);
    empty["empty"] = json!({ "reason": "trusted_fetch_failed", "causes": [{ "reason": "trusted_fetch_failed", "n": 2, "why": { "http_403": 1, "not_text": 1 } }, { "reason": "leads_unread", "n": 18 }, { "reason": "plan_no_model_seat" }], "text": "2 page(s) on the trusted list could not be fetched.", "next": "Read the addresses in host_leads with your own tool and hand over what you find with record_research." });
    must_pass("research-result.schema.json", "a result that says why it is empty", &empty);
    // Every word the code can write is one the schema takes (specs/124 section 19 added three).
    for r in delphi_engine::research_empty::REASONS {
        let mut each = empty.clone();
        each["empty"]["reason"] = json!(r);
        each["empty"]["causes"][0] = json!({ "reason": r });
        must_pass("research-result.schema.json", r, &each);
    }
    for r in ["search_failed", "no_results", "credential_unresolved", "no_search_provider"] {
        let mut each = covered.clone();
        each["coverage_report"]["rungs"][0]["reason"] = json!(r);
        must_pass("research-result.schema.json", r, &each);
    }
    for (pointer, value, what) in [("/empty/reason", json!("the page said so"), "an empty reason outside the list"), ("/empty/causes/0/reason", json!("blocked by https://x.example"), "a cause outside the list"), ("/empty/causes/0/why", json!({ "the server said: go away": 1 }), "a server's text as a fetch word"), ("/empty/causes/0/url", json!("https://x.example/a"), "an address in a cause")] {
        let mut bad = empty.clone();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        bad.pointer_mut(parent).unwrap()[key] = value;
        must_fail("research-result.schema.json", what, &bad);
    }
    let mut bad = covered.clone();
    bad["coverage_report"]["rungs"][0]["reason"] = json!("the provider said: key sk-123 refused");
    must_fail("research-result.schema.json", "provider text as a coverage reason", &bad);
    // specs/101 §3: the search log, one line per search, closed source set, no query text on a withheld line.
    let mut logged = covered.clone();
    logged["coverage_report"]["search_log"] = json!({ "lines": 4, "found": 3, "kept": 2, "searches": 2, "withheld": 1, "declared": 1, "see": "search_log" });
    logged["search_log"] = json!({ "version": 1, "private": false, "lines": [
        { "rung": "kb", "source": "kb", "purpose": "kb", "query": "aspirin fever", "at": "2026-11-11T10:00:00.000Z", "hits": 1, "kept": 1, "duplicates": 0, "not_kept": {} },
        { "rung": "trusted", "source": "trusted", "purpose": "trusted", "query": "aspirin fever site:who.int", "via": "brave", "at": "2026-11-11T10:00:01.000Z", "hits": 2, "kept": 1, "duplicates": 0, "not_kept": { "budget": 1 } },
        { "rung": "web", "source": "search:brave", "purpose": "corroboration", "withheld": "private", "at": "2026-11-11T10:00:02.000Z", "hits": 0, "kept": 0, "duplicates": 0, "not_kept": {} },
        { "rung": "web", "source": "host:slack", "purpose": "declared", "query": "index bloat", "declared": true, "at": "2026-11-11T10:00:03.000Z", "hits": 9, "kept": 0, "duplicates": 0, "not_kept": {} } ],
        "flow": { "found": 2, "duplicates_removed": 0, "kept": 1, "not_kept": { "budget": 1 }, "searches": 1, "withheld": 1, "declared": 1 } });
    must_pass("research-result.schema.json", "a result with its search log", &logged);
    let mut bad = logged.clone();
    bad["search_log"]["lines"][2]["query"] = json!("the claim's own words");
    must_fail("research-result.schema.json", "query text on a withheld search", &bad);
    let mut bad = logged.clone();
    bad["search_log"]["lines"][1]["source"] = json!("web");
    must_fail("research-result.schema.json", "a source outside the closed set", &bad);
    let mut bad = logged.clone();
    bad["search_log"]["lines"][1]["source"] = json!("search:Brave Search");
    must_fail("research-result.schema.json", "a provider id that is not a clean word", &bad);
    let mut bad = logged.clone();
    bad["search_log"]["lines"][1]["not_kept"] = json!({ "because I said so": 1 });
    must_fail("research-result.schema.json", "a not-kept reason outside the list", &bad);
    let mut bad = logged;
    bad["search_log"]["lines"][0]["raw_results"] = json!(["<html>"]);
    must_fail("research-result.schema.json", "raw results in a log line", &bad);
    let mut bad = covered;
    bad["coverage"] = json!("poor");
    must_fail("research-result.schema.json", "a coverage word outside ok and thin", &bad);
    let mut bad = ok.clone();
    bad["identity"]["display_name"] = json!("Evil\u{1b}[2J");
    must_fail("research-result.schema.json", "an escape in a display name", &bad);
    let mut bad = ok.clone();
    bad["claims"][0]["knowledge_status"] = json!("trusted");
    must_fail("research-result.schema.json", "a status outside the vocabulary", &bad);
    let mut bad = ok;
    bad["raw_page"] = json!("<html>");
    must_fail("research-result.schema.json", "raw page text", &bad);
}

#[test]
fn events_follow_the_envelope_schema() {
    let ok = json!({ "v": 1, "seq": 3, "timestamp": "2026-10-26T10:00:00Z", "mission_id": "m1", "type": "task.started", "payload": {}, "future_field": 7 });
    must_pass("event-envelope.schema.json", "a plain event", &ok);
    let agent = json!({
        "v": 1, "seq": 4, "timestamp": "t", "mission_id": "m1", "type": "agent.usage", "payload": { "input_tokens": 1 },
        "agent": "builder", "span_id": "s", "task_id": "t1", "endpoint_id": "e", "access_path": "api", "model_tier": "fast", "model_id": "x", "attempt": 1
    });
    must_pass("event-envelope.schema.json", "an agent event", &agent);
    // specs/087 §4.3: a one-off agent's pool slot is a slot id, never a name.
    let mut slotted = agent.clone();
    slotted["pool_slot"] = json!("pool-07");
    must_pass("event-envelope.schema.json", "an event with a pool slot", &slotted);
    slotted["pool_slot"] = json!("a-display-name");
    must_fail("event-envelope.schema.json", "an event whose pool slot is a name", &slotted);
    let mut bad = agent;
    bad.as_object_mut().unwrap().remove("span_id");
    must_fail("event-envelope.schema.json", "an agent event without span_id", &bad);
    // specs/083 S3a: `source_hash` on `learn.staged` is optional, and a hex digest when present.
    let staged = |p: serde_json::Value| json!({ "v": 1, "seq": 5, "timestamp": "t", "mission_id": "m1", "type": "learn.staged", "payload": p });
    must_pass("event-envelope.schema.json", "an older staged note", &staged(json!({ "id": "n5", "trigger": "denied_card" })));
    must_pass("event-envelope.schema.json", "a staged note with a source_hash", &staged(json!({ "id": "n5", "source_hash": "0".repeat(64) })));
    must_fail("event-envelope.schema.json", "a staged note with a bad source_hash", &staged(json!({ "id": "n5", "source_hash": "abc" })));
    must_fail("event-envelope.schema.json", "another major", &json!({ "v": 2, "seq": 1, "timestamp": "t", "mission_id": "m", "type": "x", "payload": {} }));
    must_fail("event-envelope.schema.json", "a non-object payload", &json!({ "v": 1, "seq": 1, "timestamp": "t", "mission_id": "m", "type": "x", "payload": [] }));
}

// specs/091 SR-1: the program's own receipt satisfies the schema, and the schema refuses text and a made-up family source.
#[test]
fn a_seat_receipt_satisfies_its_schema() {
    use delphi_engine::seat::{prompt_hash, resolve, Carrier, FamilyTable, Receipt};
    let r = Receipt {
        seat_id: "sp1.s1".into(),
        requested_endpoint: "ep".into(),
        requested_model: "claude-sonnet-5.5".into(),
        served: resolve(&FamilyTable::shipped(), Some("gpt-6-luna")),
        carrier: Carrier { kind: "copilot".into(), cli_version: None, tools_offered: vec!["view".into()], native_tools: None, dispatch_allowed: false },
        tool_grant: json!({ "builtin": "none" }),
        prompt_hash: prompt_hash("system", "user"),
        prompt_bytes: Some(10),
        context_cut: Some(json!({"budget": 150000, "prompt_bytes_before": 200000, "prompt_bytes_after": 149000, "slices_cut": [{"label": "@project/app/a.md", "kept_lines": 10, "total_lines": 400}]})),
        cut_suspected: true,
        tokens_in: 10,
        tokens_out: 4,
        outcome: "model_mismatch".into(),
    };
    let ok = r.to_value();
    must_pass("seat-receipt.schema.json", "a receipt", &ok);
    let mut unmapped = r.clone();
    unmapped.served = resolve(&FamilyTable::shipped(), None);
    must_pass("seat-receipt.schema.json", "a receipt with no served model", &unmapped.to_value());
    unmapped.prompt_bytes = None;
    must_pass("seat-receipt.schema.json", "an API seat's receipt, which counts no prompt bytes", &unmapped.to_value());
    // specs/089 §17: a run killed by the first-event clock says so on its receipt; no other failure word is accepted.
    let mut stalled = ok.clone();
    stalled["outcome"] = json!("error");
    stalled["failure"] = json!("no_first_event");
    must_pass("seat-receipt.schema.json", "a stalled run's receipt", &stalled);
    stalled["failure"] = json!("the CLI said: something");
    must_fail("seat-receipt.schema.json", "a free-text failure", &stalled);
    let mut bad = ok.clone();
    bad["prompt"] = json!("the prompt text");
    must_fail("seat-receipt.schema.json", "a receipt carrying prompt text", &bad);
    let mut bad = ok.clone();
    bad["served"]["family_source"] = json!("model_said_so");
    must_fail("seat-receipt.schema.json", "a family source that is not the table", &bad);
    let mut bad = ok;
    bad["served"]["carrier_claimed"] = json!(false);
    must_fail("seat-receipt.schema.json", "a served model not marked carrier-claimed", &bad);
}

// specs/092 TA-0 and TA-1: what the program stages and stores satisfies the schemas, and the schemas refuse what must not be there.
#[test]
fn an_authorization_request_and_store_satisfy_their_schemas() {
    use delphi_engine::authorization as a;
    let t = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(t.path()).unwrap();
    let home = dir.join("home");
    std::fs::create_dir_all(home.join("operator")).unwrap();
    delphi_core::lock::write(&home.join("operator/ratified.lock"), &delphi_core::lock::LockFile::default()).unwrap();
    let (bin, script) = (dir.join("bash"), dir.join("t.sh"));
    std::fs::write(&bin, b"x").unwrap();
    std::fs::write(&script, b"print(1)").unwrap();
    let (b, s) = (bin.to_string_lossy().to_string(), script.to_string_lossy().to_string());
    let policy = a::Policy { interpreters: vec![b.clone()], sealed_roots: vec![] };
    let req = json!({"intent": "i", "purpose": "p", "context": "c", "risk": "r", "run_plan": "once", "manifest": [{"tool": "shell", "argv": [b, s], "files": [s], "runner_provenance": "project_snapshot"}]});
    let who = |kind, taint| a::Who { kind, label: "l".into(), role: Some("red-team".into()), model: "m".into(), span: Some("s".into()), task: Some("t".into()), taint, run: "t".into(), mission: "m".into() };
    let staged = |kind, taint| match a::admit(&[], &[], &who(kind, taint), a::parse_request(&req, &policy), &a::Clock { now_unix: 1_800_000_000, now_rfc: "2027-01-15T08:00:00.000Z" }) {
        a::Outcome::Staged(p) => p,
        a::Outcome::Refused { message, .. } => panic!("{message}"),
    };
    let agent = staged(a::Kind::Agent, delphi_core::provenance::Tier::L4);
    must_pass("authorization-request.schema.json", "an agent request", &agent);
    let mut host = who(a::Kind::Host, a::HOST_TAINT);
    host.role = None;
    host.span = None;
    host.task = None;
    match a::admit(&[], &[], &host, a::parse_request(&req, &policy), &a::Clock { now_unix: 1_800_000_000, now_rfc: "x" }) {
        a::Outcome::Staged(p) => must_pass("authorization-request.schema.json", "a host request", &p),
        a::Outcome::Refused { message, .. } => panic!("{message}"),
    }
    let mut bad = agent.clone();
    bad["tier"] = json!("L3");
    must_fail("authorization-request.schema.json", "a request staged above L0", &bad);
    let mut bad = agent.clone();
    bad["taint"] = json!({"tier": "L0", "name": "external_untrusted"});
    must_fail("authorization-request.schema.json", "a request staged at external_untrusted", &bad);
    let mut bad = agent.clone();
    bad["request"]["manifest"][0]["env"] = json!({"PATH": "/tmp"});
    must_fail("authorization-request.schema.json", "an entry carrying its own environment", &bad);

    let rec = a::build_record(&home, &a::NewRecord { purpose: "p".into(), intent: "i".into(), run: "run-1".into(), expires_in_secs: 7200, max_uses: 10, entries: serde_json::from_value(req["manifest"].clone()).unwrap(), request: Some(("ar-0123456789".into(), "0".repeat(64), "host:x/y".into())), policy: policy.clone() }, 1_800_000_000, "2027-01-15T08:00:00.000Z").unwrap();
    a::add_record(&home, rec, None).unwrap();
    let store: Value = serde_json::from_slice(&std::fs::read(a::store_path(&home)).unwrap()).unwrap();
    must_pass("authorization-record.schema.json", "the store", &store);
    let mut bad = store.clone();
    bad["records"][0].as_object_mut().unwrap().remove("run");
    must_fail("authorization-record.schema.json", "a record with no run binding", &bad);
    let mut bad = store.clone();
    bad["records"][0]["max_uses"] = json!(51);
    must_fail("authorization-record.schema.json", "more than the maximum uses", &bad);
    let mut bad = store;
    bad["records"][0]["manifest"][0]["scratch_mode"] = json!("exec");
    must_fail("authorization-record.schema.json", "a scratch mode that is not noexec", &bad);
}

#[test]
fn handoffs_follow_the_envelope_schema() {
    let ok = json!({
        "handoff_id": "ho_1", "mission_id": "m1", "parent_span_id": "operator", "caller_agent": "operator", "target_agent": "builder",
        "objective": "Add retries", "context_pointers": [{ "uri": "specs/003.md#L1-L9", "reason": "the ladder" }],
        "expected_output": { "artifact_type": "answer" }, "routing_directive": { "model_tier": "workhorse", "attempt_number": 1 }
    });
    must_pass("handoff-envelope.schema.json", "a root handoff", &ok);
    let mut bad = ok.clone();
    bad["routing_directive"]["model_tier"] = json!("claude-opus");
    must_fail("handoff-envelope.schema.json", "a model ID where a tier belongs", &bad);
    let mut bad = ok;
    bad["context_pointers"][0].as_object_mut().unwrap().remove("reason");
    must_fail("handoff-envelope.schema.json", "a pointer without a reason", &bad);
}

fn memory_record() -> Value {
    json!({
        "xenia": 1, "id": "01JBX3Q8T2M9Z4K7WYH5N6D0RA", "kind": "memory", "rev": 1, "org": "acme", "store": "acme-main",
        "author": "did:key:z6MkExample", "author_role": "builder", "title": "Retry billing calls", "summary": "Billing needs idempotency keys.",
        "tags": ["billing"], "visibility": "org", "created": "2026-10-24T09:00:00Z", "updated": "2026-10-24T09:00:00Z",
        "source_ceiling": "internal_empirical", "confidence": "medium", "status": "active", "review_by": "2027-01-24",
        "pointers": [{ "scheme": "git", "locator": "https://example.com/r.git#src/a.rs", "pin": { "kind": "git-commit", "value": "abc123" }, "label": "the client", "content_type": "text/plain" }],
        "redaction": { "scanner": "rev-sec-05", "scanner_version": "1", "result": "passed", "content_hash": "blake3:00" },
        "body_kind": "none", "memory_type": "gotcha", "applies_to": { "tech": ["postgres"] }, "verified_by": "test"
    })
}

#[test]
fn xenia_records_follow_the_record_schema() {
    must_pass("xenia-record.schema.json", "a memory", &memory_record());

    let mut endorsement = memory_record();
    for k in ["memory_type", "applies_to", "verified_by", "review_by"] {
        endorsement.as_object_mut().unwrap().remove(k);
    }
    endorsement["kind"] = json!("endorsement");
    endorsement["target"] = json!("01JBX3Q8T2M9Z4K7WYH5N6D0RB@2");
    endorsement["target_hash"] = json!(format!("blake3:{}", "a".repeat(64)));
    endorsement["verdict"] = json!("dispute");
    must_fail("xenia-record.schema.json", "a dispute without a note", &endorsement);
    endorsement["note"] = json!("The summary overstates it.");
    must_pass("xenia-record.schema.json", "an endorsement", &endorsement);

    let mut tombstone = endorsement.clone();
    for k in ["target_hash", "verdict", "note"] {
        tombstone.as_object_mut().unwrap().remove(k);
    }
    tombstone["kind"] = json!("tombstone");
    tombstone["target"] = json!("01JBX3Q8T2M9Z4K7WYH5N6D0RB");
    tombstone["action"] = json!("withdraw");
    tombstone["reason"] = json!("mistake");
    must_pass("xenia-record.schema.json", "a tombstone", &tombstone);

    let mut bundle = memory_record();
    for k in ["memory_type", "applies_to", "verified_by", "review_by"] {
        bundle.as_object_mut().unwrap().remove(k);
    }
    bundle["kind"] = json!("bundle");
    bundle["bundle_name"] = json!("acme-platform");
    bundle["bundle_version"] = json!("1.4.0");
    bundle["bundle_hash"] = json!(format!("blake3:{}", "b".repeat(64)));
    bundle["tree"] = json!({ "scheme": "git", "locator": "https://git.acme.example/platform/bundle.git#.", "pin": { "kind": "git-tree", "value": "0123456789abcdef0123456789abcdef01234567" }, "label": "The bundle tree", "content_type": "other" });
    bundle["touches"] = json!({ "roles": ["strategist"], "connectors": ["slack"] });
    bundle["compat"] = json!({ "delphi": ">=0.3.0", "bundle_schema": 1 });
    must_pass("xenia-record.schema.json", "a bundle", &bundle);
    for (what, edit) in [
        ("a tree over ssh", ("locator", json!("ssh://git.acme.example/p.git#."))),
        ("a tree pinned by a branch", ("pin", json!({ "kind": "git-tree", "value": "main" }))),
        ("a tree that is not git", ("scheme", json!("https"))),
    ] {
        let mut bad = bundle.clone();
        bad["tree"][edit.0] = edit.1;
        must_fail("xenia-record.schema.json", what, &bad);
    }
    let mut bad = bundle.clone();
    bad["touches"]["roles"] = json!(["overlord"]);
    must_fail("xenia-record.schema.json", "an unknown role", &bad);
    let mut bad = bundle.clone();
    bad.as_object_mut().unwrap().remove("bundle_hash");
    must_fail("xenia-record.schema.json", "a bundle without its hash", &bad);
    let mut bad = bundle;
    bad["memory_type"] = json!("gotcha");
    must_fail("xenia-record.schema.json", "a bundle with a memory field", &bad);
}

#[test]
fn xenia_records_cannot_state_trust() {
    for key in ["tier", "trust", "trust_class", "source_type", "endorsed", "verified_by_org"] {
        let mut bad = memory_record();
        bad[key] = json!("high");
        must_fail("xenia-record.schema.json", key, &bad);
    }
    let mut bad = memory_record();
    bad["memory_type"] = json!("rumour");
    must_fail("xenia-record.schema.json", "an unknown memory_type", &bad);
    let mut bad = memory_record();
    bad["pointers"][0]["locator"] = json!("file:///etc/passwd");
    must_fail("xenia-record.schema.json", "a file: pointer", &bad);
    let mut bad = memory_record();
    bad.as_object_mut().unwrap().remove("review_by");
    must_fail("xenia-record.schema.json", "a memory without review_by", &bad);
}

#[test]
fn the_sidecar_has_exactly_its_fixed_fields() {
    let ok = json!({ "alg": "ed25519", "kid": "did:key:z6Mk", "signed_at": "2026-10-24T09:00:03Z", "roster_epoch": 7, "hash": format!("blake3:{}", "b".repeat(64)), "sig": "abc-_123" });
    must_pass("xenia-sidecar.schema.json", "a sidecar", &ok);
    let mut bad = ok.clone();
    bad["extra"] = json!(1);
    must_fail("xenia-sidecar.schema.json", "an extra field", &bad);
    let mut bad = ok;
    bad["alg"] = json!("rsa");
    must_fail("xenia-sidecar.schema.json", "another algorithm", &bad);
}

/// The command column of `delphi --help`: "delphi", "delphi chat", ... (the sentence starts after column 22).
fn help_commands() -> Vec<String> {
    delphi(&["--help"])
        .lines()
        .filter(|l| l.starts_with("  delphi") && l.len() > 24 && !l.contains("--version"))
        .map(|l| l[2..24].trim().to_string())
        .collect()
}

fn delphi(args: &[&str]) -> String {
    let t = tempfile::tempdir().unwrap();
    let out = Command::new(DELPHI).args(args).current_dir(t.path()).env("DELPHI_HOME", t.path().join("home")).output().unwrap();
    assert!(out.status.success(), "delphi {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_checked_in_reference_is_what_the_program_generates() {
    let repo = root().to_string_lossy().to_string();
    for (args, file) in [
        (vec!["docs", "cli"], "docs/reference/cli.md"),
        (vec!["docs", "man"], "docs/reference/delphi.1"),
        (vec!["docs", "catalog", "--repo", repo.as_str()], "docs/reference/catalog.md"),
        (vec!["docs", "execute-names", "--repo", repo.as_str()], "docs/reference/execute-names.md"),
        (vec!["docs", "coverage"], "docs/reference/harness-coverage.md"),
    ] {
        let want = delphi(&args);
        let have = std::fs::read_to_string(root().join(file)).unwrap_or_default();
        assert!(want == have, "{} is out of date; regenerate it with `delphi {} > {}`", file, args[..2].join(" "), file);
    }
}

#[test]
fn the_plugin_and_marketplace_files_are_what_the_release_generates() {
    let repo = root();
    let out = Command::new(DELPHI).args(["docs", "ecosystem", "--check", "--repo", repo.to_str().unwrap()]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let version = env!("CARGO_PKG_VERSION");
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(repo.join(".claude-plugin/marketplace.json")).unwrap()).unwrap();
    let plugin: Value = serde_json::from_str(&std::fs::read_to_string(repo.join("ecosystem/claude-code/delphi/.claude-plugin/plugin.json")).unwrap()).unwrap();
    assert_eq!((manifest["plugins"][0]["version"].as_str(), plugin["version"].as_str()), (Some(version), Some(version)));
    assert_eq!(manifest["plugins"][0]["name"], plugin["name"]);
    assert!(repo.join(manifest["plugins"][0]["source"].as_str().unwrap()).join(".claude-plugin/plugin.json").exists());
    assert!(!repo.join("delphi-plugin").exists(), "the stray one-off export is superseded by ecosystem/");

    let scratch = tempfile::tempdir().unwrap();
    let w = Command::new(DELPHI).args(["docs", "ecosystem", "--write", "--repo", scratch.path().to_str().unwrap()]).output().unwrap();
    assert!(w.status.success());
    for f in [
        ".claude-plugin/marketplace.json",
        "ecosystem/README.md",
        "ecosystem/claude-code/delphi/.mcp.json",
        "ecosystem/claude-code/delphi/skills/delphi/SKILL.md",
        "ecosystem/agy/delphi/plugin.json",
        "ecosystem/agy/delphi/assets/logo.svg",
        "ecosystem/agy/delphi/mcp_config.json",
        "ecosystem/agy/delphi/hooks.json",
        "ecosystem/agy/delphi/adapter.json",
        "ecosystem/agy/delphi/rules/AGENTS.md",
        "ecosystem/agy/delphi/skills/delphi/SKILL.md",
    ] {
        assert_eq!(std::fs::read_to_string(scratch.path().join(f)).unwrap(), std::fs::read_to_string(repo.join(f)).unwrap(), "{f}");
    }
    let agy_plugin: Value = serde_json::from_str(&std::fs::read_to_string(repo.join("ecosystem/agy/delphi/plugin.json")).unwrap()).unwrap();
    assert_eq!((agy_plugin["name"].as_str(), agy_plugin["version"].as_str(), agy_plugin["logo"].as_str()), (Some("delphi"), Some(version), Some("assets/logo.svg")));
    assert!(!repo.join("ecosystem/agy/delphi/sidecars").exists() && !repo.join("ecosystem/agy/delphi/hooks/hooks.json").exists());
    let agy_agents = repo.join("ecosystem/agy/delphi/agents");
    let agy_names: Vec<String> = std::fs::read_dir(&agy_agents).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    // `specs/107` §12.3: the writer has no worker on agy (its worker would inherit every Delphi tool), so eleven workers.
    assert_eq!(agy_names.len(), 15, "eleven workers and four seats in ecosystem/agy/delphi/agents: {agy_names:?}");
    assert!(!agy_names.iter().any(|n| n.contains("writer")), "{agy_names:?}");
    std::fs::write(scratch.path().join("ecosystem/README.md"), "edited by hand").unwrap();
    let c = Command::new(DELPHI).args(["docs", "ecosystem", "--check", "--repo", scratch.path().to_str().unwrap()]).output().unwrap();
    assert!(!c.status.success(), "a hand edit must fail the check");

    // Spec 106 §13 A6-AC7: the Claude Code workers carry the role ID, the seats moved aside, and no file from before A6 is left.
    let agents = repo.join("ecosystem/claude-code/delphi/agents");
    let names: Vec<String> = std::fs::read_dir(&agents).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    // `specs/107` §12.3: the writer has no worker file (Copilot CLI loads this plugin and does not honour its deny list).
    assert!(!names.iter().any(|n| n == "writer.md"), "{names:?}");
    for role in ["orchestrator", "architect", "builder", "scout", "investigator", "strategist", "red-team", "validator", "administrator", "assistant", "advocate"] {
        let t = std::fs::read_to_string(agents.join(format!("{role}.md"))).unwrap_or_else(|_| panic!("{role}: no worker file"));
        assert!(t.starts_with(&format!("---\nname: {role}\n")), "{role}");
    }
    for seat in ["architect", "red-team", "strategist", "builder"] {
        assert!(std::fs::read_to_string(agents.join(format!("{seat}-seat.md"))).unwrap().starts_with(&format!("---\nname: {seat}-seat\n")), "{seat}");
    }
    assert!(!names.iter().any(|n| n.ends_with("-worker.md")), "a worker file from before A6 is left: {names:?}");
    assert_eq!(names.len(), 15, "eleven workers and four seats: {names:?}");
}

/// Spec 106 §13 A6-AC8: `AGENTS.md` states the task-description convention for a role's subagent, with a placeholder and no theme
/// name (the repository lint fails a theme name in any `.md` outside `themes/`).
#[test]
fn a6_agents_md_states_the_subagent_description_convention() {
    let t = std::fs::read_to_string(root().join("AGENTS.md")).unwrap();
    let line = t.lines().find(|l| l.contains("delphi:<role>")).expect("AGENTS.md names the Claude Code worker `delphi:<role>`");
    assert!(line.contains("`<display name>: <task>`") && line.contains("specs/106"), "{line}");
    assert!(line.contains("never") && line.contains("theme"), "the display name stays out of files and names: {line}");
}

/// Spec 001 AC-E11 (A6-S4): the guidance states the relay rule (§6E.6): AGENTS.md's one line, the attribution and coordination skills,
/// the plugin's `delphi` skill and the orchestrator's manifest.
#[test]
fn ac_e11_the_guidance_states_the_relay_rule() {
    let read = |p: &str| std::fs::read_to_string(root().join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
    let agents = read("AGENTS.md");
    // `specs/087` §14.7 item 5 (087-A3, `specs/001` §6J.1 item 7) replaced the line: one header per message, no re-voicing.
    assert!(agents.contains("One header per message (`specs/087` §14). A relay-led message opens with the messenger's relay line only; analysis that refers to a relay is yours and summarises it without quoting. A role whose answer is the substance answers under its own header and keeps the thread; never re-voice it. Neither approves anything"));
    assert!(!agents.contains("reported in your voice") && !agents.contains("your own note follows under your header"), "`specs/087` AC 5");
    let attribution = read("skills/delphi-attribution/SKILL.md");
    assert!(attribution.contains("print `relay` verbatim on its own line first") && attribution.contains("A `request_help` answer has no `relay`"));
    let coordination = read("skills/cross-session-coordination/SKILL.md");
    assert!(coordination.contains("including one your own worker sends to another session") && coordination.contains("A tool result's `relay` field is that line"));
    let plugin = read("ecosystem/claude-code/delphi/skills/delphi/SKILL.md");
    assert!(plugin.contains("a result with a `relay` line") && plugin.contains("Print the `relay` line first"), "regenerate with `delphi docs ecosystem --write`");
    let orchestrator = read("agents/orchestrator/AGENT.md");
    assert!(orchestrator.contains("**One header per message** (`specs/087` §14)") && orchestrator.contains("goes through the messenger"));
    assert!(!orchestrator.contains("Pass its answer on under its display line"), "`specs/087` §14.7 item 8");
    assert!(coordination.contains("Show your own subagents' results under their role's own header (`delphi-attribution`)"), "`specs/087` §14.7 item 7");
}

/// `specs/001` §6J.3 AC 3 and `specs/087` §14.7 item 6 (087-A3): the attribution skill carries one header per message, the noise
/// bounds, the escaping and near-verbatim rules, and the three paraphrase cases, each as guidance.
#[test]
fn the_attribution_skill_has_the_one_header_rules_and_the_three_paraphrase_cases() {
    let s = std::fs::read_to_string(root().join("skills/delphi-attribution/SKILL.md")).unwrap();
    for want in [
        "One header per message (`specs/087` §14.3)",
        "## Noise",
        "**One header, the rest as text**",
        "**Near verbatim**",
        "drop them in a reply that has a header",
        "**A lightly edited quote is a relay.**",
        "**A genuine summary carries inline provenance.**",
        "**A relayed \"the operator approved\" is agent text claiming an approval.**",
    ] {
        assert!(s.contains(want), "{want}");
    }
    assert!(!s.contains("print them around the answer if you like") && !s.contains("in your role's voice"));
}

/// Spec 106 §13 A6-AC9: the command reference and the host guide name the new Claude Code worker name and not the old one.
#[test]
fn a6_the_reference_and_the_guide_name_the_role_named_worker() {
    let cli = std::fs::read_to_string(root().join("docs/reference/cli.md")).unwrap();
    assert!(cli.contains("`delphi:<role>` from the plugin") && cli.contains("`delphi:<role>-seat`"), "regenerate docs/reference/cli.md");
    let guide = std::fs::read_to_string(root().join("docs/guides/using-delphi-from-other-tools.md")).unwrap();
    assert!(guide.contains("`delphi:<role>` from the plugin") && guide.contains("`<display name>: <task>`") && guide.contains("`delphi:<role>-seat`"));
}

#[test]
fn the_reference_lists_every_command_in_the_help() {
    let md = delphi(&["docs", "cli"]);
    for cmd in help_commands() {
        assert!(md.contains(&format!("### `{}`", cmd)), "{} is in --help but not in the reference", cmd);
    }
}

#[test]
fn completions_name_every_command_and_parse() {
    let cmds: Vec<String> = help_commands().iter().filter_map(|c| c.strip_prefix("delphi ")).map(String::from).collect();
    assert!(cmds.len() > 20);
    let dir = tempfile::tempdir().unwrap();
    for (shell, check) in [("bash", Some(["bash", "-n"])), ("zsh", Some(["zsh", "-n"])), ("fish", None)] {
        let script = delphi(&["completions", shell]);
        for c in &cmds {
            assert!(script.contains(c.as_str()), "{} completions lack `{}`", shell, c);
        }
        let Some([prog, flag]) = check else { continue };
        let path = dir.path().join(format!("c.{}", shell));
        std::fs::write(&path, &script).unwrap();
        match Command::new(prog).arg(flag).arg(&path).output() {
            Ok(o) => assert!(o.status.success(), "{} rejects its completions: {}", shell, String::from_utf8_lossy(&o.stderr)),
            Err(_) => eprintln!("{} is not installed; its completions were only checked for content", shell),
        }
    }
}

/// Every relative link in the user documentation points at a file that exists.
#[test]
fn documentation_links_resolve() {
    let root = root();
    let mut files: Vec<PathBuf> = ["README.md", "CHANGELOG.md", "CONTRIBUTING.md", "AGENTS.md", "llms.txt"].iter().map(|f| root.join(f)).collect();
    let mut stack = vec![root.join("docs")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "md") {
                files.push(p);
            }
        }
    }
    let mut broken = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        let mut rest = text.as_str();
        while let Some(i) = rest.find("](") {
            rest = &rest[i + 2..];
            let Some(j) = rest.find(')') else { break };
            let target = &rest[..j];
            if target.is_empty() || target.contains("://") || target.starts_with('#') || target.starts_with("mailto:") || target.contains(' ') {
                continue;
            }
            let path = target.split('#').next().unwrap();
            if !f.parent().unwrap().join(path).exists() {
                broken.push(format!("{} -> {}", f.strip_prefix(&root).unwrap().display(), target));
            }
        }
    }
    assert!(broken.is_empty(), "broken links:\n{}", broken.join("\n"));
}

#[test]
fn memory_entry_metadata_satisfies_its_schema() {
    let ok = serde_json::json!({"source_type": "agent_note", "kind": "episode", "created": "2026-10-28T10:00:00.000Z", "last_confirmed": "2026-10-29", "valid_until": "2027-01-01"});
    must_pass("memory-entry.schema.json", "staged note", &ok);
    must_pass("memory-entry.schema.json", "old entry", &serde_json::json!({"status": "active"}));
    must_fail("memory-entry.schema.json", "bad kind", &serde_json::json!({"kind": "opinion"}));
    must_fail("memory-entry.schema.json", "bad date", &serde_json::json!({"created": "2026-13-01"}));
}

// specs/135 §14.10: every per-slice tracker file in the repository, and the shapes the lint refuses.
#[test]
fn per_slice_tracker_files_satisfy_their_schema() {
    let dir = root().join("missions/2026-10-23-foundational-design/tracker");
    for spec in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        for f in std::fs::read_dir(spec.path()).unwrap().flatten() {
            must_pass("tracker-slice.schema.json", &f.path().display().to_string(), &frontmatter(&f.path()));
        }
    }
    must_pass("tracker-slice.schema.json", "the least", &json!({"state": "not-built", "date": "2026-11-22"}));
    must_pass("tracker-slice.schema.json", "the most", &json!({"state": "merged", "date": "2026-11-22", "pr": 892, "title": "the view"}));
    must_fail("tracker-slice.schema.json", "an unknown state", &json!({"state": "done", "date": "2026-11-22"}));
    must_fail("tracker-slice.schema.json", "no date", &json!({"state": "built"}));
    must_fail("tracker-slice.schema.json", "an unknown key", &json!({"state": "built", "date": "2026-11-22", "status": "approved"}));
    must_fail("tracker-slice.schema.json", "a pr that is not a number", &json!({"state": "built", "date": "2026-11-22", "pr": "#9"}));
}

#[test]
fn episode_frontmatter_satisfies_its_schema() {
    let ok = serde_json::json!({
        "id": "ep-2026-11-01-builder-cargo-deadlock-t0198",
        "title": "Builder: Resolving Cargo Lock Contention",
        "author": "builder",
        "role": "builder",
        "timestamp": "2026-11-01T14:22:00Z",
        "kind": "episode",
        "source_type": "internal_empirical",
        "confidence": "high",
        "status": "active",
        "valid_until": null,
        "mission": "2026-11-01-core-engine-refactor",
        "session_id": "s_0042",
        "task_id": "t_0198",
        "skills_used": ["tdd-execution", "worktree-isolation"],
        "tools_invoked": ["shell-worktree-scoped", "test-runner"],
        "outcome": "resolved_after_failure",
        "error_fingerprints": ["Blocking waiting for file lock on package cache"],
        "target_files": ["Cargo.lock"],
        "supersedes": [],
        "tags": ["cargo", "flock"]
    });
    must_pass("episode.schema.json", "valid episode frontmatter", &ok);
    must_fail("episode.schema.json", "missing outcome", &serde_json::json!({
        "id": "ep-2026-11-01-builder-t01",
        "title": "t", "author": "builder", "role": "builder", "timestamp": "2026-11-01T14:22:00Z",
        "kind": "episode", "source_type": "internal_empirical", "confidence": "high",
        "status": "active", "mission": "m", "session_id": "s", "task_id": "t"
    }));
    must_fail("episode.schema.json", "bad outcome", &serde_json::json!({
        "id": "ep-2026-11-01-builder-t01",
        "title": "t", "author": "builder", "role": "builder", "timestamp": "2026-11-01T14:22:00Z",
        "kind": "episode", "source_type": "internal_empirical", "confidence": "high",
        "status": "active", "mission": "m", "session_id": "s", "task_id": "t", "outcome": "maybe"
    }));
}

#[test]
fn prompt_log_entries_satisfy_their_schema() {
    let ok = serde_json::json!({
        "ts": "2026-11-03T00:30:00.000Z", "task_id": "t_0001", "artifact": "missions/m1/artifacts/deck.html",
        "op": "create", "prompt": "make a deck", "artifact_hash": null, "prev": "genesis", "hash": "a".repeat(64)
    });
    must_pass("prompt-log.schema.json", "valid entry", &ok);
    let mut extra = ok.clone();
    extra["reply"] = serde_json::json!("model text");
    must_fail("prompt-log.schema.json", "a model reply is not a field", &extra);
    let mut sys = ok.clone();
    sys["prompt"] = serde_json::json!("");
    must_fail("prompt-log.schema.json", "empty prompt", &sys);
}

/// `specs/135` §25.4 AC-A11-5 (135-A11): the load-aware-scheduling skill exists, names `slot take` as the only record and never
/// teaches writing `BUILD-SLOTS.md`; the catalogs list it. It is on demand (in no manifest) until A9-L3 lists it (§23.2.7).
#[test]
fn ac_a11_5_the_skill_names_the_register_as_the_only_record() {
    let read = |p: &str| std::fs::read_to_string(root().join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
    let skill = read("skills/load-aware-scheduling/SKILL.md");
    assert!(skill.starts_with("---\nname: load-aware-scheduling\n"));
    assert!(skill.contains("**The register is the only record.** `slot take` is the only way to reserve a build."));
    assert!(skill.contains("never write, edit or delete it, and never count its lines yourself"));
    let teaches_writing = skill.lines().any(|l| {
        let l = l.to_lowercase();
        l.contains("build-slots.md") && (l.contains("add your line") || l.contains("write both") || l.contains("append") || l.contains("stricter of the two"))
    });
    assert!(!teaches_writing, "the skill never teaches writing BUILD-SLOTS.md");
    assert!(skill.contains("authorized_agents:\n  - orchestrator\n  - builder\n  - investigator\n"));
    assert!(read("skills/CATALOG.md").contains("| `load-aware-scheduling` |"));
    assert!(read("docs/reference/catalog.md").contains("load-aware-scheduling"), "regenerate docs/reference/catalog.md");
}

/// `specs/001` §6H.13 AC-H20: the H0.5 probe report answers, for each host, each item of §6H.15 that H1, H3 or H4 relies on; the
/// p95 values parse as numbers with a run count (or say `unverified`); the multi-session cases are all there; every fixture named exists.
#[test]
fn probe_report_complete() {
    let dir = root().join("dev/host-probe/001-h0.5");
    let text = std::fs::read_to_string(dir.join("README.md")).unwrap_or_else(|e| panic!("the probe index: {e}"));
    let rows = |heading: &str| -> Vec<Vec<String>> {
        let body = text.split(&format!("\n## {heading}")).nth(1).unwrap_or_else(|| panic!("section {heading}")).split("\n## ").next().unwrap();
        body.lines()
            .filter(|l| l.starts_with("| ") && !l.starts_with("| :--"))
            .skip(1) // the header row
            .map(|l| l.trim().trim_matches('|').split(" | ").map(|c| c.trim().to_string()).collect())
            .collect()
    };
    // A fixture reference is an exact host-relative path (`fixtures/X.json`) to a regular file inside that host's folder.
    let fixture_exists = |host: &str, cell: &str| -> Vec<String> {
        let mut named = vec![];
        for (i, part) in cell.split('`').enumerate() {
            if i % 2 == 1 && part.ends_with(".json") {
                let rel = std::path::Path::new(part);
                assert!(
                    rel.components().all(|c| matches!(c, std::path::Component::Normal(_))) && rel.components().count() >= 2,
                    "fixture {part} for {host} must be an exact host-relative path like fixtures/X.json"
                );
                let full = dir.join(host).join(rel);
                let meta = std::fs::symlink_metadata(&full).unwrap_or_else(|e| panic!("fixture {part} named for {host}: {e}"));
                assert!(meta.file_type().is_file() && !meta.file_type().is_symlink(), "fixture {part} named for {host} is not a regular file (a symlink is refused)");
                let mut walk = dir.join(host);
                assert!(!std::fs::symlink_metadata(&walk).unwrap().file_type().is_symlink(), "the host directory {host} is a symlink");
                for c in rel.parent().into_iter().flat_map(|p| p.components()) {
                    walk.push(c);
                    assert!(!std::fs::symlink_metadata(&walk).unwrap().file_type().is_symlink(), "fixture {part} for {host} passes through a symlink");
                }
                named.push(part.to_string());
            }
        }
        named
    };
    let status_ok = |s: &str| matches!(s, "verified" | "partial" | "unverified");

    // Items.
    let items = rows("Items");
    let common = ["5.1", "5.2", "5.3", "8.1", "8.2", "8.3", "11.1", "11.2", "11.3", "11.4", "11.5", "11.6", "12.1", "12.2"];
    let extra: [(&str, &[&str]); 3] = [
        ("claude-code", &["4.1", "4.2", "4.3", "4.4"]),
        ("copilot", &["2.1", "2.2", "2.3", "2.4", "2.5", "2.6", "11.7", "12.3"]),
        ("agy", &["3.1", "3.2", "3.3", "3.4", "3.5"]),
    ];
    for (host, more) in extra {
        for id in common.iter().chain(more.iter()) {
            let row = items.iter().find(|r| r[0] == *id && r[1] == host).unwrap_or_else(|| panic!("no answer for item {id} on {host}"));
            assert_eq!(row.len(), 6, "item {id} on {host} has the six fields");
            assert!(status_ok(&row[3]), "item {id} on {host}: status {:?}", row[3]);
            assert!(!row[2].is_empty() && row[4].len() >= 6, "item {id} on {host}: an empty answer");
            let named = fixture_exists(host, &row[5]);
            if row[3] == "verified" {
                let types = ["measurement", "process listing", "environment listing", "live model reply", "screenshot"];
                let explicit = types.iter().any(|t| row[5] == format!("none (evidence: {t})"));
                assert!(!named.is_empty() || explicit, "item {id} on {host} is verified but cites no existing fixture and names no evidence type: {:?}", row[5]);
            }
        }
    }
    // The two the operator asked to see unverified stay so until a run answers them.
    let status_of = |id: &str, host: &str| items.iter().find(|r| r[0] == id && r[1] == host).map(|r| r[3].clone()).unwrap();
    assert_eq!(status_of("11.6", "agy"), "unverified");
    assert_eq!(status_of("11.5", "claude-code"), "unverified");

    // p95: a number with its run count, or `unverified` with none.
    let p95 = rows("`--hook messages` and hook latency (p95)");
    assert!(p95.iter().any(|r| r[0].contains("messages") && r[2] == "empty") && p95.iter().any(|r| r[0].contains("messages") && r[2] == "200 rows"), "the messages rows");
    for r in &p95 {
        assert_eq!(r.len(), 6, "p95 row {r:?}");
        match r[4].parse::<f64>() {
            Ok(v) => assert!(v.is_finite() && v > 0.0 && r[3].parse::<u32>().unwrap_or(0) > 0, "a measured p95 needs a positive run count: {r:?}"),
            Err(_) => assert!(r[4] == "n/a" && r[3] == "0" && r[5].starts_with("unverified"), "an unmeasured p95 says so: {r:?}"),
        }
    }
    // H3 (`specs/001` §6H.14) measured `--hook messages` with an empty store and with 200 rows: both are numbers now, and under
    // OD-8's 50 ms, which the mid-turn entries in the hooks files rely on (§6H.5 item 3).
    for store in ["empty", "200 rows"] {
        let row = p95.iter().find(|r| r[0] == "`messages`" && r[2] == store).unwrap_or_else(|| panic!("the messages {store} row"));
        assert!(row[4].parse::<f64>().is_ok_and(|v| v.is_finite() && v > 0.0 && v <= 50.0) && row[3].parse::<u32>().unwrap_or(0) > 0, "H3's messages {store} p95: a number at most 50 with a run count: {row:?}");
    }
    for hook in ["`pre-tool`", "`prompt`"] {
        let row = p95.iter().find(|r| r[0] == hook && r[1] == "claude-code").unwrap_or_else(|| panic!("the baseline {hook} timing row"));
        assert!(row[4].parse::<f64>().is_ok_and(|v| v.is_finite() && v > 0.0) && row[3].parse::<u32>().unwrap_or(0) > 0, "baseline {hook} needs a finite positive p95 and a run count: {row:?}");
    }

    // Multi-session cases: every case on every host.
    let cases = rows("Multi-session cases");
    for case in ["M1", "M2", "M3", "M4"] {
        for host in ["claude-code", "copilot", "agy"] {
            let row = cases.iter().find(|r| r[0].starts_with(case) && r[1] == host).unwrap_or_else(|| panic!("no {case} outcome for {host}"));
            assert!(status_ok(&row[2]) && row[3].len() >= 6, "{case} on {host}: {row:?}");
            let named = fixture_exists(host, &row[4]);
            if row[2] != "unverified" {
                assert!(!named.is_empty(), "{case} on {host} is {} but names no fixture", row[2]);
            }
        }
    }

    // Privacy (105 §4 item 4): no fixture, report or script keeps a prompt, a home path or a real id.
    let has_uuid = |s: &str| {
        let b = s.as_bytes();
        (0..b.len().saturating_sub(36)).any(|i| {
            let w = &b[i..i + 36];
            [8, 13, 18, 23].iter().all(|&k| w[k] == b'-') && w.iter().enumerate().all(|(k, c)| [8, 13, 18, 23].contains(&k) || c.is_ascii_hexdigit())
        })
    };
    // A prompt-bearing key may hold only nothing or a placeholder, at any depth (`toolArgs.prompt`, agy `lastUserInput`).
    fn scan(v: &Value, path: &str, file: &str) {
        const KEYS: [&str; 9] = ["prompt", "initialprompt", "lastuserinput", "user_prompt", "response", "last_assistant_message", "custominstructions", "custom_instructions", "user_markdown"];
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    if KEYS.contains(&k.to_lowercase().as_str()) {
                        // Only an empty value, null, or one of the documented placeholders; a structure is refused whole.
                        let ok = x.is_null() || x.as_str().is_some_and(|t| ["", "<redacted>", "<prompt>", "<redacted-prompt>"].contains(&t));
                        assert!(ok, "{file} keeps a prompt value at {path}.{k}");
                    }
                    scan(x, &format!("{path}.{k}"), file);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| scan(x, path, file)),
            _ => {}
        }
    }
    for e in walkdir::WalkDir::new(&dir).into_iter().filter_map(Result::ok).filter(|e| e.file_type().is_file()) {
        let ext = e.path().extension().and_then(|x| x.to_str()).unwrap_or("");
        if !matches!(ext, "json" | "md" | "sh") {
            continue;
        }
        let s = std::fs::read_to_string(e.path()).unwrap();
        let name = e.path().display().to_string();
        assert!(!s.contains("/Users/") && !s.contains("jessevondoom"), "{name} keeps a home path");
        assert!(!has_uuid(&s), "{name} keeps a real id");
        if ext == "json" {
            let v: Value = serde_json::from_str(&s).unwrap_or_else(|x| panic!("{name}: {x}"));
            scan(&v, "", &name);
        }
    }
    // The reports quote no operator prompt: a probe's own task text is fine, an operator's words are not.
    for e in walkdir::WalkDir::new(&dir).into_iter().filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "md")) {
        let s = std::fs::read_to_string(e.path()).unwrap();
        for bad in ["H05-CANARY-OPERATOR-PROMPT-A", "H05-CANARY-OPERATOR-PROMPT-B"] {
            assert!(!s.contains(bad), "{} quotes an operator prompt ({bad})", e.path().display());
        }
    }
}

/// `specs/001` §6H.13 AC-H20 and 105 §4 item 4: the probe's sanitizer is run on samples. It redacts a prompt-bearing value at any depth,
/// whole when the value is a structure, and fails closed (no output, exit 1) on a non-JSON input or a non-object root.
#[test]
fn probe_sanitizer_redacts_prompts_and_fails_closed() {
    use std::io::Write;
    let script = root().join("dev/host-probe/001-h0.5/sanitize.py");
    let run = |input: &str| -> (bool, String) {
        let mut child = std::process::Command::new("python3")
            .arg(&script)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("python3 runs the sanitizer");
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap())
    };
    let canary = "H05-CANARY-OPERATOR-PROMPT-C";
    let sample = format!(
        r#"{{"tool_name":"bash","prompt":"{canary}","toolArgs":{{"prompt":"{canary}","n":1}},"a":[{{"lastUserInput":"{canary}"}}],
        "initialPrompt":{{"parts":["{canary}"]}},"Prompt":["{canary}"],"user_prompt":42,"response":"","keep":"fine",
        "toolCall":{{"args":{{"Arguments":"{{\"prompt\":\"{canary}\",\"ok\":1}}","Broken":"{{\"prompt\":\"{canary}","Plain":"{{}}","arguments":"{canary} not json","toolArgs":"{{\"a\":NaN}}","Arguments2":"x","args":"\"{canary}\"","arguments3":1}}}}}}"#
    );
    let (ok, out) = run(&sample);
    assert!(ok, "a JSON object is sanitized");
    assert!(!out.contains(canary), "a prompt canary survived: {out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    // A string field that holds JSON is parsed and sanitized; one that does not parse is dropped whole.
    let nested: Value = serde_json::from_str(v["toolCall"]["args"]["Arguments"].as_str().unwrap()).unwrap();
    assert_eq!((nested["prompt"].as_str(), nested["ok"].as_i64()), (Some("<redacted>"), Some(1)));
    assert_eq!(v["toolCall"]["args"]["Broken"], "<redacted>");
    assert_eq!(v["toolCall"]["args"]["Plain"], "{}");
    assert_eq!(v["toolCall"]["args"]["arguments"], "<redacted>", "an argument string that is not JSON is dropped whatever its prefix");
    assert_eq!(v["toolCall"]["args"]["args"], "<redacted>", "an argument string that decodes to a JSON string is dropped, not written back");
    assert_eq!(v["toolCall"]["args"]["toolArgs"], "<redacted>", "a non-finite constant inside an argument string is dropped");
    assert_eq!(v["prompt"], "<redacted>");
    assert_eq!(v["toolArgs"]["prompt"], "<redacted>");
    assert_eq!(v["a"][0]["lastUserInput"], "<redacted>");
    assert_eq!(v["initialPrompt"], "<redacted>", "a structured prompt value is redacted whole");
    assert_eq!(v["Prompt"], "<redacted>");
    assert_eq!(v["user_prompt"], "<redacted>", "a non-string prompt value is redacted whole");
    assert_eq!(v["response"], "", "an empty value stays empty");
    assert_eq!((v["tool_name"].as_str(), v["keep"].as_str(), v["toolArgs"]["n"].as_i64()), (Some("bash"), Some("fine"), Some(1)));
    // An argument string that decodes to an array is dropped whole, also when it sits inside an encoded argument object.
    let arr = format!("[\"{canary}\"]");
    let nested_obj = serde_json::json!({"args": arr.clone(), "ok": 1}).to_string();
    let sample2 = serde_json::json!({"toolCall": {"args": {"Arguments": arr, "toolArgs": nested_obj}}}).to_string();
    let (ok, out) = run(&sample2);
    assert!(ok && !out.contains(canary), "an encoded array under an argument key must not keep its elements: {out}");
    let v2: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v2["toolCall"]["args"]["Arguments"], "<redacted>");
    let inner: Value = serde_json::from_str(v2["toolCall"]["args"]["toolArgs"].as_str().unwrap()).unwrap();
    assert_eq!((inner["args"].as_str(), inner["ok"].as_i64()), (Some("<redacted>"), Some(1)), "argument keys inside a decoded object are handled the same way");
    for bad in ["not json", "", "[1,2]", "\"a string\"", "42", r#"{"a":NaN}"#, r#"{"a":Infinity}"#, r#"{"a":-Infinity}"#] {
        let (ok, out) = run(bad);
        assert!(!ok && out.is_empty(), "{bad:?} must fail closed with no output");
    }
}

/// `specs/001` §6H.8 item 1 and §6H.5 (H3, AC-H12, AC-H18's matchers): every host's hooks file runs its own host ID and carries the
/// entries the measured p95 and H0.5 cleared. Claude Code's plugin file is in the ecosystem drift check above; Copilot's own file is
/// the one `delphi plugin export --host copilot` writes (spec 148 S2 ships no `ecosystem/copilot/` tree), checked here as exported.
#[test]
fn every_hooks_file_runs_its_own_host_and_the_cleared_entries() {
    let repo = root();
    let claude: Value = serde_json::from_str(&std::fs::read_to_string(repo.join("ecosystem/claude-code/delphi/hooks/hooks.json")).unwrap()).unwrap();
    let text = claude.to_string();
    assert!(!text.contains("--hook messages"), "Claude Code gets no mid-turn entry until a probe shows PreToolUse context reaching the model (H0.5 8.3)");
    assert!(!text.contains("--host copilot"), "the Claude Code plugin runs as claude-code only");
    let inbox = claude["hooks"]["PreToolUse"].as_array().unwrap().iter().any(|e| e["matcher"] == "mcp__.*delphi.*__inbox|delphi-inbox");
    assert!(inbox, "the plugin's inbox pre-tool entry (H2)");

    let agy: Value = serde_json::from_str(&std::fs::read_to_string(repo.join("ecosystem/agy/delphi/hooks.json")).unwrap()).unwrap();
    let pre = agy["delphi"]["PreInvocation"].as_array().unwrap();
    assert_eq!(pre.len(), 2, "147's prompt handler, then the messages handler");
    assert!(pre[0]["command"].as_str().unwrap().ends_with("mcp --hook prompt --host agy"));
    assert!(pre[1]["command"].as_str().unwrap().ends_with("mcp --hook messages --host agy"));

    let out = tempfile::tempdir().unwrap();
    let dir = out.path().join("copilot");
    let home = out.path().join("home");
    let o = Command::new(DELPHI).args(["plugin", "export", "--host", "copilot", "--out", dir.to_str().unwrap()]).env("DELPHI_HOME", &home).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let cop: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("hooks/delphi.json")).unwrap()).unwrap();
    let hooks = cop["hooks"].as_object().unwrap();
    // `specs/001` §6H.19 item 3 (001-A9-E3): Copilot's own file wires only the mid-turn notice, under the one host ID `copilot`.
    let want = [("postToolUse", "messages")];
    assert_eq!(hooks.len(), want.len(), "{cop}");
    for (event, ours) in want {
        let bash = hooks[event][0]["bash"].as_str().unwrap_or_else(|| panic!("{event}"));
        assert!(bash.ends_with(&format!("mcp --hook {ours} --host copilot")), "{event}: {bash}");
    }
    assert!(!cop.to_string().contains("copilot-cli"), "no file passes the alias");
    // AC-H22: the checked-in plugin file and Copilot's never wire the same event (and tool matcher) to the same Delphi hook.
    let hook_of = |cmd: &str| cmd.split_whitespace().skip_while(|w| *w != "--hook").nth(1).unwrap_or_default().to_string();
    for (event, entries) in hooks {
        for e in entries.as_array().unwrap() {
            let (m, h) = (e["matcher"].as_str(), hook_of(e["bash"].as_str().unwrap()));
            for (pe, pentries) in claude["hooks"].as_object().unwrap() {
                for pentry in pentries.as_array().unwrap() {
                    let pm = pentry["matcher"].as_str();
                    for ph in pentry["hooks"].as_array().unwrap() {
                        let same = pe.eq_ignore_ascii_case(event) && (m.is_none() || pm.is_none() || m == pm) && hook_of(ph["command"].as_str().unwrap()) == h;
                        assert!(!same, "both files wire {event} ({m:?}) to `--hook {h}`");
                    }
                }
            }
        }
    }
}
