---
id: spec-156-pack-cost-report
title: "156: A charter, manifest or skill change is told its pack cost before CI: one measure, a report for any workspace, and a line in the finish step"
author: architect
timestamp: "2026-12-19T00:00:00Z"
status: approved   # by the operator, 2026-12-19
approved_by: operator (approved 2026-12-19, PR #1339, at 32a56d7a8, "approve 099-A1 at 90c42c7d3, 105-A11 at b77c7e440, 155 at 36deb6bb0 and 156 at 32a56d7a8")
reviewed_by: [red-team]   # cross-family red-team reads t_0006 and t_0010 (Copilot, gpt-6.2-sol); no Council or Panel
source_type: internal_generated
confidence: medium   # every code fact below was read at main a6c80e813; the time a base-ref measure takes is not measured
source_mission: 2026-12-19-host-lessons
tags: [packs, sizes, charter, skills, manifests, forge, finish, ci, tooling]
---

# Spec 156: Pack cost before CI

> **Status: approved** by the operator on 2026-12-19 (PR #1339, at 32a56d7a8), in their words: "approve 099-A1 at 90c42c7d3, 105-A11 at b77c7e440, 155 at 36deb6bb0 and 156 at 32a56d7a8". §3 item 3 applies to every Delphi install, and item 4 to any repository with Delphi's layout; items 1, 2, 5 and 6 concern Delphi's own repository, where the pack sizes are pinned by a test. Revised after one cross-family red-team read (§5).

## 1. Scope and problem

Scope: one way to measure what each role's pack costs, read by both the existing size test and a new read-only command, and a report of the change a branch makes before it reaches CI. The bounds themselves do not change, and only the operator raises one.

Every compact pack carries the charter excerpt, the role's manifest body, its heuristics and lessons, and its skill index (spec 106 §3). Any change to those files changes what every host session loads.

**In Delphi's own repository the sizes are pinned** by `crates/delphi/src/pack_size_tests.rs` (at `main` a6c80e813):

- every release role's compact pack at its pin plus 10 percent (`:59`), with the pins in `MEASURED` (`:10-34`); the orchestrator's pin is 26,769 bytes (`:15`);
- the orchestrator's compact pack also under a hard cap of 27,648 bytes (`:82`; spec 106 §11 G1 item 3, Erratum 2). Both checks apply;
- the builder's compact pack at its pin plus 10 percent (`builder_pack_bound`, `:90-93`), each builder skill without a path or topic trigger at 8,192 bytes (`SKILL_BOUND`, `:97`), each skill section at 8,192 (`SECTION_BOUND`, `:95`), and the merge, CI and pull request task at 32,768 (`TASK_BOUND`, `:99`);
- three items over their bound held at a ceiling instead (`OVER_AT_J5`, `:111-115`), the task among them at 59,392 bytes; `budget_faults` (`:121-138`) fails an entry that is back within its bound or no longer measured.

The sizes are printed only with `eprintln!` (`:66`, `:200`, `:230`), which a passing `cargo test` hides. A contributor learns that a change crossed a bound when the test fails, locally or in CI. Host sessions reported that a one-sentence charter change failed CI twice in one day, once on a hold and once on a +10 percent bound, with no warning beforehand (a session report, not checked against CI history).

**Nothing stops a branch from raising its own bound.** The bounds are constants in an ordinary source file; a branch that grows a pack can raise the constant in the same diff, and the test then passes.

**No one Delphi command pushes a branch.** `delphi forge finish` writes the pull-request body and pushes nothing (`crates/delphi/src/finisher.rs`). Branches reach the remote through the contributor's own `git push`, `delphi forge sync --push` (`crates/delphi/src/forge_sync.rs:559`), `delphi merge`'s refresh (`crates/delphi/src/merge/refresh.rs:442`), and the daemon's worktree pull request (`crates/delphi-engine/src/worktree.rs:586`, with hooks off). A check "before the push" has no single place to live.

**In any install** the same question exists without the test: an operator who edits their workspace's charter, a role's lessons or a skill changes what every host session loads, and nothing tells them by how much.

## 2. Non-goals

- No change to any bound or hold (spec 106 §3 item 7, §9 and §14.6 own them).
- No automatic trimming of any text.
- No new merge gate beyond listing one data file in `merge-gates.toml`: the test stays the check.
- No stop at push time (1, last two paragraphs): the report comes earlier and CI decides.

## 3. Design

1. **One budget file, raised only through the operator (Delphi's own repository).**
   - The pins, bounds and holds move from test constants into `crates/delphi/pack-budgets.toml`, size numbers only. Every assertion that is not a number stays in test code: which roles and inputs are measured, the pin plus 10 percent rule, the hard cap rule, and `budget_faults`' rules.
   - The file is listed in `merge-gates.toml`, so a change to it merges only with the operator at a terminal, and it is a change to spec 106 §9, which the operator approves.
   - **A pull request is measured against the base's budgets.** The CI step (in `.github/`, itself a gated path) reads the file at the pull-request event's exact base SHA (`github.event.pull_request.base.sha`), not at a merge base, with `git show <sha>:crates/delphi/pack-budgets.toml`, and passes it to the test, so a raise in the branch does not turn a fail into a pass. After S1 has merged, a missing file at that SHA, or one the CI step cannot read, fails the job; it never falls back to the head's file. A push to `main` and a release build read the file at the commit being built, which reached `main` through the gate. A local `cargo test` reads the working tree's file and says so in its report.
   - This does not make the test tamper-proof: a branch could also change the test code. That is ordinary code review, as today. The file move makes a raise visible and gated; it adds no guard beyond that.
2. **The file is checked as strictly as the constants were.**
   - Keys are unique; a duplicate is an error, not "last one wins".
   - Coverage is exact against lists the test builds independently of the file: the servable roles from the seeded workspace, and the builder's skills, sections and task from its manifest. A measured item with no entry is an error; an entry with nothing measured is an error (stale). `messenger`, which has no pin today, is an explicit entry with no pin.
   - An unknown key or a value that is not a positive integer is an error.
   - Two functions serve the test and the command below alike: `pack_budget::measure(home) -> Vec<Measure>` measures, and `pack_budget::evaluate(measures, budgets) -> Vec<Verdict>` applies every rule and writes every message (over a bound, over a hold, a hold back within its bound, a missing or stale entry). The test asserts that `evaluate` returns no fault; the report prints the same verdicts and messages. Neither has rules or wording of its own, so the two cannot drift.
3. **`delphi packs size [--workspace <name>] [--role <id>] [--json]`, for any install.** It builds each servable role's compact and full pack from the workspace's ratified files and prints `role, compact bytes, full bytes`. It is read-only, writes nothing and needs no daemon. When a budget file applies, it also prints each bound, the headroom and the holds:
   - in Delphi's own repository, `crates/delphi/pack-budgets.toml`;
   - in any other install, only the file `[packs] budgets = "<path>"` names in the operator's config (OD-2). An operator's budgets are advisory: they label lines `over`, and nothing fails, blocks or exits non-zero because of them.
4. **`--against <git-ref>`: blobs as data, nothing checked out or built.** The installed binary reads, with `GIT_NO_LAZY_FETCH=1 git -c core.hooksPath=/dev/null cat-file --batch` (no filters, no textconv, no hooks, no fetch of a missing object from a promisor remote), only blobs at an allowlist of paths in `<ref>`: `GOVERNANCE.md`, `REVIEW.md`, `agents/**`, `skills/**`, `context/heuristics.md`, `themes/**` and the budget file. Before reading an entry it checks the entry's type and mode from the tree (`ls-tree`): only a blob of mode 100644 or 100755 is read; a symlink (mode 120000), a submodule or any other type is refused by name, never followed. An object that is not in the local repository (a shallow or partial clone) fails the command with its path and `fetch the ref first`; nothing is fetched. With a git too old to honour `GIT_NO_LAZY_FETCH`, the command refuses in a partial clone rather than risk a fetch. The pack builder reports every path it read; a path outside the allowlist fails the command as `input not covered: <path>`, so an input the allowlist omits is an error, not a silent gap. It builds both sets of packs in memory with its own pack builder and prints a delta per role and per builder task and skill: `base, head, delta, bound, headroom`, with the bounds from item 1's selection. No program from `<ref>` runs. A line that would fail the test is marked `would fail`, with the test's own message. When `<ref>` has no budget file, the report shows sizes and deltas without bounds and says so.
5. **Where the report shows.**
   - `delphi forge finish --body` measures against the merge base, and labels the table `merge-base comparison (not the CI check, which uses the pull request's base SHA)`, when the diff touches `GOVERNANCE.md`, `REVIEW.md`, `agents/**`, `skills/**`, `context/heuristics.md`, a theme or the budget file, and puts the table in the pull-request body. It reports; it does not stop.
   - `delphi forge preflight <PR>` prints the same table for an open pull request.
   - A diff that changes the budget file, alone or with other files, gets one more line: `pack budgets changed: a change to spec 106 §9; it merges only with the operator at a terminal, and CI measures this branch against the base's budgets until then.`
6. **The test reports headroom.** On failure, the assertion message carries the whole table of sizes and bounds and names the budget file it read (base, commit or working tree), so a CI log shows every near miss at once.

## 4. Simpler alternative considered

**Print the table on success.** Change the test to print its report with `println!` under `--nocapture`, or write it to a file, and tell contributors to run `cargo test -p delphi pack_size` before a charter or skill change. It is nearly free and helps the contributor who remembers to run it. It is not the whole answer because it shows head sizes, not the change a branch makes; it needs a cargo build, which an operator editing their own workspace does not have; nothing reminds anyone to run it; and a branch can still raise its own bound. Item 6 is part of slice S1.

## 5. Options considered and review

1. **A gated budget file, a shared measure, a command and a report (chosen).** Tested by AC-1 to AC-9.
2. **Remove the constraint that sizes are checked only after the change:** a pre-commit hook that runs the measure on every commit touching the listed paths. Rejected because Delphi does not install git hooks in a contributor's repository, the daemon's worktree push turns hooks off, and an operator's workspace has no commits. Its test would be a commit of a grown skill that is refused locally.
3. **Inversion, budgets as data the packs obey:** the pack builder trims the skill index or lessons to fit the bound at serve time. Rejected: it would change what a role is told without anyone seeing it, which is the opposite of the goal. Its test would be a pack that stays under its bound as a skill grows.
4. **Keep the constants in the test** and add only the command and the report. Simpler, but a branch could still raise its own bound unseen, the finding below.

**Cross-family red-team read t_0006** (Copilot carrier, `gpt-6.2-sol`, verdict `changes`), and how each finding was handled:

| Finding | Handling |
| :-- | :-- |
| P0: the branch could raise its own budget | Changed: the file is gated in `merge-gates.toml` and a change to it is a 106 §9 change the operator approves; pull-request CI reads the base's file (3 item 1); AC-7 shows an unapproved raise does not turn a fail into a pass. Operator workspace budgets are advisory (3 item 3). The limit is stated: the test code itself is reviewed as today |
| P0: `--against` must not check out or build | Changed: allowlisted blobs read with `cat-file` as data by the installed binary; no hooks, filters, textconv, symlinks or submodules, and nothing from the ref runs (3 item 4, AC-4) |
| P0: parity of assertions | Changed: unique keys, exact coverage against independently built lists, errors for missing, stale and malformed entries; non-size rules stay in code (3 item 2); AC-8 adds negative migration tests |
| P1: update to the 27,648 cap and 26,769 pin; keep both checks | Changed (1, 3 item 1, AC-2) |
| P1: find the real push caller; `finish --body` does not push; cover budget-only changes | There is no single push caller (1); the stop before push is dropped in favour of a report in `finish` and `preflight`, with CI deciding (3 item 5; OD-1 now asks only whether to report); a budget-only diff gets its own line (AC-5) |
| P1: budget selection for release CI, ordinary installs and a base without the file | Specified in 3 items 1, 3 and 4; AC-9 |

**Cross-family red-team re-read t_0010** (verdict: earlier P0s resolved, no new P0), and how each finding was handled:

| Finding | Handling |
| :-- | :-- |
| P1: CI reads budgets at the event's exact base SHA; label any merge-base comparison; after migration a missing file fails; test it on the CI path | Changed: 3 item 1 names `github.event.pull_request.base.sha` and fails on a missing or unreadable file after S1; `finish` labels its table a merge-base comparison (3 item 5); AC-9 runs the CI step's script against fixtures |
| P1: share assertion evaluation and messages, not just measurement; parity cases for a shrunk hold and an omitted pack input | Changed: `evaluate` holds every rule and message for both (3 item 2); AC-1 covers the shrunk hold; the builder's read list turns an omitted input into `input not covered` (3 item 4, AC-4) |
| P1: missing git objects: no lazy fetch, a clear failure, type and mode checked before reading | Changed: `GIT_NO_LAZY_FETCH=1`, a refusal in a partial clone on an older git, a named failure for an absent object, and an `ls-tree` type and mode check (3 item 4, AC-4) |
| P1: OD-1 says `finish` only reports, with no new stop before push, and workspace budgets stay advisory | Changed (OD-1) |

### 5.1 The transition

S1 introduces the file. Its base has none, so for that one pull request only CI uses the head's file, says so, and the file's entry in `merge-gates.toml` means the operator merges it at a terminal; S1 also must show (AC-2) that every number in the file equals the constant it replaces.

## 6. Acceptance criteria

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-1 | The test and the command read the same budget file, and both get their verdicts and messages from `evaluate`; changing a bound there changes both; for a held item that has shrunk back within its bound, the report and the test give the same "take it out of the holds" message | `pack_budget::tests::one_source_for_test_and_command`, `pack_budget::tests::report_and_test_agree_on_a_shrunk_hold` |
| AC-2 | Every existing assertion of `pack_size_tests.rs` still holds, now reading the file, including the 26,769 pin plus 10 percent and the 27,648 hard cap for the orchestrator; in S1 every number in the file equals the constant it replaces | the existing tests of `pack_size_tests.rs`; `pack_budget::tests::migration_preserves_every_number` |
| AC-3 | `packs size` lists every servable role with compact and full bytes on a fresh `init`, works with no budget file, and an operator's `[packs] budgets` file labels lines `over` without a non-zero exit | `crates/delphi/tests/packs_size.rs` `lists_every_role_and_operator_budgets_are_advisory` |
| AC-4 | `--against` reports a delta per role and marks `would fail` for a change that passes a bound or a hold; it runs no hook (a planted `post-checkout` and a `filter` in `.gitattributes` never run), checks type and mode before reading and refuses a symlink and a submodule in the allowlist by name; in a partial clone missing a blob it fails naming the path and fetches nothing (a stand-in promisor remote records no request); a pack input outside the allowlist fails as `input not covered`; it reads nothing outside the allowlist and leaves the working tree and index unchanged | `packs_size.rs` `against_reads_blobs_as_data` (a fixture charter grown by 2 KiB) |
| AC-5 | `forge finish --body` puts the table in the body when the diff touches the listed paths, adds nothing otherwise, and adds the budget line when the budget file changed, alone or not; `forge preflight` prints the same table | `crates/delphi/src/finisher.rs` `tests::pack_cost_table_for_charter_and_budget_diffs`, `forge_preflight::tests::pack_cost_table` |
| AC-6 | The test's failure message carries the whole table and names the budget file it read | `pack_size_tests::the_failure_message_carries_the_table` |
| AC-7 | A pack grown past its base bound, with the bound raised in the same branch, fails when measured against the base's budgets | `pack_budget::tests::an_unapproved_raise_does_not_pass` |
| AC-8 | A duplicate key, a missing role, a stale role, a missing or stale builder skill, a non-integer value and an unknown key each fail with a message naming it | `pack_budget::tests::malformed_budgets_fail_by_name` |
| AC-9 | Budget selection: the file at the event's base SHA for a pull request, the built commit's file for `main` and a release, the working tree locally, none for an ordinary install without `[packs] budgets`; on the CI path, after S1, a base SHA without the file or with an unreadable one fails | `pack_budget::tests::budget_selection`, and the CI step's own script run in a test against a fixture repository with and without the file |

## 7. Verification Plan

| Item | How it is verified |
| :-- | :-- |
| AC-1, AC-2, AC-6 to AC-9 | unit tests in `crates/delphi`, run with `cargo test --locked -p delphi pack_size` and `pack_budget`; the CI step's script is also run against a fixture repository |
| AC-3, AC-4 | integration tests on a temporary home and a temporary git repository with two commits, a planted hook, a filter and a symlink |
| AC-5 | finisher and preflight tests with a diff that touches `skills/**`, and one that touches only the budget file |
| The CI step | the `.github/` change in S1 is reviewed by the operator at the terminal (a gated path); a pull request in S1's review that raises a bound shows the failure |
| Gates | `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .`, `delphi check spec` on this file, and `cargo test -p delphi --test docs` after S2 adds a command |

## 8. Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| S0 | this text | none | 2 |
| S1 | `pack-budgets.toml` with its checks, `pack_budget::measure` and `evaluate`, the test reads it and reports the table on failure, the CI step that passes the base's file, the `merge-gates.toml` entry | AC-1, AC-2, AC-6 to AC-9 | 6-8 |
| S2 | `delphi packs size` and `--json`, operator budgets, `CMDS`, the generated reference | AC-3 | 4-5 |
| S3 | `--against` from blobs; the `forge finish` and `forge preflight` tables | AC-4, AC-5 | 6-9 |

S1 touches `merge-gates.toml` and `.github/`, both gated paths, so it merges only with the operator at a terminal. S2 and S3 touch no gated path.

## 9. Open decisions

| # | Decision | Recommendation | Reversible |
| :-- | :-- | :-- | :-- |
| OD-1 | `finish` stops on `would fail`, or only reports | only report. `finish` does not push (1), so this spec adds no stop before a push anywhere; CI's pack-size test is the only check that fails, and an operator's workspace budgets stay advisory | yes |
| OD-2 | Offer `[packs] budgets` to operators for their own workspaces | yes, as an advisory report | yes |

## 10. Not verified

- That the pack builder can build from an in-memory file set; S3 may need a file-source seam in it. Not checked.
- That reading blobs and building packs twice is fast enough for `finish` (estimated at seconds, not measured).
- Which pack inputs exist beyond those spec 106 §3 names and the allowlist in 3 item 4. A missed input would not change in `--against`'s base side; AC-4's fixture covers the named ones only.
- How `forge preflight` treats a pull request whose diff touches only the listed paths and cites no spec. S3 must not depend on it.
- That `GIT_NO_LAZY_FETCH` exists in every git Delphi supports; it was added in a recent git release, and the version was not checked. The partial-clone refusal covers an older git.
