//! The core personas (`specs/001` §6G.1, §6G.3 item 1): every shipped role's `persona_core`, and the slot each built-in pack assembles
//! from it. AC-P7 and AC-P8.

use delphi_adapter::config::PersonaMode;
use delphi_engine::persona::{self, CORE_MAX, DIRECTIVE_PATTERNS, SLOT_MAX};
use delphi_engine::workspace::AgentManifest;
use std::path::{Path, PathBuf};

const PACKS: [&str; 3] = ["greek", "adventure", "ponies"];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn roles() -> Vec<&'static str> {
    delphi_engine::frontmatter::ROLES.to_vec()
}

fn core(role: &str) -> String {
    let text = std::fs::read_to_string(repo().join("agents").join(role).join("AGENT.md")).unwrap();
    AgentManifest::parse(&text).unwrap().persona_core.unwrap_or_else(|| panic!("agents/{role}/AGENT.md has no persona_core"))
}

fn pack(name: &str) -> String {
    std::fs::read_to_string(repo().join("themes").join(name).join("theme.md")).unwrap()
}

/// The `name` and `voice` a pack gives `role`.
fn name_and_voice(pack_text: &str, role: &str) -> (String, String) {
    let start = pack_text.find("```yaml\n").unwrap() + 8;
    let end = pack_text[start..].find("\n```").unwrap() + start;
    let root: serde_yaml::Value = serde_yaml::from_str(&pack_text[start..end]).unwrap();
    let entry = &root["roles"][role];
    (entry["name"].as_str().unwrap().to_string(), entry["voice"].as_str().unwrap_or_else(|| panic!("{role} has no voice")).to_string())
}

// AC-P7: all 13 manifests carry a `persona_core` of at most 240 characters that passes `DIRECTIVE_PATTERNS` and the forbidden
// characters; every assembled built-in slot is at most 400 characters.
#[test]
fn every_role_has_a_core_within_its_cap_and_every_slot_fits() {
    assert_eq!(roles().len(), 13);
    for role in roles() {
        let c = core(role);
        assert!(c.chars().count() <= CORE_MAX, "{role}: {} characters", c.chars().count());
        assert!(persona::core_errors(&c).is_empty(), "{role}: {:?}", persona::core_errors(&c));
        assert!(DIRECTIVE_PATTERNS.iter().all(|p| !c.to_lowercase().contains(p)), "{role}");
        assert!(c.starts_with("You ") || c.contains(" you "), "{role}: the clause is written in the second person");
        for p in PACKS {
            let s = persona::slot(PersonaMode::Theme, &pack(p), role, Some(&c)).unwrap_or_else(|e| panic!("{p}/{role}: {e}")).unwrap();
            assert!(s.chars().count() <= SLOT_MAX, "{p}/{role}: {} characters", s.chars().count());
        }
        let s = persona::slot(PersonaMode::Core, "", role, Some(&c)).unwrap().unwrap();
        assert!(s.chars().count() <= SLOT_MAX);
    }
}

// AC-P8 (§6G.3 item 1): for every role and every built-in pack, the assembled slot is the template filled with that pack's name and
// voice and the role's single `persona_core`. Removing the name and the voice leaves the same bytes in every pack.
#[test]
fn core_is_identical_across_packs() {
    for role in roles() {
        let c = core(role);
        let mut rests = Vec::new();
        for p in PACKS {
            let text = pack(p);
            let (name, voice) = name_and_voice(&text, role);
            let s = persona::slot(PersonaMode::Theme, &text, role, Some(&c)).unwrap().unwrap();
            assert_eq!(s, format!("You are {name}: {voice}. {c}"), "{p}/{role}");
            rests.push(s.replacen(&name, "", 1).replacen(&voice, "", 1));
        }
        assert!(rests.windows(2).all(|w| w[0] == w[1]), "{role}: {rests:?}");
    }
}

// OD-6: the advocate's voices carry no "empathetic", and the adventure assistant's carries "loyal", not "cheerful".
#[test]
fn the_sycophancy_words_are_gone() {
    for p in PACKS {
        let (_, v) = name_and_voice(&pack(p), "advocate");
        assert!(!v.contains("empathetic"), "{p}: {v}");
    }
    let (_, v) = name_and_voice(&pack("adventure"), "assistant");
    assert!(v.contains("loyal") && !v.contains("cheerful"), "{v}");
}
