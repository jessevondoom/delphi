---
id: rewrite-approving-a-spec
title: "Writing and approving a spec"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, specs-and-review]
---

# Writing and approving a spec

A **spec** is the written contract for a piece of software: what it must do, how that will be proved, and what is still undecided. The architect writes it, reviewers attack it, the operator approves it, and the builder builds it one slice at a time. This chapter covers that path: how a spec is written, what a slice owes the spec, what happens when code and spec disagree, and what counts as evidence of review before approval.

Terms used throughout:

- **Criterion**: a numbered, testable statement in the spec, such as `AC-1`.
- **Slice**: a part of the spec that is built and shown to work on its own. It closes named criteria.
- **Family**: a model's training lineage. It is not the vendor, the CLI or the model string.
- **Review hash**: a hash of the spec's text without its approval and review notes. It ties a review to the exact text that was read.
- **Record**: a committed file that shows a review happened, who sat, and what they found.
- **Seat**: one model run that fills one role in a review.

Approval has two parts. Evidence of review is necessary. The operator's decision is what approves.

**What is in force.** The writing rules, the build contract and the drift rule are in the skills, the role files and the charter. The cross-family evidence rule is approved, but its verifier, its review tool and its host instruction are not built. Rules marked `(approved, not built)` describe that target. Rules marked `(draft, not approved)` are proposals. Rules marked `(decided, not built)` are settled and wait for the tools. Rules marked `(decided, waits for the charter change)` hold only once the operator ratifies the new charter text.

Neighbouring chapters: when work needs a spec at all is in "The spec gate and the current set". How a red-team read runs, and how findings are answered, is in "Red-team reads and cross-family review". Merging is in "Merging to main".

## The chapter is the unit

- **APPR-85. A chapter is what is approved, cited, claimed and built against.** Each chapter has a short, readable chapter id. The commit trailer, the build claims and the compile name that id. Every edit to an adopted chapter is made in place and reviewed as a change to that chapter, under the review rule of APPR-30. An amendment is an ordinary pull request edit: there is no separate approve step and no staged amendment `[review:g2-d19, review:g2-c29]`. This keeps approval with the operator, because no edit to a chapter escapes the rule. `(decided, not built)` `[review:g5-d01]`
- **APPR-86. The tools change first.** The approval checks, the commit trailer, the compile and the build claims all look for a numbered spec file today. Until they accept chapters, the numbered specs stay in force, and the rules here that name spec numbers apply to them. Then the numbers retire in one step. `(decided, not built)` `[review:g5-d01]`

## Writing a spec

A spec starts from the skeleton, `skills/spec-authoring/templates/spec-skeleton.md`. The structure lives in the template because a template is followed more reliably than skill prose.

- **APPR-1.** The architect starts from the skeleton with `status: draft`. An agent never marks a spec `approved`. `[133/2.3#8, 133/1#7, 133/5#6, 134/2.3#2]`
- **APPR-2.** The skeleton keeps every section `delphi check spec` looks for: Scope, Simpler Alternative Considered, and Verification Plan. It also holds the parts below. `[133/2.2#1, 133/2.2#2, 133/2.2#3, 133/2.2#4, 133/2.2#5, 133/2.2#6, 133/2.2#7, 133/2.2#8]`

| Part | What it holds |
| :-- | :-- |
| `reviewed_by: []` (frontmatter) | The reviews the spec cites. The skeleton's form is `[council:<id>, panel:<id>]`; each id resolves to a record committed under `missions/*/councils/`. It is to show a review by another family too (APPR-87). |
| Authority | Only when the spec touches authority, trust, a gate or a sandbox: what the change may and may not do, and the test that proves each limit. |
| Slices | A table: `Slice \| Criteria closed \| Files \| Lines (est.) \| Depends on \| Blocked by`. S0 is the spec itself, or a spike (APPR-5). |
| Verification Plan | Maps each criterion number to its test. |
| What is not verified | The claims the spec makes that no one has observed. |
| Decisions for the operator | A table: `OD \| Question \| Recommendation \| Reversible? (operator decides) \| Blocks`. It takes the place of "Open Questions". |

- **APPR-3. Size is guidance, not a rule.** A slice closes named criteria, is observable by a test, and is about 300 changed lines or fewer. A spec past about 8 slices is split into a new spec. The number of amendments is no reason to split: a chapter is edited in place. Either may be exceeded when the spec says why. The numbers are guesses from earlier specs, not measured against outcomes, which is why they are only guidance. `[133/2.3#1, 133/2.3#2, 133/2.3#3, 133/7#3, review:g5-d01]`
- **APPR-4. Tiny change.** A spec for about 100 changed lines or fewer, with 3 criteria or fewer, may leave out the Slices table. It may leave out the Decisions table only when no open item touches authority, an interface or something irreversible. It says so in one line. `[133/2.3#4]`
- **APPR-5. Unknowns first.** A premise nobody has observed gets slice S0: a spike, with a kill criterion written into the spec before the spike runs. No other slice starts until the spike's result is written into the spec. `[133/2.3#5]`
- **APPR-6. The operator decides what is reversible.** The architect proposes; the operator decides. Only a decision the operator marked reversible may take its recommendation by default, and the default is recorded in the tracker. `[133/2.3#6, 133/3#2]`
- **APPR-7. Some decisions block.** A decision that changes an acceptance criterion, an interface, a data shape or authority blocks the slices it names until the operator answers. `[133/2.3#6]`
- **APPR-8.** The skeleton and these authoring rules are not applied retroactively to specs that existed before them. `[133/1.1#5]`
- **APPR-9.** A spec with an Authority section also gets the `spec-premortem` skill before approval. `[133/2.3#7]`

### The deferred check on structure

- **APPR-10.** No code checks that criteria are numbered, that each maps to a slice, or that blocking decisions are answered. A later spec is to extend `delphi check spec`, run from `delphi lint`, to do so (old label: recommendation R4 of the audit). It was deferred because a check written before the template had been used would encode a shape nobody had tried. `(deferred, not built)` `[133/1.1#2, 133/1.3#6, 133/8#3]`
- **APPR-11. When the structure is looked at.** One check, of how well the form of a chapter works and which of its rules to enforce in code, is set after the first three chapters have been built against. Row R4 of the single tracker table, which holds the check of the numbered-spec skeleton, is closed as dropped, with its reason: that form is going away. `[133/2.4#1, 133/10#4, review:g5-d07]`

## Building a slice

The **build contract** in `skills/spec-driven-build/SKILL.md` gives a slice a written contract before code and a checkable record after it.

