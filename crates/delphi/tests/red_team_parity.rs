//! The parity test as a core trait of the red-team (`specs/001` §6I, amendment 001-A10): ACs 001-A10-1 and 001-A10-5.

use delphi_engine::workspace::AgentManifest;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The phrases AC 001-A10-1 names: §2 item 4 and the §3 blind spot carry each of them.
const PHRASES: [&str; 8] = ["GOVERNANCE §5.13", "effective policy", "never replaces an effective host denial", "Unknown is not permission", "§5.4", "rejects legitimate work", "is not a gate", "is withdrawn"];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn manifest_text() -> String {
    std::fs::read_to_string(repo().join("agents/red-team/AGENT.md")).unwrap()
}

/// The text of the manifest section that starts with `heading`, up to the next `## ` heading.
fn section<'a>(text: &'a str, heading: &str) -> &'a str {
    let from = text.find(heading).unwrap_or_else(|| panic!("the red-team manifest has no `{heading}`"));
    let rest = &text[from + heading.len()..];
    &rest[..rest.find("\n## ").unwrap_or(rest.len())]
}

// AC 001-A10-1: §2 gains item 4 (the parity test) and §3 the "Security theater" blind spot, carrying the named phrases between them; the
// manifest still parses as a manifest (the frontmatter is unchanged; `delphi lint` checks the rest of it).
#[test]
fn manifest_carries_the_parity_test() {
    let text = manifest_text();
    let m = AgentManifest::parse(&text).unwrap();
    assert_eq!(m.id, "red-team");
    let s2 = section(&text, "## 2. Core Responsibilities");
    let s3 = section(&text, "## 3. Blind Spots & Counterweights");
    assert!(s2.contains("\n4. **The parity test (no security theater, GOVERNANCE §5.13):**"), "§2 has no item 4");
    assert!(s3.contains("\n- **Security theater:**") && s3.contains("**Counterweight (the parity test, §2 item 4):**"), "§3 has no security-theater blind spot");
    let both = format!("{s2}\n{s3}");
    for p in PHRASES {
        assert!(both.contains(p), "§2 and §3 lack `{p}`");
    }
    // Every case the cumulative rule names is in item 4.
    for case in ["**Kept boundary.**", "**The host allows it.**", "**The host prompts for it.**", "**The host denies it.**", "**Unknown.**", "**The cases are cumulative:**"] {
        assert!(s2.contains(case), "§2 item 4 lacks {case}");
    }
    // The manifest's own frontmatter keys are untouched by the amendment (`persona_core` is unchanged, §6I).
    assert_eq!(m.persona_core.as_deref(), Some("Every attack you make names how the plan breaks and how to fix it; when you find no flaw, you say so plainly."));
}

#[derive(Deserialize)]
struct Cases {
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: u32,
    scenario: String,
    host_policy: String,
    decision: String,
    clauses: Vec<String>,
}

// AC 001-A10-5: the case table holds the nine review cases, each with a scenario, the host's effective policy, the expected decision and
// at least one clause that decides it, and every clause is present, verbatim, in the manifest.
#[test]
fn every_parity_case_has_a_deciding_clause() {
    let path = repo().join("crates/delphi/tests/fixtures/red_team_parity_cases.toml");
    let cases: Cases = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let ids: Vec<u32> = cases.case.iter().map(|c| c.id).collect();
    assert_eq!(ids, (1..=9).collect::<Vec<_>>(), "nine cases, numbered as §6I numbers them");
    let text = manifest_text();
    let body = AgentManifest::parse(&text).unwrap().body;
    for c in &cases.case {
        for (field, v) in [("scenario", &c.scenario), ("host_policy", &c.host_policy), ("decision", &c.decision)] {
            assert!(!v.trim().is_empty(), "case {}: `{field}` is empty", c.id);
        }
        assert!(!c.clauses.is_empty(), "case {}: no deciding clause", c.id);
        for clause in &c.clauses {
            assert!(body.contains(clause.as_str()), "case {}: the clause is not in the red-team manifest: {clause}", c.id);
        }
    }
    // The decisions the amendment fixes, so a fixture edit cannot quietly reverse one.
    let decision = |id: u32| cases.case.iter().find(|c| c.id == id).unwrap().decision.to_lowercase();
    assert!(decision(1).contains("withdrawn with no severity"));
    assert!(decision(2).contains("stands") && decision(2).contains("asks"));
    assert!(decision(3).contains("stands") && decision(3).contains("refuses"));
    assert!(decision(4).contains("rejected") && decision(4).contains("stays required"));
    assert!(decision(5).contains("open question") && decision(5).contains("neither withdrawn nor a gate"));
    assert!(decision(6).contains("kept boundary") && decision(6).contains("stands"));
    assert!(decision(7).contains("hygiene, not a gate") && decision(7).contains("a gate, judged by the parity test"));
    assert!(decision(8).contains("refused, no card offered") && decision(8).contains("still required"));
    assert!(decision(9).contains("unknown") && decision(9).contains("open question"));
}
