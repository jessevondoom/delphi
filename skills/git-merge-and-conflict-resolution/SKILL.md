---
name: git-merge-and-conflict-resolution
description: "Bring a branch up to date with its base and resolve merge conflicts without rewriting pushed history. Use when a branch or pull request conflicts, or breaks after a merge."
authorized_agents:
  - builder
input_schema:
  type: object
  required: ["branch"]
  properties:
    branch:
      type: string
      description: "PR branch to bring up to date, in its own worktree"
    base:
      type: string
      description: "Base branch (default main)"
output_schema:
  type: object
  required: ["result"]
  properties:
    result:
      type: string
      description: "What conflicted, how each file was resolved, the gate results, or a needs-human stop with the reason"
required_permissions:
  - read:all
  - write:worktree
  - shell:scoped_scripts
---
# Git Merge and Conflict Resolution

This skill is advice. It grants no permission: merging to the base branch stays the operator's.

## When to use
- A pull request conflicts with its base (`DIRTY`), or breaks after the base was merged in. Behind alone needs nothing.
- In everyday words: two people edited the same lines, combine both changes, branch out of date, main moved on.

## First principles
- Follow the project's own way of updating branches where it has one. Without one, never rebase a branch that has been pushed or has a PR (see "Safety rules").
- **Update a branch only when it conflicts with its base** (`gh pr view <PR> --json mergeStateStatus` reads `DIRTY`) **or breaks after a merge.** Behind alone: do nothing, unless the project requires branches to be up to date; a needless update only spends a CI run.
- To update, merge the base **into** the branch (`git fetch origin`, then `git merge origin/<base>`) and push the result as an ordinary commit.
- One worktree, one branch: work only in your own worktree.

## Steps
Look before touching:
1. `git fetch origin`, then dry-run: `git merge-tree --write-tree HEAD origin/<base>` (changes neither work tree nor index; add `--name-only` for just the paths). Read the exit status, not the file list: 0 is clean, 1 is conflicted, anything else an error (git-merge-tree(1), OUTPUT; tested on git 2.40.0).
2. Merge for real: `git merge origin/<base>`. List the unmerged paths with `git diff --name-only --diff-filter=U`; see each side's commits with `git log --merge -p -- <path>`.
3. Optional: `git config merge.conflictStyle zdiff3` (this worktree only) shows the original text between `|||||||` and `=======`, so it is clear what each side changed (git-config(1); `zdiff3` needs git 2.35 or later).
4. `gh pr checks` printing nothing usually means GitHub could not build the merge ref because the PR conflicts, so no checks ran; fix the conflict and push, and the checks start by themselves (likely, not proven: GitHub's documentation was not consulted). Check `gh pr view <PR> --json mergeable,mergeStateStatus` before concluding CI is simply not configured.

## Decision table
Run the project's gates ("After the fix") every time.

| Situation | Do | Never |
| :-- | :-- | :-- |
| Two branches both appended to one file, e.g. a ledger or a list | Keep both additions, in order. A table row stays directly under its table, no blank line or text between rows. | Keep one side; leave a row stranded below prose. |
| A module or import list | Keep both sides' lines (sorted as the file sorts them), then build. | Keep one side, or leave markers in. |
| A generated file | Take either side to clear the markers, regenerate with the project's own command, commit the output. | Hand-merge the text. |
| A lock file (`Cargo.lock`, `package-lock.json`) | Take the base's version: `git checkout --theirs <file>` while merging the base into your branch (`--theirs` is the side merged in; tested on git 2.40.0: `main`'s content, `--ours` the feature's). If a manifest changed on your branch, let the package manager re-resolve and check the lock diff is only what you meant. | Hand-edit the lock, or update every dependency. |
| Text merges cleanly but a test or the build then fails | Treat it as a conflict (real case: another change added a one-line `#[cfg(test)] const` early in a file and a source-scanning test then found zero items). Read the failure, fix the cause, add nothing else. | Push because git said "clean". |
| A semantic conflict: both sides changed meaning (same function, rule or name, different intent) | Stop. Read both intents (`git log --merge`, the specs). Write the combined behaviour by hand, with a test. If both intents cannot hold, mark needs-human. | Pick a side by file (`-X ours`, `-X theirs`, `checkout --ours` on code). |
| Branch only behind, no conflict, nothing broken | Nothing; it merges as it is. | Merge the base in "to be safe"; rebase. |
| Two branches each added an input to a generator; the merge is clean, but a generated line both changed the same way is now stale | Always rerun the generator after merging the base in, conflict or not, and commit its output. | Trust "clean" for a generated file. |
| A file deleted on one side and edited on the other, or a rename | Decide with the owning commit's message in hand; if unsure, needs-human. | Re-add the file to make the conflict go away. |

## Hard stops: mark needs-human and do not push
- The conflict touches a file that decides what may merge or how agents behave: CI configuration, review rules, `AGENTS.md`, a dependency policy or an approved spec.
- More than 10 files conflict.
- Tests fail after a resolution you believe is correct.
- You cannot tell what either side meant.
Say which stop applied, the files, and what you tried. Leave the merge uncommitted or `git merge --abort`; abort only a merge you started.

## Safety rules
- Never `git push --force` or `--force-with-lease` to a shared or any pushed branch, and never rebase one: other branches may already be built on it, and a rewrite leaves its old commits in theirs.
- Never `git reset --hard` or `git checkout .` in a worktree holding uncommitted work you did not make.
- Never delete a branch whose commits are not in the base. Never touch another worktree.
- Undo a merge on a shared branch with `git revert -m 1 <merge>`, not reset. Reverting a merge declares you will never want its tree changes, so a later re-merge of that branch brings in only newer commits (git-revert(1), `-m`); say so in the message.
- `git reflog` finds a commit you lost locally; recover with a new branch at that commit.
- `git rerere` is optional and local to one clone; do not rely on it, and still run the gates after it replays a resolution.

## After the fix
1. Run the project's full tests and lints and read their output.
2. Commit the merge (keep the default "Merge ..." message, listing each resolved file and how), push an ordinary commit, and record the conflicted files, the resolution per file, the gate results and anything skipped.

## Cleanup after a PR has merged
- Delete the remote branch only if the PR is merged and you are allowed to (the operator may reserve deletion).
- `git branch -d <branch>` (lowercase; it refuses an unmerged branch). Never `-D` to get past that refusal.
- `git worktree list --porcelain`, find the branch's worktree, then `git worktree remove <path>`. Skip any worktree that is `locked` or has uncommitted changes (`remove` refuses both without force; do not force). Then `git worktree prune`.

## Done when
The branch contains the base, the gates pass with output read, the push was an ordinary commit, and the record is true. Or a needs-human stop is reported with its reason.

## Pitfalls
- "Clean merge" taken as "correct merge"; a generated file resolved by hand; a pushed branch rebased "just to tidy"; `--ours`/`--theirs` on code called resolved.

## Unverified
Sources: git 2.40.0 manual pages (`git-merge-tree`, `git-revert`, `git-branch`, `git-worktree`, `merge.conflictStyle` in `git-config`); two behaviours tested in a scratch repository on git 2.40.0 on 2026-11-07 (marked "tested"). The Pro Git book and GitHub's merge-queue documentation were not fetched.

From general knowledge, unchecked; confirm before relying on it: the `git rerere`, `git rebase` and `git reflog` advice; `zdiff3` needing git 2.35; GitHub merge-queue behaviour and the cause of an empty `gh pr checks`; anything on git older than 2.38 (no `git merge-tree --write-tree`).
