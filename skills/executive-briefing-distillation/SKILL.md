---
name: executive-briefing-distillation
description: "Prepare a very short briefing for a busy leader, such as before a meeting: the bottom line first, three findings, and the decision to make with its options. Use for daily briefs and incidents."
authorized_agents:
  - assistant
input_schema:
  type: object
  required: ["raw_context"]
  properties:
    raw_context:
      type: string
      description: "Unstructured operational notes, incident logs, or thread summaries"
output_schema:
  type: object
  required: ["bluf_brief"]
  properties:
    bluf_brief:
      type: string
      description: "Structured briefing adhering to BLUF and the Minto Pyramid Principle"
required_permissions:
  - read:all
  - write:project
---
# Executive Briefing Distillation

Synthesize complex context into high-signal executive briefings adhering to the BLUF (Bottom Line Up Front) doctrine and Minto Pyramid Principle.

## When to use
- Preparing daily operational standup briefs or weekly summaries.
- Packaging critical incidents or trade-offs for a quick decision by the operator.
- Synthesizing sprawling cross-channel updates into minimal-friction actionable digests.
- In everyday words: boss, CEO, board, one page only, two minutes, short version, boil it down.

## Steps
1. **Extract the Core Insight:** Identify the single most important development or required decision.
2. **Bottom Line Up Front:** State the primary finding or recommendation in the first sentence.
3. **Minto Hierarchy:** Organize supporting arguments into MECE (Mutually Exclusive, Collectively Exhaustive) bullet points.
4. **Action Formulation:** Provide explicit binary choices (Option A vs. Option B) with trade-offs.

## Output format
- **BLUF:** 1-sentence bottom line.
- **Key Findings:** 3 structured bullet points, each with its source pointer in the material.
- **Action Required:** Option A vs. Option B, each with its trade-off, as a single-word operator choice.

## Done when
The first sentence is the bottom line, every finding points at where in the material it came from, and the choice offered is one the operator can answer with a single word.

## Pitfalls
- Burying bad news below the fold, or softening it.
- A "decision" with one real option.
- Adding a fact that is not in the material without saying where it came from.
- Reporting agreement that nobody stated.