- **APPR-14. Contract before code.** Before writing code, the builder writes down the criteria the slice closes, by number, and for each the test or check that will show it. A criterion with no possible test is a spec defect: report it, and do not invent a test that proves something else. `[133/2.1#1, 133/2.1#2, 133/2.1#3]`
- **APPR-15. Name the criterion in the test.** Put `specs/NNN AC-n` in the test's name, doc comment or assertion message, so a reader can find the test from the spec. `[133/2.1#4]`
- **APPR-16. Build only this slice.** A good idea outside it goes to a follow-up list in the pull request, not into the diff. This rule is part of the contract, rather than a separate skill for the builder (old label: `scope-creep-detection`), so that no manifest widens. `[133/2.1#5, 133/1.1#4, 133/8#4]`
- **APPR-17. Done means every criterion has a row.** The pull request carries the table and two lists below, as `skills/git-pr-packaging/SKILL.md` step 5 says. A slice is not done while one of its criteria has no row. A result is never "pass" for a test that was not run. `[133/2.1#6, 133/2.1#7, 133/2.1.1#1, 133/2.1.1#2]`

```
| Criterion | Test or check | Result |
| AC-1 | `crate::module::test_name` | pass / fail / not run / not run live / not verified |
Deviations: none, or each one (specs/134 / GOVERNANCE §1.4)
Follow-ups: ideas outside this slice
```

- **APPR-18. Record the slice's state.** A new slice is recorded in its own file, `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`, in the pull request that changes its state. The file has frontmatter `state`, `date`, and optional `pr` and `title`, then prose; its schema is `schemas/tracker-slice.schema.json`. Slices recorded earlier keep their rows in `missions/2026-10-23-foundational-design/spec-tracker.md` until migrated. Find such a row by search and change only those lines; never read the whole file into context, because it is over 1,200 lines. `delphi forge tracker [--spec <spec>]` prints both as one table, and the file wins when a slice is in both. The rest is in "Claims, preflight, finish and the tracker". `[133/2.1.2#1, 133/2.1.2#2, 133/10#4]`

## When the code and the spec disagree

**Drift** is any difference between the implementation and its spec. The default is to stop. The builder does not judge whether a departure is harmless, because its blind spot is tunnel vision. A closed list exists because stopping for every departure would stop a build for a typo.

- **APPR-19. Stop.** When implementation and spec diverge, the agent stops and requests a spec amendment instead of silently working around the spec in code. This includes a spec that changes while the agent works, two specs that disagree, and a spec that is wrong or silent. `(prompt-only)` `[134/2.1#1, 134/2.1#4, 134/2.1#5, 134/2.4#2, 134/1.3#6]`
- **APPR-20. The closed list.** Only a typo, a wording slip, or a stale path, pointer or file name proceeds, and only when it changes no criterion, interface, data shape, behaviour or authority. Each is listed under **Deviations** in the pull request, for the architect to amend. `(prompt-only)` `[134/2.1#5, 134/2.4#2, 134/3#3]`
- **APPR-21. Who routes the list.** The orchestrator routes the Deviations list to the architect. In a host session, the operator does. `[134/2.1#6]`
- **APPR-22. The builder never writes, rewords or approves a spec, and never weakens a test or a guard to make the work fit.** The limit on editing specs is mitigated, not closed: the builder's write scope (`@worktree/**`) includes a worktree's `specs/`, and nothing in this rule stops a commit there. The builder also has no path through the daemon to commit a spec: the session the operator is in commits the architect's exact text, as "What a role's worker may read and write" says. `(prompt-only)` `[134/2.2#2, 134/2.4#2, 134/3#3, 134/7#5, review:g5-f06, review:g2-d18]`
- **APPR-23. The stop signal.** The signal is the handoff field `spec_drift_detected`. No code reads it, so the builder also states the stop in its report. The orchestrator's designed routing of a drift halt is unchanged (old label: no change to `specs/001` or `specs/003`). `[134/2.2#2, 134/1.1#2, 134/1.1#3, 134/8#5]`
- **APPR-24. Corrections for the spec.** The builder's report ends with this section: each place the text was wrong or silent, for the architect. `[134/2.2#2]`
- **APPR-25. A follow-up check.** A merge-time check that flags a pull request whose builder-authored commits touch `specs/**` is to be specified when the first Deviations list shows a builder edit to a spec, or with the structure check of APPR-10, whichever comes first. It would change a gate file. `(not specified, not built)` `[134/7#5]`
- **APPR-26.** `context/invariant-enforcement.md` lists the drift rule, with its closed list, as Prompt-only. It lists "An approved software spec cites its review (`reviewed_by`)" as partly enforced: `delphi lint` checks that each cited review resolves and counts, while citing one at all is Prompt-only. The drift amendment (`specs/134`) added no code: nothing reads `spec_drift_detected` after it either, and it named the deferred check of APPR-10 (`specs/133` §2.4) as where `reviewed_by` may become mechanical. `[134/2.5#2, 134/7#2, 134/1.1#2]`

## What the charter and the lint require today

- **APPR-27. A review is on the record.** Under `GOVERNANCE.md` §1.3, a software spec numbered above 134 cites its review. Either `reviewed_by` names a Council or a witnessed Panel whose record is committed, or the status line quotes the operator's own waiver. An approved software spec with neither is not approved. The waiver remains because approval is the operator's, and it is quoted so that it is visible. Older specs are not reopened. The charter is to state the review rule of APPR-30 for new specs instead `(decided, waits for the charter change)`. Until the operator ratifies that text, the charter's present text, given here, holds. `[134/2.1#2, 134/2.1#3, 134/3#4, 134/1.1#4, 134/8#4, review:g5-c04]`
- **APPR-28. Citing a review.** The author asks for a Council or a witnessed Panel with strategist and red-team seats, cites it as `council:<id>` or `panel:<id>`, and commits its record under `missions/<mission>/councils/` with the spec. Council ids such as `t_0001` restart in every session, and the lint maps an id to one record, so two records with the same id would shadow each other. Before citing, search `missions/*/councils/` for the same `council_id`. If one is there, the citation is ambiguous: stop and ask instead of citing. `[133/2.3#7, 133/7#4, 134/2.3#2]`
- **APPR-29. Never cite a review that did not happen.** The lint checks the reviews a spec cites, not that it cites one. The operator's waiver in the status line is free text that nothing checks. It is given in the operator's own turn, and an agent never writes one. `[133/2.3#7, 134/2.3#2, 134/1.1#2, 134/7#6, 134/2.1#6]`
- **APPR-87. The skeleton and the skill state the same rule.** The spec skeleton and the `spec-authoring` skill state the review rule for new specs: a review by another model family or a full Council; a Panel or a waiver only by the operator's words. Both still describe the older rule of APPR-28. `(decided, not built)` `[review:g5-c04]`
- **APPR-90. A missing citation shows before the merge.** `delphi lint`, the ordinary pre-commit check, reports a newly approved spec that cites neither a review nor the operator's written waiver, so that it never comes as a surprise at the merge. It accepts any review that the rules in force accept. This chapter holds the list of accepted reviews and waivers. `(decided, not built)` `[review:g3-d12]`

