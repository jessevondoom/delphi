---
id: spec-153
title: "153: A spec is approved only on a cross-family review, enforced in code and told to every host"
author: architect
timestamp: "2026-12-11T10:00:00Z"
status: approved
approved_by: "operator (2026-12-11); amendment 153-A2 (§12): operator (2026-12-12, PR #1152, at e02f160deeeb609c03d0e7dd0db55b11f009c842, \"approve 1152 at e02f160deeeb; I waive the red-team and strategist reads for that revision\"); amendment 153-A4 (§14): operator (2026-12-18, PR #1305, at beab9d71baac, \"approve them once they're cleared by @[red-team]\"); 153-A5 approved 2026-12-25, PR #1476, at dc6d5b68e, with no Council (two cross-family reads recorded): \"i approve 153-A5, 106-A10 and 141-E3. merge #1476, #1477 and #1482?\""   # "138a-A1 is approved as is 153"; OD-7 as recommended
reviewed_by: []   # four cross-family reads by gemini-4-argon/gemini-4-carbon-medium via ask_family (strategist seat asked red-team questions; the fourth, of this text, accepts) and a host strategist read, recorded in the Review sections; no committed review record exists yet (slice R1 builds it), so none is cited
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [governance, review, approval, families, red-team, council, panel, lint, host-guidance]
---

# Spec 153: A spec is approved only on a cross-family review, enforced in code and told to every host

> **Amendment 153-A4 (approved 2026-12-18 by the operator, §14):** a family is the served model's lineage, never the CLI's; a second family carried by the same CLI counts.
>
> **Amendment 153-A5 (approved 2026-12-25, §15):** a stop rule for review reads, three kinds of spec change, and specs that hold only rules.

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

## 12. Amendment 153-A2 (operator, 2026-12-12): a red-team seat for `ask_family`, and slice tables a quote can read

