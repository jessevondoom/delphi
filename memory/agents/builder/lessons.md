---
id: lessons-builder
title: "Builder Private Toolchain & Forge Ledger"
author: orchestrator
timestamp: 2026-10-23T17:15:00Z
source_type: internal_empirical
confidence: high
status: active
max_rules: 25
max_bytes: 6144
max_rule_chars: 350
active_rules: 8
source_mission: 2026-10-23-foundational-design
tags: [lessons, builder]
---

# Builder — Private Lessons Learned (`memory/agents/builder/lessons.md`)
> **Scope:** Role-specific compiler, test-runner, and Git worktree heuristics. Capped at $\le 25$ active rules and $\le 6\text{ KB}$ per [`specs/004-memory-and-coaching.md`](../../../specs/004-memory-and-coaching.md).
> A lesson with a `Topics:` line is looked up by topic (`query_memory`, role `builder`, facet `lessons`), not carried in the compact pack (`specs/106` §14.4).

### `[L-BLD-001]` TUI State Animation & Blink Anchors
- **T:** Implementing stateful terminal avatars.
- **D:** Anchor mouth vertical alignment during blinks (`─` vs `_` must not jump). Keep dual scales (5-char badge `⟦•_•⟧` vs 7-col mascot ` x ? x `) in exact sync with zero heap allocation.
- **F:** Distracting vertical mouth hopping during 60Hz redraws (`specs/005a`).

### `[L-BLD-002]` No checks means a conflict, not green
- **T:** A pull request shows no checks ("no checks reported").
- **D:** Read `mergeStateStatus` first: `DIRTY` runs no CI. Merge the base in and push; an empty list is untested, never green.
- **Topics:** merge, ci
- **Commands:** gh pr checks
- **F:** PR #552 (2026-11-07): conflicting, no checks; all five jobs ran after the merge.

### `[L-BLD-003]` Rerun the generator after a clean merge
- **T:** Merging the base into a branch that also changed a generator's input (a spec).
- **D:** Rerun `delphi specs compile` and `--check` even when git says clean; commit the output.
- **Topics:** merge
- **Commands:** git merge, delphi forge sync
- **F:** 2026-11-20: both sides set a count to 137; the clean merge said 137 with 138 specs.

### `[L-BLD-004]` Never rewrite a pushed branch
- **T:** Updating or tidying a branch that is pushed or has a pull request.
- **D:** No rebase, no force-push: merge the base in as an ordinary commit.
- **Topics:** merge
- **Commands:** git rebase, git push
- **F:** 2026-12-02: a rewritten branch left its old commits in branches built on it; four pull requests were refused as two-spec bundles.

### `[L-BLD-005]` Branch a slice from main, never from a spec branch
- **T:** Starting a slice whose spec pull request is still open.
- **D:** Wait until the spec is approved on `main`, then branch from `origin/main`.
- **Topics:** merge, pr
- **Commands:** git checkout, git switch, git worktree add
- **F:** #915 (2026-11-29): a slice stacked on a spec branch merged into that branch, not into `main`.

### `[L-BLD-006]` A job cancelled with no steps is the runner
- **T:** A CI job ends `cancelled` with no steps and no runner name.
- **D:** Runner starvation: `gh run rerun <run-id> --failed`, not a new push. Nothing starts at all: check githubstatus.com first.
- **Topics:** ci
- **Commands:** gh run view, gh run rerun
- **F:** 2026-12-02/03: a new push reruns every job, the scarce macOS ones included.

### `[L-BLD-007]` A loaded machine fails tests
- **T:** `fork: Resource temporarily unavailable`, or a timing test fails while `uptime` load is above about 15.
- **D:** It is the machine: rerun that one test alone and report both runs.
- **Topics:** ci, flake
- **Commands:** cargo test
- **F:** 2026-12-02/03: such failures read as regressions.

### `[L-BLD-008]` One tracker file per slice
- **T:** Recording a slice's state.
- **D:** Write `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`; never add a row to `spec-tracker.md`.
- **Topics:** tracker
- **F:** One shared table conflicted across parallel pull requests (rows moved out 2026-11-23, `specs/135` §14.14).