## The cross-family evidence rule

The operator's rule is a red-team review by a different family at a minimum, a full Council in its place, a Panel whenever the operator accepts one, and a waiver whenever the operator says so. It is to be hard: checked in code, not only stated in prose. Prose alone was broken by five approvals in a row.

- **APPR-30. The rule.** A spec numbered above 153, every adopted chapter, and every later edit to either, amendments included, is approved only with one of four kinds of evidence. `(approved, not built)` `[153/1#2, 153/1#3, 153/1#5, 153/1#6, 153/1#7, 153/1#8, 153/1#9, 153/1.3#2, review:g5-d01, review:g5-d02, review:g5-d03, review:g5-d04]`

| Kind | What it is | When it may be used |
| :-- | :-- | :-- |
| `red-team` | A `red-team` read by a family other than the author's, recorded by the daemon | Always; this is the minimum. When the asking family is not verified, the operator's approval accepts it (APPR-54) |
| `council` | A full Council (APPR-49) | Always; takes the place of the red-team read |
| `panel` | A Panel, with the operator's own words approving the substitution | Whenever the operator says so. Delphi suggests another family first, and the record says it was a Panel and not an independent review |
| `waiver` | The operator's own words waiving review, quoted | Always; needs no reason and no unavailability |

- **APPR-31. Hard means code.** The rule is a check that fails `delphi lint`, which CI runs, and a verifier run from the base branch. Every surface a host reads reports the result. `(approved, not built)` `[153/1#10]`
- **APPR-32. Evidence approves nothing.** Approval stays the operator's. Evidence of review is necessary, never sufficient. `[153/1.2#2]`
- **APPR-33. Who writes approval.** No agent on its own writes `approved_by:`, a waiver, a Panel approval quote or a status flip. These are written only by the session whose turn holds the operator's words. A subagent drafts around them. `[153/1.2#3, 153/3.4#4, 153/5#3]`
- **APPR-34. What is not judged.** Drafts and specs numbered 153 and below are not judged or reopened. Specs under `specs/external/<project>/` are not judged until a named follow-on, 153-A1, covers them. Specs 148 to 152 were approved without a recorded review or a quoted waiver; they are listed in the charter pull request (APPR-72), and the operator may waive retroactively in one sentence. `[153/1.2#5, 153/1.2#6, 153/6#7, 153/11#5, 153/11#10]`
- **APPR-35. The follow-on.** 153-A1 is to add an `amendments:` ledger, review of amendments to specs of 153 and below (from a `since: git:<sha>` baseline), detection of amendments in `delphi merge`, and judging of external specs with a closed allow-list of older paths in gated source. `(deferred, not built)` `[153/1.2#6]`
- **APPR-36. What these checks are.** Every check here reads committed files. It makes a missing or mismatched review visible and refuses it on every surface Delphi controls. It is not a boundary against a process with the operator's own OS privileges, which can write any file, a record included. `[153/2#6, 153/7#2]`

## Families

A read is cross-family because of the model that served it. The tool that carried it does not matter.

- **APPR-37. Three families are compared.** `[153/2#1, 153/2#2, 153/2#3, 153/2#4, 153/7#3, 153/14#22]`

| Family | Where it comes from |
| :-- | :-- |
| `author_family` | Frontmatter, written and declared by the authoring session |
| `asking_family` | The review record, derived by the daemon for the session that asked, with its source; never taken from the spec |
| `served_family` | The served model in the seat's receipt; never the requested family |

- **APPR-38. A red-team record counts only when its served family differs from both others.** Delphi never witnesses authoring, so the asking family is the check that does not rest on the author's word. `(approved, not built)` `[153/2#5, 153/11#8, 153/11#10]`
- **APPR-39. An unknown author family.** If `author_family` is absent, `unknown` or not in the family table, no `red-team` record can count. A Council, a Panel or a waiver still can. A host that cannot tell its family leaves the key out and asks the operator, for a Panel, or for a Council where the asking family is known; it never guesses. `[153/2#3, 153/2#5, review:g5-c05]`
- **APPR-40. One table.** `cross_family` and every approval check resolve all three families through the shipped table only, `crates/delphi-engine/src/model_families.toml`. The workspace override `model-families.toml` may serve routing and display. It never changes `cross_family` or the verifier, and a model only the override knows is `unknown` to them. `[153/14#12, 153/2#3]`
- **APPR-41. A family is a lineage, never a CLI.** Two carriers of one lineage are one family, and one carrier can serve several. Copilot CLI, for example, serves Claude, GPT and Gemini models. The family is decided only from the seat's `served_model`, never from the carrier, the endpoint name or the CLI the asker runs in. `[153/0#2, 153/14#7, 153/14#8, 153/14#9, 153/14#11]`
- **APPR-42. A true second family counts, whatever carried it.** A Gemini model served through Copilot is cross-family for a Claude author and a Claude asker, exactly as through agy. A Claude model served through Copilot is not. The asker may itself be running in Copilot. Being cross-family is one condition of APPR-48; every other condition stays. `[153/14#13, 153/14#14, 153/14#10, 153/14#16]`

### The served identity

- **APPR-43. What the served model is.** It is what the carrier reported, never the model's own words and never the request. It must be a concrete model id that the table maps to one known family. An alias or router label the table does not map, such as `auto`, is `unknown`. So is a receipt with no reported model, whatever was requested. No carrier's report ranks above another's. `[153/14#18, 153/14#19, 153/14#20, 153/14#21]`

| What the stream or receipt shows | Result |
| :-- | :-- |
| No model reported | `family_served: unknown`; never `cross_family: true` |
| Reports that name two or more models | Served model `unknown`; the ids are kept as `served_model_reports`; never `cross_family: true`; never counted, with or without a ruling |
| Another model than the launch named | The seat ends in the error `model_mismatch`; no answer is returned as review evidence; the receipt records both models; never counted, never `cross_family: true` |
| A disclosed substitution | Judged by the served family: requested Gemini and served Claude is the same family as a Claude author. A substituted read never counts as approval evidence, even when the fallback is foreign |

`[153/14#5, 153/14#3, 153/14#20, 153/14#21, 153/14#23, 153/14#24]`

- **APPR-44. Which report binds.** Every event in the launch's stream that names a model is a report. The model named at launch is not a report. The served model is bound only when every report names the same concrete id. Which stream events carry a model id is not verified; the builder lists them from fixtures, because a missed one could hide a conflict. `[153/14#23, 153/14#22, 153/14#51, 153/14#50]`
- **APPR-45. Accepted residual.** A carrier-reported model counts without proof that the carrier served it. A carrier that reports one model and serves another defeats this. Delphi has no stronger evidence bound to the answer. The operator accepted this so that red-team reads stay usable on agy, Copilot and Claude alike. Requiring bound evidence was rejected: no carrier offers it today, so every approval would rest on a waiver. `[153/14#25, 153/14#32, 153/14#33]`

