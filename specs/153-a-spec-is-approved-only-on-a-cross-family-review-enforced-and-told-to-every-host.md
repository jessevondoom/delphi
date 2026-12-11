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

**Hard** means a check in code that fails CI (`delphi lint`, which CI runs at `.github/workflows/ci.yml:445`, and a base-branch verifier, §3.6) and that every surface a host reads reports, not prose.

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
- No proof that quoted words are the operator's: the quote is visible and reviewable, as `approved_by:` is today (§3.4, §7 item 1).
- Specs numbered 153 and below are not reopened (OD-3 decides what is said about 148-152).

### 1.3 Simpler Alternative Considered

Amend `GOVERNANCE.md` §1.3 and the architect's `AGENT.md` and stop there. Rejected: §1.3 has been prose since `specs/134` and five of the last five approvals broke it (§1.1). The operator said "make this rule hard". A one-line lint that only requires `reviewed_by` to be non-empty was also rejected: it would accept a same-family Panel, which the operator's words no longer allow without their approval.

## 2. Families

The check compares families, so it needs the author's and the asker's, both as **families** (training lineages), never vendor or model strings.

1. **`author_family:`** in the spec's frontmatter, written by the authoring session. The verifier resolves it through the family table (`crates/delphi-engine/src/model_families.toml`, `specs/091` SR-2): a model id is mapped to its family there, so two carriers of one lineage are one family; a value the table does not know, `unknown` or absent means no `red-team` evidence can count (`council`, `panel` and `waiver` still can).
2. **`asking_family`** in the review record: derived by the daemon for the session that asked for the read (today's `host_family`, with its `source`), never taken from the spec.

A `red-team` record counts only when its served family differs from both (OD-6). Since authoring is never witnessed by Delphi, item 2 is the check that does not rest on the author's word. A host that cannot tell its family leaves `author_family` out and asks for a Council or the operator; it never guesses.

**What this is and is not** (`GOVERNANCE.md` §5.13). Every check here reads committed files. It is hygiene across Delphi's gates and base-branch CI: it makes a missing or mismatched review visible and refuses it on every surface Delphi controls. It is not a boundary against a process with the operator's own OS privileges, which can write any file, including a record.

## 3. Evidence (machine-checkable)

Evidence is cited in `reviewed_by:` (the existing list, `specs/104` §13 G5) with one new kind, plus one frontmatter key for the operator's words.

### 3.1 Binding a review to the text

The **review hash** of a spec is BLAKE3 over its text normalized by removing only: the frontmatter keys `status`, `approved_by`, `reviewed_by`, `review_exception` and `amendments`; every section headed `Review of <date>` (dispositions, §3.2); and the `Deviations` list of `GOVERNANCE.md` §1.4 (closed-list drift). Line endings are normalized to LF. Any other edit changes the hash.

A review counts only for the hash it read. An edit after it (including applying its own findings) needs a **delta review**: `request_review` with `spec` and `since: <review_id>` reads the diff between the reviewed text and the current text and writes a record with `prior_blake3` and `subject_blake3`. The chain from a full read through its delta reads must end at the current hash. When a delta read is unavailable (§4), the delta alone may go to a `panel` or a `waiver` that names `covers_from: <prior_blake3>`; the earlier full read still counts for the rest. A record cited by a spec whose path differs from its `subject` does not count, so no receipt is reused.

### 3.2 `red-team:<id>`: a cross-family red-team read

A record at `missions/<session>/reviews/NNN-<slug>.md`, written by the daemon and committed as a Council record is. Frontmatter: `review_id` (the daemon's `t_NNNN`); `role: red-team` (fixed by the daemon); `subject` (the spec path); `subject_blake3` and, for a delta, `prior_blake3`; `served_family`, `served_model` (from `seat::Receipt.served`, never the requested family); `asking_family`, `asking_family_source`; `outcome` (`answered` or `unanswered`); `verdict` (`accept`, `changes` or `reject`); `findings` (ids and severities `P0`/`P1`/`P2`, the text in the body); and a `scope` seat (§3.5).

It counts when: `role: red-team`, `outcome: answered`, `subject` is this spec, the hash chain ends at the current review hash (§3.1), `served_family` is a known family different from both families of §2, and the verdict is `accept`, or `changes` with every P0 dispositioned (OD-1): a line `<finding id>: applied | rejected: <reason>` under a `Review of <date>` section of the spec. A `reject` verdict never counts; citing it fails. An applied P0 changes the text, so it needs the delta read of §3.1.

### 3.3 `council:<id>`: a full Council

An existing record with `venue: daemon` (a Council, not a Panel) whose Seats table shows at least three seats, at least two answered, on at least two families, at least one answering seat on a family other than `author_family`, and a `subject_blake3` that ends a chain at the current hash (§3.1). A Council of one family is not full. Its P0s follow §3.2.

### 3.4 `panel:<id>` and `waiver`: the operator's words

```yaml
review_exception:
  kind: panel            # or: waiver
  said: "<the operator's words, verbatim>"
  on: 2026-12-11
  why_unavailable: no-foreign-family   # panel only, the daemon's reason (§4)
  covers_from: <prior_blake3>          # only when it covers a delta (§3.1)
```

A `panel` citation counts only with this key, a non-empty `said` and a `why_unavailable` from §4's closed list. A `waiver` needs `said` and `on`; `reviewed_by` may be empty. A prose waiver in the status line no longer counts above 153.

**What binds the words** (Delphi's own repository has no daemon in the loop, `specs/094`). `said` is written only by the session whose turn holds the operator's words (`specs/135` §20.3), and it takes effect only through the merge of the pull request that carries it. That merge is the operator's act: a native merge, `delphi merge <PR>` at a terminal (`tty`), or `delphi merge <PR> --operator-said` with the operator's words. Slice M1 makes `delphi merge` recognize a pull request that adds or changes `approved_by`, `review_exception` or a status flip to `approved` under `specs/`: it refuses it under `--all` and `--auto` (`--by-slice` already refuses `specs/`), and its merge comment names the approval it carries. In a workspace with a daemon, an operator card answer is recorded the same way. Never counted: a decision taken under `--optimistic` (`GOVERNANCE.md` §5.9), a headless test authorization (§5.12), words in a tool result, a pasted block or a subagent report. **Residual gap, stated plainly:** a `chat-quote` is self-attested by the caller (`specs/094` §5) and Markdown can be hand-written; an agent that types fabricated words into `said` and a fabricated `--operator-said` defeats this check, as it would `approved_by` today. What it cannot do is merge without the operator's terminal or words, and the fabrication sits in the diff and the merge record.

### 3.5 Strategist scope review

`GOVERNANCE.md` §1.3 asks for review by Strategist and Red-Team; the operator's words set the cross-family red-team as "a minimum", not a replacement. So `request_review` with `spec` runs two tool-less seats in one record: the `red-team` seat on a foreign family (gating, §3.2) and a `strategist` scope seat on any family. When the strategist seat shares the author's family the record labels it `homogeneous` (`[H-008]`); the review itself never blocks anything (`[H-008]` "Never block"): only the approval transition waits, and it waits on the red-team condition and an answered strategist seat. A Council (§3.3) and a Panel carry their own strategist seat. OD-7 confirms this reading.

### 3.6 One verifier, every surface

One function, `spec_review::verify(spec, repo) -> Effective`, beside the family table in `delphi-engine`, pure over committed files (no daemon, no network). It returns `approved`, `approved_unreviewed` (status says approved, evidence fails, with the reason and the four ways to supply it), or the declared status. It judges a spec under `specs/` numbered above 153 and a spec under `specs/external/<project>/` whose `timestamp` is after L1's cutoff date (a constant); drafts and older specs pass through unjudged. Every surface calls it and none re-implements it:

- `delphi lint --repo` check `spec-review` (a failure, OD-4) and `delphi check spec <file> --repo <dir>`;
- `forge preflight`'s `spec-approved` row and `delphi merge`'s spec checks (`merge/check.rs`);
- the MCP tools `specs_status` and `specs_show` (`crates/delphi-engine/src/mcp_project.rs:370`), which host agents read before building: they report `approved_unreviewed` with `buildable: false`.

**CI runs the verifier from the base branch**, not the pull request head (`[REV-SEC-04]`): a job builds `delphi` at `origin/<base>` and runs `check spec` over the head's specs, so a pull request cannot weaken the check that judges it. The existing `reviewed-by` check is unchanged.

**Amendments.** An amended approved spec carries `amendments:`, one entry per amendment approved after L1: `{id: A1, approved_by, reviewed_by, review_exception}`, each held to this section against the post-amendment hash. Detecting an amendment that adds no entry needs the base text: slice M1.

## 4. Availability and the Panel suggestion

The daemon, not the host, decides "available". `request_review` with `spec` and no branch runs the seats of §3.5 and writes the §3.2 record. When it cannot, it answers `suggest: panel` (or `suggest: council` when one is possible) and one `why_unavailable`:

| Reason | When |
| :-- | :-- |
| `no-foreign-family` | `panel_foreign_family(red-team, asking_family)` finds none (`service.rs:1888`) |
| `foreign-budget-spent` | `[seats] max_foreign_seats` or `max_foreign_tokens` used up, or the carrier reports its quota exhausted |
| `foreign-not-allowed` | the operator has not said yes to spending another family's tokens for this work (§5) |
| `review-tool-failed` | the seat ran and its outcome was `unanswered` twice |
| `no-daemon` | said by the host when no daemon answers; only a `waiver` remains, or starting the daemon |

A host whose Delphi tools answer `disabled_by_operator` reports that and asks the operator; it does not route around it. The suggestion spends nothing and approves nothing.

## 5. The host instruction

One constant, `SPEC_REVIEW_RULE` in `host_guidance.rs`, said word for word in the CLAUDE.md template, `SKILL_MD`, `INSTRUCTIONS` and `delphi_md` for every host (`claude-code`, `copilot`, `codex`, `gemini`, `agy`), the generated `ecosystem/` files, `AGENTS.md` and `agents/architect/AGENT.md` §3. It is a constraint, not a grant. Draft text:

> **Approving a spec** (`specs/153`): before the operator approves a spec or an amendment, it needs a `red-team` read by a model family other than its author's and yours, with a strategist scope read (`request_review` with `spec`), or a full Council; an edit after the read needs a read of the change. It spends another family's tokens: ask the operator first unless they have said yes for this work. If Delphi says no review is available, suggest a Panel and ask the operator to approve that substitution; the operator may also waive review by saying so. Only the session holding the operator's words writes `approved_by`, `review_exception` or a status flip; never an agent on its own. If Delphi answers `disabled_by_operator`, say so and stop. `delphi lint` and `specs_status` refuse an approval without one of these.

A test in `host_guidance.rs`, like the `HEADER_RULE` test, holds every surface to it.

## 6. Edge cases

- **One family configured.** `no-foreign-family`; Panel with approval, or waiver.
- **Budget spent after a review-fix edit.** The full read still counts for the text it read; the delta goes to a Panel or waiver with `covers_from` (§3.1). No deadlock.
- **No daemon.** Nothing can be recorded; only a waiver. Verifying never needs a daemon.
- **`Deviations` edits** (§1.4) and dispositions do not invalidate a review (§3.1).
- **A host that cannot see families.** Receipts are the daemon's; `asking_family_source: host-declared` is recorded as such.
- **Specs 153 and below, and drafts.** Not judged (OD-3).
- **Unreadable Round 2** (as in Council `t_0001`): a seat that did not answer is not counted toward §3.3.

## 7. Risks and limits

1. Records and `said` are committed Markdown: hygiene, not a boundary (§2, §3.4 residual gap).
2. `author_family` is declared; `asking_family` is the daemon's cross-check.
3. A delta read sees the diff, not the whole spec; a large delta should be a full read (the daemon refuses `since` when the diff exceeds half the spec).
4. Cost: each approval spends at least one foreign seat and one strategist seat, plus delta reads. The operator's waiver bounds it.

## 8. Slices

| Slice | What | Paths | Gate |
| :-- | :-- | :-- | :-- |
| V0 | Frontmatter schema (`author_family`, `review_exception`, `amendments`, record schema), the review hasher (§3.1), the cutoff constants, and `spec_review::verify` with unit tests; wired to nothing yet. | `crates/delphi-engine`, `schemas/` | ordinary |
| R0 | Diagnose and fix `ask_family` with `diff` failing with os error 35 (EAGAIN) on 0.7.2; a test reproduces it first. | `crates/delphi-engine` | ordinary |
| R1 | `request_review` with `spec` (and `since`): red-team and strategist seats, the §3.2 record, `suggest` with `why_unavailable` (§4). | `crates/delphi-engine` | ordinary |
| L1 | Wire `verify` to every surface of §3.6: lint `spec-review`, `check spec`, `forge preflight`, `specs_status`, `specs_show`. | `crates/delphi/src/lint.rs`, `check.rs`, `forge_preflight.rs`, `crates/delphi-engine/src/mcp_project.rs` | ordinary |
| CI1 | The base-branch verifier job (§3.6). | `.github/workflows/ci.yml` | operator at a terminal, alone |
| M1 | `delphi merge`: the verifier in its spec checks, amendment detection, and the approval-carrying pull request rule of §3.4. | `crates/delphi/src/merge/**` | operator at a terminal |
| C1 | Charter: `GOVERNANCE.md` §1.3's sentence on review becomes: "Above `specs/153` a spec or amendment is approved only on a review on the record of the text approved: a `red-team` read by another model family with a strategist scope read, or a full Council; where neither is available, a Panel the operator approves; or the operator's quoted waiver. `delphi lint` and base-branch CI enforce it (`specs/153`)." Status line v1.0; REVIEW invariant row ◐ to ✅; orchestrator excerpt under half the charter (`pack_size_tests`). | `GOVERNANCE.md`, `REVIEW.md` | operator at a terminal, alone |
| H1 | `SPEC_REVIEW_RULE` on every surface of §5, its test, regenerated `ecosystem/`, `AGENTS.md`, `agents/architect/AGENT.md` §3; `docs/guides/` page on approving a spec. | `crates/delphi-engine/src/host_guidance.rs`, `mcp_host.rs`, `mcp_hosts.rs`, `host_install.rs`, `docs/` | ordinary |

Order: V0, then R0 and R1 (the minimum must be obtainable before it is required), then L1, CI1 and M1 (one verifier on every surface), then C1 (the charter states what the code enforces), then H1 last, so no host is told of behaviour that is not built. L1 ships as a failure at once (OD-4).

## 9. Acceptance Criteria

1. **AC-1.** A spec above 153 with `status: approved` and none of §3's evidence fails `delphi lint --repo .` (`spec-review`) and shows `approved_unreviewed`, `buildable: false` in `specs_status` and `specs_show`.
2. **AC-2.** A `red-team` record whose `served_family` resolves to the family of `author_family` or `asking_family`, whose `outcome` is `unanswered`, whose verdict is `reject`, whose `subject` is another spec, or with an undispositioned P0, does not count; one that differs from both, `accept`, does.
3. **AC-3.** Any body edit after a counted review, other than §3.1's exclusions, makes it not count until a delta read or a `covers_from` exception ends the chain at the new hash; editing `status`, `approved_by`, a `Review of` section or `Deviations` does not.
4. **AC-4.** A `council` record with one family, or fewer than two answering seats, does not count; a three-seat daemon Council with two families heard does.
5. **AC-5.** A `panel` citation counts only with `review_exception.kind: panel`, a non-empty `said` and a listed `why_unavailable`; a `waiver` with `said` passes with `reviewed_by: []`.
6. **AC-6.** `request_review` with `spec` on a one-family machine answers `suggest: panel`, `no-foreign-family`, and spends nothing; without the operator's yes it answers `foreign-not-allowed`.
7. **AC-7.** `SPEC_REVIEW_RULE` appears word for word on every surface of §5; the test fails when one drops it.
8. **AC-8.** `ask_family` with `diff` answers on a two-family machine (R0).
9. **AC-9.** Specs 153 and below, drafts, and external specs older than the cutoff are not judged.
10. **AC-10.** A pull request that weakens `verify` and approves a spec in the same change still fails CI, since CI runs the base branch's verifier (CI1).
11. **AC-11.** `delphi merge --all` and `--auto` skip a pull request that adds `review_exception` or flips a spec to approved (M1).

## 10. Verification Plan

Unit tests of `verify` per AC-1 to AC-5 and AC-9 with fixture records; an engine test for AC-6 with a one-family table; the `host_guidance.rs` surface test for AC-7; a reproduction test for AC-8; a CI dry run for AC-10; a `merge::fake` case for AC-11. One live run: `request_review` with `spec` on this spec, its record committed and cited here before the operator is asked to approve it.

## Options considered

1. **Conventional (chosen): a lint over committed records.** The check reads `reviewed_by`, records under `missions/` and `review_exception`, and fails CI. Tested by AC-1 to AC-5 with fixtures.
2. **Remove a constraint (no committed record; trust the daemon's event log).** `delphi merge` would ask a running daemon whether a receipt exists. Rejected: the merge must not depend on one operator's running instance (`GOVERNANCE.md` §1.1, `specs/094`), and CI has no daemon. Tested by: none needed; it fails the §1.1 requirement on its face.
3. **Named method (fitness function in the merge gate).** Put the whole check in `delphi merge` as a refusal. Rejected as the primary: `merge/**` is a gate path, so every tuning would need the operator at a terminal, and CI already blocks on the lint. Kept for what needs the base text or the merge itself (M1: amendments, approval-carrying pull requests). Tested by a `merge::fake` forge case.

## 11. Decisions for the operator

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Does an unresolved red-team P0 block approval, or must it only be answered? | Answered: each P0 gets a disposition line (applied or rejected with a reason); the lint checks the count; the operator judges the reasons. |
| OD-2 | Is approving a Panel the same act as a waiver? | No: two kinds, because a Panel approval keeps a review on the record and a waiver does not. One operator sentence may give either; it says which. |
| OD-3 | Specs 148-152 were approved without review or quoted waiver. Reopen them? | No: list them in the C1 pull request; the operator may waive retroactively in one sentence. |
| OD-4 | `spec-review` a failure at once, or a warning for one release like `specs/124` OD-4? | A failure at once: the operator said "hard", and only approvals above 153 are judged. |
| OD-5 | Which Council counts as "full": the §3.2 thresholds (3 seats, 2 answering, 2 families)? | Yes as written. |
| OD-6 | Must the `red-team` reader differ from the author's family only, or also from the asking session's? | Both (§2), since `author_family` is self-declared. |
| OD-7 | Is the strategist scope read (any family) required alongside the cross-family red-team read, as `GOVERNANCE.md` §1.3 asks (§3.5)? | Yes: "at a minimum" adds to §1.3, it does not drop the strategist; one `request_review` runs both seats. **Open.** |

**OD-1 to OD-6 answered by the operator, 2026-12-11** (verbatim: "Accept all six (Recommended)"): each as recommended above. The spec stays a draft until it has its own review under §3 and the operator approves it.
OD-7 was raised by the review of 2026-12-11 below and is not answered.

## Review of 2026-12-11

A cross-family read (gemini-4-carbon-medium via `ask_family`, strategist seat asked red-team questions) returned `changes`. Its context was truncated to little beyond the frontmatter, so it does not count as §3's evidence; it is recorded here as advice. Dispositions:

1. [blocker] Bind a review to the exact text: **adopted** (§3.1, §3.2): normalized review hash, delta reads, `subject` must match, `reject` never counts, P0s dispositioned per OD-1.
2. [blocker] Families resolved by Delphi from the table, not frontmatter; §5.13: **adopted in part** (§2): `author_family` is resolved through the family table and `asking_family` is the daemon's (OD-6); the verifier lives beside the table in `delphi-engine`, not `delphi-core`, because that is where the table is; §5.13 is said plainly.
3. [blocker] No fabricated waiver or Panel approval; §5.9 and §5.12 never count; what binds without a daemon: **adopted in part** (§3.4): the words bind only through the operator's merge of the pull request carrying them, M1 keeps such pull requests out of `--all`/`--auto`, §5.9/§5.12 excluded; the residual gap (self-attested chat quote, hand-written Markdown) is stated rather than closed, since closing it needs signed records, out of scope (§7).
4. [blocker] Keep the strategist review; reconcile `[H-008]`: **adopted, pending OD-7** (§3.5).
5. [blocker] No daemon to verify; drafts and ≤153 pass; Deviations do not invalidate; budget-out delta: **adopted** (§3.1, §3.6, §6); most was already covered except the delta path.
6. [blocker] One verifier on every surface incl. `specs_status`/`specs_show` and `specs/external/`; CI from the base branch: **adopted** (§3.6, CI1). External specs are judged by a `timestamp` cutoff, since their numbers are their own.
7. [should] Slice order: **adopted** (§8): V0 first, H1 last; C1 before H1.
8. [should] The host constant is a constraint, not a grant: **adopted** (§4 `foreign-not-allowed`, §5 text, `disabled_by_operator`).
