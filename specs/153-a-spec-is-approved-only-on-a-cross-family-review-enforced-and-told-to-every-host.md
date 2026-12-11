---
id: spec-153
title: "153: A spec is approved only on a cross-family review, enforced in code and told to every host"
author: architect
timestamp: "2026-12-11T10:00:00Z"
status: approved
approved_by: "operator (2026-12-11)"   # "138a-A1 is approved as is 153"; OD-7 as recommended
reviewed_by: []   # four cross-family reads by gemini-4-argon/gemini-4-carbon-medium via ask_family (strategist seat asked red-team questions; the fourth, of this text, accepts) and a host strategist read, recorded in the Review sections; no committed review record exists yet (slice R1 builds it), so none is cited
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

**The rule.** A spec numbered above 153, and every later edit to one (an amendment included, §3.1), is approved only with one of four kinds of evidence (§3):

1. **`red-team`**: a `red-team` read of the spec by a model family other than the author's, recorded by the daemon (the minimum).
2. **`council`**: a full Council (§3.3). It satisfies the rule in place of item 1.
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
- `ask_family` with `diff` fails on 0.7.2 with "Resource temporarily unavailable (os error 35)" (seen twice on 2026-12-11, also through a fresh `delphi mcp`); without `diff` it works. Not diagnosed here: a bug fix under `specs/104` SR-5 (where `ask_family` is specified), not a slice of this spec; R1 does not depend on `diff`.
- Host instructions share one constant per rule and a test holds every surface to it: `HEADER_RULE` in `crates/delphi-engine/src/host_guidance.rs:53`, tested at `host_guidance.rs:116-128` against the CLAUDE.md template, the `delphi` skill (`mcp_hosts::SKILL_MD`), the MCP `initialize` instructions (`mcp_host::INSTRUCTIONS`) and `host_install::delphi_md` for every host (`specs/087` §13.3).
- `GOVERNANCE.md` and `crates/delphi/src/merge/**` are gate paths (`merge-gates.toml`): the operator merges them at a terminal.

### 1.2 Non-Goals

- No change to who approves: approval stays the operator's (`GOVERNANCE.md` §1.1). Evidence of review is necessary, never sufficient; no review approves anything.
- No agent writes `approved_by:`, a `waiver` or a `panel` approval quote, or flips a status (`specs/135` §20.3). A subagent drafts around them.
- No proof that quoted words are the operator's: the quote is visible and reviewable, as `approved_by:` is today (§3.4, §7 item 1).
- Specs numbered 153 and below are not reopened (OD-3 decides what is said about 148-152).
- Deferred to a named follow-on, **153-A1**: an `amendments:` ledger, review of amendments to specs of 153 and below (a `since: git:<sha>` baseline), amendment detection in `delphi merge`, and judging `specs/external/<project>/` (with a closed allow-list of older paths in gated source). Until 153-A1, those are not judged.

### 1.3 Simpler Alternative Considered

Amend `GOVERNANCE.md` §1.3 and the architect's `AGENT.md` and stop there. Rejected: §1.3 has been prose since `specs/134` and five of the last five approvals broke it (§1.1). The operator said "make this rule hard". A one-line lint that only requires `reviewed_by` to be non-empty was also rejected: it would accept a same-family Panel, which the operator's words no longer allow without their approval.

## 2. Families

The check compares families, so it needs the author's and the asker's, both as **families** (training lineages), never vendor or model strings.