## Tying a review to the text

A review counts only for the text it read.

- **APPR-46. The review hash.** It is BLAKE3 over the spec's text, with LF line endings and only these parts removed: `(approved, not built)` `[153/3.1#1, 153/3.1#2, 153/3.1#3, 153/3.1#4, 153/3.1#5, 153/14~Review-of-2026-12-11-f_2#3]`
  1. the frontmatter keys `status`, `approved_by`, `reviewed_by` and `review_exception`;
  2. in the decisions section, a line of exactly the form `**OD-<n>[ to OD-<m>] answered by the operator, <YYYY-MM-DD>** (verbatim: "<words>"): as recommended.` Any other answer is an edit. The parser matches it on one line, with a quote of at most 200 characters and no inner double quote;
  3. the trailing level-2 sections `## Review of <YYYY-MM-DD>[, <suffix>]` and `## Deviations`.

  Recording a recommended answer, a disposition or a deviation therefore does not undo a review. Any other edit changes the hash. `[153/3.1#6, 153/6#5]`

- **APPR-47. The excluded sections have a fixed grammar.** They come after the decisions section, at the end of the file. `(approved, not built)` `[153/3.1#6]`
  - A `Review of` section holds at most one paragraph of prose, then only disposition items, one list item each: `- <finding id>: <applied | applied in part | covered | rejected | forwarded to specs/NNN[-A<n>]>[ (<section refs>)][: <note>]`. `rejected` needs a note with its reason.
  - A `Deviations` section holds only the drift items of `GOVERNANCE.md` §1.4.
  - Nothing in them is normative. Anything else in them, or such a heading earlier in the file, fails the check, so that nothing normative hides in text the hash skips.

### An edit after a review

- **APPR-48. Delta review.** An edit after a review, including one that applies the review's own findings, needs a read of the change. `request_review` with `spec` and `since: <review_id>` reads the diff between the reviewed text and the current text. It writes a record with `prior_blake3`, `subject_blake3`, `lines` and `changed_lines`. The chain from the full read through its deltas must end at the current hash. It may hold at most two delta hops per full read, and at most 50% of the full read's lines changed in total. Past either cap a new full read is needed, because a delta read sees the diff and not the whole spec. `(approved, not built)` A delta read runs only the red-team seat, which saves other families' tokens while the independent check stays on every edit. The strategist joins when the edit adds or removes a feature, a boundary or a slice, or when the operator asks. A scope change that nobody notices could miss the strategist. `(decided, not built)` `[153/3.1#7, 153/7#4, review:g5-d06]`
- **APPR-49. In place of a delta read,** the delta alone may go to a Panel the operator accepts or to a waiver, so that a spent budget after a review fix does not deadlock the spec. The exception carries `covers_from`, the `subject_blake3` where the counted chain ends, and `covers_to`, the hash it approves. The chain must end at `covers_from` and the current hash must equal `covers_to`, so a later edit needs a new read or exception. `(approved, not built)` `[153/3.1#8, 153/6#3, review:g5-d04]`
- **APPR-50.** A record whose `subject` is not the citing spec's path does not count, so no receipt is reused. `(approved, not built)` If a cited review id matches more than one committed record, the citation is refused until it names one record, because ids can restart in each session. `(decided, not built)` `[153/3.1#8, review:g5-c06]`

## The four kinds of evidence

Evidence is cited in `reviewed_by:`, with `red-team:<id>` as a new kind, plus one frontmatter key, `review_exception`, for the operator's words. `[153/3#1, 153/3#2]`

### A red-team read

- **APPR-51. The record.** The daemon writes it at `missions/<session>/reviews/NNN-<slug>.md`, and it is committed as a Council record is. `(approved, not built)` `[153/3.2#1, 153/3.2#2]`

| Field | Value |
| :-- | :-- |
| `review_id` | The daemon's `t_NNNN` |
| `role` | `red-team`, fixed by the daemon |
| `subject` | The spec's path |
| `subject_blake3` | The review hash of the text read |
| `prior_blake3`, `lines`, `changed_lines` | For a delta read |
| `served_family`, `served_model` | From the receipt's served identity |
| `asking_family`, `asking_family_source` | From the daemon; a host's own claim is recorded as `host-declared` |
| `outcome` | `answered` or `unanswered` |
| `verdict` | `accept`, `changes` or `reject` |
| `findings` | Ids and severities `P0`, `P1`, `P2`; the text is in the body |
| `scope` | The strategist seat's family, outcome and findings |

`[153/3.2#2, 153/6#6]`

- **APPR-52. When it counts.** All of these hold: `(approved, not built)` `[153/3.2#3, 153/11#3, 153/11#10, review:g5-d06]`
  - `role: red-team` and `outcome: answered`;
  - for a full read, the `scope` seat answered; for a delta read, it answered if APPR-48 calls for it;
  - `subject` is this spec, and the hash chain ends at the current review hash;
  - `served_family` is known and differs from the author's and the asker's;
  - the verdict is `accept`, or `changes` with every P0 answered by a disposition item with its finding id in a `Review of` section.

  The lint checks that each P0 has a disposition; the operator judges the reasons. An applied P0 changes the text, so it needs a delta read. A `reject` never counts, and citing one fails.

- **APPR-53. The strategist scope seat.** `request_review` with `spec` runs two seats without tools in one record: the red-team seat on a foreign family and a strategist seat on any family. The operator's words set the red-team read as a minimum; they do not drop the strategist the charter asks for. When the strategist shares the author's family, the record is labelled `homogeneous`. The label never blocks: only the approval waits, on the red-team condition and an answered strategist seat. A failed strategist seat is rerun alone, never escalated to a Panel. A Council and a Panel carry their own strategist seat. This rule is for a full read; when the strategist joins a delta read is in APPR-48. `(approved, not built)` `[153/3.5#1, 153/3.5#2, 153/11#9, 153/11#11, review:g5-d06]`
- **APPR-54. The operator's approval accepts a review whose asking family is not verified.** A record whose `asking_family_source` is `host-declared` does not count by itself, because Delphi cannot prove which family asked. Delphi shows the operator the review, its result, the exact revision and the line "asking family not verified". The operator's approval naming that revision accepts the review. Delphi writes the review id into the record, so the operator never has to say it, and the record keeps the "not verified" note. What is given up is proof that the reviewer was independent of the asker. If the daemon derives the asking family itself, the record is not host-declared and needs no such acceptance. `(decided, not built)` `[153/14#23, 153/14#24, 153/14#25, 153/14#26, review:g5-d02]`
- **APPR-55. Registering a host connection proves the carrier, not the model.** For a CLI that carries several families, registration alone never sets `asking_family` or raises its source. That needs a session model established apart from the carrier's name. The amendment that builds the derivation carries the negative test: a Copilot-registered session with no such model stays host-declared or unknown. `[153/14#28]`

