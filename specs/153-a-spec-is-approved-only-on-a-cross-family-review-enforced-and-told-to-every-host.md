---
id: spec-153
title: "153: A spec is approved only on a cross-family review, enforced in code and told to every host"
author: architect
timestamp: "2026-12-11T10:00:00Z"
status: draft
reviewed_by: []
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [governance, review, approval, families, red-team, council, panel, lint, host-guidance]
---

# Spec 153: A spec is approved only on a cross-family review, enforced in code and told to every host

## 1. Scope & Objectives

The operator's words, 2026-12-11, said of approving a spec or a spec amendment, verbatim:

> "should need a red team review with a different family at a minimum, full council review supercedes that requirement, and if no alternate model or council is available we should suggest a panel but require operator approval. operator can waive all of it by saying so. make this rule hard and let's include it in host plugins/mcp instructions."

This spec turns those words into one rule, a record that proves it, a check that refuses without it, and one sentence every host reads.

**The rule.** A spec numbered above 153, and any amendment approved after slice L1 ships, is approved only with one of four kinds of evidence (§3):

1. **`red-team`**: a `red-team` read of the spec by a model family other than the author's, recorded by the daemon (the minimum).
2. **`council`**: a full Council (§3.2). It satisfies the rule in place of item 1.
3. **`panel`**: only when neither item 1 nor item 2 is available (§4), Delphi suggests a Panel, and it counts only with the operator's own words approving that substitution.
4. **`waiver`**: the operator's own words waiving review, quoted. Waiving needs no reason and no unavailability.

**Hard** means a check in code that fails CI (`delphi lint`, which CI runs at `.github/workflows/ci.yml:445`), not prose.

### 1.1 What is true today (cited)

- `GOVERNANCE.md:25` (§1.3): "Above `specs/134` the review is cited: `reviewed_by` names a Council or witnessed Panel whose record is committed (`specs/104` §13 G5), or the status line quotes the operator's own waiver." A witnessed Panel of two families counts; a cross-family red-team read is not required.
- Nothing requires a citation. `crates/delphi/src/lint.rs:308-313` checks only the reviews a spec cites ("nothing here requires a review"); `specs/134` §1 says the requirement is prompt-only and defers the check to `specs/133` §2.4.
- Consequently specs 148, 149, 150, 151 and 152 are `status: approved` with `reviewed_by: []` (150 has no line) and no quoted waiver in their frontmatter: they break §1.3 as written today, and nothing noticed.
- `delphi merge` reads only `status: approved` and `approved_by:` (`crates/delphi/src/merge/check.rs:131-148`, `merge/record.rs:175-195`); `forge preflight` the same (`crates/delphi/src/forge_preflight.rs:319`).
- `ask_family` seats are always role `strategist` (`crates/delphi-engine/src/service.rs:1883`), so no `ask_family` answer is a red-team read today. Its receipt names the served family from the daemon's table (`service.rs:1984-1985`) and the host's family as `host-declared` (`service.rs:2006`, derived from the self-reported `model` or the host tool name, `crates/delphi-engine/src/council_panel.rs:42-55`). The answer is kept only in the daemon's event log; nothing is committed.
- `request_review` reviews a code branch with tests and says "no gate reads it" (`crates/delphi-engine/src/mcp_host.rs:898-900`).
- A Council or Panel record (`missions/*/councils/NNN-*.md`) carries `venue`, `council_id`, `counts_as_independent_review`, `not_independent_because` and a Seats table with each seat's family and whether it answered (example: `missions/2026-11-21-one-daemon-switcher/councils/004-review-spec-136-one-daemon-per-workspace.md:31-42`).
- `ask_family` with `diff` fails on 0.7.2 with "Resource temporarily unavailable (os error 35)" (seen twice on 2026-12-11, also through a fresh `delphi mcp`); without `diff` it works. Not diagnosed here; slice R0.
- Host instructions share one constant per rule and a test holds every surface to it: `HEADER_RULE` in `crates/delphi-engine/src/host_guidance.rs:53`, tested at `host_guidance.rs:116-128` against the CLAUDE.md template, the `delphi` skill (`mcp_hosts::SKILL_MD`), the MCP `initialize` instructions (`mcp_host::INSTRUCTIONS`) and `host_install::delphi_md` for every host (`specs/087` §13.3).
- `GOVERNANCE.md` and `crates/delphi/src/merge/**` are gate paths (`merge-gates.toml`): the operator merges them at a terminal.

### 1.2 Non-Goals

