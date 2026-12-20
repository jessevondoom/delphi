---
id: spec-124-the-fleet-audit-honest-manifests-strategist-and-architect-skills-and-a-learning-capture
title: "124: The fleet audit: honest manifests, strategist and architect skills, and a learning capture"
author: architect
timestamp: 2026-11-17T00:00:00Z
status: approved   # by the operator, 2026-11-17, in a session, after seeing the build plan and this draft being written: "i saw your drafting of the steps for 124 so i'll approve it when ready. if it's based on this conversation consider it approved and run hard at it". Earlier the same day they answered the three questions: "1. repo-wide. include the first set of recommendations too. 2. go with your pick. 3. no. now go". The text was written from that conversation; the operator has not read it line by line. Open questions OD-1 to OD-4 of section 12 take their recommendations unless the operator says otherwise. It takes effect when the operator merges the pull request that carries it.
approved_by: operator (2026-11-17)
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: low   # written from a read-only audit of the 13 manifests and a web search made on 2026-11-17. The audit's findings about code were read by a subagent and are NOT re-checked here: the first step of each slice below is to check its own premise. The outside facts are from secondary web pages and are NOT VALIDATED (the scout returned no claim; see section 1, O-2).
source_mission: 2026-11-17-fleet-audit
tags: [spec, roles, skills, strategist, architect, learning, audit, lint]
---

# Spec 124: The fleet audit: honest manifests, strategist and architect skills, and a learning capture

> **Status: approved by the operator, 2026-11-17** (see the frontmatter), on the conversation this text is written from. The operator asked for a read-only audit of every role, then for the strategist and the architect to be made as capable as possible.
> **Amends, from its approval:** nothing by text. It uses [`specs/031`](031-layered-learning-and-training-mode.md) (capture, `/retro`, training), [`specs/063`](063-agent-fleet-behaviors-and-dynamic-orchestration.md) and [`specs/067`](067-fleet-expansion-administrator-assistant-advocate.md) (the roles), [`specs/026`](026-team-alignment-and-strategist-integration.md) §5 (`check_alignment`) and [`specs/116`](116-memory-that-grows-a-provisional-tier-findings-consolidation-and-a-larger-start-context.md) (findings) as they stand.

---

## 1. Scope and objectives

Three jobs, in this order of risk:

1. **Make every role's text true.** A manifest names tools in `execute` and charters promise work on top of them; where no tool exists the model is told it holds something it does not.
2. **Raise the strategist and the architect** with skills built on how experts in the two fields work, including a deterministic check that a strategy leads to actions, and a default step that produces unconventional options beside the conventional one.
3. **Make both roles feed the learning loop**, which today they do not.

Observations. "Checked" means read in a file on 2026-11-17 by the audit; "premise" means the first task of its slice is to check it again before changing anything.