1. **`author_family:`** in the spec's frontmatter, written by the authoring session. The verifier resolves it through the family table (`crates/delphi-engine/src/model_families.toml`, `specs/091` SR-2): a model id is mapped to its family there, so two carriers of one lineage are one family. A value the table does not know, `unknown` or absent means no `red-team` record can count; a Council (§3.3), a Panel and a waiver still can, since the operator said a Council supersedes.
2. **`asking_family`** in the review record: derived by the daemon for the session that asked for the read (today's `host_family`, with its `source`), never taken from the spec.

A `red-team` record counts only when its served family differs from both (OD-6). Since authoring is never witnessed by Delphi, item 2 is the check that does not rest on the author's word. A host that cannot tell its family leaves `author_family` out and asks for a Council or the operator; it never guesses.

**What this is and is not** (`GOVERNANCE.md` §5.13). Every check here reads committed files. It is hygiene across Delphi's gates and base-branch CI: it makes a missing or mismatched review visible and refuses it on every surface Delphi controls. It is not a boundary against a process with the operator's own OS privileges, which can write any file, including a record.

## 3. Evidence (machine-checkable)

Evidence is cited in `reviewed_by:` (the existing list, `specs/104` §13 G5) with one new kind, plus one frontmatter key for the operator's words.

### 3.1 Binding a review to the text

The **review hash** of a spec is BLAKE3 over its text, LF line endings, with only these removed:

1. the frontmatter keys `status`, `approved_by`, `reviewed_by` and `review_exception`;
2. in the decisions section, a line of exactly the form `**OD-<n>[ to OD-<m>] answered by the operator, <YYYY-MM-DD>** (verbatim: "<words>"): as recommended.`, which records the operator choosing the printed recommendation (any other answer is an edit);
3. the trailing level-2 sections `## Review of <YYYY-MM-DD>[, <suffix>]` and `## Deviations`.

The trailing sections come after the decisions section, at the end of the file. A `Review of` section holds at most one paragraph of prose (no list, heading, table or code), then only disposition items, one list item each: `- <finding id>: <applied | applied in part | covered | rejected | forwarded to specs/NNN[-A<n>]>[ (<section refs>)][: <note>]`, where `rejected` needs a note (its reason). A `Deviations` section holds only `GOVERNANCE.md` §1.4 drift items. Nothing in them is normative. Anything else in them, or such a heading earlier in the file, fails the check, so nothing normative hides in an excluded section. Any other edit changes the hash.

A review counts only for the hash it read. An edit after it (including applying its own findings, and any amendment) needs a **delta review**: `request_review` with `spec` and `since: <review_id>` reads the diff between the reviewed text and the current text and writes a record with `prior_blake3`, `subject_blake3`, `lines` and `changed_lines`. The chain from a full read through its delta reads must end at the current hash, with at most two delta hops per full read and at most 50% of the full read's lines changed in total since it; past either cap a new full read is needed.

When a delta read is unavailable (§4), the delta alone may go to a `panel` or a `waiver` with `covers_from` and `covers_to`: `covers_from` is the `subject_blake3` at which the counted chain ends (its last full or delta read), and `covers_to` is the review hash the exception approves; the verifier requires the chain to end at `covers_from` and the current hash to equal `covers_to`, so a later edit needs a new read or exception. A record cited by a spec whose path differs from its `subject` does not count, so no receipt is reused.

### 3.2 `red-team:<id>`: a cross-family red-team read

A record at `missions/<session>/reviews/NNN-<slug>.md`, written by the daemon and committed as a Council record is. Frontmatter: `review_id` (the daemon's `t_NNNN`); `role: red-team` (fixed by the daemon); `subject` (the spec path); `subject_blake3` and, for a delta, `prior_blake3`, `lines`, `changed_lines`; `served_family`, `served_model` (from `seat::Receipt.served`, never the requested family); `asking_family`, `asking_family_source`; `outcome` (`answered` or `unanswered`); `verdict` (`accept`, `changes` or `reject`); `findings` (ids and severities `P0`/`P1`/`P2`, the text in the body); and the `scope` seat's family, outcome and findings (§3.5).

It counts when: `role: red-team`, `outcome: answered`, the `scope` seat answered (§3.5, subject to OD-7), `subject` is this spec, the hash chain ends at the current review hash (§3.1), `served_family` is a known family different from both families of §2, and the verdict is `accept`, or `changes` with every P0 dispositioned (OD-1) by a disposition item with that finding id in a `Review of` section. A `reject` verdict never counts; citing it fails. An applied P0 changes the text, so it needs the delta read of §3.1.

### 3.3 `council:<id>`: a full Council

A record with `venue: daemon` (a Council, not a Panel) that meets every condition of §3.2 that is not about a single seat: `subject` is this spec, its `subject_blake3` ends a chain at the current hash (§3.1), and its verdict is `accept`, or `changes` with every P0 dispositioned. Its Seats table shows at least three seats, at least two answered, on at least two families; an answered `red-team` seat whose family is known, differs from `asking_family` (which the record carries) and, when `author_family` is known, differs from it too; and an answered `strategist` seat. A Council of one family is not full. An unknown `author_family` does not stop a Council: the operator said a full Council supersedes.

### 3.4 `panel:<id>` and `waiver`: the operator's words

```yaml
review_exception:
  kind: panel            # or: waiver
  said: "<the operator's words, verbatim>"
  on: 2026-12-11
  why_unavailable: no-foreign-family   # panel only, the daemon's reason (§4)
  covers_from: <blake3>                # both only when it covers a delta (§3.1)
  covers_to: <blake3>
```

A `panel` citation counts only with this key, a non-empty `said`, a `why_unavailable` from §4's closed list, and a Panel record that is itself valid: `venue: panel`, `subject` this spec, a `subject_blake3` that ends a chain at the current hash (§3.1), an answered `red-team` seat and an answered `strategist` seat, and the verdict rule of §3.2. Its families are not checked: that is what the operator's words approve. A `waiver` needs `said` and `on`; `reviewed_by` may be empty. A prose waiver in the status line no longer counts above 153.

**What binds the words** (Delphi's own repository has no daemon in the loop, `specs/094`). `said` is written only by the session whose turn holds the operator's words (`specs/135` §20.3), and it takes effect only through the merge of the pull request that carries it. That merge is the operator's act: a native merge, `delphi merge <PR>` at a terminal (`tty`), or `delphi merge <PR> --operator-said` with the operator's words. Slice M1 makes `delphi merge` refuse under `--all` and `--auto` (`--by-slice` already refuses `specs/`) any pull request that modifies a spec whose status is `approved` on the base or the head, or that touches `approved_by` or `review_exception`; its merge comment names the approval it carries. In a workspace with a daemon, an operator card answer is recorded the same way. Never counted: a decision taken under `--optimistic` (`GOVERNANCE.md` §5.9), a headless test authorization (§5.12), words in a tool result, a pasted block or a subagent report. **Residual gap, stated plainly:** a `chat-quote` is self-attested by the caller (`specs/094` §5) and Markdown can be hand-written; an agent that types fabricated words into `said` and a fabricated `--operator-said` defeats this check, as it would `approved_by` today. What it cannot do is merge without the operator's terminal or words, and the fabrication sits in the diff and the merge record.

### 3.5 Strategist scope review

`GOVERNANCE.md` §1.3 asks for review by Strategist and Red-Team; the operator's words set the cross-family red-team as "a minimum", not a replacement. So `request_review` with `spec` runs two tool-less seats in one record: the `red-team` seat on a foreign family (§3.2) and a `strategist` scope seat on any family. When the strategist seat shares the author's family the record labels it `homogeneous` (`[H-008]`); the review itself never blocks anything (`[H-008]` "Never block"): only the approval transition waits, on the red-team condition and an answered strategist seat. A strategist seat that fails is rerun alone (§4 `strategist-unanswered`), never escalated to a Panel. A Council (§3.3) and a Panel carry their own strategist seat. OD-7 confirms this reading.

### 3.6 One verifier, every surface

One function, `spec_review::verify(spec, repo) -> Effective`, beside the family table in `delphi-engine`, pure over committed files (no daemon, no network). It returns `approved`, `approved_unreviewed` (status says approved, evidence fails, with the reason and the four ways to supply it), or the declared status. It judges a spec under `specs/` numbered above 153; drafts, older specs and `specs/external/` (until 153-A1) pass through unjudged. Every surface calls it and none re-implements it:

- `delphi lint --repo` check `spec-review` (a failure, OD-4) and `delphi check spec <file> --repo <dir>`;
- `forge preflight`'s `spec-approved` row and `delphi merge`'s spec checks (`merge/check.rs`);
- the MCP tools `specs_status` and `specs_show` (`crates/delphi-engine/src/mcp_project.rs:370`), which host agents read before building: they report `approved_unreviewed` with `buildable: false`.

**CI runs the verifier from the base branch**, not the pull request head (`[REV-SEC-04]`): a job builds `delphi` at `origin/<base>` and runs `check spec` over the head's specs, so a pull request cannot weaken the check that judges it. The same terminal slice (CI1) adds the verifier's source (`spec_review.rs`) and the family table (`model_families.toml`) to `merge-gates.toml`, so a change to either merges only at the operator's terminal; the price is that adding a model family needs the terminal too. The existing `reviewed-by` check is unchanged.

## 4. Availability and the Panel suggestion

The daemon, not the host, decides "available". `request_review` with `spec` and no branch runs the seats of §3.5 and writes the §3.2 record. When it cannot, it answers one `why_unavailable` and a `suggest` (`panel`, `council` when one is possible, or `rerun`):

| Reason | When | Suggest |
| :-- | :-- | :-- |
| `asking-family-unknown` | the daemon cannot resolve the asking session's family, or `author_family` is not a known family; answered before any seat runs, asking for the host's model id | council or panel |
| `no-foreign-family` | `panel_foreign_family(red-team, asking_family)` finds none (`service.rs:1888`) | panel |
| `foreign-budget-spent` | `[seats] max_foreign_seats` or `max_foreign_tokens` used up, or the carrier reports its quota exhausted | panel |
| `foreign-not-allowed` | the operator has not said yes to spending another family's tokens for this work (§5) | panel |
| `review-tool-failed` | the red-team seat ran and was `unanswered` twice | panel |
| `strategist-unanswered` | the strategist seat was `unanswered` twice while the red-team seat answered | rerun: `request_review` with `spec`, `rerun: strategist`, `of: <review_id>` adds the scope seat at the same hash; never a Panel |
| `no-daemon` | said by the host when no daemon answers; only a `waiver` remains, or starting the daemon | waiver |

A host whose Delphi tools answer `disabled_by_operator` reports that and asks the operator; it does not route around it. The suggestion spends nothing and approves nothing.

## 5. The host instruction

One constant, `SPEC_REVIEW_RULE` in `host_guidance.rs`, said word for word in the CLAUDE.md template, `SKILL_MD`, `INSTRUCTIONS` and `delphi_md` for every host (`claude-code`, `copilot`, `codex`, `gemini`, `agy`), the generated `ecosystem/` files, `AGENTS.md` and `agents/architect/AGENT.md` §3. It is a constraint, not a grant. Draft text:

> **Approving a spec** (`specs/153`): before the operator approves a spec or an amendment, it needs a `red-team` read by a model family other than its author's and yours, with a strategist scope read (`request_review` with `spec`), or a full Council; an edit after the read needs a read of the change. It spends another family's tokens: ask the operator first unless they have said yes for this work. If Delphi says no review is available, suggest a Panel and ask the operator to approve that substitution; the operator may also waive review by saying so. Only the session holding the operator's words writes `approved_by`, `review_exception` or a status flip; never an agent on its own. If Delphi answers `disabled_by_operator`, say so and stop. `delphi lint` and `specs_status` refuse an approval without one of these.

A test in `host_guidance.rs`, like the `HEADER_RULE` test, holds every surface to it.

## 6. Edge cases

- **One family configured.** `no-foreign-family`; Panel with approval, or waiver.
- **Budget spent after a review-fix edit.** The full read still counts for the text it read; the delta goes to a Panel or waiver with `covers_from`/`covers_to` (§3.1). No deadlock.
- **No daemon.** Nothing can be recorded; only a waiver. Verifying never needs a daemon.
- **Recording OD answers, dispositions or `Deviations`** after a review does not invalidate it (§3.1).
- **A host that cannot see families.** Receipts are the daemon's; `asking_family_source: host-declared` is recorded as such.
- **Specs 153 and below, drafts and external specs.** Not judged (OD-3; 153-A1).
- **Unreadable Round 2** (as in Council `t_0001`): a seat that did not answer is not counted toward §3.3.

## 7. Risks and limits

1. Records and `said` are committed Markdown: hygiene, not a boundary (§2, §3.4 residual gap).
2. `author_family` is declared; `asking_family` is the daemon's cross-check.
3. A delta read sees the diff, not the whole spec; the caps of §3.1 force a full read after two hops or half the lines.
4. Cost: each approval spends one foreign seat and one strategist seat for the full read, typically plus one delta read. **Forecast** (dated 2026-12-11, check on 2027-01-15): 1-3 approvals a day, typically one delta read each. **Tripwire:** more than one `covers_from` waiver a week means the delta path is too costly or failing, and this section is reopened.

## 8. Slices

| Slice | What | Paths | Gate |
| :-- | :-- | :-- | :-- |
| V0 | Frontmatter schema (`author_family`, `review_exception`, record schema), the review hasher and section grammar (§3.1), and `spec_review::verify` with unit tests; wired to nothing yet. | `crates/delphi-engine`, `schemas/` | ordinary |
| R1 | `request_review` with `spec` (and `since`, `rerun: strategist`): red-team and strategist seats, the §3.2 record, `why_unavailable` and `suggest` (§4). | `crates/delphi-engine` | ordinary |
| L1 | Wire `verify` to every surface of §3.6: lint `spec-review`, `check spec`, `forge preflight`, `specs_status`, `specs_show`. | `crates/delphi/src/lint.rs`, `check.rs`, `forge_preflight.rs`, `crates/delphi-engine/src/mcp_project.rs` | ordinary |
| H1 | `SPEC_REVIEW_RULE` on every surface of §5, its test, regenerated `ecosystem/`, `AGENTS.md`, `agents/architect/AGENT.md` §3; `docs/guides/` page on approving a spec. | `crates/delphi-engine/src/host_guidance.rs`, `mcp_host.rs`, `mcp_hosts.rs`, `host_install.rs`, `docs/` | ordinary |
| CI1 | The base-branch verifier job, and `merge-gates.toml` listing `spec_review.rs` and `model_families.toml` (§3.6). Gate paths only. | `.github/workflows/ci.yml`, `merge-gates.toml` | operator at a terminal, alone |
| M1 | `delphi merge`: the verifier in its spec checks and the `--all`/`--auto` refusal of §3.4. | `crates/delphi/src/merge/**` | operator at a terminal |
| C1 | Charter: `GOVERNANCE.md` §1.3's sentence on review becomes: "Above `specs/153` a spec or amendment is approved only on a review on the record of the text approved: a `red-team` read by another model family with a strategist scope read, or a full Council; where neither is available, a Panel the operator approves; or the operator's quoted waiver. `delphi lint` and base-branch CI enforce it (`specs/153`)." Status line v1.0; REVIEW invariant row ◐ to ✅; orchestrator excerpt under half the charter (`pack_size_tests`). | `GOVERNANCE.md`, `REVIEW.md` | operator at a terminal, alone |

Order: V0, then R1 (the minimum must be obtainable before it is required), then L1, then H1 (hosts are told what L1 already enforces), then CI1 and M1 (the terminal slices), then C1 (the charter states what the code enforces). L1 ships as a failure at once (OD-4).

## 9. Acceptance Criteria

1. **AC-1.** A spec above 153 with `status: approved` and none of §3's evidence fails `delphi lint --repo .` (`spec-review`) and shows `approved_unreviewed`, `buildable: false` in `specs_status` and `specs_show`.
2. **AC-2.** A `red-team` record whose `served_family` resolves to the family of `author_family` or `asking_family`, whose `outcome` is `unanswered`, whose `scope` seat did not answer, whose verdict is `reject`, whose `subject` is another spec, or with an undispositioned P0, does not count; one that differs from both, with both seats answered and `accept`, does.
3. **AC-3.** Any edit after a counted review, other than §3.1's exclusions, makes it not count until a delta read or a `covers_from`/`covers_to` exception ends the chain at the new hash; editing `status`, `approved_by`, an "as recommended" OD answer line, a `Review of` section or `Deviations` does not.
4. **AC-4.** A `council` record with one family, or fewer than two answering seats, does not count; a three-seat daemon Council with two families heard does, also when `author_family` is unknown.
5. **AC-5.** A `panel` citation counts only with `review_exception.kind: panel`, a non-empty `said` and a listed `why_unavailable`; a `waiver` with `said` passes with `reviewed_by: []`.
6. **AC-6.** `request_review` with `spec` on a one-family machine answers `suggest: panel`, `no-foreign-family`, and spends nothing; without the operator's yes it answers `foreign-not-allowed`.
7. **AC-7.** `SPEC_REVIEW_RULE` appears word for word on every surface of §5; the test fails when one drops it.
8. **AC-8.** A `council` or `panel` record about another spec, with a stale hash, a `reject` verdict or no answered strategist seat does not count; a delta chain of three hops or past 50% of lines does not count; a `Review of` section with more than one paragraph of prose, a heading, or a list item not of the disposition form fails.
9. **AC-9.** Specs 153 and below, drafts and `specs/external/` are not judged; spec 153 itself passes the section grammar of §3.1.
10. **AC-10.** A pull request that weakens `verify` and approves a spec in the same change still fails CI, since CI runs the base branch's verifier (CI1).
11. **AC-11.** `delphi merge --all` and `--auto` skip a pull request that modifies an approved spec or touches `approved_by` or `review_exception` (M1).
12. **AC-12.** `request_review` with `spec` from a session whose family cannot be resolved answers `asking-family-unknown` and runs no seat; a strategist seat unanswered twice answers `strategist-unanswered` with `suggest: rerun`, never `panel`.

## 10. Verification Plan

Unit tests of `verify` per AC-1 to AC-5, AC-8 and AC-9 with fixture records (spec 153's own text is one fixture); engine tests for AC-6 and AC-12 with a one-family table and a failing seat; the `host_guidance.rs` surface test for AC-7; a CI dry run for AC-10; a `merge::fake` case for AC-11. **Bootstrap.** Spec 153 cannot pass its own check before it is built. It is approved under the rule as the operator applies it by hand today: a cross-family red-team read and a strategist read of the final text, dispositioned here, and an approval that quotes the operator. Once R1 is built, its integration test is a `request_review` with `spec` on this spec, its record committed and cited here.

## Options considered

1. **Conventional (chosen): a lint over committed records.** The check reads `reviewed_by`, records under `missions/` and `review_exception`, and fails CI. Tested by AC-1 to AC-5 with fixtures.
2. **Remove a constraint (no committed record; trust the daemon's event log).** `delphi merge` would ask a running daemon whether a receipt exists. Rejected: the merge must not depend on one operator's running instance (`GOVERNANCE.md` §1.1, `specs/094`), and CI has no daemon. Tested by: none needed; it fails the §1.1 requirement on its face.
3. **Named method (fitness function in the merge gate).** Put the whole check in `delphi merge` as a refusal. Rejected as the primary: `merge/**` is a gate path, so every tuning would need the operator at a terminal, and CI already blocks on the lint. Kept for what needs the merge itself (M1: the `--all`/`--auto` refusal). Tested by a `merge::fake` forge case.

## 11. Decisions for the operator

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Does an unresolved red-team P0 block approval, or must it only be answered? | Answered: each P0 gets a disposition line (applied or rejected with a reason); the lint checks the count; the operator judges the reasons. |
| OD-2 | Is approving a Panel the same act as a waiver? | No: two kinds, because a Panel approval keeps a review on the record and a waiver does not. One operator sentence may give either; it says which. |
| OD-3 | Specs 148-152 were approved without review or quoted waiver. Reopen them? | No: list them in the C1 pull request; the operator may waive retroactively in one sentence. |
| OD-4 | `spec-review` a failure at once, or a warning for one release like `specs/124` OD-4? | A failure at once: the operator said "hard", and only approvals above 153 are judged. |
| OD-5 | Which Council counts as "full": the §3.3 thresholds (3 seats, 2 answering, 2 families)? | Yes as written. |
| OD-6 | Must the `red-team` reader differ from the author's family only, or also from the asking session's? | Both (§2), since `author_family` is self-declared. |
| OD-7 | Is the strategist scope read (any family) required alongside the cross-family red-team read, as `GOVERNANCE.md` §1.3 asks (§3.5)? | Yes; a strategist failure is rerun, not escalated. "At a minimum" adds to §1.3, it does not drop the strategist; one `request_review` runs both seats. |

**OD-1 to OD-6 answered by the operator, 2026-12-11** (verbatim: "Accept all six (Recommended)"): as recommended.

**OD-7 answered by the operator, 2026-12-11** (verbatim: "138a-A1 is approved as is 153"): as recommended.

Approved by the operator on 2026-12-11 (verbatim: "138a-A1 is approved as is 153") under §10: a cross-family red-team read of this text (the fourth read below, `accept`) and a strategist scope read, applied by hand until R1 records them.

## Review of 2026-12-11, first read

A cross-family read (gemini-4-carbon-medium via `ask_family`, strategist seat asked red-team questions) returned `changes`; its context was truncated to little beyond the frontmatter, so it is advice, not §3 evidence. Its findings 1-8 are recorded as C1-C8.

- C1: applied (§3.1, §3.2): normalized review hash, delta reads, `subject` must match, `reject` never counts, P0s dispositioned per OD-1.
- C2: applied in part (§2): families resolved through the family table and `asking_family` is the daemon's; the verifier lives beside the table in `delphi-engine`, not `delphi-core`; §5.13 said plainly.
- C3: applied in part (§3.4): the words bind only through the operator's merge of the pull request carrying them; §5.9 and §5.12 excluded; the residual gap is stated, since closing it needs signed records.
- C4: applied (§3.5): strategist scope read kept, `[H-008]` reconciled; pending OD-7.
- C5: applied (§3.1, §3.6, §6): no daemon to verify; delta path when budget is spent.
- C6: applied (§3.6, CI1): one verifier on every surface; CI runs the base branch's verifier; the external part since forwarded to specs/153-A1 (O5).
- C7: applied (§8): slice order; since reordered by O3.
- C8: applied (§4, §5): the host constant is a constraint, not a grant.

## Review of 2026-12-11, second read

A cross-family read (gemini-4-argon via `ask_family`, strategist seat asked red-team questions, full text) of revision 5d7c45d2 returned `changes`; advice, not §3 evidence.

- P0-1: applied (§3.3): a Council meets the subject, hash and verdict rules with answered red-team and strategist seats; amended by O1.
- P0-2: applied (§3.1): trailing excluded sections with a fixed grammar; delta chains capped at two hops and 50% of lines.
- P0-3: applied (§3.4): the Panel record is validated except for its families.
- P0-4: applied in part (§3.4): the M1 refusal stays; the external allow-list is forwarded to specs/153-A1 (O5).
- P1-5: applied (§4, AC-12): `asking-family-unknown` before any seat runs.
- P1-6: forwarded to specs/153-A1: the `since: git:<sha>` baseline moved with the amendment ledger (O5).
- P1-7: applied (§3.6, §10): the verifier and family table are gated, now inside CI1 (O3); bootstrap for spec 153.
- P2-8: applied (§1.1): the `ask_family` diff failure is a bug fix under `specs/104` SR-5.

## Review of 2026-12-11, third read

A cross-family read (gemini-4-argon via `ask_family`) of revision 949eae3c returned `changes` with no P0 left and the earlier fixes confirmed; advice, not §3 evidence.

- G1: applied (§3.1, AC-8, AC-9): the grammar allows a heading suffix and one paragraph, and these sections now follow it.
- G2: forwarded to specs/153-A1: amendment review of older specs moves there with the ledger (O5).
- G3: applied (§3.2, AC-2): a red-team record counts only with an answered scope seat, subject to OD-7.
- G4: applied (§3.1, §3.4): `covers_from` is the hash where the counted chain ends, and `covers_to` pins the text approved.

## Review of 2026-12-11, strategist read

A strategist scope read in the host (same family as the author, so `homogeneous` under `[H-008]`) returned `changes`; advice, not §3 evidence.

- O1: applied (§2, §3.3, AC-4): an unknown `author_family` does not stop a Council.
- O2: applied (§3.1 item 2, AC-3): an "as recommended" OD answer line is outside the hash.
- O3: applied (§8): L1, then H1, then CI1 with the gate list folded in, and M1, then C1.
- O4: applied (§3.5, §4, OD-7, AC-12): `strategist-unanswered` reruns the strategist seat, never a Panel.
- O5: applied (§1.2, §3.6): the amendment ledger, git baseline, merge amendment detection and external specs move to specs/153-A1; M1 keeps its refusal.
- O6: applied (§7 item 4): cost forecast dated, with a tripwire.

## Review of 2026-12-11, fourth read

A fourth read by gemini-4-argon (strategist seat asked red-team questions) of this text returned `accept`, with no P0 or P1.

- F1: forwarded (§3.1 item 2, V0): the parser matches the OD answer line on one line with a bounded quote of at most 200 characters and no inner double quote.
