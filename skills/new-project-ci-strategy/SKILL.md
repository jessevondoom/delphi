---
name: new-project-ci-strategy
description: "CI and merge strategy for a new project or repository that many agents build in parallel: a checklist and templates, each marked measured or recommended. Use when setting up CI for a new project."
authorized_agents:
  - builder
input_schema:
  type: object
  required: ["question"]
  properties:
    question:
      type: string
      description: "What to set up or decide for the new project's CI, gates or merges"
    project:
      type: string
      description: "The new project's path, for example `specs/external/<project>/`"
output_schema:
  type: object
  required: ["answer"]
  properties:
    answer:
      type: string
      description: "The plan, each item adopted with its template adapted or rejected with a reason, marked measured or recommended, and what is left to the operator"
required_permissions:
  - read:all
  - write:worktree
load_when:
  paths: ["specs/external/**"]
  topics: ["new-project"]
---
# New-Project CI Strategy

Many agents pushing to one new repository make CI the bottleneck, and the main risks are that a missing check looks green and that shared files conflict. This skill is a checklist for such a project, with templates in `templates/new-project-ci.md`. It was part B of `agentic-ci-cd-strategy` (spec 106 §14.3); a reference such as (A1) below points at that skill, which covers Delphi's own repository.

This skill is advice and grants no permission. Agents never merge on their own, and paths that decide what may merge need the operator.

## When to use
- When you plan CI, merge rules or parallel-agent conventions for a new project or repository (`specs/external/<project>/`, a new repository).
- Not for Delphi's own repository: that is `agentic-ci-cd-strategy`.

## A new project (`specs/external/<project>/`, a new repository)

Start from `templates/new-project-ci.md`. It has a checklist and short templates written in generic terms (no Delphi job or path names). The principles, each marked **measured** (Delphi has numbers for it) or **recommended** (reasoned, not measured here):

1. **One aggregate required check** that needs every job and judges skips itself. *Recommended.* It removes the rename and skip traps (A1).
2. **Expensive jobs only on ready PRs**, with the cheap full test run on drafts. *Measured:* with this and related changes, PR CI p50 fell from 31.5 to 19.5 min, p95 from 68.6 to 26.8 min, and the macOS queue p95 from 39.4 to 2.5 min. Several changes landed together, so their effects are not separated.
3. **Build once, test in shards** on the scarce platform. *Measured:* the macOS critical path fell from 21.0 to 16.3 min (one run) for about 9% more macOS minutes.
4. **A docs-only "changes" job that fails closed**, with a short allow list, and a fast path for spec and docs PRs that skips the build and test jobs. *Recommended* (no measurement yet).
4a. **Optimistic merging** when CI is the bottleneck: no "branch must be up to date" rule, the scarce platform only after the merge and on batches, a revert when the main branch goes red. *Recommended* (Delphi adopted it on 2026-12-03, unmeasured).
5. **Retry a failing test once, record the flaky ones, and give repeat offenders an owner.** *Measured:* `main` was red on 20.7% of its runs over ten days, and about two thirds of the failures that could be classified were flakes.
6. **Outside events on a schedule**, not on every PR. *Measured:* they caused 9 of 40 red `main` runs.
7. **One file per entry** for every shared ledger (changelog, tracker, generated indexes). *Measured:* in ten days, 288 of 804 commits edited the one tracker file, 76 edited the changelog and 162 edited a group page.
8. **Generated files:** commit them and verify them in CI when reviewers need the diff, or build them on demand when they conflict often. Never resolve a generated file by hand. *Recommended.*
9. **A conflict label**, because a conflicting PR runs no CI and shows no red. *Recommended.*
10. **Batch merges:** use GitHub's merge queue if the repository is owned by an organization (it is not offered on a user-owned repository), otherwise rollup PRs. *Measured:* bundled slices needed 0.95 runs per slice against 1.66 for single slices. Rollup throughput is not measured yet.
11. **Stacked PRs** need retargeting and a rerun after their base merges. *Recommended.*
12. **Claims with leases** for parallel agents, so that two sessions do not build the same thing or take the same number. *Recommended*: the mechanism is Delphi's design, and it is too new to have measurements.
13. **The authority rule:** agents open PRs and never merge them, and changes to gate paths (CI config, ruleset, review rules) need a human. *Charter rule*, not a measurement.

Write the project's version of these into its own spec before building (No Spec, No Build applies to `specs/external/<project>/`). Mark each choice as measured or recommended there too.


## Done when
- Each item of the checklist in `templates/new-project-ci.md` is either adopted, with its template adapted, or rejected with a reason, and the project's spec records which.

## Pitfalls
- Copying Delphi's names into a new project's CI.
- Reading an empty check list, or a skipped required check, as green.
- Adding a new shared append-only file, or hand-merging a generated one.
- Treating a "measured" item as proven for the new project: one project measured it; measure it again before you rely on it.
