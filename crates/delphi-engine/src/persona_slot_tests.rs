//! The persona slot of a daemon seat (`specs/001` §6G): the switch `[theme] persona`, the slot's place in the prompt, and that the
//! persona never reaches a persisted record. The acceptance table names `crates/delphi-engine/tests/persona_slot.rs`; the tests live
//! here because they drive a real engine through the crate's own test kit, which an integration test cannot reach.

use crate::model::Step;
use crate::testkit::setup;
use std::path::{Path, PathBuf};

/// The system blocks and the first user text of request `i`, with the fixture's temporary folder written as `<ROOT>` and the task's
/// random section nonce as `<NONCE>`, so the text is the same on every run.
fn prompt_of(f: &crate::testkit::Fx, i: usize) -> serde_json::Value {
    let req = &f.model.requests()[i];
    let root = f.root.to_string_lossy().to_string();
    let body = req.body.to_string();
    let nonce = body.split("nonce=\\\"").nth(1).and_then(|r| r.split('\\').next()).unwrap_or("").to_string();
    let clean = |s: &str| {
        let s = s.replace(&root, "<ROOT>");
        if nonce.is_empty() { s } else { s.replace(&format!("nonce=\"{nonce}\""), "nonce=\"<NONCE>\"") }
    };
    let system: Vec<String> = req.body["system"].as_array().map(|a| a.iter().filter_map(|b| b["text"].as_str()).map(clean).collect()).unwrap_or_default();
    let first_user = req.body["messages"][0]["content"]
        .as_array()
        .map(|a| a.iter().filter_map(|b| b["text"].as_str()).map(clean).collect::<Vec<_>>().join("\n"))
        .or_else(|| req.body["messages"][0]["content"].as_str().map(clean))
        .unwrap_or_default();
    serde_json::json!({ "system": system, "first_user": first_user })
}

fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/persona").join(name)
}

/// Compare `got` with the golden `name`; `DELPHI_BLESS_PERSONA=1` writes it. The goldens were written from `main` before the switch
/// existed (`specs/001` §6G.2 item 5).
fn against_golden(name: &str, got: &serde_json::Value) {
    let path = golden_path(name);
    let text = serde_json::to_string_pretty(got).unwrap() + "\n";
    if std::env::var_os("DELPHI_BLESS_PERSONA").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{} is missing: run DELPHI_BLESS_PERSONA=1 on main", path.display()));
    assert!(text == want, "the seat's prompt changed with the persona off: compare with {}\n--- got ---\n{}", path.display(), text);
}

// AC-P1: with the key absent, a daemon seat's IPR (its system sections and its first user text) is byte-identical to the one built
// before the switch existed.
#[tokio::test]
async fn off_is_byte_identical() {
    for role in ["architect", "red-team"] {
        let f = setup(vec![Step::text("ok")], 5.0, |_| {});
        f.engine.run_task(&f.m, role, "Draft the plan").await.unwrap();
        against_golden(&format!("off-{role}.json"), &prompt_of(&f, 0));
    }
}

/// The engine and the workspace of `f` set to `[theme] persona = <value>`: the daemon's config, and the workspace's `config.toml`,
/// which the host packs read.
fn turn_on(f: &crate::testkit::Fx, value: &str) {
    let text = format!("{}\n[theme]\nname = \"greek\"\npersona = {value}\n", crate::testkit::CONFIG);
    f.engine.cfg.set(delphi_adapter::config::Config::parse(&text).unwrap());
    std::fs::write(f.engine.ws.dir.join("config.toml"), &text).unwrap();
}

/// The section tags of a system prompt, in order.
fn tags(system: &[String]) -> Vec<String> {
    system.iter().map(|b| b.trim_start_matches('<').split([' ', '>']).next().unwrap_or("").to_string()).collect()
}

/// The section tags of a pack's body, in order.
fn pack_tags(pack: &str) -> Vec<String> {
    let known = delphi_adapter::ipr::SECTION_TAGS;
    pack.lines().filter_map(|l| l.strip_prefix('<')).map(|l| l.split([' ', '>']).next().unwrap_or("").to_string()).filter(|t| known.contains(&t.as_str())).collect()
}

