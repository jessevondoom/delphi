//! Spec 124 AC-A1-2 (§20.3), publication only: the built `spec-authoring` skill carries the trigger, the bounded hold and the
//! definitions of §20.1 items 4 and 5 word for word, and the architect's charter carries the counterweight of §20.4.
//!
//! The golden is the approved spec itself: each expected sentence is cut out of `specs/124-…` at test time, so a change to either
//! side without the other fails here. Whether the rule changes outcomes is not shown (§20.6); AC-A1-4 is a reviewer walkthrough.

use std::path::{Path, PathBuf};

const SPEC: &str = "specs/124-the-fleet-audit-honest-manifests-strategist-and-architect-skills-and-a-learning-capture.md";
const SKILL: &str = "skills/spec-authoring/SKILL.md";
const AGENT: &str = "agents/architect/AGENT.md";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The text from the first line starting with `start` up to (not including) the next line starting with `end`.
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let i = text.find(start).unwrap_or_else(|| panic!("no `{start}`"));
    let rest = &text[i..];
    let j = rest[start.len()..].find(end).map(|j| j + start.len()).unwrap_or(rest.len());
    &rest[..j]
}

/// The text of a quoted string in the spec, after `lead`: from the opening `"` to the `";` that closes it.
fn quoted_after<'a>(text: &'a str, lead: &str) -> &'a str {
    let i = text.find(lead).unwrap_or_else(|| panic!("no `{lead}`")) + lead.len();
    let rest = &text[i..];
    let open = rest.find('"').unwrap() + 1;
    let close = rest[open..].find("\";").unwrap() + open;
    &rest[open..close]
}

/// The skill's section that starts at the heading `## <name>`, up to the next `## ` heading.
fn skill_section<'a>(skill: &'a str, name: &str) -> &'a str {
    between(skill, &format!("## {name}\n"), "\n## ")
}

#[test]
fn the_skill_carries_the_trigger_the_bounded_hold_and_the_definitions_word_for_word() {
    let spec = read(SPEC);
    let skill = read(SKILL);
    let s20 = between(&spec, "## 20. Amendment 124-A1", "\n## 21.");

    // The renamed section, and its item 1 exactly as §20.4 quotes it (trigger, hold and definitions in one item).
    assert!(!skill.contains("## When review rounds keep finding new P0s"), "the old heading is renamed");
    let rounds = skill_section(&skill, "When review rounds keep finding new issues");
    let item1 = quoted_after(s20, "and its first item reads: ");
    assert!(item1.starts_with("1. **Count the rounds on one draft.**"), "{item1}");
    assert!(rounds.contains(&format!("{item1}\n")), "item 1 of the skill section is not §20.4's text:\n{rounds}");

    // §20.1 item 5, each definition word for word, in that section.
    let defs = between(s20, "5. **Definitions.**", "\n### 20.2");
    let mut n = 0;
    for line in defs.lines().filter_map(|l| l.trim_start().strip_prefix("- ")) {
        assert!(rounds.contains(line), "definition not carried word for word: {line}");
        n += 1;
    }
    assert_eq!(n, 3, "a round, a new finding, the same design area");

    // §20.1 item 4, the bounded hold: its sentences word for word in step 5a (the P0 stop sentence names the skill's own section
    // instead of `spec-authoring`, and the operator sentence its own item 3, so those two are checked by their claim).
    let step = between(&skill, "5a. **Premise check first.**", "\n6. ");
    let hold = between(s20, "4. **The hold is bounded.**", "\n5. **Definitions.**");
    for sentence in [
        "**The hold is bounded.**",
        "On the trigger of item 1, the architect writes no further revision that changes the affected design area until the premise check is done and recorded.",
        "Editorial fixes, and fixes outside that area, proceed.",
        "This rule adds a hold and removes none.",
    ] {
        assert!(hold.contains(sentence), "the spec no longer says: {sentence}");
        assert!(step.contains(sentence), "step 5a does not carry: {sentence}");
    }
    assert!(step.contains("goes to the operator first") && step.contains("P0 stop below is unchanged") && step.contains("round and seat caps"));
    // The trigger (§20.1 item 1) and where it is recorded (item 3).
    assert!(step.contains("before drafting a spec, a revision that changes the design, or a major design"));
    assert!(step.contains("three review rounds in a row each find new P0 or P1 issues in the same design area"));
    assert!(step.contains("**Premise check** subsection under \"Options considered\", even when the direction does not change"));
    assert!(step.contains("never a bare label"));

    // "Done when" asks for a reason per assumption and the alternate path's change and drop.
    let done = skill_section(&skill, "Done when");
    assert!(done.contains("a \"Premise check\" that gives, for each core assumption, its verdict with a reason or evidence (never a bare label), and a genuinely different path with what it changes and what it drops"), "{done}");
}

/// §20.4's failure mode and counterweight, cut from the spec: the text the skill carries word for word (§20.7 item 2).
fn counterweight(spec: &str) -> &str {
    let s204 = between(spec, "### 20.4 Slice", "\n### 20.5");
    let i = s204.find("**Defending a premise nobody tested** (").expect("§20.4 text");
    s204[i..].lines().next().unwrap()
}

/// §20.7 item 1's line for AGENT.md §3, cut from the spec's fenced block.
fn agent_line(spec: &str) -> &str {
    let s207 = between(spec, "### 20.7 Erratum 124-A1-E1", "\n## 21.");
    let i = s207.find("- **Defending a premise nobody tested:** run").expect("§20.7 item 1 line");
    s207[i..].lines().next().unwrap()
}

// AC-A1-1 as erratum 124-A1-E1 (§20.7 item 5) words it: AGENT.md §3 holds item 1's line word for word and none of §20.4's longer
// text; `spec-authoring` holds §20.4's counterweight word for word; the generated `delphi:architect` worker file can load the skill
// (delivery (b)). The compact pack and the size bound are checked in `pack_size_tests` (delivery (a), (c)), the daemon seat in
// `delphi-engine`'s `skill_index` tests (delivery (d)).
#[test]
fn the_architect_carries_one_line_and_the_skill_carries_the_counterweight() {
    let spec = read(SPEC);
    let agent = read(AGENT);
    let skill = read(SKILL);
    let line = agent_line(&spec);
    let counter = counterweight(&spec);
    assert!(counter.contains("**Counterweight (premise check):**") && counter.ends_with("(`spec-authoring`)."), "{counter}");
    let section = between(&agent, "## 3. Blind Spots & Counterweights", "\n## 4.");
    assert!(section.trim_end().ends_with(line), "the last bullet of §3 is not §20.7's line:\n{section}");
    assert!(section.contains("an architect will over-build, or solve a requirement that shouldn't exist."));
    assert!(!section.contains("ten-layer abstraction"));
    for longer in ["**Counterweight (premise check):**", "adding guards to the design it already has", "genuinely different path"] {
        assert!(!agent.contains(longer), "AGENT.md still carries §20.4's longer text: {longer}");
    }
    assert!(skill.contains(counter), "the skill does not carry §20.4's counterweight word for word");
    // Delivery (b): the worker file denies tools by list; `get_skill` must not be on it.
    let worker = read("ecosystem/claude-code/delphi/agents/architect.md");
    let deny = worker.lines().find_map(|l| l.strip_prefix("disallowedTools:")).unwrap_or_default();
    assert!(!deny.split(',').any(|t| t.trim().ends_with("__get_skill")), "the architect worker cannot call get_skill: {deny}");
    assert!(!worker.lines().any(|l| l.starts_with("tools:")) || worker.contains("get_skill"), "an allow-list without get_skill");
}
