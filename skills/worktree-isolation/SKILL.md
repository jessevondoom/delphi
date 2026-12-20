---
name: worktree-isolation
description: "Create and prune isolated git worktrees for a task so builds never touch the operator's checkout. Use before any code change."
authorized_agents:
  - builder
input_schema:
  type: object
  required: ["task"]
  properties:
    task:
      type: string
      description: "Task id the worktree serves"
    spec:
      type: string
      description: "Approved spec the task implements"
output_schema:
  type: object
  required: ["worktree"]
  properties:
    worktree:
      type: string
      description: "Path of the isolated worktree"
    branch:
      type: string
      description: "Branch created for the task"
required_permissions:
  - read:all
  - write:worktree
  - shell:scoped_scripts
---
# Worktree Isolation

Every code change happens in a worktree made for that task. The operator's checkout is not a workspace.

## When to use
- Before any edit to project code, and again when a task is resumed or retried.

## Steps
1. Confirm the task links an `approved` spec. If not, stop (No Spec, No Build).
2. Create the worktree on a fresh branch named for the task, from the project's current base branch. Use the runtime's worktree facility rather than raw `git` on the shared checkout.
3. Work only inside it. Keep ports, caches and environment files local to it so parallel tasks cannot collide.
4. Never write the shared `.git` directory or another worktree.
5. When the task merges or is abandoned, prune the worktree and delete its branch only after the merge is confirmed.
6. Do not use a bare `git stash` in a repository with other worktrees: the stack is shared.

## Cleaning merged worktrees
`delphi forge clean` (specs/135 §24) reports each worktree of the project as `remove` or `keep: <reason>`, and each build cache under `[forge] cache_globs` as `remove-cache` or `keep-cache`, with one printed line per removable row. Delphi deletes nothing; you run the lines.
- **After each of your merges**, run `delphi forge clean`, then its printed lines.
- **On demand**, when the operator asks for a clean.
- **Before taking a build slot**, run it; when a disk line shows `above_limit: true`, run the printed lines before building, and **per mount**: only the `remove` and `remove-cache` rows on the mount that is above the limit.
- Run the printed lines **only from the host's own shell, never through a Delphi tool or seat**, straight after the report. Each starts with a read-only `--check` that refuses if anything changed.
- Act on **only `remove` rows** (and `remove-cache` rows). Touch nothing else: no `keep` rows, no `target/` inside a kept worktree, no other project, no `git worktree prune`, no branch deletion.

## Done when
Edits exist only on the task branch in the task worktree and the original checkout shows no change.

## Pitfalls
- Deleting a branch before its merge is confirmed.
- Starting from a stale base: fetch first.
