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
Run `delphi forge sync` in your worktree (add `<PR>` to check the branch is that pull request's head). It merges `main` in, settles `compiled/`, `docs/reference/` and your own tracker file by rule, regenerates, and leaves only code conflicts for you. Resolve those by the decision table below, then `delphi forge sync --continue` (`--abort` undoes a merge it started; `--push` pushes the merge commit; `specs/135` §15.3). Act on its `next`:

| Sync says (exit) | Do |
| :-- | :-- |
| synced or already current (0) | Push (`git push`, or run it with `--push`), then `delphi forge preflight <PR>`. |
| code conflicts listed, `next` `delphi forge sync --continue` (1) | Resolve only those, by the decision table below, then `delphi forge sync --continue`. |
| a hard stop: more than 10 code conflicts or a gate path, `who: operator` (1) | `delphi forge sync --abort`, then report needs-human (see "Hard stops"). |
| a refusal: uncommitted changes, a detached head, a base branch, another branch's pull request (1) | Do what `say` says (commit, switch, use the right worktree), then run sync again. |
| the change widened, or the regeneration failed (1) | Read the files it names; fix the cause, then `delphi forge sync --continue`. |
| git or `gh` failed (4) | Fix what it names and run it again; otherwise "When the command cannot run" below. |

## First principles
- This repository merges pull requests with **merge commits** ("Merge pull request #N"). Do not rebase a branch that has been pushed or has a PR; do not force-push: other branches may already be built on it (lesson topic `merge`).
- **Update a branch only when it conflicts with its base** (`gh pr view <PR> --json mergeStateStatus` reads `DIRTY`) **or breaks after a merge.** Behind alone means do nothing: GitHub's strict mode is off (`specs/094` §20.2), so a pull request merges on its own green CI, and a needless update only spends a CI run.
- When you do update, merge the base **into** the branch: `git fetch origin`, then `git merge origin/<base>`. Push the result as an ordinary commit.
- One worktree, one branch. Work only in your own worktree; never touch another.

## When the command cannot run
The steps below are for other repositories, or for when sync cannot run (it exits 4 and cannot be made to run). Look before touching:
1. `git fetch origin`, then dry-run: `git merge-tree --write-tree HEAD origin/<base>`. It changes neither work tree nor index. Exit 0 is clean, 1 is conflicted, anything else is an error. Do not read an empty file list as clean; read the exit status (git-merge-tree(1), OUTPUT; tested on git 2.40.0: a conflicting pair exited 1, a clean pair exited 0). Add `--name-only` for just the paths.
2. Merge for real: `git merge origin/<base>`. List the unmerged paths with `git diff --name-only --diff-filter=U`; see each side's commits with `git log --merge -p -- <path>`.
3. Optional: `git config merge.conflictStyle zdiff3` (this worktree only) shows the original text between `|||||||` and `=======`, which makes it clear what each side changed (git-config(1) `merge.conflictStyle`; `zdiff3` needs git 2.35 or later).
4. `gh pr checks` printing nothing on a PR usually means GitHub could not build the merge ref because the PR conflicts, so no checks ran. Fix the conflict and push; the checks start by themselves (lesson topic `merge`; GitHub's documentation was not consulted, so treat the cause as the likely one, not a proven one). Check `gh pr view <PR> --json mergeable,mergeStateStatus` before concluding that CI is simply not configured.

## Decision table
Conflicts this repository has actually had. Resolve, then run the gates (below) every time.

| Situation | Do | Never |
| :-- | :-- | :-- |
| Any conflict in this repository | `delphi forge sync`, then resolve only what it lists | Hand-merge a generated file |
| Two branches both appended to the end of one file, e.g. a ledger or a list (slices are not one: each is its own tracker file, lesson topic `tracker`) | Keep both additions, in order. A table row stays directly under its own table, with no blank line or text between rows. | Keep one side; leave a row stranded below prose. |
| A module or import list, e.g. `crates/delphi-engine/src/lib.rs` | Keep both `mod` / `use` lines (sorted as the file sorts them), then build. | Keep one side, or leave markers in. |
| A generated file: `docs/reference/*` and anything else AGENTS.md lists as generated | Take either side to clear the markers, then regenerate with the AGENTS.md commands (`docs cli`, `docs man`, `docs catalog`) and commit the regenerated output. | Hand-merge the text. |
| `Cargo.lock` | Take the base's version (`git checkout --theirs Cargo.lock` during a merge of the base into your branch; `--theirs` is the side being merged in; tested on git 2.40.0: merging `main` into a feature branch, `--theirs` gave `main`'s content and `--ours` the feature's). If a manifest changed on your branch, let cargo re-resolve (`cargo metadata` or a build), then check the lock diff is only what you meant. Build with `--locked`. | Hand-edit the lock, or run `cargo update`. |
| Text merges cleanly but a test or the build then fails | Treat it as a conflict. Real case: another change added a one-line `#[cfg(test)] const` early in a file and a source-scanning test then found zero items. Read the failure, fix the cause, add nothing else. | Push because git said "clean". |
| A semantic conflict: both sides changed meaning (same function, same rule, same name, different intent) | Stop. Read both intents (`git log --merge`, the specs). Write the combined behaviour by hand, with a test. If the intents cannot both hold, mark needs-human. | Pick a side by file (`-X ours`, `-X theirs`, `checkout --ours` on code). |
| Branch is only behind, no conflict, nothing broken | Nothing. It merges as it is (`specs/094` §20.2). | Merge the base in "to be safe"; rebase. |
| A pull request conflicts and the conflict is only in `compiled/` or `compiled/groups.toml` | Run `delphi merge refresh <PR>` in the repository: it merges the base in, settles those two by rule, reruns the spec compile and pushes one plain commit. Resolve by hand only what it refused (its `refresh-refused` entry names the paths; `delphi merge fix <PR>` hands that to you). | Hand-merge `compiled/specs/`; force-push. |
| Two branches each added a spec (or any input of a generated file); the merge is clean, but a generated line both changed the same way is now stale (lesson topic `merge`) | Always rerun the generator after merging the base in, conflict or not (`delphi specs compile`, then `delphi specs compile --check`; `refresh` does this), and commit its output. | Trust "clean" for a generated file. |
| A file deleted on one side and edited on the other, or a rename | Decide with the owning commit's message in hand; if unsure, needs-human. | Re-add the file to make the conflict go away. |
| Your pull request was in a rollup (`delphi merge` on two or more, batching by default, or `--auto --batch`) and has a `rollup-red` or `rollup-refused` entry | `delphi merge fix <PR>` hands it to you: reproduce on your own branch with the current base merged in (for "red together, green apart", also with the other pull requests the entry names), fix it there with ordinary commits, run the gates, push, then `delphi merge fix <PR> --done`. The next batch takes it again. | Push to a `delphi-rollup/*` branch, edit or reopen a rollup, or queue one. |

## Hard stops: mark needs-human and do not push
- The conflict touches a governed or gate file: `GOVERNANCE.md`, `REVIEW.md`, `AGENTS.md`, `context/heuristics.md`, `.github/**`, `deny.toml`, or an approved spec under `specs/`.
- More than 10 files conflict.
- Tests fail after a resolution you believe is correct.
- You cannot tell what either side meant.
Say which stop applied, the files, and what you tried. Leave the merge uncommitted or abort with `git merge --abort`; abort only a merge you started.

## Safety rules
- Never `git push --force` or `--force-with-lease` to a shared branch, or to any pushed branch. Other branches may already be built on it, and a rewrite leaves its old commits in theirs (lesson topic `merge`).
- Never `git reset --hard` or `git checkout .` in a worktree holding uncommitted work you did not make.
- Never delete a branch whose commits are not in the base.
- Never touch another worktree.
- To undo a merge on a shared branch use `git revert -m 1 <merge>`, not reset. Reverting a merge declares that you will never want its tree changes, so a later re-merge of that branch brings in only newer commits (git-revert(1), `-m`); say so in the message.
- `git reflog` finds a commit you lost locally; recover with a new branch at that commit.
- `git rerere` (reuse recorded resolution) is optional and local to one clone; do not rely on it, and still run the gates after it replays a resolution.

## After the fix
Run, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` set:
1. `cargo test --workspace --locked`
2. `cargo clippy --workspace --all-targets --locked -- -D warnings`
3. `cargo run -q --locked -p delphi -- lint --repo .`
4. Commit the merge (keep the default "Merge ..." message and list each resolved file and how), push an ordinary commit, and record what happened: the conflicted files, the resolution per file, the gate results, anything skipped.

## Cleanup after a PR has merged
- Delete the remote branch only if the PR is merged and you are allowed to (the operator may reserve deletion).
- `git branch -d <branch>` (lowercase; it refuses an unmerged branch). Never `-D` to get past that refusal.
- `git worktree list --porcelain`, find the branch's worktree, then `git worktree remove <path>`. Skip any worktree that is `locked` or has uncommitted changes (`remove` refuses both without force; do not force). Then `git worktree prune`.

## Done when
The branch contains the base, the gates pass with output read, the push was an ordinary commit, and the record is true. Or a needs-human stop is reported with its reason.

## Pitfalls
- "Clean merge" taken as "correct merge".
- Resolving a generated file by hand and drifting from the generator.
- Rebasing "just to tidy" a pushed branch.
- Using `--ours`/`--theirs` on code and calling it resolved.

## Unverified
Sources: git 2.40.0 manual pages read on the machine that wrote this (`git-merge-tree`, `git-revert`, `git-branch`, `git-worktree`, and `merge.conflictStyle` in `git-config`); two behaviours tested in a scratch repository on git 2.40.0 on 2026-11-07 (marked "tested" above). What happened in this repository's own history is in the builder's lessons, looked up by topic: `query_memory` with role `builder`, facet `lessons` and the query `merge` (`specs/106` §14.4). The Pro Git book and GitHub's merge-queue documentation were not fetched.

The rest was written from general knowledge, not checked against the manual pages or a live test while writing this; confirm before relying on any of it:
- the `git rerere`, `git rebase` and `git reflog` advice (those manual pages were not read);
- `zdiff3` needing git 2.35 or later;
- GitHub merge-queue behaviour, and the cause of an empty `gh pr checks` beyond the one observation in the lessons;
- anything on a git older than 2.38 (`git merge-tree --write-tree` does not exist before then).