- No change to who approves: approval stays the operator's (`GOVERNANCE.md` §1.1). Evidence of review is necessary, never sufficient; no review approves anything.
- No agent writes `approved_by:`, a `waiver` or a `panel` approval quote, or flips a status (`specs/135` §20.3). A subagent drafts around them.
- No proof that quoted words are the operator's: the quote is visible and reviewable, as `approved_by:` is today (§7 item 2).
- Specs numbered 153 and below are not reopened (OD-3 decides what is said about 148-152).

### 1.3 Simpler Alternative Considered

Amend `GOVERNANCE.md` §1.3 and the architect's `AGENT.md` and stop there. Rejected: §1.3 has been prose since `specs/134` and five of the last five approvals broke it (§1.1). The operator said "make this rule hard". A one-line lint that only requires `reviewed_by` to be non-empty was also rejected: it would accept a same-family Panel, which the operator's words no longer allow without their approval.

## 2. Author family

The check compares families, so it needs the author's. Two sources, both required to differ from the reviewer's:

1. **`author_family:`** in the spec's frontmatter: a family id from the daemon's family table (`crates/delphi-engine/src/model_families.toml`), written by the authoring session. `unknown` or absent: no `red-team` evidence can count; `council`, `panel` and `waiver` still can.
2. **`asking_family`** in the review record: the family the daemon derived for the session that asked for the read (today's `host_family`, with its `source`).

A `red-team` record counts only when its served family differs from both. A host that cannot tell its family leaves the line out and asks for a Council or the operator; it never guesses (§6).

## 3. Evidence (machine-checkable)

Evidence is cited in `reviewed_by:` (the existing list, `specs/104` §13 G5) with one new kind, plus one new frontmatter key for the operator's words.

### 3.1 `red-team:<id>`: a cross-family red-team read

A record at `missions/<session>/reviews/NNN-<slug>.md`, written by the daemon and committed the way a Council record is. Frontmatter:

| Key | Meaning |
| :-- | :-- |
| `review_id` | the daemon's task id (`t_NNNN`) |
| `role` | `red-team` (fixed by the daemon, never by the caller) |
| `subject` | the spec path read; `subject_blake3` its hash as read |
| `served_family`, `served_model` | from the seat's receipt (`seat::Receipt.served`), never the requested family |
| `asking_family`, `asking_family_source` | as in §2 |
| `outcome` | `answered` or `unanswered` (abstained, cut, error) |
| `findings` | count by severity (`P0`, `P1`, `P2`), the findings in the body |

It counts when: `role: red-team`, `outcome: answered`, `subject` is this spec's path, and `served_family` is a known family different from both `author_family` and `asking_family`. The hash is recorded, not compared: the spec changes when findings are applied.

### 3.2 `council:<id>`: a full Council

An existing record with `venue: daemon` (a Council, not a Panel), whose Seats table shows at least three seats, of which at least two answered, on at least two families, and at least one answering seat on a family other than `author_family`. A Council of one family is not full.

### 3.3 `panel:<id>` with `review_exception`

A Panel record (any family count) counts only with:

```yaml
review_exception:
  kind: panel            # or: waiver
  said: "<the operator's words, verbatim>"
  on: 2026-12-11
  why_unavailable: no-foreign-family   # panel only: no-foreign-family | foreign-budget-spent | review-tool-failed | no-daemon
```

`why_unavailable` copies the reason the daemon gave when it suggested the Panel (§4). `said` is written only by the session whose turn holds the operator's words.

### 3.4 `waiver`

`review_exception.kind: waiver` with `said` and `on`; `reviewed_by` may be empty. A status-line waiver in prose no longer counts above 153: the key is what the check reads.

### 3.5 The check

`delphi lint --repo` gains `spec-review` (a failure, not a warning), for every spec under `specs/` numbered above 153 whose `status` is `approved`: at least one cited item counts (§3.1-3.3) or a `waiver` exists. A failure names what is missing and the four ways to supply it. `delphi check spec <file> --repo <dir>` runs the same check on one file, so a draft can be tested before the operator is asked. `forge preflight`'s `spec-approved` row reports it. The existing `reviewed-by` check (a cited id must resolve) is unchanged.

**Amendments.** An approved spec that is amended carries an `amendments:` frontmatter list, one entry per amendment approved after L1 ships: `{id: A1, approved_by: ..., reviewed_by: [...], review_exception: ...}`, each held to §3.5. Detecting an amendment that adds no entry needs the base text, which only `delphi merge` and `forge preflight` see: slice M1.

## 4. Availability and the Panel suggestion

The daemon, not the host, decides "available". A new host tool mode, `request_review` with `spec` and no branch (`kind: spec`), runs one tool-less `red-team` seat on the spec text and writes the §3.1 record. When it cannot, it answers with `suggest: panel` and one `why_unavailable`:

| Reason | When |
| :-- | :-- |
| `no-foreign-family` | `panel_foreign_family(red-team, asking_family)` finds none (`service.rs:1888`); with one family a full Council is impossible too |
| `foreign-budget-spent` | `[seats] max_foreign_seats` or `max_foreign_tokens` is used up, or the carrier reports its quota exhausted |
| `review-tool-failed` | the seat ran and its outcome is `unanswered` twice |
| `no-daemon` | said by the host when no daemon answers; a Panel also needs the daemon, so only a `waiver` remains, or starting the daemon |

The suggestion is advice to ask the operator; it spends nothing and approves nothing. When a Council is available the reply says so, since it would satisfy the rule.

## 5. The host instruction

One constant, `SPEC_REVIEW_RULE` in `host_guidance.rs`, said word for word in the CLAUDE.md template, `SKILL_MD`, `INSTRUCTIONS` and `delphi_md` for every host (`claude-code`, `copilot`, `codex`, `gemini`, `agy`), the generated `ecosystem/` files, `AGENTS.md` and `agents/architect/AGENT.md` §3. Draft text:

> **Approving a spec** (`specs/153`): before the operator approves a spec or an amendment, it needs a `red-team` read by a model family other than its author's (`request_review` with `spec`), or a full Council. If Delphi says neither is available, suggest a Panel and ask the operator to approve that substitution. The operator may waive review by saying so. Only the session holding the operator's words writes `approved_by`, `review_exception` or a status flip; `delphi lint` refuses an approval without one of these.

A test in `host_guidance.rs`, like the `HEADER_RULE` test, holds every surface to it.

## 6. Edge cases

- **Blocking findings.** A `red-team` read with P0 findings is evidence that a review happened, not that it passed. Whether an open P0 blocks approval is OD-1; the recommendation is that each P0 needs a disposition line in the spec (applied, or rejected with a reason), checked by finding count, and the operator decides.
- **One family configured.** No `red-team` and no full Council can exist; the daemon says `no-foreign-family`; Panel with approval, or waiver.
- **Foreign budget exhausted.** `foreign-budget-spent`; the operator may raise the cap, approve a Panel or waive.
- **No daemon.** Nothing can be recorded; only a waiver. The host says so instead of reporting a review it could not get.
- **A host that cannot see families.** It never self-claims a family: receipts are the daemon's (`served_family`), and `asking_family_source: host-declared` is recorded as such. An `author_family` the author cannot state is left out (§2).
- **Specs 153 and below.** Untouched by the check (OD-3).
- **Unreadable Round 2** (as in Council `t_0001`): a seat that did not answer is not counted toward §3.2.

## 7. Risks and limits

1. A committed record is Markdown and could be hand-edited; the check trusts the committed text, as the `reviewed-by` check does today. Reviewers see the diff. A signed record is out of scope.
2. `said` and `approved_by` are unverifiable quotes. The rule makes them visible and structured, not provable.
3. `author_family` is declared by the author; §2 item 2 is the cross-check.
4. Costs: each approval spends one foreign seat at least. The operator's waiver bounds it.

## 8. Slices

| Slice | What | Paths | Gate |
| :-- | :-- | :-- | :-- |
| C1 | Charter: `GOVERNANCE.md` §1.3 replaces the sentence of §1.1 with: "Above `specs/153` a spec or amendment is approved only on a review on the record: a `red-team` read by another model family, or a full Council; where neither is available, a Panel the operator approves; or the operator's quoted waiver. `delphi lint` enforces it (`specs/153`)." Status line v1.0; REVIEW invariant row ◐ to ✅. Keep the orchestrator excerpt under half the charter (`pack_size_tests`). | `GOVERNANCE.md`, `REVIEW.md` | operator at a terminal, alone |
| R0 | Diagnose and fix `ask_family` with `diff` failing with os error 35 (EAGAIN) on 0.7.2; a test reproduces it first. | `crates/delphi-engine` | ordinary |
| R1 | `request_review` `kind: spec`: one tool-less `red-team` seat, the §3.1 record written by the daemon, `suggest: panel` with `why_unavailable` (§4). | `crates/delphi-engine`, `schemas/` | ordinary |
| L1 | `spec-review` lint (§3.5), `author_family`, `review_exception`, `amendments` keys; `schemas/` frontmatter; `check spec`; `forge preflight` row. Depends on R1 for the record format. | `crates/delphi/src/lint.rs`, `check.rs`, `forge_preflight.rs`, `schemas/` | ordinary |
| H1 | `SPEC_REVIEW_RULE` and every surface of §5, test, regenerated `ecosystem/`, `AGENTS.md`, `agents/architect/AGENT.md` §3. | `crates/delphi-engine/src/host_guidance.rs`, `mcp_host.rs`, `mcp_hosts.rs`, `host_install.rs` | ordinary |
| M1 | `delphi merge` and `forge preflight`: a pull request that changes an approved spec above 153 beyond its Deviations adds an `amendments` entry that passes §3.5. | `crates/delphi/src/merge/**` | operator at a terminal |
| D1 | `docs/guides/` page on approving a spec; `docs/reference` regenerated. | `docs/` | fast path |

Order: R0 and R1 first (the minimum must be obtainable before it is required), then L1, H1 and D1, then C1 (the charter states what the code already enforces); M1 last. L1 ships as a failure at once (OD-4).

## 9. Acceptance Criteria

1. **AC-1.** A spec above 153 with `status: approved` and none of §3's evidence fails `delphi lint --repo .` with check `spec-review`.
2. **AC-2.** A `red-team` record whose `served_family` equals `author_family` or `asking_family`, or whose `outcome` is `unanswered`, does not count; one that differs from both does.
3. **AC-3.** A `council` record with one family, or fewer than two answering seats, does not count; a three-seat daemon Council with two families heard does.
4. **AC-4.** A `panel` citation counts only with `review_exception.kind: panel`, a non-empty `said` and a `why_unavailable` from the closed list.
5. **AC-5.** A `waiver` with a non-empty `said` passes with `reviewed_by: []`.
6. **AC-6.** `request_review` with `spec` on a one-family machine answers `suggest: panel`, `why_unavailable: no-foreign-family`, and spends nothing.
7. **AC-7.** `SPEC_REVIEW_RULE` appears word for word on every surface of §5; the test fails when one drops it.
8. **AC-8.** `ask_family` with `diff` answers on a two-family machine (R0).
9. **AC-9.** Specs 153 and below are not judged by `spec-review`.

## 10. Verification Plan

Unit tests in `lint.rs` per AC-1 to AC-5 and AC-9 with fixture records; an engine test for AC-6 with a one-family table; the `host_guidance.rs` surface test for AC-7; a reproduction test for AC-8. One live run: `request_review` with `spec` on this spec, its record committed and cited here before the operator is asked to approve it.

## Options considered

1. **Conventional (chosen): a lint over committed records.** The check reads `reviewed_by`, records under `missions/` and `review_exception`, and fails CI. Tested by AC-1 to AC-5 with fixtures.
2. **Remove a constraint (no committed record; trust the daemon's event log).** `delphi merge` would ask a running daemon whether a receipt exists. Rejected: the merge must not depend on one operator's running instance (`GOVERNANCE.md` §1.1, `specs/094`), and CI has no daemon. Tested by: none needed; it fails the §1.1 requirement on its face.
3. **Named method (fitness function in the merge gate).** Put the whole check in `delphi merge` as a refusal. Rejected as the primary: `merge/**` is a gate path, so every tuning would need the operator at a terminal, and CI already blocks on the lint. Kept only for amendments (M1), where the base text is needed. Tested by a `merge::fake` forge case.

## 11. Decisions for the operator

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Does an unresolved red-team P0 block approval, or must it only be answered? | Answered: each P0 gets a disposition line (applied or rejected with a reason); the lint checks the count; the operator judges the reasons. |
| OD-2 | Is approving a Panel the same act as a waiver? | No: two kinds, because a Panel approval keeps a review on the record and a waiver does not. One operator sentence may give either; it says which. |
| OD-3 | Specs 148-152 were approved without review or quoted waiver. Reopen them? | No: list them in the C1 pull request; the operator may waive retroactively in one sentence. |
| OD-4 | `spec-review` a failure at once, or a warning for one release like `specs/124` OD-4? | A failure at once: the operator said "hard", and only approvals above 153 are judged. |
| OD-5 | Which Council counts as "full": the §3.2 thresholds (3 seats, 2 answering, 2 families)? | Yes as written. |
| OD-6 | Must the `red-team` reader differ from the author's family only, or also from the asking session's? | Both (§2), since `author_family` is self-declared. |

**OD-1 to OD-6 answered by the operator, 2026-12-11** (verbatim: "Accept all six (Recommended)"): each as recommended above. The spec stays a draft until it has its own review under §3 and the operator approves it.
