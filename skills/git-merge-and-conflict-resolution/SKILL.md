---
name: git-merge-and-conflict-resolution
description: "Update a PR branch by merging the base in and resolve conflicts without rewriting pushed history. Use when a PR conflicts with its base or breaks after a merge; behind alone needs nothing."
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
load_when:
  commands:
    - "git merge#In this repository: run `delphi forge sync`, act on its `next`"
    - "git rebase#In this repository: run `delphi forge sync`, act on its `next`"
    - "delphi forge sync#In this repository: run `delphi forge sync`, act on its `next`"
---
# Git Merge and Conflict Resolution

This skill is advice. It grants no permission: the builder still cannot merge to the base branch or run `gh pr merge`.

## When to use
- A pull request conflicts with its base (`DIRTY`), or breaks after the base was merged in. Behind alone needs nothing.

## In this repository: run `delphi forge sync`, act on its `next`
Run `delphi forge sync` in your worktree (add `<PR>` to check the branch is that pull request's head). It merges `main` in, settles `compiled/`, `docs/reference/` and your own tracker file by rule, regenerates, and leaves only code conflicts for you; resolve those by the decision table below. `--continue` finishes, `--abort` undoes a merge it started, `--push` pushes the merge commit (`specs/135` §15.3). Act on its `next`:

| Sync says (exit) | Do |
| :-- | :-- |
| synced or already current (0) | Push (`git push`, or run it with `--push`), then `delphi forge preflight <PR>`. |
| code conflicts listed, `next` `delphi forge sync --continue` (1) | Resolve only those, by the decision table, then `delphi forge sync --continue`. |
| a hard stop: more than 10 code conflicts or a gate path, `who: operator` (1) | `delphi forge sync --abort`, then report needs-human ("Hard stops"). |
| a refusal: uncommitted changes, a detached head, a base branch, another branch's pull request (1) | Do what `say` says (commit, switch, use the right worktree), then run sync again. |
| the change widened, or the regeneration failed (1) | Read the files it names; fix the cause, then `delphi forge sync --continue`. |
| git or `gh` failed (4) | Fix what it names and run it again; otherwise "When the command cannot run". |

## First principles
- This repository merges pull requests with **merge commits** ("Merge pull request #N"). Never rebase a branch that has been pushed or has a PR (see "Safety rules").
- **Update a branch only when it conflicts with its base** (`gh pr view <PR> --json mergeStateStatus` reads `DIRTY`) **or breaks after a merge.** Behind alone: do nothing. Strict mode is off (`specs/094` §20.2), so a pull request merges on its own green CI and a needless update only spends a CI run.
- To update, merge the base **into** the branch (`git fetch origin`, then `git merge origin/<base>`) and push the result as an ordinary commit.
- One worktree, one branch: work only in your own worktree.

## When the command cannot run
For other repositories, or when sync exits 4 and cannot be made to run. Look before touching:
1. `git fetch origin`, then dry-run: `git merge-tree --write-tree HEAD origin/<base>` (changes neither work tree nor index; add `--name-only` for just the paths). Read the exit status, not the file list: 0 is clean, 1 is conflicted, anything else an error (git-merge-tree(1), OUTPUT; tested on git 2.40.0).
2. Merge for real: `git merge origin/<base>`. List the unmerged paths with `git diff --name-only --diff-filter=U`; see each side's commits with `git log --merge -p -- <path>`.
3. Optional: `git config merge.conflictStyle zdiff3` (this worktree only) shows the original text between `|||||||` and `=======`, so it is clear what each side changed (git-config(1); `zdiff3` needs git 2.35 or later).
4. `gh pr checks` printing nothing usually means GitHub could not build the merge ref because the PR conflicts, so no checks ran; fix the conflict and push, and the checks start by themselves (lesson topic `merge`; GitHub's documentation was not consulted, so the cause is likely, not proven). Check `gh pr view <PR> --json mergeable,mergeStateStatus` before concluding CI is simply not configured.

## Decision table
Conflicts this repository has had. In this repository, `delphi forge sync` first and resolve only what it lists; run the gates ("After the fix") every time.

| Situation | Do | Never |
| :-- | :-- | :-- |
| Two branches both appended to one file, e.g. a ledger or a list (slices are not: each has its own tracker file, lesson topic `tracker`) | Keep both additions, in order. A table row stays directly under its table, no blank line or text between rows. | Keep one side; leave a row stranded below prose. |
| A module or import list, e.g. `crates/delphi-engine/src/lib.rs` | Keep both `mod` / `use` lines (sorted as the file sorts them), then build. | Keep one side, or leave markers in. |
| A generated file: `docs/reference/*` and anything else AGENTS.md lists as generated | Take either side to clear the markers, regenerate with the AGENTS.md commands (`docs cli`, `docs man`, `docs catalog`), commit the output. | Hand-merge the text. |
| `Cargo.lock` | Take the base's version: `git checkout --theirs Cargo.lock` while merging the base into your branch (`--theirs` is the side merged in; tested on git 2.40.0: `main`'s content, `--ours` the feature's). If a manifest changed on your branch, let cargo re-resolve (`cargo metadata` or a build) and check the lock diff is only what you meant. Build with `--locked`. | Hand-edit the lock, or run `cargo update`. |
| Text merges cleanly but a test or the build then fails | Treat it as a conflict (real case: another change added a one-line `#[cfg(test)] const` early in a file and a source-scanning test then found zero items). Read the failure, fix the cause, add nothing else. | Push because git said "clean". |
| A semantic conflict: both sides changed meaning (same function, rule or name, different intent) | Stop. Read both intents (`git log --merge`, the specs). Write the combined behaviour by hand, with a test. If both intents cannot hold, mark needs-human. | Pick a side by file (`-X ours`, `-X theirs`, `checkout --ours` on code). |
| Branch only behind, no conflict, nothing broken | Nothing; it merges as it is (`specs/094` §20.2). | Merge the base in "to be safe"; rebase. |
| A pull request conflicts only in `compiled/` or `compiled/groups.toml` | `delphi merge refresh <PR>`: it merges the base in, settles those two by rule, reruns the spec compile and pushes one plain commit. Resolve by hand only what it refused (its `refresh-refused` entry names the paths; `delphi merge fix <PR>` hands that to you). | Hand-merge `compiled/specs/`; force-push. |
| Two branches each added a spec (or any generator input); the merge is clean, but a generated line both changed the same way is now stale (lesson topic `merge`) | Always rerun the generator after merging the base in, conflict or not (`delphi specs compile`, then `delphi specs compile --check`; `refresh` does this), and commit its output. | Trust "clean" for a generated file. |
| A file deleted on one side and edited on the other, or a rename | Decide with the owning commit's message in hand; if unsure, needs-human. | Re-add the file to make the conflict go away. |
| Your pull request was in a rollup (`delphi merge` on two or more, batching by default, or `--auto --batch`) and has a `rollup-red` or `rollup-refused` entry | `delphi merge fix <PR>` hands it to you: reproduce on your branch with the current base merged in (for "red together, green apart", also with the other pull requests the entry names), fix with ordinary commits, run the gates, push, then `delphi merge fix <PR> --done`. The next batch takes it again. | Push to a `delphi-rollup/*` branch, edit or reopen a rollup, or queue one. |

## Hard stops: mark needs-human and do not push
- The conflict touches a governed or gate file: `GOVERNANCE.md`, `REVIEW.md`, `AGENTS.md`, `context/heuristics.md`, `.github/**`, `deny.toml`, or an approved spec under `specs/`.
- More than 10 files conflict.
- Tests fail after a resolution you believe is correct.
- You cannot tell what either side meant.
Say which stop applied, the files, and what you tried. Leave the merge uncommitted or `git merge --abort`; abort only a merge you started.

## Safety rules
- Never `git push --force` or `--force-with-lease` to a shared or any pushed branch, and never rebase one: other branches may already be built on it, and a rewrite leaves its old commits in theirs (lesson topic `merge`).
- Never `git reset --hard` or `git checkout .` in a worktree holding uncommitted work you did not make.
- Never delete a branch whose commits are not in the base. Never touch another worktree.
- Undo a merge on a shared branch with `git revert -m 1 <merge>`, not reset. Reverting a merge declares you will never want its tree changes, so a later re-merge of that branch brings in only newer commits (git-revert(1), `-m`); say so in the message.
- `git reflog` finds a commit you lost locally; recover with a new branch at that commit.
- `git rerere` is optional and local to one clone; do not rely on it, and still run the gates after it replays a resolution.

## After the fix
With `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`:
1. `cargo test --workspace --locked`
2. `cargo clippy --workspace --all-targets --locked -- -D warnings`
3. `cargo run -q --locked -p delphi -- lint --repo .`
4. Commit the merge (keep the default "Merge ..." message, listing each resolved file and how), push an ordinary commit, and record the conflicted files, the resolution per file, the gate results and anything skipped.

## Cleanup after a PR has merged
- Delete the remote branch only if the PR is merged and you are allowed to (the operator may reserve deletion).
- `git branch -d <branch>` (lowercase; it refuses an unmerged branch). Never `-D` to get past that refusal.
- `git worktree list --porcelain`, find the branch's worktree, then `git worktree remove <path>`. Skip any worktree that is `locked` or has uncommitted changes (`remove` refuses both without force; do not force). Then `git worktree prune`.

## Done when
The branch contains the base, the gates pass with output read, the push was an ordinary commit, and the record is true. Or a needs-human stop is reported with its reason.

## Pitfalls
- "Clean merge" taken as "correct merge"; a generated file resolved by hand; a pushed branch rebased "just to tidy"; `--ours`/`--theirs` on code called resolved.

## Unverified
Sources: git 2.40.0 manual pages (`git-merge-tree`, `git-revert`, `git-branch`, `git-worktree`, `merge.conflictStyle` in `git-config`); two behaviours tested in a scratch repository on git 2.40.0 on 2026-11-07 (marked "tested"). This repository's history is in the builder's lessons (`query_memory`, role `builder`, facet `lessons`, query `merge`; `specs/106` §14.4). The Pro Git book and GitHub's merge-queue documentation were not fetched.

From general knowledge, unchecked; confirm before relying on it: the `git rerere`, `git rebase` and `git reflog` advice; `zdiff3` needing git 2.35; GitHub merge-queue behaviour and the cause of an empty `gh pr checks` beyond the one lesson; anything on git older than 2.38 (no `git merge-tree --write-tree`).
