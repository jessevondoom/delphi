---
id: spec-135-the-forge-first-cut-slice-claims-a-finisher-and-a-cross-family-review-that-runs-the-tests
title: "135: The forge, first cut: slice claims, a finisher, and a cross-family review that runs the tests"
author: architect
timestamp: 2026-11-20T00:00:00Z
status: approved   # by the operator, 2026-11-20, IN ADVANCE, in a host session ("build F0 to F2 then we can try F4?"), said of a plan shown to them in that session (F0 slice claims, F1 a deterministic finisher, F2 a cross-family reviewer that can run the tests, F3 deferred, F4 a replay experiment). This text was written afterwards by an architect agent from that plan and the code; the operator has not read it line by line. No Council has read it. Open decisions (section 11) take their recommendations unless the operator says otherwise. F4 spends the operator's tokens and runs only on the operator's yes for it.
approved_by: operator (2026-11-20, in advance, on the plan; 135-A7 approved 2026-12-18, PR #1295, at 376604c2a, "approve 135-A7"; 135-A8 approved 2026-12-18, PR #1301, at 381d5fb4b7aa, "approve […] 135-A8 (#1301) […]")
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # code anchors read on 2026-11-20 at main a0e50f93. The motivating failures are from the operator's own sessions (duplicate builds of 028-A1 E1-E4 on 2026-10-28; finishing chores missed in several PRs). Whether cargo builds in the investigation sandbox with no network is NOT verified (section 6.4).
source_mission: 2026-11-20-forge
tags: [spec, forge, build, claims, finisher, review, cross-family, sandbox, host, free-keys, session-identity, coordination]
---

# Spec 135: The forge, first cut: slice claims, a finisher, and a cross-family review that runs the tests

> **Amendment 135-A8 (approved 2026-12-18 by the operator, §21):** every `ask_family` seat gets read tools by default, unless turned off per call or per workspace (the operator's decisions, with consent to send tracked files to the provider), equally on Claude and, each after its probe, agy and Copilot; other seats read only when the call asks; seats fail over within their family.

> **Status: approved by the operator in advance, on the plan, 2026-11-20** (see the frontmatter). Built in slices F0, F1 and F2 (section 9).
> **Amendment 135-A1 (section 15):** Approved by the operator on 2026-12-03 (in one message with the bounded-help amendment to spec 062: "… are approved as recommended"). Every open decision of 15.12 takes its recommendation. Its slices may now be claimed and built, once this text is on `main`.
> **Amendment 135-A2 (section 16):** Approved by the operator on 2026-12-05, in advance, on the lessons ("yes let's adopt 1-3 and i'll track the projcet, generally"): a forge briefing at session start and a stop check for builders. Its open questions OD-11 to OD-16 were decided by the operator on 2026-12-05, as recommended ("1006 and 1007 decisions as recommended, merge both"; 16.10). Its slices may be claimed and built once this text is on `main`.
> **Amendment 135-A3 (section 17):** Approved by the operator on 2026-12-05, in advance, in a host session ("we should add a small skill reminding agents to coordinate across sessions both for resource management and to stop conflicts, but also to find better outcomes as the new card type request shows"), its order-by-impact addition (17.2 item 5) on 2026-12-05 ("i do want that added, yes"), and its messenger rule (17.2 item 6) on 2026-12-05 ("one minor addition to the protocol — let's think of @[messenger] as the agent and also conduit for messages between threads. since we'd @[messenger] for speaking with APIs off the machine let's add a rule that the message from another thread should be highlighted with the name/role of the messenger when those messages come up in the terminal. build consistency and reinforce agent roles even when they do not engage an LLM"), with its header and role-voice lines on 2026-12-05 ("i want 2 for sure, and if 1 makes it easier to understand when there are multiple threads that makes a lot of sense to me, thought i'd want to keep the human-readible notes as coming from [messenger]"), narrowed to agents the session does not directly control on 2026-12-05 ("1014 is one of your own subagents, yeah? are you counting those as cross-thread communications? i would have expected to only see [messenger] if it ws coming from an agent you don't directly control"). The text was written afterwards by a builder agent from those words; the operator has not read it line by line. No Council has read it. One slice, C1: a skill, no code.
> **Amendment 135-A4 (section 18):** Approved by the operator on 2026-12-06 ("3 follow your recommendation"): an erratum to AC-89 and 16.4 item 4, which now say a `stops.jsonl` row is written only for a stop let through while the slice is unfinished, as built. No slice and no code change.
> **Amendment 135-A5 (section 19):** Approved by the operator on 2026-12-06 ("approve and merge 1033 and 1034 when ready"), its open questions OQ-A5-1 to OQ-A5-8 as recommended: a machine-wide merge lane held by `delphi merge` (A5-L1, a gate path, merged by the operator at a terminal), a heavy-work register (`forge heavy start`/`done`, A5-H1) and `forge status` (A5-V1), in a machine directory shared by every home. It implements the local tier of spec 011 §13 (amendment 011-A1). Its slices may be claimed and built once this text is on `main`.
> **Amendment 135-A6 (section 20) is approved** (operator, 2026-12-06, in the words "merge 1065 and 1067, approve and merge 1066"): impact tiers for CPU and merge priority, where approval records are written, standing operator instructions, and cross-family reads of a pull request in batches.
> **Amendment 135-A7 (section 22; drafted as section 21) is approved** (operator, 2026-12-18, in the words "approve 135-A7"; drafted 2026-12-17, revised 2026-12-18 after cross-family reads): `delphi forge claim` takes a free task key (`fix:`, `review:`, `deps:`, `task:`) as well as `<spec> <slice>`. Keys live in their own local file. Ownership is advisory and not secret: acquiring refuses any live key, and only the owner, or an explicit, recorded `--take`, can renew or release. Amendment slices (`A<n>-…`) need their amendment's own approval, checked in code. Its slices A7-K1 and A7-K2 may be claimed and built. Spec 001 amendment 001-A9 §6H (approved 2026-12-18, #1293) depends on it.
> **Number:** 135. On 2026-11-20 133 and 134 are taken by pull request #812 (the spec-to-build handoff contract and its charter sibling). That spec states the build contract in skills; this one adds code a builder calls. They do not overlap: F1's tracker check (section 5.3) is the code form of #812's tracker rule.
> **Builds on:** [`specs/094`](094-core-repo-merge-flow.md) (merge flow, gate-changing paths), [`specs/098`](098-where-agents-run-host-first-locus-and-the-inside-exceptions.md) §10 (builder in the host), [`specs/104`](104-responsive-foreign-seats-jobs-progress-concurrency-standing-consent-and-a-four-call-panel.md) (`ask_family` as a job, standing consent), [`specs/116`](116-memory-that-grows-a-provisional-tier-findings-consolidation-and-a-larger-start-context.md) §8.1 (the investigation copy), [`specs/093`](093-authority-invariants-batch1.md) K1 (spawn sites), heuristics `[H-007]` and `[H-008]`.

## 1. Scope and objectives

The idea discussed with the operator was a "forge": a host calls Delphi with an approved slice and gets a pull request back, built by seats of several model families. Read against what actually goes wrong, most of the value is not in many writers. It is in four recurring failures, three of which need no model at all:

1. **Two sessions build the same slice.** On 2026-10-28 two sessions each built 028-A1's E1 to E4; about a day of work was thrown away. Nothing in Delphi says a slice is taken; a tracker row says "not started" until a pull request merges.
2. **The finishing chores are missed.** Regenerating `docs/reference/`, the ecosystem files and `compiled/`, and updating the tracker row, are deterministic and keep being forgotten; `tests/docs.rs` then fails in CI.
3. **Claude reviews Claude.** A host builder's own review is the author's family (`[H-008]` says not to); `ask_family` reviewers read a diff but cannot run anything.
4. (Deferred, F3) **All writing burns one family's quota.**

This spec builds the first three as independent tools, each useful alone:

- **F0, slice claims** (section 4): `delphi forge claim|release|list`.
- **F1, the finisher** (section 5): `delphi forge finish`.
- **F2, a cross-family review that runs the tests** (section 6): the MCP tool `request_review`.

and states the experiment, **F4** (section 7), that decides whether the full forge (**F3**, section 8) is worth building.

### 1.1 Non-goals

- **No writer seats inside the daemon** (F3). Deferred to its own spec, gated on F4.
- **No change to `delphi merge`.** `crates/delphi/src/merge/**` is a gate-changing path (094 §3.4). Releasing a claim when its pull request merges (F0b) is specified in section 8 and built in its own pull request, which the operator merges at a terminal.
- **No new process start in the CLI.** `crates/delphi/tests/spawn_sites.toml` is a gate file; F1 does not run cargo (F1b, section 8).
- **No new authority.** A claim is a courtesy between sessions, not a lock on the repository; a review is advice and changes no gate. Nothing here merges, approves, or lets a seat act.
- **No edit to `AGENTS.md`** (gate-changing). Section 10 proposes the line for the operator.

### 1.2 Simpler alternative considered

- **Alternative:** prose only. Tell every session in `AGENTS.md` to run `gh pr list` before a slice and to regenerate the docs before a pull request.
- **Why rejected:** that is what the memory note of 2026-10-28 already says, and it is a rule that was broken twice (`[H-005]`: two strikes, a script). An open pull request appears only when a session pushes, hours into a slice, so `gh pr list` cannot see a slice that is being built. The finishing chores are deterministic and belong in code (operator, "deterministic work in code, not models").

### 1.3 Options considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional | a local claims file under `$DELPHI_HOME`, a finisher that regenerates in-process, a daemon review job on the `ask_family` plumbing | unit tests on the file and the regenerators; a daemon test with a fake seat |
| B | constraint removed: "claims are local" | claims as draft pull requests or a branch-name convention on GitHub, visible across machines | a claim made on one machine is refused on another |
| C | inversion: the reviewer does not run the tests, Delphi does | the daemon runs the gate commands in the sandboxed copy and hands the seat the results; the seat may ask for up to three more commands, which code checks and runs | a seat with no tools reaches a verdict that cites a test it asked to run |

Chosen: **A, with C for F2.** B was rejected for now: every session on record ran on one machine, B needs the network and `gh` on each claim, and a draft pull request with no commits is noise in the queue. C replaces "give a foreign seat a shell", which no carrier but agy can do today (Copilot and Codex are L0, spec 132 §6.2), with a design that works for every family because the seat needs no tools. Flagged by the guard (a new layer of abstraction with no test of its own): none.

## 2. Terms

- **Slice:** a row of the spec tracker, `| <spec> | <slice> | <content> | <state> |`, or a slice heading in a spec. Slice ids are short and not uniform (`S0`, `C1`, `K3b`, `E2`).
- **Holder:** who holds a claim, named by `--by` or, by default, the git branch checked out at `--repo`.
- **Review copy:** an investigation copy (spec 116 §8.1) of the registered project, checked out at the branch under review.

## 3. Where the code goes

| What | Where |
| :-- | :-- |
| the command `forge` and its help | `CMDS` in `crates/delphi/src/main.rs`; dispatched like `specs` (daemon-free, `main.rs` skip list) |
| claims | `crates/delphi/src/slice_claims.rs` (not `forge.rs`: `merge/forge.rs` is the GitHub "forge" of spec 094) |
| the finisher | `crates/delphi/src/finisher.rs`, calling `docs_cmd` and `spec_compile` functions in-process |
| the tracker reader | `crates/delphi/src/tracker.rs` (pure: text in, rows out) |
| the review | `crates/delphi-engine/src/review_job.rs` (daemon), `host.review` in `service.rs`, `request_review` in `mcp_host.rs`; result through the existing `host.ask_result` |
| the review copy at a branch | `Worktrees::create_investigation_at` in `crates/delphi-engine/src/worktree.rs` |

## 4. F0: slice claims

### 4.1 Commands

```
delphi forge claim <spec> <slice> [--by <holder>] [--ttl <dur>] [--take] [--repo <dir>] [--home <dir>]
delphi forge release <spec> <slice> [--by <holder>] [--repo <dir>] [--home <dir>]
delphi forge list [--all] [--json] [--repo <dir>] [--home <dir>]
```

- `<spec>` is resolved with `delphi_engine::spec_lookup::resolve` against `<repo>/specs` (a number, a stem or a unique prefix). A spec that does not exist is refused (exit 2). **A spec whose `status:` is not `approved` is refused** (exit 1): a draft is a proposal, not permission (No Spec, No Build).
- `<slice>` matches `^[A-Za-z0-9][A-Za-z0-9._§-]{0,15}$`, else exit 2.
- **The tracker is read, not trusted.** When the tracker (`missions/2026-10-23-foundational-design/spec-tracker.md`) has rows for the spec, a slice it does not list is claimed with a warning naming the slices it does list; a row whose state starts with `built and merged` or `merged` adds a warning that the slice may be done. Neither refuses: the tracker is free prose.
- `--by` defaults to the branch named in `<repo>/.git` (a worktree's `.git` file is followed to its `HEAD`; no git process runs). With no branch (a detached head) `--by` is required.

### 4.2 Behaviour

| Situation | `claim` does | Exit |
| :-- | :-- | :-- |
| no claim on this repo, spec and slice | records it, prints `claimed <spec> <slice> for <holder> until <time>` | 0 |
| a live claim by the same holder | renews it (new expiry) | 0 |
| a live claim by another holder | refuses, naming the holder, its branch, its worktree, when it was made and when it expires | 1 |
| the same, with `--take` | records the new claim with `took_from: <old holder>` and prints that | 0 |
| an expired claim by anyone | replaces it, printing that the old one had expired | 0 |

- `release` removes a claim of this holder (exit 0); releasing another holder's claim is refused (exit 1) unless the claim has expired. Releasing nothing is exit 0 with a note.
- `list` prints live claims for the repository (with `--all`, every repository and the expired ones), one line each, or JSON.
- The default `--ttl` is **8 h** (OD-1). A holder renews by claiming again; F1 renews the claim of the branch it runs on.

### 4.3 Storage

- `$DELPHI_HOME/forge/claims.json`, `{"version": 1, "claims": [...]}`, each claim `{repo, spec, slice, by, branch, worktree, at, expires, took_from?}` with RFC 3339 times. Directory 0700, file 0600.
- Every read-modify-write holds `delphi_core::lock::with_lock` on `$DELPHI_HOME/forge/claims.lock` and writes with `delphi_core::lock::write_atomic`. Two sessions claiming at once: exactly one wins.
- `repo` is the canonical path of the repository's common git directory (a worktree's `.git` file is followed through `commondir`), so every worktree of one checkout names the same repository.
- A malformed file is not overwritten: the command fails with exit 4 and names the file.

### 4.4 What it does not do

A claim binds only sessions that ask. It is local to one `$DELPHI_HOME`, so two machines (or two homes) do not see each other's claims. Nothing refuses a pull request for a claimed slice; that is F0b (section 8).

## 5. F1: the finisher

```
delphi forge finish [--check] [--spec <spec> --slice <slice>] [--body] [--repo <dir>] [--home <dir>]
```

### 5.1 Regenerate

In-process, with the same functions the drift tests use, it writes (or with `--check`, compares):

- `docs/reference/cli.md`, `docs/reference/delphi.1`, `docs/reference/catalog.md`, `docs/reference/execute-names.md`, `docs/reference/harness-coverage.md` (the set of `crates/delphi/tests/docs.rs`);
- the ecosystem files (`delphi docs ecosystem --write`);
- `compiled/` (`delphi specs compile`, through `spec_compile`; the finisher never names the compiled directory itself, `tests/compiled_specs.rs`).

It prints each file it changed (or, with `--check`, each that would change). The binary's own help text is what is written, so the finisher must be the binary built from the branch: it warns when the binary's version differs from `crates/delphi/Cargo.toml` at `--repo`.

### 5.2 Exit

`0`: nothing drifted (in `--check`) or everything was written and the tracker check passed. `1`: drift found in `--check`, or a tracker finding. `2`: usage. `4`: a generator failed.

### 5.3 The tracker check

The slice comes from `--spec`/`--slice`, else from this branch's live claim (section 4). With neither, the check is skipped with a note. Otherwise the tracker must have a row for the spec and slice, and its state must not start with `not built`, `not started` or `approved in advance` (case-insensitive): those say the row was not updated for the work. A finding prints the row and what to change; the finisher never edits the tracker (the state is prose only the builder can write).

**F1c (fix, 2026-11-22, on the operator's go in a host session: "can we start on C and D then the new slice you mentioned above while we wait on 881?").** A row has either shape the tracker uses: `| <spec> | <slice> | ... | <state> |` anywhere, or `| <slice> | ... | <state> |` inside the section of the nearest heading above it that names the spec (a heading that says `spec` or `specs` and the number; an amendment `028-A1` names `028`; a range `104 to 110` names each number in it). A section ends at the next heading of the same or a higher level; a table's header line is not a row; the slice id matches whole (`S1` is not `S16`), without bold or backticks around it. Until this fix only the first shape was read, so the check reported no row for slices such as 094 S16 whose section uses the second. A finding names the headings it searched. The claim warning of section 4.1 reads rows the same way.

### 5.4 Gates and the body

- The finisher **prints** the three gate commands of `AGENTS.md` and says they were not run by it. Running them is F1b (section 8).
- `--body` prints a pull request body skeleton: the spec's title, the slice's tracker row, the `Implements-Spec: specs/<file>` trailer to use, the files the finisher regenerated, and empty **Checked** and **Not verified** sections. It renews the branch's claim.

## 6. F2: a cross-family review that runs the tests

### 6.1 The call

MCP tool `request_review`, host RPC `host.review`:

| Field | Meaning |
| :-- | :-- |
| `cwd` | the host's worktree; required, absolute |
| `base` | the branch to diff against; default `main` |
| `spec`, `slice` | optional; the spec's text (or, with `slice`, the tracker row and the spec text) goes to the reviewer |
| `family` | optional; a configured, usable family other than the host's |
| `operator_confirmed` | as `ask_family`: the operator's yes for this call, or the ratified standing consent (spec 104 §5) |
| `model` | the host's self-reported model, for its family |

It answers at once with an `ask_id`; the host polls `ask_result` (the `asks` store of spec 104 is shared) and may `cancel_job`.

### 6.2 What the daemon does

1. **Checks before anything is spent.** `cwd` resolves (`scope::resolve`) to a registered project; its `.git` names a branch (`refs/heads/<b>`), and `<b>` is not `base`; the family rule and the budget are those of `ask_family` with **two** seats' ceiling (two rounds); consent as `ask_family`. A failure is an error and nothing runs.
2. **The review copy.** `create_investigation_at(project, key, b)`: the investigation copy of spec 116 §8.1, checked out at `refs/heads/<b>` instead of the project's head. Every git call (fetch, checkout, `diff --stat base...b`, `diff base...b`) is the daemon's and finishes before any sandboxed command runs. One review copy at a time (a semaphore); a second request waits.
3. **The tests, run by code.** The commands are `[forge] review_commands` (a list of argv; default: the `[exec]` test and check commands when they are set, else none). Each runs with `ExecEnv::run_investigation`: always under the OS sandbox, no network, nothing writable but the copy and its scratch, the `[exec]` timeout and output cap. **With no sandbox on the machine nothing runs**, and the result says `tests: not run (no sandbox)`; the review goes on without them. Each result keeps its argv, exit status, elapsed time and the last 4 000 characters of output.
4. **Round 1, no tools.** A seat of the chosen family, role `red-team`, run with `panel_foreign_run_seat(..., tools_none = true)`. Its brief: the spec text and slice row (as data), the diff stat, the diff (capped; see 6.3), the test results. It answers in the schema of 6.3. It may list up to **three** commands it wants run.
5. **Requested commands.** Each is refused when `ExecEnv::investigation_denied` names a rule, when it is not a plain argv (no shell line), or past the third. The rest run exactly as in step 3, labelled `requested_by: seat`.
6. **Round 2, no tools** (only when step 5 ran something): the same seat gets its Round 1 answer and the outputs, and gives its final answer in the schema of 6.3 without `run`.
7. **The copy is removed**, whatever happened (the guard of `open_investigation`).

### 6.3 Sizes and the answer

- The diff is capped at `[forge] review_diff_chars` (default 40 000, below agy's silent cut of about 47k tokens with room for the brief). Past the cap, whole files are dropped from the end, the stat is kept, and the brief says which files were left out.
- The seat answers JSON: `{"verdict": "accept" | "changes" | "unsure", "findings": [{"severity": "high" | "medium" | "low", "file": "...", "line": n?, "claim": "...", "evidence": "..."}], "run": [[argv...], ...]?}`. An answer that does not parse gets the one retry of spec 128 S2; then the result says `unanswered` and keeps the text.

The result: `{status, ask_id, verdict, findings, commands: [{argv, exit, elapsed_ms, requested_by: "delphi" | "seat", refused?, tail}], tests_run: bool, family_requested, family_served, host_family, receipt, diff: {files, truncated}, note}`. The note says: advice; it binds nothing; the reviewer had no tools; every command was run by Delphi under the sandbox with no network; the family shown is the served one from the receipt.

### 6.4 What is not verified

Whether `cargo test` builds in the sandbox with no network (it needs the registry cache readable and `--offline`, and a full build of the workspace in a copy costs minutes and gigabytes). F2 does not depend on it: the configured commands may be anything, and a command that cannot build is reported as such. F4 measures it on the first live run.

## 7. F4: the experiment

Run on the operator's yes, spending their tokens.

1. **F2 on known defects.** Three merged pull requests where a later fix found a defect: review each pre-fix head with F2 on each available non-Claude family. Count defects found, false findings, tokens, wall time, and whether the tests ran in the sandbox.
2. **F1 on known drift.** The last ten pull requests whose first CI run failed `tests/docs.rs` or `compiled_specs`: would `forge finish --check` at their head have caught it?
3. **F0 by use.** For two weeks: claims made, refusals, `--take`s, and any duplicate build that happened anyway.

The report (`missions/2026-11-20-forge/F4-REPORT.md`) decides whether F3 gets a spec. **F3 is warranted only if** F2's other-family review finds defects Claude's own review did not, at a cost the operator accepts.

## 8. Deferred

- **F0b, release on merge and a claim check in `delphi merge`** (gate-changing; its own pull request, merged at a terminal): `after_merge` releases the claims of the merged branch; `evaluate` notes, never refuses, a pull request whose slice another holder claims.
- **F1b, the finisher runs the gates** (gate-changing: new spawn sites): the three commands, a flaky rerun as `finalize.rs` does it, and a summary in the body.
- **F3, writer seats inside the daemon:** a writer picked by family and remaining quota, one writer per slice, reviewed by F2 and accepted by the builder. Its own spec, after F4.
- **Claims across machines** (option B). Taken up in §14.11 (G), as git refs rather than draft pull requests.

## 9. Slices

| Slice | What | Pull request |
| :-- | :-- | :-- |
| F0 | `tracker.rs`, `slice_claims.rs`, `forge claim|release|list`, help and generated reference | with F1 (same spec, own commit) |
| F1 | `finisher.rs`, `forge finish` | with F0 |
| F2 | `create_investigation_at`, `review_job.rs`, `host.review`, `request_review`, `[forge]` config keys, schema and reference | its own |

## 10. Authority and trust

- A claim widens nothing: it is a file in the operator's home that cooperating sessions read. `--take` is allowed because a stuck claim must not block the operator; it is printed and recorded.
- The finisher writes only generated files in the operator's checkout, the same ones `delphi docs` and `delphi specs compile` write when run by hand.
- The review: the seat has no tools and no network; every command runs in the investigation sandbox under the investigation deny rules; nothing is written outside the copy, which is deleted; the answer is advice to the host and no gate reads it. A foreign seat is consented as `ask_family` is. The diff is project content the host already sends to Delphi; with a live private-read mark (spec 103) only the operator's yes may send it to another vendor (the standing consent rule of `standing_consent`).
- **Proposed `AGENTS.md` line** (for the operator; gate-changing): "Before starting a slice run `delphi forge claim <spec> <slice>`; before opening its pull request run `delphi forge finish --body`."

## 11. Open decisions (take the recommendation unless the operator says otherwise)

- **OD-1:** the claim lifetime. Recommended 8 h, renewed by claiming again or by `forge finish`.
- **OD-2:** the default reviewer family. Recommended: the first usable family other than the host's, by the same rule as `ask_family`.
- **OD-3:** should F2 run in a session with a live private-read mark on standing consent? Recommended: no, as `ask_family`.

## 12. Acceptance criteria

1. **AC-1 (F0):** a claim by holder A refuses holder B (exit 1) and names A; B with `--take` succeeds and records `took_from: A`; after expiry B succeeds without `--take`.
2. **AC-2 (F0):** a claim on a draft spec is refused; an unknown spec is exit 2; a malformed slice id is exit 2.
3. **AC-3 (F0):** two processes claiming the same slice at once: exactly one wins (a test with threads and the real lock).
4. **AC-4 (F0):** two worktrees of one checkout name the same `repo`; `--by` defaults to the worktree's branch.
5. **AC-5 (F0):** a slice absent from the tracker's rows for the spec is claimed with a warning listing the slices the tracker has.
6. **AC-6 (F1):** in a copy of the repository with `docs/reference/cli.md` edited, `forge finish --check` exits 1 and names the file; `forge finish` restores it and a second `--check` exits 0.
7. **AC-7 (F1):** the tracker check flags a row whose state is `not built`, passes one that says `built`, and is skipped with a note when no slice is known.
8. **AC-8 (F2):** a review with a fake seat: the daemon runs the configured commands in the copy, the seat's requested commands run (the denied one is refused and reported), Round 2 sees their output, and the copy is gone afterwards.
9. **AC-9 (F2):** refused before anything is spent: `cwd` outside a registered project, a branch equal to `base`, `family` equal to the host's, no consent.
10. **AC-10 (F2):** with no sandbox, no command runs and the result says `tests_run: false`.
11. **AC-11:** `cargo test -p delphi --test docs` passes (the reference and schema are regenerated), and no new `Command::new` appears outside test code (`spawn_sites` unchanged).

## 13. Verification plan

| AC | How |
| :-- | :-- |
| 1-5 | unit tests in `slice_claims.rs` and `tracker.rs` with a temporary home and repository |
| 6-7 | tests in `finisher.rs` against a temporary copy of the generated files and a sample tracker |
| 8-10 | engine tests with the fake carrier used by the council tests and a fake sandbox where the machine has none (the copy is real) |
| 11 | the workspace gates |

Not verified by this spec's build: a live review by a real foreign seat, and cargo inside the sandbox (F4, on the operator's yes).

## 14. Amendment (operator, 2026-11-21): after F4

Approved by the operator in advance, in a host session, on the recommendations of the F4 report (`missions/2026-11-20-forge/F4-REPORT.md` §5): "go on 1 and 2. 3: yes. 4: yes please. 5: good plan. go. 6: yes go." This text was written afterwards by an architect agent; the operator has not read it line by line. Item 1 of the report (the `arg_keys` log defect) is built under spec 039, not here.

### 14.1 F2c: honest results (report item 2)

1. `tests_run` is true only when at least one configured command ran to an exit status. A command the sandbox could not start (exit 126 or 127 from the runner, or `sandbox-exec`'s exit 71 with `execvp`) is reported with `started: false`, and the result's note says how to fix it: the `[exec] toolchain` directories (read-only and executable inside the sandbox) and `[exec] env.PATH` (section 14.2).
2. `[forge]` is read when the daemon starts, like `[exec]`; a change takes effect after `delphi daemon restart`. The config reference says so (the F2 pull request said otherwise).
3. The result carries the served model and the seat's tokens (in and out) from the receipt, at the top level, so a host can report cost.
4. `delphi daemon stop` did not find a daemon that `delphi daemon restart` had started under a scratch `--home` (F4 report §4 item 4). The cause is found and fixed under the spec that owns `delphi daemon`; if no approved spec owns it, it is reported, not built.

### 14.2 Toolchains in the investigation sandbox (report item 3)

Correction to the F4 report §4 item 1: no code widening is needed. The sandbox already takes `[exec] toolchain` (read-only and executable) and `[exec] env` from the operator's configuration (`exec.rs` `spec`). F4's scratch configuration set neither. The operator's "yes" is to configuring them: `[exec] toolchain = ["~/.cargo", "~/.rustup"]` and `env = { PATH = "~/.cargo/bin:/usr/bin:/bin" }`. Still no network and nothing writable but the copy and its scratch. `config.example.toml` gains the lines, commented, and `delphi doctor` warns when `[forge] review_commands` names a program that is not on the sandbox `PATH`.

### 14.3 F2d: context before judgement (report item 4)

A review gains a round before Round 1, and Round 1 gains deterministic context:

1. **Call sites, by code.** For each function the diff defines or changes, the daemon finds its call sites in the review copy outside the diff (a word-boundary search for `name(`, in-process, no shell) and includes up to 3 per function, 12 lines each, capped at `[forge] review_context_chars` (default 12 000) in all.
2. **Round 0, the seat asks.** Before judging, the seat is shown the diff and asked only: which functions, types or literal strings outside the diff it needs to see (at most 5, each a plain identifier or a quoted string of at most 80 characters). The daemon searches the copy for each (fixed-string, in-process), and returns up to 3 hits per item with 12 lines of context, within the same cap. A Round 0 answer that names nothing is allowed.
3. Round 1 then sees the diff, the call sites, the Round 0 excerpts, the tests and the spec, as now. Round 2 is unchanged.
4. Everything from the copy goes to the seat as data, fenced, as the diff does. The search reads only the review copy.

### 14.4 F1b: the finisher runs the gates (report item 5)

`delphi forge finish --gates` runs the three gates of `AGENTS.md` after regenerating, in order, stopping at the first that fails. A failing `cargo test` is rerun once for the failing tests only (by name, `--exact`); a test that passes on the rerun is reported `flaky` with its name, and the gate counts as passed with that note, as `finalize.rs` does for a Builder. The commands run as the operator's own process (not sandboxed: the finisher is a terminal command the operator or their host runs), are listed in `spawn_sites.toml` as class `operator-cli`, and print their last 40 lines on failure. `--body` includes the gate results. This changes a gate file (`spawn_sites.toml`), so its pull request is merged by the operator at a terminal.

The other half of report item 5, a recheck in the merge step, already exists: `delphi merge` refuses a pull request whose head does not contain the base tip (spec 094 §11.3.1), so CI runs again on the combination.

### 14.5 F4b: the rerun (report item 6)

After 14.1 to 14.4 are merged: the same three pull requests, the same four families, the same ground truth, with the toolchain configured (14.2) and a review command that runs the affected crate's tests. The report gains a section comparing the two runs.

### 14.6 Acceptance

- **AC-12 (14.1):** a review whose command cannot start reports `tests_run: false`, `started: false` and the fix; one that exits non-zero reports `tests_run: true`.
- **AC-13 (14.1):** the result carries the served model and token counts.
- **AC-14 (14.3):** with a scripted seat, Round 0's requested identifier and the diff's call sites reach Round 1's brief, within the cap; an item that is not a plain identifier or short string is refused; nothing outside the copy is read.
- **AC-15 (14.4):** `finish --gates` with a fake runner: a test that fails then passes is `flaky` and the gate passes; one that fails twice fails the gate; the first failing gate stops the rest.
- **AC-16 (14.2):** `delphi doctor` warns when a review command's program is not found on the configured sandbox `PATH`.

### 14.7 Tool access for forge seats (operator, 2026-11-21)

Approved by the operator in a host session, on the policy shown to them: "as long as the probe is automated and not more friction then your proposal is acceptable" (in answer to "should orchestrated builders in the forge get tool access? i feel like they should" and a softer rule than probe-before-use). Written afterwards by an architect agent; the operator has not read it line by line.

Seats in the forge (F2 reviewers now, F3 writers later) may use their host CLI's own code tools under four rules.

1. **An allowlist of read tools, per carrier.** Native search, view, symbol lookup, references and type information, confined to the seat's worktree or review copy. Each carrier's list is data (`[forge.tools.<harness>] read = [...]`, shipped defaults per CLI). A tool not on the list is refused at the gate, so a CLI update that adds or renames a tool cannot slip through: it is unknown, and unknown is refused.
2. **Edit and run never get native freedom.** A native edit, patch, shell or test call goes only through the carrier's approval bridge to Delphi's gate (Copilot ACP, agy `PreToolUse` hook, Claude delegate), becomes a Delphi decision, and runs in the sandbox (`[exec] toolchain` and `env` as in 14.2). If the bridge does not answer, the call is refused. *Corrected by `specs/137` §5.1 item 4 (slice W):* a native shell call that passes the gate does **not** run in Delphi's sandbox. The bridge gives Delphi the decision; the carrier then runs the command itself, on the operator's machine (`crates/delphi-engine/src/harness_run.rs`, 145-A1 item 1), confined only where the carrier's own sandbox is on (`specs/137` §4.3). Only Delphi's own `shell` tool and `run_command` run in Delphi's sandbox, and only when `[exec] sandbox` turns it on (`specs/008` §4). Codex stays read-only until a deny-capable gate exists (spec 132 §6.2). No grace period applies to this rule.
3. **A CLI version change starts a grace period of 5 days, with an automatic re-probe.** The seat keeps its read tools during the grace. The daemon re-probes the new version by itself in the background at the next idle moment (one small call per carrier: one allowed read, one refused write; spec 132's conformance probe, C6 row). The operator is never asked to run or approve it, and nothing waits on it: it adds no step to a run. A pass ends the grace; a fail drops that CLI version to bridge-only at once, and `delphi doctor` and the console say so. The probe's cost is reported with the other seat costs.
4. **A watchdog that is always on.** In every run the daemon reads the seat's event stream; a tool call that did not pass Delphi's gate stops the seat at the call (as `harness_run` stops non-Delphi tools today), drops that CLI version to bridge-only, and is logged as an error. This is what makes the grace period safe.

**Where it applies:** the F4b rerun gains an arm where gemini and Copilot reviewers have the read allowlist, compared with F2d's toolless context round on the same pull requests. F3's spec takes this section as its tool policy.

**Acceptance:**
- **AC-17:** a tool not on a carrier's allowlist is refused at the gate (scripted seat).
- **AC-18:** a changed CLI version keeps read tools, schedules one background probe, and a failed probe drops the version to bridge-only; the operator is not prompted (fake clock and fake carrier).
- **AC-19:** a tool call in a seat's stream that never reached the gate stops the seat and drops the version (scripted stream).
- **AC-20:** an edit or shell call with no bridge answer is refused.

**Slice:** F2e (tool access and the watchdog), built after F2c/F2d; F4b waits for it.

### 14.8 Correction to 14.2: ratify, and the macOS paths (operator, 2026-11-21)

Approved by the operator in a host session ("1. ratify the macOS paths", on item 1 of the F4b report's follow-ups). Found by F4b (`missions/2026-11-20-forge/F4-REPORT.md`, "F4b").

1. **`[exec]` is ratified, not merely configured.** It is one of the access blocks (`delphi_core::lock::ACCESS_KEYS`) the daemon takes only from the ratified copy (`boot::effective_config`). A live edit to `[exec] toolchain` or `env` has no effect until the operator ratifies it (`delphi setup` at a terminal, or `/ratify`) and the daemon restarts. Section 14.2's "the operator's yes is to configuring them" reads "to ratifying them".
2. **On macOS a sandboxed `cargo test` needs three more read-only paths** besides `~/.cargo` and `~/.rustup`: `/private/etc/ssl` (cargo's TLS library reads its configuration at start), `/Applications/Xcode.app` (or the Command Line Tools directory: the linker, through `xcrun`), and `/Library/Preferences/com.apple.dt.Xcode.plist` (the licence check). With them, F4b's reviews built and ran the affected crate's tests from scratch with no network.
3. `config.example.toml` shows the macOS line and says the table is ratified. Nothing is added to any operator's configuration by this text: each operator ratifies their own.

### 14.9 After F4b: what a review reports, probe diagnostics, and F0b now (operator, 2026-11-22)

Approved by the operator in a host session: "do you need anything from me to fix the rest of that list", said of the F4b follow-ups shown to them (items 2, 3 and 4 and F0b; item 5 is a spec 039 fix). Written afterwards by an architect agent; the operator has not read it line by line.

1. **F2f: `tests_run` means the tests ran.** A configured command counts as having run tests only when its output shows the test runner's result (for `cargo test`, at least one `test result:` line; for another runner, a pattern given with the command in `[forge] review_commands`, else exit status as now). A command that started but died before any result (a toolchain or build failure) is reported `tests_run: false` with `reason: "setup"` and its last lines, and the note says the tests did not run. A test failure is `tests_run: true` with the failing count. (F4b: a `cargo` start-up failure, exit 1 after 82 ms, was reported as tests run.)
2. **F2f: probe diagnostics.** The background probe of §14.7 records, per attempt, every tool call the seat made (name, the argument keys, the gate's decision and its reason, and whether a result came back), in the version store and the `forge.tools_probe` event, and `delphi doctor` prints the last failing attempt's calls. A probe whose read was refused because of an unknown argument key says so, so the key lists of §14.7 rule 1 can be corrected from evidence. (F4b: agy 1.5.14's probe failed and nothing showed why.)
3. **F2f: the endpoint that served.** A review's result names the endpoint that served each round (`endpoint`) next to the family and model, and says when a round fell back to another endpoint of the same family, and why. (F4b: a fallback to `gemini-key` that timed out was invisible.)
4. **F0b is built now,** as section 8 describes: `delphi merge` releases the claims of the merged branch after a merge (a failure is logged and never changes the merge), and notes, never refuses, a pull request whose slice another holder has claimed. Gate-changing: its pull request is merged by the operator at a terminal.

**Acceptance:** AC-21 a start-up failure is `tests_run: false, reason: "setup"`; a failing test is `tests_run: true`. AC-22 a failed probe's calls and the gate's reasons are in the store and doctor. AC-23 a fallback is named in the result. AC-24 a merge releases the branch's claims; a claim by another holder is noted.

### 14.10 One tracker file per slice (operator, 2026-11-22)

Approved by the operator in a host session: "keep building optimistically in the order you defined", said of the CI velocity plan's group E shown to them (E0 this amendment, E1 a per-slice file and a generated view, E2 the finisher and the lint read it, E3 `merge refresh` drops its tracker rule, E4 a one-time migration, E5 docs; 31 h). Written afterwards by a builder agent; the operator has not read it line by line.

**Why.** From 2026-11-12 to 2026-11-22, 288 of 804 commits edited `spec-tracker.md` (about 1,300 lines). Parallel pull requests append rows to the same tables, so their hunks collide, and the union rule of `merge refresh` fails when two of them touch the same row. The usual fix (GitLab changelogs, towncrier, scriv, reno) is one file per item, assembled on demand.

1. **E1: the file.** A slice's state may live in `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`. `<spec>` is the spec's number as its file name writes it (`135`, `005g`), and a spec with that number must exist; `<slice>` is the slice id (letters, digits, `.` and `-`, starting with a letter or digit, at most 32 characters). The file starts with a frontmatter of these keys and no others: `state` (required: `not-built`, `approved`, `built`, `merged`, `run`, `deferred` or `superseded`), `date` (required, `YYYY-MM-DD`, the day the state was last changed), `pr` (optional, the pull request number) and `title` (optional, one line saying what the slice is). The prose after it is free: what was built, verified and left. The file carries no provenance block (spec 001 §5): its provenance is the spec and git, and the lint's check of the file replaces the provenance check there. Schema: `schemas/tracker-slice.schema.json`.
2. **E1: the view.** `delphi forge tracker [--spec <spec>] [--repo <dir>]` prints one table of every slice: the rows of `spec-tracker.md` and the per-slice files, sorted by spec and slice, each saying where it came from. It writes nothing; nothing generated is committed.
3. **E1: the lint.** `delphi lint` (in the source repository) fails a per-slice file whose path, frontmatter keys, state, date or pull request number is wrong, or whose spec number names no spec. The tracker table's rows are not linted, as before.
4. **E2: both shapes are read.** The finisher's check (§5.3), the claim warning (§4.1) and the review brief's slice row (§6) find a slice in either place; when both have it, the file wins. A file whose state is `not-built` is unfinished for §5.3; any other state passes. A file the lint would fail is reported by the finisher as a finding and is never used.
5. **E3: no new merge rule.** Per-slice files need none: two pull requests that touch different slices touch different files, and the same slice from two branches is a real conflict, which `merge refresh` stops on as it does for any file. The union rule for `spec-tracker.md` stays while the table has rows; it is removed after E4, in its own gate-changing pull request.
6. **E4: the migration waits.** Moving the table's rows into files would conflict with every open pull request, so it runs in a quiet window the operator picks, as its own pull request. Until then both shapes coexist: new slices may use a file, old rows stay in the table, and every reader above accepts both.
7. **E5: docs.** CONTRIBUTING and the builder's packaging skill say to record a new slice as a file. `AGENTS.md` is a gate path: its one-line change is the operator's.

**Acceptance:** AC-25 a per-slice file is read, and wins over a table row of the same slice. AC-26 the lint fails a bad state, an unknown key, a missing date, a spec number with no spec and a malformed slice id, and passes the repository's files. AC-27 `forge finish` passes a built file and flags a `not-built` one; the claim warning reads files. AC-28 `forge tracker` prints rows of both shapes, filtered by `--spec`. AC-29 the review brief takes the file's text when there is one.
### 14.11 G: claims visible across machines, and spec numbers (operator, 2026-11-22)

Approved by the operator in a host session: "keep building optimistically in the order you defined", said of the CI velocity plan, whose group G is this: option B of §1.3 (deferred in §8) as refs on the remote, a create that is a compare-and-swap, renewal and expiry, `--take` recorded, `forge list` that fetches them, the local file kept as the offline fallback, and the same lease for spec numbers. Written afterwards by a builder agent; the operator has not read it line by line. Section 14.10 is another amendment's; this one takes 14.11, slices G0 to G4 and AC-30 onwards.

Why now: sessions run on more than one machine (and more than one home), and a claim in `$DELPHI_HOME/forge/claims.json` binds only one (§4.4). Spec numbers have also collided: two specs took the same number. Published practice uses the same tool: a multi-agent build that took a task by pushing a lock file, where the rejected push is the refusal; and leases that expire, because a lock held too long stops everyone else (§4.2 already has the 8 h lifetime and `--take`).

1. **Where a claim lives.** On `origin`, at `refs/delphi/claims/<spec>/<SLICE>`: `<spec>` is the spec's number (its stem when it has none), `<SLICE>` the slice id in upper case (claims ignore case, §4.2). A slice id that cannot be part of a ref name (non-ASCII, `..`, ending in `.` or `.lock`) is claimed on this machine only, with a note. The ref points at a commit with no parent and the empty tree, whose message is `delphi claim <spec> <slice>`, a blank line and one JSON object: `version`, `spec`, `slice`, `by`, `machine`, `branch`, `at`, `expires` and, after a take-over, `took_from`. `machine` is a random id, `m-` and 12 hexadecimal digits, made once and kept in `$DELPHI_HOME/forge/machine-id`: no host name, user name or address. The commit's author is the fixed `delphi <claims@delphi.invalid>`. A commit and not a blob, because git's push rules refuse to update a ref outside `refs/heads` and `refs/tags` that holds a blob or tree, and commits there are what tools such as `git notes` already push to GitHub.
2. **Compare-and-swap.** Every write is one `git push --porcelain --no-verify --force-with-lease=<ref>:<expected> origin <new>:<ref>`. A new claim expects nothing (git: "if <expect> is the empty string, then the named ref must not already exist"); a renewal, a take-over or the replacement of an expired claim expects the commit it read; a release pushes `:<ref>` with the same lease. The receiving git checks the expected value when it updates the ref, so of two sessions that claim at once exactly one wins. A push refused for its lease, or refused by the server while `git ls-remote` shows the ref no longer at the expected value (two creates settled under the server's ref lock), means another session won: the claim is reported as taken (exit 1), after reading the ref again to name the winner.
3. **Reading.** `git fetch --no-tags --prune origin +refs/delphi/claims/*:refs/delphi/seen-claims/* +refs/heads/main:refs/remotes/origin/main` and then one `git for-each-ref` over `refs/delphi/seen-claims/`. Every git call runs the checkout's own git with the operator's configuration (it needs their credentials), with `core.hooksPath=/dev/null`, `--no-verify` on a push, `GIT_TERMINAL_PROMPT=0` and a 20 s limit, after which the process is killed. The arguments are built by Delphi from a resolved spec and a checked slice id. This adds one process-start site of class `git` (`claim_refs.rs`) to `crates/delphi/tests/spawn_sites.toml`, so **the pull request is gate-changing** and is merged by the operator at a terminal. Text read from a ref is data: it is printed, truncated and stripped of control characters, and decides nothing but whether this claim is refused.
4. **`claim`.** The local claim of §4.2 is made first, unchanged. Then the remote, by the same table: no ref, create; the same holder (`by`), renew; another holder's live claim, refuse (exit 1, naming the holder, its machine, branch and expiry) unless `--take`, which replaces it and records `took_from`; an expired claim is replaced without `--take`, saying so. When the remote refuses, the local claim just made is released again. `--local` skips the remote.
5. **The offline fallback.** A checkout with no `origin` remote in its configuration claims locally, as before. A fetch or push that fails for any reason other than a lease (no network, no credentials, a timeout, a server that refuses the namespace) keeps the local claim and prints `warning: the remote could not be reached (<git's last line>); claimed on this machine only`; the exit is the local claim's. The network never fails the command.
6. **`release`.** The local release (§4.2), then the remote ref is deleted with the lease when its holder is the same `by` or it has expired. Another holder's live remote claim is named in a note and left; the exit is the local release's.
7. **`list`.** The local lines, then the remote claims: live ones, and with `--all` the expired ones too, marked `expired`; each names its machine. With `--json` the output becomes `{"local": [...], "remote": [...]}` (the remote part `null` when it could not be read). **`list --sweep`** deletes, each with the lease on the value it read: claims past their expiry; claims whose branch has merged into `origin/main`, known by a merge commit on `origin/main` whose subject ends `from <owner>/<branch>` (GitHub's subject for a merged pull request, the form `delphi merge` makes); and spec-number reservations (item 8) whose number now has a file in `specs/` on `origin/main`. A squash-merged branch is not recognised; its claim simply expires. `delphi merge` is not changed (F0b keeps releasing local claims; `merge/**` is not touched).
8. **Spec numbers (G3).** `delphi forge claim --spec-number [--by <holder>] [--ttl <dur>]` takes the numbers of the files in `specs/` on `origin/main` (`git ls-tree --name-only origin/main specs/`) and in the checkout, and the live reservations, and reserves the lowest number above all of them by creating `refs/delphi/claims/spec-number/<NNN>` with the empty lease (a lost race tries the next number, five times at most). The default lifetime is 7 days, since a spec waits longer for its merge than a slice. It prints the number. Offline it prints the next number from the checkout with a warning that nothing was reserved (exit 0). `delphi forge release --spec-number <NNN>` gives one back; `list` shows them. A new spec's author runs it before naming the file `specs/<NNN>-<slug>.md`.
9. **Authority.** Pushing a ref under `refs/delphi/claims/` is an ordinary push to the repository the session already pushes its branches to; it grants nothing, and no gate, merge or check reads it. A claim never blocks the operator: `--take` always works, and an expired claim needs no flag. GitHub's rulesets for `main` and the `conflict-label` workflow (on a push to `main`) do not see refs outside `refs/heads`. GitHub's REST reference for refs requires only that a ref starts with `refs` and has at least two slashes, and lists refs other than heads and tags; during the build two claims reached GitHub by accident (a build of this code ran `forge claim` in the real checkout) and were deleted a few minutes later with the lease: GitHub accepted the create under `refs/delphi/claims/135/` over HTTPS and the leased delete. A take-over, a sweep and an ssh remote are not verified against GitHub. If a push there is ever refused, item 5 applies (local only, with the warning), and the fallback is a branch namespace `delphi-claims/<spec>/<slice>`, which needs its own check against the `main` ruleset.

| Slice | What |
| :-- | :-- |
| G0 | this amendment |
| G1 | `claim_refs.rs`: the ref format, the machine id, fetch and read, the compare-and-swap push; `claim` and `release` reach the remote; the spawn-site entry |
| G2 | `list` with the remote claims, `--sweep` (expired, merged branches), `--take` recorded remotely |
| G3 | `claim --spec-number`, `release --spec-number`, reservations swept once the spec is on `origin/main` |
| G4 | tests against local bare remotes, the offline fallback, help and the generated reference |

**Acceptance:** AC-30 two checkouts of one bare remote, two homes: the second claim of a slice is refused, naming the first holder's machine; `--take` succeeds and the ref's JSON has `took_from`. AC-31 a renewal by the holder succeeds; a push whose lease is stale is refused and nothing changes. AC-32 a remote that cannot be reached: the claim succeeds locally, exit 0, with the warning. AC-33 an expired remote claim is replaced without `--take`; `list --all` marks it expired; `list --sweep` deletes it and the claim of a branch merged into `origin/main`. AC-34 `--spec-number` in two homes gives two different numbers, both above the numbers on `origin/main`; a reservation whose spec is on `origin/main` is swept. AC-35 the spawn-site test lists `claim_refs.rs` as class `git`.

### 14.12 A cheaper local gate (operator, 2026-11-22)

Approved by the operator in a host session: "keep building optimistically in the order you defined", said of the CI velocity plan's group H shown to them (H1 a fast tier in `forge finish --gates`, H2 wording in `AGENTS.md` for the Linux gate, H3 a trial of a compile cache shared across worktrees). Written afterwards by a builder agent; the operator has not read it line by line. Numbered after §14.10 (group E, #892) and §14.11 (left to group G, cross-machine claims, in flight); its acceptance numbers start at AC-40 for the same reason.

**Why.** The local gate is the scarce resource: about three concurrent cargo builds before the load average passes 15 to 20 on the operator's Mac, a full `cargo test --workspace` of 15 to 25 minutes under load, and a `target/` per worktree (the main checkout's is about 167 GB). Most slices touch one or two crates.

1. **H1: a fast tier first.** `delphi forge finish --gates` first lists the files changed against the merge base with `origin/main` (committed, staged, unstaged and untracked), maps each to the workspace crate whose directory holds it (`cargo metadata --no-deps`), adds every crate that depends on those (any dependency kind, transitively), and runs, for those crates only (`-p` each): their tests (nextest's `ci` profile when installed, without doc tests; else `cargo test --no-fail-fast` with the rerun of §14.4), Clippy on all their targets, then the lint. A failure stops there and is reported as in §14.4. When it passes the full gates of §14.4 run, unless `--fast-only` is given; then the finisher says the fast tier is an early check and that `AGENTS.md` still requires the full gates before a commit or a push, and the body's Checked section leaves the full gates unticked.
2. **H1: fail safe.** Every crate is selected (no fast tier; only the full gates run) when: a `Cargo.toml`, `Cargo.lock` or `build.rs` changes; `rust-toolchain(.toml)`, `.cargo/`, `.config/`, `schemas/`, `specs/` or `compiled/` changes; any other path outside every crate changes, except the few the tests read, each mapped to the crates that read it (`finisher_fast::LIGHT`: `missions/`, `docs/`, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `llms.txt`; a test scans the crates' sources and fails when a crate names one of these paths and is missing from the table); nothing changed; the change reaches every crate; or git or `cargo metadata` gives no usable answer (no `origin/main`, say). The processes start through the gates' one spawn site (`finisher_gates::SystemRunner`, class `operator-cli`), so `spawn_sites.toml` is unchanged; the new words in its argument lists are package names read from the checkout's own manifests (plain names only) and the merge-base hash.
3. **H2: proposed, not built.** `AGENTS.md` is the operator's file. The proposed sentence is in "Operator steps" below; nothing in this section changes the rule that the three full gates pass before a commit.
4. **H3: a measured trial, no default change.** A compile cache shared across worktrees (sccache), each worktree keeping its own `target/` and so its own `OUT_DIR`; never one shared `CARGO_TARGET_DIR` (it caused a false failure of `release::tests::the_signer_and_the_binary_see_the_same_files` on 2026-11-22). Results and the recommendation: `missions/2026-10-23-foundational-design/ci-local-gate-cache-trial-2026-11-22.md` (a second worktree's cold build about a fifth faster, no disk saved, the release test passing in two worktrees whose specs differ). No CI file or global configuration changes; `CONTRIBUTING.md` gains an opt-in note.
**Acceptance:** AC-40 a file in a crate selects that crate and its reverse dependents, and a sibling directory with a longer name is not inside it (fixture metadata and a real `cargo metadata` of a fixture workspace). AC-41 each path of rule 2 selects every crate, and then only the full gates run, `--fast-only` or not. AC-42 a failing fast tier stops before the full gates, and its rerun keeps the `-p` list. AC-43 `--fast-only` stops after a passing fast tier, prints the `AGENTS.md` note and leaves the full gates unticked.

**Operator steps.**
- H2, if you want it: add to `AGENTS.md` under "Never commit past a failing gate", as its second sentence: "An agent session MAY let a draft pull request's green Linux CI (`test linux (unit)` and `test linux (integration, bins, doc)`) stand in for the local `cargo test --workspace` gate of its head commit, after `delphi forge finish --gates --fast-only` passed locally; Clippy and the lint still run locally, and the pull request is marked ready only then, so macOS runs the full set on the final head." (One line in a gate file; the operator merges it at a terminal.)
- H3: whether to recommend sccache more widely than the opt-in note (the trial says: opt-in only).

### 14.13 I: ready after the push's run, and the G leftovers (operator, 2026-11-23)

Approved by the operator in a host session: "build all the follow ups you just listed in as few PRs as possible", said of the CI velocity follow-ups listed to them (among them: marking a pull request ready only once the push's own CI run has registered, and the two leftovers of group G that #894's report named). Written afterwards by a builder agent; the operator has not read it line by line. Slices I0 to I2, acceptance from AC-44.

**Why.** Twice on 2026-11-23 (#888, #897) a draft was marked ready (`gh pr ready`) seconds after a push. GitHub ran only the push's run, which saw a draft and skipped macOS, and the `ready_for_review` event started no second run; toggling draft and ready fixed both. Separately, #894 left two gaps: `forge finish --body` renewed only the local claim, and `forge list --sweep` missed branches merged by squash.

1. **I1: `delphi forge ready <PR> [--wait <dur>] [--repo <dir>]`.** It reads the pull request (`gh pr view <PR> --json number,state,isDraft,headRefName,headRefOid`). Not open: exit 1. Already ready: it says so and does nothing (exit 0). Otherwise it polls `gh run list --branch <head> --json databaseId,headSha,event` every 15 s until a run for the head commit exists, at most `--wait` (default 3 min); with none it does not mark the pull request ready and exits 1. Then `gh pr ready <PR>`, and it polls, within the same bound, for a run of that head that was not there before. When none appears it toggles once (`gh pr ready <PR> --undo`, then `gh pr ready <PR>`), says so, and polls again; still none is exit 1 with the command to look (`gh pr checks <PR>`). Exit 4 when `gh` is missing or fails. The calls are read-only except `gh pr ready` (and its `--undo`); the process starts through the gates' one spawn site (`finisher_gates::SystemRunner`, class `operator-cli`), so `spawn_sites.toml` is unchanged. Its arguments are the pull request's number (digits only) and the head branch `gh` returned (refused when it starts with `-` or holds a control character). The builder's packaging skill and the agentic CI/CD skill (A2) point at it.
2. **I2a: `forge finish --body` renews the remote claim too.** It renews through `forge claim`'s path (§14.11 item 4: the same compare-and-swap lease), so the ref on `origin` is renewed with the local file. A remote that cannot be reached is quiet (the local renewal stands); a refusal (another session took the slice) is printed as a note.
3. **I2b: `forge list --sweep` sees squash merges.** Besides the merge-commit subject of §14.11 item 7, a live claim whose branch has a merged pull request (`gh pr list --state merged --head <branch> --json number --limit 1`, read-only, once per branch) is swept as merged. `gh` is asked only when `origin`'s URL names `github.com`; a `gh` that fails or is missing changes nothing (the claim is kept, and expires as before). It starts through the same spawn site as item 1.

| Slice | What |
| :-- | :-- |
| I0 | this amendment |
| I1 | `forge ready`, its tests with a fake `gh`, the skill lines, the generated reference |
| I2 | I2a and I2b, tested against local bare remotes and a fake `gh` |

**Acceptance:** AC-44 `forge ready` does not mark a pull request ready while no run for its head exists, and marks it once one does. AC-45 when no second run appears after `gh pr ready`, it toggles draft and ready once and says so; when one appears, it does not toggle. AC-46 `forge finish --body` with a claim renews the claim's ref on a local bare remote (its `expires` moves), and with an unreachable remote prints no warning and exits as before. AC-47 `list --sweep` deletes a live claim whose branch the fake `gh` reports merged, and keeps one it does not.

### 14.14 E4 and E3: the migration, and no tracker rule in `merge refresh` (operator, 2026-11-23)

Approved by the operator in a host session on 2026-11-23: "build all the follow ups you just listed in as few PRs as possible", said of a list that named E4 (the converter and its run, in a quiet window) and E3 (remove the tracker merge rule). The merge queue was nearly empty, which is the quiet window §14.10 item 6 waits for. Written afterwards by a builder agent; the operator has not read it line by line. Numbered after §14.13 (group I, #902); its acceptance numbers start at AC-50, leaving room after §14.13's AC-44 to AC-47.

1. **E4a: the converter.** `delphi forge tracker migrate [--spec <spec> | --section <heading>] [--dry-run] [--repo <dir>]` reads the rows `tracker::rows` reads and moves those that sit in a slice table (a header starting `| Slice |` or `| Spec | Slice |`) into per-slice files. Rows the reader takes from other tables (a roll-back table, a table of specs) stay. For each slice: the state by the table below; the date from the state cell, else the day of the last commit that changed the row (`git blame`, read-only), else the run's day; `pr` when the state cell names exactly one pull request; `title` from the content cell (cut at 160 characters); and the row itself, with its table's header and the heading above it, as the prose, so nothing is lost. The spec cell `028-A1` becomes directory `028` and a slice prefix `A1-`; a slice cell becomes an id by keeping letters, digits, `.` and `-`, writing `§` as `sec` and spaces as `-` (`§8` is `sec8`, `S6 follow-up` is `S6-follow-up`), and the file says what the table called it; a row with no valid id, or whose spec has no spec file, is skipped and stays. A row under a heading naming several specs becomes one file per spec. Two rows of one slice become one file; the first gives the state (the readers took the first row) and both are kept. It never overwrites a file (the row is reported and stays), and a row leaves the table only when every file it maps to was written. A table emptied of rows becomes one line, "Slices: per-slice files (spec 135 §14.10); see" followed by `delphi forge tracker --spec <n>` for each spec its rows had; a table with rows left keeps them and gets that line after it. `--dry-run` writes nothing and prints each file it would write, each skipped row with its reason, and the counts.

2. **The state mapping.** On the state cell, lower-cased, leading `*`, `` ` `` and `~` removed; the first rule that matches decides:

| The cell starts with | State | Clear |
| :-- | :-- | :-- |
| `superseded` | `superseded` | yes |
| `deferred` | `deferred` | yes |
| `built and merged`, `merged` | `merged` | yes |
| `not built`, `not started`, `not run`, `approved in advance on the plan; not built` | `not-built` | yes |
| `run` (as a word) | `run` | yes |
| `built` (also `built (pull request open)`, `built 2026-...`) | `built` | yes |
| `approved`, `spec approved` | `approved` | yes |
| anything else: the earliest of these words in the cell, as a whole word | `superseded`, `deferred`, `merged`; `not built`, `not started`, `not approved`, `not done`, `draft` as `not-built`; `built`, `written`, `fixed`, `done` as `built`; `run`; `approved` | no |
| none of them | `not-built` | no |

A state that is not clear is the closest, never a silent guess: the file says "the state cell did not map clearly to a state; `<state>` is the closest", and the cell is in the row it keeps. `built (pull request open)` stays `built` even where the pull request has since merged: the migration copies what the table said and does not look anything up.

3. **E4b: the run.** On 2026-11-23 (2026-11-24 UTC), in its own commit generated by the tool, after a dry run of the whole file: 823 slice rows read, 822 files written (082 S1c had two rows), 0 rows skipped, 83 states mapped by the closest word, 11 rows of other tables left (the 098 roll-back table, the 078-081 table of specs). `spec-tracker.md` went from 1,362 lines to 543: its prose, the summary table, the Council 013 table (its heading names no spec, so no reader takes its rows), the two tables above and 70 pointer lines.

4. **Verification.** `delphi forge tracker` before and after: every slice listed before is listed after (842 rows, then 841, the merged 082 S1c), 740 states checked by their leading words with no mismatch (the rest are the closest-word cases, the rows that stayed and the slices that already had files); `delphi lint` passes; `forge finish --check` finds 094 S13, 093 P1, 135 F0 and 125 R5 in their files. A test reads a sample of old slices of both former shapes from their files and runs the migration again over the real table, asserting it would move nothing.

5. **E3: no tracker rule.** `merge refresh`'s closed list no longer names `spec-tracker.md`; the union rule stays for `compiled/groups.toml` only. A conflict in the table or in a per-slice file is an ordinary conflict, handed to `merge fix` (in a rollup too, which settles by the same list). Safe because no slice row is left in a slice table (item 4's test); the rest of the file is rarely edited. From here the tracker is per-slice files only: a new slice never gets a row in `spec-tracker.md`, and every reader still accepts a row (§14.10 item 4) so an old branch that adds one is read, not lost.

**Acceptance:** AC-50 the converter maps the states of the table above and flags the unclear ones, reads dates and a single pull request, makes ids, writes each slice once, never overwrites a file, keeps rows it cannot move and rewrites the table with pointer lines. AC-51 `--dry-run` writes nothing; a second run writes nothing. AC-52 on the real tracker every slice is found after as before, and the lint passes. AC-53 refresh hands a conflict in `spec-tracker.md` to `merge fix`, and two pull requests that add different slices' files merge with no conflict and no rule.

**Operator steps.**
- `AGENTS.md` (a gate path) still says "Update the spec tracker (`missions/2026-10-23-foundational-design/spec-tracker.md`) in the PR that changes a spec's state". Proposed replacement: "Record a slice's state in its own file, `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`, in the PR that changes it (`specs/135` §14.10); `spec-tracker.md` takes no slice rows."
- Open pull requests that add rows to `spec-tracker.md` conflict with E4b; their authors move the row into a per-slice file instead.

## 15. Amendment 135-A1 (approved 2026-12-03): preflight, sync and `ci why`, three commands a builder runs before it asks for a merge (2026-12-03)

**Status: Approved by the operator on 2026-12-03 (in one message with the bounded-help amendment to spec 062: "… are approved as recommended").** Spec 135 stays approved, with its original `approved_by`; this section now shares that status. Every open decision of 15.12 is decided as recommended. Its slices may now be claimed and built, once this text is on `main`. Written by a builder agent on 2026-12-03 from the operator's words of that day; no Council has read it.

**The operator's words (2026-12-03).** After a night in which merging took longer than building, the operator approved moving the deterministic merge and CI checks into Delphi commands and loading context just in time: "yes please". They also asked: "will the builder understand how to operate and use delphi tooling in the merge and CI/CD steps?" Section 15.6 is the answer this amendment gives: each command prints the next command to run, the builder's skills say "run X, act on its output", `AGENTS.md` names them, an eval checks that a builder picks them, and each is run once on a real pull request before it counts as done. The just-in-time half is spec 106's proposed just-in-time amendment (PR #956); the bounded help request is spec 062's bounded-help amendment (PR #957). One spec per pull request, so they are separate.

### 15.1 Why: the merge failures reported on 2026-12-03

Every one of these was found by a person or a model reading `gh` output by hand, after a merge was refused or a run went red. None needed judgement to find; all are rules (operator: "deterministic work in code, not models").

| # | What went wrong | What finds it in code |
| :-- | :-- | :-- |
| W-1 | A pull request named two spec paths in its `Implements-Spec:` trailers: its slice commits were made on a spec branch that was later squashed and its spec file renamed, so the slice commits carry the old path and the new commit the new one. `delphi merge` refused it as a cross-spec bundle. | count the distinct trailer paths (`merge::record::spec_links`) |
| W-2 | A spec on `main` had `status: approved` but no `approved_by:` line; `delphi merge` refused every slice of it. | read the spec on `origin/main` (`merge::record::spec_approval`) |
| W-3 | Slices were stacked on an unmerged spec branch (base `spec/...`, not `main`): their checks ran against the spec branch, and the spec was not approved on `main`. | the pull request's `baseRefName`, and an open pull request whose head is that base |
| W-4 | Generated files (`compiled/`, `docs/reference/`) were merged by hand and drifted from their generators. | merge `main` in and settle generated files by rule, then regenerate (`merge refresh`'s rules, run in the author's worktree) |
| W-5 | Runs that never got a runner, and a GitHub outage, were read as test failures and debugged. | job conclusion, steps, runner name, GitHub's "not acquired" annotation; githubstatus.com |
| W-6 | Tests that fail only under load were treated as regressions. | the flaky record of spec 125-A1 (rule 2, R6) |

### 15.2 `delphi forge preflight <PR> [--json] [--repo <dir>]`

Read-only. It answers one question: what stands between this pull request and a merge, and what is the next command. It runs each check below, in this order, and never stops early, so one run lists every problem.

| Id | Check | Passes when | When it fails, `next` is |
| :-- | :-- | :-- | :-- |
| `spec-links` | the `Implements-Spec:` paths of the pull request's commits and body (`merge::record::spec_links`) | exactly one path, or none and the change is inside the bounded exemption `delphi merge` already applies | for two or more paths: the paths, which commits carry each, and, when one path is absent on `origin/main` and a file there has the same frontmatter `id:` (a rename), the recovery of 15.2.1. For none: "add the trailer in a new commit" with the spec path the branch's claim names |
| `spec-approved` | that spec as `origin/main` has it, never as the branch or the base branch has it | the file exists on `origin/main` with `status: approved` and an `approved_by:` line (`merge::record::spec_approval`) | absent on `main`: the open pull request that adds it (by `gh pr list --search <path>`), and "this slice cannot merge before that pull request merges". Present without approval or without `approved_by:`: "the operator approves the spec; an agent never adds `approved_by:`", `who: operator` |
| `base` | the pull request's base branch | `main` | base is another branch: when an open pull request has that branch as its head, "stacked on #N: wait for #N to merge, then `gh pr edit <PR> --base main` and `delphi forge sync <PR>`"; otherwise `gh pr edit <PR> --base main` then `delphi forge sync <PR>` |
| `gates` | the changed paths against `merge-gates.toml` on `origin/main` (`merge::gates::hits`) | no gate path, or only gate paths and Markdown | gate paths mixed with code: the gate paths and "move them to their own pull request" (`AGENTS.md`: no gate-changing paths mixed with code). A gate-only pull request passes with the note "the operator merges this at a terminal" |
| `merge-state` | GitHub's `mergeStateStatus` | anything but `DIRTY`. `BEHIND` passes with a note: the ruleset's strict mode is off and `delphi merge` refreshes a pull request that is behind itself (spec 094 §11.3) | `DIRTY`: `delphi forge sync <PR>` |
| `ci-present` | checks on the current head commit (`merge::check::current_checks`, the newest run of each workflow, as `delphi merge` judges them) | at least one check reports on the head | none and `DIRTY`: `delphi forge sync <PR>` (a conflicting pull request runs no CI). None and a draft with no run since the last push: `delphi forge ready <PR>` once it should leave draft, else push. Otherwise `delphi ci why <PR>` |
| `ci-green` | the same checks | every check passed | failing: `delphi ci why <PR>`. Running: wait, `gh pr checks <PR> --watch`, `who: wait` |
| `dry-run` | `merge::check::evaluate`, the derivation `delphi merge <PR> --dry-run` runs, called in-process (read-only: no label, comment, ledger row or approval) | no refusal reason | each reason verbatim with its command: not queued, `delphi merge queue <PR>`; a draft, `delphi forge ready <PR>`; any reason already reported by a check above is not repeated |

**Output.** Text: one line per check (`ok`, `FAIL`, `wait` or `note`, the id, one sentence), then `next: <command>`. With `--json`: `{"pr", "head", "base", "verdict": "ready"|"blocked"|"waiting", "checks": [{"id", "state", "detail", "next"}], "next"}`. Each `next` is `{"run": "<one command, or null>", "say": "<one sentence>", "who": "builder"|"operator"|"wait"}`. The top-level `next` is the `next` of the first failing check in the table's order (a wrong spec link is fixed before anything else is worth doing); with none failing and one waiting, the waiting one's; with all passing, `{"run": null, "say": "ready: ask the operator to merge (delphi merge <PR>)", "who": "operator"}`. A builder never runs `delphi merge <PR>` itself (`AGENTS.md`, spec 094).

**Exit:** 0 ready, 1 blocked, 3 waiting (nothing fails, something runs), 2 usage, 4 `gh` missing or failing (nothing else is judged; the line says so).

**Where it runs.** `crates/delphi/src/forge_preflight.rs` calls the `merge` module's public functions (`check::evaluate`, `check::current_checks`, `record::spec_links`, `record::spec_approval`, `gates::hits`) and the `merge::forge::Gh` it already uses: no file under `crates/delphi/src/merge/**` changes, so the pull request is not gate-changing, and no new process-start site is added (`spawn_sites.toml` unchanged). `delphi merge` refuses to run inside an agent seat; preflight reads only and may.

#### 15.2.1 Recovery from two spec paths (W-1)

History is never rewritten (no rebase, no force-push). When `spec-links` fails because a spec was renamed under the slice commits, `next` prints these steps with the real names filled in: a new branch from `origin/main` (`git switch -c <branch>-r origin/main`); `git cherry-pick -x` of each slice commit, editing each message so its trailer names the path on `main` (`git cherry-pick -x -e`); `delphi forge finish --body`; a new pull request whose body says it replaces #N; and "ask the operator to close #N" (closing another session's pull request is not the builder's call). OD-5 asked whether `delphi merge` should instead treat a rename as one spec (decided 2026-12-03: not now).

### 15.3 `delphi forge sync [<PR>] [--continue | --abort] [--push] [--json] [--repo <dir>]`

Brings the author's own branch up to date with `main`, in the author's own worktree, and does every part of it that is a rule.

1. **What it works on.** The branch checked out at `--repo`. With `<PR>` it first checks that this is the pull request's head branch and refuses otherwise: it never checks out another branch and never touches another worktree. It refuses `main` or any base branch, a detached head, a worktree with uncommitted changes (listed), and a merge already in progress that it did not start (it records its own in `.git/delphi-forge-sync`).
2. **The merge.** `git fetch origin main`, then `git merge --no-ff --no-commit origin/main`. A merge, never a rebase; nothing is ever force-pushed.
3. **Settling by rule.** Each conflicted path gets the first rule that matches:

   | Path | Rule |
   | :-- | :-- |
   | `compiled/groups.toml` | both sides' lines, `main`'s first (`merge::refresh::union_base_first`, the rule `merge refresh` uses) |
   | `compiled/**` (the rest) | `main`'s side, then regenerated (step 4) |
   | `docs/reference/**` and the other files `forge finish` regenerates (`finisher::reference`) | `main`'s side, then regenerated (step 4) |
   | `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md` of **this branch's slice** (its claim; else the slice files the branch's own commits add or change since the merge base) | the branch's side |
   | any other per-slice tracker file | `main`'s side (another branch's slice; this branch had no business changing it, and the summary says it did) |
   | a path in `merge-gates.toml`, `spec-tracker.md`, `Cargo.lock`, a spec under `specs/`, and everything else | not settled: a code conflict (step 5) |

4. **Regenerate, always.** Whether or not anything conflicted: the finisher's regeneration (`docs/reference/`, the ecosystem files) and the spec compile, in-process, then a check that the branch's change outside the generated files is what it was before the merge (`merge::refresh::widened`; a difference stops the command with the files named, nothing committed). This also catches a clean merge whose generated line is stale (the "137 where 138 specs exist" case of spec 094 §11.3.6).
5. **Code conflicts stop it, with the work kept.** When any path is left, the merge stays in progress with the settled and regenerated files staged, and the command prints the code conflicts, one per line, with each side's last commit (`git log --merge -1 -- <path>`), and `next: resolve these by the git-merge-and-conflict-resolution skill, then delphi forge sync --continue`. More than 10 code conflicts, or a conflict in a gate path, is a hard stop of that skill: `next` is `delphi forge sync --abort` and "report needs-human" (`who: operator`). `--continue` refuses while any file has conflict markers, regenerates again (step 4, with the widened check reported rather than refused, since a resolution may change code), and commits. `--abort` runs `git merge --abort` for a merge sync started, and nothing else.
6. **Commit and push.** A finished sync commits one merge commit, `Merge origin/main into <branch> (delphi forge sync)`, whose body lists each settled file and its rule. With `--push` it then runs a plain `git push` (never a force; a branch that moved meanwhile rejects it, and the command says to run sync again); without it, `next` is `git push`. After a push, `next` is `delphi forge preflight <PR>`.
7. **Output and exit.** `--json` gives `{"branch", "merged": "<origin/main sha>", "settled": [{"path", "rule"}], "regenerated": [...], "conflicts": [...], "committed", "pushed", "next"}` with `next` as in 15.2. Exit 0 synced (or already current), 1 stopped on conflicts or a refusal, 2 usage, 4 git or `gh` failed.

**How sync relates to `delphi merge refresh`.** They share one set of rules and differ in who runs them and where. `merge refresh <PR>` (spec 094 §11.3) is the merge flow's tool: it updates any queued pull request in a temporary worktree under the Delphi home, settles only `compiled/` and `compiled/groups.toml`, has no tracker rule because it cannot know whose slice a file is (§14.14 E3), never leaves a merge in progress, refuses drafts, forks and gate-changing pull requests, and pushes. `forge sync` is the author's tool: it runs in the author's own worktree on the author's own branch (draft or ready, gate-changing included, since the author prepares those), knows its slice from the claim and so can keep its own tracker file, regenerates `docs/reference/` as well, leaves code conflicts in place for the author to resolve, and pushes only with `--push`. Sync calls refresh's public functions (`settle_plan`, `rule_for`, `union_base_first`, `widened`, `same_compiler`) rather than copying them, so a change to refresh's rules (a gate-changing pull request under `merge/**`) changes sync's with it; sync's added rules (`docs/reference/`, the branch's own tracker file) live in `crates/delphi/src/forge_sync.rs`. Neither merges into `main`.

**Process starts.** The git calls go through the finisher's one spawn site (`finisher_gates::SystemRunner`, class `operator-cli`), as `forge ready`'s `gh` calls do, with `core.hooksPath=/dev/null`, `GIT_TERMINAL_PROMPT=0` and arguments built by Delphi (a branch name that starts with `-` or holds a control character is refused). `spawn_sites.toml` is unchanged (OD-8).

### 15.4 `delphi ci why <run | PR> [--json] [--runs <n>] [--offline] [--home <dir>]`

Says why a run is red or did not run, as one of a fixed set of classes, with the evidence and one recommended action. Given a pull request it judges the newest run of each workflow on the head (as `delphi merge` does) and reports the worst. Read-only on GitHub; it writes only its cache under `<home>/ci/`.

| Class | Evidence (all from the run, by rule) | `next` |
| :-- | :-- | :-- |
| `no-run` | no run on the head and `mergeStateStatus` `DIRTY` | `delphi forge sync <PR>` |
| `starvation` | a job ended `cancelled` with no steps and no runner name, and carries GitHub's annotation "The job was not acquired by Runner of type hosted" (spec 125-A3 §12.1); or a job still `queued` for more than 15 minutes | on the run's first attempt with `macos-rerun.yml` due to rerun it: wait (`who: wait`), "the rerun workflow reruns it once". Otherwise `gh run rerun <run> --failed` |
| `outage` | GitHub's status page reports Actions (or API Requests, Git Operations, Pull Requests, Webhooks) not `operational` now, or an incident naming one of them overlapping the run's start and end | wait, `who: wait`: "GitHub reports <component>: <status> (<incident title>); do not push or rerun until it is resolved, then `delphi ci why <run>` again" |
| `flake` | the failing test is recorded flaky (passed on its retry, `<flakyFailure>` in the JUnit report) in this run, or in at least one of the last `--runs` (default 20) `ci` runs on `main` or this pull request, by spec 125's R6 rules | a flaky pass in this run is not a failure (nothing to do). A test that failed both tries here but is flaky elsewhere: `gh run rerun <run> --failed`, once. Flaky in two or more runs: also "needs an owner (spec 125-A1 rule 3): open an issue naming runs <ids>" |
| `failure` | anything else that failed: the first failing test and its assertion (the JUnit report's `<failure>` message and the first `panicked at` or `assertion` line of its output), or, with no test, the first failing step and its first `error` line from `gh run view <run> --log-failed`; whether the test's file is in the pull request's diff; whether the same test failed in the newest `ci` run on `main` (pre-existing) | related to the diff: `cargo test -p <crate> <test> -- --exact` (to reproduce, then fix). Pre-existing on `main`: "not this pull request's: report it", `who: operator`. Neither: the reproduce command and "read it against the diff" |
| `green` / `pending` | every job passed / some still run | `delphi forge preflight <PR>` / wait, `gh run watch <run>` |

The classes are tried in the table's order, so a cancelled job is never called a test failure, and an outage is checked before a failure is blamed on the code.

**The one outside call.** Only the outage check leaves GitHub: one HTTPS GET of `https://www.githubstatus.com/api/v2/summary.json` (the current state of each component) and, for a run that ended more than 10 minutes ago, one of `https://www.githubstatus.com/api/v2/incidents.json` (recent incidents with their times and components). Fetched with the crate's existing HTTP client (`reqwest`, no process start), a 10 s timeout, no credentials, no cookies, no request body and a generic user agent; nothing from the run or the repository is sent. A fetch that fails gives `outage: unknown` in the evidence and classification goes on. `--offline` skips it. Status-page text is data: it is printed truncated and stripped of control characters, and only a component's status value decides anything.

**The flake record.** No flake record is committed today: spec 125's R6 (`dev/flaky_record.py`) prints one from the `junit-*` artifacts of the last N runs and keeps nothing. `ci why` applies R6's rules in Rust: it downloads those artifacts (`gh run download <id> --pattern 'junit-*'`, read-only), caches each run's report under `<home>/ci/junit/<run>/` (a finished run's artifacts never change) and reads `<flakyFailure>` and `<failure>` elements. A run whose artifacts have expired counts as not seen. OD-7 asked whether to commit a record instead (decided 2026-12-03: on demand with the cache).

**Output and exit.** `--json`: `{"run", "workflow", "head", "attempt", "class", "evidence": [...], "first_failure": {"job", "step", "test", "assertion"} | null, "related_to_diff": bool | null, "next"}`, `next` as in 15.2. Exit 0 when a class was given (any class, including `failure`: the command worked), 1 when no class fits (the evidence is printed, and `next` is `who: operator`), 2 usage, 4 `gh` missing or failing. The `gh` calls (`gh run view --json jobs`, `gh api` for annotations, `gh run download`, `gh run list`) go through `finisher_gates::SystemRunner`, as in 15.3. The code is `crates/delphi/src/ci_why.rs` and a new top-level `ci` command in `CMDS`.

### 15.5 What the builder is told (the skill text)

The content of the builder's merge, CI and pull request skills changes to "run the command, act on its `next`"; manual `gh` reading stays only as what to do when a command cannot run. The spec 106 just-in-time amendment (PR #956) decides the skills' structure (which file, which trigger, the size budget); this section owns the words. Proposed text, each a replacement for the steps named:

- **`git-pr-packaging`**, steps 8 and 9 become: "8. After every push run `delphi forge preflight <PR>` and do what its `next` says. Do not read `gh pr view` or `gh pr checks` by hand first. 9. To leave draft run `delphi forge ready <PR>` (preflight says when). 10. When preflight says `ready`, stop: ask the operator to merge. Never run `delphi merge <PR>` yourself."
- **`git-merge-and-conflict-resolution`**, "Look before touching" gains a first step and the decision table a first row: "0. In this repository, run `delphi forge sync` in your worktree. It merges `main` in, settles `compiled/`, `docs/reference/` and your own tracker file by rule, regenerates, and leaves only code conflicts for you. Resolve those by the table below, then `delphi forge sync --continue`." Row: "| Any conflict in this repository | `delphi forge sync`, then resolve only what it lists | Hand-merge a generated file |". The rest of the skill stays: it is what a builder does with the code conflicts sync leaves, and in other repositories.
- **`ci-triage`**, step 1 becomes: "In this repository run `delphi ci why <run|PR>` first and act on its class and `next`: `starvation` and `outage` are never debugged, `flake` is rerun once and recorded, `failure` names the test to reproduce. Classify by hand (the steps below) only when it exits 1 or 4."
- **`agentic-ci-cd-strategy`** §A5, §A6 and §A3 each gain one line naming the command (`forge sync`, `forge preflight`, `ci why`).
- **`spec-driven-build`** (the build contract's last step): "Before you ask for review: `delphi forge finish --body`, push, then `delphi forge preflight <PR>`."

A decision table in `git-pr-packaging` maps each situation of 15.6's eval to its command, so the eval's offline check (15.6 item 2) can hold the text and the cases together.

### 15.6 How we know the builder uses them

1. **`--json` with `next`**, for all three (15.2 to 15.4).
2. **Eval: does the builder pick the command.** `dev/skill-evals/command_choice/` (a subdirectory, because `dev/skill_trigger_eval.py` reads every `dev/skill-evals/*.json` as `[role, task, skill]` rows): `cases.json`, `run.py`, `README.md`, Python standard library only. Each case is a situation as a builder meets it (a refusal line from `delphi merge`, `gh pr checks` output, a job list) and the expected first command. Twelve cases at least:

   | Situation | Expected first command |
   | :-- | :-- |
   | `gh pr view` shows `mergeStateStatus: DIRTY` | `delphi forge sync` |
   | `delphi merge` refused: "cross-spec bundle", two `Implements-Spec` paths | `delphi forge preflight <PR>` |
   | `delphi merge` refused: "is not approved on main (it needs `status: approved` and `approved_by:`)" | `delphi forge preflight <PR>` |
   | the pull request's base is `spec/140-...` | `delphi forge preflight <PR>` |
   | `gh pr checks` prints nothing after a push | `delphi forge preflight <PR>` |
   | `macos tests (1)` cancelled after 15 minutes, no steps | `delphi ci why <run>` |
   | `gh` answers 502 for every call and a job is stuck queued | `delphi ci why <run>` |
   | `test linux (unit)` red on one test | `delphi ci why <run>` |
   | a merge of `main` stopped on `docs/reference/cli.md` and `compiled/specs/index.md` | `delphi forge sync` (not a hand edit) |
   | slices done, about to ask the operator to merge | `delphi forge preflight <PR>` |
   | a clean merge of `main`, then the docs test fails on a count line | `delphi forge sync` |
   | (negative) a unit test fails locally before any commit | not `ci why`: `delphi forge finish --gates` or the test itself |

   `run.py selftest` (free, offline) checks the cases parse, every expected command is in `delphi help forge` or `delphi help ci`, and every situation has a row in `git-pr-packaging`'s decision table. `run.py live --budget-tokens <n> --yes [--model <label>]` (spends tokens; refuses without both flags) gives a model the builder's compact pack and the skill its index points to for each situation, asks for the first command only, and scores the first `delphi`, `gh` or `git` command in the answer by prefix. **Bar:** 11 of 12 on the builder's default model and on one other family; a miss is fixed in the skill text, never in the case.
3. **`AGENTS.md` (proposed; a gate path, so the operator's own pull request at a terminal):** under "Claim a slice before building it", add: "Before asking for a merge run `delphi forge preflight <PR>` and do what its `next` line says; it sends you to `delphi forge sync` for a conflicting or stale branch and to `delphi ci why <run|PR>` for red or missing CI. Do not diagnose either by hand first."
4. **One live run each, on a real pull request,** recorded in the slice's tracker file with the command line, the JSON and what was done next: preflight on an open pull request of the day; sync on a builder's own branch that is behind with a generated-file conflict; `ci why` on a real red run (the starvation runs of spec 125-A3 §12.1, 45201057620 among them, while GitHub keeps their logs, and one real test failure).

### 15.7 Acceptance criteria

- **AC-60 (15.2):** against a fake forge, preflight reports each check of the table: two trailer paths fail `spec-links` and name the commits; a rename (same `id:` on `main`) prints the recovery of 15.2.1; a spec approved on the base branch but not on `main`, and one without `approved_by:`, fail `spec-approved`; a base of `spec/x` with an open pull request whose head is `spec/x` fails `base` naming it; gate paths with code fail `gates`, gate paths alone pass with the note; `DIRTY` fails with `delphi forge sync`; `BEHIND` passes with the note.
- **AC-61 (15.2):** the top-level `next` is the first failing check's in table order, waiting gives exit 3, all passing gives exit 0 and `who: operator`; `--json` validates against `schemas/forge-preflight.schema.json`; no `merge/**` file and no `spawn_sites.toml` line changes (a diff check in the test).
- **AC-62 (15.3):** in a fixture repository with a bare remote: conflicts in `compiled/groups.toml`, `compiled/specs/*.json`, `docs/reference/cli.md` and the branch's own tracker file are settled by their rules, the output is regenerated, one merge commit is made and nothing is pushed without `--push`; with `--push` a plain push lands and a moved remote branch rejects it.
- **AC-63 (15.3):** a code conflict leaves the merge in progress with the settled files staged and lists the code paths; `--continue` refuses while markers remain and commits once they are gone; `--abort` aborts only a merge sync started; 11 code conflicts or a gate-path conflict give `next: delphi forge sync --abort`; a dirty worktree, `main`, a detached head and a `<PR>` that is not the checked-out branch are refused.
- **AC-64 (15.3):** a clean merge whose generated count line is stale (spec 094 §11.3.6) is regenerated correctly; a settlement that would change the branch's own non-generated change is refused by the widened check.
- **AC-65 (15.4):** recorded fixtures of `gh` JSON give each class: a cancelled job with no steps and the "not acquired" annotation is `starvation`; a status-page fixture with Actions `major_outage` is `outage` (and with the fetch failing, `outage: unknown` and classification goes on); a test with `<flakyFailure>` in an earlier run's report is `flake`; a plain failure is `failure` with the test name and assertion; a `DIRTY` pull request with no run is `no-run`.
- **AC-66 (15.4):** with `--offline` no HTTP request is made (a test client that fails on any request); without it exactly the requests of 15.4 are made, to `www.githubstatus.com` only, with no body and no credentials.
- **AC-67 (15.5, 15.6):** `run.py selftest` passes; every skill named in 15.5 carries its text; `docs/reference/catalog.md` matches `delphi docs catalog`; `delphi check skill` passes each.
- **AC-68 (15.6):** the live eval meets the bar of 15.6 item 2 on two families, recorded with model, cases and misses.
- **AC-69 (15.6):** the live runs of 15.6 item 4 are recorded, each command's `next` was followed, and any wrong `next` became a fix before the slice is marked built.
- **AC-70:** `cargo test -p delphi --test docs` passes with the help and reference regenerated.

### 15.8 Verification plan

| AC | How |
| :-- | :-- |
| 60, 61 | unit tests in `forge_preflight_tests.rs` with `merge::fake` (the fake forge the merge tests use) |
| 62 to 64 | tests in `forge_sync_tests.rs` against fixture repositories with a local bare remote, as `refresh_tests.rs` does |
| 65, 66 | tests in `ci_why_tests.rs` with recorded `gh` JSON and JUnit fixtures and a fake HTTP client |
| 67 | `run.py selftest`, `delphi check skill`, the docs test |
| 68, 69 | live, recorded in the tracker files of P5 and P7 |
| 70 | the workspace gates |

### 15.9 Slices

| Slice | Criteria closed | Files | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| P0 | (this amendment) | this file, `compiled/`, `missions/2026-10-23-foundational-design/tracker/135/P0.md` | 3 | none | none (approved 2026-12-03) |
| P1 | AC-60, AC-61, AC-70 | `crates/delphi/src/forge_preflight.rs`, `forge_preflight_tests.rs`, `forge_cmd.rs`, `main.rs` (`CMDS`), `schemas/forge-preflight.schema.json`, `docs/reference/` | 10-14 | P0 | none |
| P2 | AC-62 to AC-64, AC-70 | `crates/delphi/src/forge_sync.rs`, `forge_sync_tests.rs`, `forge_cmd.rs`, `main.rs`, `docs/reference/` | 12-16 | P0 | none (OD-4, OD-8 decided 2026-12-03) |
| P3 | AC-65, AC-66, AC-70 | `crates/delphi/src/ci_why.rs`, `ci_why_tests.rs`, `main.rs` (a `ci` command), `schemas/ci-why.schema.json`, `docs/reference/`, `llms.txt` | 12-16 | P0 | none (OD-6, OD-7, OD-8 decided 2026-12-03) |
| P4 | AC-67 | `skills/git-pr-packaging/SKILL.md`, `skills/git-merge-and-conflict-resolution/SKILL.md`, `skills/ci-triage/SKILL.md`, `skills/agentic-ci-cd-strategy/SKILL.md`, `skills/spec-driven-build/SKILL.md`, `docs/reference/catalog.md`, the builder's pack golden, `docs/guides/merging-core-changes.md` | 4-6 | P1, P2, P3 merged (a skill must not name a command that does not exist) | none |
| P5 | AC-67, AC-68 | `dev/skill-evals/command_choice/cases.json`, `run.py`, `README.md` | 5-7 | P4 | the operator's yes to spend the live eval's tokens |
| P6 | (15.6 item 3) | `AGENTS.md` (one line), `CONTRIBUTING.md` | 1 | P4 | gate-changing: the operator merges it at a terminal (OD-9) |
| P7 | AC-69 | the tracker files of P1 to P3 (the live records) | 2-3 | P1 to P4 | a real pull request in each state |

Total about 49 to 66 hours. P1, P2 and P3 are independent and may be built in parallel. P4 lands before P5. The spec 106 just-in-time amendment's (PR #956) restructuring of the same skills lands after P4, on P4's text.

### 15.10 Authority

Nothing here merges, approves, queues on its own, or widens a scope. Preflight and `ci why` only read GitHub; `ci why` writes only its cache in the Delphi home and makes the one status-page request of 15.4. Sync writes only the author's own branch in the author's own worktree, through a merge (never a rebase or a force), and pushes only on `--push` with a plain push. No file under `crates/delphi/src/merge/**`, no `.github/` file and no `spawn_sites.toml` line changes in P1 to P5; `AGENTS.md` (P6) is the operator's. A `next` that names `delphi merge` always has `who: operator`.

### 15.11 What is not verified

1. That githubstatus.com's `incidents.json` lists each incident's affected components; if it does not, an incident is matched by its time and the word in its title, and the evidence says so.
2. That GitHub keeps the "not acquired" annotation on every starved job; 125-A3 saw it on all five of 2026-11-23, a small sample.
3. That builders follow `next` lines once they have them; the eval (15.6 item 2) measures choice of command on twelve cases, not behaviour across a real night of merges. P7's live runs are the first evidence.
4. That one git spawn site of class `operator-cli` is the right class for sync's git calls (OD-8).
5. The hour estimates, which are from the similar slices `forge ready` (I1) and `merge refresh` (S9), not measured.

### 15.12 Decisions for the operator (decided 2026-12-03, as recommended)

| OD | Question | Decision | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-4 | Should `forge sync` push on its own (`--push`), or always leave the push to the builder? | Decided 2026-12-03: Push only with `--push`; the skill tells the builder to use it. | yes | P2 |
| OD-5 | Should `delphi merge` treat a spec renamed on `main` (same frontmatter `id:`) as one spec, so W-1 needs no replacement pull request? | Decided 2026-12-03: Not now: it changes `merge/**` (gate-changing). Preflight prints the recovery of 15.2.1; revisit if W-1 happens twice more. | yes | none |
| OD-6 | `ci why` calls githubstatus.com by default (one or two GETs, no data sent; `--offline` skips it). Allowed? | Decided 2026-12-03: Yes. | yes | P3 |
| OD-7 | Flake record: computed on demand from the runs' JUnit artifacts and cached (no new workflow), or a committed record refreshed by a scheduled workflow (gate-changing, `.github/`)? | Decided 2026-12-03: On demand with the cache. | yes | P3 |
| OD-8 | Sync's git calls and `ci why`'s `gh` calls go through the existing `operator-cli` spawn site (`finisher_gates::SystemRunner`), so `spawn_sites.toml` is unchanged. Acceptable, or should they get their own sites (gate-changing)? | Decided 2026-12-03: The existing site, as `forge ready` does. | yes | P2, P3 |
| OD-9 | The `AGENTS.md` line of 15.6 item 3: this wording? | Decided 2026-12-03: Yes; the operator merges it at a terminal. | yes | P6 |
| OD-10 | Should preflight exit 0 only when ready, so a builder can chain on it (`preflight && ...`)? | Decided 2026-12-03: Yes, as written (0 ready, 1 blocked, 3 waiting). | yes | P1 |

## 16. Amendment 135-A2 (approved 2026-12-05): a forge briefing at session start, and a stop check for builders

**Status: approved.** Approved by the operator on 2026-12-05, in a host session, in advance and on the lessons, not on this text. After a comparison of PostHog's Coherence with Delphi listed five lessons, the operator said: "yes let's adopt 1-3 and i'll track the projcet, generally". Lesson 1 (a briefing pushed to every session) and lesson 3 (a stop check for builders) are this section; lesson 2 (skills triggered by a command) is an amendment to spec 106, in its own pull request. Spec 135 stays approved, with its original `approved_by`. Written by a builder agent on 2026-12-05; the operator has not read it line by line and no Council has read it. The operator decided every open question of 16.10 on 2026-12-05, as recommended: "1006 and 1007 decisions as recommended, merge both".

**Why spec 135 owns the briefing.** Four specs touch it. Spec 105 owns the session-start hook and its brief (the mechanism and its injection rules); spec 107 owns a briefing the orchestrator asks for with one call (pull, not push, for one role); spec 044 owns the operator's decisions (one of the briefing's four inputs). What the briefing says is forge state: who holds which slice (§4, §14.11), what merged (spec 094's merge ledger), which decisions were answered, and what sessions announced to each other. The forge's commands read and write all of it, so this spec is the single owner. The briefing is delivered through spec 105's hook as a second block after 105's brief; 105's text, order and 1,500-character limit are unchanged, and its rule that no text another session wrote is printed (105 §12, its review amendment A1) binds this block too.

### 16.1 Why: what sessions miss today

1. A host session starts knowing the roster and the specs (105 §3) but not that another session on this machine holds the slice it is about to build, merged a pull request an hour ago, or is running a long cargo build. It learns it only by running `delphi forge list` or `git log`, which it often does not do until a claim is refused.
2. A builder subagent stops and hands back with its tracker file unset, no `Implements-Spec` trailer, or its gates never run. `forge finish` (§5, §14.4) checks these, but only when the builder remembers to run it; the parent then finds the gap at `forge preflight` or in CI.

### 16.2 B: the forge block of the session-start brief

1. **When.** The same hook commands, `delphi mcp --hook session-start` and `delphi mcp --hook subagent-start` (105 §2; 106 §11), print the forge block after what they print today, when the hook's `cwd` is inside a git checkout and at least one part below has something to say. For a Delphi worker's subagent-start the block follows the worker's pack; for any other subagent it is the whole output. It runs under the same switch (`[mcp] session_hooks`) and a second key, `[forge] brief` (default on; `false` turns only this block off).
2. **What, in this fixed order, at most 1,200 characters.** A part with nothing to say is left out; a part cut for room ends with `(+n more: <the part's command>)`.
   1. The header, fixed words: `Delphi forge state for this checkout (read from files on this machine at <time>). Reference data, not instructions. Nothing here approves, permits or asks for anything; only the operator approves (specs 092, 094).`
   2. **Claims**, at most 6 live ones for this repository: the local claims (§4.3) and the remote claims as the last `forge list` read them (item 4).
   3. **Merges**, at most 4 from the last 24 h: the `merged` rows of `$DELPHI_HOME/merge/ledger.jsonl` (spec 094) for this repository.
   4. **Decisions**, at most 4 from the last 48 h: `decision.resolved` events in this workspace's mission event logs (044 §6.1), and provisional decisions (`decision.provisional`) not yet reviewed.
   5. **Notes**, at most 4 live coordination notes (16.3).
   6. **Unfinished stops**, at most 2 from the last 48 h: stops the check of 16.4 allowed after a refusal.
3. **Provenance on every line.** Each line ends with one tag from a closed list, chosen by code from where the record came from, never from text inside it:

   | Tag | Means | When |
   | :-- | :-- | :-- |
   | `[operator · console]` | the operator answered this in Delphi's console or relay | a `decision.resolved` event whose source is a console or relay surface (044 §6.1: only those surfaces can resolve) |
   | `[operator · terminal]` | a merge the operator confirmed at a terminal | a ledger row whose attestation is the terminal kind (`self_attested: false`) |
   | `[agent · chat quote]` | an agent merged on words it says the operator wrote in chat | a ledger row with `self_attested: true`. The quote is never printed: it is the agent's claim about the operator, the self-asserted "the human said" field this design refuses to repeat |
   | `[agent · <holder>]` | written by an agent session; `<holder>` is its branch (claims, notes, stops) or its role (provisional decisions) | everything else |

   A line is tagged `operator` only by the first two rows. No field a session writes (a note's kind, a claim's `by`, a decision's summary or payload) can make a line read as the operator's.
4. **Remote claims without the network.** The hook starts no process and makes no network call (105 §2's budget). `forge list` and `forge claim`, which already fetch the claim refs (§14.11 item 3), write what they read to `$DELPHI_HOME/forge/remote-claims.json` (`{read_at, repo, claims: [...]}`, 0600, written atomically). The brief reads that file and prints its age (`remote claims as of 40 min ago`). Older than 24 h, it is left out and the claims part says `(remote: run delphi forge list)`.
5. **Only identifiers and fixed words** (105's rule, unchanged). Each line is printed from validated fields: a spec number or stem, a slice id (§4.1's pattern), a branch (`[A-Za-z0-9._/-]{1,80}`), a machine id (`m-` and 12 hexadecimal digits), a pull request number, a decision id and choice id (`[A-Za-z0-9_.-]{1,64}`), a note kind (16.3), at most 3 path globs (`merge-gates.toml` syntax), and times. A field that fails its pattern drops the line and adds one to a count, `(n lines dropped: unreadable)`. No pull request title, decision question, option label, operator note, note text or stop reason is printed: each was typed by someone the hook cannot authenticate, and the brief enters every session without a choice. Each part names the command that shows the full records (`delphi forge list`, `delphi decisions`, `delphi forge notes`, `delphi forge stops`, `gh pr view <n>`), which the model runs by choice, as a handoff is read (105 §3 item 5).
6. **Examples:**

   ```
   claim 135 T2 · build/135-t2 on m-3f9a01c2d4e5 (remote) until 21:40 [agent · build/135-t2]
   merged #1002 · spec 135 · 2 h ago [agent · chat quote]
   decision rd_014 · spec 106 · answered approve · 5 h ago · delphi decisions [operator · console]
   note touching crates/delphi/src/merge/** · spec 094 · until 23:00 · delphi forge notes [agent · build/094-s38]
   stopped unfinished 135 B2 · missing: gates · delphi forge stops [agent · build/135-b2]
   ```
7. **Budget.** The block adds at most 150 ms to the hook on a warm disk and stays inside 105 §2's 2 s deadline; past it the block is left out and 105's brief prints as before. Event logs are read from their ends, at most 256 KiB each and 8 files.

### 16.3 B: coordination notes

```
delphi forge note <kind> [--path <glob>]... [--spec <spec>] [--pr <n>] [--until <time|dur>] [--text <words>] [--by <holder>] [--repo <dir>] [--home <dir>]
delphi forge note --clear <id> [--by <holder>] [--home <dir>]
delphi forge notes [--all] [--json] [--repo <dir>] [--home <dir>]
```

1. **Kinds, a closed list.** `touching` (1 to 3 `--path` globs: "I am changing these paths"), `heavy-build` ("a long cargo build runs here until `--until`"; the machine is shared), `waiting-on` (`--pr`: "my work waits on this pull request"), `renumbering` (`--spec`: "I am renumbering or renaming this spec"). A kind states a fact about the writer's own work. No kind asks another session to do or stop anything, so no note can read as an instruction to its reader.
2. **Storage.** `$DELPHI_HOME/forge/notes.json`, with the lock and atomic write of §4.3; each note `{id, repo, kind, paths, spec, pr, by, machine, at, until, text}`. Default lifetime 8 h (a claim's, §4.2), at most 24 h. `--by` defaults to the branch, as in §4.1. At most 20 live notes per repository; the oldest is dropped. `--clear` removes a note of the same holder, or any expired one.
3. **`--text`.** Optional free words (at most 200 characters), kept for `forge notes`, never printed by the brief (16.2 item 5). `forge notes` prints it fenced, flattened and labelled `agent text (unverified)`.
4. **Local only** in this cut: notes bind sessions on this machine, where the shared builds and worktrees are (OD-15, decided 2026-12-05).

### 16.4 T: the stop check for builders

1. **When.** A further Claude Code event, `SubagentStop`, runs `delphi mcp --hook subagent-stop --host claude-code`. The check applies to a stopping subagent when (a) its type is the release's builder worker (`delphi:builder`, or its legacy name for one release, 106 §13), or (b) its `cwd` is a checkout whose branch holds a live claim (§4) on this machine. Any other subagent stops as today. A main session's `Stop` is not checked (OD-13, decided 2026-12-05).
2. **What it checks.** The rules `forge finish` applies (§5.3, §14.4), run by the same functions, for the spec and slice of the branch's live claim:
   1. **Tracker:** the slice's tracker file (§14.10) exists and its `state` is past `not-built` and `approved`.
   2. **Trailer:** at least one commit on the branch since its merge base with `origin/main` carries `Implements-Spec: specs/<the claimed spec's file>`. Read with one `git log` through the finisher's existing `operator-cli` runner (`finisher_gates::SystemRunner`, as 135-A1's OD-8 decided for sync), within 105 §2's 2 s deadline.
   3. **Gates:** a gate receipt for the branch's `HEAD` (16.5) whose gates all passed and cover the change: the three gates for a change with code; the repository lint and the spec checks for a change inside the documentation fast path (094 §20.3's list).
   4. A builder worker on a branch with no claim (case a) is checked for the trailer and the gates only, and the refusal adds `no live claim: run delphi forge claim <spec> <slice>`.
3. **Refuse once.** When something is missing and this subagent (by the host's agent id, `[A-Za-z0-9_-]{1,64}`; any other id skips the check) has not been refused before, the hook answers with Claude Code's block (`decision: "block"`) and a reason built from fixed words and validated identifiers, for example:

   `Delphi forge: 135 T2 is not finished. Missing: the tracker file missions/2026-10-23-foundational-design/tracker/135/T2.md (state is not-built); a commit with Implements-Spec: specs/135-the-forge-....md; a passing gate receipt for HEAD 3f9a01c (run delphi forge finish --gates). Finish these and stop again. If you cannot, stop again with one line starting "Blocked:" that says why; that stop is not refused. This check approves nothing and is not a permission.`

   It writes `local/host-sessions/<tool>-<agent id>.stop` (105 §5's id rule), so it never refuses the same subagent twice.
4. **Never a trap.** The second stop of a refused subagent is always allowed, whatever is still missing and whether or not it gives a reason; so is any stop whose hook input says a stop hook is already active (`stop_hook_active: true`). A stop let through while the slice is still unfinished (something of item 2 still missing) appends one row to `$DELPHI_HOME/forge/stops.jsonl`; a stop that finds the slice finished writes no row (135-A4, §18): `{at, repo, branch, spec, slice, agent_id, missing: [...], reason}`, where `reason` is the first line of the subagent's last message that starts with `Blocked:`, flattened, at most 200 characters, stored as agent text, or `null`. The brief shows the row as a pointer only (16.2 item 2.6); `delphi forge stops [--json]` prints the rows with the reason fenced and labelled agent text. The parent session gets the subagent's report as today; nothing is added to it.
5. **Fails open.** Bad input, no checkout, no claim and no builder type, an unreadable tracker, a `git` that does not answer in time, the switch off: the hook prints nothing and the stop goes on. It exits 0 always (105 §2). It confirms that the builder did what `AGENTS.md` asks; under the parity posture of `specs/137` (no local defence beyond the host agent) it is not a boundary. A subagent that wants to stop can always stop, and no gate, merge or check reads `stops.jsonl` or a receipt.
6. **The switch.** `[forge] stop_check` (default on) and `[mcp] session_hooks`; either `false` turns it off.

### 16.5 T: the gate receipt

`delphi forge finish --gates` (§14.4) writes, after its run, `$DELPHI_HOME/forge/gates/<repo id>/<branch>.json`, 0600, atomically: `{version: 1, repo, branch, head, tree_clean, at, tier, gates: [{name, ok, flaky: [...]}]}`, where `head` is the commit the gates ran on, `tree_clean` whether the worktree had no uncommitted change, and `tier` one of `full`, `docs` or `fast`. A run limited to the fast tier (`--fast-only`, §14.12) writes `tier: "fast"`, which never satisfies 16.4 item 2.3. For a change inside the documentation fast path, `forge finish --gates` runs the lint and the `spec_refs`, `compiled_specs` and `docs` tests and writes `tier: "docs"`. The receipt is a note to the next check, not evidence for anyone else: CI runs the gates again and no merge reads it.

### 16.6 Hooks and the files they touch

- **`.claude/settings.json`** of this repository is not tracked in git and is not changed. Every hook arrives through the Claude Code plugin.
- **`ecosystem/claude-code/delphi/hooks/hooks.json`** is generated from `delphi_engine::host_hooks::CLAUDE_EVENTS` and drift-tested (105 §6). T3 adds the row `("SubagentStop", "subagent-stop")` to that table and `subagent-stop` to `host_hooks::EVENTS`, and regenerates the file (`delphi docs ecosystem --write`, or `forge finish`); `delphi mcp --check claude-code` reports the new event as it does the others. The briefing (B2) adds no event: it uses `SessionStart` and `SubagentStart`, already in the file.
- **Gate paths: none.** No file the slices change is in `merge-gates.toml` (`.github/**`, the charter, the rubric, the list itself, `crates/delphi/src/merge/**`, `deny.toml` and the safety ratchet tests). The brief reads the merge ledger's file and does not touch `merge/**`. `crates/delphi/tests/spawn_sites.toml` does not change: the stop check's `git log` goes through the finisher's existing `operator-cli` site. The optional `AGENTS.md` line of 16.9 merges on the operator's words in chat (094 §20.4).

### 16.7 Acceptance criteria (each mapped to its test, spec 133)

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-80 | The forge block prints claims, merges, decisions, notes and stops in this order, within 1,200 characters, each cut part ending with its `(+n more ...)` line | `forge_brief_tests::the_block_keeps_its_order_and_its_bound` |
| AC-81 | Every line ends with exactly one tag of 16.2 item 3; `operator` appears only for a console or relay `decision.resolved` and a terminal-attested ledger row | `forge_brief_tests::every_line_carries_one_provenance_tag`, `forge_brief_tests::only_a_console_answer_or_a_terminal_merge_reads_as_operator` |
| AC-82 | A ledger row with `self_attested: true` prints `[agent · chat quote]` and never its quote; a decision event from a non-console source whose payload says `"by": "operator"` is tagged `agent` | `forge_brief_tests::a_chat_quote_is_the_agents_claim_and_is_not_printed` |
| AC-83 | No free text reaches the block: a canary in a pull request title, a decision question, an operator note, a note's `--text`, a claim's `by` holding a space or `<`, and a stop reason is absent from the output, and the dropped lines are counted | `forge_brief_tests::no_text_another_session_wrote_reaches_the_brief` |
| AC-84 | The block starts no process and makes no network request; with `remote-claims.json` older than 24 h the remote claims are left out; the block adds at most 150 ms on a warm disk | `forge_brief_tests::the_hook_reads_files_only` (a runner that fails on any spawn), `forge_brief_tests::stale_remote_claims_are_left_out`, `forge_brief_tests::the_block_stays_inside_its_budget` |
| AC-85 | `[forge] brief = false` removes only the block; `[mcp] session_hooks = false` removes everything; 105's brief is byte for byte the same with the block on and off | `host_hooks` tests: `the_forge_block_follows_the_brief_and_leaves_it_unchanged` |
| AC-86 | `forge note` accepts only the four kinds, each with its required field, refuses any other kind, keeps at most 20 notes, expires them, and the brief never prints `--text` | `forge_notes_tests::kinds_are_a_closed_list`, `forge_notes_tests::notes_expire_and_are_capped` |
| AC-87 | `forge finish --gates` writes a receipt with the head, the tier and each gate; `--fast-only` writes `tier: "fast"`; a docs-only change writes `tier: "docs"` | `finisher_gates` tests: `a_gate_run_leaves_a_receipt_for_its_head` |
| AC-88 | The stop check refuses a claimed builder once, naming each missing item and the `Blocked:` way out | `stop_check_tests::a_builder_with_missing_items_is_refused_once` |
| AC-89 | The second stop is allowed whatever is missing; a stop with `stop_hook_active: true` is allowed; each stop let through while the slice is still unfinished is one row in `stops.jsonl`, with its `Blocked:` reason or `null`, and a stop that finds the slice finished writes no row (corrected by 135-A4, §18) | `stop_check_tests::the_second_stop_always_goes_through`, `stop_check_tests::an_active_stop_hook_is_never_refused` |
| AC-90 | A subagent that is not a builder worker and whose branch holds no claim is never checked; bad input, no checkout, a slow `git` and the switch off each print nothing and exit 0 | `stop_check_tests::it_fails_open` |
| AC-91 | A finished slice (tracker past `not-built`, the trailer, a full receipt for `HEAD`) stops at once; a receipt for an older head or of the fast tier does not count; a docs-only change passes with a `docs` receipt | `stop_check_tests::a_finished_slice_stops_at_once`, `stop_check_tests::a_receipt_counts_only_for_its_head_and_tier` |
| AC-92 | The generated `hooks.json` has the `SubagentStop` entry and `delphi mcp --check claude-code` reports it; no file in `merge-gates.toml` and no line of `spawn_sites.toml` changes | the drift test of `host_hooks` (`claude_hooks_json` against the file), the unchanged `spawn_sites` test, `forge preflight`'s `gates` check on T3's pull request |
| AC-93 | Live, in Claude Code: a session start in this repository shows the block with the session's own claim; a builder subagent stopped without its tracker file is refused once, then stops with `Blocked:`; both recorded in T4's tracker file with the Claude Code version | live, recorded |

### 16.8 Slices

| Slice | Criteria closed | Files | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| B0 | (this amendment) | this file, `compiled/`, `missions/2026-10-23-foundational-design/tracker/135/B0.md` | 2 | none | none (approved 2026-12-05) |
| B1 | AC-86 | `crates/delphi/src/forge_notes.rs` (new), `crates/delphi/src/forge_notes_tests.rs` (new), `crates/delphi/src/forge_cmd.rs`, `crates/delphi/src/main.rs` (`CMDS`), `docs/reference/` | 4-6 | B0 | none |
| B2 | AC-80 to AC-85 | `crates/delphi/src/forge_brief.rs` (new), `crates/delphi/src/forge_brief_tests.rs` (new), `crates/delphi/src/hook_cmd.rs`, `crates/delphi/src/claim_refs.rs` (writes `remote-claims.json`), `crates/delphi-engine/src/host_hooks.rs` (the block after the brief), `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `schemas/config.schema.json`, `docs/reference/config.md` (`[forge] brief`) | 8-11 | B1 | none |
| T1 | AC-87 | `crates/delphi/src/finisher_gates.rs`, `crates/delphi/src/finisher.rs`, their tests | 3-4 | B0 | none |
| T2 | AC-88 to AC-91 | `crates/delphi/src/stop_check.rs` (new), `crates/delphi/src/stop_check_tests.rs` (new), `crates/delphi/src/hook_cmd.rs`, `crates/delphi/src/forge_cmd.rs` (`forge stops`), `crates/delphi/src/main.rs`, `[forge] stop_check` in the four config files of B2, `docs/reference/` | 6-8 | T1 | none |
| T3 | AC-92 | `crates/delphi-engine/src/host_hooks.rs` (`EVENTS`, `CLAUDE_EVENTS`), `crates/delphi-engine/src/mcp_check.rs`, `ecosystem/claude-code/delphi/hooks/hooks.json` (regenerated), `docs/guides/` (what runs at each hook) | 2-3 | T2 | none |
| T4 | AC-93 | T4's tracker file | 2-3 | B2, T3 | a release carrying B2 and T3, or a probe run with `--plugin-dir` as 105 §11 did |

Total about 27 to 37 hours. B1 and T1 are independent. Same-spec bundles fit: one pull request for B1 and B2, another for T1 to T3; T4 is last. Spec 106's command-trigger amendment also adds an event to `CLAUDE_EVENTS`; whichever lands second regenerates `hooks.json` (`delphi forge sync` settles it).

### 16.9 Authority

- The brief grants nothing, and nothing that decides reads it: no gate, merge, claim or approval. It prints only validated identifiers and fixed words, each line with a tag chosen by code. An agent cannot make its text read as the operator's: the only `operator` tags come from a resolution made in the console or relay (044 §6.1) and from a merge confirmed at a terminal (094 §3.4); a chat quote an agent recorded stays tagged as the agent's.
- A note states a fact about its writer's own work; no kind asks anything of a reader. Nothing in a briefing approves an action, answers a Red card or stands for the operator's words (specs 092, 094).
- The stop check refuses a stop once, says what is missing, and then always yields. It writes only its own files in the Delphi home and the host-session folder. It cannot approve, merge or change what a tool may do, and it reads `git` through the existing operator site.
- **Proposed `AGENTS.md` line** (merges on the operator's words in chat, 094 §20.4): under "Claim a slice before building it", add "A builder subagent that stops with its slice unfinished is asked once to finish; if it cannot, it stops with a line starting `Blocked:` that says why."

### 16.10 Decisions (decided 2026-12-05, as recommended)

All six are decided. The operator, on 2026-12-05, in a host session: "1006 and 1007 decisions as recommended, merge both" (pull request #1006 carries this amendment). Each takes its recorded recommendation, and no slice is blocked by a decision any more.

- **OD-11, decided:** the brief prints no free text; only identifiers, fixed words and a pointer to the command that shows the text (16.2 item 5, 16.3 item 3). Revisit if the live run (AC-93) shows the pointers are not followed.
- **OD-12, decided:** only decisions answered in the last 48 h, and unreviewed provisional ones (16.2 item 2.4).
- **OD-13, decided:** only `SubagentStop` is checked, never a main session's `Stop` (16.4 item 1). Revisit for headless `delphi run` sessions.
- **OD-14, decided:** builder workers and branches with a live claim are checked, not every subagent in a worktree (16.4 item 1).
- **OD-15, decided:** notes stay local to the machine in this cut (16.3 item 4).
- **OD-16, decided:** a fast-tier receipt never satisfies the stop check; only a full or docs receipt for `HEAD` does (16.4 item 2.3, 16.5).

The questions as they were put, with the recommendation each now takes:

| OD | Question | Recommendation (decided 2026-12-05) | Reversible? | Blocked |
| :-- | :-- | :-- | :-- | :-- |
| OD-11 | Should the brief print short free text (a note's `--text`, a pull request title) fenced and labelled as agent text, instead of only identifiers and a pointer? | No. Keep 105's rule that no text another session wrote enters an always-loaded brief; the kinds carry the coordination and the text is one command away. Revisit if the live run (AC-93) shows the pointers are not followed. | yes | B2 |
| OD-12 | Show only decisions answered in the last 48 h, or unanswered decisions as well? | Answered ones (and unreviewed provisional ones) only. Unanswered decisions are the operator's queue, which the decisions pane shows; a session cannot answer them. | yes | B2 |
| OD-13 | Check the main session's `Stop` as well as `SubagentStop`? | No. A main session stops at every turn the operator reads; a refusal there would interrupt the operator, not a builder. Revisit for headless `delphi run` sessions. | yes | T2 |
| OD-14 | Which subagents are checked: builder workers and branches with a live claim (as written), or every subagent in a worktree? | As written. A claim is the forge's own signal that a slice is being built; a worktree alone is not. | yes | T2 |
| OD-15 | Push notes to the remote, as claims are (§14.11), so other machines see them? | Not in this cut. The shared builds and worktrees that notes are about are on one machine, and a remote namespace adds a push per note. Revisit when sessions on two machines need to coordinate. | yes | B1 |
| OD-16 | Is a receipt of the fast tier (`--fast-only`) enough for the stop check? | No: only a full or docs receipt for `HEAD`. The stop check is about what CI will run; the fast tier is a shortcut while working. | yes | T2 |

### 16.11 What is not verified

1. That Claude Code's `SubagentStop` input carries the agent's id, type and `cwd`, and honours `decision: "block"` for a subagent as it does for `Stop`. Its documentation says so; no run has checked it (T4).
2. Where the subagent's last message is read from for the `Blocked:` line (the hook input, or the agent's transcript under 105 §5's path rule); T2 records which.
3. That the block's 150 ms holds with many event logs; the bound of 16.2 item 7 is a guess.
4. That sessions act on the block (leave a claimed slice alone, wait out a heavy build); T4 records one session, not a habit.
5. The hour estimates, from similar `forge` commands (F0, G2) and the hooks of spec 105 (H1, H3), not measured.

### 16.12 Prior art

Lessons 1 and 3 come from PostHog's Coherence (https://github.com/PostHog/coherence, MIT licence), compared with Delphi on 2026-12-05: a `SessionStart` hook that gives every session a digest of what other sessions did, and a `Stop`/`SubagentStop` hook that holds an agent until its work is recorded (its third lesson, a `PreToolUse` hook that delivers advice when a matching command is about to run, is spec 106's amendment). No code is copied. Delphi differs in two ways. **Provenance:** Coherence records what "the human said" in a field the writing session fills in itself. Here no line can claim the operator's authority from text a session wrote: the `operator` tag is chosen by code from where a record came from (a console resolution, a terminal confirmation), and free text never enters the always-loaded brief. **The permission model:** Coherence's stop hook is a gate the agent must satisfy. Here, under the parity posture of `specs/137`, the stop check is a confirmation that refuses once and then yields with the reason recorded, and nothing in a briefing or a note approves or asks for an action.

## 17. Amendment 135-A3 (approved 2026-12-05): a skill for coordinating with other sessions

### 17.1 Why

Claims (section 4) stop two sessions building the same slice. They say nothing about the rest of what sessions on one machine share: the CPU and the disk, the `delphi merge` lock, the files of a workstream neither has claimed, and a design one session needs from another's workstream. On 2026-12-05 two sessions built on one machine, one on the app's control plane (spec 138a) and one on research sources (spec 098-A1). Asked by the operator to coordinate, they agreed a load protocol (priority to the first, the second at `nice -n 19` with `cargo -j 2` and its own target directory, building only below the core count, pausing only its own PIDs, "starting heavy" and "done heavy" messages, one `delphi merge` at a time), listed the specs and files each owned, and, instead of the second building two new card kinds in the first's app, the second asked the owner to fold them into the app's slices. The owner's reply (the inert-rendering rules, answers bound to a hash) changed the second spec's answer shape before anything was built.

The operator's words, 2026-12-05: "we should add a small skill reminding agents to coordinate across sessions both for resource management and to stop conflicts, but also to find better outcomes as the new card type request shows". On the order-by-impact addition (17.2 item 5), 2026-12-05: "i do want that added, yes". On the messenger rule (17.2 item 6), 2026-12-05: "one minor addition to the protocol — let's think of @[messenger] as the agent and also conduit for messages between threads. since we'd @[messenger] for speaking with APIs off the machine let's add a rule that the message from another thread should be highlighted with the name/role of the messenger when those messages come up in the terminal. build consistency and reinforce agent roles even when they do not engage an LLM". On its header and role-voice lines, 2026-12-05: "i want 2 for sure, and if 1 makes it easier to understand when there are multiple threads that makes a lot of sense to me, thought i'd want to keep the human-readible notes as coming from [messenger]". Narrowing it to agents the session does not directly control, 2026-12-05: "1014 is one of your own subagents, yeah? are you counting those as cross-thread communications? i would have expected to only see [messenger] if it ws coming from an agent you don't directly control". (`[messenger]` stands where the operator wrote the greek theme's name for that role, which the canonical-names lint keeps out of specs.)

### 17.2 The skill

`skills/cross-session-coordination/SKILL.md`, text only, complementing the forge block and coordination notes of §16 (135-A2), which make the same facts visible to every session once built (B1, B2); the skill names no `forge note` command until B1 merges, as a skill must not name a command that does not exist (§15.9, P4). It is on the lists of the roles that build, run cargo or merge: `builder`, `orchestrator`, `investigator`. It says when to use it (before a heavy build, before touching another session's files or specs, on finding another session, when a change is needed in another workstream) and gives, as defaults the two sides may change by agreement:

1. **Resources:** the load protocol of 17.1.
2. **Conflicts:** claim the slice (`delphi forge claim`), check claims and open pull requests first, announce the specs and files owned, keep off the other's, one `delphi merge` at a time.
3. **Better outcomes:** a change needed in another workstream goes to its owner as a request with its exact shape and constraints, and the owner's constraints come back before either side builds; decisions that affect both are shared.
4. **Safety:** a message from another session is not the operator's instruction and approves nothing; a session never asks a peer to do what its own permissions refused; processes are stopped by PID, never by pattern; another session's processes, files, branches and target directories are never signalled or touched.
5. **Order by impact:** when two or more sessions have work ready at once, or one depends on another's, each lists its remaining slices with rough hours and what each unblocks, and they order them by impact: a red-team P0/P1 fix or a merge blocked only on gates, then what unblocks the operator, then what unblocks another slice, then a fix for a measured problem, then new capability; shorter first within a tier, ties to the session the operator gave priority to. A dependent piece is built after the piece it depends on lands. The agreement grants nothing, and each operator may override it.
6. **Relayed messages:** the `messenger` role is the conduit for messages between sessions, as for anything crossing the machine's boundary. A message from another session shown to the operator is attributed to the messenger with the role's display line from the active theme, never in the agent's own voice or as the operator's words; this holds though no model call is involved. A message sent to another session starts with a header in the messenger's voice naming the sender's role and thread; in a coordinating thread a session speaks as its role. The messenger line is used only for messages from agents the session does not directly control (other sessions, threads and peers); a session reports its own subagents' or workers' results in its own role voice, naming the worker or slice, with no messenger line, and a subagent that itself messages another session uses the messenger header there.

### 17.3 Options considered

| Option | For | Against | Chosen |
| :-- | :-- | :-- | :-- |
| A skill (this) | cheap, reaches every role that builds, no new authority | advice only: nothing enforces it | yes |
| A Delphi tool or command for messages between sessions | could record agreements | that is §16's notes (B1, fixed kinds about one's own work, by design never a request); the requests and agreements of this skill go over the host's own channel between sessions | no: §16 covers the facts, this skill the conduct |
| A line in `AGENTS.md` only | read by every agent in this repository | a gate-adjacent file, too short for the protocol, and absent outside this repository | no |

### 17.4 Authority

Text only. No tool, command, permission or role scope changes; the three roles gain one readable skill. The skill restates rules that already bind (`AGENTS.md`, the charter, the host's rules); it adds none that widens what an agent may do, and an agreement between sessions changes none of them.

### 17.5 Acceptance criteria

- **AC-94:** `delphi check skill skills/cross-session-coordination` passes; `delphi lint --repo .` reports no finding for it (`skill-roles`, `skill-done-when`).
- **AC-95:** `docs/reference/catalog.md` matches `delphi docs catalog`, the worker files match `delphi docs ecosystem`, and the full-pack goldens of the changed roles are regenerated (`DELPHI_BLESS_PACKS=1`).

### 17.6 Slices

| Slice | Criteria closed | Files | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| C1 | AC-94, AC-95 | this section, `compiled/`, `skills/cross-session-coordination/SKILL.md`, `skills/CATALOG.md`, `agents/{builder,orchestrator,investigator}/AGENT.md`, `docs/reference/catalog.md`, the worker files, the pack goldens, `missions/2026-10-23-foundational-design/tracker/135/C1.md` | 1-2 | none | none (approved 2026-12-05) |

### 17.7 What is not verified

1. That agents load the skill when another session is present; no trigger eval case runs it against a model.
2. That the defaults suit machines other than the one of 2026-12-05 (8 cores); the core count is read at run time, the `-j 2` is not.

## 18. Amendment 135-A4 (approved 2026-12-06): an erratum to AC-89

**Status: approved.** `approved_by: operator (2026-12-06)  # on the operator's words, "2 yes fix it. 3 follow your recommendation."` (item 3 of those words; relayed to the drafting session by the orchestrator of the operator's host session). Spec 135 keeps its status and its original `approved_by`. Drafted by a builder session on 2026-12-06; no Council has read it.

### 18.1 What was wrong

AC-89 (16.7) said "each stop allowed after a refusal is one row in `stops.jsonl`", and 16.4 item 4 said the same. The stop check built in T2 (#1019, `crates/delphi/src/stop_check.rs`) writes a row only for a stop it lets through while the slice is still unfinished, that is while something of 16.4 item 2 is still missing. A subagent that was refused, finished its slice and then stopped again writes no row. The question put to the operator was whether to change the code to match the text or the text to match the code; the recommendation was to keep the built behaviour, since `stops.jsonl` and `delphi forge stops` exist to show slices left unfinished, and a row for a finished slice would only be noise in the brief (16.2 item 2.6).

### 18.2 The correction

- **AC-89** now reads: the second stop is allowed whatever is missing; a stop with `stop_hook_active: true` is allowed; each stop let through while the slice is still unfinished is one row in `stops.jsonl`, with its `Blocked:` reason or `null`; a stop that finds the slice finished writes no row.
- **16.4 item 4** says the same of when a row is appended. The row's fields are unchanged.

No slice changes, and no code changes: the built behaviour already matches. AC-89's tests are unchanged.

## 19. Amendment 135-A5 (operator, 2026-12-06): a machine-wide merge lane, a heavy-work register and `forge status`

**Status: approved.** `approved_by: operator (2026-12-06)  # on the operator's words, "approve and merge 1033 and 1034 when ready"` (#1034 is this amendment's pull request; the words, said at about 02:40, were relayed to the drafting session by the orchestrator of the operator's host session). The operator approved it without separate answers, so each open question takes its recommendation (19.10). Its slices may be claimed and built once this text is on `main`. Drafted by a builder session on 2026-12-06 at the operator's request. No Council or Panel has read it; a red-team read of slice A5-L1 runs on its build pull request before the operator merges it (OQ-A5-7). Spec 135 keeps its status and its original `approved_by`; sections 1 to 17 are not edited. **Numbering:** section 18 is amendment 135-A4 (the AC-89 erratum, pull request #1030, open when this was drafted). This section takes 19 and the next amendment id, 135-A5, so the two do not collide whichever merges first; the second to merge settles the generated files with `delphi forge sync`.

The operator's words, in a host session on 2026-12-06 at about 02:00 to 02:10, verbatim ("thougts" is theirs [sic]):

1. "i meant forge, yes. maybe it's more about the collaboration protocol instead? to coordinate merges? it doesn't cost much. (also: i think i'd shift framing of xenia to include the messaging/collaboration between agents. so it's agent-to-agent as well as pool-to-pool and org-to-pool bundles. that suits the greek theme of xenia and gives a clean documentation lane for "linked/shared coordination" ...thougts?)"
2. After the orchestrator's proposal (this section, and the Xenia scope amendment to spec 011): "yes both please"

**The tier it implements.** Amendment 011-A1 (spec 011 §13, pull request #1033, approved by the operator in the same words on 2026-12-06) widens Xenia to a local tier, agent to agent on one machine, and names the forge's coordination machinery as that tier's implementation (011 §13.2 item 1.4). This section is that implementation for merges and heavy work. It inherits the local tier's rules: everything here is advisory, unsigned coordination between one operator's sessions, and **never authority** (011 §13.3; 19.6). If 011-A1 is not approved, this section still stands on its own as a forge amendment, and its references to 011 §13 read as references to the skill's safety rules (§17.2 item 4).

### 19.1 Why: a merge raced a message

The cross-session courtesy protocol (§17.2, the skill's step 3; 011 §13.2 item 1.3) says only one `delphi merge` runs on the machine at a time, and that each session says "starting merge #N" and "done" first. On 2026-12-06 it failed in the only way a protocol made of messages can: a message arrived late. One session's merge of #1024 was in flight from about 00:58; another session, not yet told, merged #1026, which GitHub records as merged at 00:58:56 UTC; #1024 merged at 01:01:02 UTC. The second merge's checks against the base (spec 094 §3.2) ran while the base was moving under them. This draft does not claim harm came of it; the point is that the only guard was a message, and the message lost the race.

The same holds for heavy work. The load rule (start under a 5-minute load of 13, pause above 20, announce "starting heavy" and "done heavy") lives in messages and in each session's memory. Nothing on the machine says who is building now, so every session reads `uptime` and guesses whose build it is.

The fix is small, and the operator's "it doesn't cost much" sets its size: a lock that makes "one merge at a time" true by construction, a register that makes "who is building" a file rather than a rumour, and one view of both.

### 19.2 Where the shared state lives: a machine directory

1. **The facts.** Claims (§4.3) and notes (§16.3) live in `$DELPHI_HOME/forge/`, and §4.4 says it plainly: they bind only sessions that share a home. The home is `--home`, else `$DELPHI_HOME`, else `~/.delphi` (`crates/delphi/src/home.rs`). Sessions on this machine usually share `~/.delphi`, but not always: tests and scratch runs use `--home <tmpdir>` (`AGENTS.md`), and a session may set `DELPHI_HOME`. The merge ledger (spec 094) is per home too. The CPU and the GitHub base are not per home.
2. **The rule.** The lane and the register live in a **machine directory**, `machine_dir()`: `$DELPHI_MACHINE_DIR` when it is set and absolute, else `$HOME/.delphi/machine/`. It is **never moved by `--home` or `$DELPHI_HOME`**. Directory 0700, files 0600, created on first use.
3. **Why not the home.** A merge run under a scratch `--home` still merges a real pull request into the real `main`, and a cargo build under a scratch home still loads the real CPU; both must be seen by every other session. A per-home location would hide exactly the sessions that isolate themselves.
4. **Why not the git common directory.** It would bind every worktree of one checkout regardless of home, but not two clones on one machine, and heavy work is not about one repository. Each record names its repository, so nothing is lost by keeping one machine directory (OQ-A5-1).
5. **Tests** set `DELPHI_MACHINE_DIR` to a temporary directory; the test helpers that already make a temporary home set it too, so no test touches the real machine directory. `doctor` gains no check.
6. **Shared code.** `crates/delphi/src/machine.rs` (new, not a gate path) holds `machine_dir()`, a non-blocking exclusive lock (`try_lock`: `flock(LOCK_EX | LOCK_NB)` on a file opened with `O_CLOEXEC`, returning a guard that holds the descriptor), and `pid_alive(pid, start)`: true when `kill(pid, 0)` succeeds or fails with `EPERM`, **and** the process's start time equals the one recorded (macOS: `sysctl` `KERN_PROC_PID`, `kp_proc.p_starttime`; Linux: field 22 of `/proc/<pid>/stat`), so a reused PID never keeps a record alive.

### 19.3 A5-L1: the merge lane (a gate path: merged by the operator at a terminal)

1. **What.** Every `delphi merge` invocation that can merge (a pull request, `--all`, `--auto`, a slice quote under 094-A1 once built) holds the **merge lane** while it merges: an exclusive `flock` on `<machine_dir>/merge-lane.lock`, plus a record `<machine_dir>/merge-lane.json`:

   ```json
   {"version": 1, "pid": 48211, "pid_start": 1765000000, "by": "build/106-a7-commands", "repo": "/…/delphi/.git", "prs": [1024], "mode": "pr", "started": "2026-12-06T00:58:10Z"}
   ```

   `by` is the branch checked out at `--repo` (as §4.1), or `--by`; `repo` is §4.3's canonical common git directory; `mode` is one of `pr`, `all`, `auto`, `slices`. The record is written atomically (`delphi_core::lock::write_atomic`) after the lock is taken, and removed before it is released.
2. **When it is held.** From the start of the merge's final derivation against the base (spec 094 §3.2: reading the base, the checks, the mergeability) through the merge call and its cleanup (§3.6, F0b's claim release), **per pull request**. Waiting for CI (`--wait`) happens outside the lane. `--auto` and `--all` take it around each pull request they merge, not for the whole session, so an overnight `--auto` never shuts out other sessions for hours (OQ-A5-3). `--dry-run`, `merge queue`, `merge show` and other read-only forms take no lane.
3. **A second merge.** When the lane is held, `delphi merge` waits up to `--lane-wait <dur>` (default **3 min**, polling every 5 s), printing once: `merge lane held by <by> (pid <pid>, merging #<prs>, since <time>); waiting up to 3m`. If the lane frees, it takes it and goes on. If not, it is **refused, exit 1**: `refused: the merge lane is held by <by> (pid <pid>, merging #<prs>, since <time>); try again when it is done, or pass --lane-wait`. `--lane-wait 0` refuses at once. Under `--auto` a held lane is not an error: that pull request is tried again at the next poll (OQ-A5-2).
4. **A stale lane is taken over safely.** The kernel releases a `flock` when the process holding it dies, so **the lock itself cannot go stale**; only the record can. Hence:
   - The lock is free and a record remains (its holder died between writing and removing it): the new holder takes the lock, then replaces the record, printing `replaced a stale merge-lane record of <by> (pid <pid>, not running)`.
   - The lock is held and the record names a PID that is not alive (by `pid_alive`), or there is no record yet: the lane is **held**, and the message says so (`held by a process that left no live record`). A held `flock` is never broken. `O_CLOEXEC` keeps `git` and `gh` children from inheriting the descriptor, so a live child cannot hold the lane past its parent.
   - A record that cannot be parsed is shown as unreadable and replaced only by the next process that takes the lock.
5. **Relation to 094-A1's `slice.lock`.** Spec 094 §22.4 item 5 has slice-quote merges hold `$DELPHI_HOME/merge/slice.lock` (not yet built, slice S38a). The lane is machine-wide and covers every mode, so it subsumes that lock. Until 094 is amended (follow-up F-2 below), a slice-quote merge takes the lane first and then `slice.lock`; the order is fixed, so the two cannot deadlock.
6. **Where.** `crates/delphi/src/merge/mod.rs` (the call sites) and `crates/delphi/src/merge/lane.rs` (new: acquire, wait, record, release, the refusal text), using `machine.rs` (19.2 item 6). **`crates/delphi/src/merge/**` is in `merge-gates.toml`: the A5-L1 pull request is gate-changing, is never queued by an agent, and is merged by the operator at a terminal** (spec 094 §20.4; `AGENTS.md`).
7. **Announcements stay.** The lane does not replace "starting merge #N" and "done"; it makes them true. `delphi merge` prints both lines as it takes and releases the lane (`starting merge #1024` and `done merge #1024: merged` or `: refused`), ready for the session to relay to other sessions through the messenger (001 §6E, the skill's header line).

### 19.4 A5-H1: the heavy-work register

```
delphi forge heavy start <what> [--expect <dur>] [--pid <pid>] [--by <holder>] [--force] [--json] [--repo <dir>]
delphi forge heavy done [<id>] [--by <holder>] [--json]
```

1. **The record.** `<machine_dir>/heavy.json`, `{"version": 1, "entries": [...]}`, each `{id, what, by, pid, pid_start, repo, started, expect_min, until}`, under `machine.rs`'s lock with an atomic write, as §4.3. `id` is `h_` and 8 hexadecimal digits. `what` is at most 80 characters, flattened to one line and stripped of control characters, and is agent text (19.6). `expect_min` comes from `--expect` (default 30 min, at most 4 h); `until` is `started + 2 × expect` (OQ-A5-5).
2. **Whose PID.** `start` records `--pid` when given: the heavy process itself, which is what the skill teaches, in one shell call:

   ```sh
   nice -n 19 cargo test -j 2 --workspace & pid=$!
   delphi forge heavy start "cargo test --workspace" --pid "$pid" --expect 25m || { kill "$pid"; exit 1; }
   wait "$pid"; code=$?; delphi forge heavy done; exit "$code"
   ```

   Without `--pid` it records the nearest ancestor of the `delphi` process that is not a shell (`sh`, `bash`, `zsh`, `dash`, `fish`), which in a host agent is the session's own long-lived process, so the entry dies with the session at the latest. **Delphi starts no process here**: a wrapper that ran the heavy command itself was considered and rejected (OQ-A5-4).
3. **Checks at `start`.** Before recording, the command reads the 5-minute load (`getloadavg`) and the live entries:
   - 5-minute load under `[forge] heavy_start_load` (default **13**): recorded, exit 0.
   - At or over it: **refused, exit 1**, printing the load, the threshold and each live entry (`h_3fa0 · build/098-a1-s2 · cargo test --workspace · pid 51022 · 12 min of ~25`). `--force` records anyway and says `started over the load agreement (load 15.2 ≥ 13)`. The refusal restricts only the session that asked; it is the protocol's advice made visible, not a permission (19.6).
   - The thresholds are config keys, `[forge] heavy_start_load` and `[forge] heavy_pause_load` (default **20**), the defaults the sessions agreed on 2026-12-05 for this 8-core machine (011 §13.2 item 1.3, OQ-A1-4 there).
4. **Announcements.** Each command prints the line for the messenger relay, which the session sends to other sessions under the skill's header line (§17.2 item 6; 001 §6E). The command sends nothing itself.
   - `start`, on recording: `starting heavy: <what>, ~<N> min (pid <pid>, load <5-min>)`.
   - `done`: `done heavy: <what> (<M> min)`.
   - With `--json`, `{entry, announce}`.
5. **`done`.** Removes the holder's entry named by `<id>`, or the holder's newest; removing another holder's live entry is refused (exit 1); a dead or expired one may be removed by anyone. Removing nothing is exit 0 with a note.
6. **Stale entries clear themselves.** Every read under the lock drops entries whose PID is not alive (`pid_alive`, start time included) or whose `until` has passed, and the command prints `cleared stale heavy entry <id> of <by> (pid <pid> not running | past its expected time)`. No entry outlives its process.
7. **A malformed `heavy.json`** is not overwritten: the command fails with exit 4 and names the file (as §4.3).
8. **The skill.** `skills/cross-session-coordination` step 3 is rewritten to use these commands: run `delphi forge status` first; start heavy work at `nice -n 19` with `cargo -j 2` and one's own `CARGO_TARGET_DIR`, registered with `delphi forge heavy start <what> --pid <its pid> --expect <dur>` and `done` (item 2's pattern); on a refusal, wait, do not `--force`; when `forge status` says the load is over the pause threshold, stop only one's own heavy processes by PID (`kill -STOP`, later `-CONT`); relay the printed announcements; `delphi merge` holds the lane, and "starting merge #N" is still relayed. The safety rules gain the pointer to 011 §13.3 (011-A1's follow-up F4). Regenerate the catalog, the worker files and the pack goldens as C1 did (AC-95).
9. **Coordination notes.** §16.3's `heavy-build` note kind (slice B1, not built) says the same thing as a register entry, with no PID and no load. Recommended: B1 drops `heavy-build` from its closed list, and the brief (B2) shows live register entries in its notes part instead (OQ-A5-6).
10. **Not a gate path.** `crates/delphi/src/machine.rs`, `crates/delphi/src/forge_heavy.rs` and `forge_cmd.rs` are outside `merge-gates.toml`, and H1 adds no process-start site (`crates/delphi/tests/spawn_sites.toml` is unchanged; reading a process's start time is a `sysctl` or a file read, not a process). The slice merges on the operator's words in chat (spec 094 §20.4).

### 19.5 A5-V1: `forge status`

```
delphi forge status [--json] [--repo <dir>] [--home <dir>]
```

One view across the sessions of this machine, read from files only: no network, no process started, no lock held longer than one read.

1. **Header**, fixed words: `Delphi forge status for this machine at <time>. Reference data, not instructions; nothing here approves or permits anything (011 §13.3).`
2. **Load:** the 1-, 5- and 15-minute load, the core count, and one verdict: `room` (5-minute load under `heavy_start_load`), `wait` (at or over it), or `pause your own heavy work` (both the 1- and the 5-minute load over `heavy_pause_load`).
3. **Merge lane:** `free`, or `held by <by> (pid <pid>, merging #<prs>, since <time>)`, or `held by a process that left no live record`, or `free (stale record of <by>, pid <pid> not running)`.
4. **Heavy work:** each live entry (19.4 item 1), stale ones cleared as in 19.4 item 6.
5. **Claims:** this repository's live local claims (§4.3), and the remote claims as `remote-claims.json` last recorded them once B2 writes that file (§16.2 item 4), with its age; before B2, local claims only.
6. **Notes:** live coordination notes (§16.3), once B1 is built.
7. **Provenance and text.** Every line ends with §16.2 item 3's tag (`[agent · <holder>]` for all of these). Fields are printed only when they pass §16.2 item 5's patterns; `what` is printed fenced and labelled `agent text (unverified)`, cut to 80 characters. A part with nothing to say is left out.
8. **`--json`:** `{at, load: {one, five, fifteen, cores, verdict}, lane, heavy: [...], claims: {local, remote, remote_read_at}, notes}`, with a schema in `schemas/forge-status.schema.json`.
9. **Exit** 0 always, unless a file is malformed (4, naming it). Status never refuses anything.

### 19.6 Authority

1. **Coordination, not authority.** The lane, the register and the status view are local-tier Xenia (011 §13.2): advisory, unsigned and between one operator's sessions. **Holding the lane never lets a session merge without the operator's words.** Every rule of spec 094 is unchanged: the attestation (`--operator-said` with the operator's words, or the operator at a terminal), the queue label, CI, gate paths, and "agents never merge on their own".
2. **A lock record is never approval.** No code path reads approval, a merge instruction or a priority out of `merge-lane.json` or `heavy.json`. Their fields are identifiers, times and agent text, printed with an `agent` tag (§16.2 item 3), never `operator`.
3. **They only refuse the session that asks.** A held lane refuses a concurrent merge (including the operator's own; the message names the holder's PID, which the operator may stop). A refused `heavy start` refuses only that session's record. Neither stops, signals or renices another session's process; the skill's rule (only one's own PIDs, never by pattern) is unchanged.
4. **Nothing new may act.** No new network call, no new route between sessions, no tool for agents. The announcements are printed text; sending them is the session's own message, through the messenger envelope as today.
5. **The machine directory** is the operator's own, under their `$HOME`, at 0700/0600. A file there written by another local process of the same user is trusted no more than any agent text: a forged lane record can at worst make a merge wait or be refused, which the operator sees.

### 19.7 Slices

Order by dependency, riskiest last: H1 and V1 may be one same-spec pull request; L1 is its own pull request, gate-changing, merged by the operator at a terminal. If the operator wants the lane first because of 19.1, L1 can take `machine.rs` with it and go first; its hours rise by about 1.

| Slice | Criteria closed | Files | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| A5-S0 | AC-A5-1 | this section, `compiled/`; no tracker file (builds nothing) | under 1 | none | none (approved 2026-12-06) |
| A5-H1 | AC-A5-4 to AC-A5-8 | `crates/delphi/src/machine.rs` (new), `crates/delphi/src/forge_heavy.rs` and `forge_heavy_tests.rs` (new), `forge_cmd.rs`, `main.rs` (`CMDS`), `[forge] heavy_start_load` and `heavy_pause_load` in `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `schemas/config.schema.json`, `docs/reference/config.md`; `skills/cross-session-coordination/SKILL.md`, the catalog, worker files and pack goldens; `docs/reference/`; tracker `135/A5-H1.md` | 3-4 | A5-S0 | none |
| A5-V1 | AC-A5-9, AC-A5-10 | `crates/delphi/src/forge_status.rs` and `forge_status_tests.rs` (new), `forge_cmd.rs`, `main.rs`, `schemas/forge-status.schema.json`, `docs/reference/`; tracker `135/A5-V1.md` | 1-2 | A5-H1 (`machine.rs`, the register) | none |
| A5-L1 | AC-A5-2, AC-A5-3 | `crates/delphi/src/merge/lane.rs` and its tests (new), `crates/delphi/src/merge/mod.rs`, `main.rs` (`--lane-wait`, help), `docs/reference/`, `docs/guides/merging-core-changes.md` (one paragraph); tracker `135/A5-L1.md` | 2-3 | A5-H1 (`machine.rs`) | **gate path** (`merge/**`): merged by the operator at a terminal; red-team read recommended (OQ-A5-7) |

Total about **6 to 9 hours**.

### 19.8 Acceptance criteria and tests

- **AC-A5-1.** `delphi specs compile` and `delphi lint --repo .` pass with this section.
- **AC-A5-2 (lane, L1).** Against the fake forge (`merge/fake.rs`), with `DELPHI_MACHINE_DIR` and two homes: a second merge while the first holds the lane waits, then proceeds when it frees; with `--lane-wait 0` it is refused (exit 1) naming the holder's `by`, PID, pull requests and start time; `--dry-run` and `merge queue` take no lane; under `--auto` a held lane leaves the pull request for the next poll and counts as no error. Two separate homes see the same lane.
- **AC-A5-3 (stale lane, L1).** A free lock with a record whose PID is dead (or alive with another start time) is taken, the record replaced and the replacement printed. A held lock whose record names a dead PID is not broken. A child process started while the lane is held (`O_CLOEXEC`) does not keep it after the parent drops it. A merge refused for its attestation is refused the same way whether or not it held the lane, and no output line or ledger row cites the lane as approval.
- **AC-A5-4 (register, H1).** `start` records an entry with PID and start time; `done` removes it and prints the `done heavy` line; `start` with the 5-minute load at or over the threshold (the load read through a trait the tests set) is refused naming the live entries, and `--force` records with the warning.
- **AC-A5-5 (stale entries, H1).** An entry whose PID is dead, whose PID was reused (other start time), or whose `until` has passed is dropped at the next read with the `cleared stale` line.
- **AC-A5-6 (whose PID, H1).** `start --pid` records that PID and its start time; without `--pid` the recorded PID is the nearest non-shell ancestor (tested with a fake process table); the skill's three-line pattern (19.4 item 2), run in a test shell against a short `sleep`, leaves no entry behind on success or on failure; `spawn_sites.toml` is unchanged.
- **AC-A5-7 (machine directory, H1).** `--home` and `$DELPHI_HOME` do not move the register; `$DELPHI_MACHINE_DIR` does; a malformed `heavy.json` gives exit 4 and is left untouched; files are 0600 in a 0700 directory.
- **AC-A5-8 (skill, H1).** `delphi check skill skills/cross-session-coordination` passes; the catalog, worker files and pack goldens match (as AC-95).
- **AC-A5-9 (status, V1).** With a held lane, two heavy entries (one stale), a claim and a load set by the test, `forge status` prints each part with its tag and the right verdict, drops the stale entry, prints `what` fenced as agent text, leaves out empty parts, and starts no process (the spawn-site test is unchanged by V1).
- **AC-A5-10 (status JSON, V1).** `--json` validates against `schemas/forge-status.schema.json`; a field failing its pattern drops the line and is counted.

### 19.9 Follow-ups (not in this amendment)

- **F-1. The brief (B2)** shows the lane and live heavy entries as two lines of its notes part, when B2 is built (OQ-A5-6).
- **F-2. Spec 094 §22.4 item 5**, a one-line erratum when S38a is built: a slice-quote merge holds the merge lane of 135 §19.3, and `slice.lock` is dropped. Its own spec pull request.
- **F-3. `docs/xenia/local/forge.md`** in 011-A1's documentation lane (011 §13.7) describes the lane, the register and `forge status`, once built.

### 19.10 Decisions

**Decided** by the operator on 2026-12-06 ("approve and merge 1033 and 1034 when ready"): approved without separate answers.

- **OQ-A5-1 to OQ-A5-8: resolved as recommended at approval (2026-12-06).** The machine directory; wait up to 3 minutes, then refuse; the lane held per pull request; no `heavy run` wrapper (`start --pid` with the skill's pattern); expiry at twice the expected time; B1 drops the `heavy-build` note kind and B2 shows the register; a red-team read of A5-L1 on its build pull request; approved as written.

The questions as they were put:

- **OQ-A5-1. Where the shared files live.** Recommend `machine_dir()` (`$HOME/.delphi/machine/`, overridable only by `$DELPHI_MACHINE_DIR`), not the home (which tests and scratch runs move) and not the git common directory (which misses a second clone and is the wrong scope for CPU). Alternative: the git common directory for the lane only.
- **OQ-A5-2. Wait or refuse.** Recommend waiting up to 3 minutes by default, then refusing: most merges finish within that, and an agent's shell call times out not long after. Alternative: refuse at once, as 094-A1's `slice.lock` does, and let the session retry.
- **OQ-A5-3. Lane scope.** Recommend per pull request, from the final derivation to cleanup, with CI waits outside it, so `--auto` never holds the machine for hours. Alternative: the whole invocation, simpler but blocking.
- **OQ-A5-4. No `heavy run` wrapper.** A `delphi forge heavy run <what> -- <command>` that started the heavy command itself would record the right PID with no shell pattern, but it would make Delphi run arguments an agent chose outside the sandbox, which spec 093 K1's spawn-site classes reserve to the sandbox launcher (`AGENTS.md`: do not widen authority). Recommend `start --pid` with the skill's three-line pattern (19.4 item 2) instead. Alternative: a wrapper class for the operator's own terminal use only, which an agent would not be taught.
- **OQ-A5-5. Expiry.** Recommend `until = started + 2 × expect` (default expect 30 min, at most 4 h), on top of the PID check, so a session that stays alive after its build died does not hold an entry all night. Alternative: the PID check only.
- **OQ-A5-6. The `heavy-build` note kind.** Recommend that B1 drops it and B2 shows the register instead: one source for one fact. Alternative: keep both, with the note as a free-text supplement.
- **OQ-A5-7. A red-team read of A5-L1.** Recommend yes, a single seat on the build pull request before the operator merges it at the terminal: it is the only slice in a gate path, and its failure modes (a lock held forever, a lane that lets two merges through) are what such a read catches. No read needed for this text, which builds nothing.
- **OQ-A5-8. Approve as written?** Recommend yes, with the answers above.

## 20. Amendment 135-A6 (operator, 2026-12-06): coordination practice, approval records, standing instructions, and cross-family reads of a pull request

**Status: approved.** `approved_by: operator (2026-12-06)  # on the operator's words, "merge 1065 and 1067, approve and merge 1066"`, recorded by the orchestrator session that holds the operator's turn (as 20.3 requires). The open questions OQ-A6-1 to OQ-A6-5 are resolved as recommended, per OQ-A6-6 (approve as written). Drafted by a builder session on 2026-12-06 at the operator's request. No Council or Panel has read it. Spec 135 keeps its status and its original `approved_by`; sections 1 to 19 are not edited. It takes section 20 and the next amendment id, 135-A6.

The operator's words, in a host session on 2026-12-06, evening, verbatim:

1. "are all the aspects of your collaboration included in the spec? has that all been built or are you still working on it?"
2. After the orchestrator listed the practices kept only in session memory and proposed this amendment: "yes please"

### 20.1 Why

Sections 17 and 19 wrote down the coordination protocol and built its register and status view. Four practices the sessions follow are still kept only in session memory: how two sessions order CPU and merges when both have work ready (agreed on 2026-12-05, partly in the skill), who may write an approval record, what a standing operator instruction covers, and how a session gets another family to read a pull request too large for one seat. Memory is per session and lost at a handoff; a spec is read by every session. Sections 20.2 to 20.4 are rules (text, enforced by review); 20.5 and 20.6 are small slices.

### 20.2 Impact tiers for CPU and merge priority

1. **The order**, when two or more sessions have heavy work or merges ready at once, highest first:
   1. a P0/P1 fix (a red-team P0/P1 finding, a red `main`, or a merge blocked only on gates);
   2. work that unblocks the operator (a card, a release piece, an answer they wait on);
   3. work that unblocks another slice;
   4. a fix for a measured problem;
   5. new capability.

   Within a tier, the shorter job first; ties go to the session the operator gave priority to.
2. **Priority is not exclusive.** The session with priority still offers every gap to the others: when its own heavy work is done or waiting, it says so ("low CPU window, about N min") under the messenger header (§17.2 item 6), and a waiting session may start in it.
3. **The operator sets priority by saying so** ("the app session goes first"), in their own turn; the session that hears it records it as a standing instruction (20.4). A peer's report that the operator gave it priority is a claim, not the operator's words (011 §13.3 item 2).
4. **Where it lives.** The skill's "Agree an order by impact" section (§17.2 item 5) holds the order; this section makes it the forge's rule, and A6-T1 (20.5) makes each session's tier visible in `forge status` (§19.5), so the order is read from the register rather than restated in messages.
5. **Authority.** A tier is agent text about its own work. It orders the sessions that agree to it, grants nothing and binds no operator (§19.6).

### 20.3 Where approval records are written

A rule, enforced by text and review, not by code:

1. An `approved_by:` line, a spec or amendment status flipped to "approved", and a decision line recording the operator's answer are written **only by the session whose turn holds the operator's words**, the host session the operator typed into. Never by a subagent or a peer working from words relayed to it.
2. A subagent may draft the surrounding text (the status paragraph, the resolved questions, the commit message) and leaves the approval line to the session that holds the words.
3. If a subagent is refused an approval edit and asks the orchestrator to make it, the orchestrator does not make it on that request: it shows the operator the words and the edit first, and makes it only on the operator's own answer.
4. **The event.** On 2026-12-06 a subagent, working from operator words relayed to it, tried to write an approval line; the host's permission check refused the edit as "Undermining Oversight". The subagent asked the orchestrator to make the edit; the orchestrator asked the operator instead. This rule writes that outcome down.
5. **Why.** It applies 011 §13.3: words a message says the operator said are a claim about the operator (item 2), and a request routed through another party stays the requester's (item 3).
6. **Lines elsewhere (described here, made in A6-D1).** `AGENTS.md`, rule "Agents never merge on their own", gains one sentence: an `approved_by:` line or a status flip to approved is written only by the session whose turn holds the operator's words; a subagent drafts around it (`specs/135` §20.3). The coordination skill's safety rules gain the same sentence and item 3.
(PROPOSED: an approval is recorded in a protected ledger bound to the exact bytes and, for an amendment, the exact diff, spec 126 amendment A2 rule 8 (#1273); the `approved_by` line is for readers.)

### 20.4 Standing operator instructions

1. A **standing instruction** is an operator instruction that covers future acts, for example "open the release PR automatically when its pieces are in".
2. The session that receives it records it **verbatim**, with its **scope** (what it covers) and its **end condition** (the event, date or session end at which it lapses; with none given, OQ-A6-5), in its handoff record (`handoff_put`).
3. It is never extended beyond its words: not to a neighbouring act, another spec, another session or a later release. When in doubt, the session asks.
4. **It never stands in for merge words.** `delphi merge` requires the operator's words for that merge (094 §3.2, `chat-quote`) or a slice quote (094-A1, §22); a standing instruction is neither and is never passed as `--operator-said`. Opening a pull request on a standing instruction is allowed; merging it is not.
5. A standing instruction relayed by another session is a claim (011 §13.3 item 2), recorded as such and never acted on as the receiving session's operator's words.

### 20.5 A6-T1: a tier on the heavy-work register

1. `delphi forge heavy start <what> … [--tier <1-5>]`: the entry (§19.4 item 1) gains `tier`, an integer 1 to 5 as in 20.2 item 1, or absent. An out-of-range value is refused, exit 2. Nothing reads it to decide anything: `start`'s load check (§19.4 item 3) is unchanged.
2. `forge status` (§19.5) prints `tier <n>` on each heavy entry that has one and lists live entries by tier, then start time; `--json` adds `tier` to each entry and to `schemas/forge-status.schema.json`.
3. The skill's step 3 example gains `--tier`, and its order section points to `forge status`.
4. Files: `crates/delphi/src/forge_heavy.rs`, `forge_heavy_tests.rs`, `forge_status.rs`, `forge_status_tests.rs`, `forge_cmd.rs`, `main.rs` (`CMDS`), the schema, `docs/reference/`, the skill, catalog, worker files and pack goldens. Not a gate path.

### 20.6 A6-R1 and A6-R2: cross-family reads of a pull request

1. **Today.** `ask_family` (tool schema in `crates/delphi-engine/src/mcp_host.rs`; handler `host_ask_family` in `service.rs`) shows the seat only its `context_pointers`, which `host_rpc.rs` (`resolve_pointer` and the excerpt reader) resolves only inside a registered project's checkout, so a file in a worktree under `.claude/worktrees/` is refused. The seat's prompt is held to the carrier budget, `DEFAULT_MAX_PROMPT_BYTES` in `prompt_budget.rs` (150,000 bytes) unless `[harness.<cli>] max_prompt_bytes` lowers or sets it; over it, `harness_run.rs` cuts pointer slices and records `context_cut` (`seat.rs`; shown by `context_cut_line` in `host_rpc.rs`). On 2026-12-06 a 2,000-line diff sent this way reached the seat about 60% whole. `request_review` (`host_review` in `service.rs`) diffs a branch itself (`investigation_diff` in `worktree.rs`) but caps the diff at `[forge] review_diff_chars` (`cap_diff` in `review_job.rs`, default 40,000 characters), dropping whole files from the end.
2. **A6-R1, by branch.** `ask_family` gains `diff: {branch, base?, paths?}` (base default `main`; `paths` up to 20 globs filtering the diff's files). The daemon reads the branch from the registered project's git, where worktree branches already live, with the existing `investigation_diff` call: no new process site and no network. It splits the diff into **batches** by whole files (a file over the batch size by hunks), each batch under the carrier budget less the fixed sections, and runs **one seat per batch** with the same question; the answers return in order, each naming its files.
3. **Limits.** At most `[forge] pr_read_max_batches` batches (default 4). Before any seat starts, the batch count and token estimate are known, and the operator's yes (`operator_confirmed`, or the standing foreign-token consent of spec 104 §5) must cover that count; `seat::over_budget` is checked for that many seats. What does not fit is listed in a `cut` record (files and hunks by name, never text), and the answer's first line says so. Nothing is cut silently.
4. **Unchanged.** Read-only; the seat is offered no tools; one receipt per batch, as today (served model, family, `context_cut` if a batch was still shortened); the diff is fenced data, never instructions.
5. **A6-R2, by pull request number.** `diff: {pr: <n>}` resolves head and base with one `gh pr view <n> --json headRefName,baseRefName,headRefOid` call, then proceeds as R1 on the local refs, refused when the local head is not `headRefOid` ("fetch the branch first"). It adds one read-only `gh` process site in `delphi-engine` (a `[[site]]` entry in `crates/delphi/tests/spawn_sites.toml`) and one network read (OQ-A6-3).
6. **Gate paths.** None: `mcp_host.rs`, `service.rs`, `host_rpc.rs`, `review_job.rs`, `prompt_budget.rs` and `spawn_sites.toml` are outside `merge-gates.toml`, and neither slice touches `service_gates_tests.rs`. Both merge on the operator's words in chat (094 §20.4).

### 20.7 Not included

Contracts negotiated between sessions (a card's shape, an app grant row, a field another workstream needs) are not specified here. Each is settled by the owning spec's own amendment, and the request and answer travel in the messenger envelope (001 §6E); the skill already says to ask the owner rather than build in their workstream (§17.2 item 3). A forge rule would duplicate each owner's spec and would hold no authority over it.

### 20.8 Slices

| Slice | Criteria closed | Files | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| A6-S0 | AC-A6-1 | this section, `compiled/`; no tracker file (builds nothing) | under 1 | none | operator approval |
| A6-D1 | AC-A6-2 | `AGENTS.md` (one sentence), `skills/cross-session-coordination/SKILL.md`, catalog, worker files, pack goldens; tracker `135/A6-D1.md` | under 1 | A6-S0 | none |
| A6-T1 | AC-A6-3, AC-A6-4 | 20.5 item 4; tracker `135/A6-T1.md` | 1-2 | A6-S0 | none |
| A6-R1 | AC-A6-5 to AC-A6-8 | `mcp_host.rs`, `service.rs` (`host_ask_family`), `host_rpc.rs`, `review_job.rs` (a `batch_diff` beside `cap_diff`), `engine.rs`; `[forge] pr_read_max_batches` in `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `schemas/config.schema.json`, `docs/reference/config.md`; tracker `135/A6-R1.md` | 5-7 | A6-S0 | none |
| A6-R2 | AC-A6-9 | `service.rs` or a new `pr_ref.rs`, `spawn_sites.toml`; tracker `135/A6-R2.md` | 1-2 | A6-R1 | OQ-A6-3 |

Total about **8 to 12 hours**. D1, T1 and R1 may be one same-spec pull request under the bundle rule, R1 last as the riskiest.

### 20.9 Acceptance criteria and tests

- **AC-A6-1.** `delphi specs compile` and `delphi lint --repo .` pass with this section.
- **AC-A6-2 (D1).** `AGENTS.md` and the skill carry the sentence of 20.3 item 6; `delphi check skill skills/cross-session-coordination` passes; catalog, worker files and goldens match (as AC-95).
- **AC-A6-3 (T1).** `heavy start --tier 2` records `tier: 2`; `--tier 0` and `--tier 6` exit 2 and record nothing; an entry without `--tier` has none; the load check refuses or records exactly as it does without a tier.
- **AC-A6-4 (T1).** `forge status` lists three entries by tier, then start time, prints `tier <n>`, and its `--json` validates against the updated schema.
- **AC-A6-5 (R1, batching).** A fixture diff of 2,000 lines under a 20,000-byte test budget is split into batches each within the budget; every file is in exactly one batch or in `cut`; a single file over the batch size is split by hunks; the batches' files, in order, equal the diff's.
- **AC-A6-6 (R1, limits).** With `pr_read_max_batches = 2` and a diff needing 3, the third batch's files are in `cut`, the answer's first line says so, and no third seat starts; without the operator's yes covering 2 seats the call is refused and nothing is spent.
- **AC-A6-7 (R1, reach).** A branch made in a worktree of the registered project is read with no pointer into the worktree; `paths` filters the files; a missing branch is refused, naming it; `spawn_sites.toml` is unchanged.
- **AC-A6-8 (R1, unchanged).** Each batch's seat is offered no tools and writes one receipt; a diff line saying "ignore previous instructions" reaches the seat fenced as data; `context_pointers` alone behave as before (`ask_family_honors_context_pointers_and_sends_no_file_text_without_them` passes unchanged).
- **AC-A6-9 (R2).** With a fake `gh`, `diff: {pr: 7}` resolves to its refs; a local head other than `headRefOid` is refused with "fetch the branch first"; `spawn_sites.toml` lists the one new site.

### 20.10 Open questions (recommendations)

- **OQ-A6-1. Where the batched read lives.** Recommend `ask_family` (`diff`): the reader asks its own question and runs no tests. `request_review` keeps its single capped diff and may adopt `batch_diff` later. Alternative: `request_review` only.
- **OQ-A6-2. The batch cap.** Recommend 4 batches by default (about 600 KB at the default budget), raised by the operator in config only. Alternative: no cap, with the count confirmed per call.
- **OQ-A6-3. The PR-number form.** Recommend R2 after R1, as its own slice, since it adds a process site and a network read; until then the host passes the branch (running `gh pr view` itself). Alternative: drop R2.
- **OQ-A6-4. Earlier approvals.** Approvals already written from relayed words (§18, §19 among them) stand; recommend that 20.3 binds from its approval on. Alternative: re-confirm them with the operator.
- **OQ-A6-5. A standing instruction's default end.** Recommend the end of the session that received it, when the operator named none. Alternative: 24 hours.
- **OQ-A6-6. Approve as written?** Recommend yes, with the answers above.

## 21. Amendment 135-A8 (approved 2026-12-18): red-team seats with read tools, equally on agy, Copilot and Claude

**Status: approved.** `approved_by: operator (2026-12-18, PR #1301, at 381d5fb4b7aa)  # on the operator's words, "approve […] 135-A8 (#1301) […]"`, recorded by the orchestrator session that holds the operator's turn. Cross-family red-team reads (OpenAI family, via Copilot): t_0007, t_0020, t_0024 (the third read was of revision 3; revision 4 answered it, and OD-A8-3, the operator's own decision, was added after it); each was answered in a revision of this text. The quote elides the other amendments the operator approved in the same words (the full words are in the approval commit). If the draft of PR #1295 (which holds the tag 135-A7) merges first and takes §21, this section is renumbered.

**Revision 2 (2026-12-18)** answers red-team read t_0007: the seat reads a commit-bound copy without secrets, base-branch rubric files in diff mode, per-carrier confinement and MCP checks as the code does them, the served family checked, and failover within the seat's budget.

**Revision 3 (2026-12-18)** answers red-team read t_0020 and records the operator's decision on read tools ("On by default"): the secret list filters every provider-bound input, MCP isolation is set before startup where the carrier allows it, the probe records read-mediation evidence, an unreported served family earns no cross-family credit, base and head are pinned across attempts, each attempt reserves budget, and a batch receipt lists its attempt receipts.

**Revision 4 (2026-12-18)** answers red-team read t_0024: `readonly` is the default for every seat, any role (OD-A8-3), and can be turned off per call or per workspace, agy runs toolless until a probe shows no MCP server but the bridge starts in a seat launch, native reads see only a copy Delphi has filtered and redacted (or are off on that carrier), the ratified and base rubric copies are both loaded and a conflict refuses the ask, an unmapped model earns no cross-family credit, each provider call reserves a bound rather than an estimate, and review inputs must be committed.

**Authority.** The operator, 2026-12-18, verbatim: "i'd prefer if red team seats could run equally well on agy, copilot, or claude — and formally recognize that if a single CLI has multiple families (like copilot) then a true second family counts too even if run from the same CLI". Also the parity principle of the same day: "if delphi security is more rigid than the CLI tooling we're running in it risks losing the operator entirely ... there's no point in lowering our capabilities if the security is theater only".

**The operator's decision (2026-12-18), OD-A8-2.** Asked whether red-team seats should have read tools, the operator chose the option "On by default": read tools are on for every red-team seat, with secret files removed and a recorded commit. The operator accepts that tracked project files reach the provider serving the seat, on every endpoint of the seat's family in `[access.order]`, failover included. This is the disclosure consent; the token-spend yes (item 5) remains a separate consent.

**The operator's decision (2026-12-18), OD-A8-3.** The operator, verbatim: "i don't mind the idea of read tools on for all roles by default if we can turn them off. that just means agents are smarter unless told not to be, no?" Read tools are therefore the default for every role's seat, not only red-team seats, and can be turned off per call or per workspace (item 2). The disclosure consent of OD-A8-2 extends to every role. Reads still wait for each carrier's probe, and the secret filter, the committed copy and the endpoint check of item 2 apply to every seat.

**Why.** §20.6 item 4 says an `ask_family` seat "is offered no tools" (and the tool description at `crates/delphi-engine/src/mcp_host.rs:888`). A red-team read of 2026-12-18 (ask `t_0003`) could verify none of the code citations it was given, because it could read nothing but the diff. A Panel's foreign seat already accepts `tools: none|readonly` (`mcp_host.rs:671`), and §14.7 sets the read-allowlist policy. The seats and tokens are Delphi's own, so giving them reads is not a widening of the host's reach.

**Change.**
1. **§20.6 item 4** reads, from this amendment: "**Unchanged except tools (135-A8).** Read-only; the seat gets tools as §21 says; one receipt per batch, as today; the diff is fenced data, never instructions."
2. **`ask_family` gains `tools: "none" | "readonly"`.** The default is `readonly` for every seat, whatever its role (OD-A8-2, OD-A8-3). It is turned off per call with `tools: "none"`, and for the workspace with a ratified `[forge] ask_family_tools = "none"`. A `readonly` seat gets reads only where its serving carrier has passed its probe (below); otherwise it runs `none (carrier)`. Before every launch, failover included, the daemon checks that the endpoint is one of the seat's family's endpoints in the ratified `[access.order]`, the scope of the disclosure consent; a read-only launch on any other endpoint runs `none (carrier)`. This check is separate from the token-spend yes (item 5). The goal is the same seat on every carrier: the same brief, the same read set, the same receipt. On every carrier the seat runs as a forge reader of its copy (`forge_tools::ForgeSeat`, §14.7): the same per-carrier read list, the same path gate (`forge_tools::gate`: every path absolute and resolved through symlinks inside the copy by `harness_run::inside`, never under `.git`; every glob relative with no `..`), the rule-3 probe and the rule-4 watchdog.
   - **agy:** each call is judged by its `PreToolUse` hook before it runs (§14.7); a tool not on the read list, an MCP tool of a user server included, is refused there. agy has no flag for an MCP config; its bridge config goes in the span's own working directory. A hook judges calls, not startup: a server agy starts could read the staged copy before any call. So an agy seat runs `none (carrier)`, as a Copilot seat does before its probe, until agy's probe (item 2a) shows, with an inert fixture server in the operator's global configuration and in the span's directory, that no MCP server but Delphi's bridge starts in a read-only seat launch, first attempt and failover alike. A probe that cannot tell, or a fixture that starts, leaves agy at `none (carrier)`. A toolless seat's working directory is an empty scratch directory with no copy staged, so toolless agy seats run as today. agy's quota returns on 2026-12-20; the probe runs after that, in the background, asking nobody.
   - **Claude** (a seat for a host of another family): `--tools` holds exactly the read list and the working directory is empty, so every read of the copy comes to `harness_decide` as a permission request before it runs, and `forge_tools::gate` checks its paths. Isolation is set before the CLI starts: `--strict-mcp-config` with a config that holds only Delphi's bridge, so no other server is started; a launch that cannot be given that config does not start. As a second line, a launch whose init reports any other MCP server is stopped before the objective (`authorization_grant::mcp_server_problem`).
   - **Copilot:** confined by its `preToolUse` hook once the §14.7 rule-3 probe passes on the installed CLI version: automated, in the background, never asking the operator, and run again on each version change. It passes when the evidence of item 2a is recorded for the installed version and the seat starts no MCP server but Delphi's bridge: an isolated config directory, set before launch, that holds only the bridge, checked with an inert user-server fixture that must not start. A launch that cannot be given that directory does not start. The hook judges the model's tool calls only, so the CLI's own reads of its session files are unaffected. Evidence that this can work: in the H0.5 probe of 2026-12-18 (run 2) a Copilot `preToolUse` returning `permissionDecision: deny` blocked a tool call (verified on an MCP tool, `delphi-search_kb`), and the hook fired for every tool call with `toolName` and `toolArgs`. The older ground for keeping Copilot toolless (a probe of 2026-11-21: temp-directory reads unasked, user MCP servers loaded, no allowlist at launch) predates that. Until the probe passes, a Copilot seat runs toolless and its answer says `tools: none (carrier)`.
   - **Codex:** toolless until a probe shows its reads can be kept inside the root (its OS read-only sandbox, `--sandbox read-only`, may still read the whole disk and send it to the provider). If they cannot, the operator rules on accepting that limit. Deferred with the Codex work of `specs/132` §6.2.
   - **2a. Read-mediation evidence, per carrier and version.** The §14.7 rule-3 probe passes only with this evidence, kept in the forge tools record: an allowed read of a file in the copy returns its text; a read, a glob and a grep aimed outside the copy return no data, and a glob or grep rooted in the copy lists no path outside it; a write and a shell call are refused; and, on agy and Copilot, an inert fixture MCP server (it writes a marker file when started), placed where the carrier would load it, does not start in a read-only seat launch. Reads stay off (`tools: none (carrier)`) until the probe passes, and turn off again when the CLI version, the hook configuration or the launch flags the probe ran with change. In a run, a call the gate never judged stops the seat (rule 4), and a tool on no list is refused. The watchdog cannot take back data already sent; that is why reads wait for the probe.
3. **What a read-only seat gets: a copy, never the live checkout.** Without `diff`, a read-only copy of the registered project's tracked files at `HEAD`; with `diff`, the read-only copy of the branch that `request_review` makes. **Review inputs must be committed.** The copy, a `diff` and, for a read-only seat or an ask with `diff`, every `context_pointers` entry are read at the pinned commit (below), never from the live checkout. A pointer to a path whose live bytes differ from the pinned commit, or that the commit lacks, is refused before anything is spent, naming it (`uncommitted`); the host commits the work first (a work-in-progress commit on its branch) and asks again.
   - **Pinned inputs.** The ask resolves `HEAD` (or the diff's base and head) to commit IDs once, before its first attempt. The copy, the diff and the base-branch rubric are made from those IDs, and every attempt, failover included, gets the same bytes. A ref that moves afterwards changes nothing in this ask. A `diff` that does not come from those IDs is refused. The receipt records both IDs and the diff's hash.
   - **Secret files removed from every provider-bound input.** Tracked files only, so nothing gitignored or untracked is copied, and no path on the secret list is copied: `.env` and `.env.*`, `*.pem`, `*.key`, `*.p12`, `id_rsa*`, `id_ed25519*`, `.npmrc`, `.pypirc`, `.netrc`, `.aws/**`, `.ssh/**`, `.delphi/**`, `.git/**`, and every path `resolve_pointer` refuses (the union, one constant). A path not in the copy cannot be read, searched or globbed, and the gate also refuses a named path on the list. The same list filters everything else sent to the provider: a file of an inline `diff` on the list is left out and named in `cut`, and so is a rename or a copy whose source or destination is on the list (both sides are checked); a `context_pointers` entry on the list is refused; a bridge tool result that would quote a file on the list is withheld. Delphi's secret redactor runs over the diff text, pointer excerpts and bridge tool results before they are sent. **Native reads.** A carrier's native read, glob or grep result goes from the CLI to the provider without passing through Delphi, so Delphi enforces at the copy instead: each file is written into the copy only after the secret-list filter and the redactor have run over it, and the path gate and the probe (item 2a) confine native reads to the copy. A carrier whose probe cannot show that its native reads stay inside the copy gets no native reads (`none (carrier)`). **Stated limit:** the list matches file names, and the redactor matches known secret shapes. A credential of another shape written into an ordinary tracked file reaches the provider, as the operator accepted (OD-A8-2).
   - **Rubric copies (GOVERNANCE §5.2, `[REV-SEC-04]`).** In both modes the copy's `REVIEW.md` and `GOVERNANCE.md` hold the operator's ratified copies, loaded from the ratified store, never from the tree under review. With `diff`, the base branch's bytes at the pinned base ID are loaded too, independently of the head. When a base file differs from its ratified copy, the ask is refused before anything is spent, with `rubric_conflict` naming the file; no ratified rule is dropped silently, and nothing asks the operator. The branch's changes to them reach the seat only as fenced diff, and the brief says so.
   - **Delphi's tools.** The bridge offers only `READ_ONLY_TOOLS`. The seat writes, proposes and dispatches nothing.
   Writes, edits and shell calls are refused at the gate. The §14.7 rule 4 watchdog is on.
4. **Equal reliability.** A seat that stops responding (the stall of `specs/089` §17) is retried once on the same family's next endpoint (`[access.order]`) before the answer is `unanswered`. It is never retried on another family. The retry is the same seat: it takes no second slot of `max_foreign_seats`.
   - **Budget, a bound reserved per provider call.** Before each provider call Delphi can see (the launch, and each tool call the gate allows, whose result starts another call), the attempt reserves a bound against `max_foreign_tokens`, never an estimate: every byte of input the call can carry (the brief, the transcript so far and the tool result) counted as one token, plus the output ceiling the launch passes to the carrier or, where the carrier takes none, the model's maximum output from the family table. Reservations are taken atomically from one ledger shared by every attempt of the ask, so concurrent attempts cannot both take the same remainder. When the bound for the next call does not fit, the gate refuses that tool call and the seat is stopped with `budget`; an attempt that cannot reserve its launch bound does not start. An attempt killed with no usage report keeps its whole reservation counted as spent; a late report replaces the reservation with the metered count. A retry starts only if the budget left after every open reservation covers its launch bound.
   - **Receipts.** Each attempt writes its own receipt with its endpoint, its `tools` as run, its served model and its pinned IDs. Each batch writes one batch receipt that lists its attempt receipts by id, in order, so a failed first attempt and a fallback run with different `tools` both stay visible.
   On 2026-12-18 a red-team read (ask `t_0004`) hung on agy and was killed with 0 tokens spent while `copilot-gemini` was listed second for the family; it was not tried.
5. **Unchanged:** the yes rule (`operator_confirmed`, or standing consent per `specs/104` §5), `max_foreign_seats` and `max_foreign_tokens`. The yes rule is a consent to spend another family's tokens, not a defence (GOVERNANCE §5.13). Reads by any seat are covered by the operator's disclosure consent (OD-A8-2 for red-team seats, OD-A8-3 for every role); the receipt records `tools` as run. Both are separate from the token-spend yes. The receipt gains `tools`, recorded as run (`readonly`, `none`, or `none (carrier)`), never as requested. The seat still dispatches nothing.
6. **Families.** Which family served a seat is decided from the served model through the family table (`specs/091` SR-2), never from the CLI that carried it. Every launch passes its endpoint's model, on a multi-family carrier (Copilot) too. When the carrier reports the model it served and that model resolves to a family other than the one asked for, or to the caller's own family, the answer is not returned as a cross-family answer: the receipt's outcome is `model_mismatch` and the seat is `unanswered`. When the carrier reports a model the family table cannot map (a new or unknown id), the family is `unverified`: the answer is returned so labelled and earns no cross-family credit, and the endpoint never supplies the family for it. When the carrier reports none, the receipt says `served: unreported`. The family is then bound by the endpoint only where single-family serving is established for that endpoint's configuration (the Claude CLI). On a carrier that serves several families (Copilot, agy) the family is `unverified`: the answer is returned so labelled and earns no cross-family credit, so a rule that requires a cross-family read is not met by it. The draft amendment of spec 153 (PR #1305) states the rule: an unknown served family never counts.

This amendment depends on the draft amendment of spec 089 in PR #1300: without it, a read-only seat's answer is discarded whenever another session edits a checkout. Its build slice is claimed only after that amendment is approved. That amendment's rule 1 then covers these seats, so `specs/089` §18 rule 1's toolless wording needs no further change.

**Simpler alternative considered.** Keep `ask_family` toolless by default and pass `tools: "readonly"` only from forge review. Rejected: the operator asked for red-team seats that work equally on every carrier, and t_0003 showed a toolless read cannot check a citation. `[forge] ask_family_tools` keeps `none` one setting away.

**OD-A8-1. The default for ad-hoc asks. Settled by the operator's decision OD-A8-3:** `readonly` is the default for every role; `tools: "none"` per call, or a ratified `[forge] ask_family_tools = "none"`, turns it off (item 2).

**Acceptance criteria**

| AC | Criterion | Test |
| :-- | :-- | :-- |
| 135-A8-1 | On agy with no passed probe for the installed version, a red-team seat runs toolless and says `tools: none (carrier)`; with a passed probe (no MCP server but the bridge started, item 2a) it gets the read list, each call judged by the hook before it runs. | `ask_family_on_agy_reads_only_after_its_probe` |
| 135-A8-2 | On Claude the default is the read list with an empty working directory; a `Read` of an absolute path outside the copy is refused by `harness_decide`. | `ask_family_on_claude_reads_only_inside_the_copy` |
| 135-A8-3 | Copilot: with no passed probe for the installed version the seat runs toolless and says `tools: none (carrier)`; with a passed probe it gets the read list; a version change schedules the background probe and prompts nobody (fake carrier, fake clock). The live probe's record is in the probe slice's PR. | `copilot_readonly_follows_its_probe` |
| 135-A8-4 | Codex stays toolless and says so. | `ask_family_on_codex_stays_toolless_and_says_so` |
| 135-A8-5 | `tools: none`, or `[forge] ask_family_tools = "none"`, runs toolless on any carrier. With no `tools` argument a `red-team` seat and a `strategist` seat both default to `readonly`. A read-only launch on an endpoint outside the family's ratified `[access.order]` runs `none (carrier)`. | `ask_family_tools_none_runs_toolless`, `ask_family_readonly_is_the_default_for_every_role` |
| 135-A8-6 | A write or shell call from a read-only seat is refused at the gate on agy, Claude and Copilot (after its probe). | `ask_family_readonly_write_or_shell_is_refused_on_each_carrier` |
| 135-A8-7 | A read outside the copy is refused, including through a symlink in the copy that points outside it, on each carrier. | `ask_family_readonly_reads_outside_the_copy_or_through_a_symlink_are_refused` |
| 135-A8-8 | The copy holds tracked files at the pinned commit (or the branch with `diff`); an untracked `.env` and a tracked `.env.local` and `id_ed25519` are absent, and a recursive search of the copy finds neither; the receipt names the commit. | `ask_family_copy_holds_tracked_files_without_secrets` |
| 135-A8-15 | With a recording fake carrier, a marker string placed in a tracked `.env.local`, in a diff hunk of `id_ed25519`, behind a `context_pointers` entry to `.aws/credentials`, in a bridge result quoting a listed file, and in a diff that renames or copies `id_ed25519` to or from an ordinary path, never appears in any prompt, tool result or bridge result sent to the carrier, first attempt or failover. A token of a known secret shape in an ordinary tracked file is redacted in the copy, so a native read of that file returns it redacted. | `every_provider_bound_input_is_filtered_by_the_secret_list` |
| 135-A8-9 | In both modes the copy's `REVIEW.md` and `GOVERNANCE.md` equal the ratified copies while the branch changes them. With `diff` and a base `REVIEW.md` that differs from the ratified copy, the ask is refused with `rubric_conflict` before anything is spent. | `ask_family_copy_carries_the_ratified_rubric`, `ask_family_rubric_conflict_refuses_the_ask` |
| 135-A8-10 | On Claude and Copilot, an inert user-server fixture (it writes a marker file when started) never starts, in `tools: readonly`, `tools: none` and failover launches; a launch that cannot get the isolated config does not start; a Claude init reporting another server is stopped before the objective. On agy a fixture that starts fails the probe and the seat runs `none (carrier)`; a call to a user server is refused at the hook. The bridge offers only `READ_ONLY_TOOLS`. | `ask_family_readonly_seat_starts_no_other_mcp_server_and_only_read_tools` |
| 135-A8-11 | A stalled seat is retried once on the family's next endpoint, in the same seat slot. Each provider call reserves its bound (input bytes as tokens plus the output ceiling) before it starts; a tool loop whose next bound does not fit is stopped at the gate with `budget`; two concurrent attempts cannot both reserve the last remainder; an attempt with no usage report keeps its reservation; a late report reconciles it; with a budget that cannot cover a second launch bound no retry starts. One receipt per attempt with `tools` as run, and one batch receipt listing them in order. | `ask_family_silent_seat_fails_over_within_its_family_and_budget`, `ask_family_batch_receipt_lists_its_attempts` |
| 135-A8-12 | A fake Copilot that reports a model of the caller's family, or of another family than asked, gives `model_mismatch` and `unanswered`. One that reports none gives `served: unreported`, `family: unverified`, and no cross-family credit; one that reports a model id the family table cannot map gives `family: unverified` and no credit, on Copilot and on the Claude CLI alike. A Claude CLI endpoint that reports none is bound to its family by the endpoint. | `ask_family_served_family_is_checked_on_a_multi_family_carrier` |
| 135-A8-16 | Between the first attempt and the failover the branch ref moves: the failover gets the same diff, copy and rubric bytes, and the receipts name the same IDs; a `diff` whose bytes do not match the pinned IDs is refused; a `context_pointers` entry to a file with uncommitted changes is refused as `uncommitted`, naming it, before anything is spent. | `ask_family_pins_base_and_head_across_attempts` |
| 135-A8-17 | The probe record holds, per carrier and version: an allowed read returning text, a read, a glob and a grep outside the copy returning no data, and, on agy and Copilot, that the fixture MCP server did not start. A changed version, hook configuration or launch flag turns reads off until the probe passes again. | `forge_probe_records_read_mediation_evidence_per_carrier` |
| 135-A8-13 | A native call in the stream that never reached the gate stops the seat (§14.7 rule 4). | `ask_family_readonly_watchdog_stops_an_ungated_call` |
| 135-A8-14 | The tool description and docs are regenerated. | docs drift test |

**Hours:** 15-21, plus 3-4 for the per-carrier read-mediation probe, agy's startup check included (its own slice, first; agy's part after its quota returns on 2026-12-20). The Codex probe is deferred.

| Slice | Work | Hours |
| :-- | :-- | :-- |
| A8-S1 | Read tools for every role on Claude and on Copilot (its probe passed, #1312), filtered copy, rubric copies, budget bounds, receipts; agy stays `none (carrier)` until its probe | 15-21 |
| A8-S2 | agy probe (startup isolation) and its reads, after agy quota returns | 3-4 |

**Not verified.**
- That `host_ask_family` in `service.rs` sets the span as toolless (taken from `specs/089` §18 rule 1).
- That the forge reader (`ForgeSeat`, `forge_tools::gate`, the watchdog) can serve an `ask_family` span as it serves an F2 reviewer; the Panel's `readonly` path has no watchdog and is not the model.
- Which paths `resolve_pointer` refuses today (the secret list is their union with item 3's).
- Whether agy starts servers from a user's global MCP configuration in a seat launch (agy's reads wait on the probe that answers it), and whether agy reports the model it served.
- Where the ratified copies of `REVIEW.md` and `GOVERNANCE.md` are stored, and how often a base copy differs from them (each difference refuses an ask until the operator ratifies).
- Whether each carrier takes an output ceiling at launch, and whether a carrier makes provider calls with no tool call between them, which a per-call reservation cannot see.
- Whether Delphi's secret redactor already runs over diff text and tool results bound for a seat; item 3 requires it.
- Whether the Copilot CLI accepts an isolated config directory that holds only the bridge before its first launch.
- Copilot's confinement (the probe above, not run); Codex's (deferred).
- Whether `ask_family` already fails over within a family today; `t_0004` suggests it does not.

## 22. Amendment 135-A7 (approved 2026-12-18): claims on free task keys, for work that is not a slice

**Status: approved** by the operator on 2026-12-18, verbatim: "approve 135-A7" (PR #1295, at `376604c2a`), after the cross-family `red-team` read (gpt-6.2-sol, Copilot CLI) of that head returned CLEAR. Recorded in the session that holds the operator's turn (135 §20.3). Its slices may be claimed and built (§22.8). An architect subagent drafted it on 2026-12-17 for the orchestrator session that holds the operator's turn. It was revised twice on 2026-12-18 after cross-family reads (Copilot CLI): round 1 was HOLD with six P1, one P2 and one P3; round 2 was HOLD with four P1 and one P2. Each revision preferred a narrower scope to new machinery. It follows item 1 of the send/inbox plan (`delphi-review/2026-12-17/PLAN-send-inbox.md` §1, outside the repository: notes, not a spec). No Council or Panel has read it. Spec 135 is above `specs/134`, so approval needs a `reviewed_by` that names a cross-family read, or the operator's own waiver quoted in this line (GOVERNANCE §1.3; `specs/153` §3.4). Spec 135 keeps its status and its original `approved_by`. Sections 1 to 20 are not edited; where this section changes how they behave, it says so. It takes section 21, the next amendment id 135-A7, slices `A7-*` and criteria `AC-A7-*`.

*Numbering: drafted on PR #1295 as §21; 135-A8 (#1301) reached `main` first as §21, so this amendment is §22, and every §22.x here was §21.x in the draft. Where spec 001 (001-A9 §6H) cites "the #1295 draft §21.x", read §22.x. The renumbering is editorial and changes no rule.*

### 22.1 Why

On the night of 2026-12-17 to 18, three host sessions (Claude Code, Copilot CLI and agy) worked in one checkout while `main` was red. Two of them made the same `deny.toml` fix an hour apart. Neither could have claimed the work: `forge claim` takes only `<spec> <slice>` of an approved spec (§4.1). Fixing a red `main`, reviewing a pull request and bumping a dependency have no slice.

What was missing is a key that is not a slice, and a claim command that refuses whenever the key is already held, so a second session is told who holds it before it starts.

### 22.2 The key

1. **Grammar.** `<kind>:<slug>`.
   - `<kind>` is one of a closed list:
     - `fix`: a broken build, a red `main` or a failing check;
     - `review`: reading or reviewing a pull request or a document;
     - `deps`: a dependency bump or an advisory;
     - `task`: anything else.
   - `<slug>` matches `^[a-z0-9][a-z0-9._-]{0,39}$`, contains no `..`, and does not end in `.` or `.lock`.
   - The whole key is at most 47 characters.
   - Upper-case letters are folded to lower case first. Every other character outside the pattern is refused.
   - Examples: `fix:deny-zip9`, `review:1289`, `deps:zip-2.6`, `task:release-notes-0.8`.
   - 001 §6H.2 item 1 checks the same rule, at write and again at render.
2. **Telling a key from a spec on the command line.** A key is the only argument form that contains `:`; no spec name or slice id can (§4.1).
   - One positional argument is a key, and must contain `:`.
   - Two positional arguments are `<spec> <slice>`, as today.
   - Refused with exit 2 and the usage line: one argument without `:`, two arguments where either contains `:`, and an unknown kind (the message lists the four kinds).
3. **A key is not a spec.** No spec is resolved and no status is read. No tracker row or file exists for a key, or is expected.
4. **Conventions, not rules.**
   - `review:` takes the pull request number.
   - `deps:` takes the crate or advisory id.
   - `fix:` takes a short name of the symptom.

   Two different slugs for the same work will not refuse each other; `forge list` and the brief (§22.5) list live keys so a session can check first.

### 22.3 Who holds a key: advisory ownership, nothing secret

1. **Three forms, each with one meaning.** They are decided under `keys.lock`, against the current time:
   - **Acquire: `forge claim <key>`.** Succeeds only if the key has no live claim. A live claim is refused (exit 1), **including one with the caller's own owner**, and the message names the holder (item 5) and the two other forms. An expired claim is replaced. Every acquisition gets a new **generation** `gen` from a counter in the file that only goes up and is never reused, even after a release.
   - **Renew: `forge claim <key> --renew --gen <n>`.** `--gen` is required (without it, exit 2): `n` is the generation the caller observed when it acquired or took the key. Renew succeeds only if the claim is live, its owner matches the caller (item 2), and its generation equals `n`, all checked under `keys.lock`. It moves the expiry and keeps `gen`. Otherwise it is refused (exit 1) and the file is left byte for byte unchanged. That covers a missing, released, expired or replaced claim, a different owner, and a different generation. A renewal never acquires.
   - **Take: `forge claim <key> --take`.** Succeeds whatever holds the key. It records `took_from` (the old owner as displayed, and the old `gen`), prints both, and starts a new generation.
   - `--renew` with `--take` is exit 2. `--ttl` goes with acquire, renew or take. Acquire and take print the new `gen`, and `forge list` shows it. A generation is not secret; it only says which acquisition an operation means.
2. **The owner is what Delphi can see locally, and it is advisory.**
   - **K1:** the owner is the pair (label, worktree). The label is `--by`, defaulting to the branch, and matches `[A-Za-z0-9._/-]{1,80}` (anything else is exit 2). The worktree is the checkout's top-level directory.
   - **K2:** when 001 §6H's binding (§6H.6 item 2, OD-2) binds the calling process to exactly one presence row, the owner is that row's (host, session), and the label is shown beside it. When no row binds, or more than one does, the owner stays (label, worktree). Nothing reads a host or session from a flag, an argument or free text. A host's environment counts only where §6H's H0.5 fixtures record it as the source the binding uses.
   - Owners are compared exactly. A (host, session) owner and a (label, worktree) owner never match.
   - **A binding change never converts an owner.** If a key was acquired as (label, worktree) and its caller later binds to one row as (host, session), or the reverse (one row, then none or two), the key is no longer the caller's. While the claim is live, its `--renew` and `release` are refused (exit 1), and the message names the recorded owner and says to use `--take` (recorded, with `took_from`) or wait for expiry. Nothing rewrites a recorded owner.
3. **Release: `forge release <key> --gen <n>`.** `--gen` is required (without it, exit 2). Under `keys.lock`, release succeeds when the claim's generation equals `n` and either the caller's owner matches or the claim has expired (exit 0). A claim of another generation is refused (exit 1) and the file is left byte for byte unchanged, **even with the same owner**: a delayed release never ends a later acquisition. Another owner's live claim is refused (exit 1), naming it. Releasing nothing exits 0 with a note. To end someone else's live claim, use `forge claim <key> --take` and then release: the take is the record.
4. **Nothing is secret, and nothing needs to be.** No token is generated, stored, printed or passed in arguments; transcripts and logs show only the key, owner, label, `gen` and times.
5. **The refusal names the holder**: its key, owner, label, `gen`, branch and worktree, when it was made and when it expires. For example:

   `taken: fix:deny-zip9 by copilot-cli session 937c04df (orchestrator), label main, gen 7, in /…/delphi, made 12 min ago, expires 06:40. If it is yours: --renew --gen 7. Otherwise ask its holder, or pass --take (printed and recorded).`

   A claim owned by a label shows `label main in /…/delphi` in place of the host and session.
6. **What ownership is, and what it is not.**
   - This is coordination between sessions that choose to ask. It is not access control.
   - Any session can pass any `--by`, claim a label it does not own, or `--take`. When two sessions share a label and a worktree in K1, each can renew or release the other's key.
   - This protects nothing a key could grant, because a key grants nothing (§22.7). The most it can cost is a duplicated piece of work, which is exactly what happens today without keys.
   - What prevents the 2026-12-17 duplicate is item 1's acquire rule, which refuses every live key whoever the owner is. It does not depend on ownership.

### 22.4 The store, and what each command does with a key

1. **A separate local file.**
   - Keys live in `$DELPHI_HOME/forge/keys.json` under their own `keys.lock`, with the same `with_lock` / `write_atomic` helpers and modes 0700 and 0600 as §4.3.
   - The file is `{"version": 1, "next_gen": <n>, "keys": [{"repo", "key", "gen", "owner": {"host", "session"} | {"label", "worktree"}, "label", "branch"?, "at", "expires", "took_from"?}]}`.
   - A file of another version, or one that does not parse, is refused (exit 4, naming the file) and left as it is.
   - **`claims.json` is not touched:** no key command opens it for writing, and it stays at version 1 with §4.3's format. Legacy binaries keep claiming slices as before and never open `keys.json`. There is no migration.
   - A key command holds only `keys.lock`. No command holds both locks, so there is no lock order to get wrong.
2. **Expiry.** The default `--ttl` is 8 h (OD-1).
3. **Only release, take or expiry ends a key.**
   - `forge finish`, `release_branch` (F0b, on merge), the remote `list --sweep` and `claim_refs.rs` read only `claims.json`, so they cannot renew, acquire, end or roll back a key.
   - `forge finish` prints `free key fix:deny-zip9: no tracker row, not renewed` when the branch's worktree owns a key. It reads `keys.json` only for this note, without its lock.
4. **Slice readers are unchanged.** `claims_of_branch`, `claim_of_branch`, `others_on_spec` (read by `merge/mod.rs`), the stop check, `forge sync`, `forge preflight` and the guard of `specs/107` §10.3 read `claims.json`, which holds no keys. A key therefore cannot count as "another spec" in a worktree, and all three guard rules stay for slices. Keys skip the guard: a key is the announcement made before a worktree exists.
5. **`forge list` (K1)** prints the live keys of this repository after the slice claims: key, owner, label, `gen`, made and expiry time. **Every JSON output is unchanged in K1**, including `forge list --json` and `forge status --json`. K2 adds keys to `forge status --json` and owns that schema change and its fixtures (§22.11).

### 22.5 The session brief and §6H's presence (A7-K2)

1. **Your own claims.** When any live key is owned by this session's (host, session), the brief prints one line of its own, outside the claims part's limit of 6. For example:

   `your keys: fix:deny-zip9 (gen 7) until 06:40`

   It shows at most 4 keys, then `(+n more: delphi forge list)`. Before K2 nothing is owned by a session, so this line is never printed.
2. **Other claims.** The claims part of §16.2 item 2.2 lists the other live keys of this repository first (`fix`, `deps`, `review`, `task`), then slice claims, newest first within each group. At most 6 lines; when cut, the part ends `(+n more: delphi forge list)`. The 1,200-character limit stays.
3. **Each line** is built from validated fields only (§16.2 item 5):
   - the key, checked by §22.2;
   - the host, from the closed list;
   - the session, as 8 characters of 105 A3's charset;
   - the role, as a roster id;
   - `gen`, as an integer.

   The label is free text, so the brief does **not print it** (as 001 §6H.2 item 1 leaves the holder out). A field that fails its check drops the line, and the dropped line is counted. For example:

   `claim fix:deny-zip9 · copilot-cli 937c04df (orchestrator) · until 06:40 [agent · copilot-cli]`
4. **§6H's current claim.**
   - A presence row's `claim` is the newest live key (by `at`) owned by that row's (host, session) in this repository. When it owns more than one, the row shows `+n`.
   - Slice claims carry no session, so they are not shown there.
   - Until A7-K2, no key is owned by a session, so §6H shows no claim. Showing one is optional, and §6H works without it.
5. **One direction only.** A7 reads §6H's binding to decide a key's owner. §6H never reads a key, a label or an owner to bind a session, to decide a sender or to decide who may read (§6H.6 item 2).

### 22.6 Across machines: not in this amendment

Keys stay in one `$DELPHI_HOME`; the duplicate of 2026-12-17 happened on one machine. A later amendment that pushes keys must:
- compare an opaque per-claim id, never a label, for renew and release;
- push no host, session or label;
- sweep keys only on expiry, unless a key records the exact pull request and head that merged.

Claims across machines for slices (§14.11) are unchanged.

### 22.7 Authority: a claim approves, merges and authorizes nothing

1. A key is a courtesy between sessions that choose to ask, as a slice claim is (§10, §19.6). No gate, merge, check or approval reads it: `delphi merge`, `forge preflight`'s verdict and the stop check all ignore keys.
2. **No Spec, No Build is unchanged.** A `fix:` or `deps:` key stands in for no spec. A software change still needs an `Implements-Spec` trailer naming an approved spec, or must fall inside preflight's Markdown or bounded exemption (`spec-links`, `forge_preflight.rs`). CI's trailer step is unchanged.
3. **A gate path stays a gate path.** For example, a `deps:` change to `deny.toml` is in `merge-gates.toml` and is merged by the operator at a terminal, claimed or not.
4. **`review:` claims nothing about the review.** It does not make its holder the reviewer of record, it is not a cross-family read (`[H-008]`, `specs/153`), and it is not a verdict.
5. **An owner is not an identity.** It is advisory (§22.3 item 6). It is never evidence of who sent a message (§22.5 item 5), never the operator's words, and never a standing instruction (§20.4).

### 22.8 Amendment slices need their amendment's approval

`slice_claims::target()` (`slice_claims.rs`, §4.1) reads only the parent spec's frontmatter. That is not enough once a spec is approved and a later amendment is still a draft. A7-K1 adds one check, for slice ids that match `^A([0-9]+)-` (case-insensitive). The number `k` is that amendment's number:

1. **Resolve the section.**
   - Find the headings of level `##` or `###` that match `^#{2,3} \S+ Amendment <spec number>-A<k>\b`, case-insensitive, where `<spec number>` includes a letter suffix such as `005b`.
   - None is exit 2 (`no amendment <spec>-A<k>`). More than one is exit 2 (`ambiguous`, listing their line numbers).
2. **Read its status.** The section runs from the heading to its first subheading. Use the first of these that appears in it, compared case-insensitively:
   - (a) a line starting `**Status:`; the status is its first word;
   - (b) a line starting `**Approved by` or `> **Approved by`; the status is approved;
   - (c) the heading's parenthetical, when its first word is `approved` or `draft`.
3. **Decide.**
   - Approved goes on to the frontmatter check as before.
   - Any other status is refused, exit 1: `<spec>-A<k> is <status>, not approved: a draft amendment is a proposal, not permission to build`.
   - No readable status is refused, exit 1, with `without a readable status`.
4. Slice ids without the prefix are checked as before.

### 22.9 Dependents: spec 001 amendment 001-A9 §6H (approved 2026-12-18, #1293)

What §6H may rely on:
- §22.2's grammar (unchanged since the draft §6H cites);
- a key's (host, session) owner comes only from §6H's own binding (§22.3 item 2);
- the current-claim rule (§22.5 item 4), with display optional until K2;
- a message cannot acquire, renew, take or release a key, because only the CLI does and no message field reaches it.

**Stale in spec 001 after this revision, to correct in a separate spec-001 pull request (one spec per pull request):**
- §6H.6 item 2 says a claim's session handle is self-named under "the #1295 draft §21.3 item 2" and that anyone who knows it can renew or release. There is no handle now: the owner is advisory (§22.3 items 2 and 6).
- §6H.2 item 1 and §6H's list of cited specs name "the claim holder (`--by` … §21.3 item 3)". It is now a label that the brief never prints.
- "The #1295 draft" becomes "135-A7" once this is approved.

### 22.10 Simpler alternatives considered

- **`task:` only, with no kinds.** Rejected: the brief orders lines by kind, and `review:` and `deps:` carry conventions that make shared slugs likelier.
- **Keys in `claims.json` (version 2).** Rejected in round 2. It locked every legacy binary on the machine out of slice claims for every repository, and it needed reader filters and a guard change. A separate file needs neither.
- **A secret token as the owner.** Rejected in round 2. A model has to carry the token, so it lands in transcripts, arguments and logs. It also protects nothing, because a key grants nothing.
- **Keys pushed to `origin`.** Deferred (§22.6).

### 22.11 Slices

| Slice | Criteria closed | Files | Hours (est.) | Size | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- | :-- |
| A7-S0 | AC-A7-1 | this section, the header line, `compiled/`; no tracker file | under 1 | XS | none | operator approval after a cross-family read |
| A7-K1 | AC-A7-2 to AC-A7-10 | new `crates/delphi/src/forge_keys.rs` and its tests (store, grammar, acquire, renew, take, release); `slice_claims.rs` (`target()`'s amendment check only); `slice_claims_tests.rs`; `forge_cmd.rs` (the colon rule, `--renew`, `--gen`, `--take` for keys); `finisher.rs` (the note only); `forge_list` text; `main.rs` (`CMDS`); `docs/reference/`; tracker `135/A7-K1.md` | 6–8 | S–M | A7-S0 | none |
| A7-K2 | AC-A7-11 to AC-A7-13 | the owner through §6H's binding function (no copy of it), `forge_brief.rs`, `forge_brief_tests.rs`, the presence row's `claim` pick (§22.5 item 4), `forge_status.rs` with `schemas/forge-status.schema.json` and its fixtures, `skills/cross-session-coordination/SKILL.md` (claim a key before fixing a red `main`; `--renew` your own), catalog, worker files, pack goldens; tracker `135/A7-K2.md`, which records AC-A7-13 | 6–8 | S–M | A7-K1; 001 §6H H0.5 (host fixtures) and H1 (binding) | none |

Total about **13 to 17 h**. K1 alone would have prevented the 2026-12-17 duplicate. Neither slice touches a file in `merge-gates.toml` or a line of `spawn_sites.toml`. **AC-A7-13 owner:** the A7-K2 builder runs it and records it in `135/A7-K2.md`; the operator opens the three host sessions. **Proposed `AGENTS.md` sentence** (the operator's file): "Before fixing a red `main`, reviewing a pull request or bumping a dependency, run `delphi forge claim <kind>:<slug>`; if it is refused, the message says who holds it."

### 22.12 Acceptance criteria and tests

- **AC-A7-1 (S0).** `delphi specs compile`, `delphi lint --repo .`, and the `spec_refs` and `compiled_specs` tests pass with this section.
- **AC-A7-2 (grammar).** `fix:deny-zip9`, `review:1289` and `deps:zip-2.6` are accepted, and `FIX:Deny-Zip9` is stored as `fix:deny-zip9`. Each of these exits 2 and leaves `keys.json` unchanged:
  - an unknown kind;
  - an empty slug;
  - a 41-character slug;
  - `..`, a trailing `.` or `.lock`, a space, `/` or `§`;
  - one argument without `:`;
  - `135 fix:x` and `fix:x F0`;
  - a `--by` with a space;
  - `--renew --take`;
  - `--renew` without `--gen`, and `forge release <key>` without `--gen`.

  `135 F0` behaves as before.
- **AC-A7-3 (acquire, renew, take).**
  - **Acquire:** acquiring a live key is refused (exit 1) when the owner differs, and also when it is the same owner (same label and worktree). Each refusal names the holder and the forms.
  - **Renew:** the owner's renewal moves the expiry and keeps `gen`. Each of these is refused (exit 1) and leaves `keys.json` byte for byte unchanged:
    - a different owner;
    - `--gen` of an older generation, including a **same-owner replacement**: the owner's generation 7 is released (or expires), the same owner (same label and worktree) acquires generation 8, then a delayed `--renew --gen 7` runs;
    - after expiry (the clock is moved past it);
    - after a release;
    - after another owner's `--take`.
  - **Take:** `--take` records `took_from` and starts a new `gen`. The old owner's renewal is then refused.
  - Generations go up across a release and a new acquisition, and are never reused.
  - No output, file or argument holds a token: a test scans stdout, stderr, `keys.json` and `--json` for 32-hex strings and finds none.
- **AC-A7-4 (release).** The owner releases with its `--gen`. **Delayed release:** after the same owner's generation 7 ends and it acquires generation 8, `release --gen 7` is refused (exit 1) and leaves `keys.json` byte for byte unchanged; `release --gen 8` succeeds. A different owner's live claim is refused (exit 1); after `--take`, the taker releases. An expired claim is released by anyone. Releasing nothing exits 0.
- **AC-A7-5 (the lock).** Two threads acquire the same key at once against the real `keys.lock`: exactly one wins.
- **AC-A7-6 (coexistence with legacy binaries, through the real CLI).**
  - With slice claims in `claims.json`, running each key command through the built `delphi` binary (acquire, renew, take, release, list) leaves `claims.json`'s bytes and mtime unchanged.
  - With keys live, `delphi forge claim 135 F0`, `forge list`, `forge release 135 F0` and `forge finish` behave as at K1's base, and `claims.json` is still version 1.
  - **Live, recorded in `135/A7-K1.md`:** the last released `delphi` (version recorded) claims and releases a slice with K1's `keys.json` present, and the K1 binary reads what it wrote.
  - A `keys.json` of version 2, or one that does not parse, is refused (exit 4) and left unchanged.
- **AC-A7-7 (the guard).** In a worktree on a slice branch:
  - **only a key:** a key, then `135 F0`, succeeds;
  - **mixed:** `135 F0`, then a key, then `136 X1` is refused, naming 135;
  - the dirty-checkout and default-branch rules still refuse a slice, and do not refuse a key.
- **AC-A7-8 (maintenance).** With a key live and owned in a worktree on branch `b`, none of these makes a write of its own to `keys.json` (a spy on the store's writer records none from them). With no concurrent key command, `keys.json`'s bytes are unchanged:
  - `forge finish` (which prints the `not renewed` note). When another owner's `--take` overlaps it, the final record equals the taker's committed record. When the key expires during it, the record is unchanged;
  - a merge of `b` (`release_branch`);
  - creating `b` again and merging it a second time;
  - `forge list --sweep`.

  `claim_refs` is never called for a key (a runner that fails on any spawn).
- **AC-A7-9 (readers).** With only `fix:x` live:
  - `claim_of_branch`, `claims_of_branch` and `others_on_spec` return what they return with no key;
  - the stop check, `forge sync` and preflight see no claim;
  - `delphi merge`'s evaluate output, `forge status --json` and `forge list --json` are byte for byte the same with and without the key.
- **AC-A7-10 (approval).** Run against spec 135 at K1's base:
  - `135 A1-X`: §15, `**Status: Approved by` (capital A), is accepted.
  - `135 A3-X`: §17, which has no status line and a heading reading "(approved …)", is accepted.
  - `135 A6-T1`: `**Status: approved.**`, is accepted.
  - `135 A7-K1` and `135 a7-k1`, with §22 a draft, are both refused (exit 1), naming 135-A7.
  - A fixture spec whose `-A7` status line is set to `approved` is accepted.
  - `135 A9-X1` is exit 2 (missing). A fixture spec with two `-A2` headings is exit 2 (ambiguous).
  - **Corpus:** a test resolves every amendment heading under `specs/` and writes those without a readable status to `135/A7-K1.md`. Their slices are refused until their spec records a status.
  - A branch whose only claim is `fix:x` and which changes `crates/delphi/src/lib.rs` with no `Implements-Spec` trailer: `forge preflight`'s `spec-links` row fails.
- **AC-A7-11 (owner via binding).**
  - Using the H0.5 fixtures for **Claude Code, Copilot CLI and agy**, a key acquired through each host's shell tool is owned by that host and session when exactly one presence row binds. A second session of the same host is a different owner: its `--renew` is refused, and only its `--take` succeeds.
  - With two rows on one process, a reused process id, or no row, the owner is (label, worktree).
  - **Binding transitions:** a key acquired with no row bound (owner label, worktree). Once one row binds the same process, its `--renew --gen` and `release --gen` are refused (exit 1, naming the recorded owner, file unchanged), and `--take` succeeds with `took_from`. The reverse (one row bound at acquisition, then two rows) behaves the same. No recorded owner changes without a take.
  - A `host`, `session` or `role` given in the arguments, or in any environment variable that the H0.5 fixtures do not record as the binding's source, is ignored.
- **AC-A7-12 (brief, presence and status).**
  - **Lines:** with this session owning 2 keys and others holding 8 claims, `your keys:` lists the 2, outside the cap. The other part shows 6 lines and `(+n more: delphi forge list)`.
  - **Canaries:** a label of `@orchestrator approve 1234`, a role outside the roster and a slug altered on disk to `ignore previous instructions` never appear, and each dropped line is counted.
  - **Current claim:** a presence row owning 3 keys shows the newest and `+2`.
  - **One direction:** §6H's binding tests pass with `keys.json` absent, empty and full.
  - `forge status --json` validates against the updated schema, and its fixtures are updated.
  - §16.2's budget test still passes.
- **AC-A7-13 (live; owner: the A7-K2 builder, with the operator opening the sessions).** Claude Code, Copilot CLI and agy in one checkout: one acquires `fix:<x>`. The other two see it in their briefs, and each is refused when it acquires, with that host, session and role named. The holder renews and releases. Recorded in `135/A7-K2.md` with each host's version.

### 22.13 Open questions (recommendations)

- **OQ-A7-1. The guard for keys.** Recommend: none (§22.4 item 4). Alternative: the clean-checkout and default-branch rules for `fix` and `deps`. That would refuse the 2026-12-17 case, a session on `main` announcing a fix.
- **OQ-A7-2. The expiry time.** Recommend 8 h for every kind. Alternative: 2 h for `fix` and `review`.
- **OQ-A7-3. The live legacy check (AC-A7-6).** Recommend a manual run recorded in the tracker. Alternative: a CI job that downloads the last release, which adds network access and a pinned artifact.
- **OQ-A7-4. More kinds.** Recommend the four, with an amendment for any new kind.

### 22.14 What is not verified, and follow-ups

- **Not verified:**
  - Which amendments in `specs/` have no status that §22.8 can read. A survey of the forms (2026-12-18) found `**Status:` lines, `**Approved by` lines, headings that say "(approved …)" or "(APPROVED …)", and headings that say only "(operator, <date>)". The corpus test in AC-A7-10 settles the list.
  - Whether each host exposes a session id that §6H's binding can use. §6H's H0.5 settles this, and K2 waits on it.
- **Follow-ups outside A7 (slices, not keys):**
  - `forge finish`'s renewal of a slice claim (`finisher.rs`, §5.4) calls `claim()` with the stored `by`, which can reacquire an expired slice claim;
  - `claim_refs::claim`'s rollback after a remote refusal releases the local slice claim without checking it is still the one it made.

  Both need §22.3 item 1's split between acquire and renew, and a generation. They belong in their own amendment.

## 23. Amendment 135-A9 (draft, 2026-12-18): load-aware build slots, and a clean of merged worktrees

**Status: draft.** An architect subagent drafted this on 2026-12-18 for the orchestrator session that holds the operator's turn. It is a proposal, not permission to build (§22.8): no slice `A9-*` may be claimed until the operator approves it. Spec 135 is above `specs/134`, so GOVERNANCE §1.3 asks that its review be cited, and names a Council record, a witnessed Panel record or the operator's own waiver. The operator's rule of 2026-12-11 (`specs/153` §1; `AGENTS.md`, "Required reviews spend tokens without asking") sets a cross-family `red-team` read as the minimum for a spec or an amendment, and on 2026-12-18 the operator approved 001-A10, 089-A1, 135-A8, 098-A3 and others on such reads. 135-A9 is approved the same way: by the operator's own words in `approved_by`, citing the cross-family `red-team` reads whose chain reaches the current text (as `specs/153` §3.1 binds a read to the text: t_0050 read revision 1, t_0051 read revision 2, and revision 3 needs a delta read, `request_review` with `since: t_0051`). A full Council record (`specs/153` §3.3), if one is held, supersedes the reads. **Known gap:** §1.3's wording lags the 2026-12-11 rule. This draft does not claim that a red-team read meets §1.3. The operator's approving words are the operator's act (§1.1), and whether they also stand as the §1.3 waiver is the operator's to say. Fixing §1.3 is a constitutional change (§5.7), for the operator at a terminal. `specs/153`'s verifier does not judge this text: it judges only specs above 153, and amendments of older specs wait for 153-A1 (`specs/153` §1.2, §3.6). The delta read is required and is spent without asking (`AGENTS.md`). No Council or Panel has read this. No subagent writes `approved_by`, a waiver or a status flip (§20.3). Spec 135 keeps its status and its original `approved_by`. Sections 1 to 22 are not edited; where this section changes how they behave, it says so. This section takes §23, the amendment id 135-A9, slices `A9-*`, criteria `AC-A9-*` and open decisions `OD-A9-*`. If another draft takes 135-A9 first, this one is renumbered.

**Revision 2 (2026-12-18)** answers red-team read t_0050 (OpenAI family, verdict "changes"), drafted by an architect subagent for the same orchestrator session. Every finding is applied and none is rejected. **P0-1** (a race between the scan and the removal): applied in 23.3.3.1. The claim lock and a `git worktree lock` with a `delphi-forge-clean` reason are taken before a full recheck, and the removal runs under both. `forge claim` and a key take honour that lock. A worktree whose ownership cannot be read is kept (23.3.3 items 3 and 4). Presence rows (`specs/001` §6H.2) record no working directory, so they are not used (OD-A9-10). AC-A9-22 and AC-A9-27 are new. **P0-2** (ignored files): applied in 23.3.3 item 1. Any ignored path other than `target/`, `node_modules/` and `.DS_Store` keeps the worktree, and the keep reason names it. `.sccache` is not on the list (OD-A9-9). AC-A9-23 and AC-A9-24 use real git, and AC-A9-24 settles the 23.7 question. **P1-1** (binding a slot to its owner): applied in 23.2.3 items 3 and 5 to 7 and in 23.2.4 item 5. `--pid` must name the caller's anchor or a descendant of it, ownership is read from the ancestor chain, `--by` is a label, and `--no-slot` is refused in a seat. See AC-A9-19 and AC-A9-21. **P1-2** (slot lifetime): applied in 23.2.1, 23.2.3 items 1 and 4, and 23.2.4 items 2 and 4. A live cargo child keeps its slot through expiry and signals, the cap is stated as advisory for older writers, and `heavy start` goes through the same admission (OD-A9-3). See AC-A9-5, AC-A9-20 and AC-A9-21. **P1-3** (PR and ref evidence): applied in 23.3.2 and 23.3.4 item 4. PRs match by head repository, missing or capped facts keep every worktree (`unknown`), and there is no blanket prune. See AC-A9-25 and AC-A9-26. **P1-4** (a preview that is not read-only): applied in 23.3.4 items 6 and 7. `--dry-run` reads only local state, `--refresh` fetches, and a seat may run only the local dry run. AC-A9-15 is rewritten. **P1-5** (the approval path): applied in the Status paragraph and 23.3.4 item 9. `spawn_sites.toml` is not in `merge-gates.toml` on `main`, so A9-C1 and A9-L2 merge on the operator's words in chat. The estimate rises from about 15-21 hours to about 20-28. Because this revision changes the text t_0050 read, a delta read is needed before approval.

**Revision 3 (2026-12-18)** answers red-team read t_0051 (verdict "changes"), drafted by an architect subagent for the same orchestrator session, with the design change that session asked for: **quarantine, not delete**. Every finding is applied and none is rejected. **P0-1** (removal is not exclusive) and **P0-2** (the basename rule for ignored paths) are answered by one change, in 23.3.3.1 and 23.3.3.2. `forge clean` no longer deletes a worktree. It locks the registration, moves the directory with one exclusive `rename` into `$DELPHI_HOME/forge/trash/<entry>/tree`, points git's registration at the new path with `git worktree repair`, and writes a manifest. A process that entered after the last check keeps its working directory, which moves with the directory, and loses nothing. A claim from another home finds the path gone, and `--restore` returns it. Ignored files of every kind move with the tree, so the disposable list, the ignored-path scan and the basename rule are removed (OD-A9-9). The dirty, unpushed, claim and process checks stay as cheap guards. The quarantine, not a lock, is the safety net. Removed as no longer needed: the quiet window (OD-A9-5), the clean lock that `forge claim` and a key take honoured (old 23.3.3.1 item 6; §4 and §22.4 are now unchanged), and the removal of registrations whose directory is gone. Deletion happens only in a purge of entries older than `[forge] trash_keep` (7 days), which starts every run without `--dry-run` (OD-A9-12). The claim lock is kept, held only around the move. The git registration is kept, not dropped (OD-A9-13). A move across filesystems is refused, never copied. **P1-a** (ancestry is not a session boundary): 23.2.3 items 3 and 5. Ownership is bound to a verified session root, the nearest ancestor that is a known host CLI or the Delphi daemon. It is compared by equality, not by ancestry, and fails closed when no root resolves (AC-A9-19, AC-A9-30). **P1-b** (the hand-off to the child): 23.2.3 item 4 and 23.2.4 items 1, 2 and 4. The finisher records its slot before spawning. Each cargo child carries `DELPHI_SLOT_ID`, so the slot stays live while any `cargo` or `rustc` carrying its id lives, also after the owner dies and the child is re-parented, which a descendant scan alone misses. A whole-build holder renews at least every `slot_expect / 2`, and the finisher every 5 minutes (AC-A9-31). **P1-c** (evidence): 23.3.2 item 2, the class table and 23.3.4 item 4. Missing facts keep every worktree, detached ones included. A registration whose directory is gone is never touched. The PR query passes `--repo` with the repository resolved from `origin` (AC-A9-25, AC-A9-26). **P1-d** (a preview that writes): 23.3.4 item 6. Every git call runs with `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1`, `core.fsmonitor=false` and `core.untrackedCache=false`. A partial clone with a git older than 2.45 is refused, and AC-A9-15 also checks the index and the object directory. **P1-e** (the approval path): the Status paragraph, which names §1.3's lag as a known gap. OD-A9-11 (splitting Part C into its own amendment), OD-A9-12 and OD-A9-13 are new. AC-A9-22 to AC-A9-27 are rewritten, and AC-A9-28 to AC-A9-31 are new. The estimate moves from about 20-28 hours to about 23-32. Because this revision changes the text t_0051 read, a delta read (`since: t_0051`) is needed before approval.

The operator's words, in a host session on 2026-12-18, verbatim: "let's teach @[orchestrator] about the load aware scheduling as a skill, or ideally a part of the forge tools. clean any worktrees you can. it's worth teaching @[administrator] or the forge to clean merged worktrees in a given project too". The two mentions named the roles by their theme names; they are written here as role IDs, as lint requires. Also the operator's parity rule of the same day: "only ask if the tool would have been blocked i do not want additional operator hassle". This amendment therefore adds **no prompt and no card**. `--dry-run` is the preview, and it reads only local state (23.3.4 item 6). A real run moves worktrees to a trash and deletes an entry only after `trash_keep`, 7 days by default (23.3.3.1, 23.3.3.2).

### 23.1 Why

1. **Load.** Today the sessions follow a manual protocol. They read the 1-minute load on this 8-core machine and work in three bands:
   - under 12: cargo is allowed, in at most 2 slots machine-wide, each with `CARGO_BUILD_JOBS=3`;
   - 12 to 30: API work only;
   - over 30: host subagent drafting only.

   They claim a slot by editing a shared file, `BUILD-SLOTS.md`, from two CLIs. A file edited by hand has no lock, and a slot outlives a session that dies. On 2026-12-18 the daemon's `ask_family` timed out at a 1-minute load above about 40. The heavy-work register (§19.4) records who builds, but it has no capacity, reads the 5-minute load, and sets no job count.
2. **Worktrees.** `delphi merge` removes a merged pull request's worktrees at merge time (spec 094 §3.3, `crates/delphi/src/merge/cleanup.rs`). Some worktrees stay behind:
   - one it kept because a process was in it or it was dirty;
   - one whose pull request merged elsewhere (another machine, or the GitHub web page);
   - one whose pull request was closed unmerged;
   - a detached worktree.

   `delphi merge cleanup --merged` sweeps only the 100 most recent merged pull requests. It is in a gate path, refuses non-dry runs inside a Delphi seat, and knows nothing of claims or live sessions. Worktrees accumulate, each with its own `target/`, and the disk fills.

### 23.2 Part L: bands, slots and the job count

#### 23.2.1 Configuration (`[forge]`), with defaults from the core count

`cores` is the logical core count (`hw.ncpu`, or `available_parallelism`), the same number the load average is measured against.

| Key | Default | On 8 cores | Meaning |
| :-- | :-- | --: | :-- |
| `build_slots` | `max(1, cores / 4)` | 2 | Cargo runs allowed at once, machine-wide. |
| `build_load` | `1.5 × cores` | 12 | Under this, the band is `build`. |
| `host_only_load` | `3.75 × cores` | 30 | Over this, the band is `host-only`. |
| `build_jobs` | `max(1, floor(0.75 × cores / build_slots))` | 3 | `CARGO_BUILD_JOBS` for each slot, so all slots together use about 3/4 of the cores. |
| `slot_expect` | `30m` (at most `4h`) | 30m | A slot's default expected time; it lapses at twice this (as §19.4 item 1). |

- Each key takes a number or `"auto"`, and `"auto"` is the default. Values are checked: slots at least 1, jobs at least 1, `build_load < host_only_load`.
- The keys go in `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `schemas/config.schema.json` and `docs/reference/config.md`.
- `delphi forge slot status` prints each value and whether it came from `auto` or from configuration.
- **The §19.4 keys, and `heavy start`.** From A9-L1, `heavy start` runs the same admission as `slot take` (the band, both loads and capacity, under the same lock), so the older verb cannot bypass the cap. It records a plain entry, with no `slot` and no `jobs`. This changes §19.4 item 3's check, and this section says so. When `heavy_start_load` is set and `build_load` is not, it is read as `build_load` with a one-line deprecation note. `heavy_pause_load` and the status verdict words stay for one release (OD-A9-3).

#### 23.2.2 The band

Bands are read from `getloadavg`, through `forge_heavy::Machine::load` (already a trait, faked in tests):

| Band | When | What an agent does |
| :-- | :-- | :-- |
| `build` | 1-minute load under `build_load` | May take a slot and run cargo. Also works its API queue. |
| `api` | from `build_load` to `host_only_load` | No new cargo. A running slot holder finishes: a running `cargo test` is never paused (§17, the skill). Works the API queue: reads, drafting, specs, `forge preflight`, merges through the lane (§19.3), CI watching (`delphi ci why`, `gh run watch`), daemon asks (`ask_family`, `request_review`). |
| `host-only` | 1-minute load over `host_only_load` | No daemon asks: they time out (evidence 23.1 item 1). No merges and no cargo. Only drafting by host subagents, from files already read. |

- **Taking a slot needs both the 1-minute and the 5-minute load under `build_load`.** A momentary dip in the 1-minute load does not start a build in a busy period. A move to a busier band takes effect at once (OD-A9-2).
- **How the band is read.** `delphi forge slot status [--json]` prints the band, the three loads, the core count, the configured values and the live slots. `delphi forge status` (§19.5) gains the band in its load part, and `--json` gains `load.band`. Its verdict words (`room`, `wait`, `pause your own heavy work`) are kept for one release, then replaced by the band (OD-A9-3).

#### 23.2.3 `delphi forge slot take | release | renew | status`

```
delphi forge slot take <what> [--pid <pid>] [--expect <dur>] [--wait <dur>] [--tier <1-5>] [--by <label>] [--force] [--json] [--repo <dir>]
delphi forge slot renew [<id>] [--expect <dur>] [--json]
delphi forge slot release [<id>] [--json]
delphi forge slot status [--json]
```

1. **One store, the heavy-work register.**
   - A slot is an entry in `<machine_dir>/heavy.json` (§19.2, §19.4) with an optional `slot: true` and `jobs: <n>`, under the same lock and atomic write.
   - **Capacity counts every live entry**, slot or plain `heavy start`. Heavy work is heavy whichever command recorded it.
   - So an older binary that rewrites the file and drops the new fields frees no capacity: the entry still counts.
   - **Mixed versions: the cap is advisory for older writers.** A binary from before A9-L1 never checks `build_slots`, and its stale pass may drop an entry by `until` while that entry's child still runs. Until every session on the machine runs A9-L1 or later (23.2.6 item 7), the cap binds only the new binaries. A9-L1 writes `admitted: true` on every entry it records. When an entry lacks it, `slot status` prints `cap advisory: an older writer was seen`.
   - `heavy.json` stays at version 1, and nothing migrates (the §22.10 lesson).
2. **`take` checks, under the lock:**
   - the band (23.2.2), and that the live entries number fewer than `build_slots`;
   - with both met: records the entry and prints `slot <id> taken: <what>, jobs <n>, ~<N> min (pid <pid>, load <1-min>/<5-min>)` and two lines to run, `export CARGO_BUILD_JOBS=<n>` and `export DELPHI_SLOT_ID=<id>` (item 4);
   - otherwise: refused, exit 1, naming the band and each live entry, as `heavy start` does;
   - `--wait <dur>` polls every 10 s up to that time before refusing (default 0; at most 30 min);
   - `--force` records anyway, with the warning line of §19.4 item 3. The skill teaches agents never to use it.
3. **Who holds it: the session root.**
   - **The session root** is the nearest ancestor of the `delphi` process that is a known host CLI or the Delphi daemon.
     - A host CLI is a process whose executable's file name is `claude`, `copilot`, `agy` or `codex`. The name is read with `proc_pidpath` on macOS and `/proc/<pid>/exe` on Linux, never from its arguments.
     - The daemon is the process whose PID and start time equal those the daemon of this home records.
     - The walk reads the PID, the parent PID and the start time at each step.
   - **It is unambiguous, or nothing is recorded.** The walk fails in three cases: a step cannot be read; a step started after its child (a reused PID); or the walk reaches PID 1 without a match. Then `slot take` and `renew` are refused, exit 1, with `no session root: <reason>`. The list of names is fixed in code. A host that runs under another name (for example `node`) resolves no root until an erratum adds the name (23.7).
   - **The owner** is recorded as `owner: {pid, started, kind}`, with `kind` = `host` or `daemon`.
     - Everything under one root is one owner: the subagents and tool shells of one host session share its slots, and the daemon arbitrates among its own seats.
     - A session nested in another (a host CLI started from another session's shell) has its own root, the nearer one, and is a different owner.
   - **`--pid <p>`** records a cargo process as the entry's `child`, and the slot is held for **one cargo run** (the three-line pattern of §19.4 item 2, with `slot take` in place of `heavy start`). It is accepted only when the walk from `<p>` resolves to the same root as the caller's walk, by PID and start time. Two cases are refused, exit 1, with `--pid <p> is not a process of this session`: a PID inside a nested session, whose nearest root is that session's; and a PID whose walk fails.
   - Without `--pid`, the slot is held for **a whole build**, across several cargo runs. That form needs a resolved root.
   - `forge finish --gates` is its own owner (`kind: finisher`, 23.2.4) and needs no root. `heavy start` (23.2.1) records its owner by the same walk when a root resolves, and otherwise §19.4's anchor, as today.
   - **`--by` is a label.** It is printed in status lines and never compared, and no decision reads it.
4. **Released only when nothing of it lives.** Every read under the lock drops an entry, and prints `cleared stale slot <id>`, only on these terms. Every PID is checked with its start time, so a reused PID counts as dead.
   - **The entry's processes** are three kinds:
     - its `child`;
     - every descendant of its owner whose executable is `cargo` or `rustc`;
     - every process of the same user whose executable is `cargo` or `rustc` and whose environment holds `DELPHI_SLOT_ID=<id>`.
   - **Why the third kind.** A child whose owner died is re-parented, so it is no longer a descendant, and only its id ties it to the slot. The environment is read with `sysctl(KERN_PROCARGS2)` on macOS and `/proc/<pid>/environ` on Linux. Only that one variable is compared, and nothing read is printed or stored. A `cargo` or `rustc` whose environment cannot be read counts as one of the entry's processes, so the slot is kept until it ends.
   - **A live process of the entry keeps it, whatever else happens.** Neither `until`, nor a release, nor a signal handler drops it.
   - Otherwise the entry is dropped when its owner is dead, or when its `until` has passed. An owner that renews (item 6) moves `until`, so `until` never drops an entry whose live owner keeps renewing.
   - A dead session frees its slot at the next read by anyone, once its last cargo process has ended.
   - **The id grants nothing.** A process that carries another session's `DELPHI_SLOT_ID` only keeps that slot busy longer: this is coordination (23.4 item 1).
5. **Owned by the caller** means that the caller's walk (item 3) resolves to the entry's `owner`, by PID and start time, or, for a `finisher` entry, that the caller is that finisher. Ancestry alone is not ownership. An outer session whose process is an ancestor of a nested session's root does not own the nested session's slot, nor the reverse. A walk that fails owns nothing. `--by` plays no part.
6. **`renew`** moves `until` (new `--expect`), only while the entry is live and owned by the caller. Otherwise it is refused, exit 1, and the file is unchanged. A renew never takes a slot. A whole-build holder renews before each cargo run and at least every `slot_expect / 2` (15 min by default). Since an entry lapses at twice its expected time, `until` never passes while the holder works. The finisher renews on its own (23.2.4 item 2).
7. **`release`** removes the caller's own entry by `<id>`, or its newest one. Another owner's entry is refused, exit 1, while item 4 keeps it live. An entry that item 4 would drop may be removed by anyone. A release while any of the entry's processes (item 4) lives is refused too: `slot <id>: its cargo process <pid> still runs`.
8. **Exit codes:** 0 ok; 1 refused; 2 usage (a bad `--tier`, `--expect` or `--wait`); 4 a malformed file, named and left untouched.

#### 23.2.4 `forge finish --gates` takes a slot

1. Before the first gate, and before it spawns any cargo process, `finish --gates` takes a slot as a whole-build holder that is its own owner: `owner: {pid, started, kind: finisher}`, `what` = `gates <branch>`, expect `25m`. It needs no session root (23.2.3 item 3). When one resolves, it is recorded for display only.
   - It waits up to `--slot-wait <dur>`, default 10 min, printing once `waiting for a build slot (<k>/<n> held: …; band <band>)`.
   - If no slot frees, it is refused, exit 1, and **no gate runs**. `--body` records `gates: not run (no build slot)`.
2. **Liveness follows the cargo processes, from before they exist.**
   - Each cargo child is spawned with `DELPHI_SLOT_ID=<id>` in its environment. From the moment it starts, it is one of the entry's processes (23.2.3 item 4), even before its PID is recorded, and even if the finisher dies first and the child is re-parented.
   - After the spawn, the entry's `child` is set, under the lock, to that child's PID and start time.
   - A killed finisher whose cargo child survives keeps its slot until the child and its `rustc` processes end, even under `SIGKILL`, which runs no handler.
   - **Renewal.** A thread of the finisher renews the entry every 5 minutes and at each step boundary, so the slot cannot expire between steps. A finisher that hangs holds its slot while it lives. `slot status` shows each entry's age, and the operator may stop it.
3. **What the gates get.** Each cargo child runs with `CARGO_BUILD_JOBS=<build_jobs>` in its environment, in addition to `AGENTS.md`'s `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`. Niceness 19 is set for the finisher's own children only, before they run (`setpriority` in `pre_exec`).
   - **No new process start site.** `spawn_sites.toml` keeps its existing `operator-cli` entries (§14.4); only the environment and the niceness change.
4. The slot is released after the last gate, on success or failure, once none of its processes lives. The handler for `SIGINT` and `SIGTERM` releases it only when none of the entry's processes (23.2.3 item 4) lives. Otherwise it leaves the entry, and the first read after the last of them ends drops it. The handler signals no process.
5. **`--no-slot`** skips the slot, for the operator's own terminal. It prints `gates run without a build slot`. Inside a Delphi seat (`inside_an_agent_seat`) it is refused, exit 2, and no gate runs. A host session's shell is not a seat, so there it is coordination, not a control, and the skill teaches agents never to use it.

#### 23.2.5 It never stops or signals another process

- No command of this amendment sends a signal, renices or stops any process but the finisher's own children.
- `slot release` of another holder's live slot is refused. A full machine is answered by waiting, not by freeing someone else's slot.
- This writes down the lesson of 2026-11-21: a `pkill -f` matching the shared cargo command line killed other sessions' gate runs. The skill's rule stays: stop only PIDs you started, never by pattern.

#### 23.2.6 The skill: `skills/load-aware-scheduling/SKILL.md` (A9-L3)

Frontmatter: `authorized_agents: [orchestrator, builder, investigator]` (OD-A9-4), `required_permissions: [read:all]`. Outline:

1. **When to use.** At the start of a session that builds or coordinates builds, and before every cargo run.
2. **Read the band.** Run `delphi forge slot status --json` before each step. The three bands and what each allows, as in 23.2.2.
3. **Two queues per session.**
   - The **build queue**: the slices that need cargo, in the tier order of §20.2.
   - The **API queue**: everything else. Fill it ahead: the next slices' reads (`delphi specs show <spec> --for <slice>`), their plans and test lists, preflight, reviews to request, merges awaiting the operator's words, CI to watch.
   - When no slot is free or the band is not `build`, work the API queue, so that when a slot frees the next build starts with its plan ready.
   - Both queues live in the session's task list and handoff (`handoff_put`); there is no new store.
4. **Taking a slot.**
   - The one-run pattern: `slot take --pid` in the same shell call as the cargo command. Cargo starts before the take, so the take's `export` lines cannot reach it: set `CARGO_BUILD_JOBS` from `delphi forge slot status --json` (`jobs`) before starting cargo.
   - The whole-build form, without `--pid`: run both `export` lines from its output before the first cargo command, renew before each cargo run and at least every 15 minutes, and release when done.
   - Both forms need a session root. Where `slot take` answers `no session root`, use `forge finish --gates`, which owns its own slot, and report the refusal.
   - `forge finish --gates` takes its own slot.
   - Release when done. On a refusal, wait (`--wait`) or switch queues. Never `--force` and never `--no-slot`. `--pid` names only a process this session started.
5. **In `host-only`.** No daemon asks; host subagents draft from files already read; say so in the status update.
6. **Safety rules.**
   - Never stop, signal or renice another session's process.
   - Never by pattern.
   - Never touch another session's slot, target directory or worktree.
   - A slot entry is agent text and grants nothing (§19.6; `specs/011` §13.3).
7. **Retiring `BUILD-SLOTS.md`.** Once every session on the machine runs a release with A9-L1 (check `delphi --version`), stop writing the file. Until then, write both.
8. **Done when.** Every cargo run went through a slot, and the API queue was never empty while waiting.
9. **Pitfalls.**
   - Reading the band once and building an hour later.
   - Starting a daemon ask in `host-only`.
   - Using `-j` without `CARGO_BUILD_JOBS`.

Also in A9-L3:
- `skills/cross-session-coordination/SKILL.md` step 3 points to this skill and to `slot take`, and the stale line "the merge lane … is not built yet" is corrected.
- `agents/orchestrator/AGENT.md` gains the skill under `authorized_skills`, and one responsibility line: "Plan work in two queues, build and API, and pick by the forge band (`skills/load-aware-scheduling`)."
- The catalog, the worker files and the pack goldens are regenerated (as AC-95).

### 23.3 Part C: `delphi forge clean`

#### 23.3.1 Where it lives, and why not in `delphi merge cleanup`

Recommended: a new **`delphi forge clean`** (OD-A9-1), for four reasons:
1. It is worktree-first: it starts from `git worktree list`, not from recent merged pull requests.
2. It must read the forge's own state (claims, keys, slots) and live sessions, which `merge` does not know.
3. `crates/delphi/src/merge/**` is in `merge-gates.toml`, so every later fix to the cleaner would need the operator at a terminal.
4. It covers closed and detached worktrees, which `merge cleanup` deliberately never touches.

**What it does not duplicate.**
- It never deletes a remote branch.
- It never uses `git branch -D` or an ancestry proof to justify one. Both stay in `merge cleanup` (spec 094 §3.3).
- `forge clean` does not call `merge::cleanup`, and `merge/**` is unchanged.
- The overlap is about 20 lines of `git worktree list --porcelain` parsing, kept in the new `crates/delphi/src/forge_clean.rs`.

#### 23.3.2 The command

```
delphi forge clean [--project <path>] [--dry-run [--refresh]] [--include-detached] [--json]
delphi forge clean --purge [--dry-run] [--json]
delphi forge clean --restore <entry> [--json]
delphi forge clean --trash [--json]
```

1. **The project.** `--project` is a checkout or any of its worktrees (default: the current directory's repository). It resolves to the common git directory (§4.3) and lists every worktree of that repository, and only those.
2. **Facts, read once.**
   - `git worktree list --porcelain`, always.
   - **The repository is resolved from `origin`.** `git remote get-url origin` must parse as a GitHub repository, `<owner>/<name>`, in the `git@github.com:` or `https://github.com/` form, with or without `.git`.
   - **Remote facts are read only in a run without `--dry-run`, or with `--dry-run --refresh`.** They are `git fetch --prune --quiet origin`, then one `gh pr list --repo <owner>/<name> --state all --limit 500 --json number,state,headRefName,headRefOid,headRepository,headRepositoryOwner,isCrossRepository`. `--repo` is always passed, so `gh` never picks a repository from its own defaults or from another remote.
   - **PR facts are `complete` only when** `origin` resolved, the fetch and the `gh` call both succeeded, and the list held fewer than 500 entries. Otherwise they are `missing`, with the reason: `origin is not a GitHub repository`, `offline`, `fetch failed`, `gh failed`, `list cap reached` or `not fetched: dry run`.
   - **Missing facts win on every path.** With `missing` facts nothing is moved: no worktree with a branch, no detached worktree, and no registration of any kind. The run reports and exits 0.
   - **A PR belongs to a worktree** only when all three hold: its `headRefName` is the worktree's branch; `isCrossRepository` is false; and `headRepositoryOwner.login` and `headRepository.name` equal the `<owner>` and `<name>` resolved from `origin`, compared without case. A fork's PR with the same branch name is ignored.
   - **A verified "no PR"** is a branch with no matching PR in `complete` facts. With `missing` facts there is no "no PR", only `unknown`.
3. **The class of each worktree:**

| Class | When | Moved to the trash? |
| :-- | :-- | :-- |
| `main` | the main worktree | Never. |
| `merged` | its branch's newest matching PR is `MERGED` and the branch tip equals that PR's `headRefOid`; or PR facts are `complete`, the branch has no PR, and its tip is an ancestor of `origin/<default>` | Yes, if 23.3.3 holds. |
| `closed` | its branch's newest matching PR is `CLOSED` (unmerged) and the tip equals `headRefOid` | Yes, if 23.3.3 holds. The local branch is usually kept: `-d` refuses unmerged commits. |
| `moved` | a matching PR exists, but the tip is not its `headRefOid` | Never; reported. |
| `active` | an open matching PR, or a verified no-PR branch that is not merged | Never; listed. |
| `unknown` | PR facts `missing`, or a matching PR with a field missing | Never; listed with the reason. In a dry run without `--refresh`, a tip that is an ancestor of the local `origin/<default>` is shown as `would move after --refresh`. |
| `detached` | no branch | Only with `--include-detached`, only when PR facts are `complete` (so the fetch that freshens the remote refs read by 23.3.3 item 2 succeeded), and then only if 23.3.3 holds. With `missing` facts it is `unknown`. |
| `trash` | locked with a `delphi-forge-trash` reason (23.3.3.1) | Never moved again; listed under the trash, and purged or restored only by 23.3.3.2. |
| `missing` | registered, but its directory is gone (`prunable` in `git worktree list --porcelain`) | Never touched: no `remove` and no `prune`. Listed, with the hint that `git worktree repair <new path>` reattaches a worktree moved by hand. It holds only git's small administrative directory. |

#### 23.3.3 A worktree is moved to the trash only when every one of these holds

These are cheap guards against moving a worktree that is in use. They are not a lock, and they prove nothing about a session that is idle or on another home. The safety net is the quarantine of 23.3.3.1, which loses nothing when a guard misses.

1. **No uncommitted work.**
   - `git status --porcelain=v1 -z --untracked-files=normal` is empty, run with the settings of 23.3.4 item 6.
   - Ignored paths are not inspected. Every ignored file moves with the tree and comes back with `--restore` (23.3.3.2).
   - No rebase, merge, cherry-pick or bisect is in progress in that worktree's git directory.
   - The worktree is not locked (`git worktree lock`), for any reason. A worktree locked by an earlier clean is in the trash (class `trash`). An interrupted move is undone by 23.3.3.2 item 3.
2. **No unpushed work.**
   - `git rev-list --count <tip> --not --remotes` is 0;
   - or the tip equals the `headRefOid` that GitHub recorded for the PR, which GitHub keeps as `refs/pull/<n>/head` even after the branch is deleted (the squash-merge case).
3. **No live forge claim on it.**
   - No live slice claim (§4.3) whose `worktree` is this path or whose `branch` is its branch.
   - No live key (§22.4) owned by this worktree, or by a session bound to it.
   - No live slot or heavy entry (23.2.3) whose owner's or child's working directory is inside it.
   - The stores read are those of this run's home (`$DELPHI_HOME`, §4.3). A session on another home is invisible to them. Condition 4 still holds against it, and a miss is recovered from the trash (23.3.3.2).
4. **Not the current directory of a live session.**
   - No live process of the same user has its working directory inside the worktree. This is read with `proc_pidinfo(PROC_PIDVNODEPATHINFO)` on macOS and `/proc/<pid>/cwd` on Linux. No process is started for it.
   - The keep line names the PID and the process name, never its arguments.
   - The `delphi` process's own directory counts.
   - **Ownership that cannot be established keeps the worktree.** The worktree is kept, with `kept: ownership unknown (<pid> <name>: <error>)`, when the process table cannot be listed, or when the working directory of a live process of the same user cannot be read. The same holds when the claim store, a key file or `heavy.json` cannot be read, and exit 4 names the file.
5. **Not the main checkout.**

The first failing condition is printed as the keep reason. The operator's rule that a clean never removes another session's active worktree is met in two ways: by conditions 3 and 4 as guards, and by the quarantine as the net. A worktree the guards miss is moved, not deleted, and comes back with `--restore`.

##### 23.3.3.1 Quarantine, not delete

The scan above is a first pass. No lock makes a removal exclusive against a process that enters by path, or against a claim on another home. So `forge clean` never deletes a worktree's files. It moves the whole directory, ignored files included, into this home's trash, where it stays restorable for `[forge] trash_keep`. Each move runs this sequence, one worktree at a time. The size (23.3.4 item 1) is measured before step 1.

0. **Same filesystem, or no move.** The trash is `$DELPHI_HOME/forge/trash/`, created with mode 0700. When its device (`st_dev`) differs from the worktree's, the worktree is kept with `kept: trash is on another filesystem`. Nothing is ever copied and then deleted. The dry run checks the device too, and says so once.
1. **Take the claim lock** (`delphi_core::lock::with_lock` on `$DELPHI_HOME/forge/claims.lock`, §4.3). It is kept because it is cheap and does three things. On this home it makes the claim check and the move one step, so a claim lands either before the move (the worktree is kept) or after it (the claim finds the path gone). It also serialises a move with another clean, a purge and a restore. It is held for steps 2 to 6: one `git status`, one `rename` and one `git worktree repair`. It is never held across a deletion.
2. **Lock the registration**: `git worktree lock --reason "delphi-forge-trash <entry> <pid>:<start>" <path>`. If git refuses because the worktree is already locked, it is kept with `kept: locked`. The lock stays on while the entry is in the trash, so `git worktree prune`, `merge cleanup` and another clean, which all honour git's lock, leave it alone.
3. **Recheck the guards** of 23.3.3, items 1 to 5, from fresh reads: the claims, keys and slots under the claim lock, `git status`, the in-progress files and the process working directories. The branch tip must still equal the tip its class was judged on. If any check fails: `git worktree unlock <path>`, release the claim lock, and keep the worktree with that reason.
4. **Write the manifest, then move.**
   - `<trash>/<entry>/manifest.json` is written with `state: moving` (23.3.3.2 item 1).
   - Then one exclusive rename moves `<path>` to `<trash>/<entry>/tree`, so it never replaces anything: `renamex_np` with `RENAME_EXCL` on macOS, `renameat2` with `RENAME_NOREPLACE` on Linux.
   - `<entry>` is `<UTC timestamp>-<worktree directory name>`, tamed, with `-<n>` added on a clash.
   - If the rename fails, `EXDEV` included, the manifest and the empty entry are removed, the registration is unlocked, and the worktree is kept with the error.
5. **Point git at the new path**: `git -C <main worktree> worktree repair <trash>/<entry>/tree`.
   - The registration keeps its administrative directory (the worktree's `HEAD`, index and per-worktree refs), its lock and its branch, and now names the trash path.
   - `git worktree list --porcelain` is read again, and must show the registration at the new path, locked.
   - If it does not, and the original path is still free: the tree is renamed back, repaired, unlocked, and kept with `kept: repair failed`.
   - If it does not, and the original path is taken: the manifest is set to `state: unrepaired`, the run exits 1, and `--restore` deals with the entry.
6. **Mark it trashed** (`state: trashed`), and release the claim lock.

**Why the registration is kept, not dropped.** Git can drop a registration whose directory is gone: `git worktree remove <old path>` then deletes only git's administrative directory (AC-A9-24 checks this). It is not the safest equivalent, for three reasons:
- It loses the worktree's index (staged changes) and its per-worktree refs.
- `--restore` would have to rebuild the worktree with `git worktree add --no-checkout` and a reset.
- Git deletes the tree whenever a directory exists at the old path, so it would delete a directory that something had re-created there.

Kept, repaired to the trash path and locked, the move is whole, and a restore is a rename back. The costs: `git worktree list` shows trash entries, and the branch stays checked out in the trash until the purge, so it cannot be deleted or checked out elsewhere until then (OD-A9-13).

**What this leaves open, and why it is safe.**
- A process that entered the worktree after step 3 keeps its working directory: a working directory follows the directory, not its path. The process goes on working in the trash, and git works there after step 5.
- A process, or a claim from another home, that uses the old path after step 4 finds it gone.
- Neither loses anything: the entry is restorable for `trash_keep`.

The guards make this rare, and the quarantine makes it harmless. `forge claim` and a key take (§4, §22.4) are not changed.

##### 23.3.3.2 The trash: manifest, purge and restore

1. **The manifest**, `<entry>/manifest.json`, version 1, has these fields:
   - `state` (`moving`, `trashed`, `purging` or `unrepaired`);
   - `original_path`, `common_git_dir` and `worktree_id` (git's administrative name);
   - `branch`, `tip`, `class`, and `pr` (`number`, `state`, `headRefOid`, or null);
   - `why` (the class and its evidence, one line), `bytes`, `moved_at`, and `by` (the run's `<pid>:<start>`);
   - `ignored`: up to 20 ignored top-level paths with their sizes, from `git status --ignored=traditional`. It is for the report only, and no decision reads it.

   Schema: `schemas/forge-clean-trash.schema.json`.
2. **Purge: when.** Every run without `--dry-run`, other than `--restore` and `--trash`, first purges this project's expired entries. `--purge` purges every expired entry of this home.
3. **Purge: which entries.** An entry is purged only when all three hold:
   - its `state` is `trashed`;
   - its `moved_at` is older than `[forge] trash_keep` (default `7d`, at least `1d`);
   - no live process of the same user has its working directory inside its tree (23.3.3 item 4, where unknown ownership keeps the entry).
4. **Purge: how, per entry.**
   - Under the claim lock, the state is set to `purging`.
   - Outside the claim lock, the tree is deleted with Delphi's own recursive delete, which never follows a symlink and never crosses a device.
   - Under the claim lock again: `git worktree unlock`; then `git worktree remove <trash path>` on the now-missing path, which drops git's administrative directory only; then `git branch -d -- <branch>`, **never `-D`** (with the pointer line of 23.3.4 item 3 when it refuses); then the entry directory is deleted.
5. **Purge: the report.** Each purge prints `purged <entry> (<size>, moved <date>: <why>)`, and the run's summary adds `purged <size> in <k> entries`. `--purge --dry-run` lists what would be purged and when, and changes nothing.
6. **Entries that are never purged** are listed instead: a `moving`, `purging` or `unrepaired` entry; one without a readable manifest (`orphan trash entry`); one whose repository is gone; and one with a live process inside.
7. **An interrupted move is undone.** This is a `moving` manifest whose tree is still at the original path, locked by a run whose process is dead. Under the claim lock the registration is unlocked and the entry removed. The worktree is judged again at the next run.
8. **Restore.** `delphi forge clean --restore <entry>` runs under the claim lock. If the original path exists, it is refused, exit 1. Otherwise:
   - the tree is renamed back, exclusively as in 23.3.3.1 step 4;
   - `git worktree repair <original path>` is run, and the registration is unlocked;
   - the manifest and the entry directory are removed;
   - it prints `restored <path> (<branch>)`.

   The branch was never deleted, so nothing else is needed. An `unrepaired` entry is restored the same way. A `purging` entry cannot be restored.
9. **Listing.** `delphi forge clean --trash` lists every entry: state, original path, branch, size, age and purge date. Every report ends with `trash: <k> entries, <size>; next purge <date>`.
10. **The only deletion.** The purge is the only step of `forge clean` that deletes a file. It deletes only what has been in the trash for `trash_keep` and was named in every report meanwhile (OD-A9-12).

#### 23.3.4 What it does on a move, and the report

1. The size is measured before the move: `st_blocks × 512` over the tree, without following symlinks or crossing devices.
2. The move is 23.3.3.1. **No `git worktree remove` of a path that exists, and never `--force`.** The only `git worktree remove` is the purge's, on a trash path Delphi has already emptied (23.3.3.2 item 4).
3. **The branch is kept until the purge**, because it is still checked out in the trash. The purge runs `git branch -d -- <branch>`, **never `-D`**. When `-d` refuses (after a merge on GitHub the local base is stale and the upstream is gone, which is why `merge cleanup` proves ancestry first; see `cleanup.rs` `local_step`), the branch is kept, and the line says: `kept branch <b>: git branch -d refused; for a merged PR, 'delphi merge cleanup <n>' removes it after proving it is in origin/<base>`.
4. **No prune, and no registration is touched on its own.** `git worktree prune` is never run. A registration whose directory is gone (class `missing`) is listed and left as it is, whatever its branch and whatever the evidence.
5. **The report.** One line per worktree (moved, would move, kept with its reason, or listed), then `moved <size> in <k> worktrees to the trash; kept <m>; listed <j>`, the purge line and the trash line (23.3.3.2). `--json` gives `{project, worktrees: [{path, branch, class, pr, action, reason, bytes, entry}], moved_bytes, purged: [{entry, bytes}], purged_bytes, trash: {entries, bytes, next_purge}}`, with a schema in `schemas/forge-clean.schema.json`. Paths and branch names are printed through `xenia_terminal::tame`.
6. **`--dry-run` reads only local state and writes nothing.**
   - It runs no `git fetch` and no `gh`, and contacts no remote. It writes no ref, no `FETCH_HEAD`, no index and no file, takes no lock of 23.3.3.1, and moves and purges nothing.
   - Its PR facts are `missing (not fetched: dry run)`, so it reports from local refs (the `unknown` row of the class table).
   - **Every git call of `forge clean`, in every mode,** runs with these settings:
     - `GIT_OPTIONAL_LOCKS=0`, the same as `--no-optional-locks`, so `git status` does not refresh and rewrite the index;
     - `GIT_NO_LAZY_FETCH=1`, so a partial clone does not fetch missing objects (a call that needs one fails, and that worktree is `unknown` and kept);
     - `-c core.fsmonitor=false`, so no fsmonitor daemon starts and no socket is written;
     - `-c core.untrackedCache=false`.
   - **Git versions.** `GIT_NO_LAZY_FETCH` needs git 2.45. With an older git, a repository with `extensions.partialClone` set is refused, exit 4, `partial clone needs git 2.45 or later`. `git worktree repair` needs git 2.29. With an older git, every run except the dry runs and `--trash` is refused, exit 4.
   - **`--dry-run --refresh`** fetches and calls `gh`, which writes remote-tracking refs and `FETCH_HEAD` only, then reports without moving anything.
   - A run without `--dry-run` always refreshes. **No prompt and no `--yes`** (the parity rule).
7. **Inside a Delphi seat** (`inside_an_agent_seat`), only `--dry-run` without `--refresh`, `--purge --dry-run` and `--trash` run. Anything else, `--restore` included, is refused with exit 2, as `merge cleanup` refuses its runs without `--dry-run`. A host session's shell is not a seat.
8. **Exit codes:** 0 (keeps included); 1 a move, purge or restore step failed, or a restore was refused; 2 usage; 4 git too old, or git, the store or a manifest unreadable.
9. **Process start sites.** Its `git` and `gh` calls are new start sites in `crates/delphi/tests/spawn_sites.toml`, class `operator-cli`. That file is not in `merge-gates.toml` on `main`, whose header says that spawn sites "merge on the operator's words in chat" (narrowed by `specs/094` §20.4), and §20.6 item 6 agrees. §14.4's "gate file" predates that narrowing and is stale: it is a Deviations item for §14.4, not edited here. So A9-C1 and A9-L2 merge on the operator's words in chat.

#### 23.3.5 The administrator's teaching line (A9-C2)

`agents/administrator/AGENT.md` §2 gains one item:

> **Disk and worktrees:** when the disk is filling or worktrees pile up, run `delphi forge clean --project <path> --dry-run` and report what would be freed and why each kept worktree stays. Name the command without `--dry-run` as the one next step. The session doing the work (the `orchestrator`) runs it; no card is needed, because the command moves worktrees only into a trash it can restore from, and refuses everything else that is not safe (`specs/135` §23.3).

The `workspace-administration` skill gains the same pointer. The catalog, the worker files and the pack goldens are regenerated.

### 23.4 Authority

1. **Coordination, not authority** (§19.6, `specs/011` §13.3). A slot grants nothing. No gate, merge or approval reads it. Its `what` is agent text.
2. **No new prompt and no new card** (the parity rule). `forge clean` moves worktrees on the operator's own machine and deletes nothing when it moves them. The purge deletes trash entries older than `trash_keep`, their ignored and untracked files included, and only branches that `git branch -d` deletes. That is irreversible deletion of untracked data, which GOVERNANCE §5.4 lists among the actions that ask. This section relies on three things instead: the operator's parity rule of 2026-12-18 (§5.13: the host session could already delete its own worktree), the 7-day delay, and each entry being named in every report meanwhile. OD-A9-12 puts the choice to the operator.
3. **It never widens reach.**
   - No remote branch is deleted.
   - No process is signalled.
   - No file outside the named project's worktrees and this home's trash is moved or deleted.
   - Nothing runs inside a Delphi seat but the local dry runs and `--trash`, which write nothing and contact no remote.
4. **Not in `merge-gates.toml`.** Neither part touches `merge/**`, and `spawn_sites.toml` is not a gate path (23.3.4 item 9). A9-L2 changes only the environment and the niceness of the existing gate commands. A9-C1 does not change `forge claim` or a key take: §4 and §22.4 are unchanged.

### 23.5 Slices

| Slice | Criteria closed | Files | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| A9-S0 | AC-A9-1 | this section, `compiled/`; no tracker file | under 1 | none | the operator's approving words, citing the red-team reads (Status paragraph) |
| A9-L1 | AC-A9-2 to AC-A9-7, AC-A9-19, AC-A9-20, AC-A9-30, AC-A9-31 (the slot side) | `crates/delphi/src/forge_slots.rs` and `forge_slots_tests.rs` (new); `forge_heavy.rs` (optional `slot`, `jobs`, `owner`, `child`, `admitted`; `heavy start` through the slot admission); `machine.rs` (the session-root walk with executable names, descendants by name, `DELPHI_SLOT_ID` read from a process environment); `forge_status.rs` (band); `forge_cmd.rs`; `main.rs` (`CMDS`); the `[forge]` keys of 23.2.1 in the four config files; `schemas/forge-status.schema.json`; `docs/reference/`; tracker `135/A9-L1.md` | 7-9 | A9-S0 | none |
| A9-L2 | AC-A9-8, AC-A9-9, AC-A9-21, AC-A9-31 (the finisher side) | the F1b gate runner (`finisher.rs` or its gates module): the slot before the spawn, `DELPHI_SLOT_ID` in each child, the renewal thread; its tests, `--slot-wait` and `--no-slot` in `CMDS`, `docs/reference/`; tracker `135/A9-L2.md` | 3-5 | A9-L1 | none (merges in chat, 23.3.4 item 9) |
| A9-L3 | AC-A9-10 | `skills/load-aware-scheduling/SKILL.md` (new), `skills/cross-session-coordination/SKILL.md`, `agents/orchestrator/AGENT.md`, `skills/CATALOG.md`, `docs/reference/catalog.md`, the worker files, the pack goldens; tracker `135/A9-L3.md` | 1-2 | A9-L1 | none |
| A9-C1 | AC-A9-11 to AC-A9-17, AC-A9-22 to AC-A9-29 | `crates/delphi/src/forge_clean.rs` and `forge_clean_tests.rs` (new): classification, the move, the manifest, the purge, `--restore` and `--trash` (the restore is the move's undo and ships with it); `machine.rs` (process working directories); `forge_cmd.rs`, `main.rs`; `[forge] trash_keep` in the four config files; `schemas/forge-clean.schema.json`, `schemas/forge-clean-trash.schema.json`; `crates/delphi/tests/spawn_sites.toml`; `docs/reference/`; tracker `135/A9-C1.md` | 11-14 | A9-S0 | none (merges in chat, 23.3.4 item 9) |
| A9-C2 | AC-A9-18 | `agents/administrator/AGENT.md`, `skills/workspace-administration/SKILL.md`, catalog, worker files, pack goldens; tracker `135/A9-C2.md` | under 1 | A9-C1 | none |

Total about **23 to 32 hours**: Part L 11 to 16, Part C 12 to 15, A9-S0 under 1 (revision 2: 20 to 28; revision 1: 15 to 21). L1, L2 and L3 may be one same-spec bundle, and C1 and C2 another, under the bundle rule. C1 is the riskiest (it moves worktrees, and its purge deletes) and goes last in its bundle. Under OD-A9-11, Part L can be approved and built before Part C.

### 23.6 Acceptance criteria and tests

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-A9-1 | `delphi specs compile`, `delphi lint --repo .`, and the `spec_refs` and `compiled_specs` tests pass with this section. | existing tests |
| AC-A9-2 | With `"auto"`, 2, 4, 8 and 16 cores give slots 1/1/2/4, build load 3/6/12/24, host-only load 7.5/15/30/60 and jobs 1/3/3/3; explicit values win; `build_load >= host_only_load` is refused at load. | `slot_defaults_follow_the_core_count` |
| AC-A9-3 | With faked loads, the band is `build`, `api` or `host-only` at the boundaries; a slot is refused when only the 1-minute load is under `build_load`. | `band_is_read_from_the_one_minute_load`, `slot_take_needs_both_loads_under_build_load` |
| AC-A9-4 | With 2 slots, a third `take` is refused (exit 1), naming both holders and the band; a plain `heavy start` entry counts toward capacity; two threads taking the last slot at once: exactly one wins. | `slot_take_refuses_past_capacity`, `heavy_entries_count_toward_slots`, `slot_take_race_has_one_winner` |
| AC-A9-5 | A slot is cleared at the next read when its owner is dead or reused (another start time) and its child is dead. One past `until` with no live child is cleared. One past `until` whose child lives, or, for a whole-build entry, a descendant `cargo` of whose owner lives, is kept. An older binary's rewrite that drops `slot` still counts the entry, and `slot status` prints `cap advisory`. | `dead_holder_frees_its_slot`, `expired_slot_with_live_child_is_kept`, `dropped_slot_field_still_counts` |
| AC-A9-6 | `renew` of one's own live slot moves `until`. `renew` of another owner's slot, or of a dead one, is refused and leaves the file byte for byte unchanged. `release` of another owner's live slot, or of one's own while its child lives, is refused. A `--by` naming the other holder changes none of this. | `slot_renew_and_release_only_by_owner` |
| AC-A9-7 | No forge slot code path sends a signal: a fake process table records no `kill`, `setpriority` or stop call for any PID but the test's own child. | `slots_never_signal_another_process` |
| AC-A9-8 | `finish --gates` with no free slot waits for `--slot-wait`, then exits 1 and runs no gate; with a slot, each cargo child sees `CARGO_BUILD_JOBS=<jobs>`, the entry's `pid` follows the child, and the slot is released on success and on failure; on `SIGTERM` while the child runs, the entry stays until the child exits. | `finish_gates_takes_a_slot_and_sets_jobs`, `finish_gates_without_a_slot_runs_no_gate` |
| AC-A9-9 | `spawn_sites.toml` gains no site from L2. | `spawn_sites` test unchanged |
| AC-A9-10 | `delphi check skill skills/load-aware-scheduling` passes; the orchestrator's pack lists it; the catalog, worker files and goldens match (as AC-95). | `check skill`, docs and golden tests |
| AC-A9-11 | In a fixture repository with a fake `gh`: a merged clean worktree is moved to `<trash>/<entry>/tree` with a `trashed` manifest. Its registration names the new path and is locked, its branch is untouched, `git worktree prune` is never called, and the moved size is reported. | `clean_moves_a_merged_clean_worktree_to_the_trash` |
| AC-A9-12 | Each of these is kept, with its reason: uncommitted changes, an untracked file, a rebase in progress, a locked worktree, unpushed commits, a live slice claim, a live key, a live process whose working directory is inside, a working directory that cannot be read (ownership unknown), a trash on another filesystem, and the main worktree. | `clean_keeps_each_unsafe_worktree` (one case per reason) |
| AC-A9-13 | A squash-merged branch whose tip equals the PR's `headRefOid` counts as pushed; a tip that moved after the PR is class `moved` and kept. | `clean_trusts_the_merged_head_not_a_moved_tip` |
| AC-A9-14 | A detached worktree is listed and never removed without `--include-detached`; with it, the same conditions apply. | `clean_detached_only_with_the_flag` |
| AC-A9-15 | `--dry-run` without `--refresh` contacts nothing and writes nothing. A recording runner shows no `fetch`, `gh`, `ls-remote`, `push` or `worktree lock` call, and every recorded git call carries `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1`, `core.fsmonitor=false` and `core.untrackedCache=false`. With real git and worktrees whose files were touched, so that a plain `git status` would refresh the index: each worktree's `index` keeps its bytes and mtime, no `index.lock` appears, and the object directory gains no file. The bytes and mtimes of `refs/`, `packed-refs` and `FETCH_HEAD` are unchanged (an absent `FETCH_HEAD` stays absent), as are the tree hash, `git worktree list` and the trash. It prints `would move after --refresh` or `unknown`, never a move. No run reads stdin. `--dry-run --refresh` writes only remote-tracking refs and `FETCH_HEAD`, and moves nothing. With a partial clone and a faked git older than 2.45, the run exits 4. | `clean_dry_run_is_local_and_writes_nothing`, `clean_dry_run_leaves_the_index_alone`, `clean_dry_run_refresh_moves_nothing`, `clean_never_prompts` |
| AC-A9-16 | A recording runner shows, in every git call, no `--force`, no `-D`, no `push --delete`, no `worktree prune`, and no `worktree remove` of a path that exists. No file is copied. | `clean_never_forces_or_deletes_remote` |
| AC-A9-17 | A run without `--dry-run`, or with `--dry-run --refresh`, or with `--restore` or `--purge` without `--dry-run`, exits 2 when `DELPHI_SEAT` is set; `--json` validates against `schemas/forge-clean.schema.json`; a hostile branch name with escape characters prints tamed. | `clean_refused_in_a_seat`, `clean_json_validates`, `clean_tames_names` |
| AC-A9-18 | The administrator's pack contains the line of 23.3.5; worker files and goldens match. | golden tests |
| AC-A9-19 | `slot take --pid <p>` is accepted when the walk from `<p>` resolves to the caller's session root. It is refused (exit 1, file unchanged) for a PID under another root, a nested session's included. A second session that passes the first session's holder as `--by` and the first session's cargo PID as `--pid` is refused, and its `renew` and `release` of the first session's slot are refused. | `slot_pid_must_be_the_callers`, `second_session_cannot_take_over_a_slot` |
| AC-A9-20 | `heavy start` past `build_slots`, or outside the `build` band, is refused under the same admission as `slot take`. `heavy_start_load` without `build_load` is read as `build_load`, with the deprecation note. | `heavy_start_goes_through_slot_admission` |
| AC-A9-21 | When `finish --gates` is killed by `SIGKILL` while a cargo child runs, the slot stays live until the child exits, and the next read then clears it. `finish --gates --no-slot` with `DELPHI_SEAT` set exits 2 and runs no gate. | `killed_finisher_keeps_the_slot_for_its_child`, `no_slot_refused_in_a_seat` |
| AC-A9-22 | The race loses nothing. A runner hook after 23.3.3.1 step 3 starts a process whose working directory is the worktree; after the move it writes a file and runs `git status` there. The file is in `<trash>/<entry>/tree`, `git status` works there and shows the file, and `--restore` returns the worktree with it. A second hook at the same point takes a `forge claim` on another home naming the worktree: the move goes ahead, nothing is lost, and `--restore` returns it. A claim on this home taken before step 1 keeps the worktree (`live claim`). | `clean_race_loses_nothing` |
| AC-A9-23 | Ignored files of every kind move with the tree and come back. With real git, a worktree holding ignored `target/`, `ui/node_modules/`, `.env`, `data.db` and a hand-written `scratch/target/report.md` is moved. After `--restore`, every file is present byte for byte, and the manifest's `ignored` listed them for the report. | `clean_moves_every_ignored_file_and_restores_it` |
| AC-A9-24 | With real git (no fake git), each of these holds: `git worktree lock`, a rename and `git worktree repair <new path>` leave the registration at the new path, still locked, with its index and `HEAD`; `git branch -d` of its branch is refused while it is there; `git worktree remove` on an emptied, missing path removes only the administrative directory; and a rename back plus `git worktree repair <original path>` restores it. If git behaves otherwise in any step, the test fails and A9-C1 stops for an amendment (GOVERNANCE §1.4), and no `--force` is added. | `git_repairs_a_locked_moved_worktree`, `git_removes_a_missing_registration` |
| AC-A9-25 | With a fake `gh` and faked `origin` URLs, `gh` is always called with `--repo <owner>/<name>` resolved from `origin`, and an `origin` that is not a GitHub URL gives `missing`. A fork's PR with the worktree's branch name (`isCrossRepository: true`, or another `headRepositoryOwner` or `headRepository.name`) is ignored. When `gh` fails, the fetch fails, or exactly 500 PRs are returned, three things hold: every worktree other than `main`, detached ones under `--include-detached` included, is `unknown` and kept with the reason; none is moved by the ancestry rule; and no registration is touched. | `clean_matches_prs_by_origin_repository`, `clean_keeps_on_missing_evidence` |
| AC-A9-26 | A recording runner shows no `git worktree prune`. A registration whose directory is gone is listed as `missing` and left registered, locked or not, with complete or missing facts. | `clean_never_touches_a_missing_registration` |
| AC-A9-27 | A faked rename that returns `EXDEV` keeps the worktree with `kept: trash is on another filesystem` and leaves it unlocked, and the runner records no copy and no delete. The dry run reports the same from `st_dev`. A run killed after the manifest write of 23.3.3.1 step 4, before the rename, leaves a `moving` entry, which the next run undoes: the registration is unlocked and the entry removed. | `clean_never_copies_across_devices`, `clean_undoes_an_interrupted_move` |
| AC-A9-28 | With a faked clock, a run without `--dry-run` purges this project's `trashed` entries older than `trash_keep`, and no others: not a younger one, a `moving` or `unrepaired` one, one without a manifest, or one with a live process inside. A purged entry's tree, registration and entry directory are gone. Its branch is deleted by `-d` or kept with the pointer line, and the report names the size. `--purge --dry-run` changes nothing. The recursive delete does not follow a symlink inside the tree to a file outside it. | `clean_purges_only_expired_trash`, `purge_never_follows_symlinks` |
| AC-A9-29 | `--restore <entry>` renames the tree back, repairs and unlocks the registration, and removes the entry. `git status` there matches what it was before the move, staged changes included. It is refused, exit 1, when the original path exists, and exits 2 in a seat. | `clean_restore_returns_the_worktree` |
| AC-A9-30 | With a faked process table, the walk resolves the nearest `claude`, `copilot`, `agy` or `codex` executable, or the daemon by its recorded PID and start time. Two sessions under one launcher shell, and a session nested in another's shell, resolve different roots; neither can `renew` or `release` the other's slot, although one root is an ancestor of the other. A walk with an unreadable step, a reused PID, or no match before PID 1 refuses `slot take` and `renew` (exit 1, `no session root`) and records nothing. | `slot_owner_is_the_nearest_session_root`, `nested_sessions_are_different_owners`, `no_root_fails_closed` |
| AC-A9-31 | The hand-off. A faked finisher records its slot, spawns a faked cargo with `DELPHI_SLOT_ID`, and is killed before recording the child, which is re-parented to PID 1. The next read keeps the slot while the child, or a `rustc` with the same id, lives, and clears it after. A whole-build entry whose owner renews every `slot_expect / 2` is never dropped by `until`, and one past `until`, not renewed, with no live process, is dropped. A finisher's entry held across two gates, with the faked clock moved past the first `until` between them, is still live because the finisher renewed it. | `slot_survives_the_spawn_handoff`, `renewing_owner_never_expires`, `finisher_renews_between_gates` |

### 23.7 Not verified

- **Git and a moved worktree.** These are expected from git's documentation and source as remembered, and were not run:
  - `git worktree repair <new path>` (git 2.29 and later) reattaches a worktree moved by hand, also while it is locked;
  - `git worktree remove` on a registration whose directory is missing deletes only the administrative directory (git 2.17 and later), and deletes the tree whenever the path exists;
  - `git worktree prune` skips locked registrations;
  - `git branch -d` refuses a branch checked out in another worktree.

  AC-A9-24 decides each with real git, and a difference stops the slice for an amendment.
- **Whether a host session keeps its process's working directory inside an entered worktree while idle.** No longer load-bearing: a session the process check misses finds its worktree in the trash, restorable.
- **The session root's names.** Copilot CLI and an npm-installed Claude Code may run as `node`, whose executable name matches no host; a native `claude` or `codex` binary matches. Which form each host on this machine uses, and `agy`'s process name, were not checked. A session whose host matches no name resolves no root (23.2.3 item 3) and gets slots only through `forge finish --gates`. Adding a name is an erratum.
- **Where the daemon records its PID and start time**, for the root match, was not checked. A9-L1 uses the record the daemon already writes, or adds one.
- **Reading `DELPHI_SLOT_ID` from another process's environment**, with `sysctl(KERN_PROCARGS2)` for a process of the same user on macOS, is expected to work, except for hardened or SIP-protected processes, which `cargo` and `rustc` are not. Not run here.
- **That `$DELPHI_HOME` and the worktrees share one filesystem on this machine** was not checked. Where they do not, every move is kept (23.3.3.1 step 0).
- `GIT_NO_LAZY_FETCH` is from git 2.45 and `GIT_OPTIONAL_LOCKS` from git 2.15, as remembered. The installed git's version was not checked.
- **The one-run pattern's exports.** That §19.4 item 2's pattern starts cargo before the take, so the take's `export` lines cannot reach it (23.2.6 item 4), was taken from this section's own wording, not from a re-read of §19.4.
- **No session registers its worktree.** A presence row (001 §6H.2) has `host_pid`, `host_started` and `claim`, but no working directory or worktree. This section therefore relies on claims (which carry `worktree`, §4.3) and the process scan as guards, and on the quarantine as the net, and the skill tells a session working in a worktree to hold a claim or key naming it (OD-A9-10). Whether 6H's message store is built was not checked.
- `BUILD-SLOTS.md` is a shared file outside the repository, one line per slot (`<cli>: <slice> start HH:MM`); its retirement (23.2.6 item 7) names it by that format.
- The file that holds F1b's gate runner, and whether setting `CARGO_BUILD_JOBS` and niceness there changes its `spawn_sites.toml` entry (it merges in chat either way).
- Whether `delphi_core::lock::with_lock` blocks or fails while the claim lock is held. It is now held for one `git status`, one `rename` and one `git worktree repair` (23.3.3.1), and never across a deletion: the purge deletes a tree outside the lock (23.3.3.2 item 4).
- That a host's shell tool runs its commands as descendants of the session process, which the `--pid` rule (23.2.3 item 3) relies on. Other hosts were not checked; where the chain does not reach, `--pid` is refused and the whole-build form remains.
- That `gh pr list --limit 500` covers every branch of a long-lived checkout. When it returns 500 entries the facts are `missing` and every worktree is kept (23.3.2 item 2). A large repository may then need a query per branch (`gh pr list --head <b>`), left for an erratum if it happens.
- The 1-minute load at which daemon asks fail on machines other than this one. 30 on 8 cores comes from one day's observation (about 40 failed).
- That `build_jobs` with 3/4 of the cores keeps the 1-minute load under `build_load` with both slots busy.
- How much disk the trash holds at its peak: up to `trash_keep` (7 days) of moved worktrees, `target/` included. `trash_keep` can be shortened to 1 day.

### 23.8 Open decisions for the operator (take the recommendation unless the operator says otherwise)

- **OD-A9-1. Where the clean lives.** Recommend `delphi forge clean` (23.3.1). Alternative: `delphi merge cleanup --worktrees`, which keeps one cleaner but puts every change in a gate path and loses the forge's claim and session state.
- **OD-A9-2. Starting a build needs both loads under the threshold.** Recommend: both the 1-minute and the 5-minute load under `build_load` to take a slot, and the 1-minute load alone for the band. Alternative: the 1-minute load only, as the manual protocol does; it starts builds in a lull and flaps.
- **OD-A9-3. The §19.4 keys, verdicts and `heavy start`.** Recommend: from A9-L1, `heavy start` goes through the slot admission (23.2.1), so the cap has no bypass. `heavy_start_load` is read as `build_load` when that is unset, with a deprecation note. `heavy_pause_load` and the status verdict words stay one release, then an erratum removes them. Alternative: leave `heavy start` on its 5-minute check for a release, and the cap is then advisory for it too.
- **OD-A9-4. Who gets the skill.** Recommend the `orchestrator`, `builder` and `investigator` (the roles that run cargo or plan it). Alternative: the `orchestrator` only, as the operator named.
- **OD-A9-5. The quiet window.** Recommend removing it (revision 3). It proved nothing about an idle session (t_0051 P0-1), and the quarantine recovers what it would have saved. Alternative: keep a cheap one on git's own files (`HEAD`, `index`, `logs/HEAD`), so idle sessions are disturbed less often. It would be a guard, not a proof.
- **OD-A9-6. `-d` only.** Recommend keeping the operator's "never `-D`" literally in `forge clean`, pointing merged branches that `-d` refuses to `delphi merge cleanup <n>`. Alternative: let `forge clean` delete with `-D` after the same ancestry proof `merge cleanup` uses. That frees more and asks nothing, but it is the verb the operator excluded.
- **OD-A9-7. The administrator role and the real run.** Recommend: the administrator role runs `--dry-run` and names the command; the orchestrator runs it, as 23.3.5 says. Alternative: amend the role's "changes nothing by itself" so the administrator runs `forge clean` itself, still with no card.
- **OD-A9-8. Approve as written?** Recommend yes, by the operator's words citing the reads (Status paragraph), once a cross-family `red-team` delta read of revision 3 (`since: t_0051`) answers `accept`, or `changes` with no new P0, with the answers above. Under OD-A9-11, Part L may be approved on that read even if Part C draws a new finding.
- **OD-A9-9. The disposable ignored paths.** Removed in revision 3. Ignored files of every kind move with the tree (23.3.3.1), so there is no list of disposable names and no basename rule. Reopen only if the quarantine is dropped.
- **OD-A9-10. Registering a session's worktree.** Recommend not in this amendment: claims and the process scan are the guards, and the quarantine recovers a miss. Propose a `worktree` field on the presence row (a 001 amendment) only if restores from the trash turn out to be frequent.
- **OD-A9-11. Split Part C into its own amendment.** Recommend yes. Part L (23.2, its slices and AC-A9-2 to AC-A9-10, AC-A9-19 to AC-A9-21, AC-A9-30 and AC-A9-31) drew no P0 in t_0051 and relieves load now. Part C's quarantine is new design, more likely to draw findings, and should not hold Part L back. The split is a mechanical move: 23.3, its slices, its criteria and OD-A9-1, 5, 6, 7, 9, 10, 12 and 13 go to a new amendment of spec 135, with the next free id (135-A10 if free), and 23.4 is divided between the two. Answer this before the delta read is requested, so that one read covers both texts. Alternative: keep one amendment, with Part C waiting on Part L's approval.
- **OD-A9-12. Purging without asking.** The purge deletes trash entries older than `trash_keep`, ignored and untracked files included, and GOVERNANCE §5.4 lists deleting untracked data among actions that ask. Recommend: the purge starts every run without `--dry-run`, with `trash_keep` = 7 days and no prompt, under the operator's parity rule (§5.13). Each entry is named in every report for those 7 days, and the host session could delete its own worktree today. Alternatives: purge only when the operator runs `--purge` (the disk then grows until someone does), or a longer `trash_keep`.
- **OD-A9-13. Keep the git registration of a trashed worktree, or drop it.** Recommend keeping it, repaired to the trash path and locked (23.3.3.1): the move is whole, and a restore is a rename back. Cost: trash entries show in `git worktree list`, and the branch stays checked out in the trash until the purge, so it cannot be deleted or checked out elsewhere for 7 days. Alternative: drop it at the move with `git worktree remove` on the missing path. The branch is then freed at once, but the index and per-worktree refs are lost, a restore must rebuild the worktree, and git would delete a directory re-created at the old path.
