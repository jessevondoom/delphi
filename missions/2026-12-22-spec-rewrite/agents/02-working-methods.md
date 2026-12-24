---
id: rewrite-working-methods
title: "How the architect, strategist and other roles work"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, agents]
---

# How the architect, strategist and other roles work

Every Delphi role has a charter (`agents/<role>/AGENT.md`) and a list of skills (`skills/<name>/SKILL.md`). This chapter holds the working rules in those files: what a charter may promise, how a role records what it got wrong, how the strategist gets from a problem to actions, and how the architect tests a design before defending it. It also says how the charters, the routing data and the reference documents are kept in agreement.

The operator meets these rules as text in a spec or a strategy: options, a premise check, a dated forecast. The roles read them in their charters and skills. The builder and the writer keep the files true.

The parts fit together like this:

- A charter promises only what the role can do.
- The strategist and the architect each have a method. Each method has a light check, and most of those checks only advise.
- When the operator corrects one of them, the role stages a note. The operator decides whether the note becomes a lesson.
- Tests and `delphi doctor` catch files that have drifted apart.

The manifest and skill formats are in "Roles, manifests and the registry". How a red-team finding is closed or accepted is in "Red-team reads and cross-family review".

Two marks are used below. A rule marked `(prompt-only)` is text a role follows; no code enforces it. A rule marked `(approved, not built)` is approved, and the code or text does not hold it yet.

## What a charter may promise