### A full Council

- **APPR-56. What makes a Council full.** `(approved, not built)` `[153/3.3#1, 153/3.3#2, 153/11#7, 153/11#10, 153/6#8]`
  - The record has `venue: daemon`; a Panel is not a Council.
  - At least three seats, at least two answered, on at least two families. A seat that did not answer is not counted.
  - An answered `red-team` seat whose family is known, differs from `asking_family`, and differs from `author_family` when that is known.
  - An answered `strategist` seat.
  - `subject` is this spec, its hash ends a chain at the current hash, and the verdict rule of APPR-52 holds.

  A Council of one family is not full. An unknown `author_family` does not stop a Council, because the operator said a full Council supersedes. An unknown `asking_family` does, because the red-team seat could not be shown to differ from it. `[review:g5-c05]`

- **APPR-89. Two kinds of answer count only when the operator says so.** `(decided, not built)` `[review:g3-d19, review:g3-d25]`
  - A quick Council, run on smaller models, does not count as the required review of a spec unless the operator says so. Its record is labelled as a quick one.
  - An answer from a seat that wrote outside its own folder, or whose record of what it did is incomplete, is kept and opens with a warning. It counts neither as an independent review nor toward a Council's result until the operator accepts it.

### The operator's words: Panel and waiver

- **APPR-57. The key.** `(approved, not built)` `[153/3.4#1, 153/3.4#2]`

```yaml
review_exception:
  kind: panel            # or: waiver
  said: "<the operator's words, verbatim>"
  on: 2026-12-11
  why_unavailable: no-foreign-family   # panel only, when there is a reason (APPR-63)
  covers_from: <blake3>                # only when it covers a delta (APPR-49)
  covers_to: <blake3>                  # always on a waiver; on a panel only for a delta
```

- **APPR-58. A Panel** counts only with this key, a non-empty `said` and a valid Panel record. The operator may accept one even when another family could have done the review. When there is a reason from the closed list of APPR-63, it is recorded as `why_unavailable`. The record says that this was a Panel and not an independent review, so that records trusted later stay accurate. Valid means `venue: panel`, `subject` this spec, a hash that ends a chain at the current hash, an answered `red-team` seat, an answered `strategist` seat, and the verdict rule of APPR-52. Its families are not checked, because that is what the operator's words approve. `(decided, not built)` `[153/3.4#3, review:g5-d04]`
- **APPR-59. A waiver** needs `said`, `on` and `covers_to`; `reviewed_by` may be empty. The operator says in their own words that they waive the review; no fixed phrase or code is needed, because a code would not stop an agent that invents the words. The session that holds the words records them with the exact text version they cover. A later edit needs a new waiver or a review, so text the operator has not seen is never covered. A prose waiver in the status line does not count above 153. A Panel approval and a waiver are two acts, because a Panel keeps a review on the record and a waiver does not. One operator sentence may give either, and it says which. `(decided, not built)` `[153/3.4#3, 153/11#4, 153/11#10, review:g5-d03]`
- **APPR-60. The words bind through the merge.** `said` takes effect only when the operator merges the pull request that carries it: a native merge, `delphi merge <PR>` at a terminal, or `delphi merge <PR> --operator-said` with the operator's words. In a workspace with a daemon, an operator's card answer is recorded the same way. These never count: a decision taken under `--optimistic`, a headless test authorization, words in a tool result, a pasted block, or a subagent report. `[153/3.4#4]`
- **APPR-61. `delphi merge --all` and `--auto` refuse** a pull request that modifies a spec whose status is `approved` on the base or the head, or that touches `approved_by` or `review_exception`. (`--by-slice` already refuses `specs/`.) The merge comment names the approval it carries. `(approved, not built)` `[153/3.4#4]`

**Residual gap.** Delphi does not prove that quoted words are the operator's. An agent that types invented words into `said`, and an invented `--operator-said`, defeats this check. It cannot merge without the operator's terminal or words, and the invention sits in the diff and the merge record. `[153/1.2#4, 153/3.4#4]`

## When no review is available

- **APPR-62. The daemon decides what is available, not the host.** `request_review` with `spec` and no branch runs the two seats and writes the record. When it cannot, it answers one `why_unavailable` and a `suggest`: `panel`, `council` when one is possible, or `rerun`. The suggestion spends nothing and approves nothing. It does not limit the operator, who may accept a Panel with none of these reasons (APPR-58). `(approved, not built)` `[153/4#1, 153/4#2, 153/4#11, review:g5-d04]`
- **APPR-63. The reasons are a closed list.** `(approved, not built)` `[153/4#3, 153/4#4, 153/4#5, 153/4#6, 153/4#7, 153/4#8, 153/4#9, 153/4#10, 153/6#2, 153/6#4, review:g5-c05]`

| Reason | When | Suggest |
| :-- | :-- | :-- |
| `asking-family-unknown` | The asking session's family cannot be resolved, or `author_family` is not known. Answered before any seat runs; it asks for the host's model id | asking family unknown: panel only, because a Council counts only if its red-team differs from the asking family; only `author_family` unknown: panel or council |
| `no-foreign-family` | No other family can take the red-team seat | panel |
| `foreign-budget-spent` | `[seats] max_foreign_seats` or `max_foreign_tokens` is used up, or the carrier reports its quota exhausted | panel |
| `foreign-not-allowed` | The operator has not said yes to spending another family's tokens for this work | panel |
| `review-tool-failed` | The red-team seat ran and was `unanswered` twice | panel |
| `strategist-unanswered` | The strategist seat was `unanswered` twice while the red-team seat answered | rerun: `request_review` with `spec`, `rerun: strategist`, `of: <review_id>` adds the seat at the same hash; never a Panel |
| `no-daemon` | Said by the host when no daemon answers: nothing can be recorded | waiver, or start the daemon |

- **APPR-64.** When Delphi's tools answer `disabled_by_operator`, the host reports that and asks the operator. It does not route around it. `[153/4#11]`
- **APPR-65. Cost.** An approval spends one foreign seat and one strategist seat for the full read, and typically one delta read, usually with the red-team seat alone. The forecast is 1 to 3 approvals a day, to be checked on 2027-01-15. More than one `covers_from` waiver a week means the delta path is too costly or failing, and this design is reopened. `[153/7#5]`

## One verifier on every surface

