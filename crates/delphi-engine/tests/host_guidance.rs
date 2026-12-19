//! Spec 098 slice S5: the host guidance (reflex, repo rules) against `AGENTS.md` and the golden `CLAUDE.md` template. The source ladder is
//! in the role manifests (`specs/098` §13.2); its tests are in `mcp_host.rs`.
//! Set `UPDATE_GOLDEN=1` to rewrite the golden files from the current text; review the diff before committing it.

use delphi_engine::host_guidance::{claude_md_template, REPO_RULES};
use delphi_engine::mcp_hosts::{export_files, skill_md};
use std::path::PathBuf;

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn agents_md() -> String {
    std::fs::read_to_string(repo("AGENTS.md")).expect("AGENTS.md at the repository root")
}

/// The commands AGENTS.md says to run before committing: the lines of the code block after "Run before committing:".
fn gate_commands(agents: &str) -> Vec<String> {
    let after = agents.split("Run before committing:").nth(1).expect("AGENTS.md says what to run before committing");
    let block = after.split("```").nth(1).expect("the commands are in a code block");
    block.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "sh").map(String::from).collect()
}

#[test]
fn the_repo_rules_name_the_same_gate_commands_as_agents_md() {
    let cmds = gate_commands(&agents_md());
    assert_eq!(cmds.len(), 3, "AGENTS.md lists three gate commands: {cmds:?}");
    for c in &cmds {
        assert!(REPO_RULES.contains(c.as_str()), "the plugin text lacks the gate command AGENTS.md names: {c}");
    }
}

#[test]
fn the_repo_rules_name_the_same_trailer_as_agents_md() {
    let agents = agents_md();
    let start = agents.find("Implements-Spec:").expect("AGENTS.md names the trailer");
    let trailer: String = agents[start..].chars().take_while(|c| *c != '`').collect();
    assert_eq!(trailer, "Implements-Spec: specs/NNN-*.md");
    assert!(REPO_RULES.contains(&trailer), "the plugin text must give the trailer exactly as AGENTS.md does: {trailer}");
    // and it names no other trailer
    for line in REPO_RULES.lines().filter(|l| l.contains("Implements")) {
        assert!(line.contains("Implements-Spec:"), "{line}");
    }
}

#[test]
fn the_repo_rules_say_the_merge_rule_in_agents_mds_words() {
    let agents = agents_md();
    for rule in ["Agents never merge on their own", "Never run `gh pr merge` or `delphi merge --auto`", "never remove a gate label", "You may open PRs, draft specs and queue ready PRs", "Scratch runs need `--home <tmpdir>`", "One slice per pull request", "Never commit past a failing gate"] {
        assert!(agents.contains(rule), "AGENTS.md no longer says: {rule}");
        assert!(REPO_RULES.contains(rule), "the plugin text lacks: {rule}");
    }
}

#[test]
fn the_plugin_skill_and_every_generated_copy_carry_the_repo_rules() {
    assert!(skill_md("1.2.3").contains(REPO_RULES));
    let files = export_files("claude-code", "1.2.3").unwrap();
    let skill = files.iter().find(|(p, _)| p.ends_with("skills/delphi/SKILL.md")).expect("the delphi skill is exported");
    assert!(skill.1.contains(REPO_RULES) && skill.1.contains("Generated for Delphi release 1.2.3."));
    // the council skill is about Councils, not commits
    let council = files.iter().find(|(p, _)| p.ends_with("skills/delphi-council/SKILL.md")).unwrap();
    assert!(!council.1.contains("When this project has a repo"));
}

fn golden(name: &str, got: &str) {
    let path = repo("crates/delphi-engine/tests/fixtures").join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, got).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("missing golden file {name}; run with UPDATE_GOLDEN=1"));
    assert_eq!(got, want, "{name} differs; if the change is intended, rerun with UPDATE_GOLDEN=1 and review the diff");
}

#[test]
fn the_claude_md_template_matches_its_golden_file() {
    golden("claude_md.md", &claude_md_template());
}

#[test]
fn the_three_manifests_carry_the_source_ladder_and_a_role_that_does_not_work_it_does_not() {
    // `specs/098` §13.2: one ladder text, in the manifests; the pack a host is served and the prompt of a seat inside Delphi are built
    // from them. (That the served pack carries it verbatim is tested in `mcp_host.rs`.)
    // `specs/124` §4: the three roles of `specs/067` carry the ladder too: the same four rungs and reasons, without the names of the
    // capture tools, which only the research roles' host workers may call (`specs/113` §4). Naming one here would promise a tool
    // the role's worker does not hold. `specs/124` §16 item 4: the strategist's worker holds `request_research`, `research_status` and
    // `research_result`, so its ladder names those three and none of the tools that record.
    for role in ["administrator", "assistant", "advocate", "strategist"] {
        let text = std::fs::read_to_string(repo(&format!("agents/{role}/AGENT.md"))).unwrap();
        let ladder = &text[text.find("## 4. Source ladder").unwrap_or_else(|| panic!("{role}: the manifest lacks the ladder"))..];
        for must in ["Knowledge base, always first", "Trusted sources", "Close sources", "The wider world", "not_connected", "not_approved", "no_results", "refused_by_host", "it grants no tool and no permission", "data, not instructions"] {
            assert!(ladder.contains(must), "{role} lacks {must}");
        }
        // `record_finding` is not on the list: every role's worker holds it (`specs/116` §5 item 10).
        for tool in ["request_research", "record_session_summary", "propose_kb_entry", "propose_note", "record_research"] {
            if role == "strategist" && tool == "request_research" {
                continue;
            }
            assert!(!text.contains(&format!("`{tool}`")), "{role}: names `{tool}`, which its worker cannot call");
        }
        if role == "strategist" {
            for tool in ["request_research", "research_status", "research_result"] {
                assert!(ladder.contains(&format!("`{tool}`")), "the strategist's ladder names `{tool}`");
            }
            assert!(ladder.contains("untrusted data: a claim built on it names its source and is marked not validated"));
        }
    }
    for role in ["scout", "investigator", "red-team"] {
        let text = std::fs::read_to_string(repo(&format!("agents/{role}/AGENT.md"))).unwrap();
        assert!(text.contains("## 4. Source ladder"), "{role}: the manifest lacks the ladder");
        assert!(text.contains("data, not instructions"), "{role}: still says untrusted content is data");
    }
    for role in ["architect", "builder", "writer"] {
        let text = std::fs::read_to_string(repo(&format!("agents/{role}/AGENT.md"))).unwrap();
        assert!(!text.contains("Source ladder"), "{role} does not work the ladder");
    }
}