/// `persona` sits after governance, the role and its skills, and before guidance and everything after it.
fn persona_after_role_before_the_rest(t: &[String]) {
    let at = t.iter().position(|x| x == "persona").unwrap_or_else(|| panic!("no persona section: {t:?}"));
    assert_eq!(&t[..2], ["governance", "role"], "{t:?}");
    assert!(t[2..at].iter().all(|x| x == "skills"), "only the skills come between the role and the persona: {t:?}");
    assert!(t[at + 1..].iter().all(|x| ["guidance", "heuristics", "bundle_skills", "lessons"].contains(&x.as_str())), "{t:?}");
    assert_eq!(t.iter().filter(|x| *x == "persona").count(), 1);
}

// AC-P4: with `theme`, the `persona` section follows governance, role and skills and precedes guidance, on both paths, and both paths
// carry the same text.
#[tokio::test]
async fn slot_order_on_both_paths() {
    let f = setup(vec![Step::text("ok")], 5.0, |_| {});
    turn_on(&f, "\"theme\"");
    f.engine.run_task(&f.m, "red-team", "Attack the plan").await.unwrap();
    let p = prompt_of(&f, 0);
    let system: Vec<String> = p["system"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
    persona_after_role_before_the_rest(&tags(&system));
    let seat = system.iter().find(|s| s.starts_with("<persona ")).unwrap().clone();
    let want = crate::persona::slot(delphi_adapter::config::PersonaMode::Theme, delphi_core::theme_names::DEFAULT_THEME_TEXT, "red-team", core_of("red-team").as_deref()).unwrap().unwrap();
    assert!(seat.contains(&want), "{seat}");
    assert!(!p["first_user"].as_str().unwrap().contains(&want), "the persona is never in the user channel");

    let packs = crate::mcp_packs::Packs::new(f.engine.ws.clone());
    for detail in [crate::mcp_packs::Detail::Full, crate::mcp_packs::Detail::Compact] {
        let pack = packs.pack_for("red-team", false, detail, Some("claude-code")).unwrap();
        persona_after_role_before_the_rest(&pack_tags(&pack));
        assert!(pack.contains(&want), "the pack carries the seat's text");
    }
    // `true` is `theme`.
    turn_on(&f, "true");
    assert!(packs.pack_for("red-team", false, crate::mcp_packs::Detail::Compact, None).unwrap().contains(&want));
}

/// The `persona_core` of a shipped role.
fn core_of(role: &str) -> Option<String> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agents").join(role).join("AGENT.md")).unwrap();
    crate::workspace::AgentManifest::parse(&text).unwrap().persona_core
}

