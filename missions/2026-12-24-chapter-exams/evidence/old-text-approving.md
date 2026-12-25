---
id: chapter-exams-old-text-approving
title: "Old source text read by the old-text readers (approving)"
author: investigator
timestamp: 2026-12-24T22:00:00Z
source_type: internal_generated
confidence: high
status: draft
source_mission: 2026-12-24-chapter-exams
tags: [spec-rewrite, exam, evidence]
---

The clauses of specs 133, 134, 135 and 153 (main 0c93d5796) that the chapter cites, verbatim, in source order. The readers saw the text below this note, without the frontmatter.

# Old source text for the chapter exam (approving): only the clauses the chapter cites, in source order

## spec 133, 1. Scope and objectives

[133/1#7] 5. **A skill is not reliably loaded** (spec 124 §17: the architect wrote the three option kinds 0 of 3 times unless told to load the skill). The template is followed more reliably than skill prose, so this spec puts the structure in the template.

## spec 133, 1.1 Non-goals

[133/1.1#2] - **No code and no check.** Mechanical enforcement (recommendation R4 of the audit: `delphi check spec` tests numbered criteria, criterion-to-slice mapping and blocking decisions, run from `delphi lint`) is deferred to a later spec with a written trigger (section 2.4).
[133/1.1#4] - **No new skill for any role.** The audit proposed authorizing `scope-creep-detection` for the builder. That widens a manifest; its one rule ("build only this slice; new ideas go to a follow-up list") is folded into the build contract instead.
[133/1.1#5] - **No retroactive edits** to existing specs.

## spec 133, 1.3 Options considered

[133/1.3#6] Chosen: A. B was the Council's red-team position; the architect and strategist seats and the operator chose to defer it, because a check written before the template is used would encode a shape nobody has tried (the operator's decision, 2026-11-20). C is folded into A: the pull-request table is part of the build contract (section 2.1). Flagged by the guard: none.

## spec 133, 2.1 The build contract (`skills/spec-driven-build/SKILL.md`, `skills/git-pr-packaging/SKILL.md`)

[133/2.1#1] ### 2.1 The build contract (`skills/spec-driven-build/SKILL.md`, `skills/git-pr-packaging/SKILL.md`)
[133/2.1#2] `spec-driven-build` gains a section **Build contract (when you build a slice)**, after its reading steps:
[133/2.1#3] 1. **Before code, write the slice's contract:** the criteria this slice closes (by number) and, for each, the test or check that will show it. A criterion with no possible test is a spec defect: report it, do not invent a test that proves something else.
[133/2.1#4] 2. **Name the criterion in the test** (`specs/NNN AC-n` in the test's name, doc comment or assertion message), so a reader can find the test from the spec.
[133/2.1#5] 3. **Build only this slice.** A good idea outside it goes to a follow-up list in the pull request, not into the diff.
[133/2.1#6] 4. **Done means every criterion has a row.** The pull request carries the table of 2.1.1. A slice is not done while one of its criteria has no row, and a row's result is never "pass" for a test you did not run.
[133/2.1#7] `git-pr-packaging` step 5 gains the table and two lists, and a new step for the tracker:

## spec 133, 2.1.1 The table and lists in the pull request

[133/2.1.1#1] #### 2.1.1 The table and lists in the pull request
[133/2.1.1#2] ```
| Criterion | Test or check | Result |
| AC-1 | `crate::module::test_name` | pass / fail / not run / not run live / not verified |
Deviations: none, or each one (specs/134 / GOVERNANCE §1.4)
Follow-ups: ideas outside this slice
```

## spec 133, 2.1.2 The tracker

[133/2.1.2#1] #### 2.1.2 The tracker
[133/2.1.2#2] A new slice is recorded as its own file, `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md` (frontmatter `state`, `date`, optional `pr` and `title`, then prose; schema `schemas/tracker-slice.schema.json`), written or changed in the pull request that changes the slice's state ([`specs/135`](135-the-forge-first-cut-slice-claims-a-finisher-and-a-cross-family-review-that-runs-the-tests.md) §14.10; [`AGENTS.md`](../AGENTS.md) says the same in its rule on one slice per pull request). Slices recorded before that keep their rows in the single tracker (`missions/2026-10-23-foundational-design/spec-tracker.md`, over 1,200 lines) until they are migrated (135 §14.10 item 6): to change such a row, find the spec's rows with a search and change only those lines; never read the whole file into context. `delphi forge tracker [--spec <spec>]` prints both as one table; when a slice is in both, the file wins. (Amended by 133-A1, section 10.)
[133/2.1.2#3] The skill's `description` changes to say it covers building a slice (at most 200 characters), and `docs/reference/catalog.md` is regenerated.

## spec 133, 2.2 The skeleton (`skills/spec-authoring/templates/spec-skeleton.md`)

[133/2.2#1] ### 2.2 The skeleton (`skills/spec-authoring/templates/spec-skeleton.md`)
[133/2.2#2] The skeleton keeps every section `delphi check spec` looks for (Scope, Simpler Alternative Considered, Verification Plan) and gains:
[133/2.2#3] - **`reviewed_by: []` in the frontmatter**, in the form `delphi lint` already checks ([`specs/104`](104-responsive-foreign-seats-jobs-progress-concurrency-standing-consent-and-a-four-call-panel.md) §13 G5): `[council:<id>, panel:<id>]`, each resolving to a record committed under `missions/*/councils/`. `GOVERNANCE.md` §1.3 already requires the reviews; this is where they are cited.
[133/2.2#4] - **Authority** (only when the spec touches authority, trust, a gate or a sandbox): what the change may and may not do, and the test that proves each limit.
[133/2.2#5] - **Slices**: a table with columns `Slice | Criteria closed | Files | Lines (est.) | Depends on | Blocked by`. S0 is the spec itself, or a spike (2.3).
[133/2.2#6] - **What is not verified**: the claims the spec makes that no one has observed.
[133/2.2#7] - **Decisions for the operator**: a table with columns `OD | Question | Recommendation | Reversible? (operator decides) | Blocks`. It replaces "Open Questions".
[133/2.2#8] - The Verification Plan maps each criterion number to its test.

## spec 133, 2.3 Authoring rules (`skills/spec-authoring/SKILL.md`)

[133/2.3#1] ### 2.3 Authoring rules (`skills/spec-authoring/SKILL.md`)
[133/2.3#2] New steps and rules, in place of nothing (no existing step is weakened):
[133/2.3#3] 1. **Size (guidance, not a rule).** A slice closes named criteria, is observable by a test, and is about 300 changed lines or fewer. A spec past about 8 slices, or one that needs a second amendment, is split into a new spec. Exceeding either is allowed when the spec says why.
[133/2.3#4] 2. **Tiny change.** A spec for a change of about 100 lines or fewer with 3 criteria or fewer may leave out the Slices table, and the Decisions table only when no open item touches authority, an interface or something irreversible; it says so in one line.
[133/2.3#5] 3. **Unknowns first.** A premise nobody has observed gets slice S0: a spike, with a kill criterion written into the spec before the spike runs. No other slice starts until the spike's result is written into the spec.
[133/2.3#6] 4. **Decisions.** The architect proposes whether a decision is reversible; the operator decides. Only a decision the operator marked reversible may take its recommendation by default, and the default is recorded in the tracker. A decision that changes an acceptance criterion, an interface, a data shape or authority blocks the slices it names until the operator answers.
[133/2.3#7] 5. **Review before approval.** Ask for a Council or a witnessed Panel with Strategist and Red-Team seats, cite it in `reviewed_by` as `council:<id>` or `panel:<id>`, and commit its record under `missions/<mission>/councils/` with the spec so the lint can resolve it. Council ids restart in every session (`t_0001`), and the lint maps an id to one record: before citing, search `missions/*/councils/` for the same `council_id`; if one is there, the citation is ambiguous, so stop and ask instead of citing. A spec with an Authority section also gets `spec-premortem`. Never cite a review that did not happen.
[133/2.3#8] 6. **Start from the skeleton** (unchanged: `status: draft`; an agent never marks a spec `approved`).

## spec 133, 2.4 The deferred check (recommendation R4) and its trigger

[133/2.4#1] ### 2.4 The deferred check (recommendation R4) and its trigger

## spec 133, 3. Authority

[133/3#2] None changes. No manifest's `authorized_skills`, `default_access_scope` or tier moves. The text added to a skill is an instruction to the role that already holds that skill. Section 2.3 rule 4 moves a judgment (is a decision reversible) from the architect to the operator, which narrows the architect.

## spec 133, 5. Acceptance criteria

[133/5#2] 1. **AC-1.** `skills/spec-driven-build/SKILL.md` has a "Build contract" section with the four steps of 2.1, and its step 7 is byte-identical to main's.
[133/5#3] 2. **AC-2.** `skills/git-pr-packaging/SKILL.md` step 5 names the table and two lists of 2.1.1, and a step says to change tracker rows by search, not by reading the file.
[133/5#4] 3. **AC-3.** Both skill packages pass `delphi check skill`; the new description is at most 200 characters; `docs/reference/catalog.md` matches `delphi docs catalog`.
[133/5#5] 4. **AC-4.** The skeleton has `reviewed_by: []` with a comment giving the spec 104 form, Authority, Slices (with the six columns), What is not verified and the Decisions table (with the five columns), and still passes `delphi check spec` (the test `shipped_templates_pass_their_checks`).
[133/5#6] 5. **AC-5.** `skills/spec-authoring/SKILL.md` carries rules 1 to 5 of 2.3, and step 8's "an agent never marks a spec `approved`" is unchanged.

## spec 133, 6. Verification Plan

[133/6#3] | AC-1, AC-2, AC-5, AC-6 | reading the diff; `git diff main -- skills/spec-driven-build/SKILL.md` shows no change inside step 7 |
[133/6#4] | AC-3 | `delphi check skill skills/spec-driven-build`, `delphi check skill skills/git-pr-packaging`; `cargo test -p delphi --test docs` |
[133/6#5] | AC-4 | `delphi check spec skills/spec-authoring/templates/spec-skeleton.md`; `cargo test -p delphi --bin delphi -- shipped_templates_pass_their_checks` |

## spec 133, 7. What is not verified

[133/7#3] 2. **The sizing numbers.** About 300 lines a slice and about 8 slices a spec are guesses from specs 110-132, not measured against outcomes. They are guidance for that reason.
[133/7#4] 3. **That a cited Council id is unique.** The lint maps a `council_id` to one record; ids such as `t_0001` restart in every session, so two committed records with the same id would shadow each other. Until R4 fixes it in the lint, rule 5 of 2.3 makes an author check for a duplicate before citing.

## spec 133, 8. Decisions for the operator

[133/8#3] | OD-1 | Defer R4 until the trigger of 2.4 | yes (decided by the operator, 2026-11-20) | yes | none |
[133/8#4] | OD-2 | Fold `scope-creep-detection`'s rule into the build contract instead of authorizing the skill for the builder | yes; no manifest widens | yes | none |

## spec 133, 10. Amendment 133-A1: a new slice is recorded as its own file (operator, 2026-11-23)

[133/10#4] **The change.** §2.1.2 now says: a new slice is recorded as `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`, in the pull request that changes its state; older slices keep their rows in `spec-tracker.md` until the migration of 135 §14.10 item 6, and such a row is still changed by search, never by reading the whole file; `delphi forge tracker` shows both, and a file wins over a row. Acceptance criterion AC-2 is unchanged: `git-pr-packaging` keeps its step on changing rows by search, which still holds for old rows. Section 2.4's R4 row stays in the table, where it already is.

## spec 134, 1.1 Non-goals

[134/1.1#2] - **No code.** Nothing will read `spec_drift_detected` after this spec either, and the lint keeps checking only the reviews a spec cites, not that it cites one. The deferred check of `specs/133` (the spec-to-build handoff contract) §2.4 is where `reviewed_by` may become mechanical.
[134/1.1#3] - **No change to `specs/001` or `specs/003`.** The handoff field and the orchestrator's routing of a drift halt (`specs/003` §3.1) stay as designed; the field becomes the signal of the stop tier.
[134/1.1#4] - **No retroactive review.** Specs approved before this one are not reopened.

## spec 134, 1.3 Options considered

[134/1.3#6] Chosen: A. B was the audit's R1; the Council's seats rejected it because it hands the judgment to the party whose blind spot is tunnel vision, and lets that party edit the spec. C stops a build for a typo. Flagged by the guard: none.

## spec 134, 2.1 `GOVERNANCE.md`

[134/2.1#1] ### 2.1 `GOVERNANCE.md`
[134/2.1#2] §1.3 keeps its sentence and gains, after "linked to the task (`Implements-Spec: specs/NNN-*.md`)":
[134/2.1#3] > Above `specs/134` the review is cited: `reviewed_by` names a Council or witnessed Panel whose record is committed (`specs/104` §13 G5), or the status line quotes the operator's own waiver.
[134/2.1#4] §1.4 becomes:
[134/2.1#5] > **Drift Remediation:** if implementation and specification diverge, the agent stops and requests a spec amendment instead of silently working around the spec in code (`FM-1.1`). Only a typo, wording slip or stale path, pointer or file name that changes no criterion, interface, data shape, behaviour or authority proceeds, listed under **Deviations** for Architect to amend (`specs/134`). Builder never edits a spec; a silent spec stops; no test or guard is weakened to fit.
[134/2.1#6] The charter text is kept short on purpose: the orchestrator's charter excerpt must stay under half the charter (`specs/106` A3, `pack_size_tests`), and a longer first draft broke it by about 220 bytes. The detail lives in 2.2 to 2.4: who routes the Deviations list (the orchestrator; in a host session, the operator), that the waiver is given in the operator's own turn and that an agent never writes one, and the stop on a silent spec.
[134/2.1#7] The §2 table's builder counterweight changes from "*No Spec, No Build*; drift halt; audited against base-branch REVIEW.md" to "*No Spec, No Build*; drift halt (closed list, §1.4); audited against base-branch REVIEW.md". The status line gains a v0.9 entry.

## spec 134, 2.2 `agents/builder/AGENT.md` §3

[134/2.2#2] The counterweight keeps its first sentence and gains the closed list, the Deviations list, "never edit `specs/**`", "never weaken a test or a guard to fit", and a last step: the report ends with **Corrections for the spec** (each place the text was wrong or silent, for Architect). It says the field is not read by code yet, so the builder states the stop in its report.

## spec 134, 2.3 `agents/architect/AGENT.md` §3

[134/2.3#2] The simpler-alternative counterweight gains: cite the reviews in `reviewed_by` as `council:<id>` or `panel:<id>`; never cite a review that did not happen; never set `status: approved`.

## spec 134, 2.4 `skills/spec-driven-build/SKILL.md` step 7

[134/2.4#2] Step 7 becomes the closed list: stop and report (`spec_drift_detected`) when a spec changes while you work, two specs disagree, or the spec is wrong or silent; only the closed list proceeds, listed under Deviations; never edit the spec; never weaken a test or a guard.

## spec 134, 2.5 `context/invariant-enforcement.md`

[134/2.5#2] The drift row names §1.4's closed list and stays **Prompt-only** ❌. A new row: "An approved software spec cites its review (`reviewed_by`)", GOV §1.3, ◐: `delphi lint` checks that every cited review resolves and counts (spec 104 §13 G5); that one is cited at all is **Prompt-only**, and the deferred check of `specs/133` §2.4 is its way to ✅.

## spec 134, 3. Authority

[134/3#3] - **Builder:** today it may halt; under the closed list it may also proceed on a typo or a stale pointer that changes no criterion, interface, data shape, behaviour or authority, which it already does in practice. It may never edit `specs/**`, but the manifest's write scope (`@worktree/**`) includes a worktree's `specs/`, so that limit is prompt-only: the Council's P0 is **mitigated, not closed** (section 7, item 4).
[134/3#4] - **Approval:** an approved software spec with no cited review is no longer approved. The operator's own waiver remains, because approval is the operator's (§1.1); it is quoted in the status line, so it is visible.

## spec 134, 5. Acceptance criteria

[134/5#2] 1. **AC-1.** `GOVERNANCE.md` §1.3 and §1.4 carry the text of 2.1, the §2 builder cell is changed as stated, and the status line has the v0.9 entry.
[134/5#3] 2. **AC-2.** `agents/builder/AGENT.md` §3 names the closed list, the Deviations list, "never edit `specs/**`", "never weaken a test or a guard", and the Corrections for the spec; its frontmatter is unchanged.
[134/5#4] 3. **AC-3.** `agents/architect/AGENT.md` §3 says to cite reviews in `reviewed_by` as `council:<id>` or `panel:<id>` and never to cite one that did not happen; its frontmatter is unchanged.
[134/5#5] 4. **AC-4.** `skills/spec-driven-build/SKILL.md` step 7 states the closed list and keeps `spec_drift_detected` as the stop signal.
[134/5#6] 5. **AC-5.** The invariant map's drift row names the closed list (Prompt-only), and a `reviewed_by` row exists (◐: the lint checks cited reviews; requiring one is Prompt-only).

## spec 134, 6. Verification Plan

[134/6#3] | AC-1 to AC-5 | reading the diff against section 2 |
[134/6#4] | AC-2, AC-3 | `cargo test -p delphi-engine --lib full_pack` after regenerating the builder and architect goldens (`DELPHI_BLESS_PACKS=1`), and the diff of each golden shows only the changed lines, its hash and its nonce |

## spec 134, 7. What is not verified

[134/7#2] 1. **That builders follow the closed list.** Both rules stay prompt-only. The tally of `specs/133` §2.4 reads the Deviations lists of the next pull requests; nothing reads them sooner.
[134/7#5] 4. **Builder-edits-specs is mitigated, not closed.** Nothing stops a builder's commit under `specs/**`. Follow-up, with its trigger: a merge-time check (a gate-file change under spec 094) that flags a pull request whose builder-authored commits touch `specs/**`; it is specified when the first Deviations list shows a builder edit to a spec, or with the R4 spec of `specs/133` §2.4, whichever comes first.
[134/7#6] 5. **The operator's waiver is unchecked.** It is free text in a status line; the invariant map says so.

## spec 134, 8. Decisions for the operator

[134/8#4] | OD-1 | Keep the operator's quoted waiver of review in §1.3, which the Council did not discuss | yes: approval is the operator's (§1.1), and a waiver quoted in the status line is visible; strike the clause to make review absolute | yes | none |
[134/8#5] | OD-2 | Keep `spec_drift_detected` as the stop signal rather than delete it | yes: specs 001 and 003 design it, and deleting it would amend both | yes | none |

## spec 153, Spec 153: A spec is approved only on a cross-family review, enforced in code and told to every host

[153/0#2] > **Amendment 153-A4 (approved 2026-12-18 by the operator, §14):** a family is the served model's lineage, never the CLI's; a second family carried by the same CLI counts.

## spec 153, 1. Scope & Objectives

[153/1#2] The operator's words, 2026-12-11, said of approving a spec or a spec amendment, verbatim:
[153/1#3] > "should need a red team review with a different family at a minimum, full council review supercedes that requirement, and if no alternate model or council is available we should suggest a panel but require operator approval. operator can waive all of it by saying so. make this rule hard and let's include it in host plugins/mcp instructions."
[153/1#5] **The rule.** A spec numbered above 153, and every later edit to one (an amendment included, §3.1), is approved only with one of four kinds of evidence (§3):
[153/1#6] 1. **`red-team`**: a `red-team` read of the spec by a model family other than the author's, recorded by the daemon (the minimum).
[153/1#7] 2. **`council`**: a full Council (§3.3). It satisfies the rule in place of item 1.
[153/1#8] 3. **`panel`**: only when neither item 1 nor item 2 is available (§4), Delphi suggests a Panel, and it counts only with the operator's own words approving that substitution.
[153/1#9] 4. **`waiver`**: the operator's own words waiving review, quoted. Waiving needs no reason and no unavailability.
[153/1#10] **Hard** means a check in code that fails CI (`delphi lint`, which CI runs at `.github/workflows/ci.yml:445`, and a base-branch verifier, §3.6) and that every surface a host reads reports, not prose.

## spec 153, 1.2 Non-Goals

[153/1.2#2] - No change to who approves: approval stays the operator's (`GOVERNANCE.md` §1.1). Evidence of review is necessary, never sufficient; no review approves anything.
[153/1.2#3] - No agent writes `approved_by:`, a `waiver` or a `panel` approval quote, or flips a status (`specs/135` §20.3). A subagent drafts around them.
[153/1.2#4] - No proof that quoted words are the operator's: the quote is visible and reviewable, as `approved_by:` is today (§3.4, §7 item 1).
[153/1.2#5] - Specs numbered 153 and below are not reopened (OD-3 decides what is said about 148-152).
[153/1.2#6] - Deferred to a named follow-on, **153-A1**: an `amendments:` ledger, review of amendments to specs of 153 and below (a `since: git:<sha>` baseline), amendment detection in `delphi merge`, and judging `specs/external/<project>/` (with a closed allow-list of older paths in gated source). Until 153-A1, those are not judged.

## spec 153, 1.3 Simpler Alternative Considered

[153/1.3#2] Amend `GOVERNANCE.md` §1.3 and the architect's `AGENT.md` and stop there. Rejected: §1.3 has been prose since `specs/134` and five of the last five approvals broke it (§1.1). The operator said "make this rule hard". A one-line lint that only requires `reviewed_by` to be non-empty was also rejected: it would accept a same-family Panel, which the operator's words no longer allow without their approval.

## spec 153, 2. Families

[153/2#1] ## 2. Families
[153/2#2] The check compares families, so it needs the author's and the asker's, both as **families** (training lineages), never vendor or model strings.
[153/2#3] 1. **`author_family:`** in the spec's frontmatter, written by the authoring session. The verifier resolves it through the family table (`crates/delphi-engine/src/model_families.toml`, `specs/091` SR-2): a model id is mapped to its family there, so two carriers of one lineage are one family. A value the table does not know, `unknown` or absent means no `red-team` record can count; a Council (§3.3), a Panel and a waiver still can, since the operator said a Council supersedes.
[153/2#4] 2. **`asking_family`** in the review record: derived by the daemon for the session that asked for the read (today's `host_family`, with its `source`), never taken from the spec.
[153/2#5] A `red-team` record counts only when its served family differs from both (OD-6). Since authoring is never witnessed by Delphi, item 2 is the check that does not rest on the author's word. A host that cannot tell its family leaves `author_family` out and asks for a Council or the operator; it never guesses.
[153/2#6] **What this is and is not** (`GOVERNANCE.md` §5.13). Every check here reads committed files. It is hygiene across Delphi's gates and base-branch CI: it makes a missing or mismatched review visible and refuses it on every surface Delphi controls. It is not a boundary against a process with the operator's own OS privileges, which can write any file, including a record.

## spec 153, 3. Evidence (machine-checkable)

[153/3#1] ## 3. Evidence (machine-checkable)
[153/3#2] Evidence is cited in `reviewed_by:` (the existing list, `specs/104` §13 G5) with one new kind, plus one frontmatter key for the operator's words.

## spec 153, 3.1 Binding a review to the text

[153/3.1#1] ### 3.1 Binding a review to the text
[153/3.1#2] The **review hash** of a spec is BLAKE3 over its text, LF line endings, with only these removed:
[153/3.1#3] 1. the frontmatter keys `status`, `approved_by`, `reviewed_by` and `review_exception`;
[153/3.1#4] 2. in the decisions section, a line of exactly the form `**OD-<n>[ to OD-<m>] answered by the operator, <YYYY-MM-DD>** (verbatim: "<words>"): as recommended.`, which records the operator choosing the printed recommendation (any other answer is an edit);
[153/3.1#5] 3. the trailing level-2 sections `## Review of <YYYY-MM-DD>[, <suffix>]` and `## Deviations`.
[153/3.1#6] The trailing sections come after the decisions section, at the end of the file. A `Review of` section holds at most one paragraph of prose (no list, heading, table or code), then only disposition items, one list item each: `- <finding id>: <applied | applied in part | covered | rejected | forwarded to specs/NNN[-A<n>]>[ (<section refs>)][: <note>]`, where `rejected` needs a note (its reason). A `Deviations` section holds only `GOVERNANCE.md` §1.4 drift items. Nothing in them is normative. Anything else in them, or such a heading earlier in the file, fails the check, so nothing normative hides in an excluded section. Any other edit changes the hash.
[153/3.1#7] A review counts only for the hash it read. An edit after it (including applying its own findings, and any amendment) needs a **delta review**: `request_review` with `spec` and `since: <review_id>` reads the diff between the reviewed text and the current text and writes a record with `prior_blake3`, `subject_blake3`, `lines` and `changed_lines`. The chain from a full read through its delta reads must end at the current hash, with at most two delta hops per full read and at most 50% of the full read's lines changed in total since it; past either cap a new full read is needed.
[153/3.1#8] When a delta read is unavailable (§4), the delta alone may go to a `panel` or a `waiver` with `covers_from` and `covers_to`: `covers_from` is the `subject_blake3` at which the counted chain ends (its last full or delta read), and `covers_to` is the review hash the exception approves; the verifier requires the chain to end at `covers_from` and the current hash to equal `covers_to`, so a later edit needs a new read or exception. A record cited by a spec whose path differs from its `subject` does not count, so no receipt is reused.

## spec 153, 3.2 `red-team:<id>`: a cross-family red-team read

[153/3.2#1] ### 3.2 `red-team:<id>`: a cross-family red-team read
[153/3.2#2] A record at `missions/<session>/reviews/NNN-<slug>.md`, written by the daemon and committed as a Council record is. Frontmatter: `review_id` (the daemon's `t_NNNN`); `role: red-team` (fixed by the daemon); `subject` (the spec path); `subject_blake3` and, for a delta, `prior_blake3`, `lines`, `changed_lines`; `served_family`, `served_model` (from `seat::Receipt.served`, never the requested family); `asking_family`, `asking_family_source`; `outcome` (`answered` or `unanswered`); `verdict` (`accept`, `changes` or `reject`); `findings` (ids and severities `P0`/`P1`/`P2`, the text in the body); and the `scope` seat's family, outcome and findings (§3.5).
[153/3.2#3] It counts when: `role: red-team`, `outcome: answered`, the `scope` seat answered (§3.5, subject to OD-7), `subject` is this spec, the hash chain ends at the current review hash (§3.1), `served_family` is a known family different from both families of §2, and the verdict is `accept`, or `changes` with every P0 dispositioned (OD-1) by a disposition item with that finding id in a `Review of` section. A `reject` verdict never counts; citing it fails. An applied P0 changes the text, so it needs the delta read of §3.1.

## spec 153, 3.3 `council:<id>`: a full Council

[153/3.3#1] ### 3.3 `council:<id>`: a full Council
[153/3.3#2] A record with `venue: daemon` (a Council, not a Panel) that meets every condition of §3.2 that is not about a single seat: `subject` is this spec, its `subject_blake3` ends a chain at the current hash (§3.1), and its verdict is `accept`, or `changes` with every P0 dispositioned. Its Seats table shows at least three seats, at least two answered, on at least two families; an answered `red-team` seat whose family is known, differs from `asking_family` (which the record carries) and, when `author_family` is known, differs from it too; and an answered `strategist` seat. A Council of one family is not full. An unknown `author_family` does not stop a Council: the operator said a full Council supersedes.

## spec 153, 3.4 `panel:<id>` and `waiver`: the operator's words

[153/3.4#1] ### 3.4 `panel:<id>` and `waiver`: the operator's words
[153/3.4#2] ```yaml
review_exception:
  kind: panel            # or: waiver
  said: "<the operator's words, verbatim>"
  on: 2026-12-11
  why_unavailable: no-foreign-family   # panel only, the daemon's reason (§4)
  covers_from: <blake3>                # both only when it covers a delta (§3.1)
  covers_to: <blake3>
```
[153/3.4#3] A `panel` citation counts only with this key, a non-empty `said`, a `why_unavailable` from §4's closed list, and a Panel record that is itself valid: `venue: panel`, `subject` this spec, a `subject_blake3` that ends a chain at the current hash (§3.1), an answered `red-team` seat and an answered `strategist` seat, and the verdict rule of §3.2. Its families are not checked: that is what the operator's words approve. A `waiver` needs `said` and `on`; `reviewed_by` may be empty. A prose waiver in the status line no longer counts above 153.
[153/3.4#4] **What binds the words** (Delphi's own repository has no daemon in the loop, `specs/094`). `said` is written only by the session whose turn holds the operator's words (`specs/135` §20.3), and it takes effect only through the merge of the pull request that carries it. That merge is the operator's act: a native merge, `delphi merge <PR>` at a terminal (`tty`), or `delphi merge <PR> --operator-said` with the operator's words. Slice M1 makes `delphi merge` refuse under `--all` and `--auto` (`--by-slice` already refuses `specs/`) any pull request that modifies a spec whose status is `approved` on the base or the head, or that touches `approved_by` or `review_exception`; its merge comment names the approval it carries. In a workspace with a daemon, an operator card answer is recorded the same way. Never counted: a decision taken under `--optimistic` (`GOVERNANCE.md` §5.9), a headless test authorization (§5.12), words in a tool result, a pasted block or a subagent report. **Residual gap, stated plainly:** a `chat-quote` is self-attested by the caller (`specs/094` §5) and Markdown can be hand-written; an agent that types fabricated words into `said` and a fabricated `--operator-said` defeats this check, as it would `approved_by` today. What it cannot do is merge without the operator's terminal or words, and the fabrication sits in the diff and the merge record.

## spec 153, 3.5 Strategist scope review

[153/3.5#1] ### 3.5 Strategist scope review
[153/3.5#2] `GOVERNANCE.md` §1.3 asks for review by Strategist and Red-Team; the operator's words set the cross-family red-team as "a minimum", not a replacement. So `request_review` with `spec` runs two tool-less seats in one record: the `red-team` seat on a foreign family (§3.2) and a `strategist` scope seat on any family. When the strategist seat shares the author's family the record labels it `homogeneous` (`[H-008]`); the review itself never blocks anything (`[H-008]` "Never block"): only the approval transition waits, on the red-team condition and an answered strategist seat. A strategist seat that fails is rerun alone (§4 `strategist-unanswered`), never escalated to a Panel. A Council (§3.3) and a Panel carry their own strategist seat. OD-7 confirms this reading.

## spec 153, 3.6 One verifier, every surface

[153/3.6#1] ### 3.6 One verifier, every surface
[153/3.6#2] One function, `spec_review::verify(spec, repo) -> Effective`, beside the family table in `delphi-engine`, pure over committed files (no daemon, no network). It returns `approved`, `approved_unreviewed` (status says approved, evidence fails, with the reason and the four ways to supply it), or the declared status. It judges a spec under `specs/` numbered above 153; drafts, older specs and `specs/external/` (until 153-A1) pass through unjudged. Every surface calls it and none re-implements it:
[153/3.6#3] - `delphi lint --repo` check `spec-review` (a failure, OD-4) and `delphi check spec <file> --repo <dir>`;
[153/3.6#4] - `forge preflight`'s `spec-approved` row and `delphi merge`'s spec checks (`merge/check.rs`);
[153/3.6#5] - the MCP tools `specs_status` and `specs_show` (`crates/delphi-engine/src/mcp_project.rs:370`), which host agents read before building: they report `approved_unreviewed` with `buildable: false`.
[153/3.6#6] **CI runs the verifier from the base branch**, not the pull request head (`[REV-SEC-04]`): a job builds `delphi` at `origin/<base>` and runs `check spec` over the head's specs, so a pull request cannot weaken the check that judges it. The same terminal slice (CI1) adds the verifier's source (`spec_review.rs`) and the family table (`model_families.toml`) to `merge-gates.toml`, so a change to either merges only at the operator's terminal; the price is that adding a model family needs the terminal too. The existing `reviewed-by` check is unchanged.

## spec 153, 4. Availability and the Panel suggestion

[153/4#1] ## 4. Availability and the Panel suggestion
[153/4#2] The daemon, not the host, decides "available". `request_review` with `spec` and no branch runs the seats of §3.5 and writes the §3.2 record. When it cannot, it answers one `why_unavailable` and a `suggest` (`panel`, `council` when one is possible, or `rerun`):
[153/4#3] | Reason | When | Suggest |
[153/4#4] | `asking-family-unknown` | the daemon cannot resolve the asking session's family, or `author_family` is not a known family; answered before any seat runs, asking for the host's model id | council or panel |
[153/4#5] | `no-foreign-family` | `panel_foreign_family(red-team, asking_family)` finds none (`service.rs:1888`) | panel |
[153/4#6] | `foreign-budget-spent` | `[seats] max_foreign_seats` or `max_foreign_tokens` used up, or the carrier reports its quota exhausted | panel |
[153/4#7] | `foreign-not-allowed` | the operator has not said yes to spending another family's tokens for this work (§5) | panel |
[153/4#8] | `review-tool-failed` | the red-team seat ran and was `unanswered` twice | panel |
[153/4#9] | `strategist-unanswered` | the strategist seat was `unanswered` twice while the red-team seat answered | rerun: `request_review` with `spec`, `rerun: strategist`, `of: <review_id>` adds the scope seat at the same hash; never a Panel |
[153/4#10] | `no-daemon` | said by the host when no daemon answers; only a `waiver` remains, or starting the daemon | waiver |
[153/4#11] A host whose Delphi tools answer `disabled_by_operator` reports that and asks the operator; it does not route around it. The suggestion spends nothing and approves nothing.

## spec 153, 5. The host instruction

[153/5#1] ## 5. The host instruction
[153/5#2] One constant, `SPEC_REVIEW_RULE` in `host_guidance.rs`, said word for word in the CLAUDE.md template, `SKILL_MD`, `INSTRUCTIONS` and `delphi_md` for every host (`claude-code`, `copilot`, `codex`, `gemini`, `agy`), the generated `ecosystem/` files, `AGENTS.md` and `agents/architect/AGENT.md` §3. It is a constraint, not a grant. Draft text:
[153/5#3] > **Approving a spec** (`specs/153`): before the operator approves a spec or an amendment, it needs a `red-team` read by a model family other than its author's and yours, with a strategist scope read (`request_review` with `spec`), or a full Council; an edit after the read needs a read of the change. It spends another family's tokens: ask the operator first unless they have said yes for this work. If Delphi says no review is available, suggest a Panel and ask the operator to approve that substitution; the operator may also waive review by saying so. Only the session holding the operator's words writes `approved_by`, `review_exception` or a status flip; never an agent on its own. If Delphi answers `disabled_by_operator`, say so and stop. `delphi lint` and `specs_status` refuse an approval without one of these.
[153/5#4] A test in `host_guidance.rs`, like the `HEADER_RULE` test, holds every surface to it.

## spec 153, 6. Edge cases

[153/6#2] - **One family configured.** `no-foreign-family`; Panel with approval, or waiver.
[153/6#3] - **Budget spent after a review-fix edit.** The full read still counts for the text it read; the delta goes to a Panel or waiver with `covers_from`/`covers_to` (§3.1). No deadlock.
[153/6#4] - **No daemon.** Nothing can be recorded; only a waiver. Verifying never needs a daemon.
[153/6#5] - **Recording OD answers, dispositions or `Deviations`** after a review does not invalidate it (§3.1).
[153/6#6] - **A host that cannot see families.** Receipts are the daemon's; `asking_family_source: host-declared` is recorded as such.
[153/6#7] - **Specs 153 and below, drafts and external specs.** Not judged (OD-3; 153-A1).
[153/6#8] - **Unreadable Round 2** (as in Council `t_0001`): a seat that did not answer is not counted toward §3.3.

## spec 153, 7. Risks and limits

[153/7#2] 1. Records and `said` are committed Markdown: hygiene, not a boundary (§2, §3.4 residual gap).
[153/7#3] 2. `author_family` is declared; `asking_family` is the daemon's cross-check.
[153/7#4] 3. A delta read sees the diff, not the whole spec; the caps of §3.1 force a full read after two hops or half the lines.
[153/7#5] 4. Cost: each approval spends one foreign seat and one strategist seat for the full read, typically plus one delta read. **Forecast** (dated 2026-12-11, check on 2027-01-15): 1-3 approvals a day, typically one delta read each. **Tripwire:** more than one `covers_from` waiver a week means the delta path is too costly or failing, and this section is reopened.

## spec 153, 8. Slices

[153/8#3] | V0 | Frontmatter schema (`author_family`, `review_exception`, record schema), the review hasher and section grammar (§3.1), and `spec_review::verify` with unit tests; wired to nothing yet. | `crates/delphi-engine`, `schemas/` | ordinary |
[153/8#4] | R1 | `request_review` with `spec` (and `since`, `rerun: strategist`): red-team and strategist seats, the §3.2 record, `why_unavailable` and `suggest` (§4). | `crates/delphi-engine` | ordinary |
[153/8#5] | L1 | Wire `verify` to every surface of §3.6: lint `spec-review`, `check spec`, `forge preflight`, `specs_status`, `specs_show`. | `crates/delphi/src/lint.rs`, `check.rs`, `forge_preflight.rs`, `crates/delphi-engine/src/mcp_project.rs` | ordinary |
[153/8#6] | H1 | `SPEC_REVIEW_RULE` on every surface of §5, its test, regenerated `ecosystem/`, `AGENTS.md`, `agents/architect/AGENT.md` §3; `docs/guides/` page on approving a spec. | `crates/delphi-engine/src/host_guidance.rs`, `mcp_host.rs`, `mcp_hosts.rs`, `host_install.rs`, `docs/` | ordinary |
[153/8#7] | CI1 | The base-branch verifier job, and `merge-gates.toml` listing `spec_review.rs` and `model_families.toml` (§3.6). Gate paths only. | `.github/workflows/ci.yml`, `merge-gates.toml` | operator at a terminal, alone |
[153/8#8] | M1 | `delphi merge`: the verifier in its spec checks and the `--all`/`--auto` refusal of §3.4. | `crates/delphi/src/merge/**` | operator at a terminal |
[153/8#9] | C1 | Charter: `GOVERNANCE.md` §1.3's sentence on review becomes: "Above `specs/153` a spec or amendment is approved only on a review on the record of the text approved: a `red-team` read by another model family with a strategist scope read, or a full Council; where neither is available, a Panel the operator approves; or the operator's quoted waiver. `delphi lint` and base-branch CI enforce it (`specs/153`)." Status line v1.0; REVIEW invariant row ◐ to ✅; orchestrator excerpt under half the charter (`pack_size_tests`). | `GOVERNANCE.md`, `REVIEW.md` | operator at a terminal, alone |
[153/8#10] Order: V0, then R1 (the minimum must be obtainable before it is required), then L1, then H1 (hosts are told what L1 already enforces), then CI1 and M1 (the terminal slices), then C1 (the charter states what the code enforces). L1 ships as a failure at once (OD-4).

## spec 153, 9. Acceptance Criteria

[153/9#2] 1. **AC-1.** A spec above 153 with `status: approved` and none of §3's evidence fails `delphi lint --repo .` (`spec-review`) and shows `approved_unreviewed`, `buildable: false` in `specs_status` and `specs_show`.
[153/9#3] 2. **AC-2.** A `red-team` record whose `served_family` resolves to the family of `author_family` or `asking_family`, whose `outcome` is `unanswered`, whose `scope` seat did not answer, whose verdict is `reject`, whose `subject` is another spec, or with an undispositioned P0, does not count; one that differs from both, with both seats answered and `accept`, does.
[153/9#4] 3. **AC-3.** Any edit after a counted review, other than §3.1's exclusions, makes it not count until a delta read or a `covers_from`/`covers_to` exception ends the chain at the new hash; editing `status`, `approved_by`, an "as recommended" OD answer line, a `Review of` section or `Deviations` does not.
[153/9#5] 4. **AC-4.** A `council` record with one family, or fewer than two answering seats, does not count; a three-seat daemon Council with two families heard does, also when `author_family` is unknown.
[153/9#6] 5. **AC-5.** A `panel` citation counts only with `review_exception.kind: panel`, a non-empty `said` and a listed `why_unavailable`; a `waiver` with `said` passes with `reviewed_by: []`.
[153/9#7] 6. **AC-6.** `request_review` with `spec` on a one-family machine answers `suggest: panel`, `no-foreign-family`, and spends nothing; without the operator's yes it answers `foreign-not-allowed`.
[153/9#8] 7. **AC-7.** `SPEC_REVIEW_RULE` appears word for word on every surface of §5; the test fails when one drops it.
[153/9#9] 8. **AC-8.** A `council` or `panel` record about another spec, with a stale hash, a `reject` verdict or no answered strategist seat does not count; a delta chain of three hops or past 50% of lines does not count; a `Review of` section with more than one paragraph of prose, a heading, or a list item not of the disposition form fails.
[153/9#10] 9. **AC-9.** Specs 153 and below, drafts and `specs/external/` are not judged; spec 153 itself passes the section grammar of §3.1.
[153/9#11] 10. **AC-10.** A pull request that weakens `verify` and approves a spec in the same change still fails CI, since CI runs the base branch's verifier (CI1).
[153/9#12] 11. **AC-11.** `delphi merge --all` and `--auto` skip a pull request that modifies an approved spec or touches `approved_by` or `review_exception` (M1).
[153/9#13] 12. **AC-12.** `request_review` with `spec` from a session whose family cannot be resolved answers `asking-family-unknown` and runs no seat; a strategist seat unanswered twice answers `strategist-unanswered` with `suggest: rerun`, never `panel`.

## spec 153, 10. Verification Plan

[153/10#2] Unit tests of `verify` per AC-1 to AC-5, AC-8 and AC-9 with fixture records (spec 153's own text is one fixture); engine tests for AC-6 and AC-12 with a one-family table and a failing seat; the `host_guidance.rs` surface test for AC-7; a CI dry run for AC-10; a `merge::fake` case for AC-11. **Bootstrap.** Spec 153 cannot pass its own check before it is built. It is approved under the rule as the operator applies it by hand today: a cross-family red-team read and a strategist read of the final text, dispositioned here, and an approval that quotes the operator. Once R1 is built, its integration test is a `request_review` with `spec` on this spec, its record committed and cited here.

## spec 153, 11. Decisions for the operator

[153/11#3] | OD-1 | Does an unresolved red-team P0 block approval, or must it only be answered? | Answered: each P0 gets a disposition line (applied or rejected with a reason); the lint checks the count; the operator judges the reasons. |
[153/11#4] | OD-2 | Is approving a Panel the same act as a waiver? | No: two kinds, because a Panel approval keeps a review on the record and a waiver does not. One operator sentence may give either; it says which. |
[153/11#5] | OD-3 | Specs 148-152 were approved without review or quoted waiver. Reopen them? | No: list them in the C1 pull request; the operator may waive retroactively in one sentence. |
[153/11#6] | OD-4 | `spec-review` a failure at once, or a warning for one release like `specs/124` OD-4? | A failure at once: the operator said "hard", and only approvals above 153 are judged. |
[153/11#7] | OD-5 | Which Council counts as "full": the §3.3 thresholds (3 seats, 2 answering, 2 families)? | Yes as written. |
[153/11#8] | OD-6 | Must the `red-team` reader differ from the author's family only, or also from the asking session's? | Both (§2), since `author_family` is self-declared. |
[153/11#9] | OD-7 | Is the strategist scope read (any family) required alongside the cross-family red-team read, as `GOVERNANCE.md` §1.3 asks (§3.5)? | Yes; a strategist failure is rerun, not escalated. "At a minimum" adds to §1.3, it does not drop the strategist; one `request_review` runs both seats. |
[153/11#10] **OD-1 to OD-6 answered by the operator, 2026-12-11** (verbatim: "Accept all six (Recommended)"): as recommended.
[153/11#11] **OD-7 answered by the operator, 2026-12-11** (verbatim: "138a-A1 is approved as is 153"): as recommended.

## spec 153, 13. Amendment 153-A3 (draft, 2026-12-12): operator rulings that name what they rule on

[153/13#1] ## 13. Amendment 153-A3 (draft, 2026-12-12): operator rulings that name what they rule on
[153/13#2] **Status: draft.** Drafted by an architect agent on 2026-12-12, on the operator's words about 153-A2, verbatim: "split it and fix the p0". It holds the material moved out of 153-A2 (its former item 8), rebuilt so that the fourth read's P0 (`t_0012`) is closed. It goes to a Council (§3.3) after 0.7.3 (OD-B4). Sections 1 to 12 keep their text, except where §13.2 says how to read them.

## spec 153, 13.1 Problem

[153/13.1#2] 1. **The words need not approve.** Under 153-A2's former item 8, `said` had only to *contain* a record's id. So "do not count red-team:t_0042" passed.
[153/13.1#3] 2. **The ruling did not bind the record.** `record_blake3` was the spec's reviewed hash, copied from the record, not a digest of the record itself. A ruling survived replacing the record at the same id. Updating the hash fields let the same words follow a new revision. The hand rule kept the SHA outside `said`.
[153/13.1#4] 3. **The approved §3.4 counts a Panel on generic words** that do not name the Panel (third read, P0).
[153/13.1#5] 4. **153-A2 item 6 fails closed.** No host-declared record counts, and every record is host-declared until 153-A2 OD-A7 is built. The operator needs a checked way to rule that one read counts, without making the review stale (third read, P1). This is that way.

## spec 153, 13.2 The change

[153/13.2#2] 1. **Rulings are `review_exception` entries** in the front matter, which §3.1 item 1 already leaves out of the review hash.
[153/13.2#3] - `review_exception` is one entry (the map §3.4 shows) or a list of entries. A single map is one entry under exactly the same rules: nothing is grandfathered. A single-map `panel` entry with no `record`, or with words that are not a ruling clause, fails.
[153/13.2#4] - A list holds at most one `waiver` entry, at most one `panel` entry, and at most one `counts` entry per record.
[153/13.2#5] - A ruling written in the body or in a `Review of` section is not a ruling. It fails §3.1's section grammar there.
[153/13.2#6] | Kind | Fields | What it does |
[153/13.2#7] | `counts` | `record`, `record_b3`, `reviewed_b3`, `said`, `on` | lifts the provenance rule (item 3) for the one record it names |
[153/13.2#8] | `panel` | `record`, `record_b3`, `reviewed_b3`, `why_unavailable`, `said`, `on` | approves the substitution of the one Panel it names (§3.4, item 4) |
[153/13.2#9] | `waiver` | `covers_to`, `covers_from` (delta only), `said`, `on` | waives review of the text whose review hash is `covers_to` |
[153/13.2#10] - `record` is the record's canonical id: `red-team:<review_id>`, `council:<council_id>` or `panel:<council_id>`. A path is not accepted.
[153/13.2#11] - `record_b3` is BLAKE3 over the record file's bytes, with LF line endings. It is the record's own immutable digest.
[153/13.2#12] - `reviewed_b3` is the spec hash the record read: its `subject_blake3`.
[153/13.2#13] - For `waiver`, `covers_to` is now always required. A waiver binds the text it waives, and a later edit needs new words.
[153/13.2#14] 2. **The ruling clause** (OD-B1). `said` holds the operator's words, verbatim. It must contain exactly one ruling clause, and the clause must match the entry:
[153/13.2#20] - L1's `check spec` prints the clause each ruling would need, built from the committed files, so the operator can say it. Nothing prints or writes a clause into `said` for them.
[153/13.2#21] 3. **What the verifier checks** (A3-V1, in `spec_review::verify`). For every `counts` and `panel` entry:
[153/13.2#22] - the clause matches the entry's kind, `record`, `record_b3` and `reviewed_b3`;
[153/13.2#23] - `record_b3` equals the digest of the record file as committed. **A record replaced at the same id, even with the same `subject_blake3`, fails.**
[153/13.2#24] - `reviewed_b3` equals the record's `subject_blake3`;
[153/13.2#25] - the record is cited in `reviewed_by`, and its `subject` is this spec;
[153/13.2#26] - the record's place in a chain ending at the current hash, by §3.1, is unchanged.
[153/13.2#27] **Changing a hash field to follow a new revision while keeping `said` fails**, because the words carry the digests. A delta read is a new record with its own id and digest, so it needs its own ruling when it is host-declared. A ruling on the full read covers that read only. Delta chaining is not replay.
[153/13.2#28] 4. **What `counts` lifts** (OD-B3). Exactly one condition: 153-A2 item 6's provenance rule, for one record whose `asking_family_source` is `host-declared`.
[153/13.2#29] - **Unknown source:** `asking_family_source` absent or unknown. This is a malformed record, which no ruling lifts. Rerun the read.
[153/13.2#30] - **Unknown lineage:** a `served_family` or `asking_family` the family table cannot map. This never counts, with or without a ruling.
[153/13.2#31] - Nor does a ruling make a same-family, substituted (`family_substituted: true`), unanswered or `reject` record count.
[153/13.2#32] - **Substitution is persisted.** §3.2's record also carries `family_requested`, `family_substituted` and `cross_family`, from the receipt (a reading of §3.2, written by R1). The verifier rejects a record with `family_substituted: true`.
[153/13.2#33] - §3.3's exception stands: an unknown `author_family` does not stop a Council. A `counts` entry on a Council record lifts only its provenance.
[153/13.2#34] 5. **§3.4 reads so: a Panel substitutes only as a separate Panel.** A `panel` citation counts only with a `panel` entry that names that Panel record and meets item 3, and with all of §3.4 unchanged: a `why_unavailable` from §4's list, and a Panel record that is itself valid, including the verdict rule. A `reject` verdict still disqualifies. No ruling turns a failed red-team or Council record into a Panel: only a separate, valid Panel record, under §4's unavailability, may substitute (153-A2 OD-A2). The strategist scope seat (§3.5) needs no ruling, since OD-7 allows it on any family.
[153/13.2#35] 6. **Who writes.** §1.2 reads: no agent writes any `review_exception` entry: `counts`, `panel` or `waiver`. A subagent drafts around them. The front-matter placement keeps the review hash still. It does not prove the words are the operator's: §3.4's residual gap and its merge binding stand unchanged, and M1 refuses `--all` and `--auto` for a pull request that touches `review_exception`.
[153/13.2#36] 7. **Hand evidence is kept apart from committed citations.** Before V0, and for specs the verifier does not judge (153 and below, drafts, `specs/external/`), the hand rule of 153-A2 item 6 may also be written as an entry:
[153/13.2#37] - `kind: counts`, `record: ask:<ask_id>`, `revision: <full commit SHA>`, and `said` containing `counts ask:<ask_id> at <SHA, at least 12 hex characters>`, under item 2's negation rule.
[153/13.2#38] - An `ask:` id is never cited in `reviewed_by`, which holds committed records only.
[153/13.2#39] - The verifier never counts an `ask:` entry. A judged spec whose only evidence is `ask:` entries is `approved_unreviewed`.
[153/13.2#40] 8. **Order.** A3-V1 follows V0, and merges before L1 exposes approvals on any surface, and before CI1 makes `spec_review.rs` a gate path. If R1 is unbuilt, A3-V1 tests with fixture records.

## spec 153, 13.3 Authority

[153/13.3#3] - A `counts` entry lifts one condition for one record, named by id and two digests. It never lifts lineage, substitution, family, answer or verdict rules.
[153/13.3#4] - Naming the record narrows §3.4's Panel approval.
[153/13.3#6] - Rulings bind only through the operator's merge (§3.4). No agent writes one (item 6).

## spec 153, 13.4 Acceptance criteria

[153/13.4#2] - **AC-A3-1 (A3-V1).** A `counts` entry whose clause matches its kind, `record`, `record_b3` and `reviewed_b3` makes a host-declared red-team, delta or Council record count, when every other §3.2 or §3.3 condition holds. The following all fail:
[153/13.4#6] - a clause for another kind or another record.
[153/13.4#7] - **AC-A3-2 (A3-V1).** **Same-hash record replacement:** the record file at the same id is rewritten with the same `subject_blake3` but another verdict or other findings. Its digest no longer matches `record_b3`, and the citation fails.
[153/13.4#8] - **AC-A3-3 (A3-V1).** **Changed-revision replay:**
[153/13.4#9] - The spec is edited, the record is replaced, and the entry's `record_b3` and `reviewed_b3` are updated with `said` unchanged. This fails.
[153/13.4#10] - A waiver whose `covers_to` is updated to a new hash with `said` unchanged fails.
[153/13.4#11] - A full read with its ruling plus a delta read with its own ruling, chaining to the current hash, passes. The same chain without the delta's ruling fails.
[153/13.4#12] - **AC-A3-4 (A3-V1).** A `counts` entry does not make count:
[153/13.4#13] - a record with absent or unknown `asking_family_source`;
[153/13.4#14] - one with an unmapped family;
[153/13.4#15] - one with `family_substituted: true`;
[153/13.4#16] - a same-family, unanswered or `reject` record.
[153/13.4#17] A Council with unknown `author_family`, two families heard and a valid `counts` entry passes.
[153/13.4#18] - **AC-A3-5 (A3-V1).** A `panel` citation passes only with an entry that names the Panel and meets item 3, plus a listed `why_unavailable` and a valid Panel record with the verdict rule met. Missing any one of these fails, even with a matching clause. A single-map `review_exception` with `kind: panel` and `said: "the Panel counts"` fails.
[153/13.4#19] - **AC-A3-6 (A3-V1).** A `counts` or `panel` entry whose record is not in `reviewed_by`, or whose `subject` is another spec, fails. An `ask:` id in `reviewed_by` fails. A judged spec with only `ask:` entries is `approved_unreviewed`.
[153/13.4#20] - **AC-A3-7 (A3-V1).** Adding or changing any `review_exception` entry leaves the review hash unchanged (AC-3 holds). A ruling written in a `Review of` section fails that section's grammar (§3.1, AC-8).
[153/13.4#21] - **AC-A3-8 (A3-V1).** A `waiver` without `covers_to`, or whose `covers_to` is not the current hash (directly, or through the §3.1 delta rule with `covers_from`), fails.

## spec 153, 13.5 Slices

[153/13.5#5] A3-V1 merges after V0, before L1 and before CI1 (item 8). If V0 is unbuilt, the two can share one same-spec pull request, V0 first.

## spec 153, 13.6 Decisions for the operator

[153/13.6#4] | OD-B1 | What must the operator's words contain? | A fixed ruling clause naming kind, canonical record id, the record's digest and the reviewed hash (16 hex each), in a sentence with no negation word. Rejected: free words that contain the id, which is the fourth read's P0. |
[153/13.6#6] | OD-B3 | What does `counts` lift? | `host-declared` provenance only. Absent or unknown source, and unknown lineage, never count by a ruling. |
[153/13.6#7] | OD-B4 | How is 153-A3 approved? | By a Council (§3.3) after 0.7.3, whose `red-team` seat is the one 153-A2 A2-K1 provides (`ask_family` with `seat: red-team`), on a family other than the author's and the host's, with a strategist seat. Its findings are dispositioned here. A waiver is not recommended for a change to how approvals are checked. |
[153/13.6#8] | OD-B5 | Where does a ruling live? | A `review_exception` entry, already outside the hash and under M1 and §3.4. Rejected: a sibling ruling file under `missions/*/reviews/`, which needs a new path, a new M1 refusal clause, and still a pointer in the spec. |

## spec 153, 13.7 Simpler Alternative Considered

[153/13.7#2] No rulings at all: host-declared records never count until 153-A2 OD-A7 binds the asking family. Rejected for now, because until OD-A7 every record is host-declared, so §3.2's minimum would be unusable and every approval above 153 would rest on a waiver. If OD-A7 is built first, this amendment shrinks to items 1, 2, 5 and 8 (Panel naming and waiver binding). The Council should weigh that order.

## spec 153, 14. Amendment 153-A4 (approved 2026-12-18): a family is the served model's lineage, never the CLI's

[153/14#3] Revision 2 (2026-12-18) answers red-team read t_0012: A4 classifies the reviewer's family only, an unmapped or unreported model is `unknown`, and the acceptance criteria are split between the `ask_family` answer now and V0's verifier.
[153/14#5] Revision 4 (2026-12-18) answers red-team read t_0031: the operator accepted the residual that a carrier-reported model counts (OD-C1); conflicting model reports in one stream make the served model `unknown` and the read ineligible; a foreign disclosed fallback never counts; and a `counts` ruling is tested to permit only an otherwise eligible record. The Copilot session's read of revision 3 (posted on PR #1305) found that a disclosed mismatch must stay the `model_mismatch` error of `specs/051` and `specs/091`, not a returned substitution; item 4 now says so.
[153/14#7] **What it states.** §2 item 1 says two carriers of one lineage are one family. This amendment states the converse as a rule:
[153/14#8] 1. **One CLI can carry several families.** A carrier (a CLI or endpoint) is not a family. Copilot CLI, for example, serves Claude, GPT and Gemini models. Which family served a seat is decided only from the seat's `served_model` in its receipt, through the family table (`specs/091` SR-2), never from the carrier, the endpoint name or the CLI the asking session runs in.
[153/14#9] - **Which table.** `cross_family` and every approval check (§3, V0) resolve families through the shipped table only (`crates/delphi-engine/src/model_families.toml`, gated by CI1 and read by CI from the base branch). The workspace override `model-families.toml` may serve routing and display. It never changes `cross_family` or the verifier, and a model only the override knows is `unknown` for them. The author's, the asker's and the reviewer's families resolve on that one table.
[153/14#10] 2. **A true second family is cross-family, whatever carried it.** A `red-team` read served by a Gemini model through Copilot is cross-family for a Claude author and a Claude asker, exactly as one served through agy is. A read served by a Claude model through Copilot is not, whatever CLI carried it. Being cross-family is one condition of §3.2; every other condition stays (item 5).
[153/14#11] 3. **The same CLI as the asker does not matter.** A host session running in Copilot CLI may ask for a read that Copilot serves on another family's model. That read is cross-family when the served family differs from `author_family` and from `asking_family` (§2, OD-6).
[153/14#12] 4. **The served identity.**
[153/14#13] - The receipt's served model is what the carrier reported (`carrier_claimed`, `seat.rs`; `specs/091` SR-1), never the model's own words and never the request. This holds for every carrier alike: A4 ranks no carrier's report above another's and adds no trust to any.
[153/14#14] - It must be a concrete model id that the family table maps to one known family. An alias or router label the table does not map (for example `auto`) is `unknown`.
[153/14#16] - A substitution the receipt shows is judged by the served family. Requested Gemini and served Claude is the same family as a Claude author, never cross-family.
[153/14#18] - **Which report binds.** Every event in the launch's stream that names a model is a report. Which Copilot events carry one is not verified, and the slice lists them from fixtures. The model the launch named is not a report. The served model is bound only when every report of the launch names the same concrete model id. When reports name two or more models (for example a Gemini report early and a Claude report with the answer), the served model is `unknown`, and the receipt keeps the ids as `served_model_reports`. The read is not eligible: it is never `cross_family: true` and never counted, with or without a ruling.
[153/14#19] - **From stream to answer.** When the stream reports no model, the receipt has no served model and the read is `unknown`. When the stream reports another model than the launch named (a mismatch the carrier disclosed), the seat ends with `model_mismatch`, an error, as `specs/051`'s parser and `specs/091` already make it (`harness.rs`, `Event::Result` with `subtype: "model_mismatch"`; the seat event's `outcome: "model_mismatch"`). No answer is returned as review evidence. The receipt records the requested and the served model, and a `model_mismatch` seat never counts and is never `cross_family: true`. A4 changes nothing in that rule.
[153/14#20] - **Accepted residual (OD-C1).** A carrier-reported model counts as the served identity, through the shipped family table, without proof that the carrier served it. A carrier that reports one model while serving another defeats this on any carrier. For example, if a carrier reported Gemini and served Claude, a Claude author and asker could get a qualifying record from their own family. Delphi has no evidence bound to the answer that is stronger than the carrier's report. The operator accepted this residual on 2026-12-18 (OD-C1), so that red-team reads stay usable on agy, Copilot and Claude alike. A4 ranks no carrier's report above another's.
[153/14#21] 5. **What A4 does not change.** It changes how the reviewer's family is classified, and nothing else.
[153/14#22] - `author_family` stays declared (§2 item 1).
[153/14#23] - `asking_family` stays the host's own word until 153-A2 OD-A7 (§12.2 item 6).
[153/14#24] - 153-A2 item 6's fail-closed rule (no host-declared record counts) and 153-A3's rulings stand.
[153/14#25] - A read that is cross-family under A4 but fails any of those is not approval evidence.
[153/14#26] - **Stages.** Until §13 is approved, no host-declared record counts, and an approval above 153 rests on a waiver (§12.2 item 6). Once §13 is in force, a host-declared record counts only with its own `counts` entry (§13.2 items 3 and 4). Once OD-A7 is built, a record whose asking family the daemon derived is not host-declared. A4 adds no stage and changes none.
[153/14#27] - **A provenance ruling vouches for no reviewer.** A `counts` entry (§13.2) lifts only the asker's provenance. The served identity is judged by item 4 whatever any ruling says. Once §13 is in force, a matching `counts` entry makes an otherwise eligible host-declared record count. It never rescues a missing, unmapped or conflicting served identity, or a substituted read (153-A4-9).
[153/14#28] - **For OD-A7, when it is built.** A registered host connection authenticates the carrier, not the model behind it. For a CLI that carries several families (item 1), registration alone never sets `asking_family` or raises `asking_family_source`; that needs a session model established apart from the carrier's name. OD-A7's amendment carries the negative test: a Copilot-registered session with no such model stays host-declared or unknown.
[153/14#32] | OD-C1 | Red-team read t_0031 (P0): a carrier's report of the model it served counts as cross-family evidence without proof. Require evidence bound to the answer for automatic counting, or accept the residual? | Accept the residual: "A carrier-reported model counts, through the shipped family table; the risk is stated in the spec. Red-team reads stay usable on agy, Copilot and Claude alike." (item 4). Rejected: evidence bound to the answer, which no carrier offers today, so every approval above 153 would rest on a waiver. |
[153/14#33] **OD-C1 answered by the operator, 2026-12-18** (verbatim: "Accept the residual (Recommended)"): as recommended.
[153/14#36] | 153-A4-1 | `ask_family`, with a receipt of a Gemini model served through Copilot and a Claude host, answers `cross_family: true`. | `copilot_carried_gemini_read_is_cross_family_for_a_claude_host` |
[153/14#37] | 153-A4-2 | The same with a Claude model served through Copilot answers `cross_family: false`. | `copilot_carried_claude_read_is_same_family` |
[153/14#38] | 153-A4-3 | A receipt with no reported model gives `family_served: unknown` and never `cross_family: true`, whatever was requested. | `receipt_without_served_model_is_unknown_whatever_was_requested` |
[153/14#39] | 153-A4-4 | An alias or router label the table does not map is `unknown`, never cross-family. | `an_unmapped_alias_or_router_label_is_unknown` |
[153/14#40] | 153-A4-5 | Requested Gemini, served Claude, Claude host: `family_substituted: true` and `cross_family: false`. | `a_disclosed_substitution_is_judged_by_the_served_family` |
[153/14#41] | 153-A4-6 | Changing only the carrier or endpoint name of the same receipt changes no lineage. | `family_ignores_carrier_and_endpoint` |
[153/14#42] | 153-A4-7 (V0) | In `spec_review::verify` fixtures, with every other §3.2 condition met: a Copilot-carried Gemini record counts for a Claude author and asker; a reviewer family equal to the author's alone does not; equal to the asker's alone does not; a missing served model with a foreign requested model does not; a served `auto` (present, unmapped) with requested Gemini does not; a served model that only the workspace override maps to a foreign family does not; a host-declared record does not, whatever its served family (§12.2 item 6); a disclosed fallback whose served family is foreign to both author and asker (`family_substituted: true`) does not; a record whose served model is `unknown` from conflicting stream reports does not. | `verify_counts_a_second_family_on_the_same_cli`, `verify_refuses_reviewer_equal_to_author`, `verify_refuses_reviewer_equal_to_asker`, `verify_refuses_missing_served_identity`, `verify_refuses_an_unmapped_served_id_whatever_was_requested`, `verify_ignores_the_workspace_family_override`, `verify_a4_lifts_no_provenance_rule`, `verify_refuses_a_foreign_substitution`, `verify_refuses_conflicting_served_reports` |
[153/14#43] | 153-A4-8 | From Copilot stream fixtures to the answer: a stream with no model gives `family_served: unknown`; a stream reporting another model than the launch named ends the seat with `model_mismatch` (an error, no answer returned as evidence, never `cross_family: true`), with both models in the receipt; an override that maps a Claude model to another family changes no `cross_family`; a stream that reports a Gemini model and then a Claude model with the answer gives `family_served: unknown`, `served_model_reports` with both ids, and never `cross_family: true`. | `copilot_stream_without_model_is_unknown`, `copilot_model_mismatch_is_an_error_and_never_counts`, `cross_family_ignores_the_workspace_override`, `copilot_conflicting_model_reports_are_unknown` |
[153/14#44] | 153-A4-9 (V0, A3-V1) | Stage by stage, with a host-declared record that is otherwise eligible (served model mapped and foreign to author and asker, one consistent report, no substitution). Before §13 is in force it does not count (§12.2 item 6). Once A3-V1 is built, it counts with a matching `counts` entry. The same matching entry does not make count: the record with no served model, with an unmapped served id, with conflicting reports, or with `family_substituted: true`. | `verify_stages_a_host_declared_record`, `verify_counts_entry_permits_an_eligible_record`, `verify_counts_entry_rescues_no_served_identity`, `verify_counts_entry_rescues_no_substitution` |
[153/14#50] - What the Copilot harness does today on a launch-versus-stream mismatch (refuse, or record the stream's model). Item 4 fixes what the receipt must say; the slice adapts the harness if it differs.
[153/14#51] - Which events of a Copilot (or agy, or Claude) stream carry a model id. Item 4's binding rule needs every one of them; a missed one could hide a conflict.