**METHOD-1. A charter promises only what its tools, scope and skills can do.** Where a role cannot act, its charter says plainly that it drafts and a person acts. The reason: when a manifest names a tool that does not exist, the model is told it holds something it does not. [124/1#3, 124/1#10, 124/1#21]

**METHOD-2. Every name in a manifest's `execute` list is a real name.** A real name is one that a tool, a daemon capability or a host pack grants, found in code. A host-only name is granted by a host's capability map and not by the daemon; it stays, and is marked as host-only. A name granted by nothing is removed, or replaced by the real tool that does the job, and the charter text that leaned on it is edited in the same change. [124/2#2, 124/1#20, 124/3#3]

**METHOD-3. The table of execute names is generated.** `docs/reference/execute-names.md` lists every name, the roles that hold it, and what grants it: daemon, host-only or nothing. A command writes it; nobody edits it by hand. [124/3#2]

**METHOD-4. `delphi lint` fails a manifest whose `execute` list holds an unknown name.** The known names are kept in one place, beside the host capability map. Adding a name needs the tool in the same change. The lint can only refuse. [124/3#4, 124/13#3]

**METHOD-5. Removing a name never grants anything.** Where a host pack expected `shell` or `fetch` only because of a name that nothing granted, that expectation goes too. [124/3#5, 124/13#3]

**METHOD-6. Skills and manifests agree about who may use a skill.** `delphi lint` checks that the roles in a skill's `authorized_agents` match the manifests. A disagreement is fixed by narrowing the skill, not by widening a manifest. A skill that no manifest lists is allowed only as an on-demand skill on a fixed allowlist, which holds four: `reading-labels`, `work-breakdown-structures`, `critical-path-sequencing` and `load-aware-scheduling`. `fact-validation` belongs to the validator only. [124/14#12, 124/18#6, review:g2-f23]

**METHOD-7. A new skill says when it is done.** Each new skill has a "Done when" section. For a built-in skill without one the check is a warning. Older skills are exempt by a list that only shrinks. [124/14#12, 124/18#6]

**METHOD-8. Each new or changed skill has a trigger test.** The test retrieves the skill from the task it was written for. [124/1#25, 124/15#7]

## What each role does and does not do

**METHOD-9. The charters hold these limits and duties.** (prompt-only, except where another rule names a check) [124/4#4, 124/4#5, 124/4#6, 124/4#7, 124/4#8, 124/4#9, 124/4#10, 124/4#11, 124/4#12, 124/4#13, 124/4#14, 124/4#15, 124/4#16, 124/4#17]

| Role | Rule |
| :-- | :-- |
| `messenger` | Only drafts external messages, to `missions/**/comms/**`. It never sends. When the operator asks for a send, the session the operator is in may do it with the host's own tools and the host's own prompt. Its charter marks `gh`, webhook and MCP-inspection duties as not available. [review:g2-c02] |
| `assistant` | Only reads and drafts, from what it is given or what the host's connectors return. It never sends, posts or changes a calendar; when the operator asks for one of these, the session the operator is in may do it in the same way. [review:g2-c02] Holds only duties it can do. For each action item, `transcript-action-extraction` requires the verbatim line and the speaker. Its two skills have "Done when" and "Pitfalls". |
| `administrator` | Does workspace administration only, with `inspect_system` and `propose_admin_action`. It does not sequence work, which belongs to the strategist (`roadmap-sequencing`), or break down tasks, which belongs to the orchestrator. It does not vote in a Council or break ties. [review:g2-c01] |
| `advocate` | Labels every finding "simulated, not observed". Each finding points at a screen or a snapshot. It has an accessibility skill, because reduce motion is a repository rule. Persona simulation and the cognitive walkthrough are one skill. |
| `validator` | Its charter and `fact-validation` use the words and modes of "The validator and the confidence ladder". It rewrites a claim to stand alone, and keeps to a search cap per fact. |
| `red-team` | Each finding carries a confidence (low, medium or high) beside its severity. The role has no shell and asks the builder to run code. A required cross-family review is a different actor: there, Delphi's own code runs the tests, not the reviewing model. [review:g2-c34] |
| `writer` | Regenerates `docs/reference/` and never edits it. Hands the checking of examples to a role with a shell. Outlines a report before drafting it. |
| `builder` | Its manifest, not only a skill, says that it never merges. |
| `investigator` | Does not hold a SWOT skill. Its `fast-triage` profile sets only its thinking budget; its tier and its turn limit are set separately. [review:g2-f26] |
| `orchestrator` | Its manifest defines the "Rule of 25". It is a light pass: no responsibility is removed without the operator's say. When no role fits a task, it offers to draft a bundle specialist under a shipped role, which is the way to add a craft (decided, not built). [review:g2-d05] |
| `scout` | Its pack states the host `fetch` capability correctly. |
| `architect` | Does no discovery; that is the scout's and the investigator's work. After a spec edit, `delphi specs compile` must be run. |
| `strategist` | Has the source ladder and a path to the scout, so a claim about the outside carries a source. |

The administrator, assistant and advocate also carry the source-ladder section that the other roles have. The role tests in `workspace.rs` cover them for tier, search default and workspace seed.

**METHOD-10. Some capabilities are left out on purpose.** Adding one needs what the table says. [124/11#2, 124/11#3, 124/11#4, 124/11#5, 124/11#6]

| Not available | Why |
| :-- | :-- |
| A shell for the red-team, to run what it reviews | It is a new capability. The operator decides, not an agent. |
| An automatic syntax or lint check on the builder's edits | It needs its own look at the write path, and probably its own spec. |
| Outbound tools for the messenger (`gh`, webhooks, MCP inspection) | They are a new authority surface. They need their own spec, with Red-tier cards. |
| A model grading the quality of a strategy | There is no evidence that it measures anything. The checks in this chapter are deterministic. |

## Learning from a correction

To **capture** is to stage a note for the operator's next `/retro`. The learning loop itself is in "Learning and teaching".

**METHOD-11. The strategist and the architect stage a note when they are corrected.** When the operator corrects one of them, or a Council overrules it, the role stages one note saying what was wrong. (prompt-only) [124/1#5, 124/1#24, 124/5#2, 124/5#3]

**METHOD-12. The note goes through the daemon's `note` tool, with `kind: pitfall`.** A note is at most 280 characters, three are kept per task, and none rises above trust level L3. A role that holds no staging tool, such as a Council seat without tools or a host worker, ends its answer with `Note to stage: …`. These charters do not name `propose_note`: it is a host tool offered only to the scout's and the investigator's workers, and tests refuse a strategist or architect charter that names it. [124/18#3]

**METHOD-13. A staged note becomes a lesson only when the operator ratifies it.** Captured notes are never ratified automatically. A staged note never loads as a lesson, as a heuristic or into the system prompt. Neither role can write to `lessons.md`, `context/heuristics.md` or any ratified file. A note is tainted by its sources. [124/2#6, 124/5#4, 124/5#6, 124/12#2, 124/13#4, 124/18#4]

**METHOD-14. A role may find its own unreviewed notes when it searches.** For about 30 days, a staged note can be shown to a later span of the same role, only as a search result labelled `unreviewed note by <role>`. A note touched by outside text stays out. Always-loaded instructions still need the operator's approval (METHOD-13). A wrong note may mislead one role for a while; the label and the expiry limit that. The charters say so. The provisional tier is described in "Agent memory". [124/18#4, review:g2-d24]

**METHOD-15. A forecast can be proved wrong.** Every forecast the strategist writes carries the label `forecast`, a date, and a tripwire: an observable that would show it wrong. `strategy_trace` reports a labelled forecast without a date or a tripwire as `TRACE-FOR-01`. [124/5#2, 124/18#5]

**METHOD-16. A person checks forecasts that are past their date.** `/retro` does not list them. Nothing records a forecast, and nothing lets the operator mark it held, failed or open. A listing would need a record format and a way for the operator to write to it, so it needs its own design. [124/18#5]

**METHOD-17. A recorded decision says what would reverse it.** Every decision the architect records carries a reversal trigger and, where one exists, the check that guards it. (prompt-only) [124/5#3]

## How the strategist works

### From diagnosis to actions

A strategy's **kernel** has three parts:

- the **diagnosis**: what is in the way, and why;
- the **guiding policy**: the approach chosen;
- the **coherent actions**: the steps that carry the policy out.

A **falsifier** is what would show the diagnosis wrong. The **trace** is the chain of links from action to policy to diagnosis. An **orphan action** has no policy. An **unfounded policy** has no diagnosis.

**METHOD-18. The strategist reasons from a diagnosis, through a guiding policy, to actions.** Two skills carry the method. Both authorize the strategist. [124/2#3, 124/1#22, 124/6#2]

| Skill | What it holds |
| :-- | :-- |
| `strategy-kernel` | Diagnosis, guiding policy and coherent actions on one page; a falsifier for the diagnosis; a bad-strategy checklist (goal lists, buzzwords, restating the obvious). |
| `strategy-cascade` | The choices from aspiration to management systems, then tactics, then actions. Each action has an owner, a measure and a "stop doing". |

**METHOD-19. `strategy_trace` checks the links and only advises.** It is a read-only tool, beside `check_alignment`. It reads a strategy document in a fixed layout and reports orphan actions, unfounded policies, policies with no action, and a diagnosis with no falsifier. It decides nothing, blocks nothing and makes no model call. It reads a path under the same guarded read as `check_alignment`. [124/2#4, 124/6#3, 124/13#2, 124/16#4]

**METHOD-20. The trace reads the fixed layout generously.** The two skills describe the layout. [124/6#6]

- A section heading may carry a number or more words. It may be level 3 under a heading outside the layout.
- An item line may follow a list marker, a number or a task box. It may write its references after the colon, separate its text with a dash, and write an id with leading zeros or a range of ids (`P1–P3`).
- A field counts only for the item it is written under.
- A line that starts with an id of its section and cannot be read is reported as `TRACE-DOC-02`. That is advice, like every trace finding.
- A `text` wrapped whole in one code fence is read inside the fence.
- A labelled forecast may be a numbered item, or a heading with a date or a colon. It may wrap onto the next line, and it keeps its `Tripwire:` across one blank line.

**METHOD-21. A roadmap milestone with no action in it is flagged.** `roadmap-sequencing` uses the trace for this. [124/6#4]

### Breadth

**METHOD-22. Three more skills widen the strategist's work.** [124/9#2]

| Skill | What it holds |
| :-- | :-- |
| `positioning-and-product-strategy` | Positioning from competitive alternatives, unique attributes, value and the best-fit customer, before messaging; brand architecture; a review from vision to strategy to roadmap that flags a roadmap that is only a list of features. |
| `advantage-analysis` | Sources of durable advantage, with evidence required for each; how the components evolve; eliminate, reduce, raise, create. |
| `scenario-and-premortem` | At least three scenarios, each with a dated tripwire, and a premortem on the chosen strategy. |

**METHOD-23. There is no SWOT skill.** `advantage-analysis` replaces `competitive-swot-analysis`, which is in no manifest, catalog or test. [124/9#2, 124/18#6, 124/15#8]

### Files and research

**METHOD-24. The strategist writes in three places only.** Its write scope is `missions/**/roadmap.md`, `missions/**/councils/**` and `missions/**/strategy/**`. Strategy files are drafts in the mission folder. The scope reaches no ratified file, no `specs/` and no code. It binds the seats Delphi runs: an edit outside it is refused there. In a host session the operator attends, the host's own permissions decide, because Delphi adds no stricter limit to the host. The skills say where a strategy file lives. [124/16#4, 124/16.2#3, review:g2-c36]

**METHOD-25. The strategist may ask for research and read it back.** It holds `request_research`, `research_status` and `research_result`, in a host and wherever the daemon offers them to a role. This is the least that gives it a source ladder it can use. Beyond the read tools, its worker holds these three and `record_finding`. [124/16#6, 124/16.2#2, review:g2-f24]

**METHOD-26. The strategist does not record research.** It holds none of `record_research`, `propose_kb_entry` and `record_session_summary`, and gains no fetch, search or write tool from METHOD-25. It hands facts to the scout, which records them. [124/16#6]

**METHOD-27. Research that comes back is untrusted data.** A strategy claim built on it names its source and is marked not validated. A result raises no one's trust. [124/16#6]

## How the architect works

### Options before a design

An **unconventional option** differs from the conventional design by a named method: inversion, removing a constraint, a TRIZ principle, morphological recombination or an analogy. The spec says how to test it.

**METHOD-28. The architect considers at least three options by default.** After the requirement is stated and before a design is chosen, the skill `divergent-options` asks for the three below. Each has one sentence on how it would be tested. (prompt-only) [124/1#23, 124/2#5, 124/7#2]

1. One conventional option.
2. One that removes a named constraint.
3. One by a named method: inversion, a TRIZ principle with the contradiction stated, morphological recombination, or an analogy from another field.

**METHOD-29. A spec records them under "Options considered".** The section sits beside "Simpler Alternative Considered" and does not replace it. The simpler-alternative rule stands: that section must survive review by the builder, the strategist and the red-team. [124/7#3, 124/1#23]

**METHOD-30. The lint flags a new spec without "Options considered".** It applies to a spec numbered above 124 with frontmatter `status: draft` or later. The finding is a warning and stays one. It is shown when the operator approves the spec, and approval is the real check: a heading never proved that options were weighed. The repository test does not fail on it (decided, not built; today that test fails on any such spec). Older specs are exempt. [124/7#4, review:g2-d23]

**METHOD-31. The checklist asks about an untested layer of abstraction.** The checklist in the skill's text tells the architect to flag an unconventional option that adds a layer of abstraction without a stated test, because over-building is this role's own known failure. No code checks it. (prompt-only) [124/7#6, review:g2-f25]

**METHOD-32. `oblique-strategies` stays for deadlocks.** It links to `divergent-options`. [124/7#5]

### Design rigor

**METHOD-33. Five skills support the architect's designs.** [124/8#2, 124/10#2]

| Skill | What it holds |
| :-- | :-- |
| `quality-scenarios` | A six-part scenario (source, stimulus, artifact, environment, response, measure); a utility tree that ranks the scenarios; a short list of sensitivity points (one attribute) and tradeoff points (several). |
| `adr-authoring` | The decision, its context, the options, the choice, the accepted drawbacks, a reversibility tag and a reversal trigger. |
| `fitness-functions` | For each invariant a spec states: the automated check that would fail when it erodes, and the role that owns the check. |
| `spec-premortem` | Before ratification, a list of how the design most likely fails. |
| `boundary-design` | Named bounded contexts, with a guard against applying the method to a small, data-shaped domain. |

`quality-scenarios` and `adr-authoring` authorize the architect and carry "Done when" and "Pitfalls".

### The premise check

Answering a finding by adding a guard keeps the premise unquestioned. One spec went through eight cross-family reads, each finding new P1s in one area, before anyone asked whether that area's premise held. The premise check asks early.

**METHOD-34. When the premise check runs.** (prompt-only) [124/20#5, 124/20.1#2, 124/20.1#3, 124/20.1#4]

- Before drafting a spec, a major design, or a revision that changes the design.
- Again when three review rounds in a row each find new P0 or P1 issues in the same design area.

**METHOD-35. What the premise check does.** [124/20.1#5, 124/20.1#6, 124/20.1#7, 124/20.1#8, 124/20.1#9]

1. Name the design's core assumptions and test each one. Does it buy real capability or real protection, or is it theater, given what the host or environment already lets the same actor do?
2. Write at least one genuinely different path, with its cost. Say what it changes and what it drops.
3. Say why the chosen path wins, or switch to the other.

Each assumption's verdict has a reason or evidence: an observation, a cited spec or a test. A bare label is never enough.

**METHOD-36. It is recorded even when nothing changes.** It goes in a "Premise check" subsection under "Options considered". It is in addition to the three options and the simpler alternative, never in place of either. [124/20.1#10]

**METHOD-37. The words have fixed meanings.** [124/20.1#12, 124/20.1#13, 124/20.1#14, 124/20.1#15]

| Term | Meaning |
| :-- | :-- |
| Round | One complete review of one revision by one reviewer of record: a cross-family read, a Council or a Panel. |
| New finding | A P0 or P1 not raised in substance by an earlier round on the same design. Restating an open finding is not new. |
| Same design area | The same mechanism, known by what it does, not by its section number or name. Renaming, renumbering, moving or splitting the text does not reset the count. If the reviewer and the architect disagree on whether two findings share an area, they share it. |

**METHOD-38. The hold covers only the affected area.** When three rounds trigger the check, the architect writes no revision that changes that design area until the check is done and recorded, unless the operator tells it to go on. This is written guidance, not a gate, so the operator's direct word lifts it. Editorial fixes, and fixes outside the area, proceed. The rule adds a hold and removes none; the Council's round and seat caps are unchanged. (prompt-only) [124/20.1#11, review:g2-c35]

**METHOD-39. A change of direction goes to the operator first.** If the check changes direction, the operator gets the design question before a revision is written. [124/20.1#11]

**METHOD-40. The P0 stop is separate and still holds.** If a third round finds new P0s in places earlier rounds did not touch, the architect stops adding guards. [124/20.1#11, 124/20.4#8]

**METHOD-41. `delphi check spec` warns when the premise check is missing.** It warns when a spec numbered 158 or above has "Options considered" without a "Premise check" subsection. It stays a warning and never becomes an error. It measures that the section exists, not the quality of the reasoning. [124/20.2#2, 124/20.6#2]

### The larger rethink

The premise check tests one design area. The larger rethink asks whether the spec, as scoped, is still the right answer to the project's goals. Its aim is adherence to the goals and quality, not a new design for every read. The rules in this section, METHOD-42 to METHOD-54, are (approved, not built) until their text is added to the `spec-authoring` skill. [review:g2-f22]

**METHOD-42. The larger rethink applies to specs and amendments only.** The read list, the finding ledger, its closure rule and the triggers never apply to pull requests. A pull request still merges on the operator's slice words or, ahead of time, on its number. No finding in the ledger, and no read of a later revision, holds back or reopens a merge. [124/21.4#3]

**METHOD-43. Reads are counted in one ordered list.** A read is a round, as defined in METHOD-37. The list holds the completed reads of one spec or amendment, across its revisions, in order of completion. Each read is keyed by revision and reviewer of record. [124/21.1#2, 124/21.1#3, 124/21.1#4, 124/21.1#5]

- A retry or duplicate with the same key is the same read.
- Parallel reads of one revision by different reviewers are separate reads.
- A Council counts as one read, whatever its rounds or seats.

**METHOD-44. The rethink fires at the first of two points.** [124/21.1#6, 124/21.1#7, 124/21.1#8]

- The first read numbered 4 or higher after which a P0 is open.
- The first read numbered 6 or higher after which any item is open.

**METHOD-45. Open items come from a ledger, not from the latest reviewer's report.** An item (P0, P1 or P2) is open from the read that raises it until a later read confirms it closed, or the operator agrees to its rejection or deferral. A reviewer who does not mention an item does not close it. A confirmation closes an item only if it reads a revision at or after the latest one that raised or carried the item, and no newer read shows the item still open. [124/21.1#9]

**METHOD-46. There is one larger rethink per count.** The first trigger uses up both thresholds, so a persistent finding never has to be argued again with new evidence. Later reads fall under the premise check's area trigger. If both triggers fire on the same read, one record covers both. A further rethink comes only on the operator's request or after a restart. [124/21.1#10, 124/21.2#6, 124/21.2#7]

**METHOD-47. A restart of the count needs the operator's explicit decision, tied to a material change of scope or premise.** A new revision number, title or label restarts nothing. Only the numbering starts again: open items, review gates and any trigger earned but not yet run carry forward. A carried trigger belongs to the old count and does not use up the new one's rethink. The status line records the old count, the new count and the reason, for example "reads 1-10 on revisions 1-6c; count restarted at revision 7 by the operator's words, a replacement premise". [124/21.1#11]

**METHOD-48. The orchestrator counts, and the architect checks.** The orchestrator runs the reads and keeps the read list and the ledger for each spec or amendment in its mission notes, as one Markdown table per spec. Mission notes are the one place it may write. [review:g2-c37] When a trigger fires, it tells the operator, and the architect in its brief: the read number, the trigger and the open items. The architect also checks the count when it revises, and runs the rethink if the trigger has fired, whether or not it was told. [124/21.1#12, 124/21.1#13, 124/21.1#14]

**METHOD-49. The rethink starts again from the goals.** The architect re-derives the problem from the project's goals: `README.md`, the operator's stated purpose and the spec's own objectives. It then asks whether this spec, as scoped, is still the right answer. Every core assumption gets a verdict with a reason or evidence. At least one alternative changes the spec's scope or the framing of the problem, not only a mechanism. [124/21.2#2]

**METHOD-50. Staying the course is an acceptable outcome.** It must be argued (why the goals are still served, and why the open items are fixable) and recorded. One paragraph may be enough. It changes no item's status and no review gate: an open P0 stays open, and the P0 stop still holds. [124/21.2#3, 124/21.5#3]

**METHOD-51. The architect never switches direction on its own.** A change of direction goes to the operator before any revision is written. This guards against thrashing. [124/21.2#4, 124/21.2#5, 124/21.2#8]

**METHOD-52. The architect considers asking the strategist.** The strategist can offer other strategies or a radical rethink. In a host it is a `delphi:strategist` subagent; inside Delphi, `request_specialist` (not built). [review:g2-c04] The architect records whether it asked, and why. The answer is advice and approves nothing. Asking is optional, because the operator said "should consider" and a mandatory seat would add a step to every trigger. [124/21.2#9, 124/21.5#5]

**METHOD-53. The record is a "Larger rethink" subsection under "Options considered".** [124/21.2#10, 124/21.2#11, 124/21.2#12, 124/21.2#13, 124/21.2#14, 124/21.2#15, 124/21.2#16, 124/21.2#17, 124/21.2#18]

| Field | Content |
| :-- | :-- |
| Trigger | `open P0 at read <n>` (n of 4 or more) or `open items at read <n>` (n of 6 or more), plus `§20 also` when both triggers fired |
| Reads | The count and the read ids |
| Goals re-derived | One paragraph |
| Assumptions | Each with a verdict and a reason or evidence |
| Alternative | What it changes and what it drops |
| Strategist consulted | Yes or no, and why |
| Outcome | Stay the course, or a proposed change of direction, with the operator's answer once given |
| Pattern | One sentence naming the mechanism that went wrong, or `none` |

**METHOD-54. `delphi check spec` warns when a "Larger rethink" lacks any of these fields.** It stays a warning. It measures that the fields exist, not the quality of the reasoning. [124/21.6#4, 124/21.9#4]

### Patterns that come back

These rules (METHOD-55 to METHOD-58) are also (approved, not built).

**METHOD-55. The architect records the pattern when a trigger fires.** After the area trigger or the larger-rethink trigger, it ends that task with one `record_finding`. The `role_note` reads `recurring pattern: <pattern>`, and the finding points at the spec's rethink record. An example of a pattern: "per-caller scopes inside a host session are theater". [124/21.3#2]

**METHOD-56. A pattern that returns becomes a staged note.** When the pattern matches one recorded for an earlier spec, the architect also stages one note as in METHOD-12: inside Delphi, the `note` tool with `kind: pitfall`; in a host, `Note to stage: <the sentence>`. The operator decides whether it becomes a lesson. Nothing ratifies it automatically. [124/21.3#3]

**METHOD-57. Two patterns match when they name the same mechanism.** The mechanism is known by what it does, not by its wording. A paraphrase matches. A pattern that sounds alike but concerns another mechanism does not. `Pattern: none` matches nothing and stages nothing. [124/21.3#3]

**METHOD-58. The architect reads earlier patterns before it checks a premise.** Every premise check and larger rethink starts with the architect's lessons, which are in its pack, and the earlier `recurring pattern:` findings for the area. The check names any that apply. [124/21.3#4]

**METHOD-59. All of this is advice.** Counts, triggers, rethink records, findings and staged notes approve, merge and block nothing. They change no review requirement and no Council round or seat cap. [124/21.4#2]

### Where the architect's text lives

A compact pack is the short form of a role's instructions that a host loads. It carries all of the architect's charter section 3 and no skill, and it has a size cap. So the full rules live in a skill. Budgets in general are in "Role packs, worker files and session hooks".

**METHOD-60. The premise check lives in full only in `skills/spec-authoring/SKILL.md`.** That skill has the step "Premise check first" before "Options considered", a section "When review rounds keep finding new issues" with the trigger, the bounded hold and the definitions, and a "Done when" that asks for each assumption's verdict with a reason and a genuinely different path. [124/20.4#6, 124/20.4#7, 124/20.4#8, 124/20.4#9, 124/20.7#7]

**METHOD-61. The architect's charter carries one line, the last bullet of section 3, word for word:** [124/20.7#3, 124/20.7#4, 124/20.7#5]

```text
- **Defending a premise nobody tested:** run `spec-authoring`'s premise check, and its larger rethink at `specs/124` §21's read counts, before drafting or revising.
```

The full text would have made the pack 22,275 bytes, over the cap of 21,517. To make room, the first bullet of section 3 reads "an architect will over-build, or solve a requirement that shouldn't exist." [124/20.7#3, 124/20.7#6]

**METHOD-98. Fixed strings cite the new rule ids once the old specs go.** A fixed string that cites a section of an old spec, such as the line in METHOD-61 (`specs/124` §21) or `§20 also` in METHOD-53, cites the matching rule id of this chapter instead: METHOD-42 to METHOD-54 for §21, METHOD-34 for §20. The change ships in the same release that replaces the old specs, because otherwise role files and tool answers would point at files that no longer exist. Until then the strings stay as written here. (decided, not built) [review:g2-c19]

**METHOD-62. The larger rethink's text also goes in `spec-authoring`, next to the premise check.** The architect's charter gains no second bullet; the line in METHOD-61 names it. (approved, not built) [124/20.7#8, 124/21#6]

**METHOD-63. The orchestrator's part stays in its own charter, within its pack bound.** The orchestrator does not hold `spec-authoring`, so a pointer to that skill would not be enough. Its compact base pack must stay at or under 27,556 bytes. If the new paragraph would pass that, the same pull request cuts at least as many bytes of verified non-rule text from the charter's compact-pack text, names each cut and shows that no rule is lost. If that cannot be done, the work stops and reports. It does not move the bound, and it does not add a skill to the manifest. (approved, not built) [124/20.7#9]

**METHOD-64. Pack caps do not move when the measured size changes.** Each change records the final generated byte count in the tracker and the commit message, and updates `MEASURED` with a comment saying why. The caps `PRE_A9` (architect, 21,517) and `ORCHESTRATOR_A9_BOUND` (27,556) stay as they are. The cap test reads only those two, so refreshing `MEASURED` cannot let a pack one byte over them pass. [124/20.7#11]

**METHOD-65. The architect must be able to reach the skill everywhere.** If it cannot, the operative text stays in the charter within the cap, with room made by cutting verified non-rule text, or the work stops. All four of these must hold on a freshly seeded workspace: [124/20.7#10]

- the compact `get_agent` pack lists `spec-authoring` in its skill index;
- the generated `delphi:architect` worker has `get_skill` on its tool list;
- `get_skill spec-authoring`, by section, returns the premise check and the larger rethink whole;
- a daemon seat of the architect has `spec-authoring` in its `skills` section.

## Sources and claims about the skills

**METHOD-66. The strategy and architecture skills may cite six works.** The operator ratified this list: [124/16#3]

- Rumelt, *Good Strategy/Bad Strategy*
- Lafley and Martin, *Playing to Win*
- Helmer, *7 Powers*
- Wardley, *Wardley Maps*
- Ford, Parsons and Kua, *Building Evolutionary Architectures*
- the SEI report *ATAM: Method for Architecture Evaluation* (CMU/SEI-2000-TR-004)

**METHOD-67. A work is confirmed before it is cited.** The list came from a model's general knowledge and is not validated. The scout therefore confirms each work's author, title, year and public address. A work it cannot confirm is dropped. [124/16#3, 124/16.1#4]

**METHOD-68. A skill cites a work only for a claim the work makes.** The builder must have read the claim in the work, or in a source the scout returned. Until then the skill says that its text came from secondary summaries. Citing changes nothing about trust. [124/6#5, 124/13#6, 124/16#3]

**METHOD-69. Nothing in the repository claims that these skills improve quality.** The report on what was and was not shown is `dev/train/spec124/EVIDENCE.md`, and a person reads it. The model arm was run once, on the cheapest tier, with cases the model drafted itself. [124/11#7, 124/15#9, 124/18#7]

## How a seat learns which skills it has

A **seat** is a role that the daemon itself runs. A host's pack lists a role's skills. This section gives a daemon seat the same list. Without it, a seat knew of a skill only when a charter or a task named it: on a small model, the architect wrote the three kinds of option in 0 of 3 runs unless told to load the skill, and in 3 of 3 when told.

**METHOD-70. A daemon seat's system prompt has a `skills` section after the role section.** It has one line for each of the role's `authorized_skills`, in the manifest's order: the skill's name, a colon, and its `description` as written in the skill. Then one sentence: "Read `skills/<name>/SKILL.md` with `read_file` when the task matches; a skill is advice and grants nothing." [124/17.1#2, 124/17.1#9, 124/17.2#2, 124/17.2#7]

**METHOD-71. A seat with no tools gets no skill list.** It cannot read a skill file. This covers a Council seat with stances, and `tools: none`. [124/17.2#3]

**METHOD-72. The list grants nothing.** Its lines are core text, with the same trust as the charter, and not content from outside. [124/17.2#6]

**METHOD-73. Seats have no `get_skill` tool, and charters do not name each skill.** The tool alone would be useless, because the seat would not know the names. Naming every skill in every charter does not scale to ten or more. [124/17.2#5]

**METHOD-74. The list's cost is measured.** The engine's prompt-size tests are measured again when the list changes the prompt. A pin that moves is changed in the same commit, with the numbers in the message, never silently. [124/17.2#4]

What a role is told when research comes back empty is in "Running a piece of research". [review:g2-f27]

## Keeping files that should agree in agreement

A role's facts are written in more than one file. The rules in this section, METHOD-78 to METHOD-93, are (approved, not built). They fix drift between those files. They add no capability, skill, path, execute name or turn budget to any role, and they change no validator or check output. [158/1#2, 158/1~Non-goals#2, 158/1~Non-goals#3]

### Routing matches the manifests

**METHOD-78. A role's routing class matches its manifest.** `default_tier` maps to a class: `fast` to `quick`, `workhorse` to `steady`, `frontier` to `deep`. The role's resolved `preferred` class in `crates/delphi-engine/src/model_classes.toml` must not be below the mapped class. It may be above it only when the role has `plan_making = true`, as the architect, strategist and red-team do. Anything else is drift. [158/1#3, 158/3.1#2, 158/3.1#3, 158/3.1#4, 158/3.1#5]

**METHOD-79. The rule is tested for every role in the registry.** The roles are read from `agents/*/AGENT.md`, never from a fixed count or a second hand-written list. A second list would drift exactly as the routing data did, and the drift came from having no check. The test also covers roles added later, and it fails naming the role. [158/3.1#2, 158/5#2, 158/8#7, 158/8#11, 158/8#12, 158/8#13]

**METHOD-80. Four roles have these values.** [158/3.1#6, 158/3.1#7, 158/3.1#8, 158/3.1#9, 158/3.1#10, 158/3.1#11, 158/2#4, 158/2#6, 158/2#7]

| Role | `floor` | `preferred` | Flags |
| :-- | :-- | :-- | :-- |
| `administrator` | `steady` | `steady` | none named |
| `advocate` | `steady` | `steady` | none named |
| `assistant` | `quick` | `quick` | `plan_following = true` |
| `investigator` | `quick` | `steady` | `plan_following = true` |

The rows for the administrator and the advocate change no selection. The scout (`fast`, `quick`) and the writer (`workhorse`, `steady`) already match. [158/2#5, 158/2#7, 158/2#8]

**METHOD-81. A class is only raised here, never lowered.** Any other role the rule flags gets only its `preferred` raised to the mapped class. Its floor and flags stay, and the pull request lists it. A fix that needs a floor or flag change, or drift above the mapped class on a role without `plan_making`, needs an amendment. [158/3.1#12]

**METHOD-82. The routing file's header states the order of precedence.** The order below, highest first, adds no new step. How a model is chosen is in "Choosing a model, and failing over". [158/3.1#13, 158/3.1#14, 158/3.1#15, 158/3.1#16, 158/3.1#17, 158/3.1#18]

1. **Host-first.** A role adopted in a host session runs on the host's model, and this file selects nothing there. It governs only work that Delphi dispatches itself.
2. **Operator overrides.** A workspace's `model-classes.toml` replaces the whole file, so that workspace sees none of these changes. A per-role model pin in `config.toml` wins over class rules, where one is defined.
3. **Floor.** It is never crossed. The emergency class is not dispatch.
4. **Plan flags.** A `plan_following` role may ratchet below `preferred`, down to its floor. A `plan_making` role does not ratchet.
5. **Ranking** within the class, in the existing order, with cost as an input only. There is no preference for wide models.

**METHOD-83. Classes are not derived from the manifests at load.** Workspace overrides, floors and plan flags all key on the routing rows. Removing the rows would be a redesign of the selector, with its own migration of homes. That belongs to a later spec if the test keeps finding drift. [158/8#8, 158/8#9, 158/8#10]

### The administrator writes nothing

**METHOD-84. The administrator's write scope is empty: `write: []`.** Roadmaps belong to the strategist and Councils to the orchestrator, and the administrator changes nothing itself, so the honest scope is empty. A later need for a write path comes back as an amendment. [158/2#9, 158/3.2#2, 158/3.2#3, 158/3.2#4, 158/5#8]

**METHOD-85. No extra approval is asked for this change.** [158/3.2#5, 158/3.2#6, 158/3.2#7, 158/3.2#8, 158/3.2#9]

- In the core repository, merging it through `delphi merge` on the operator's words is the ratification.
- In an installed home, the release that ships it ratifies it when the operator runs `delphi update` (`ratified_by: release`, bound to the shipped bytes).
- A seat's unmerged edit to the manifest stays a draft, and the approved copy is used.
- A home whose administrator manifest was customized keeps it, and the update writes no record for it.
- With `delphi update --review`, or any pending update gate, the previous approved copy is served until the gate is answered. Only an approval activates the new manifest. A denial or an expiry leaves the approved manifest and its lock record unchanged.

**METHOD-86. The packs and the pull request show the change.** The administrator's compact and full packs are built from the ratified file and show `write: []`, and their `pack_hash` changes. The worker files and the catalog are regenerated. The pull request states the diff, the old and new hashes, and the pack cost. [158/3.2#10, 158/3.2#13, 158/3.2#14, 158/3.2#15]

### Documents tell the truth

**METHOD-87. The catalog does not claim a skill that no manifest grants.** `skills/CATALOG.md` does not say that `load-aware-scheduling` is authorized on the orchestrator, builder and investigator. The skill stays available on demand (METHOD-6), no role gets it permanently, and no manifest changes: granting a skill to three roles, each needing ratification, is not the way to fix a false sentence. [158/3.2#11, 158/5#7, review:g2-c33]

**METHOD-88. The model documents name only what exists.** `context/model-capabilities.md` and `context/model-selection-evidence.md` do not refer to missing scripts or show the superseded downscale arrow. The evidence file has a next review date and records what was checked again. [158/3.2#12]

**METHOD-89. A hygiene fix confirms its premise first.** Each change checks its premises at its own base. If a premise fails, its item is dropped and the pull request says so. [158/2#13]

### Roles that were retired

**METHOD-90. The built-in registry keeps a list of retired role IDs.** Each entry has the replacement and the release that retired it. The first entry is `integrator`, replaced by `messenger`. A retired ID is reserved: a custom, team or bundle manifest may not take it. This is a check on files a home may hold, not a way to define a role of one's own; Delphi offers none, and a craft is added as a bundle specialist under a shipped role. [158/3.3#2, review:g2-d05]

**METHOD-91. `delphi doctor` reports retired roles, read-only.** For each role manifest the home holds or has ratified whose ID is retired, it reports the ID, the replacement, and where the file or lock entry is. It writes, moves and deletes nothing. What it calls each case depends on where the manifest came from: [158/1#5, 158/3.3#2, 158/3.3#4]

| What the home holds | Reported as |
| :-- | :-- |
| A manifest whose `local/ratified.lock` entry says `ratified_by: release` and whose hash matches its current bytes | A retired role |
| A custom, team or bundle manifest with a retired ID | A reserved-ID conflict, never a retirement |
| A stale release lock entry beside a different current file | A stale lock entry; the file is classified on its own provenance |
| A lock entry with no manifest file | A missing manifest, never a retirement |

**METHOD-92. "Not bundled" never means retired.** Custom, team, core and bundle-supplied roles are not bundled either. A home role that is neither bundled nor retired gets no warning. [158/3.3#3, 158/3.3#5, 158/5#9, 158/5#10]

**METHOD-93. Nothing removes a retired manifest automatically.** There is no `--fix`, and `delphi update` removes none, because a removal path would be a change of authority. The operator removes it by hand, or the administrator proposes it on a card the operator approves (`propose_admin_action`). Until then `delphi_roster` keeps showing what the home holds. [158/3.3#6, 158/3.3#7, 158/3.3#8, 158/5#11, 158/1~Non-goals#5]

### Contracts for later work

Neither change in this section is approved. They are written down so that a later spec starts from them.

**METHOD-94. Unifying `fact_check::cluster_origins` with `corroboration::support` needs its own spec and red-team read.** The spec must state which verdict changes are allowed, before and after, with a table of fixtures. The expected direction is only from corroborated to weaker, as mirrors collapse into one origin. It must also state what may cross the validator's blind boundary, and test that no source text or `verify_source` path reaches the validator. [158/7#2, 158/7#3, 158/7#4, 158/7#5, 158/7#6]

**METHOD-95. A `fix_hint` on check refusals needs its own spec.** The hint is optional text owned by the check, bounded in length, with no excerpt of the checked input. Pass or fail does not change, old readers keep working, and it is tested on every text kind. [158/7#2, 158/7#7, 158/7#8, 158/7#9, 158/7#10, 158/7#11]

**METHOD-96. These are capability or policy changes, not drift, and are deferred:** the writer's `spec-driven-build` grant; the red-team's and strategist's turn budgets; trimming the architect's skills; coverage of `app/` by `tui-design` and `accessibility-audit`; `plan_making` for the orchestrator; the writer's floor; and a preference for wide models. The last also lacks evidence: "wide" needs measured retrieval records, which few candidates have, and it would add a ranking step. [158/7#12, 158/1~Non-goals#4, 158/5#3, 158/5#5, 158/5#6]

## What none of this may do

**METHOD-97. Skills, checks and tools in this chapter are advice.** None adds a path that acts outside the sandbox, approves its own action or raises trust. Nothing a skill or `strategy_trace` says authorizes anything. [124/13#2]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| In the release that replaces the old specs, no fixed string in a role file, skill or tool answer cites an old spec section. [review:g2-c19] | METHOD-98 |
| A note touched by outside text is not returned by the role's own search; an untainted one is, with its label, and not after its expiry. [review:g2-d24] | METHOD-14 |
| The generated table lists every `execute` name. The lint fails a manifest with an unknown name and passes on `main`. [124/15#2] | METHOD-2, METHOD-3, METHOD-4 |
| For each role in METHOD-9, a test or a catalog check holds the changed text. The administrator, assistant and advocate are in the `workspace.rs` tests. `cargo test -p delphi --test docs` passes after regeneration. [124/15#3] | METHOD-9 |
| A scripted correction stages a note for each role. No note loads as a lesson, a heuristic or system-prompt text without ratification, and an untainted one may be retrieved with its label. [124/15#4, 124/18#4] | METHOD-11, METHOD-13, METHOD-14 |
| A forecast without a date or tripwire is flagged. [124/15#4] | METHOD-15 |
| `strategy_trace` fails a planted orphan action, an unfounded policy and a diagnosis with no falsifier, and passes a clean trace, with no model call. [124/15#5] | METHOD-19 |
| A new spec without "Options considered" produces the lint finding as a warning, the approval step shows it, and no repository test fails on it. `spec-authoring`'s example carries three options. [124/15#6, review:g2-d23] | METHOD-28, METHOD-29, METHOD-30 |
| Each new skill has frontmatter that validates against `schemas/`, a trigger test, "Done when" and "Pitfalls". [124/15#7] | METHOD-7, METHOD-8, METHOD-22, METHOD-33 |
| `competitive-swot-analysis` is in no manifest, catalog or test. [124/15#8] | METHOD-23 |
| The evidence report exists and says what was and was not shown. [124/15#9] | METHOD-69 |
| A strategist worker's tool list holds exactly the three research tools and `record_finding` beyond the read tools, and no other role's list changes. [124/16.2#2, review:g2-f24] | METHOD-25, METHOD-26 |
| The strategist's write scope is the three paths, and an edit outside them by a seat Delphi runs is refused. [124/16.2#3, review:g2-c36] | METHOD-24 |
| Every work cited in a skill is on the list and was confirmed by a scout result recorded in the pull request. A skill that cites none keeps the secondary-sources statement. [124/16.2#4] | METHOD-66, METHOD-67, METHOD-68 |
| An architect seat has a `skills` section with exactly its `authorized_skills`, in order, each with the skill's own description. Another role's seat has its own. A toolless seat has none. Content cannot close or forge the section, by the same nonce rule as the other sections. The tag-list test passes. [124/17.3#4] | METHOD-70, METHOD-71 |
| The `options-considered` case is run again with the skill list: three runs, the cheapest model, at most 250,000 tokens in total. The result is reported as it is, with how few runs there were. No change in behaviour is claimed unless those runs show it. [124/17.3#5] | METHOD-69, METHOD-70 |
| The architect's charter section 3 holds the one line word for word and none of the longer text. `spec-authoring` holds the premise check word for word. The compact pack holds the line, and `no_compact_pack_grew_with_the_a9_compaction` passes. [124/20.7#10] | METHOD-60, METHOD-61, METHOD-64 |
| A text golden shows that the skill section carries the trigger, the bounded hold and the definitions word for word. [124/20.3#4] | METHOD-34, METHOD-37, METHOD-38, METHOD-60 |
| On a freshly seeded workspace, the pack, the worker, `get_skill` and a daemon seat all reach the skill text. [124/20.7#10] | METHOD-65 |
| `spec_check::tests::premise_check_warning`: warns for a spec numbered 158 or above without the subsection; silent for 157 or below and for a spec that has it; never fails the check; leaves the missing-section result of METHOD-30 unchanged. [124/20.3#5] | METHOD-41 |
| A human reviewer applies the built premise-check text to three cases. (1) Three rounds with new P1s on one mechanism, one under a renamed section: a design change there is held, while an editorial fix inside it and a fix elsewhere proceed. (2) New P1s in three different areas: no trigger. (3) A third round with new P0s in untouched places: the P0 stop applies. The reviewer also checks one recorded premise check for a reason per assumption, and for what the other path changes and drops. The outcome is in the tracker. [124/20.3#6] | METHOD-34, METHOD-35, METHOD-37, METHOD-38, METHOD-40 |
| The next spec the architect drafts carries a "Premise check" with at least one assumption judged and one different path. [124/20.5#2] | METHOD-35, METHOD-36 |
| The larger-rethink text is word for word in the skill and absent from the architect's charter. The orchestrator's charter carries its part within the bound. Worker files, packs and the catalog are regenerated. [124/20.7#10, 124/21.6#3] | METHOD-62, METHOD-63 |
| `spec_check::tests::larger_rethink_fields` warns when a field is missing, and only warns. [124/21.6#4] | METHOD-53, METHOD-54 |
| A human reviewer walks the histories H1 to H8 below on the built text. For each read, the tracker records the expected count, the open items, any trigger and the gate outcome. [124/21.6#5] | METHOD-43 to METHOD-50 |
| In the walkthrough, one case ends with a `record_finding` whose `role_note` begins `recurring pattern:` and points at the record. The same pattern in other words for another spec yields a staged note. A similar-sounding pattern about another mechanism, and `Pattern: none`, yield none. [124/21.6#6] | METHOD-55, METHOD-56, METHOD-57 |
| After release, the tracker notes the first live trigger: the spec, the read, the outcome and whether the strategist was asked. It also counts larger rethinks per spec and after a restart, and notes whether each changed the decision. That they are rare, and that the counts catch premise trouble earlier, are hypotheses from one case. [124/21.8#4, 124/21.9#2, 124/21.5#2] | METHOD-44, METHOD-46 |
| `cargo test -p delphi-engine model_classes`: every registry role satisfies the rule, or the test fails naming the role. [158/6#4] | METHOD-78, METHOD-79 |
| With one model per class as candidates, the real selection function picks each role's `preferred` class. [158/6#5] | METHOD-78, METHOD-80 |
| With the preferred class removed, selection never crosses the floor. A workspace `model-classes.toml` cancels the built-in changes. A plan-following role ratchets only to its floor. [158/6#6] | METHOD-82 |
| With the ratified administrator manifest, writes to `missions/x/roadmap.md`, `missions/x/councils/a.md` and `missions/x/admin/a.md` are refused. [158/6#7] | METHOD-84 |
| An update leaves a customized administrator manifest as it was, with no new record. While `--review` is pending, and after a denial or expiry, the old copy and its lock record are unchanged. After an approval, the narrowed manifest is served with a matching `ratified_by: release` entry. [158/6#8] | METHOD-85 |
| In a home from the previous release, an update serves the narrowed manifest as approved with no card. A seat's unmerged edit to it is still a draft. [158/6#10] | METHOD-85 |
| The administrator's packs show `write: []` with a new `pack_hash`, and worker files and docs show no drift. [158/6#11] | METHOD-86 |
| `delphi lint` passes with no skill-reference error. [158/6#12] | METHOD-6, METHOD-87 |
| `cargo test -p delphi doctor`: a home holding a release-ratified `integrator` gets one report naming `messenger`; a custom `integrator` is a reserved-ID conflict; a stale release lock entry beside a custom file is reported as stale and the file as a conflict; a lock entry with no file is a missing manifest. [158/6#9, 158/6#13] | METHOD-90, METHOD-91 |
| A home with a custom role and a bundle role gets no retirement report, and both files are unchanged. [158/6#14] | METHOD-92 |
| `doctor` writes nothing: the home's file hashes are equal before and after. [158/6#15] | METHOD-91 |

The walkthrough histories for the larger rethink: [124/21.6#5]

| Case | History | Expected |
| :-- | :-- | :-- |
| H1, late first P0 | Reads 1 to 4 raise only P1s, each closed by the next read. Read 5 raises a P0. | Fires at read 5. The P0 is open and the P0 stop holds. |
| H2, omitted P0 | Read 2 raises a P0. Reads 3 and 4, by another reviewer, do not mention it. | The P0 is still open, so it fires at read 4. |
| H3, persistent P0 | H2 continues. The rethink at read 4 stays the course, and the P0 is still open at reads 5 and 6. | No second larger rethink. The P0 stop holds. |
| H4, duplicate and parallel | Revision 3 is read by X, by X again as a retry, and in parallel by Y. | Two reads, X and Y, in order of completion. |
| H5, restart | First, a relabelled "new design" without the operator's decision. Then the operator's explicit restart for a changed premise. | The first continues the numbering. The second starts at 1; the open P0 and an earned but unrun trigger carry forward, and the status line records both counts and the reason. |
| H6, stay the course with an open P0 | The rethink stays the course. | The ledger is unchanged, the P0 stop holds, and approval stays blocked by the existing gates. |
| H7, both triggers on one read | The area trigger and the larger-rethink trigger fire together. | One record, with `§20 also` in Trigger. |
| H8, no P0 at read 6 | Only a P2, or only a P1, is open at read 6. | The larger rethink fires. No gate changes, and the P0 stop is not engaged. |