**Status: approved** by the operator on 2026-12-12 (PR #1152), pinned to revision `e02f160deeeb609c03d0e7dd0db55b11f009c842`, in their words: "approve 1152 at e02f160deeeb; I waive the red-team and strategist reads for that revision". The operator waived both the red-team read and §10's strategist scope read for that revision (OD-A5). Each OD in §12.6 takes its recommendation. Only `status`, `approved_by` and this approval line changed after that revision. §13 (153-A3) stays a draft. Drafted by an architect agent on 2026-12-12 at the operator's request. It was narrowed on 2026-12-12 on the operator's words "split it and fix the p0": operator rulings as `review_exception` entries, and their verifier, are 153-A3 (§13; draft, to a Council after 0.7.3). 153-A1 stays reserved for the follow-on named in §1.2. Sections 1 to 11 keep their text, except where §12.2 items 5 and 6 say how to read them.

The operator's words, 2026-12-12, verbatim: "make the changes you suggest to the orchestration role and follow your recommendation for red team. include both changes before the 0.7.3 release".

### 12.1 Problem

1. `ask_family` always seats the `strategist` (`crates/delphi-engine/src/service.rs`, `host_ask_family`: `let role = "strategist"`), even when the question is a red-team question. So no `ask_family` answer is a red-team read (§1.1). Every approval since 153 has needed the operator to rule that "the strategist-seat read counts".
2. `request_review`, which §3.5, §4 and R1 name as the way a red-team read is obtained, reviews code branches (135 §6). It has been seen to hang when its carrier times out. It does not give a spec read today.
3. A request for family `gemini` was served by `claude` on 2026-12-12 (receipt `family_requested: gemini`, `family_served: claude`). The answer's note says the served family is the one shown, but nothing marks the read as not cross-family, and it is easy to miss.
4. The operator's quote "merge 074 U3b through U3d when ready" was refused: spec 074 §12 names its slices only in prose, and `delphi merge --by-slice` reads ids only from tables whose first header cell is `Slice` (094 §22.2).

### 12.2 The change

1. **`seat`** (A2-K1). `ask_family` gains an optional `seat`, from a closed list: `strategist` (the default, as today) or `red-team` (OD-A1).
   - The seat runs that role's pack on the foreign family, with a brief for that seat. The red-team brief asks for findings with severities `P0`/`P1`/`P2` and ends with one line, `verdict: accept | changes | reject`. K1 parses neither.
   - Any other value is refused before anything is spent, and the refusal names the list.
   - With `diff` (135 §20.6), every batch's seat is the chosen seat.
2. **The receipt says which seat answered.** The `task.created` payload, every receipt summary and the answer carry `seat`. `answered_by` and the signed `display` line are that seat's.
3. **`cross_family`**: the daemon computes it from the receipt's served model through the family table, against the host's declared family. The value is `true`, `false`, or `null` when the host family is unknown. The host family stays `host-declared`, as today (§2 item 2). Every answer therefore carries `host_family_source` beside `cross_family`.
   - A `cross_family: true` whose `host_family_source` is `host-declared` rests on the host's own word. A host that misdeclares its family would get a read by its own lineage marked cross-family. Such a read never counts for an approval by itself (item 6).
   - The daemon never takes `seat`, `family_served` or `cross_family` from the request or from the answer's text. `seat` and `family_served` come only from the task and the receipt. `cross_family` is computed from the receipt and the host's declared family.
   - When it is `false`, the note's first sentence is: "Not a cross-family read: <served> served it, the same family as yours."
   - When it is `null`, the note's first sentence is: "Delphi cannot tell your family, so this read cannot count as cross-family."
   - When `family_substituted` is also set, the substitution sentence (item 4) comes first, then this one.
4. **A named family is a requirement** (OD-A2).
   - With `family` named, the seat runs only on a model the family table maps to that family. When Delphi can tell before the call that the carrier would serve another family, nothing is run. The answer is `unanswered` with `family_unavailable: <family>`, and nothing is spent.
   - When Delphi can tell only afterwards, the answer is returned with `family_substituted: true`. The note's first sentence says which family served it.
   - Naming the host's own family stays refused, as today.
5. **Reading R1** (OD-A3, text only; R1 is built in its planned order). Wherever §3.1, §3.5, §4, §5, §8 R1, AC-6 and AC-12 say "`request_review` with `spec`", read "`ask_family` with `seat: red-team` and `review: {spec, since?, rerun?}`".
   - That call runs the red-team seat on a foreign family and the strategist scope seat on any family, as one job (104 R1: `ask_id`, `ask_result`, `cancel_job`), and writes the §3.2 record.
   - `request_review` stays the code-branch review of 135 §6. Its hang is a bug fix under 135, not part of this amendment.
   - **This changes R1's approved interface, not only its wording.** §4's strategist-only rerun keeps its `of: <review_id>`, as `review: {spec, rerun: strategist, of: <review_id>}`. §10's bootstrap integration test becomes this call on this spec. AC-6's and AC-12's refusals keep spending nothing and stay rerun-only, under the new call.
6. **Until R1 is built** (the hand rule of §10). A read is shown to the operator as a red-team read for an approval only when the `ask_family` answer has all of: `seat: red-team`, `status: answered`, `cross_family: true`, no `family_substituted`, and a `family_served` that differs from the author's family.
   - Anything else is advice, and is labelled so in the spec's `Review of` section. If the family table cannot map a served family, that family is "unknown", and unknown never matches.
   - **Host-declared means unverified.** Today every read has `host_family_source: host-declared`: Delphi records the asking family, but the host sets it and nothing checks it. Until OD-A7 is built, read §2 ("item 2 is the check that does not rest on the author's word") and §7 item 2 ("`asking_family` is the daemon's cross-check") as: `asking_family` is the host's own word, recorded by the daemon and not verified.
   - The operator is shown that fact, and such a read never counts automatically. **Until 153-A3**, the operator's ruling that it counts is recorded only as the operator's own words, verbatim. The words say the read counts, and they name the answer's `ask_id` and the git revision it read (its commit SHA, at least 12 hex characters, unique in the repository). The ruling is recorded in the pull request and in the spec's approval line, with the full SHA beside the words. Words that only mention the read, that say it does not count, or that do not name both the `ask_id` and the revision are not a ruling. A later edit of the spec needs a new read and a new ruling. A ruling is never recorded in a `Review of` section or in `review_exception`.
   - R1's record applies the same rule: a substituted family or an unknown lineage disqualifies a read there too.
   - **Fail closed until 153-A3** (a reading of §3.2 and §3.3, built in V0). `spec_review::verify` counts no red-team, delta or Council record whose `asking_family_source` is absent, unknown or `host-declared`. AC-2 and AC-4 read so. Today that is every record. So until 153-A3 gives the operator a checked way to rule on one, an approval above 153 rests on a waiver (§3.4) or waits. A Panel record is not judged on families (§3.4). This only narrows.
   - Operator rulings as `review_exception` entries, and their verifier, are 153-A3 (draft, to a Council after 0.7.3).
7. **Slice tables** (A2-L2). `delphi lint --repo` gains a check, `slice-table`, for approved specs:
   - Every heading whose title, after its number, starts with `Slices` must contain a table whose header's first cell is `Slice` before the next heading of the same or higher level. Amendment sections are included.
   - No id may be the first cell of two rows anywhere in the spec (094 §22.2 refusal 4).
   - Drafts are not judged.
   - Approved specs that fail today are listed in a closed baseline in `lint.rs`. The baseline lists each **violation**, not each file: the spec, the heading's text and the kind. A listed violation warns. Any violation not listed fails, even in a spec that has a listed one, and a renamed heading counts as a new violation. The list can only shrink: a test fails when an entry passes.
   - The lint reads slice ids by 094 §22.2's definition without touching `crates/delphi/src/merge/**`. A test checks that its ids **and its refusals** match the merge parser's on shared fixtures. The fixtures include well-formed tables, malformed ones, tables inside a fenced block and duplicate ids.

### 12.3 Authority

No widening.
- The seat is the same read-only, tool-less seat as today. It is offered no tools whatever its pack lists, enforced at run time for both packs and for every batch of a `diff` read. It cannot dispatch, and its answer is advice.
- The consent rule is unchanged: `operator_confirmed`, or the ratified standing consent (104 R4), for each call. The `[seats]` caps are unchanged.
- `seat` comes from a closed list, so a host cannot name a writing role.
- `family_served` and `family_substituted` come from the daemon's receipt, never from the host. `cross_family` is computed by the daemon, but against the host's declared family, which Delphi records and does not verify (item 6). Nothing here makes that family a cross-check until OD-A7 is built. This narrows what counts.
- No new process site and no new network read. The family pin can only refuse.
- The fail-closed reading of item 6 only refuses. The hand rule gives no agent a way to rule: only the session holding the operator's words records them (§1.2).
- `slice-table` reads committed text. It is not a gate path (`lint.rs` is outside `merge-gates.toml`).

### 12.4 Acceptance criteria

- **AC-A2-1.** `delphi specs compile` and `delphi lint --repo .` pass with this section. Spec 153 passes `slice-table`.
- **AC-A2-2 (K1).** `ask_family` with `seat: red-team`:
  - writes `seat: red-team` on its task and receipt;
  - uses the red-team brief;
  - answers with `answered_by: red-team` and the red-team display line;
  - offers the seat no tools; the receipt's `tools_offered` is empty;
  - carries `host_family_source`; an answer whose text claims another seat or family changes neither field.
- **AC-A2-3 (K1).** Without `seat`, the answer is today's answer plus `seat: strategist` and `cross_family`. `ask_family_honors_context_pointers_and_sends_no_file_text_without_them` passes unchanged.
- **AC-A2-4 (K1).** `seat: builder` and any unknown value are refused, naming the list. No task is created and nothing is spent.
- **AC-A2-5 (K1).** `seat: red-team` without `operator_confirmed` and with standing consent at 0 gets today's refusal, and nothing is spent.
- **AC-A2-6 (K1).** With a fake receipt:
  - served family = host family gives `cross_family: false` and the fixed first sentence;
  - unknown host family gives `null` and its sentence;
  - a named family served by another gives `family_substituted: true`.
- **AC-A2-7 (K1).** With `family` named and a carrier model that the table maps to another family, the answer is `unanswered` with `family_unavailable` and no seat is run.
- **AC-A2-8 (K1).** A two-batch `diff` read with `seat: red-team` runs two red-team seats with two receipts, each with an empty `tools_offered`.
- **AC-A2-9 (L2).** An approved spec with a `Slices` heading and no `Slice` table fails, naming the heading. With the table, it passes. An id that appears in two tables fails. A draft is not judged. A listed violation only warns. An unlisted violation in a spec with a listed one fails. An entry that passes fails the baseline test.
- **AC-A2-10 (L2).** On shared fixtures (well-formed, malformed, fenced and duplicate tables), the lint's slice ids **and its refusals** match the `--by-slice` parser's.

### 12.5 Slices

| Slice | What | Files | Hours (est.) | Depends on |
| :-- | :-- | :-- | --: | :-- |
| A2-S0 | this section; no tracker file | this spec, `compiled/` | under 1 | operator approval |
| A2-K1 | §12.2 items 1-4; the skill sentence "pass `seat: red-team` for a red-team read" | `crates/delphi-engine/src/mcp_host.rs` (tool schema), `service.rs` (`host_ask_family`, brief, fields), `host_rpc.rs` (parsing, if it lives there), the seat runner that picks the served model (`panel_foreign_run_seat`), `mcp_hosts.rs` (`SKILL_MD`), the engine's `ask_family` tests, the golden tool list, regenerated `ecosystem/` and `docs/reference/`; tracker `153/A2-K1.md` | 4-6 | A2-S0 |
| A2-L2 | §12.2 item 7 | `crates/delphi/src/lint.rs` and its tests (check, baseline, agreement fixtures); tracker `153/A2-L2.md` | 2-3 | A2-S0 |

A2-K1 and A2-L2 are both before 0.7.3. They can share one same-spec pull request: L2 first, then K1, which is riskier. Item 6's fail-closed reading is built in V0, in V0's own order.

### 12.6 Decisions for the operator

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-A1 | Which seats may `ask_family` take? | `strategist` and `red-team` only. Add more by amendment when a use is shown. |
| OD-A2 | A named family that would be served by another family, or served by the host's family | Refuse before spending when Delphi can tell. Otherwise return the answer marked `family_substituted` / `cross_family: false`, and never count it. Alternatives: withhold the answer (tokens already spent), or mark only. |
| OD-A3 | R1's entry point | `ask_family` with `seat` and `review` (§12.2 item 5). Fix the `request_review` hang under 135. |
| OD-A4 | Which spec owns this | 153: it owns the check and the record. Alternative: 104 (`ask_family` as a job), with 153 following by its own amendment. |
| OD-A5 | How is this amendment approved, before its own seat exists? | This narrowed revision is approved, if the operator so decides, on the operator's waiver of the red-team read ("you have my waver of the red team read for 1152", 2026-12-12), recorded verbatim in the pull request and the approval line, and pinned to this exact revision: ``e02f160deeeb609c03d0e7dd0db55b11f009c842``. A later commit may change only `status`, `approved_by` and the approval line. Any other edit needs fresh words from the operator. The waiver names the red-team read only. §10 also asks for a strategist scope read of the final text. The four strategist-seat reads in §12.7 read earlier revisions, not this one. So either the operator says the waiver covers that read too, or one strategist read of this revision is run first. A request to release is not a waiver. A strategist-seat read asked red-team questions is advice, not the read itself. |
| OD-A6 | Where the `slice-table` lint lives | Here, as A2-L2 (an approval-shape check beside `spec-review`). Alternative: a 094 amendment, since 094 §22.2 defines the table. Spec 074 §12 gets its `Slice` table as its own erratum pull request (one spec per pull request), so the quote "merge 074 U3b through U3d" can resolve. |
| OD-A7 | Bind the asking family to data the host cannot set (P0 of 2026-12-12)? | Yes, as a later amendment of 153 (not this one, and not 153-A1's scope unless the operator folds it in). The daemon derives the family from the connection's registered host, for example the plugin install that opened the MCP session, not from the call's `model`. Until then `host_family_source: host-declared` is shown as unverified, and such a read never counts without the operator's ruling (item 6; 153-A3 for the checked form). |

### 12.7 Reviews of 153-A2

Four reads, all through `ask_family` by the same family, seat and model. None leaves a committed record (`specs/153` slice R1).

| Read | Revision read | Seat | family_served | served_model | Verdict |
| :-- | :-- | :-- | :-- | :-- | :-- |
| first, 2026-12-12, run for the coordinating session under the operator's words "run all the red teams you need" (§12 and the spec around it) | 7585b0250f | `strategist`, asked the `red-team` questions | openai (host family: claude, `host-declared`) | gpt-6.2-sol, through copilot | `P0 FOUND` |
| second | bcdc4edada | same | same | same | `P0 FOUND` |
| third | fac6c12a6a | same | same | same | `P0 FOUND` |
| fourth, `t_0012` | 5d581b66 | same | same | same | `P0 FOUND` |

First read:

| Finding | Disposition |
| :-- | :-- |
| P0: `cross_family` rests on the host-declared family, so a misdeclaring host gets its own lineage counted | Adopted in part: `host_family_source` is carried and shown as unverified; a host-declared `cross_family: true` never counts automatically (item 6); no field is taken from the request or the answer's text (item 3). Binding the family to data the host cannot set is OD-A7, a follow-on. The P0 is closed only if the operator accepts that disposition. |
| P2: enforce the empty tool list at run time, both packs and every batch | Adopted (§12.3, AC-A2-2, AC-A2-8) |
| P1: unknown or substituted lineage must disqualify in R1 too; order of notices | Adopted (item 6; the notice order in item 3) |
| P1: the R1 rereading changes the approved interface (`of:`, §10's test, AC-6/AC-12) | Adopted: stated as an interface change, with `of:` kept and the test and refusals carried (item 5) |
| P1: a file-wide baseline hides new violations; parser agreement on refusals | Adopted: violation-level baseline; refusals compared on malformed, fenced and duplicate fixtures (item 7, AC-A2-9, AC-A2-10) |
| P1: counting a strategist seat once contradicts item 6 | Adopted: OD-A5 asks for a Council or an explicit waiver |

Second read:

| Finding | Disposition |
| :-- | :-- |
| P0: no requirement for a recorded operator ruling, so a host-declared record could still pass | Adopted in part. The verifier (V0), not R1, judges records; R1 only writes them. Until 153-A3, the verifier counts no host-declared record at all (item 6, fail closed). The operator's named ruling that lifts this is forwarded to specs/153-A3 (§13). |
| P1: AC-A2-10 checks ids only | Adopted: refusals too, on the named fixtures |

Third read:

| Finding | Disposition |
| :-- | :-- |
| P0: provenance must fail closed when absent or unknown, not only when `host-declared`; the hand rule's ruling must be verbatim and bound to the receipt | Adopted (item 6: fail closed on absent, unknown or host-declared; the hand ruling names the `ask_id` and the revision) |
| P0: in the **approved** §3.4, a same-family Panel can count on generic operator words that do not name the Panel record | Forwarded to specs/153-A3 (§13) |
| P1: a ruling recorded in the spec changes the hashed text and makes the review stale | Forwarded to specs/153-A3 (§13). Until then, item 6 keeps hand rulings out of the spec body and out of `review_exception`. |

Fourth read (`t_0012`). Its P0 and most of its P1s are in material that moved to 153-A3:

| Finding | Disposition |
| :-- | :-- |
| P0: `said` need only contain the id, so a negative sentence passes; `record_blake3` is not a digest of the record, so the ruling survives replacing it; the hand rule leaves the SHA outside `said` | Forwarded to specs/153-A3 (§13), where item 8 was moved and rebuilt. Here, the hand rule's words must say the read counts and name both the `ask_id` and the SHA (item 6). |
| P1 (a): substitution by a ruling contradicts §3.4 and OD-A2; unknown source versus unknown lineage | Forwarded to specs/153-A3 (§13) |
| P1 (b): stale R1 disposition; Panel checks; legacy single map; verifier order; hand evidence | Stale disposition fixed here (second read, above). The rest is forwarded to specs/153-A3 (§13). |
| P1 (c): `counts` authenticity; a standalone reread route conflicts with OD-A5 and omits §10's scope read; pin the bootstrap waiver | Applied here: OD-A5 now pins the waiver to the exact revision, and the standalone reread route is removed and §10's scope read is named in OD-A5. The `counts` part is forwarded to specs/153-A3 (§13). |
| P2: §12.3 and §7.2 overstate the daemon cross-check | Applied (item 6, §12.3) |

This narrowed revision removes text and adds the hand rule's wording and item 6's fail-closed reading. It has not been reread. It is approved, if at all, on the operator's waiver pinned to its revision (OD-A5), not on these reads.

## 13. Amendment 153-A3 (draft, 2026-12-12): operator rulings that name what they rule on

**Status: draft.** Drafted by an architect agent on 2026-12-12, on the operator's words about 153-A2, verbatim: "split it and fix the p0". It holds the material moved out of 153-A2 (its former item 8), rebuilt so that the fourth read's P0 (`t_0012`) is closed. It goes to a Council (§3.3) after 0.7.3 (OD-B4). Sections 1 to 12 keep their text, except where §13.2 says how to read them.

### 13.1 Problem

1. **The words need not approve.** Under 153-A2's former item 8, `said` had only to *contain* a record's id. So "do not count red-team:t_0042" passed.
2. **The ruling did not bind the record.** `record_blake3` was the spec's reviewed hash, copied from the record, not a digest of the record itself. A ruling survived replacing the record at the same id. Updating the hash fields let the same words follow a new revision. The hand rule kept the SHA outside `said`.
3. **The approved §3.4 counts a Panel on generic words** that do not name the Panel (third read, P0).
4. **153-A2 item 6 fails closed.** No host-declared record counts, and every record is host-declared until 153-A2 OD-A7 is built. The operator needs a checked way to rule that one read counts, without making the review stale (third read, P1). This is that way.

### 13.2 The change

1. **Rulings are `review_exception` entries** in the front matter, which §3.1 item 1 already leaves out of the review hash.
   - `review_exception` is one entry (the map §3.4 shows) or a list of entries. A single map is one entry under exactly the same rules: nothing is grandfathered. A single-map `panel` entry with no `record`, or with words that are not a ruling clause, fails.
   - A list holds at most one `waiver` entry, at most one `panel` entry, and at most one `counts` entry per record.
   - A ruling written in the body or in a `Review of` section is not a ruling. It fails §3.1's section grammar there.

   | Kind | Fields | What it does |
   | :-- | :-- | :-- |
   | `counts` | `record`, `record_b3`, `reviewed_b3`, `said`, `on` | lifts the provenance rule (item 3) for the one record it names |
   | `panel` | `record`, `record_b3`, `reviewed_b3`, `why_unavailable`, `said`, `on` | approves the substitution of the one Panel it names (§3.4, item 4) |
   | `waiver` | `covers_to`, `covers_from` (delta only), `said`, `on` | waives review of the text whose review hash is `covers_to` |

   - `record` is the record's canonical id: `red-team:<review_id>`, `council:<council_id>` or `panel:<council_id>`. A path is not accepted.
   - `record_b3` is BLAKE3 over the record file's bytes, with LF line endings. It is the record's own immutable digest.
   - `reviewed_b3` is the spec hash the record read: its `subject_blake3`.
   - For `waiver`, `covers_to` is now always required. A waiver binds the text it waives, and a later edit needs new words.

2. **The ruling clause** (OD-B1). `said` holds the operator's words, verbatim. It must contain exactly one ruling clause, and the clause must match the entry:
   - `counts <record> record b3:<r16> spec b3:<s16>`
   - `approve panel <record> record b3:<r16> spec b3:<s16>`
   - `waive review spec b3:<s16>`

   `<r16>` and `<s16>` are the first 16 lowercase hex characters of `record_b3`, and of `reviewed_b3` (or, for a waiver, `covers_to`). The keywords are lowercase ASCII, as shown.
   - The sentence holding the clause (the text between the sentence marks `.`, `!`, `?` or a line break) must contain none of: `not`, `no`, `never`, `without`, `unless`, `except`, `cannot`, or a word ending in `n't`. Words that only mention a record, or that negate the clause, are not a ruling.
   - L1's `check spec` prints the clause each ruling would need, built from the committed files, so the operator can say it. Nothing prints or writes a clause into `said` for them.

3. **What the verifier checks** (A3-V1, in `spec_review::verify`). For every `counts` and `panel` entry:
   - the clause matches the entry's kind, `record`, `record_b3` and `reviewed_b3`;
   - `record_b3` equals the digest of the record file as committed. **A record replaced at the same id, even with the same `subject_blake3`, fails.**
   - `reviewed_b3` equals the record's `subject_blake3`;
   - the record is cited in `reviewed_by`, and its `subject` is this spec;
   - the record's place in a chain ending at the current hash, by §3.1, is unchanged.

   **Changing a hash field to follow a new revision while keeping `said` fails**, because the words carry the digests. A delta read is a new record with its own id and digest, so it needs its own ruling when it is host-declared. A ruling on the full read covers that read only. Delta chaining is not replay.

4. **What `counts` lifts** (OD-B3). Exactly one condition: 153-A2 item 6's provenance rule, for one record whose `asking_family_source` is `host-declared`.
   - **Unknown source:** `asking_family_source` absent or unknown. This is a malformed record, which no ruling lifts. Rerun the read.
   - **Unknown lineage:** a `served_family` or `asking_family` the family table cannot map. This never counts, with or without a ruling.
   - Nor does a ruling make a same-family, substituted (`family_substituted: true`), unanswered or `reject` record count.
   - **Substitution is persisted.** §3.2's record also carries `family_requested`, `family_substituted` and `cross_family`, from the receipt (a reading of §3.2, written by R1). The verifier rejects a record with `family_substituted: true`.
   - §3.3's exception stands: an unknown `author_family` does not stop a Council. A `counts` entry on a Council record lifts only its provenance.

5. **§3.4 reads so: a Panel substitutes only as a separate Panel.** A `panel` citation counts only with a `panel` entry that names that Panel record and meets item 3, and with all of §3.4 unchanged: a `why_unavailable` from §4's list, and a Panel record that is itself valid, including the verdict rule. A `reject` verdict still disqualifies. No ruling turns a failed red-team or Council record into a Panel: only a separate, valid Panel record, under §4's unavailability, may substitute (153-A2 OD-A2). The strategist scope seat (§3.5) needs no ruling, since OD-7 allows it on any family.

6. **Who writes.** §1.2 reads: no agent writes any `review_exception` entry: `counts`, `panel` or `waiver`. A subagent drafts around them. The front-matter placement keeps the review hash still. It does not prove the words are the operator's: §3.4's residual gap and its merge binding stand unchanged, and M1 refuses `--all` and `--auto` for a pull request that touches `review_exception`.

7. **Hand evidence is kept apart from committed citations.** Before V0, and for specs the verifier does not judge (153 and below, drafts, `specs/external/`), the hand rule of 153-A2 item 6 may also be written as an entry:
   - `kind: counts`, `record: ask:<ask_id>`, `revision: <full commit SHA>`, and `said` containing `counts ask:<ask_id> at <SHA, at least 12 hex characters>`, under item 2's negation rule.
   - An `ask:` id is never cited in `reviewed_by`, which holds committed records only.
   - The verifier never counts an `ask:` entry. A judged spec whose only evidence is `ask:` entries is `approved_unreviewed`.

8. **Order.** A3-V1 follows V0, and merges before L1 exposes approvals on any surface, and before CI1 makes `spec_review.rs` a gate path. If R1 is unbuilt, A3-V1 tests with fixture records.

### 13.3 Authority

No widening.
- A `counts` entry lifts one condition for one record, named by id and two digests. It never lifts lineage, substitution, family, answer or verdict rules.
- Naming the record narrows §3.4's Panel approval.
- Binding `covers_to` narrows the waiver.
- Rulings bind only through the operator's merge (§3.4). No agent writes one (item 6).
- `spec_review.rs` gains checks only. No new path, gate, process site or network read.

### 13.4 Acceptance criteria

- **AC-A3-1 (A3-V1).** A `counts` entry whose clause matches its kind, `record`, `record_b3` and `reviewed_b3` makes a host-declared red-team, delta or Council record count, when every other §3.2 or §3.3 condition holds. The following all fail:
  - `said` "do not count red-team:t_0042";
  - `said` containing a matching clause in a sentence with a negation word;
  - `said` naming the id without the clause;
  - a clause for another kind or another record.
- **AC-A3-2 (A3-V1).** **Same-hash record replacement:** the record file at the same id is rewritten with the same `subject_blake3` but another verdict or other findings. Its digest no longer matches `record_b3`, and the citation fails.
- **AC-A3-3 (A3-V1).** **Changed-revision replay:**
  - The spec is edited, the record is replaced, and the entry's `record_b3` and `reviewed_b3` are updated with `said` unchanged. This fails.
  - A waiver whose `covers_to` is updated to a new hash with `said` unchanged fails.
  - A full read with its ruling plus a delta read with its own ruling, chaining to the current hash, passes. The same chain without the delta's ruling fails.
- **AC-A3-4 (A3-V1).** A `counts` entry does not make count:
  - a record with absent or unknown `asking_family_source`;
  - one with an unmapped family;
  - one with `family_substituted: true`;
  - a same-family, unanswered or `reject` record.

  A Council with unknown `author_family`, two families heard and a valid `counts` entry passes.
- **AC-A3-5 (A3-V1).** A `panel` citation passes only with an entry that names the Panel and meets item 3, plus a listed `why_unavailable` and a valid Panel record with the verdict rule met. Missing any one of these fails, even with a matching clause. A single-map `review_exception` with `kind: panel` and `said: "the Panel counts"` fails.
- **AC-A3-6 (A3-V1).** A `counts` or `panel` entry whose record is not in `reviewed_by`, or whose `subject` is another spec, fails. An `ask:` id in `reviewed_by` fails. A judged spec with only `ask:` entries is `approved_unreviewed`.
- **AC-A3-7 (A3-V1).** Adding or changing any `review_exception` entry leaves the review hash unchanged (AC-3 holds). A ruling written in a `Review of` section fails that section's grammar (§3.1, AC-8).
- **AC-A3-8 (A3-V1).** A `waiver` without `covers_to`, or whose `covers_to` is not the current hash (directly, or through the §3.1 delta rule with `covers_from`), fails.

### 13.5 Slices

| Slice | What | Files | Hours (est.) | Depends on |
| :-- | :-- | :-- | --: | :-- |
| A3-S0 | this section; no tracker file | this spec, `compiled/` | under 1 | Council (OD-B4) and operator approval |
| A3-V1 | §13.2 items 1-5 and 7 in `spec_review::verify`: entry list and single map, the ruling clause and negation rule, record digest, the `reviewed_by` and `subject` cross-checks, the `counts` scope, the Panel reading, `covers_to` on waivers, `ask:` entries; the clause printer L1 calls | `crates/delphi-engine/src/spec_review.rs`, `schemas/` (front matter and record schema: `family_requested`, `family_substituted`, `cross_family`), its unit tests; tracker `153/A3-V1.md` | 3-5 | V0, A3-S0 |

A3-V1 merges after V0, before L1 and before CI1 (item 8). If V0 is unbuilt, the two can share one same-spec pull request, V0 first.

### 13.6 Decisions for the operator

153-A3's decisions are numbered OD-B<n>, since OD-A<n> belong to 153-A2.

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-B1 | What must the operator's words contain? | A fixed ruling clause naming kind, canonical record id, the record's digest and the reviewed hash (16 hex each), in a sentence with no negation word. Rejected: free words that contain the id, which is the fourth read's P0. |
| OD-B2 | Must a waiver's words carry a hash? | Yes: `waive review spec b3:<s16>`, so a waiver follows no later text. Alternative, closer to "operator can waive all of it by saying so": the word "waive" plus the spec number, with the hash only in `covers_to`, bound by M1 and the operator's merge. The operator chooses. |
| OD-B3 | What does `counts` lift? | `host-declared` provenance only. Absent or unknown source, and unknown lineage, never count by a ruling. |
| OD-B4 | How is 153-A3 approved? | By a Council (§3.3) after 0.7.3, whose `red-team` seat is the one 153-A2 A2-K1 provides (`ask_family` with `seat: red-team`), on a family other than the author's and the host's, with a strategist seat. Its findings are dispositioned here. A waiver is not recommended for a change to how approvals are checked. |
| OD-B5 | Where does a ruling live? | A `review_exception` entry, already outside the hash and under M1 and §3.4. Rejected: a sibling ruling file under `missions/*/reviews/`, which needs a new path, a new M1 refusal clause, and still a pointer in the spec. |

### 13.7 Simpler Alternative Considered

No rulings at all: host-declared records never count until 153-A2 OD-A7 binds the asking family. Rejected for now, because until OD-A7 every record is host-declared, so §3.2's minimum would be unusable and every approval above 153 would rest on a waiver. If OD-A7 is built first, this amendment shrinks to items 1, 2, 5 and 8 (Panel naming and waiver binding). The Council should weigh that order.


## 14. Amendment 153-A4 (approved 2026-12-18): a family is the served model's lineage, never the CLI's

**Status: approved.** `approved_by: operator (2026-12-18, PR #1305, at beab9d71baac)  # on the operator's words in two host sessions: in a Claude Code session, "approve them once they're cleared by @[red-team]", carried to later revisions by the chosen option "Yes, carry it (Recommended)"; in a Copilot CLI session, "approve […] 153-A4 (#1305) […] if their confirming reads find no P0" and then "carry over my approval"`, recorded by the orchestrator session that holds the first words. The quotes write the red-team role for the theme name the operator used, and elide the other amendments named in the same words. The condition was met: two cross-family red-team re-reads of revision 4 at this head (OpenAI family, via Copilot) found no P0, this session's t_0036 and the Copilot session's read posted on PR #1305. Their P1s go to the build: which stream events carry a model id, the overlap of a conflict and a mismatch, and one fixture per case in AC-8. Earlier reads: t_0012, t_0027, t_0031, and the Copilot session's reads of revisions 2 to 4. OD-C1 records the operator's acceptance of the carrier-report residual.

Revision 2 (2026-12-18) answers red-team read t_0012: A4 classifies the reviewer's family only, an unmapped or unreported model is `unknown`, and the acceptance criteria are split between the `ask_family` answer now and V0's verifier.

Revision 3 (2026-12-18) answers red-team reads t_0027 and the Copilot session's read posted on PR #1305: families are resolved through the shipped table only, never the workspace override; a carrier's missing model or disclosed fallback is never cross-family evidence; the stages of host-declared evidence are stated; a provenance ruling vouches for no served identity; and registering a multi-family CLI never sets the asking family.

Revision 4 (2026-12-18) answers red-team read t_0031: the operator accepted the residual that a carrier-reported model counts (OD-C1); conflicting model reports in one stream make the served model `unknown` and the read ineligible; a foreign disclosed fallback never counts; and a `counts` ruling is tested to permit only an otherwise eligible record. The Copilot session's read of revision 3 (posted on PR #1305) found that a disclosed mismatch must stay the `model_mismatch` error of `specs/051` and `specs/091`, not a returned substitution; item 4 now says so.

**Authority.** The operator, 2026-12-18, verbatim: "i'd prefer if red team seats could run equally well on agy, copilot, or claude — and formally recognize that if a single CLI has multiple families (like copilot) then a true second family counts too even if run from the same CLI".

**What it states.** §2 item 1 says two carriers of one lineage are one family. This amendment states the converse as a rule:
1. **One CLI can carry several families.** A carrier (a CLI or endpoint) is not a family. Copilot CLI, for example, serves Claude, GPT and Gemini models. Which family served a seat is decided only from the seat's `served_model` in its receipt, through the family table (`specs/091` SR-2), never from the carrier, the endpoint name or the CLI the asking session runs in.
   - **Which table.** `cross_family` and every approval check (§3, V0) resolve families through the shipped table only (`crates/delphi-engine/src/model_families.toml`, gated by CI1 and read by CI from the base branch). The workspace override `model-families.toml` may serve routing and display. It never changes `cross_family` or the verifier, and a model only the override knows is `unknown` for them. The author's, the asker's and the reviewer's families resolve on that one table.
2. **A true second family is cross-family, whatever carried it.** A `red-team` read served by a Gemini model through Copilot is cross-family for a Claude author and a Claude asker, exactly as one served through agy is. A read served by a Claude model through Copilot is not, whatever CLI carried it. Being cross-family is one condition of §3.2; every other condition stays (item 5).
3. **The same CLI as the asker does not matter.** A host session running in Copilot CLI may ask for a read that Copilot serves on another family's model. That read is cross-family when the served family differs from `author_family` and from `asking_family` (§2, OD-6).
4. **The served identity.**
   - The receipt's served model is what the carrier reported (`carrier_claimed`, `seat.rs`; `specs/091` SR-1), never the model's own words and never the request. This holds for every carrier alike: A4 ranks no carrier's report above another's and adds no trust to any.
   - It must be a concrete model id that the family table maps to one known family. An alias or router label the table does not map (for example `auto`) is `unknown`.
   - A receipt with no carrier-reported model is `unknown`, whatever was requested.
   - A substitution the receipt shows is judged by the served family. Requested Gemini and served Claude is the same family as a Claude author, never cross-family.
   - Copilot names the model at launch and checks it against the one its stream reports (`harness.rs`, `Cli::Copilot`; `specs/051` S1).
   - **Which report binds.** Every event in the launch's stream that names a model is a report. Which Copilot events carry one is not verified, and the slice lists them from fixtures. The model the launch named is not a report. The served model is bound only when every report of the launch names the same concrete model id. When reports name two or more models (for example a Gemini report early and a Claude report with the answer), the served model is `unknown`, and the receipt keeps the ids as `served_model_reports`. The read is not eligible: it is never `cross_family: true` and never counted, with or without a ruling.
   - **From stream to answer.** When the stream reports no model, the receipt has no served model and the read is `unknown`. When the stream reports another model than the launch named (a mismatch the carrier disclosed), the seat ends with `model_mismatch`, an error, as `specs/051`'s parser and `specs/091` already make it (`harness.rs`, `Event::Result` with `subtype: "model_mismatch"`; the seat event's `outcome: "model_mismatch"`). No answer is returned as review evidence. The receipt records the requested and the served model, and a `model_mismatch` seat never counts and is never `cross_family: true`. A4 changes nothing in that rule.
   - **Accepted residual (OD-C1).** A carrier-reported model counts as the served identity, through the shipped family table, without proof that the carrier served it. A carrier that reports one model while serving another defeats this on any carrier. For example, if a carrier reported Gemini and served Claude, a Claude author and asker could get a qualifying record from their own family. Delphi has no evidence bound to the answer that is stronger than the carrier's report. The operator accepted this residual on 2026-12-18 (OD-C1), so that red-team reads stay usable on agy, Copilot and Claude alike. A4 ranks no carrier's report above another's.
5. **What A4 does not change.** It changes how the reviewer's family is classified, and nothing else.
   - `author_family` stays declared (§2 item 1).
   - `asking_family` stays the host's own word until 153-A2 OD-A7 (§12.2 item 6).
   - 153-A2 item 6's fail-closed rule (no host-declared record counts) and 153-A3's rulings stand.
   - A read that is cross-family under A4 but fails any of those is not approval evidence.
   - **Stages.** Until §13 is approved, no host-declared record counts, and an approval above 153 rests on a waiver (§12.2 item 6). Once §13 is in force, a host-declared record counts only with its own `counts` entry (§13.2 items 3 and 4). Once OD-A7 is built, a record whose asking family the daemon derived is not host-declared. A4 adds no stage and changes none.
   - **A provenance ruling vouches for no reviewer.** A `counts` entry (§13.2) lifts only the asker's provenance. The served identity is judged by item 4 whatever any ruling says. Once §13 is in force, a matching `counts` entry makes an otherwise eligible host-declared record count. It never rescues a missing, unmapped or conflicting served identity, or a substituted read (153-A4-9).
   - **For OD-A7, when it is built.** A registered host connection authenticates the carrier, not the model behind it. For a CLI that carries several families (item 1), registration alone never sets `asking_family` or raises `asking_family_source`; that needs a session model established apart from the carrier's name. OD-A7's amendment carries the negative test: a Copilot-registered session with no such model stays host-declared or unknown.

Today the `ask_family` answer computes `cross_family` from the receipts' served families through the table, against the host family (`service.rs`, `host_ask_family`, which calls `ask_lineage`). `spec_review::verify` is not built yet (V0), so for the verifier this is a rule V0 must follow.

**Decisions (153-A4).** These are numbered OD-C<n>, since OD-A<n> and OD-B<n> belong to 153-A2 and 153-A3.

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-C1 | Red-team read t_0031 (P0): a carrier's report of the model it served counts as cross-family evidence without proof. Require evidence bound to the answer for automatic counting, or accept the residual? | Accept the residual: "A carrier-reported model counts, through the shipped family table; the risk is stated in the spec. Red-team reads stay usable on agy, Copilot and Claude alike." (item 4). Rejected: evidence bound to the answer, which no carrier offers today, so every approval above 153 would rest on a waiver. |

**OD-C1 answered by the operator, 2026-12-18** (verbatim: "Accept the residual (Recommended)"): as recommended.

**Acceptance criteria**

| AC | Criterion | Test |
| :-- | :-- | :-- |
| 153-A4-1 | `ask_family`, with a receipt of a Gemini model served through Copilot and a Claude host, answers `cross_family: true`. | `copilot_carried_gemini_read_is_cross_family_for_a_claude_host` |
| 153-A4-2 | The same with a Claude model served through Copilot answers `cross_family: false`. | `copilot_carried_claude_read_is_same_family` |
| 153-A4-3 | A receipt with no reported model gives `family_served: unknown` and never `cross_family: true`, whatever was requested. | `receipt_without_served_model_is_unknown_whatever_was_requested` |
| 153-A4-4 | An alias or router label the table does not map is `unknown`, never cross-family. | `an_unmapped_alias_or_router_label_is_unknown` |
| 153-A4-5 | Requested Gemini, served Claude, Claude host: `family_substituted: true` and `cross_family: false`. | `a_disclosed_substitution_is_judged_by_the_served_family` |
| 153-A4-6 | Changing only the carrier or endpoint name of the same receipt changes no lineage. | `family_ignores_carrier_and_endpoint` |
| 153-A4-7 (V0) | In `spec_review::verify` fixtures, with every other §3.2 condition met: a Copilot-carried Gemini record counts for a Claude author and asker; a reviewer family equal to the author's alone does not; equal to the asker's alone does not; a missing served model with a foreign requested model does not; a served `auto` (present, unmapped) with requested Gemini does not; a served model that only the workspace override maps to a foreign family does not; a host-declared record does not, whatever its served family (§12.2 item 6); a disclosed fallback whose served family is foreign to both author and asker (`family_substituted: true`) does not; a record whose served model is `unknown` from conflicting stream reports does not. | `verify_counts_a_second_family_on_the_same_cli`, `verify_refuses_reviewer_equal_to_author`, `verify_refuses_reviewer_equal_to_asker`, `verify_refuses_missing_served_identity`, `verify_refuses_an_unmapped_served_id_whatever_was_requested`, `verify_ignores_the_workspace_family_override`, `verify_a4_lifts_no_provenance_rule`, `verify_refuses_a_foreign_substitution`, `verify_refuses_conflicting_served_reports` |
| 153-A4-8 | From Copilot stream fixtures to the answer: a stream with no model gives `family_served: unknown`; a stream reporting another model than the launch named ends the seat with `model_mismatch` (an error, no answer returned as evidence, never `cross_family: true`), with both models in the receipt; an override that maps a Claude model to another family changes no `cross_family`; a stream that reports a Gemini model and then a Claude model with the answer gives `family_served: unknown`, `served_model_reports` with both ids, and never `cross_family: true`. | `copilot_stream_without_model_is_unknown`, `copilot_model_mismatch_is_an_error_and_never_counts`, `cross_family_ignores_the_workspace_override`, `copilot_conflicting_model_reports_are_unknown` |
| 153-A4-9 (V0, A3-V1) | Stage by stage, with a host-declared record that is otherwise eligible (served model mapped and foreign to author and asker, one consistent report, no substitution). Before §13 is in force it does not count (§12.2 item 6). Once A3-V1 is built, it counts with a matching `counts` entry. The same matching entry does not make count: the record with no served model, with an unmapped served id, with conflicting reports, or with `family_substituted: true`. | `verify_stages_a_host_declared_record`, `verify_counts_entry_permits_an_eligible_record`, `verify_counts_entry_rescues_no_served_identity`, `verify_counts_entry_rescues_no_substitution` |

**Hours:** 4-6: 2-3 for A4-1 to A4-6 and A4-8 on the `ask_family` path (resolution through the shipped table only, the stream fixtures and the conflict rule), about 1 inside V0 for A4-7, and about 1 for A4-9 (its V0 half in V0, its ruling half in A3-V1).

**Not verified.**
- The body of `ask_lineage`. I saw where it is called, not its code.
- That every Copilot receipt carries a reported model on fallback. The survey of 2026-11-20 found served equal to requested on 14 paid calls.
- Whether `FamilyTable::load` has a pin check I did not see. Item 1 no longer depends on it: `cross_family` and the verifier ignore the override either way.
- What the Copilot harness does today on a launch-versus-stream mismatch (refuse, or record the stream's model). Item 4 fixes what the receipt must say; the slice adapts the harness if it differs.
- Which events of a Copilot (or agy, or Claude) stream carry a model id. Item 4's binding rule needs every one of them; a missed one could hide a conflict.

## 15. Amendment 153-A5 (approved 2026-12-25, drafted 2026-12-24): a stop rule for review reads, three kinds of spec change, and specs that hold only rules

**Status: approved** by the operator on 2026-12-25 (PR #1476), at `dc6d5b68e`, in their words: "i approve 153-A5, 106-A10 and 141-E3. merge #1476, #1477 and #1482?". Drafted by the architect, with the orchestrator session as scribe, on the operator's words of 2026-12-24 approving the drafting: "yes to B and to all 4 of your questions". Drafting is not approval. This section binds nothing until the operator approves it in their own words. Sections 1 to 14 keep their text, except where §15.2 says how a later change is made. The rules agreed between the architect and the strategist are stated here. Every check named is a criterion for a later slice (§15.6): **none of it is built.**

### 15.1 Problem

The red-team seat almost never says `accept` (14 of 359 reads), so a read series ends only when the operator approves. A series has no stopping signal of its own, and specs grow with every round: this spec is about 13,000 words, and 058, 135 and 138b carry long amendment, review and decision histories that a builder must read past.

The evidence is the Stage A count (`missions/2026-12-24-stage-a-review-yield/REPORT.md`, on branch `research/stage-a-findings`, PR #1475; an agent finding, not validated). It counted 359 cross-family red-team reads of 104 changes since this spec was approved:

- Reads 4 and later are 40% of reads (142 of 359). They give about 14% of the estimated defect-preventing findings (27 of 194).
- Estimated defect-preventing findings per read fall from 0.96 (read 1) to 0.76 (read 2), 0.40 (read 3) and 0.19 (reads 4 and later).
- Code reads keep their value through read 2: 37% and 42% of coded code findings were defects, against 16% and 12% for spec text. At read 3 both fall to 14%.
- The P0 share falls from 21% at read 1 to 15% at read 3 and later. This needs no coder's judgement.
- Its limits: the defect call agrees only fairly with a blind OpenAI judge (kappa 0.17 to 0.37), and the blind subset alone does not show the fall. Gate-path changes had 14 reads, too few to judge apart. The report treats the fall after read 2 as likely, not proven.

### 15.2 The change

**1. The stop rule.** It applies to every series of cross-family red-team reads of one change in Delphi's own repository: a spec change under this spec, and a code pull request read under `specs/135` §20.

1. **Two reads by default.** Read 1 reads the change. The author applies its findings or dispositions them. Read 2 reads the text as it then stands: a full read, or a delta read within §3.1's caps.
2. **A third full read only for a gate-path or security-shaped change.** Gate-path: the change touches a path in `merge-gates.toml`. Security-shaped: the change touches the sandbox, an approval or authorization path, a credential or secret, taint or trust computation, or the review verifier itself (V0). The author states which applies in the change's record (item 4). When in doubt, the operator decides.
3. **The scheduled last read.** The last read the schedule allows (read 2, or read 3 under item 2) is the *scheduled last read*, whether it is a full or a delta read.
4. **One delta read after an applied P0, and it is the last.** The author may apply a P0 found by the scheduled last read. That gets exactly one delta read, limited to the lines the fix changed (§3.1's `since:`, within its caps). After it, no read is asked, and the operator decides: approve on §3's evidence, waive in their own words (§3.4), or order a new change. A fix that goes outside the lines a delta read may cover gets no further read: the text is left without a counting chain, so it is not approved on review evidence, only on a waiver.
5. **Every P0 is dispositioned.** OD-1 applies to every P0, the delta read's included: each gets a disposition item under §3.1 (`applied`, `rejected` with a reason, or `forwarded`). A line on the open-issues list is not a disposition. A P0 of the delta read that is not dispositioned leaves the review not counting (§3.2), and the operator decides as in item 4.
6. **Where the other findings go.** A P1 or P2 of the scheduled last read, and every P1 or P2 of the delta read, goes to the spec's open-issues list and is not applied to the current change. Applying it would change the text and need another read (§3.1). The list is `missions/2026-10-23-foundational-design/open-issues/<spec>.md`, one line per finding: the read id, the severity and one sentence. The next change to that spec takes the list up as a batch. Findings of earlier reads are applied or dispositioned as today.
7. **What it does not change.** §3's evidence rules stand. A review counts only for the hash it read. A delta read is still needed after any edit to a counted text. Reaching the cap never supplies missing evidence, disposes of a P0 or carries an approval to changed text. The cap is on how many reads an agent asks for. The operator may ask for more reads in their own words; an agent may not.

**2. Three kinds of change.** Every change to a spec is one of three. Its record says which.

| Kind | What it may do | Reads (item 1) | Limits | Where its record lives |
| :-- | :-- | :-- | :-- | :-- |
| **Erratum** | Corrects text so that it says what the approved requirements already require, and nothing else: a wrong count, a stale path, a typo, a test name that does not exist where the criterion is unchanged. The test is equivalence to the approved text, never agreement with what was built. | One read; two on a gate path | At most 5 rules touched and 60 changed lines. Over either, it is a revision. The counted read must say the change is equivalent, on the final hash. A read that disputes it, or cannot tell, makes it a revision. | Edited in place. The commit carries the trailer `Spec-Change: erratum`. |
| **Revision** | Changes behaviour in place | Two reads (item 1) | Below the new-version threshold | Edited in place. Its slices, its criteria-to-tests table and the operator's approval words are in a tracker file, `missions/2026-10-23-foundational-design/tracker/<spec>/<revision id>.md`, not in the spec. The commit carries `Spec-Change: revision`. |
| **New version** | A new numbered spec whose frontmatter names `supersedes: specs/<old file>` | Two reads; three if gate-path or security-shaped | Required when the scope or the authority model changes, or when about a third or more of the old spec's rules would change | The new spec. The old one takes `status: superseded` and is not edited again. |

The erratum's limits rest on two items the operator answered in the spec-rewrite decisions (`missions/2026-12-22-spec-rewrite/DECISIONS.md`, on branch `spec-rewrite`): **g5-d10**, what counts as software too small for a spec, and **g5-c04**, the charter, template and skill stating the current review rule. Both are listed there under "Waiting for a charter change". **The erratum rule takes effect only once the operator ratifies those charter changes at a terminal** (`GOVERNANCE.md` §5.7). Until then an erratum is reviewed as an amendment is today.

**3. A converted spec holds only rules in force.** A spec is converted when it is written new after this amendment is approved, or when a revision converts an area of it (item 5).

1. Its text holds the rules in force and what a reader needs to apply them: scope, the rules, the acceptance criteria, Authority where it applies, Simpler Alternative Considered and the Verification Plan (`delphi check spec`).
2. It holds no amendment sections, review logs, decision tables, status prose, or "what changed" notes. Git holds the history. The tracker file of each revision holds its record, and the open-issues list holds the findings waiting.
3. **Frontmatter.** One status word: `draft`, `approved` or `superseded`. `approved_by:`, `reviewed_by:` and `review_exception:` stay in the frontmatter, where `delphi merge`, §3 and §3.4 read them. `approved_by:` holds the latest approval only. It names the revision and the **approved commit**: the full id of the commit whose copy of this spec file the operator's words approve, and the git blob id of the file in that commit. The approved commit is never the commit that writes `approved_by:`; a commit cannot name itself. **Who writes the approval keys is unchanged.** Only the existing approval-recording path writes `status: approved`, `approved_by:` and `review_exception:`: the session whose turn holds the operator's own words (§3.4, `specs/094`, `specs/135` §20.3). No builder, no building pull request and no other session or agent writes them, and this amendment gives no one a new way to. That session's commit comes after the approved commit and changes, in this file, only the four frontmatter keys §3.1 item 1 leaves out of the review hash. An approval of other text does not approve this text: a revision on its branch still carries the last approval's `approved_by:`, `reviewed_by:` and `review_exception:`, and all three are stale until the operator's words for the revised text are written there, by the session that holds them. **Merge refuses stale approval (AC 153-A5-9, slice A5-M1; not built).** This is a freshness check: it shows that the text that would land is the text the approval names. It stands beside the operator's approval and §3's evidence and replaces neither. A matching commit, blob and hash are never evidence that the operator approved anything; that is still shown only by the operator's act on the merge (§3.4: a native merge, `delphi merge <PR>` at a terminal, or `--operator-said` with their words) and by keys written through the path above. When every hash matches and that act is missing, merge refuses. The check reads the spec file in the **candidate merge tree**: the tree the merge would land, the pull request's head merged into the target branch's tip at the time of the merge, never the pull request's head alone. For a spec that says `approved` in that tree, `delphi merge` refuses unless all of these hold: the approved commit is an ancestor of the head being merged; the file's blob in that commit has the blob id named; the review hash (§3.1) of that blob equals the review hash of the file in the candidate merge tree, so a merge that is clean for git still refuses when the target branch edited the same spec after the approval; and every record `reviewed_by:` cites, and a `review_exception:` with `covers_to`, ends at that same hash, as §3.1 and §3.4 already require. Until A5-M1 merges nothing refuses this, and the operator and the session that records the approval hold to it by hand. Earlier approvals are in the tracker files and in git (OD-D2).
4. **Rule ids.** Each rule carries an id unique in its spec (`R<n>`), never reused after the rule is removed.
5. **Build tags.** Each rule not yet built ends with "(not built)". The tag is spec text and is in the review hash: this amendment leaves nothing new out of §3.1's hash. Removing a tag is therefore an edit like any other. The architect makes it, after the slice's tracker file says `merged`, and it needs the delta read §3.1 requires; tags of several slices may be removed in one change. A builder never removes a tag (`GOVERNANCE.md` §1.4, and §2's bound commit, the one exception to it), and a building pull request makes no edit to the spec. Leaving the tag out of the hash, or letting the building pull request remove it, is not part of this amendment, because nothing that would make it safe exists. It would need all three of these in force first: the operator's ratification at a terminal of a change to both charter provisions (§1.4, and §2's statement that the bound commit is the one exception); a check at merge that refuses a tag's removal unless verified build evidence for that rule's slice exists, the slice's merged pull request and its named tests passing, not a tracker file's word alone; and a hash rule that leaves out only a parsed marker at the end of a rule, never that string wherever it appears. A later revision may propose it then, with its own review.

**Converted areas.** Conversion is per section. The frontmatter key `converted:` lists the top-level sections already converted, or says `all`. Shape and rule-id checks judge only the listed sections. A file with sections not yet converted may keep its history in them.

**4. Size.** A converted spec (`converted: all`) warns at 12,000 words and fails at 15,000. Words are counted as `wc -w` counts them, over the body without the frontmatter. A spec not converted, or converted only in part, gets the warning only; it is a candidate for conversion, never refused for its size. This spec, with this amendment, is about 15,500 words: under this rule it would warn (it is not converted), and it converts at its next revision.

**5. Convert on touch.**

1. A spec not converted takes errata only.
2. Its next revision converts the area it changes first: the sections the revision touches are rewritten as rules in force, with their amendment, review and decision history removed to git. The rest of the spec waits for its own next revision.
3. Conversion never blocks a fix. A bug fix that restores what an approved spec already says needs no conversion and no amendment (g5-d10, once ratified).
4. For 058, 135 and 138b, which are long mostly because of history, the history and review records may move to an appendix file beside the spec (`specs/<file>.history.md`) in one change. That change rewords no rule and moves no rule in force: only review logs, answered decision tables and status prose move, and every acceptance criterion id and every section number that another spec or a tracker file cites still resolves in the spec. A review and approval record the spec's frontmatter cites stays where it resolves.
5. Spec 153 (this file) is written in the old format because the rule it states is not in force yet. This amendment is the last of its kind here.

**6. Ownership.**

1. The architect owns the spec text: rules, rule ids and conversions.
2. The building pull request does not edit the spec. Its body names the rules it builds. The architect removes their build tags afterwards (item 3.5).
3. The orchestrator reports the open-issue count per spec at each release, in the release pull request's body, and names any spec whose list is older than two releases.

### 15.3 Authority

This amendment narrows how many reads an agent asks for. It never widens what counts as evidence, and it never lets an agent approve:

- A cap on reads changes nothing in §3. A change that has not met §3's evidence still fails it, whatever the cap.
- "The operator decides" means their own words, as §3.4 and `specs/094` require. An agent may not waive, order a fourth read or approve.
- An erratum is still reviewed and approved by the operator. Its smaller read count takes effect only after the charter ratification of §15.2 item 2, and only when the counted read says the change is equivalent.
- A building pull request makes no edit to a spec. A build tag is in the review hash, and only the architect removes one, as a reviewed edit (§15.2 item 3.5). This amendment asks for no charter exception for it.
- `approved_by:` approves only the text of the approved commit it names (§15.2 item 3.3). Only the session whose turn holds the operator's own words writes the approval keys, and it may not name a commit those words do not cover. The check at merge is a freshness check, never evidence of approval: matching hashes approve nothing, and it is not built (A5-M1), so until then this is held by hand, and this amendment says so instead of claiming a check.
- Moving history to an appendix file rewords no rule. A move that changes a rule is a revision.
- Classifying a change as erratum, revision or new version is the author's claim. The read count follows that claim only when the counted read confirms an erratum is equivalent. The reviewer or the operator may reject the claim. A check (AC-153-A5-4) holds an erratum to its line and rule limits.

### 15.4 Acceptance criteria (for later slices; none is built)

| AC | Criterion | Test or check |
| :-- | :-- | :-- |
| 153-A5-1 | A converted section with a heading that names an amendment, a review, a decision table or a status section (for example `## Amendment`, `## Review of`, `## Decisions`, `**Status:`) fails `delphi lint` (`spec-shape`). A section not listed in `converted:` is not judged, in the same file too. | `spec_shape_refuses_history_headings_in_a_converted_section`, `spec_shape_judges_a_mixed_file_by_section`, `spec_shape_ignores_a_spec_not_converted` |
| 153-A5-2 | A spec with `converted: all` over 15,000 words fails, and one over 12,000 warns. Any other spec over 12,000 warns only. | `spec_shape_word_cap` |
| 153-A5-3 | Two rules with the same id in one converted spec fail. | `spec_shape_rule_ids_are_unique` |
| 153-A5-4 | A commit that changes a spec carries `Spec-Change: erratum`, `revision` or `version`. An erratum over 5 rules or 60 changed lines fails `forge preflight`. A revision without its tracker file fails. | `preflight_spec_change_trailer`, `preflight_erratum_limits`, `preflight_revision_has_a_tracker_file` |
| 153-A5-5 | A rule without the tag whose slice's tracker file says `not-built` fails. A rule tagged "(not built)" whose slice says `merged` warns, never fails: the architect's removal is due. The tag is in the review hash: removing it changes the hash. | `spec_shape_build_tags_match_the_tracker`, `build_tag_is_in_the_review_hash` |
| 153-A5-6 | A rule without the tag that names no test warns, never fails. | `spec_shape_built_rule_names_its_test_warns` |
| 153-A5-7 | `delphi lint` checks the format of an open-issues file (one line per finding, a read id, a severity). The release checklist prints the count per spec. | `open_issues_file_format`, the release checklist test |
| 153-A5-8 | A history move for 058, 135 or 138b changes no line outside the moved blocks, and after it every acceptance criterion id, every section number cited by another spec or tracker file, and every record cited in the frontmatter still resolves. A move of an unchanged rule in force fails. | `history_move_rewords_no_rule`, `history_move_keeps_every_cited_id`, `history_move_refuses_a_rule_in_force` |
| 153-A5-9 | A freshness check, run on the spec file in the candidate merge tree (the pull request's head merged into the target branch's tip, the tree that would land), never on the pull request's head alone. For a converted spec that says `approved` in that tree, `delphi merge` refuses when `approved_by:` names no approved commit and blob id; when that commit is not an ancestor of the head; when the file's blob in that commit is not the blob named; when the review hash of that blob differs from the review hash of the file in the candidate merge tree (a revision carrying the last approval, or a clean merge where the target branch edited the same spec after the approval); or when a record cited in `reviewed_by:`, or a `review_exception:` with `covers_to`, does not end at that tree's review hash. Passing the check is not approval: with every hash matching and no operator approval record for the merge (§3.4: no terminal, no `--operator-said`), merge still refuses. When only the four excluded frontmatter keys differ from the approved blob, the check finds the text fresh; it decides nothing about who may write those keys (§15.2 item 3.3). | `merge_refuses_a_revision_with_a_stale_approved_by`, `merge_refuses_stale_reviewed_by_or_review_exception`, `merge_refuses_an_approved_commit_that_is_not_an_ancestor`, `merge_refuses_a_blob_id_mismatch`, `merge_refuses_matching_hashes_without_an_operator_approval_record`, `merge_refuses_a_clean_merge_where_main_edited_the_spec_after_approval`, `freshness_check_passes_when_only_the_excluded_keys_differ` |

The stop rule itself (item 1) is not checked in code in this cut. The orchestrator and the operator hold to it. A read counter is OD-D3.

### 15.5 Simpler Alternative Considered

Write only the stop rule into the spec-authoring skill and change nothing else. Rejected: the reads stop, but the open findings have nowhere to go except back into the change as repairs, and the specs keep growing by appended history. The rule and the shape rules are one change because each needs the other. A lighter version also rejected: a size cap alone. It would push history into appendices without stopping it from being written.

### 15.6 Slices

| Slice | Criteria closed | Files | Lines (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| A5-S0 | (this amendment) | this file, `compiled/` | 200 | none | the operator's approval |
| A5-K1 | 153-A5-1 to 153-A5-3, 153-A5-5, 153-A5-6 | `crates/delphi/src/lint.rs` (`spec-shape`) and the `converted:` frontmatter key | 300 | A5-S0 | none |
| A5-K2 | 153-A5-4 | `crates/delphi/src/forge_preflight.rs` | 200 | A5-S0 | none |
| A5-K3 | 153-A5-7 | `crates/delphi/src/lint.rs`, the release checklist, `skills/spec-authoring/` (skeleton and skill text) | 150 | A5-S0 | none |
| A5-H1 | 153-A5-8 | `specs/058`, `specs/135`, `specs/138b` and their `.history.md` files | moves only | A5-K1 | the operator's approval of each move |
| A5-M1 | 153-A5-9 | `crates/delphi/src/merge/check.rs` and its tests | 200 | A5-S0 | the operator at a terminal (`crates/delphi/src/merge/**` is a gate path) |
| A5-C1 | (charter) | `GOVERNANCE.md` (g5-d10 and g5-c04) | 20 | none | the operator at a terminal |

### 15.7 What is not verified

- That the fall in defect-preventing findings after read 2 is real. Stage A calls it likely, not proven, and its blind check does not show the fall alone.
- That gate-path changes need a third read. 14 gate-path reads are too few to say.
- That "about a third of the rules" can be counted for an old spec, which has no rule ids.
- That 60 lines and 5 rules separate errata from revisions well. These are the architect's and the strategist's estimates.
- The word counts. They are from `wc -w` on 2026-12-24.

### 15.8 Decisions for the operator

| OD | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-D1 | Does the stop rule cover code pull-request reads under `specs/135` §20 as well as spec changes? | Yes, as a trial reviewed after two releases, reported apart from spec reads. Stage A shows code reads keep their value through read 2 and fall after it, on thin numbers. | yes | none |
| OD-D2 | Keep `approved_by:` in the frontmatter of a converted spec, holding the latest approval, because `delphi merge` reads it there? | Yes, until a gate-path slice teaches `delphi merge` to read the tracker file. | yes | A5-K1 |
| OD-D3 | Build a read counter that warns when a third read of a change is asked without a gate-path or security mark? | Not now. Measure first, for two releases, from the daemon's events: every read asked, zero-finding reads included, by kind of change, by gate or security mark, and whether it counted as evidence. Then decide. | yes | none |
| OD-D4 | Where does the open-issues list live? | `missions/2026-10-23-foundational-design/open-issues/<spec>.md`, outside the tracker folder, whose files the lint reads as slices. | yes | A5-K3 |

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

## Review of 2026-12-24, 153-A5 first read

Red-team read `t_0267` of 153-A5 at `ad2b0d1ab6fb`, through `ask_family` (seat `red-team`), served by gpt-6.2-sol (openai) through copilot; host family claude, `host-declared`; the receipt marks it not eligible as a required review (rubric drift, informational until A8-W1). Verdict `changes`: one P0, four P1, one P2.

- t_0267-P0: applied (§15.2 item 3.5, §15.3, AC 153-A5-5, slice A5-C1): the tag is removed only as one string with the tracker in the same pull request, is left out of the review hash, and waits for a charter change; until then the architect removes tags.
- t_0267-P1-1: applied (§15.2 item 1.3 to 1.6): the scheduled last read is defined whether full or delta; OD-1 covers every P0, the delta read's included; a list line is not a disposition; a fix outside the delta's reach is left to a waiver.
- t_0267-P1-2: applied (§15.2 item 2, §15.3): an erratum is defined by equivalence to the approved text, never to what was built, and the counted read must confirm it on the final hash.
- t_0267-P1-3: applied (§15.2 item 3.3): `reviewed_by` and `review_exception` stay in the frontmatter; `approved_by` names the revision and head it approves, and an approval of another head approves nothing.
- t_0267-P1-4: applied (§15.2 "Converted areas", AC 153-A5-1, 153-A5-2, 153-A5-8): conversion is per section through `converted:`; a history move keeps every cited id and record resolvable and refuses a rule in force.
- t_0267-P2: applied (OD-D1, OD-D3): code-read coverage is a trial reported apart; measurement counts every read asked, zero-finding reads included.

## Review of 2026-12-24, 153-A5 second read

Red-team read `t_0276` of 153-A5 at `0a5eab77642f`, the second and last read asked (the cap this draft proposes, applied by the architect to itself), served by gpt-6.2-sol (openai) through copilot; host family claude, `host-declared`; not eligible as a required review (rubric drift). Verdict `changes`: two P0, three P1, one P2. It found the fixes for the last-read definition, delta-read P0 dispositions and the erratum's equivalence standard hold. The operator then ordered the two P0 fixes and one delta read of them (§15.2 item 1.4); the P1 and P2 findings are not applied and go to the open-issues list.

- t_0276-P0-1: applied (§15.2 item 3.5, item 6.2, §15.3, AC 153-A5-5, slices A5-K1 and A5-C1): the build tag stays in the review hash, only the architect removes one as a reviewed edit, and leaving it out waits for both charter provisions, a merge-time check against verified build evidence and a parsed marker, none of which this amendment claims.
- t_0276-P0-2: applied (§15.2 item 3.3, §15.3, AC 153-A5-9, slice A5-M1): `approved_by` names the approved commit and its blob id, never the recording commit; merge refuses a stale `approved_by`, `reviewed_by` or `review_exception` by comparing review hashes, stated as not built.
- t_0276-P1-1: forwarded to specs/153-A5 (§15.2 item 1): open; track scheduled reads apart from eligible evidence and report at the cap whether an eligible full anchor, a delta chain to the final hash and every P0 disposition exist.
- t_0276-P1-2: forwarded to specs/153-A5 (§15.2 item 2): open; say which schedule wins for a security-shaped erratum off a gate path, and that a split or uncertain equivalence call on a two-read erratum makes it a revision.
- t_0276-P1-3: forwarded to specs/153-A5 (§15.2 "Converted areas", §15.2 item 5.1, AC 153-A5-3): open; require each touched section to stay or become listed in `converted:`, check rule ids across all listed sections, and fix "takes errata only" against the converting revision.
- t_0276-P2: forwarded to specs/153-A5 (OD-D3): open; define a two-release comparison by outcome (evidence at the cap, waivers, abandoned changes, late defects) before the trial.

## Review of 2026-12-24, 153-A5 delta read

Red-team read `t_0319` of 153-A5 at `8a9c0558c8cd`, the one delta read of the P0 fixes for `t_0276` and the last read (§15.2 item 1.4), through `ask_family` (seat `red-team`, the diff against `main` with only the changes since `474a10dc5` in scope), served by gpt-6.2-sol (openai) through copilot; host family claude, `host-declared`; not eligible as a required review (rubric drift, informational until A8-W1). Verdict `changes`: two P0, one P1. It found the build-tag fix holds and the approved-commit definition is not circular. Both P0 findings were then applied without a further read, on the operator's instruction; the P1 stays open.

- t_0319-A5-RT-1: applied (§15.2 item 3.3, §15.3, AC 153-A5-9): only the existing approval-recording path, the session holding the operator's own words, writes the approval keys; the hash and blob match is a freshness check beside the operator's approval and §3's evidence, never evidence of approval; a test refuses matching hashes without an operator approval record.
- t_0319-A5-RT-2: applied (§15.2 item 3.3, AC 153-A5-9): the check runs on the spec file in the candidate merge tree, the tree that would land, not on the pull request's head; a test refuses a clean merge where main edited the same spec after the approval.
- t_0319-A5-RT-3: forwarded to specs/153-A5 (AC 153-A5-5, slice A5-K1): open, P1; an untagged rule with no tracker mapping, or conflicting ones, is not covered; require one slice record marked `merged` and test both cases.