- **APPR-66. The function.** `spec_review::verify(spec, repo) -> Effective`, in `delphi-engine` beside the family table, reads only committed files. It needs no daemon and no network, because a merge must not depend on one operator's running instance and CI has no daemon. It returns `approved`, `approved_unreviewed` (the status says approved but the evidence fails), or the declared status. `approved_unreviewed` comes with the reason and the four ways to supply evidence. `(approved, not built)` `[153/3.6#1, 153/3.6#2, 153/10~Options-considered#3, 153/6#4]`
- **APPR-67. Where it is called.** Every surface calls it and none re-implements it: `(approved, not built)` `[153/3.6#2, 153/3.6#3, 153/3.6#4, 153/3.6#5]`
  - `delphi lint --repo`, as the check `spec-review`, and `delphi check spec <file> --repo <dir>`;
  - the `spec-approved` row of `forge preflight`, and the spec checks of `delphi merge`;
  - the MCP tools `specs_status` and `specs_show`, which host agents read before building. They report `approved_unreviewed` with `buildable: false`.
- **APPR-68. It fails at once.** `spec-review` is a failure from its first release, not a warning, because the operator asked for a hard rule and only approvals above 153 are judged. `(approved, not built)` `[153/11#6, 153/11#10, 153/8#10]`
- **APPR-69. CI runs the base branch's verifier.** A job builds `delphi` at `origin/<base>` and runs `check spec` over the head's specs, so a pull request cannot weaken the check that judges it. `spec_review.rs` joins `merge-gates.toml`, so a change to it merges only at the operator's terminal. The existing `reviewed-by` check is unchanged. `(approved, not built)` `[153/3.6#6, 153/8#7]`
- **APPR-88. Changing the family table.** A new model is added to `model_families.toml` on the operator's word in chat, and Delphi shows the operator the model and the family it will be given. Changing or removing an existing entry merges only at the operator's terminal, because the table decides which reviews count as independent. A wrong new entry is still possible, but the operator sees it before it merges. `(decided, not built)` `[153/3.6#6, review:g5-d05]`
- **APPR-70. Why the check is not mainly in the merge command.** `merge/**` is a gate path, so every tuning would need the operator at a terminal, and CI already blocks on the lint. Only what needs the merge itself (APPR-61) belongs there. `[153/10~Options-considered#4, 153/10~Options-considered#2]`
- **APPR-71. Build order.** First the frontmatter and record schemas, the hasher, the section grammar and `verify`. Then `request_review` with `spec`, because the minimum must be obtainable before it is required. Then the lint and the other surfaces, then the host instruction, then the CI job and the merge refusal, and last the charter, which states what the code enforces. The CI slice and the charter slice each go alone, at the operator's terminal; the merge slice is also merged there. `(approved, not built)` `[153/8#3, 153/8#4, 153/8#5, 153/8#6, 153/8#7, 153/8#8, 153/8#9, 153/8#10]` The rulings of APPR-84 (old label: A3-V1) follow `verify` (V0), and merge before the lint and the other surfaces expose approvals (L1) and before the CI job makes `spec_review.rs` a gate path (CI1). If `request_review` with `spec` (R1) is unbuilt, they are tested with fixture records. `(draft, not approved)` `[153/13.2#40]`
- **APPR-72. The charter text to come.** `GOVERNANCE.md` §1.3's sentence on review becomes the text below. The review row of the invariant map moves to enforced. The orchestrator's charter excerpt stays under half the charter. Until the operator ratifies the text, `GOVERNANCE.md` §1.3 holds as APPR-27 gives it. `(decided, waits for the charter change)` `[153/8#9, review:g5-c04, review:g5-d04]`

> Above `specs/153` a spec or amendment is approved only on a review on the record of the text approved: a `red-team` read by another model family with a strategist scope read, or a full Council; or, only by the operator's quoted words, a Panel or a waiver. `delphi lint` and base-branch CI enforce it (`specs/153`).

## What every host is told

- **APPR-73.** One constant, `SPEC_REVIEW_RULE` in `host_guidance.rs`, is said word for word in the CLAUDE.md template, `SKILL_MD`, `INSTRUCTIONS`, `delphi_md` for every host (`claude-code`, `copilot`, `codex`, `gemini`, `agy`), the generated `ecosystem/` files, `AGENTS.md` and `agents/architect/AGENT.md` §3. A test holds every surface to it. It is a constraint, not a grant. `(approved, not built)` `[153/5#1, 153/5#2, 153/5#4]`

Its draft text: `[153/5#3, review:g5-d04]`

> **Approving a spec** (`specs/153`): before the operator approves a spec or an amendment, it needs a `red-team` read by a model family other than its author's and yours, with a strategist scope read (`request_review` with `spec`), or a full Council; an edit after the read needs a read of the change. It spends another family's tokens: ask the operator first unless they have said yes for this work. If Delphi says no review is available, suggest a Panel and ask the operator to approve that substitution; the operator may also accept a Panel, or waive review, at any time by saying so. Only the session holding the operator's words writes `approved_by`, `review_exception` or a status flip; never an agent on its own. If Delphi answers `disabled_by_operator`, say so and stop. `delphi lint` and `specs_status` refuse an approval without one of these.

## How the operator's words are recorded

What the operator's words must carry (APPR-76, APPR-77) is `(decided, not built)`. The form of the entry that records them is `(draft, not approved)`. The entry answers one problem: a host-declared record does not count by itself (APPR-54), so the operator's acceptance needs a record that a check can read, that names one review and one text, and that does not make the review stale. `[153/13#1, 153/13#2, 153/13.1#2, 153/13.1#3, 153/13.1#4, 153/13.1#5, review:g5-d02, review:g5-d03]`

- **APPR-74. A ruling is a `review_exception` entry** in the frontmatter, already outside the review hash. The key holds one entry or a list, with at most one `waiver`, one `panel`, and one `counts` per record. A single map follows the same rules; nothing is grandfathered, so a `panel` map with no `record` fails. A ruling written in the body or in a `Review of` section is not a ruling, and fails the grammar in a `Review of` section. `(draft, not approved)` `[153/13.2#2, 153/13.2#3, 153/13.2#4, 153/13.2#5, 153/13.6#8]`

| Kind | Fields | What it does |
| :-- | :-- | :-- |
| `counts` | `record`, `record_b3`, `reviewed_b3`, `said`, `on` | Lifts the provenance rule for the one record it names |
| `panel` | `record`, `record_b3`, `reviewed_b3`, `why_unavailable` (when there is a reason), `said`, `on` | Approves the substitution of the one Panel it names |
| `waiver` | `covers_to`, `covers_from` (delta only), `said`, `on` | Waives review of the text whose hash is `covers_to` |

`[153/13.2#6, 153/13.2#7, 153/13.2#8, 153/13.2#9]`

- **APPR-75. The fields.** `record` is `red-team:<review_id>`, `council:<council_id>` or `panel:<council_id>`; a path is not accepted. `record_b3` is BLAKE3 over the record file's bytes with LF endings. `reviewed_b3` is the record's `subject_blake3`. `covers_to` is always required on a waiver, so that it binds the text it waives and a later edit needs new words. `(draft, not approved)` `[153/13.2#10, 153/13.2#11, 153/13.2#12, 153/13.2#13]`
- **APPR-76. The operator's own words are enough.** `said` holds them verbatim. No fixed phrase, no hash and no ban on words is required. `(decided, not built)` `[153/13.2#14, 153/13.6#4, review:g5-d02, review:g5-d03, review:g5-d04]`
  - For `counts`, the words are the operator's approval, naming the exact revision that Delphi showed with the review.
  - For `panel`, the words accept the Panel.
  - For `waiver`, the words waive the review.
