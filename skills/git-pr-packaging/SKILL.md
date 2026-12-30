---
name: git-pr-packaging
description: "Prepare finished work for code review: small commits, a clean diff, and a pull request description that says what was checked and what was not. Use when a branch is ready to be reviewed."
authorized_agents:
  - builder
input_schema:
  type: object
  required: ["branch"]
  properties:
    branch:
      type: string
      description: "Task branch to package"
    spec:
      type: string
      description: "Spec the work implements"
output_schema:
  type: object
  required: ["pr"]
  properties:
    pr:
      type: string
      description: "Prepared commit series and PR description"
required_permissions:
  - read:all
  - write:worktree
  - shell:scoped_scripts
---
# Git and PR Packaging

A reviewer should be able to understand the change from the commits and the description alone.

## When to use
- The task's tests are green and the work is ready for review.
- Pushing, opening a PR and merging are outward-facing: do them only when the task or the operator authorizes it.
- In everyday words: get the branch ready, submit my changes, open a PR, for a colleague to look at, commit message.

## Steps
0. Before any work: branch from the up-to-date base branch. A pull request stacked on another branch lands on that branch, not on the base, unless it is retargeted.
1. Read your own diff first. Remove debug output, stray files, commented-out code, and anything unrelated.
2. Search the diff for secrets, tokens and absolute home paths. Remove them.
3. Split into atomic commits: each builds and passes tests on its own, with a message saying why.
4. Link the issue or spec the change answers, in the form the project uses.
5. Write the description: what changed, why, how it was verified (commands and results, including anything skipped), and risks. Where a spec or a list of acceptance criteria applies, add:
   - a table `| Criterion | Test or check | Result |`, one row per criterion the slice closes; a result is `pass`, `fail`, `not run`, `not run live` or `not verified`;
   - `Deviations:` `none`, or each place the build departed from the spec text;
   - `Follow-ups:` ideas outside this slice.
6. Report failures plainly. Do not describe a check as passing unless you ran it and read the output.
7. After pushing, read the checks and the merge state (on GitHub, `gh pr view <PR> --json statusCheckRollup,mergeStateStatus`). An empty check list means untested, not green: a pull request that conflicts may run no CI. `DIRTY` needs the base merged in (`git-merge-and-conflict-resolution`). Merging is the operator's.

## Done when
The diff contains only intended changes, each commit stands alone, and the description's verification claims are all true.

## Pitfalls
- A giant commit titled "fixes"; leaving out the test you did not run; pushing to a protected branch or force-pushing.
