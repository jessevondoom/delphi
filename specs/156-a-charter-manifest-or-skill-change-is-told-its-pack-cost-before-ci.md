---
id: spec-156-pack-cost-report
title: "156: A charter, manifest or skill change is told its pack cost before CI: one measure, a report for any workspace, and a line in the finish step"
author: architect
timestamp: "2026-12-19T00:00:00Z"
status: draft
reviewed_by: []   # no Council, Panel or cross-family read yet
source_type: internal_generated
confidence: medium   # every code fact below was read at main 3f1ec1fa7; the time a base-ref measure takes is not measured
source_mission: 2026-12-19-host-lessons
tags: [packs, sizes, charter, skills, manifests, forge, finish, ci, tooling]
---

# Spec 156: Pack cost before CI

> **Status: draft.** Nothing here may be built before the operator approves it. Parts 3.2 and 3.4 apply to every Delphi install; parts 3.1, 3.3 and 3.5 concern Delphi's own repository, where the pack sizes are pinned by a test.

## 1. Scope and problem

Scope: one way to measure what each role's pack costs, read by both the existing size test and a new read-only command, and a report of the change a branch makes before it reaches CI. The bounds themselves do not change.

Every compact pack carries the charter excerpt, the role's manifest body, its heuristics and lessons, and its skill index (spec 106 §3). Any change to those files changes what every host session loads.

**In Delphi's own repository the sizes are pinned** by `crates/delphi/src/pack_size_tests.rs` (at `main` 3f1ec1fa7):

- every release role's compact pack at its measured size plus 10 percent (`:57`), with the measured sizes in `MEASURED` (`:10-33`);
- the orchestrator's compact pack at 26,624 bytes (`:80`);
- the builder's compact pack at its pin plus 10 percent (`builder_pack_bound`, `:87-90`), each builder skill without a path or topic trigger at 8,192 bytes (`SKILL_BOUND`, `:94`), each skill section at 8,192 (`SECTION_BOUND`, `:92`), and the merge, CI and pull request task at 32,768 (`TASK_BOUND`, `:96`);
- three items over their bound held at a ceiling instead (`OVER_AT_J5`, `:108-112`), the task among them at 59,392 bytes.

The sizes are printed only with `eprintln!` (`:64`, `:197`, `:227`), which a passing `cargo test` hides. A contributor learns that a change crossed a bound when the test fails, locally or in CI. Host sessions reported that a one-sentence charter change failed CI twice in one day, once on a hold and once on a +10 percent bound, with no warning beforehand (a session report, not checked against CI history).

**In any install** the same question exists without the test: an operator who edits their workspace's charter, a role's lessons or a skill changes what every host session loads, and nothing tells them by how much.

## 2. Non-goals

- No change to any bound or hold (spec 106 §3 item 7, §9 and §14.6 own them).
- No automatic trimming of any text.
- No new gate in CI: the test stays the gate.

## 3. Design