| # | Observation | Status |
| :-- | :-- | :-- |
| O-1 | `execute` is a free string array in `schemas/agent-manifest.schema.json`. About 14 names appear to have no implementation: `scope-analyzer`, `critical-path-calc`, `prose-linter`, `example-verifier`, `doc-link-checker`, `fuzz-harness-scoped`, `trust-boundary-scanner`, `mermaid-validator`, `schema-validator`, `base-review-loader`, `webhook-dispatcher`, `external-api-client`, `gh-cli-scoped`, `mcp-bridge-inspector`. The strategist lists the first two and the architect the last two of the validators. Most real names appear only in the host capability map (`crates/delphi-engine/src/mcp_packs.rs`). | premise |
| O-2 | The scout returned no claim on 16 of 16 research requests across two sessions (daemon runner, then host-fed). In the host-fed runs the search log shows 18 of 20 results kept as leads and the 2 trusted-list pages "fetch_failed". Cause not established. | checked (log); cause open |
| O-3 | The messenger has no tool for `gh`, webhooks or MCP inspection, no shell scope, and `host_servable: false`. `specs/007` calls it the Gateway. The assistant promises calendar and triage with only `org-context`. The administrator holds three jobs, two without tools, and "resolve procedural deadlocks" contradicts the rule that deadlock is decided deterministically. | premise |
| O-4 | The three roles of spec 067 (administrator, assistant, advocate) are in none of the role tests in `crates/delphi-engine/src/workspace.rs` (tier, search default, workspace seed). | premise |
| O-5 | The validator's text says "validated / not validated / disproved" and "advisory only"; spec 100 adds "substantiated" and "vetted" and a `ratify` mode, which exist in code and in no `AGENT.md` or `SKILL.md`. | premise |
| O-6 | The red-team's §4 says "run the code" without a shell scope. The writer says every snippet is "tested or checked" without one, and nothing says `docs/reference/` is generated. The builder's never-merge rule is in a skill, not its manifest. | premise |
| O-7 | The architect still does "discovery until Scout and Investigator are enabled" (both ship) and nothing tells it to run `delphi specs compile` after a spec edit. The strategist has no search path and no source ladder, so a SWOT comes from model memory. | premise |
| O-8 | Five skills disagree with the manifests on `authorized_agents` (`fact-validation`, `critical-path-sequencing`, `work-breakdown-structures`, `tui-design`, `reading-labels`); 22 of 68 skills have no "Done when" section. | premise |
| O-9 | `memory/agents/strategist/lessons.md` has 0 active rules and `memory/agents/architect/lessons.md` has 1. Only the orchestrator proposes lessons (at `/retro`). The scout and investigator end with `record_finding`; the strategist and architect have no capture step. | checked |
| O-10 | `oblique-strategies` runs only on a deadlock; nothing makes divergent options a default step of `spec-authoring`. `competitive-swot-analysis` is on both the strategist's and the investigator's lists, and fits neither well. | checked |
| O-11 | Outside (NOT VALIDATED): strategy practice shares one move, diagnose, choose, then check the actions cohere (Rumelt's kernel; the Playing to Win cascade). Architecture practice has ADRs, quality-attribute scenarios, ATAM's utility tree, C4, fitness functions and bounded contexts. TRIZ resolves a contradiction with inventive principles. Two benchmarks (SPIN-Bench, STAR) report LLMs degrading as horizons and adversarial pressure grow; none tested business strategy. The full record is in the knowledge base under the topics `how-do-expert-business-strategists-think-core-532f3bc1`, `tried-and-true-software-and-systems-architecture-4582aecf` and `unconventional-and-creative-design-methods-for-6feb7dde`. | secondary sources |

Goals:

- **G-1** No `execute` name in a manifest names nothing; a lint keeps it so.
- **G-2** A role's charter promises only what its tools, scope and skills can do, or says plainly that it drafts and a person acts.
- **G-3** The strategist reasons from a diagnosis through a guiding policy to actions, and a script can say when an action leads to no policy.
- **G-4** The architect proposes, by default, one conventional design and at least one unconventional design, with the method named, and keeps the simpler-alternative rule.
- **G-5** Both roles stage a note when the operator corrects them, and date what they predict so `/retro` can check it.
- **G-6** Each new or changed skill has a trigger test, and the two flagship checks have deterministic training cases.

Non-goals: a new tool that acts outside the sandbox; a shell for any role (section 11); outbound messaging tools (section 11); changing a role's tier, turn budget or write scope except where a slice says so; theme changes; any change to what a gate decides.

## 2. Terms

- **Real name:** an `execute` name that a tool, a daemon capability or a host pack grants, found in code. A **host-only name** is granted by a host's capability map and not by the daemon; it stays but is marked so.
- **Kernel:** a strategy's diagnosis (what is in the way and why), guiding policy (the approach chosen) and coherent actions (steps that carry the policy out).
- **Trace:** the links action → policy → diagnosis. An **orphan action** has no policy; an **unfounded policy** has no diagnosis; a diagnosis with no **falsifier** (what would show it wrong) is flagged.
- **Unconventional option:** a design that differs from the conventional one by a named method (inversion, constraint removal, a TRIZ principle, morphological recombination, an analogy) and that the spec says how to test.
- **Capture:** staging a note for `/retro` (spec 031). It never loads into a prompt until the operator ratifies it.

## 3. Honest manifests (slice S1)

1. **Inventory.** For each name in every manifest's `execute`, find what grants it and write the table (name, role(s), granted by: daemon / host-only / nothing) to `docs/reference/execute-names.md`, generated by a command, not hand-written.
2. **Fix.** A name granted by nothing is removed, or replaced by the real tool that does the job, and the charter text that leaned on it is edited in the same slice (the role's own slice, section 4, carries the larger rewrites).
3. **Lint.** `delphi lint` fails a manifest whose `execute` has a name not in a known list kept in one place beside the capability map. Adding a name needs the tool in the same change.
4. **Do not widen.** Removing a name never grants anything. Where a host pack listed `shell` or `fetch` as an expected capability only because of a fictional name (the audit suspects `fuzz-harness-scoped`, `gh-cli-scoped`, `webhook-dispatcher`), that expectation goes too.

Acceptance: AC-1.

## 4. The roles, one by one (slices S2 and S3)

Slice S2 covers the roles never audited; S3 the rest. Each item is an edit to the role's `AGENT.md`, and its skills where named, plus catalog regeneration. Each item's first task is to check its premise.

| Role | Change |
| :-- | :-- |
| messenger | Shrink the charter to what exists: drafting external messages to `missions/**/comms/**`, for a person to send, behind the existing Red-tier card. Mark `gh`, webhook and MCP-inspection duties as not available. Real outbound tools are a separate spec (section 11). |
| assistant | Cut to duties it can do. `transcript-action-extraction` requires, for each action item, the verbatim line and the speaker. Add "Done when" and "Pitfalls" to its two skills. |
| administrator | Narrow to workspace administration (`inspect_system`, `propose_admin_action`). Sequencing moves to the strategist, which already owns `roadmap-sequencing`. Remove "resolve procedural deadlocks"; the parliamentarian either has a seat in `council.rs` or the duty is dropped (an open question, section 12). |
| advocate | Label every finding "simulated, not observed". Add an accessibility skill (reduce motion is a repo rule). Merge `persona-simulation` and `cognitive-walkthrough`. Each finding points at a screen or a snapshot. |
| administrator, assistant, advocate | Add them to the role tests of `workspace.rs` (tier, search default, seed). They also get the source-ladder section the others carry. |
| validator | Align the charter and `fact-validation` with spec 100's words and modes. Add a rewrite-to-stand-alone step and a search cap per fact, if spec 100 allows. |
| red-team | Findings carry a confidence field (low / medium / high) beside severity. "Run the code" becomes "ask the builder to run it" (the shell question is section 11). |
| writer | A generated-files rule: `docs/reference/` is regenerated, never edited. Example checking is handed to a role with a shell. A report is outlined before it is drafted. |
| builder | The never-merge rule enters the manifest. Whether an edit is syntax-checked automatically is checked, and if not, section 11 applies. |
| investigator | Drop `competitive-swot-analysis`. Reconcile `cognitive_profile: fast-triage` with its tier and turns. |
| orchestrator | Trim, and define "Rule of 25" in the manifest (a light pass: no responsibility is removed without the operator's say). |
| scout | Check the host `fetch` capability (the audit saw `web-search` without `daemon-fetch`). |
| architect | Remove the stale discovery duty. Add: run `delphi specs compile` after editing a spec. |
| strategist | Add the source ladder and a path to the scout, so a claim about the outside carries a source. |

Acceptance: AC-2.

## 5. A capture step for both roles (slice S4)

1. **Strategist.** Every forecast it writes carries a date, a tripwire (an observable that would show it wrong) and a label (`forecast`). When the operator corrects it or a Council overrules it, it stages a note with `propose_note` (spec 031 capture) saying what was wrong. At `/retro` the deck lists forecasts past their date so the operator can mark held, failed or open.
2. **Architect.** Every decision it records (an ADR, section 8) carries a reversal trigger and, where one exists, the check that guards it. Corrections and overrides stage a note the same way.
3. **Nothing loads unratified.** A note is staged only; ratification stays the operator's (spec 031 §2). Nothing here lets either role write to `lessons.md`, `context/heuristics.md` or any ratified file.
4. **Premise.** The first task is to read `propose_note`'s actual semantics, its taint rules and its limits (spec 031 L1/L2) and fit the wording to them.

The operator's answer, 2026-11-17: no auto-ratification of captured notes.

Acceptance: AC-3.

## 6. Strategy that leads to action (slice S5)

1. **Skills.** `strategy-kernel` (diagnosis, guiding policy, coherent actions on one page; a bad-strategy checklist: goal lists, buzzwords, restating the obvious; a falsifier for the diagnosis) and `strategy-cascade` (the choices from aspiration to management systems, then tactics, then actions, each action with an owner, a measure and a "stop doing"). Both authorize the strategist.
2. **Check.** A read-only tool `strategy_trace`, beside `check_alignment`, reads a strategy document in a fixed layout and reports orphan actions, unfounded policies, a diagnosis with no falsifier, and policies with no action. It decides nothing and blocks nothing; its findings are advice, like `check_alignment`'s (spec 026 §5). It makes no model call.
3. **Use.** `roadmap-sequencing` consumes a trace: a milestone with no action in it is flagged.
4. **Sources.** The skill text cites primary works (Rumelt, Lafley and Martin, Kim and Mauborgne, Helmer, Wardley) only after the operator has ratified those sources; until then it says they were taken from secondary summaries.

**Amendment, 2026-11-21 (review fixes V1, written by the builder, not read by the operator):** the fixed layout of item 2 is read more widely, and the two skills say so: a section heading may carry a number or more words and may be level 3 under a heading outside the layout; an item line may follow a list marker, a number or a task box, write its references after the colon, separate its text with a dash, write an id with leading zeros or a range of ids (`P1–P3`); a field counts only for the item it is written under. A line that starts with an id of its section and cannot be read is reported as `TRACE-DOC-02` (advice, like every trace finding), and a `text` wrapped whole in one code fence is read inside it. A labelled forecast (§5 item 1) may be a numbered item or a heading with a date or a colon, may wrap onto the next line, and keeps its `Tripwire:` across one blank line.

Acceptance: AC-4.

## 7. Divergent options by default (slice S6)

1. **Skill.** `divergent-options`: after the requirement is stated and before a design is chosen, produce at least three options: one conventional, one that removes a named constraint, and one by a named method from the set above (inversion, a TRIZ principle with the contradiction stated, morphological recombination, an analogy from another field). For each, one sentence of how it would be tested.
2. **`spec-authoring`.** Gains an "Options considered" section with the same three, kept beside "Simpler Alternative Considered" (the simpler-alternative rule is unchanged and still survives review by the builder, the strategist and the red-team).
3. **Lint.** A new spec (frontmatter `status: draft` or later, number above this spec's) without an "Options considered" section is a lint warning for one release, then an error. Older specs are exempt.
4. **`oblique-strategies`** stays for deadlocks and links to `divergent-options`.
5. **Guard.** An unconventional option that adds a layer of abstraction without a stated test is flagged by the checklist (the Labyrinth failure in the architect's own charter).

Acceptance: AC-5.

## 8. Architect rigor (slice S7)

`quality-scenarios`: a six-part scenario (source, stimulus, artifact, environment, response, measure) and a utility tree that ranks them, plus a short list of sensitivity points (one attribute) and tradeoff points (several) in a design. `adr-authoring`: the decision, its context, the options, the choice, the accepted drawbacks, a reversibility tag and a reversal trigger. Both authorize the architect and carry "Done when" and "Pitfalls".

Acceptance: AC-6.

## 9. Strategist breadth (slice S8)

`positioning-and-product-strategy` (positioning from competitive alternatives, unique attributes, value and the best-fit customer, before messaging; brand architecture; a vision to strategy to roadmap review that flags a roadmap that is a list of features); `advantage-analysis` (sources of durable advantage with evidence required for each; evolution of the components; eliminate, reduce, raise, create), which **replaces `competitive-swot-analysis`** (operator, 2026-11-17: "go with your pick"); `scenario-and-premortem` (at least three scenarios, each with a dated tripwire; a premortem on the chosen strategy). The retired skill leaves every manifest, the catalog and its tests.

Acceptance: AC-7.

## 10. Architect safeguards (slice S9)

`fitness-functions` (each invariant a spec states names the automated check that would fail when it erodes, and which role owns it); `spec-premortem` (before ratification, list how the design most likely fails); `boundary-design` (name bounded contexts, with a guard against applying it to a small, data-shaped domain).

Acceptance: AC-8.

## 11. Not built here, and why

| Item | Why not |
| :-- | :-- |
| A shell for the red-team (to run what it reviews) | A new capability; the operator's decision, not an agent's. |
| An automatic syntax or lint check on the builder's edits | Needs its own look at the write path and probably its own spec; S3 only checks whether one exists. |
| Outbound tools for the messenger (`gh`, webhooks, MCP inspection) | A new authority surface; its own spec, with Red-tier cards. |
| Model-graded judgement of strategy quality | No evidence it measures anything; the checks here are deterministic. |
| Any claim that the new skills raise quality | Unmeasured until S12 has been run and read by a person. |

## 12. Open questions for the operator

Answered 2026-11-17 in their own words: **(a)** the inventory is repo-wide and includes the first set of recommendations; **(b)** `competitive-swot-analysis` is replaced by `advantage-analysis`; **(c)** captured notes are never auto-ratified. Still open:

| # | Question | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Does the administrator keep the parliamentarian duty (wire a seat into `council.rs`) or drop it? | Drop it; the orchestrator moderates and deadlock is deterministic. |
| OD-2 | The messenger: shrink to a drafting role now, or hold the charter until outbound tools are specified? | Shrink now. |
| OD-3 | Which primary works may the strategy and architecture skills cite once checked (Rumelt, Lafley and Martin, Helmer, Wardley, the SEI ATAM report)? | The operator ratifies a short list after the scout's pages are read. |
| OD-4 | Should the "Options considered" lint start as a warning for one release? | Yes. |

## 13. Authority and trust

- No slice adds a path that acts outside the sandbox, approves its own action or raises trust. `strategy_trace` and every skill are read-only advice; nothing they say authorizes anything.
- Removing an `execute` name never grants a capability. S1's lint can only refuse.
- A captured note is staged, tainted by its sources, and loads only after the operator ratifies it. The strategist and architect gain no write path to a ratified file.
- Edits to `agents/**`, `skills/**`, `schemas/`, `specs/` and the lint are governed or executable: each slice carries `Implements-Spec: specs/124-*.md` and a tracker update. No `.github/`, charter or rubric path is touched.
- Outside facts in skills are labelled as taken from secondary sources until OD-3 is answered.

## 14. Slices and pull requests

| Slice | What | Depends on |
| :-- | :-- | :-- |
| S1 | execute inventory, generated table, lint, removal of fictional names (section 3) | approval |
| S2 | the roles never audited, and the role tests (section 4, first four rows) | S1 |
| S3 | the other roles' manifests and skills (section 4, remaining rows) | S1 |
| S4 | capture step for both roles (section 5) | S2 |
| S5 | `strategy-kernel`, `strategy-cascade`, `strategy_trace` (section 6) | S1 |
| S6 | `divergent-options`, `spec-authoring`, the options lint (section 7) | S1 |
| S7 | `quality-scenarios`, `adr-authoring` (section 8) | S1 |
| S8 | the strategist's breadth skills, SWOT retired (section 9) | S1 |
| S9 | `fitness-functions`, `spec-premortem`, `boundary-design` (section 10) | S1 |
| S10 | skill lint: `authorized_agents` match manifests; "Done when" required for new skills (O-8) | S1 |
| S11 | the research result says why it is empty; read leads or widen the trusted list (O-2) | approval |
| S12 | trigger tests for every new skill; `delphi train` cases: orphan action caught, three distinct options produced, correction staged; a baseline-versus-candidate report a person reads | S4, S5, S6 |

Pull requests, same-spec trial permitting: A = S1 + S2 + S3; B = S4; C = S5; D = S6 + S7 + S9; E = S8 + S10; F = S11; G = S12. Each slice is its own commit with its own trailer and tracker line.

## 15. Acceptance

- **AC-1** The generated table lists every `execute` name; the lint fails a manifest with an unknown name and passes on main.
- **AC-2** For each role in section 4, a test or a catalog check holds the changed text; the three fleet roles are in the `workspace.rs` tests; `cargo test -p delphi --test docs` passes after regeneration.
- **AC-3** A scripted correction stages a note for each role, no note loads unratified, and a forecast without a date or tripwire is flagged by the skill's check.
- **AC-4** `strategy_trace` fails a planted orphan action, an unfounded policy and a diagnosis with no falsifier, and passes a clean trace, with no model call.
- **AC-5** A new spec without "Options considered" produces the lint warning; `spec-authoring`'s example carries three options.
- **AC-6, AC-7, AC-8** Each new skill has the frontmatter validated by `schemas/`, a trigger test that retrieves it from the task it was written for, and "Done when" and "Pitfalls".
- **AC-9** The retired `competitive-swot-analysis` is in no manifest, catalog or test.
- **AC-10** The S12 report exists and says what was and was not shown; nothing in the repo claims the skills improve quality before it does.
- **AC-11** All gates pass for every slice: `cargo test --workspace --locked`, clippy with `-D warnings`, and `delphi lint --repo .`.

## 16. Amendment (operator, 2026-11-17 and 2026-11-18): the answers to the open decisions

The operator was shown eleven open decisions after S1-S3 merged and answered four of them, in their own words: "2: your list is good. go. 3: follow your recommendation. 4: yes stabilize. 5: give the strategist access to research tools directly. follow your suggested build plan". The amendment takes effect when the operator merges the pull request that carries it. The text below was written after the words and has not been read by the operator.

1. **Primary sources (the answer to 2; OD-3).** The operator ratifies this list as the works the strategy and architecture skills may cite: Rumelt, *Good Strategy/Bad Strategy*; Lafley and Martin, *Playing to Win*; Helmer, *7 Powers*; Wardley, *Wardley Maps*; Ford, Parsons and Kua, *Building Evolutionary Architectures*; and the SEI report *ATAM: Method for Architecture Evaluation* (CMU/SEI-2000-TR-004). The list was suggested by the model from general knowledge and is NOT VALIDATED: the first task of slice S14 is to confirm, for each work, its author, title, year and a public address with the scout (`request_research`), and to drop a work it cannot confirm. A skill cites a work only for a claim the work makes and the builder has read in the work or in a source the scout returned; until then its "Sources" section stays as written. Citations are text in skills; nothing about trust changes.
2. **A path for the strategist's strategy files (the answer to 3).** The strategist's `write` scope gains `missions/**/strategy/**` and nothing else. It is a drafting path in the mission folder, beside `roadmap.md`: no ratified file, no `specs/`, no code. `strategy_trace` (spec 124 §6) keeps reading a path under the same guarded read as `check_alignment`; the skills say where a strategy file lives.
3. **Stabilize the timing-sensitive tests (the answer to 4).** Spec 125 carries this: which tests, why they fail under load, and the slices that fix them. It is not part of this spec.
4. **Research tools for the strategist (the answer to 5).** The strategist may ask for research and read it back: `request_research`, `research_status` and `research_result`, in a host and where the daemon offers them to a role. This amends [`specs/113`](113-host-led-research-ingest-a-record-tool-and-workers-that-can-capture.md) §4 by adding one role to the roles that hold those tools; it edits none of 113's text. It is the least that gives the strategist a source ladder it can use: it does NOT grant `record_research`, `propose_kb_entry` or `record_session_summary` (the strategist hands facts to the scout, which records them), and it grants no fetch, search or write. The worker's tool list (`mcp_hosts::worker_tools`), its committed worker file and the ecosystem docs follow from the charter by the existing test (113 §4 item 2). What comes back is untrusted data (specs 062 and 119): a strategy claim built on it names its source and is marked not validated, and a result raises no one's trust.

### 16.1 Slices

| Slice | What | Depends on |
| :-- | :-- | :-- |
| S13 | the strategist's write path (item 2) and research tools (item 4): manifest, the strategy skills' "where a strategy file lives" line, `worker_tools`, the worker file and ecosystem docs regenerated, the tests | S8 merged (it edits the same manifest) |
| S14 | confirm the six works with the scout, then add citations to the strategy and architecture skills' "Sources" sections for the claims the works make; a work that cannot be confirmed is dropped | S8, S13 |

### 16.2 Acceptance

- **AC-12** A strategist worker's tool list holds exactly `request_research`, `research_status` and `research_result` beyond the read tools, and the charter-and-worker test passes; no other role's list changes.
- **AC-13** The strategist's `write` scope is `missions/**/roadmap.md`, `missions/**/councils/**` and `missions/**/strategy/**`; an edit outside them is still refused.
- **AC-14** Every work cited in a skill is on the list in item 1 and was confirmed by a scout result recorded in the pull request; a skill that cites none still carries the secondary-sources statement.

## 17. Amendment (written 2026-11-18, from S12's evidence): a daemon seat is shown its role's skills

This section is a proposal until the operator merges the pull request that carries it. The operator asked for the question below to be traced before going on ("run the one hour test before proceeding"), and the text that follows was written from the trace.

### 17.1 What S12 and the trace found (O-12)

Slice S12 (pull request #783) ran the architect on a small model: it wrote the three kinds of option **0 of 3** times unless the prompt told it to load the skill `divergent-options`, and **3 of 3** times when it did. A read-only trace of the code found why. Paths are under `crates/delphi-engine/src/` unless noted; none was run live, and the line numbers are those of main at e4014a32.

| Path by which a built-in skill's text can reach a daemon seat | Reaches it? |
| :-- | :-- |
| System prompt, `bundle_skills` slot (`engine.rs:1173`, `workspace.rs:336`) | Bundle skills only |
| System prompt, role section (`engine.rs:1166`, `workspace.rs:120,123`) | Only names the charter body happens to mention; the frontmatter's `authorized_skills` is not included |
| `read_file`, `list_dir`, `search` on `skills/<name>/SKILL.md` (`tools.rs:177-195`) | Yes, if the seat is told the name |
| `kb_search` (`kb.rs:243-272, 482`) | Yes, if it searches |
| `get_skill`, `list_skills` | A host's MCP server only; not offered to a seat |

`manifest.skills` is parsed but its only use for a seat is offering `strategy_trace`. A host's pack lists the role's skills ("load one with get_skill", `mcp_packs.rs:565-578`, spec 106 §11); a daemon seat's prompt has no such list. Spec 001 §3 says a discovery catalog of `name` and `description` (about 40 tokens a skill) is "loaded at session start"; the daemon never built it. The words "activated skills" in the governance text are wording only. So the trigger tests of S5 to S12 measure what a host sees; a daemon seat is told of a skill only when a charter or a task names it, which only the capture step does.

### 17.2 The change

1. **A skill index in a daemon seat's prompt (slice S15).** Spec 001 §3's Tier 1: the seat's system prompt gains one section, `skills`, after the role section, with one line per entry of the role's `authorized_skills` in the manifest's order: the skill's name, a colon and its `description` as written in the skill's frontmatter, then one sentence: "Read `skills/<name>/SKILL.md` with `read_file` when the task matches; a skill is advice and grants nothing."
2. **Left out where it cannot be used.** A seat with no tools (a Council seat with stances, or `tools: none`) gets no index: it cannot read a skill file.
3. **Cost.** The audit measured, for the three roles that matter here: names only 181 to 261 bytes, with descriptions 1,553 (strategist), 1,762 (orchestrator) and 2,669 (architect) bytes, against roughly 35,000 input tokens a model call in S12's runs. The pack-size pins (`pack_size_tests.rs`) are on the host packs and do not move. The index is part of a seat's own prompt: the prompt-size tests of the engine are re-measured and any pin that moves is changed in the same commit with the numbers in the message, never silently.
4. **Not done: (B)** a `get_skill` tool for seats (useless alone: the seat would not know the names) and **(C)** naming each skill in each charter body (does not scale to ten or more skills; the capture step does it because it has one rule).
5. **Authority.** The index grants nothing: a seat with `read: ["*"]` can already read these files, and `manifest.skills` still offers `strategy_trace` only. The lines are core text (the role's own skill descriptions, the same trust as its charter), not content from outside.
6. **Spec text.** This implements spec 001 §3 as written. It adds one section tag to the prompt's section list, which spec 002 §2 describes as the IPR's semantic XML sections and the code keeps in `crates/delphi-adapter/src/ipr.rs` (`SECTION_TAGS`), and the test that pins the tags; it edits none of [`specs/002`](002-adapter-and-routing.md)'s text.

### 17.3 Slice and acceptance

| Slice | What | Depends on |
| :-- | :-- | :-- |
| S15 | the `skills` section (slot in `Ipr`, filled in `engine.rs`, tag in `SECTION_TAGS` and its tests), skipped for a toolless seat; the engine's prompt-size tests re-measured; S12's `options-considered` candidate arm run again | S12 (#783) merged for the case data |

- **AC-15** A seat of the architect's role has a `skills` section with exactly its `authorized_skills`, in order, each line the skill's own description; a seat of another role has its own; a toolless seat has none; the section cannot be closed or forged by content (the same nonce rule as the other sections); the tag list test passes.
- **AC-16** S12's `options-considered` case is run again on the candidate arm (three runs, the cheapest model, at most 250,000 tokens in total), and the result is reported as it is. The slice does not claim the index changes behaviour unless those runs show it, and says how few they were.

## 18. Corrections from the build (2026-11-18)

Written from the reports of slices S4, S8, S10 and S12 after they merged. This section corrects the spec's text to what was built; it asks the operator for nothing new and takes effect when its pull request merges.

1. **S4 stages a note with the daemon's `note` tool, not `propose_note` (corrects §5 item 1).** `propose_note` is a host tool offered to the scout's and the investigator's workers only, and two existing tests (`host_guidance.rs` and `every_delphi_tool_a_charter_names_is_on_its_workers_list`) refuse a strategist or architect charter that names it. The charters name the in-daemon `note` tool (280 characters, `kind: pitfall`, three kept per task, never above trust level L3). A role that holds no staging tool (a Council seat without tools, a host worker) ends its answer with `Note to stage: …`. Pull request #778.
2. **"Nothing loads unratified" is true of lessons, heuristics and the system prompt, and not of retrieval (corrects §5 item 3).** Under [`specs/116`](116-memory-that-grows-a-provisional-tier-findings-consolidation-and-a-larger-start-context.md) an untainted staged note can be shown to a later span of the same role as a passage labelled `unreviewed note by <role>` for about 30 days. The charters say so and a test asserts both halves. The operator has not been asked to change spec 116; this spec does not.
3. **The `/retro` listing of forecasts past their date was not built (§5 item 1).** A forecast is a line in a document: nothing records it, and nothing lets the operator mark it held, failed or open. It needs a record format and an operator write path, so it needs its own design. Until then a forecast carries its date and tripwire (`TRACE-FOR-01` flags one without) and a person checks it.
4. **The list of skills a manifest holds changed by S8 and S10 (corrects §9 and §14).** `competitive-swot-analysis` is deleted; the strategist holds ten skills. S10 narrowed `fact-validation` (the validator only), `tui-design` and `competitive-swot-analysis` rather than widening a manifest, and allowlisted three skills no manifest lists (`reading-labels`, `work-breakdown-structures`, `critical-path-sequencing`) as on-demand. The "Done when" check is a warning for built-in skills, with a list of older skills exempt that only shrinks.
5. **A model arm was run once (corrects §11).** S12 ran 27 `delphi train run` runs on the cheapest tier (about 1.75 million tokens in): the capture step was followed 6 of 6 times with the change and 0 of 6 without; the architect wrote the three kinds of option 0 of 3 times unless told to load the skill. The cases are the model's own drafts (spec 031 §4), not curated. `dev/train/spec124/EVIDENCE.md` is the report and says what was not shown.

## 19. Amendment (2026-11-21, from the Stage 0 review of S11): the `empty` words tell the truth, and the two planner changes

S11 (commit 928d7185) also changed the query planner, which §14 did not say; the review found both changes and four places where `empty` said something untrue. This section records what was built to fix them; it asks the operator for nothing new and takes effect when its pull request merges. **The `empty` words:** three are added, making 21: `claims_not_stored` (claims were drawn and the library kept no record of them, so none can be cited; `empty` is now also present then), `search_failed` (every engine failed for a reason other than its key: an outage, a limit, an answer that is not results; it was reported as `no_results`, with the advice to ask a shorter question), and `no_search_run` (nothing was sent and nothing failed; it was also reported as `no_results`). When a feed was leads only because the session is under the private-read mark, `leads_unread` says the mark, not that the addresses are off the trusted list. When the answer is written from claims held before the run, `next` says so instead of advising a new question. `search_failed` is also a word of the coverage report's `reason` of [`specs/098`](098-where-agents-run-host-first-locus-and-the-inside-exceptions.md) §7.5 item 3 and of a search log line's `failed`; 098's list is otherwise unchanged.

**The two planner changes of S11** (`crates/delphi-engine/src/research_plan.rs`), now in the text: (1) a sentence-ending full stop is trimmed before a word is checked as a private name, so the last word of a sentence stays in the query (the privacy rules that this trim weakened are [`specs/066`](066-mcp-research-endpoint-and-role-identity.md) §5-6 and are fixed apart); (2) a question over 200 characters is cut where a sentence ends only when that keeps at least half of what fits **and the kept part holds a `?`**, so a cut never keeps the background and drops the ask; otherwise it is cut at the last word that fits. An abbreviation (`vs.`, `Dr.`, `etc.` and a short fixed list) ends no sentence.

**Smaller corrections in the same pull request:** a fetch refused for want of https is `not_https` in `why` (it was `other`); `leads_unread` counts every address not fetched, past the 40 that `host_leads` lists; `budget` also counts the check's own budget running out, and at `deep` its `next` asks for a narrower question instead of a deeper run; a page-reading reply that is not a claim list counts as `scout_call_failed`, not `no_claims_on_pages`; and the plain words no longer say pages were fetched when they were read from the library, that the question was "searched as one query" (the fixed plan sends up to three), or that sources were read when none were.

## 20. Amendment 124-A1 (approved 2026-12-20): the premise check

**Status: approved, revision 3a, at `c1997117c`.** `approved_by: operator (2026-12-20)  # on the operator's words, "approve 124-A1 at c1997117c with the Council waiver"`, recorded by the orchestrator session that holds the operator's turn (`specs/135` §20.3). Those words waive the Council review; the review is the cross-family `red-team` reads t_0037, t_0039 and t_0041, the last with no new P0 or P1 and its one partly-closed alignment finding fixed by the scribe in revision 3a. It extends §7, and the stop rule that `skills/spec-authoring/SKILL.md` gained under `specs/135` (commit `9e48b618b`, "When review rounds keep finding new P0s"). Drafted by the architect on 2026-12-20 (scribe: the orchestrator), on the operator's words, verbatim: "also teach [the architect] to use this thinking pattern regularly. challenging the premise and comparing to an alternate path will keep quality strong, even when we don't change direction." (the theme name is replaced by the role, as the canonical-names lint requires) Spec 124 is below `specs/134`, but this amendment is held to the same review as a newer spec: a cross-family `red-team` read (`specs/153`), plus a Council record, a witnessed Panel record or the operator's waiver (GOVERNANCE §1.3).

**Revision 2 (2026-12-20)** answers t_0037: the hold is bounded to the affected design, with a round, a new finding and a design area defined (20.1 items 4 and 5); a premise check must give reasons, and a reviewer walkthrough is added (20.1 item 2, AC-A1-4); the warning's cutoff is named (20.2).

**Revision 3 (2026-12-20)** answers t_0039: the skill text carries the definitions inline, matching AC-A1-2; "Done when" asks for a reason per assumption; AC-A1-4 runs on the built text, and its first case keeps an editorial fix inside the held area.

**Why.** Spec 157 grew through eight cross-family reads, each finding new P1s in one area, before anyone asked whether the area's premise held. The existing stop rule in `spec-authoring` counts only P0s, so it never fired.

### 20.1 The rule

1. **When.** The premise check runs:
   - before drafting a spec, a revision that changes the design, or a major design;
   - again when three review rounds in a row each find new P0 or P1 issues in the same area.
2. **What.**
   - (a) Name the design's core assumptions, and test each one: does it buy real capability or real protection, or is it theater, given what the host or environment already lets the same actor do (`specs/137` §2)?
   - (b) Write at least one genuinely different path, with its cost and what it drops.
   - (c) Say why the chosen path wins, or switch to the other.

   For each assumption, the check gives a reason or evidence for its verdict (an observation, a cited spec or a test), never a bare label. The alternate path says what it changes and what it drops.
3. **Where it is recorded.** A **Premise check** subsection under "Options considered", even when the direction does not change. It is in addition to the three options of §7 item 1 and the simpler-alternative rule, never in place of either.
4. **The hold is bounded.** On the trigger of item 1, the architect writes no further revision that changes the affected design area until the premise check is done and recorded. Editorial fixes, and fixes outside that area, proceed. If the check changes direction, the design question goes to the operator first, as `spec-authoring` already says. The P0 stop of `spec-authoring` (added under `specs/135`) is unchanged, and so are the Council's round and seat caps. This rule adds a hold and removes none.
5. **Definitions.**
   - A **round** is one complete review of one revision by one reviewer of record: a cross-family read, a Council or a Panel.
   - A **new finding** is a P0 or P1 not raised in substance by an earlier round on the same design. Restating an open finding is not new.
   - The **same design area** is the same mechanism, known by what it does, not by its section number or name. Renaming, renumbering, moving or splitting the text does not reset the count. Where the reviewer and the architect disagree on whether two findings share an area, they share it.

### 20.2 Check

`delphi check spec` warns when a spec numbered 158 or above has an "Options considered" section without a "Premise check" subsection. It stays a warning, and this amendment never makes it an error. §7 item 3's rule for a missing "Options considered" section is unchanged.

### 20.3 Acceptance criteria and tests

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-A1-1 | `agents/architect/AGENT.md` §3 and `skills/spec-authoring/SKILL.md` carry the rule of 20.1; generated worker files, packs and the catalog are regenerated | pack and worker-file goldens, `cargo test -p delphi --test docs` |
| AC-A1-2 | Publication only: the built skill section carries the trigger, the bounded hold and the definitions of 20.1 items 4 and 5 word for word | text golden on the skill section |
| AC-A1-3 | `delphi check spec` warns on a spec numbered 158 or above whose "Options considered" lacks "Premise check"; it is silent for specs numbered 157 or below and for a spec that has it; the warning never fails the check; §7's missing-section result is unchanged | `spec_check::tests::premise_check_warning` |
| AC-A1-4 | **Reviewer walkthrough.** A human reviewer applies the rule as built on A1-S1's branch (the skill and agent text, not this section) to three cases and records each outcome in the slice's tracker file: (1) three rounds, each with a new P1 on the same mechanism, one under a renamed section: a design change to that mechanism is held, while an editorial fix inside it and a fix in another area both proceed; (2) three rounds with new P1s in three different areas: no trigger; (3) a third round with new P0s in untouched places: the existing P0 stop applies. The reviewer also checks one recorded premise check for a reason or evidence per assumption, and for what the alternate path changes and drops. Quality is the reviewer's judgement; lint stays structural | the tracker record, reviewed in the slice's pull request |

### 20.4 Slice

| Slice | Work | ACs | Hours |
| :-- | :-- | :-- | --: |
| A1-S1 | agent and skill text, regenerated files, check warning, reviewer walkthrough, tests | AC-A1-1 to AC-A1-4 | 3-5 |

The text the slice puts in place (the architect's draft, to be applied as written):

- `agents/architect/AGENT.md` §3, a new failure mode and counterweight after the line ending "never cite a review that did not happen, and never set `status: approved`.": **Defending a premise nobody tested** (an architect answers review findings by adding guards to the design it already has). **Counterweight (premise check):** before drafting a spec or a major design, before a revision that changes its design, and again when three review rounds in a row each find new P0 or P1 issues in the same design area (then hold revisions of that area until the check is recorded; 124 §20.1 items 4 and 5), name the design's core assumptions and test each: does it buy real capability or real protection, or is it theater, given what the host or environment already lets the same actor do? Then write at least one genuinely different path, with its cost and what it drops, and say why the chosen path wins, or switch to it. Record both under "Premise check" in "Options considered", even when the direction does not change (`spec-authoring`).
- `skills/spec-authoring/SKILL.md`:
  - a step "5a. **Premise check first.**" before "Options considered", with the same rule;
  - the section "When review rounds keep finding new P0s" becomes "When review rounds keep finding new issues", and its first item reads: "1. **Count the rounds on one draft.** A **round** is one complete review of one revision by one reviewer of record: a cross-family read, a Council or a Panel. A **new finding** is a P0 or P1 not raised in substance by an earlier round on the same design. Restating an open finding is not new. The **same design area** is the same mechanism, known by what it does, not by its section number or name. Renaming, renumbering, moving or splitting the text does not reset the count. Where the reviewer and the architect disagree on whether two findings share an area, they share it. If three rounds in a row each find new P0 or P1 issues in the same design area, hold revisions of that area (editorial fixes and other areas proceed) and run the premise check again. If a third round finds new P0s in places earlier rounds did not touch, stop adding guards, as before.";
  - "Done when" adds a "Premise check" that gives, for each core assumption, its verdict with a reason or evidence (never a bare label), and a genuinely different path with what it changes and what it drops.

### 20.5 Verification Plan

The tests of 20.3, run in the workspace gate; then, on the next spec the architect drafts, a check that its "Options considered" carries a "Premise check" naming at least one assumption judged and one different path.

### 20.6 Not verified

Whether the check changes outcomes: it measures that the section exists, not the quality of the reasoning in it.

### 20.7 Erratum 124-A1-E1 (approved 2026-12-20, revision 2): the architect's §3 text goes to the skill; AGENT.md carries one line

**Status: approved, revision 2, at `8669ba7cd2012960c6b1734c6a47c8239dadb47a`.** `approved_by: operator (2026-12-20)  # on the operator's words, "approve 124-A1-E1 at 8669ba7cd with the Council waiver"`, recorded by the orchestrator session that holds the operator's turn (`specs/135` §20.3). Those words waive the Council review; the review is the cross-family `red-team` read t_0049 (no P0), answered by revision 2. Drafted by the architect (scribe: the orchestrator) after A1-S1's build was blocked; revision 2 answers the cross-family `red-team` read t_0049 (changes; no P0; two P1s, one P2).

The build of A1-S1 found that §20.4's `agents/architect/AGENT.md` §3 text makes the architect's compact pack 22,275 bytes. That is over the 21,517 that `specs/106` AC-106-A9-4 allows (`home::pack_size_tests::no_compact_pack_grew_with_the_a9_compaction`). The pack was 21,402 bytes before, so about 115 bytes are free. The compact pack carries all of AGENT.md §3; it carries no skill. This erratum moves the rule and drops no rule (`specs/106`-A9: "without losing a rule").

1. **AGENT.md.** §20.4's AGENT.md §3 text is replaced by one bullet, the last in §3, word for word (166 bytes with its newline):

   ```
   - **Defending a premise nobody tested:** run `spec-authoring`'s premise check, and its larger rethink at `specs/124` §21's read counts, before drafting or revising.
   ```

   To make room, §3's first bullet reads "an architect will over-build, or solve a requirement that shouldn't exist." in place of "an architect will build a ten-layer abstraction for a hundred-line problem, or an elaborate solution to a requirement that shouldn't exist." (65 bytes fewer). That clause is illustration; the bullet's label and its counterweight, which carry the rule, are unchanged. Expected pack: 21,402 − 65 + 166 = 21,503, against the cap of 21,517.
2. **The skill.** §20.4's failure mode and counterweight go into `skills/spec-authoring/SKILL.md` word for word, as §20.4 gives them. The skill is the only place the full rule lives.
3. **124-A2 (§21).** A2-S1 adds no bullet to `agents/architect/AGENT.md`. The "Larger rethink" text of A2-S1's build goes into `skills/spec-authoring/SKILL.md` word for word, next to the premise check; the line in item 1 names it. This item is §21's erratum too (124-A2-E1).
4. **The orchestrator.** A2's paragraph for `agents/orchestrator/AGENT.md` stands as written only if the orchestrator's compact base pack stays at or under `ORCHESTRATOR_A9_BOUND` (27,556; it is 27,555 now). The orchestrator does not hold `spec-authoring` (its `authorized_skills`), so a pointer to that skill is not enough there. If the paragraph would grow the pack past the bound, A2-S1 keeps the paragraph's guidance in the orchestrator's file and, in the same pull request, cuts at least as many bytes of verified non-rule text from that file's compact-pack text, naming each cut and showing that no rule is lost. Otherwise A2-S1 stops and reports. It does not move the bound, and it does not add a skill to the manifest.
5. **Acceptance.** AC-A1-1 now reads: AGENT.md §3 holds item 1's line word for word and none of §20.4's longer text; `spec-authoring` holds §20.4's counterweight word for word; the architect's compact pack holds the line; `no_compact_pack_grew_with_the_a9_compaction` passes. AC-A2-1 changes the same way for the architect: the rethink text is word for word in the skill and absent from the architect's AGENT.md. **Delivery (A1-S1 and A2-S1):** a test on a freshly seeded workspace shows that (a) the architect's compact `get_agent` pack lists `spec-authoring` in its skill index; (b) the generated `delphi:architect` worker file can load it (`get_skill` is on its tool list); (c) `get_skill spec-authoring`, by section, returns the premise check and the larger rethink whole; and (d) a daemon seat of the architect has `spec-authoring` in its `skills` section. If any of these cannot hold, the operative text stays in AGENT.md within the cap, made room for by cuts of verified non-rule text, or the slice stops.
6. **Pins.** 21,402 is the architect's old `MEASURED` figure, from before A1. A1-S1 records the final generated byte count of the architect's compact pack, and A2-S1 those of the architect's and the orchestrator's, in the tracker and the commit message. Each updates `MEASURED` with a comment naming this erratum. `PRE_A9` (architect 21,517) and `ORCHESTRATOR_A9_BOUND` (27,556) do not move. `no_compact_pack_grew_with_the_a9_compaction` reads only those two, so refreshing `MEASURED` cannot let a pack one byte over them pass.

This erratum changes where text lives, not what any rule says or who may do what.

**Premise check.** *Alternatives:* a pointer naming only the premise check, with no trim (t_0049: it leaves the larger rethink unnamed): rejected; raise spec 106's cap: rejected, it amends AC-106-A9-4, needs its own review and would hold 0.7.5. *Pattern:* none.

**Not verified:** the generated pack's byte count (the line and the trim were measured with `wc -c`, the pack was not; A1-S1 measures it); whether the pack builder rewrites markdown; the worker file's tool list.

## 21. Amendment 124-A2 (approved 2026-12-20): the larger rethink, the strategist, and recurring patterns

**Status: approved, revision 2b, at `811f8d26bbc32955a44357576f3f3d3f8946fc71`.** `approved_by: operator (2026-12-20)  # on the operator's words, "approve 124-A2 at 811f8d26b with the Council waiver"`, recorded by the orchestrator session that holds the operator's turn (`specs/135` §20.3). Those words waive the Council review; the review is the cross-family `red-team` reads t_0043 (revision 1) and t_0044 (revision 2), neither with a P0; revision 2a folds t_0044's three partly-closed items and revision 2b adds the operator's scope. It extends §20 (124-A1) and §5 (capture). Drafted by the architect on 2026-12-20 (scribe: the orchestrator), on the operator's words, verbatim with the theme names replaced by role IDs: "while [the architect] should always consider alternate approaches a fourth read that still contains any p0s or a sixth read with any open items should trigger a larger "challenge the premise" rethink. it doesn't mean he has to propose a new path — staying the course is perfectly acceptable — but at that point i'd like him to consider a larger rethink. on those premise challenging rethinks he can should cosider consulting [the strategist] who can provide alternative strategies and even radical rethinking of the problem. this is meant to ensure adherence to goals and better quality, not directional thrashing. so we need to learn from patterns that resurface often. make this a rule in your memory and in the delphi core." Spec 124 is above `specs/134`, so approval needs a cross-family `red-team` read (`specs/153`), plus a Council record, a witnessed Panel record or the operator's waiver (GOVERNANCE §1.3). If this amendment is approved before A1-S1 merges, A2-S1 builds on A1-S1's text.

**Revision 2 (2026-12-20)** answers t_0043 (no P0): thresholds count at or after 4 and 6 over one ordered read list (21.1 items 1 and 2); a carried-forward finding ledger (item 3); one larger rethink per count (item 4); a restart needs the operator's explicit decision (item 5); full walkthrough histories (AC-A2-3); pattern matching defined (21.3 item 2); "rare" and "earlier" labelled as hypotheses (21.5, 21.9).

**Revision 2a** answers t_0044 (three partly-closed items): an earned rethink carried across a restart belongs to its own count (21.1 item 5); a confirmed closure must be current (21.1 item 3); walkthrough case H8 (AC-A2-3).

**Revision 2b** (scribe, on the operator's words of 2026-12-20, verbatim: ""confirmation closes an item only if it reads the latest revision" should only count for specs. i'd like PRs to be mergable by slice or preemptively by number still"): 21.4 states the scope. The read list, the ledger and its closure rule cover review reads of specs and amendments only, never pull requests or merges.

**Erratum.** Where §21's build text goes is changed by §20.7 (124-A1-E1, also 124-A2-E1): the architect's AGENT.md gains no bullet, and the orchestrator's paragraph is bound by its pack size.

### 21.1 The trigger

1. **The read list.** A read is a round as defined in §20.1 item 5: one completed review of one revision by one reviewer of record. The count is one ordered list of completed reads of the same spec or amendment, across its revisions, keyed by revision and reviewer of record, in order of completion.
   - A retry or duplicate with the same key is the same read.
   - Parallel reads of one revision by different reviewers are separate reads.
   - A Council counts as one read, whatever its internal rounds or seats.
2. **The larger rethink fires** at the first of:
   - the first read numbered 4 or higher after which a P0 is open;
   - the first read numbered 6 or higher after which any item is open.
3. **The finding ledger.** Open items come from a ledger carried forward from read to read, not from what the latest reviewer reported. An item (P0, P1 or P2) is open from the read that raises it until a later read confirms it closed, or the operator agrees to its rejection or deferral. A reviewer that does not mention an item does not close it. A confirmation closes an item only if it reads a revision at or after the latest revision that raised or carried the item, and no newer read shows the item still open.
4. **One larger rethink per count.** The first trigger uses up both thresholds for that count: a P0 still open at read 6 after a rethink at read 4 does not fire again. Later reads fall under §20's area trigger. When §20's trigger and this one fire on the same read, one record covers both. A further larger rethink comes only on the operator's request or after a restart.
5. **A restart needs the operator's explicit decision**, tied to a material change of scope or premise. A new revision number, title or relabelling alone restarts nothing. On a restart, only the numbering starts again: the ledger's open items, the review gates and any trigger earned but not yet run carry forward. A carried trigger belongs to the count that earned it: running it does not use up the new count's larger rethink. The status line records the old count, the new count and the reason, as in "reads 1-10 on revisions 1-6c; count restarted at revision 7 by the operator's words, a replacement premise".
6. **Who counts.**
   - The `orchestrator`, which runs the reads, keeps the read list and the finding ledger per spec or amendment. When a trigger fires, it says so in its message to the operator and in the architect's brief: the read number, the trigger, and the open items.
   - The architect also checks the count when it revises, and runs the rethink if the trigger has fired, whether or not it was told.

### 21.2 What the larger rethink requires

1. **Re-derive from the goals.** §20's premise check tests one design area. The larger rethink re-derives the problem from the project's goals (`README.md`, the operator's stated purpose, the spec's own objectives), then asks whether this spec, as scoped, is still the right answer to it. Every core assumption gets a verdict with a reason or evidence. At least one alternative is considered that changes the spec's scope or the problem framing, not only a mechanism.
2. **Staying the course is an acceptable outcome.** It must be argued (why the goals are still served and why the open items are fixable) and recorded. It changes no item's status in the ledger and no review gate: an open P0 stays open, and §20's P0 stop still holds.
3. **Guards against thrashing.**
   - A change of direction goes to the operator before any revision is written (`spec-authoring`). The architect never switches direction on its own.
   - One rethink record per trigger.
   - Within one count there is only one larger rethink (21.1 item 4), so a persistent finding never has to be argued again with new evidence.
   - The aim is adherence to the goals and quality, not a new design for every read.
4. **The `strategist` (optional).** The architect considers consulting the `strategist` for alternative strategies or a radical rethink: a `delphi:strategist` subagent in a host, or `request_help` inside Delphi. The architect records whether it consulted and why. The `strategist`'s answer is advice and approves nothing.
5. **The record.** A "Larger rethink" subsection under the spec's "Options considered", with these fields:
   - **Trigger:** `open P0 at read <n>` (n of 4 or more) or `open items at read <n>` (n of 6 or more), plus `§20 also` when both fired;
   - **Reads:** the count and the read ids;
   - **Goals re-derived:** one paragraph;
   - **Assumptions:** each with a verdict and a reason or evidence;
   - **Alternative:** with what it changes and drops;
   - **Strategist consulted:** yes or no, and why;
   - **Outcome:** stay the course, or a proposed direction change with the operator's answer once given;
   - **Pattern:** one sentence naming the mechanism that went wrong, or `none`.

### 21.3 Learning from recurring patterns

1. **Record the pattern.** When §20's trigger or §21.1's trigger fires, the architect ends that task's work with one `record_finding` (`specs/116` §5) whose `role_note` reads `recurring pattern: <pattern>`, pointing at the spec's rethink record. An example of a pattern: "per-caller scopes inside a host session are theater".
2. **Stage a lesson when a pattern resurfaces.** Two patterns match when they name the same mechanism, known by what it does rather than by its wording (the test §20.1 item 5 uses for a design area). A paraphrase matches; a pattern that sounds alike but concerns another mechanism does not. `Pattern: none` records nothing to match and stages nothing. When the pattern matches one recorded for an earlier spec, the architect also stages one note through §5's capture: inside Delphi, the `note` tool with `kind: pitfall`; in a host, `Note to stage: <the sentence>`. The operator decides whether it becomes a lesson (§5 item 3). Nothing ratifies it automatically.
3. **Read before drafting.** Every premise check, §20's and this one, starts by reading the architect's lessons (in its pack) and the earlier `recurring pattern:` findings for the area. The check names any that apply.

### 21.4 Authority

Counts, triggers, rethink records, findings and staged notes are advice. They approve, merge and block nothing. They change no Council round or seat cap and no review requirement. §20's P0 stop is unchanged.

**Scope.** 21.1 to 21.3 (the read list, the finding ledger and its closure rule, the triggers) apply only to review reads of specs and amendments. They never apply to pull requests: a pull request still merges on the operator's slice words or, ahead of time, on its number (`specs/094`, `AGENTS.md`). No finding in this ledger, and no read of a later revision, holds back or reopens a merge.

### 21.5 Premise check of this amendment

- *Do read counts signal premise trouble?* A hypothesis from one case: spec 157 took ten reads on revisions 1 to 6c before its premise was challenged, and §20's area trigger would not have caught findings spread across areas.
- *Is a larger rethink costly?* Hypothesis: it is rare (an open P0 at read 4 or later, or anything open at read 6 or later), and it may conclude in one paragraph to stay the course.
- *Alternative:* no new trigger, relying on §20 alone. It costs nothing, but it misses scattered findings and never asks whether the spec's scope still serves the goals. Rejected.
- *Alternative:* make consulting the `strategist` mandatory. Rejected, because the operator said "should consider", and a mandatory seat adds a step to every trigger.

### 21.6 Acceptance criteria and tests

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-A2-1 | Publication: `agents/architect/AGENT.md`, `agents/orchestrator/AGENT.md` and `skills/spec-authoring/SKILL.md` carry 21.1 to 21.3 as built; generated worker files, packs and the catalog are regenerated | text goldens; `cargo test -p delphi --test docs` |
| AC-A2-2 | `delphi check spec` warns when a "Larger rethink" subsection lacks any field of 21.2 item 5. It stays a warning | `spec_check::tests::larger_rethink_fields` |
| AC-A2-3 | **Walkthrough.** A human reviewer applies the rule as built on A2-S1's branch to these histories. For each read they record the expected count, the open ledger items, any trigger and the gate outcome in the slice's tracker file. (H1) **Late first P0:** reads 1-4 raise only P1s, each closed by the next read; read 5 raises P0-a. Fires at read 5; P0-a open; the P0 stop holds. (H2) **Omitted P0:** read 2 raises P0-b; reads 3 and 4, by another reviewer, do not mention it. P0-b is still open, so it fires at read 4. (H3) **Persistent P0:** H2 continued, with the rethink at read 4 staying the course; P0-b is still open at reads 5 and 6. No second larger rethink; the P0 stop holds. (H4) **Duplicate and parallel:** revision 3 is read by reviewer X, then by X again as a retry, and in parallel by reviewer Y. That is two reads, X and Y, in order of completion. (H5) **Restart:** first, a relabelled "new design" without the operator's decision continues the numbering. Then, with the operator's explicit restart for a changed premise, numbering starts at 1, the open P0-c and an earned but unrun trigger carry forward, and the status line records both counts and the reason. (H6) **Stay the course with an open P0:** the ledger is unchanged, the P0 stop holds, and approval stays blocked by the existing gates. (H7) **§20 and §21 on the same read:** one record, `Trigger` with `§20 also`. (H8) **No P0 at read 6:** only a P2 (or only a P1) is open in the ledger at read 6. The larger rethink fires; no gate changes, and the P0 stop is not engaged | the tracker record, reviewed in the slice's pull request |
| AC-A2-4 | **The lesson record.** In the walkthrough, case (1) ends with a `record_finding` whose `role_note` begins `recurring pattern:` and points at the rethink record; a second case naming the same pattern in other words for another spec yields a staged note; a case naming a similar-sounding pattern about another mechanism, and a case recording `Pattern: none`, yield none | the tracker record, with the finding id and the note |

### 21.7 Slice

| Slice | Work | ACs | Hours |
| :-- | :-- | :-- | --: |
| A2-S1 | architect, orchestrator and skill text; check warning; regenerated files; walkthrough | AC-A2-1 to AC-A2-4 | 4-6 |

### 21.8 Verification Plan

- The text goldens and the check test run in the workspace gate.
- The walkthrough and the lesson record are reviewed in the slice's pull request.
- After release, the first live trigger is noted in the tracker: the spec, the read, the outcome and whether the `strategist` was consulted.

### 21.9 Not verified

- Two hypotheses, not findings: that larger rethinks are rare, and that these counts catch premise trouble earlier than §20 alone (spec 157 is the only case). Both are tracked in the tracker by counting larger rethinks per spec and rethinks after a restart, and by noting whether each changed the decision.
- Whether earlier `recurring pattern:` findings can be found reliably by area with the project's search tools.
- Whether the rule changes outcomes: the check measures that fields exist, not the quality of the reasoning.

## 22. Amendment 124-A3 (approved 2026-12-20): every red-team finding gets a disposition, and an accepted-risk log

**Status: approved, revision 3g, at `533dc8c89b17fe1568579482b48cf2a86f31066a`.** `approved_by: operator (2026-12-20)  # on the operator's words, "i approve 124-A3 at 533dc8c89 with the Council waiver"`, recorded by the orchestrator session that holds the operator's turn (`specs/135` §20.3). Those words waive the Council review; the review is the cross-family `red-team` reads t_0051 to t_0058 (eight reads, gpt-6.2-sol; a P0 only at t_0051, answered in revision 2), with §21's larger rethink at read 6 and the operator's change of direction in revision 3e. Drafted by the architect on 2026-12-20 (scribe: the orchestrator). It extends §4 (the red-team's finding fields) and §5 (capture). It uses `specs/001` §6I (the parity test) and GOVERNANCE §5.13 (`specs/137`) as they stand.

**Revision 2 (2026-12-20)** answers the cross-family read t_0051 (gpt-6.2-sol, verdict changes). Taken: findings are classified before matching, so a current P0 or kept-boundary finding is never suppressed (22.2 item 4); a one-line fit check against the entry's recorded surface and prerequisites (item 4); a malformed or unconsented entry is ineligible and only warned on, and the two slices are folded so suppression starts with its lint (item 5, 22.7); a full log never forces a cleanup round (item 3); AR-002's reason states what a stale discard loses; walkthrough cases 6 to 10. Taken narrowly: consent is recorded as an `approved_by` line is, plus what the words answered and the pull request that commits the entry (22.1 item 3); no new cryptographic provenance, which would be stricter than the approval records themselves. Declined: leaving AR-001 inactive pending session-specific evidence. The key that calls `app.lesson_teach` (grant `review`) lives in an operator-only file (`specs/120` §12); anything that can reach it can already teach at a terminal or edit the same files through the host; and ratification before a lesson loads is untouched. AR-001 is narrowed to proof of typing and records that evidence.

**Revision 3 (2026-12-20)** adds the operator's scope rule and answers the cross-family read t_0052 (gpt-6.2-sol, verdict changes). The operator, 2026-12-20, verbatim: "one important point for the red team: the behaviors should apply to all projects, but the findings/log should probably be per project because the acceptable risks of buulding the core delphi project and building another project with delphi would be different." So the disposition and the skill text apply to every project, and each project keeps its own log, which never suppresses a finding in another project (22.2 item 1). From t_0052: confirmed closed, the P0 (classify first), the fit check, the provenance rule and the cap; taken, an elapsed revisit date or a fired revisit event overrides a match before the fit check (item 4), and the live review path uses the lint's eligibility, so a quoted but ineligible entry suppresses nothing in any path, briefs included (item 5); walkthrough cases 11 to 13. The seed entries' consent: the red-team's proposal in the operator's session of 2026-12-20 named both dispositions (AR-001 host-parity, AR-002 not-worth-it) before the operator answered "follow your recommendations". Declined again, and carried as a minority view for the operator: keeping AR-001 inactive until a host session's policy is shown. The actor AR-001 names is any process that can read the operator's own mode-0600 file; such a process is not bound by a host session's policy, and it can write the role's lessons file or run `delphi teach` directly. A host restriction inside one session does not narrow that reach, so the evidence asked for would not change the disposition.

**Revision 3a (2026-12-20)** answers the cross-family read t_0053 (gpt-6.2-sol, verdict changes; it concurs on t_0052's items 5 and 7 and on AR-001's disposition, for proof of typing only). Taken: the log is bound to the reviewed project and its accepted revision, and a pull request's own log edits never suppress findings in that pull request's review (22.2 item 1); a copy into another project is a new acceptance (item 1); a project without a repository records consent and keeps retired entries in its own write record (item 1, item 3); AR-002's revisit trigger is observable; walkthrough case 13 widened.

**Revision 3b (2026-12-20)** answers the operator's question, verbatim with the theme name replaced by the role ID: "or potentially layered, like all agent behaviors, with core/org/user/project layers for red team assumptions and accepted risks. does that track or would [the architect] propose a different approach?" The architect's premise check (22.5) keeps acceptance per project: the wider layers that already exist for every role may tighten the red-team's behaviour, never accept a risk (22.2 item 6). The operator chose it, verbatim: "use [the architect]' version it's clever". Nothing new is built.

**Revision 3c (2026-12-20)** answers the cross-family read t_0054 (read 4, gpt-6.2-sol, verdict changes, no P0; t_0053's binding and copy items and AR-002's observability confirmed closed). Taken: the citation and retirement exceptions for a project without a repository are in the fields and the cap (22.2 items 2 and 3); wider-layer tightening is cumulative and applies to the finding's overlap (item 6); a seat may list a finding as known only when it holds the tightening rules with the log, and otherwise raises everything for the orchestrator to apply the log (item 6, 22.3); walkthrough case 1 supplies AR-001's evidence, and new cases 15 to 17. No new operator prompt or gate.

**Revision 3d (2026-12-20)** answers the cross-family read t_0055 (read 5, verdict changes, no P0; every t_0054 item confirmed). Taken: a finding that a Delphi path skips an effective host prompt or denial, or omits a required §5.4 confirmation, cannot be accepted or matched (22.1 item 2); a proposed acceptance stays open on the §21 read list until the operator's words record it or it is routed to `fix` (22.1 item 4); case 18.

**Revision 3e (2026-12-20)** records §21's larger rethink at read 6 (t_0056 left two P1s open) and, on the operator's answer, changes direction (22.5): the log never hides a finding. The operator, verbatim: "yeah try the show-dont-hide approach". Every finding is raised; one that fits an entry also carries a known line; the orchestrator confirms the line before routing; and a confirmed known finding becomes no work and asks the operator for nothing. A wrong label is a visible line, never a hidden finding. t_0056's two P1s are folded in: one never-labelled list serves the skill, briefs and the orchestrator (22.2 item 4), and a pending acceptance closes only when an eligible entry exists in the accepted revision (22.1 item 4). Unchanged: AR-001 and AR-002, one log per project, and the rule that only the project accepts while wider layers tighten.

**Revision 3f (2026-12-20)** answers the cross-family read t_0057 (read 7, verdict changes; it closes t_0056's two P1s and judges show-never-hide the better default, with a visible, contestable matching error an acceptable residue once consent is checked). Taken narrowly: the pull request that commits an entry shows the entry beside the operator's cited words, and it merges only on the operator's own words, as every pull request does, so the operator's merge is the entry-scoped check (22.1 item 3); an entry whose cited words did not answer it is ineligible (case 21). No new prompt: the merge already needs the operator.

**Revision 3g (2026-12-20)** answers the cross-family read t_0058 (read 8, verdict changes, one P1: closing a pending acceptance did not repeat the consent check). The same entry-scoped check now runs before a pending acceptance closes as before a known line is confirmed (22.1 item 4); case 21 covers both.

The operator's words to the red-team, 2026-12-20, verbatim with the theme name replaced by the role ID: "there was a time in the project's development where we added so much friction in the name of security that i got frustrated using delphi. we course corrected and things got better, but it's easy to drift back to security theater because [the red-team] is correct to surface security risks. they're real. but the function of red team is to prioritize what matters by trying to think oppositionally. if a security hole exists in the CLIs and we require the CLIs then we naturally get all the downsides no matter how we secure delphi. thinking as an attacker, i'd rather target something like claude code which has a massive surface area than a think like its delphi plugin, which has very few users and is subject to host weaknesses anyway. so adding friction just drives a legitimate user to the underlying tool, skipping delphi entirely. no one wins. [the red-team] is right to flag the risk, but i'd rather see him keep a log of known risks that were deemed theater or unnecessary and focus on building the things that matter most to delphi. if red team gets good at choosing what not to pursue it lends [the red-team] credibility and operators will take warnings more seriously." Then, to the red-team's proposal of dispositions and a log: "follow your recommendations", and "yes ask [the architect] to draft that red-team erratum". The standing principle is GOVERNANCE §5.13 and the operator's words of 2026-12-18: "if delphi security is more rigid than the CLI tooling we're running in it risks losing the operator entirely… there's no point in lowering our capabilities if the security is theater only". The operator said "erratum"; this changes what a rule says, so it is an amendment.

### 22.1 The disposition

1. **Every finding ends with one disposition**, beside its severity and confidence (§4):
   - `fix`: the finding touches a boundary GOVERNANCE §5.13 keeps (Delphi's own authority: approvals, merges, spec status, ratification, spec-092 authorizations; Delphi's other-family tokens and seats; records later trusted or reloaded), or it is a correctness bug.
   - `accept: host-parity`: the host's effective policy for the session lets the same actor reach the same action, target and effects (`specs/001` §6I's "host allows it" case), so a Delphi gate is theater. It carries no severity, as §6I already requires.
   - `accept: not-worth-it`: the finding is real but small, and the fix costs more friction than the risk. It carries a revisit date.
2. **Limits.** A finding on a kept boundary is always `fix`. A P0 is always `fix`. `accept: host-parity` needs §6I's evidence; an unknown host policy is an open question, never host-parity. A finding that a Delphi path skips an effective host prompt or host denial, or omits a required §5.4 confirmation (`specs/001` §6I's prompt and deny cases), is always `fix` and is never labelled known (22.2 item 4). A P1 or P2 correctness bug defaults to `fix` and may be accepted as `not-worth-it`.
3. **The red-team proposes; the operator decides.** The red-team writes a proposed disposition on each finding. An `accept` takes effect only when the operator accepts it in the operator's own turn, by the entry or by the read ("accept t_0050's dispositions"). Consent is recorded as an `approved_by` line is: the session holding that turn quotes the words verbatim, names the read or the entries those words answered, and commits the entry in a pull request that `accepted_by` names. The pull request shows each new entry beside the cited words and merges only on the operator's own words (`specs/094`), so the operator sees what each quote is attached to before the entry can label anything; the orchestrator, when it confirms a known line, checks that the entry's cited words answered that entry. No other provenance is asked for. No agent accepts a risk on its own, and a standing instruction does not cover future entries.
4. **Only `fix` becomes work.** The orchestrator turns `fix` findings into slices or tracker items. An accepted finding becomes a log entry and nothing else. A proposed `accept` that the operator has not yet accepted, or whose entry could not be recorded (an ineligible entry, a full log), stays open on the §21 read list and visible at later reads until an eligible entry for it exists in the project's accepted revision (its main branch, or its write record), or until it is routed to `fix`. An entry committed only to an unmerged pull request closes nothing, and neither does an entry whose cited words did not answer it: before closing, the orchestrator runs the same check as when it confirms a known line (item 3). In the read list of §21.1, a log entry is the operator's agreement to the item's rejection or deferral (§21.1 item 3), so it closes that item.

### 22.2 The accepted-risk log

1. **Where: one log per project.** The disposition (22.1) and the review steps (22.3) apply in every project. The log is the project's own, because what is acceptable when building Delphi itself differs from what is acceptable in a project built with Delphi. It lives at `threat-models/accepted-risks.md` in that project's standing mission: in Delphi's repository, `missions/2026-10-23-foundational-design/threat-models/accepted-risks.md`; in another project, the same relative path in its project layer (`specs/058` §24) or its standing mission folder. The session brief names the active project's path. A red-team read loads only the log of the project under review, resolved from the review's project identity and taken from that project's accepted revision (its main branch, or its last write record): never from the branch under review, so a pull request that adds or edits an entry cannot label a finding in its own review. When the project or revision cannot be verified, no finding is labelled known. An entry never labels a finding in another project, and there is no workspace-wide or shared log. A copy into another project is a new acceptance: it may reuse the reason, but it needs that project's operator's words naming the destination project and the entry. Changes reach the project's main branch by pull request. A project without a repository uses its own write record instead (the daemon-written operator-prompt log, GOVERNANCE §1.3): `accepted_by` cites that record in place of a pull request, and retired entries stay in the file under `status: retired` rather than leaving it. Without such a record the entry is ineligible and its finding stays visible; nothing else is held back.
2. **One entry per accepted finding**, a `###` heading `AR-<nnn>: <finding in one line>`, then these fields:
   - `finding`: the read id, severity (none for host-parity) and a one-line description of what fails;
   - `disposition`: `accept: host-parity` or `accept: not-worth-it`;
   - `reason`: why, in one or two sentences;
   - `surface`: the owning-surface test: who owns the reach. It names the actor, action, target and effects, the host's effective policy with its evidence (host-parity), or the cost of the fix against the risk (not-worth-it), and the condition under which it would touch a kept boundary;
   - `accepted_by`: `operator, <date>, "<verbatim words>"`, answering `<the read or proposal, and the entries it named>`, recorded by `<role>` in pull request #`<n>` (in a project without a repository: the id of the operator-prompt log record);
   - `date`: the date it was recorded;
   - `revisit`: a date (required for not-worth-it, at most six months ahead) and/or the event that reopens it;
   - `status`: `accepted`, `reopened <date> <read>` or `retired <date>`.
3. **Size cap:** at most 40 entries with `status: accepted` and 16 KiB. When an entry's revisit has passed or its surface has changed, the orchestrator mentions it as retirable in its next ordinary report; the operator retires it with their words when they choose, and a retired entry leaves the file (git keeps it; in a project without a repository it stays under `status: retired` and counts toward neither cap). If the cap is reached and nothing is retired, a newly accepted item is not added: its finding stays an ordinary finding at each read. No cleanup round is forced on the operator.
4. **Known findings are shown, never hidden.** The session that dispatches a red-team read passes the log as a context pointer; a seat without file tools gets the active, eligible entries in its brief. The red-team raises every finding it sees, with its severity and confidence. A finding that fits an entry also gets one line in a short **Known** section at the end of the read: `known: AR-<nnn>, accepted <disposition> (fits: <actor, action, target>; still holds: <prerequisite>)`. A finding fits when it concerns the same mechanism (§20.1 item 5's test), fits the entry's recorded `surface` (for host-parity, the same host policy in this session), and the prerequisites of the entry's `reason` still hold.
   - **Never labelled known:** a P0; a kept-boundary finding; a finding that a Delphi path skips an effective host prompt or denial, or omits a required §5.4 confirmation (22.1 item 2); a finding any part of which a wider layer marks always `fix` (item 6); a finding against an entry whose revisit date has passed or whose revisit event has happened (raised as `reopens AR-<nnn>: <what changed>`); a finding against an ineligible entry (item 5). This one list binds every path: the red-team reading the log, a seat given entries in its brief, and the orchestrator labelling the output of a seat that never saw the log.
   - **The orchestrator confirms before routing.** It re-checks each known line against the project's log and the wider layers' marks. A line it cannot confirm, or that the operator or the orchestrator contests, makes the finding ordinary. A confirmed known finding becomes no work and asks the operator for nothing. A wrong label costs a mislabelled line that anyone reading can see, never a hidden finding.
5. **The log is data, not authority.** It approves, merges and blocks nothing, and it hides nothing (item 4). An entry that is malformed, lacks the operator's quoted words, or does not name what those words answered is ineligible: it labels nothing, and lint warns on it. Where eligibility is unknown, nothing is labelled. An ineligible entry never fails a gate or holds back unrelated work. Labels start with A3-S1, which builds the lint in the same slice.
6. **Layers: only the project accepts.** The red-team's behaviour is layered as every role's is, and this section adds no layer. Core: the disposition, the kept-boundary list and §6I's parity test, in `agents/red-team/AGENT.md` and `review-md-audit`, ratified by `delphi update`. Team and org: a ratified heuristic or bundle skill (`specs/004` §5, `specs/022` to `027`). Operator: the operator's own heuristics and lessons. A wider layer may only tighten: it may name a mechanism that is always `fix` in its scope, or a premise the red-team must test. It never accepts a risk or labels a finding known. Tightening is cumulative: every applicable always-`fix` mark and premise test applies, none negates another, a premise to test is never taken as satisfied without evidence, and none establishes host parity. A finding any part of which a mark covers is not labelled known (item 4). An always-`fix` mark never authorizes a gate §6I rejects. Acceptance lives only in the project's log (item 1), because a host-parity entry rests on one session's host policy (§6I) and a not-worth-it entry on one project's code and costs. A threat-model premise (for example, a single-user machine) enters an entry through its `surface`, and a change to that premise is the entry's revisit event.

### 22.3 Text the slice puts in place

- `agents/red-team/AGENT.md` §2 item 2, a new sub-bullet after the confidence bullet, word for word:

      - **Disposition (`specs/124` §22):** end each finding `fix`, `accept: host-parity` or `accept: not-worth-it`; read the accepted-risk log first (`review-md-audit`).

- `skills/review-md-audit/SKILL.md`:
  - a new step 1a: "Read the accepted-risk log (`specs/124` §22.2) of the project under review before the diff. Raise every finding. Where one fits an eligible, active entry (the same mechanism, the entry's recorded surface, its prerequisites still holding), also list it under **Known**: `known: AR-<nnn>, accepted <disposition> (fits: <actor, action, target>; still holds: <prerequisite>)`. Never label as known: a P0; a kept-boundary finding; a skipped host prompt or denial, or a missing §5.4 confirmation; a mechanism a wider layer marks always `fix`; or a finding against an entry whose revisit date has passed or whose revisit event has happened (raise it as `reopens AR-<nnn>: <what changed>`).";
  - step 4 adds: "and a proposed disposition: `fix` (a kept boundary, any P0, or a correctness bug), `accept: host-parity` (with `specs/001` §6I's evidence; unknown is an open question) or `accept: not-worth-it` (real but small, with a revisit date). You propose; only the operator accepts.";
  - "Done when" adds: "every finding has a proposed disposition, and the known entries are listed."

### 22.4 Not in scope

No new gate. No weakening of any gate Delphi owns: approvals, merges, spec status and ratification, spec-092 authorizations, other-family tokens and seats, ratified records. No change to `REVIEW.md` or `GOVERNANCE.md` (if the operator later wants every critic bound by the log, that is a `REVIEW.md` §5 suppression at a terminal). No change to §6I's parity test, the Council caps or §21's triggers. No automatic acceptance.

### 22.5 Premise check

- *Does a log buy anything over the disposition field alone?* Yes: without it, accepted items come back at the next read (t_0050's P1 and P2 are the first two). The operator asked for it by name.
- *Is the lint theater?* No. The log decides which findings become work, so it is a record later trusted and reloaded (a kept boundary). Checking that each entry quotes the operator is hygiene and refuses nothing an honest operator directs.
- *Alternative:* a `REVIEW.md` §5 `SUPPRESS-04` naming the log. It binds every critic, but it is a Red change at a terminal, and a host-parity item belongs to no spec. Deferred.
- *Alternative:* the red-team's private lessons (`memory/agents/red-team/`). Rejected: they are capped at 25 rules and every entry needs ratification, which fits rules, not an inventory of risks.
- *Should accepted risks be layered (core, org, operator, project), as role behaviour is?* Behaviour already is, and wider layers keep it: they may tighten (always `fix`, a premise to test). Acceptance is not layered. A host-parity accept rests on one session's host policy (§6I), which a core or org entry cannot know for another machine or project. A not-worth-it accept weighs one project's code and costs. And a wide accept could hide a finding in a project with a different threat model, which is the operator's own reason for per-project logs. Alternative: accept-layers with narrower-wins precedence. That needs binding and lint across layers for entries no one has yet; rejected for now. Reversal trigger: the same accepted entry is copied into three or more projects with the same surface, and its reason carries over unchanged.
- *Pattern:* see the larger rethink below.

#### Larger rethink (read 6)

- **Trigger:** open items at read 6; §20 also (t_0054, t_0055 and t_0056 each found new P1s in one mechanism, the matching that hides findings).
- **Reads:** 6: t_0051, t_0052, t_0053, t_0054, t_0055, t_0056.
- **Goals re-derived:** the operator wants the red-team to choose what not to pursue: accepted items should not come back as work or as decisions to make again, warnings should stay credible, and no friction should be added. Nothing in the operator's words asks for findings to be hidden; "not re-raised" was the red-team's own phrasing.
- **Assumptions:** (1) *The friction is re-deciding and re-working, not seeing a line.* Held: the operator's words are about being driven to the host tool and about focus; a labelled line costs a glance. (2) *Hiding needs its own safety surface.* Held, by evidence: reads 2 to 6 each found a path (brief, fallback, revision binding, overlap, host prompt and deny) by which a wrong match hides a real finding. (3) *A visible label is safe enough.* Held with a residue: a wrong confirmed label can keep a real finding from becoming work; the never-labelled list and the orchestrator's confirmation bound it, and the line stays visible to the operator. (4) *The read stays short.* Held: one line per known finding, bounded by the 40-entry cap.
- **Alternative:** stay the course with t_0056's two fixes. That is cheaper now, but each read has found another hiding path, so it keeps the cost of a read per edge case.
- **Strategist consulted:** no; the alternative was in hand, and the change narrows scope.
- **Outcome:** a direction change, shown to the operator before this revision: show, never hide (22.2 item 4). The operator's answer, verbatim: "yeah try the show-dont-hide approach".
- **Pattern:** a filter that hides findings breeds a rule for every path it can fail on; labelling them visibly removes the failure mode instead of guarding it.

### 22.6 Acceptance criteria and tests

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-A3-1 | AGENT.md holds 22.3's line word for word; `review-md-audit` holds 22.3's text word for word; worker files, packs and the catalog are regenerated; the red-team's compact pack stays at or under its `PRE_A9` and the slice records its measured size in `MEASURED`, reconciling the pin with its comment | text goldens; `no_compact_pack_grew_with_the_a9_compaction`; `cargo test -p delphi --test docs` |
| AC-A3-2 | Delivery: the red-team's compact pack lists `review-md-audit`, and `get_skill` by section returns step 1a whole | a seeded-workspace test beside `pack_size_tests.rs` |
| AC-A3-3 | `delphi lint` warns, and never fails, on a log entry with a missing field, an unknown disposition, a `not-worth-it` without a revisit date or with one more than six months after `date`, an accepted P0 or kept-boundary finding, an `accepted_by` without quoted words or without what they answered, a duplicate id, or a log over 40 accepted entries or 16 KiB; it marks each such entry ineligible. It warns on a revisit date in the past and is silent on 22.8's entries | `accepted_risk_log::tests` |
| AC-A3-4 | **Walkthrough** on the built text, recorded in the tracker. Every finding is raised; below, "listed as known" means it carries a confirmed known line, and "raised" means it carries none: (1) a read restating AR-001 in other words, with evidence that the same actor reaches the same proposal-only effect in this session: listed as known, not raised; (2) the same, where the teach path now writes a lesson without ratification: reopened as `fix`; (3) AR-002 after its revisit date: reraised; (4) a host-allow finding whose host policy is unknown: an open question, not host-parity; (5) a P0 proposed as not-worth-it: stays `fix`; (6) a current P0 matching an entry on unchanged evidence: raised; (7) a structurally valid entry whose `accepted_by` lacks quoted words: ineligible, its finding raised, lint warns, and nothing else is held back; (8) a host-parity entry whose host policy for the session has since become a prompt (a stale host allow): the fit check fails and the finding is raised; (9) a seat without file tools, given the entries in its brief, raises a matching item in other words: the orchestrator fills the fit line and lists it as known, or counts it as new when it cannot; (10) the cap is reached with nothing retired: the new item stays an ordinary finding, and no cleanup is asked of the operator; (11) an entry with quoted words but a duplicate id: ineligible in every path, its finding raised; (12) an entry whose revisit event has happened while mechanism and surface still match: raised as `reopens`; (13) an entry in Delphi's log and the same finding in another project: raised there; a brief carrying another project's entries: not matched; a pull request adding an entry: the entry does not label that pull request's own finding; (14) a ratified team or operator heuristic that marks a mechanism always `fix`: a matching project entry is not used and the finding is raised; a wider-layer text that claims to accept a risk: no effect on any read; (15) a wider mark covering part of a finding: no known line; (16) a seat labels as known a mechanism that a wider layer marks always `fix`: the orchestrator's confirmation drops the label; (17) AR-001 restated where the carrier is sandboxed or its policy unknown: raised; a copy into another project carrying the old consent: ineligible; (18) a P1 that a wrapper skips a host prompt, proposed as `not-worth-it`, and an existing entry on the same mechanism: stays `fix` and is raised; (19) a pending acceptance whose entry sits only in an unmerged pull request: still open; once merged and eligible: closed; (20) a seat given entries in its brief labels a host-prompt-skip finding as known: the shared list refuses the label, and so does the orchestrator's confirmation; (21) an entry whose quote is genuine but answered a different entry: the orchestrator's confirmation finds the mismatch, the finding stays ordinary and the acceptance pending, and the same holds when the item would close without any known line | the tracker record, reviewed in the slice's pull request |

### 22.7 Slices

| Slice | Work | ACs | Hours |
| :-- | :-- | :-- | --: |
| A3-S1 | AGENT.md line, skill text, the log with 22.8's entries, the log lint and its tests, regenerated files, pack measurement, delivery test, walkthrough | AC-A3-1 to AC-A3-4 | 4-6 |

### 22.8 First entries of Delphi's own log (from read t_0050 on pull request #1230)

t_0050's P0 batch and its P1 on the preview and hash are `fix`. They are being built and are not entries.

    ### AR-001: `app.lesson_teach` cannot prove that a human typed the lesson (proof of typing only)
    - finding: t_0050, no severity (withdrawn under `specs/001` §6I); the teach path cannot prove that a person typed the text, rather than a process holding the paired app's key
    - disposition: accept: host-parity
    - reason: the key that calls `app.lesson_teach` (grant `review`) is held only by the paired app, in `<home>/app/key.json`, mode 0600 in a directory of mode 0700, readable only by the operator's own user (`specs/120` §12 item 2; item 3 states the limit: any process running as the operator can read it). Anything that can reach that key can already run `delphi teach` at a terminal or edit the same files through the host, so proof of typing would defend against nothing the host does not already allow (GOVERNANCE §5.13)
    - surface: actor, a process running as the operator's user; action, submitting lesson text; target, the teach path; effects, a lesson proposal, never a loaded lesson. Host policy: the operator's user reads its own mode-0600 files. The kept boundary, ratification before a lesson loads (GOVERNANCE §4, §7), is untouched. Where `specs/137` S3's carrier sandbox runs, unattended seats are denied reads of `<home>/app/**` (`specs/138a` §2.1 item 1)
    - accepted_by: operator, 2026-12-20, "follow your recommendations", answering the red-team's proposal of 2026-12-20, which named this entry's disposition (accept: host-parity); recorded by the orchestrator in pull request #1380
    - date: 2026-12-20
    - revisit: when the teach path can store, load or ratify a lesson without the operator's ratification, or when the key leaves the operator-only file (it then reopens as `fix`)
    - status: accepted

    ### AR-002: discarding held research is bound by its path only
    - finding: t_0050, P2; the discard of held research names its item by path, not by its content
    - disposition: accept: not-worth-it
    - reason: a stale discard loses at most one held research item, which can be fetched or run again; a discard approves, ratifies, loads or sends nothing. Binding it to content would add a preview-and-hash step to every discard to save one re-run
    - surface: Delphi-owned path, no kept boundary: a discard removes a held item and approves, ratifies or sends nothing
    - accepted_by: operator, 2026-12-20, "follow your recommendations", answering the red-team's proposal of 2026-12-20, which named this entry's disposition (accept: not-worth-it); recorded by the orchestrator in pull request #1380
    - date: 2026-12-20
    - revisit: 2027-03-20 (a date the architect proposed), or sooner when more than 20 research items are held at once (an observable count: seen at the read, or in the held-research list since the entry's date), or at once if a discard can remove anything other than one held research item (it then reopens as `fix`)
    - status: accepted

### 22.9 Not verified

- Whether known lines remove the friction that hiding was meant to remove: the tracker counts known lines, contested labels and reopenings per read.
- The red-team's current compact-pack size (see AC-A3-1).
- AR-001's surface rests on the key file of `specs/120` §12; the grant (`review`, `crates/delphi/tests/app_grants.toml`) and `delphi teach` were checked against `main` on 2026-12-20.
- Whether "accept: host-parity" for AR-001 holds once the app's `review` credential can be reached by anything other than a process running as the operator (the reach this entry assumes).
