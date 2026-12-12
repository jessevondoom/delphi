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
    std::fs::write(f.engine.ws.dir.join("config.toml"), format!("[theme]\nname = \"greek\"\npersona = {value}\n")).unwrap();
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
    let want = crate::persona::slot(delphi_adapter::config::PersonaMode::Theme, delphi_core::theme_names::DEFAULT_THEME_TEXT, "red-team").unwrap().unwrap();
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

// AC-P5: before the core personas exist, `core` is refused at load with a message naming P1, on both paths.
#[tokio::test]
async fn core_needs_p1() {
    let f = setup(vec![], 5.0, |_| {});
    let text = format!("{}\n[theme]\npersona = \"core\"\n", crate::testkit::CONFIG);
    let e = delphi_adapter::config::Config::parse(&text).unwrap_err().join("; ");
    assert!(e.contains("slice P1"), "{e}");
    std::fs::write(f.engine.ws.dir.join("config.toml"), "[theme]\npersona = \"core\"\n").unwrap();
    let e = crate::mcp_packs::Packs::new(f.engine.ws.clone()).pack_for("builder", false, crate::mcp_packs::Detail::Compact, None).unwrap_err();
    assert!(e.contains("slice P1"), "{e}");
    assert!(crate::persona::slot(delphi_adapter::config::PersonaMode::Core, delphi_core::theme_names::DEFAULT_THEME_TEXT, "builder").unwrap_err().contains("slice P1"));
}