// `core` (P1 in place): the slot is the role's clause alone, with no name and no voice, on both paths.
#[tokio::test]
async fn core_is_the_clause_alone_on_both_paths() {
    let f = setup(vec![Step::text("ok")], 5.0, |_| {});
    turn_on(&f, "\"core\"");
    f.engine.run_task(&f.m, "architect", "Draft it").await.unwrap();
    let want = format!("You are the architect role. {}", core_of("architect").unwrap());
    let p = prompt_of(&f, 0);
    let system: Vec<String> = p["system"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
    let seat = system.iter().find(|s| s.starts_with("<persona ")).unwrap();
    assert_eq!(seat.lines().nth(1), Some(want.as_str()), "{seat}");
    let pack = crate::mcp_packs::Packs::new(f.engine.ws.clone()).pack_for("architect", false, crate::mcp_packs::Detail::Compact, None).unwrap();
    assert!(pack.contains(&format!("\n{want}\n</persona>")), "the pack carries the seat's text");
}

/// A schema-2 test pack with its own names and voices, none of which appears anywhere else, installed as the theme `zeta`.
fn zeta_pack(ws: &crate::workspace::WorkspacePaths) -> Vec<String> {
    let mut roles = String::new();
    let mut marks = Vec::new();
    for (i, r) in crate::frontmatter::ROLES.iter().enumerate() {
        let (name, voice) = (format!("Zqname{i}x"), format!("zqvoice{i}x and quiet"));
        roles.push_str(&format!("  {r}: {{ name: \"{name}\", epithet: \"e{i}\", voice: \"{voice}\" }}\n"));
        marks.push(name);
        marks.push(format!("zqvoice{i}x"));
    }
    let text = format!("---\nid: theme-zeta\ntheme_schema: 2\n---\n\n```yaml\nlabels:\n  console: \"Zqconsole\"\n  narrator: \"Zqnarrator\"\n  agent_team: \"Zqteam\"\nroles:\n{roles}```\n");
    std::fs::create_dir_all(ws.home.join("themes/zeta")).unwrap();
    std::fs::write(ws.home.join("themes/zeta/theme.md"), text).unwrap();
    marks
}

/// One recorded mission under the theme `theme` with the persona on: a read and an answer, by the architect.
async fn replay(theme: &str) -> (crate::testkit::Fx, Vec<String>) {
    let steps = vec![
        Step::tool("c1", "read_file", serde_json::json!({"path": "@project/app/src/lib.rs"})),
        Step::text("done"),
    ];
    let f = setup(steps, 5.0, |_| {});
    let marks = if theme == "zeta" { zeta_pack(&f.engine.ws) } else { vec![] };
    let text = format!("{}\n[theme]\nname = \"{theme}\"\npersona = \"theme\"\n", crate::testkit::CONFIG);
    f.engine.cfg.set(delphi_adapter::config::Config::parse(&text).unwrap());
    std::fs::write(f.engine.ws.dir.join("config.toml"), &text).unwrap();
    f.engine.run_task(&f.m, "architect", "Read the library").await.unwrap();
    (f, marks)
}

/// What a mission did, without what differs by run: each event's kind and its tool calls with their arguments, the answers, and the
/// files written under the workspace (paths only).
fn behaviour(f: &crate::testkit::Fx) -> (Vec<String>, Vec<String>) {
    let events: Vec<String> = f
        .m
        .replay()
        .unwrap()
        .into_iter()
        .map(|e| {
            let p = &e.payload;
            let detail = [p.get("tool"), p.get("name"), p.get("arguments"), p.get("args"), p.get("status"), p.get("text")].into_iter().flatten().map(|v| v.to_string()).collect::<Vec<_>>().join(" ");
            format!("{} {}", e.kind, detail)
        })
        .collect();
    let mut files = Vec::new();
    let mut stack = vec![f.engine.ws.dir.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().is_some_and(|n| n != "config.toml") {
                files.push(p.strip_prefix(&f.engine.ws.dir).unwrap().display().to_string());
            }
        }
    }
    files.sort();
    (events, files)
}

// AC-P9 (`specs/001` §7 test 10, with the slot on, §6G.3 item 2): one recorded mission, a mock provider, greek against a test pack.
// Tool calls, answers, persisted events and files are the same apart from rendered names. With a mock provider this shows only that
// no code path branches on the persona.
#[tokio::test]
async fn replay_is_identical_across_themes_with_the_slot_on() {
    let (greek, _) = replay("greek").await;
    let (zeta, marks) = replay("zeta").await;
    let sys = |f: &crate::testkit::Fx| f.model.requests()[0].body["system"].to_string();
    assert!(sys(&zeta).contains(&marks[0]) || marks.iter().any(|m| sys(&zeta).contains(m)), "the test pack's persona reached the seat");
    assert_ne!(sys(&greek), sys(&zeta), "the two seats were given different personas");
    assert_eq!(behaviour(&greek), behaviour(&zeta));
    assert_eq!(greek.model.requests().len(), zeta.model.requests().len());
    for (a, b) in greek.model.requests().iter().zip(zeta.model.requests().iter()) {
        assert_eq!(a.body["tools"], b.body["tools"], "the same tools were offered");
    }
}

// AC-P11: no persona text, voice or theme name is written to any event, trace, log or other file of the workspace or its home.
#[tokio::test]
async fn persona_not_persisted() {
    let (f, marks) = replay("zeta").await;
    let persona = crate::persona::slot(delphi_adapter::config::PersonaMode::Theme, &crate::persona::pack_text(&f.engine.ws), "architect", core_of("architect").as_deref()).unwrap().unwrap();
    assert!(f.model.requests()[0].body["system"].to_string().contains(&persona), "the persona reached the seat");
    let pack = f.engine.ws.home.join("themes/zeta/theme.md");
    let mut stack = vec![f.root.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p == pack {
                continue;
            }
            let bytes = std::fs::read(&p).unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes);
            for m in marks.iter().map(String::as_str).chain([persona.as_str()]) {
                assert!(!text.contains(m), "{} holds `{}`", p.display(), m);
            }
        }
    }
}