- **APPR-77. The other fields are written for the operator.** Delphi writes the review id. The session that holds the operator's words writes them, with the exact text version they cover. No agent composes or changes the words in `said`. `(decided, not built)` `[153/13.2#20, review:g5-d02, review:g5-d03]`
- **APPR-78. What the verifier checks** for each `counts` and `panel` entry: `said` is not empty; `record_b3` equals the digest of the committed file; `reviewed_b3` equals the record's `subject_blake3`; the record is cited in `reviewed_by` and its `subject` is this spec; and its place in the hash chain holds. A record replaced at the same id fails. Changing a hash field alone fails, because it no longer equals the committed record. A host-declared delta read needs its own entry. `(draft, not approved)` `[153/13.2#21, 153/13.2#22, 153/13.2#23, 153/13.2#24, 153/13.2#25, 153/13.2#26, 153/13.2#27]`
- **APPR-79. What `counts` lifts.** Exactly one condition: the provenance rule, for one record whose source is `host-declared`. It never rescues an absent or unknown source (a malformed record: rerun the read), an unmapped family, a same-family, substituted, unanswered or `reject` record, or a missing or conflicting served identity. On a Council record it lifts only provenance. `(draft, not approved)` `[153/13.2#28, 153/13.2#29, 153/13.2#30, 153/13.2#31, 153/13.2#33, 153/13.6#6, 153/13.3#3, 153/14#27]`
- **APPR-80. Substitution is kept in the record.** The record also carries `family_requested`, `family_substituted` and `cross_family` from the receipt. The verifier rejects `family_substituted: true`. `(draft, not approved)` `[153/13.2#32]`
- **APPR-81. A Panel substitutes only as a separate Panel.** It needs a `panel` entry that names it, plus every condition of APPR-58. No ruling turns a failed red-team or Council record into a Panel. The strategist scope seat needs no ruling. `(draft, not approved)` `[153/13.2#34, 153/13.3#4]`
- **APPR-82. No agent writes any entry**: `counts`, `panel` or `waiver`. Its place in the frontmatter does not prove the words are the operator's; the residual gap and the merge binding stand. `(draft, not approved)` `[153/13.2#35, 153/13.3#6]`
- **APPR-83. Hand evidence stays apart.** Before the verifier exists, and for specs it does not judge, a read by `ask_family` may be recorded as `kind: counts`, `record: ask:<ask_id>`, `revision: <full commit SHA>`, with `said` holding the operator's approval that names the revision. The `ask_id` is written for the operator, who need not say it. An `ask:` id is never cited in `reviewed_by`, which holds only committed records. The verifier never counts one: a judged spec with only `ask:` entries is `approved_unreviewed`. `(draft, not approved)` `[153/13.2#36, 153/13.2#37, 153/13.2#38, 153/13.2#39]`
- **APPR-84. Order and approval.** The rulings are built after `verify`, before any surface exposes approvals and before `spec_review.rs` becomes a gate path. The draft's recommendation is that a full Council approve it, not a waiver, because it changes how approvals are checked. If the daemon learns to derive the asking family first, only the entry form, the Panel reading and the order remain needed. `(draft, not approved)` `[153/13.2#40, 153/13.5#5, 153/13.6#7, 153/13.7#2]`

## Acceptance checks

### Skills, skeleton and charter

| Check | Proves |
| :-- | :-- |
| `spec-driven-build` has a "Build contract" section with its four steps, found by reading it. `[133/5#2, 133/6#3]` | APPR-14 to APPR-17 |
| `git-pr-packaging` step 5 names the table and two lists, and a step says to change tracker rows by search. `[133/5#3]` | APPR-17, APPR-18 |
| Both skill packages pass `delphi check skill`; the `spec-driven-build` description says it covers building a slice in at most 200 characters; `docs/reference/catalog.md` matches `delphi docs catalog` (`cargo test -p delphi --test docs`). `[133/5#4, 133/2.1.2#3, 133/6#4]` | APPR-14 |
| The skeleton has every part of APPR-2, with six Slices columns and five Decisions columns, and passes `delphi check spec` (`shipped_templates_pass_their_checks`). `[133/5#5, 133/6#5]` | APPR-2 |
| `spec-authoring` carries the size, tiny-change, unknowns, decisions and review rules, and "an agent never marks a spec `approved`". `[133/5#6]` | APPR-1, APPR-3 to APPR-7, APPR-28 |
| `GOVERNANCE.md` §1.3 and §1.4 carry the review and drift text, and §2's builder cell names the closed list. `[134/5#2, 134/2.1#7, 134/6#3]` | APPR-19, APPR-20, APPR-27 |
| The builder's file names the closed list, the Deviations list, the two "never" rules and Corrections for the spec; the architect's file says how to cite a review. The pack goldens match (`cargo test -p delphi-engine --lib full_pack`). `[134/5#3, 134/5#4, 134/6#4]` | APPR-20, APPR-22, APPR-24, APPR-28, APPR-29 |
| `spec-driven-build` step 7 states the closed list and keeps `spec_drift_detected`. `[134/5#5]` | APPR-19, APPR-20, APPR-23 |
| The invariant map has both rows with their marks. `[134/5#6]` | APPR-26 |

### The evidence rule (approved, not built)