1. **One measure, one budget file (Delphi's own repository).** The measured sizes, bounds and holds move from test constants into `crates/delphi/pack-budgets.toml`: per role, its measured size and bound; per builder task and skill, its bound and hold. The test and the command below both read it through one function, `pack_budget::measure(home, budgets) -> Vec<Measure>`, so the two cannot drift. The test keeps every assertion it has today, including the rule that an `OVER_AT_J5` entry already within its bound fails until it is removed (`budget_faults`, `pack_size_tests.rs:118-135`).
2. **`delphi packs size [--workspace <name>] [--role <id>] [--json]`, for any install.** It builds each servable role's compact and full pack from the workspace's ratified files and prints `role, compact bytes, full bytes`. When a budget file applies (Delphi's own repository, or `[packs] budgets = "<path>"` in the operator's config, OD-2), it also prints each bound, the headroom and the holds. It is read-only, writes nothing and needs no daemon.
3. **`--against <git-ref>`, in a repository that seeds packs** (Delphi's own, or one with a `delphi init`-compatible layout). It builds the packs from a temporary checkout of `<ref>` and from the working tree, with the same `init` the test uses, and prints a delta per role and per builder task and skill: `base, head, delta, bound, headroom`. A line that would fail the test is marked `would fail`, with the test's own message.
4. **In the finish step.** `delphi forge finish --body` runs the measure against the merge base when the diff touches `GOVERNANCE.md`, `REVIEW.md`, `agents/**`, `skills/**`, `context/heuristics.md` or a theme, prints the table, and puts it in the pull-request body. A `would fail` line stops `finish` before the push, with `next: trim, or measure again and update pack-budgets.toml and spec 106 §9`. `delphi forge preflight` prints the same table for an open pull request.
5. **The test reports headroom.** On failure, the assertion message carries the whole table of head sizes and bounds, so a CI log shows every near miss at once, not only the first.

## 4. Simpler alternative considered

**Print the table on success.** Change the test to print its report with `println!` under `--nocapture`, or write it to a file, and tell contributors to run `cargo test -p delphi pack_size` before a charter or skill change. It is nearly free and helps the contributor who remembers to run it. It is not the whole answer because it shows head sizes, not the change a branch makes; it needs a cargo build, which an operator editing their own workspace does not have; and nothing reminds anyone to run it. Item 5 is part of slice S1.

## 5. Options considered

1. **A shared measure, a command and a finish-step line (chosen).** Conventional; tested by AC-1 to AC-6.
2. **Remove the constraint that sizes are checked only after the change:** a pre-commit hook that runs the measure on every commit touching the listed paths. Rejected as the default because Delphi does not install git hooks in a contributor's repository, and an operator's workspace has no commits. Its test would be a commit of a grown skill that is refused locally.
3. **Inversion, budgets as data the packs obey:** the pack builder trims the skill index or lessons to fit the bound at serve time. Rejected: it would change what a role is told without anyone seeing it, which is the opposite of the goal. Its test would be a pack that stays under its bound as a skill grows.

## 6. Acceptance criteria

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-1 | The test and the command read the same budget file; changing a bound there changes both | `pack_budget::tests::one_source_for_test_and_command` |
| AC-2 | Every existing assertion of `pack_size_tests.rs` still holds, now reading the file | the existing tests of `pack_size_tests.rs` |
| AC-3 | `packs size` lists every servable role with compact and full bytes on a fresh `init`, and works in a workspace with no budget file | `crates/delphi/tests/packs_size.rs` `lists_every_role_without_budgets` |
| AC-4 | `--against` reports a delta per role and marks `would fail` for a change that passes a bound or a hold | `packs_size.rs` `against_marks_a_change_that_would_fail` (a fixture charter grown by 2 KiB) |
| AC-5 | `forge finish --body` puts the table in the body when the diff touches the listed paths, adds nothing otherwise, and stops before the push on `would fail` | `crates/delphi/src/finisher.rs` `tests::pack_cost_table_for_charter_diffs` |
| AC-6 | The test's failure message carries the whole table | `pack_size_tests::the_failure_message_carries_the_table` |

## 7. Verification Plan

| Item | How it is verified |
| :-- | :-- |
| AC-1, AC-2, AC-6 | unit tests in `crates/delphi`, run with `cargo test --locked -p delphi pack_size` and `pack_budget` |
| AC-3, AC-4 | integration tests on a temporary home and a temporary git repository with two commits |
| AC-5 | a finisher test with a stand-in gate runner and a diff that touches `skills/**` |
| Gates | `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .`, `delphi check spec` on this file, and `cargo test -p delphi --test docs` after S2 adds a command |

## 8. Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| S0 | this text | none | 2 |
| S1 | `pack-budgets.toml`, `pack_budget::measure`, the test reads it and reports the table on failure | AC-1, AC-2, AC-6 | 4-6 |
| S2 | `delphi packs size` and `--json`, `CMDS`, the generated reference | AC-3 | 4-5 |
| S3 | `--against`; the `forge finish` and `forge preflight` lines | AC-4, AC-5 | 5-8 |

S1 touches only test code and a data file in `crates/delphi`. None of the slices touches a path in `merge-gates.toml`.

## 9. Open decisions

| # | Decision | Recommendation | Reversible |
| :-- | :-- | :-- | :-- |
| OD-1 | `finish` stops on `would fail`, or only warns | stop | yes |
| OD-2 | Offer `[packs] budgets` to operators for their own workspaces | yes, as a read-only report | yes |

## 10. Not verified

- That building packs from a temporary checkout of the base is fast enough for `finish` (estimated at seconds, not measured).
- Which pack inputs exist beyond those spec 106 §3 names. The command measures built packs, not files, so a missed input still shows in the numbers.
- How `forge preflight` treats a pull request whose diff touches only the listed paths and cites no spec. S3 must not depend on it.
- The current size of the merge, CI and pull request task against its 59,392-byte hold. The comment at `pack_size_tests.rs:17-19` records 59,379 and then 58,943; the pull request that files this spec records the size the test measured on that day.