| Check | Proves |
| :-- | :-- |
| A spec above 153 with `status: approved` and no evidence fails `delphi lint --repo .` and shows `approved_unreviewed`, `buildable: false`. `[153/9#2]` | APPR-30, APPR-66, APPR-67 |
| A red-team record of the author's or asker's family, unanswered, of a full read without an answered scope seat, with `reject`, about another spec, or with an open P0 does not count; one foreign to both, with both seats answered and `accept`, does. `[153/9#3]` | APPR-38, APPR-50, APPR-52 |
| An edit outside the hash's exclusions makes a review stop counting until a delta read or exception ends the chain; an excluded edit does not. `[153/9#4]` | APPR-46, APPR-48, APPR-49 |
| A Council of one family, or with fewer than two answers, does not count; three seats with two families heard does, also with an unknown author family. `[153/9#5]` | APPR-56 |
| A Panel passes with its key, the operator's words and a valid record, with or without a listed reason; a waiver with `said` and a `covers_to` equal to the current hash passes with `reviewed_by: []`, whatever its wording. `[153/9#6, review:g5-d03, review:g5-d04]` | APPR-58, APPR-59 |
| On a one-family machine `request_review` with `spec` answers `no-foreign-family`, `suggest: panel`, and spends nothing; without the operator's yes it answers `foreign-not-allowed`. `[153/9#7]` | APPR-62, APPR-63 |
| `SPEC_REVIEW_RULE` is word for word on every surface; the test fails when one drops it. `[153/9#8]` | APPR-73 |
| A Council or Panel record about another spec, with a stale hash, a `reject` or no answered strategist does not count; three delta hops or more than 50% of lines does not; a `Review of` section with extra prose, a heading or a wrong list item fails. `[153/9#9]` | APPR-47, APPR-48, APPR-56, APPR-58 |
| Specs 153 and below, drafts and `specs/external/` are not judged; spec 153 itself passes the section grammar. `[153/9#10]` | APPR-34, APPR-47 |
| A pull request that weakens `verify` and approves a spec together still fails CI (a CI dry run). `[153/9#11, 153/10#2]` | APPR-69 |
| `delphi merge --all` and `--auto` skip a pull request that modifies an approved spec or touches `approved_by` or `review_exception` (a `merge::fake` case). `[153/9#12, 153/10#2]` | APPR-61 |
| An unresolved asking family answers `asking-family-unknown`, suggests a Panel only and runs no seat; when only the author's family is unknown, a Council may be suggested too; a strategist unanswered twice answers `strategist-unanswered`, `suggest: rerun`, never `panel`. `[153/9#13]` | APPR-53, APPR-63 |
| Once built, the integration test is a `request_review` with `spec` on spec 153, its record committed and cited there. `[153/10#2]` | APPR-51, APPR-62 |
| A chapter id is accepted in the commit trailer, the claims and the compile, and an edit to an approved chapter without evidence is `approved_unreviewed`. `[review:g5-d01]` | APPR-85, APPR-86 |
| A cited id that matches two committed records is refused; naming one record passes. `[review:g5-c06]` | APPR-50 |
| A delta read runs one red-team seat and counts without a strategist; when the strategist is asked for and does not answer, it does not count. `[review:g5-d06]` | APPR-48, APPR-52 |
| A pull request that only adds a model to the family table merges on the operator's words in chat, after showing the model and its family; one that changes or removes an entry is refused outside a terminal. `[review:g5-d05]` | APPR-88 |
| The skeleton and the `spec-authoring` skill state the review rule of APPR-30, found by reading them. `[review:g5-c04]` | APPR-87 |

### Families

| Check | Test | Proves |
| :-- | :-- | :-- |
| `ask_family`: Gemini through Copilot, Claude host, answers `cross_family: true`. `[153/14#36]` | `copilot_carried_gemini_read_is_cross_family_for_a_claude_host` | APPR-42 |
| Claude through Copilot answers `cross_family: false`. `[153/14#37]` | `copilot_carried_claude_read_is_same_family` | APPR-42 |
| No reported model gives `family_served: unknown`. `[153/14#38]` | `receipt_without_served_model_is_unknown_whatever_was_requested` | APPR-43 |
| An unmapped alias or label is `unknown`. `[153/14#39]` | `an_unmapped_alias_or_router_label_is_unknown` | APPR-43 |
| Requested Gemini, served Claude, Claude host: `family_substituted: true`, `cross_family: false`. `[153/14#40]` | `a_disclosed_substitution_is_judged_by_the_served_family` | APPR-43 |
| Changing only the carrier or endpoint name changes no lineage. `[153/14#41]` | `family_ignores_carrier_and_endpoint` | APPR-41 |
| Stream fixtures: no model is unknown; a mismatch is an error with both models in the receipt; the override changes nothing; conflicting reports are unknown, with both ids kept. `[153/14#43]` | `copilot_stream_without_model_is_unknown`, `copilot_model_mismatch_is_an_error_and_never_counts`, `cross_family_ignores_the_workspace_override`, `copilot_conflicting_model_reports_are_unknown` | APPR-40, APPR-43, APPR-44 |
| The verifier counts a second family on the same CLI, and refuses each other case. `(approved, not built)` `[153/14#42]` | `verify_counts_a_second_family_on_the_same_cli`, `verify_refuses_reviewer_equal_to_author`, `verify_refuses_reviewer_equal_to_asker`, `verify_refuses_missing_served_identity`, `verify_refuses_an_unmapped_served_id_whatever_was_requested`, `verify_ignores_the_workspace_family_override`, `verify_a4_lifts_no_provenance_rule`, `verify_refuses_a_foreign_substitution`, `verify_refuses_conflicting_served_reports` | APPR-38, APPR-40, APPR-42, APPR-43, APPR-54 |
| An eligible host-declared record does not count before rulings are in force and counts afterwards with its entry; the entry rescues no missing, unmapped or conflicting identity and no substitution. `(approved, not built; its ruling half depends on the draft)` `[153/14#44]` | `verify_stages_a_host_declared_record`, `verify_counts_entry_permits_an_eligible_record`, `verify_counts_entry_rescues_no_served_identity`, `verify_counts_entry_rescues_no_substitution` | APPR-54, APPR-79 |

### The record of the operator's words (its form is a draft, not approved)

| Check | Proves |
| :-- | :-- |
| A `counts` entry with the operator's approval naming the revision makes an otherwise eligible host-declared red-team, delta or Council record count, with no review id in the words; an entry for another kind or record fails. `[153/13.4#2, 153/13.4#6, review:g5-d02]` | APPR-54, APPR-76, APPR-78, APPR-79 |
| A record rewritten at the same id with the same `subject_blake3` fails. `[153/13.4#7]` | APPR-78 |
| A hash field that does not equal the committed record's fails. A full read and a delta, each with its own entry, pass; without the delta's entry they fail. `[153/13.4#8, 153/13.4#9, 153/13.4#10, 153/13.4#11]` | APPR-75, APPR-78 |
| `counts` does not rescue an absent or unknown source, an unmapped family, a substitution, or a same-family, unanswered or `reject` record. A Council with an unknown author family, two families heard and a valid entry passes. `[153/13.4#12, 153/13.4#13, 153/13.4#14, 153/13.4#15, 153/13.4#16, 153/13.4#17]` | APPR-79, APPR-80 |
| A Panel passes only with an entry that names it, the operator's words and a valid record. `[153/13.4#18, review:g5-d04]` | APPR-74, APPR-81 |
| An entry whose record is not in `reviewed_by` or is about another spec fails; an `ask:` id in `reviewed_by` fails; only `ask:` entries gives `approved_unreviewed`. `[153/13.4#19]` | APPR-78, APPR-83 |
| Changing an entry leaves the review hash unchanged; a ruling in a `Review of` section fails the grammar. `[153/13.4#20]` | APPR-46, APPR-74 |
| A waiver without `covers_to`, or whose `covers_to` is not the current hash (directly or through the delta rule), fails. `[153/13.4#21]` | APPR-75 |
