---
name: git-pr-packaging
description: "Prepare atomic commits and a pull request with spec linkage, a checked diff, and honest verification notes. Use when work is ready for review."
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

## In this repository: run the command, act on its `next`
Before you open the pull request run `delphi forge finish --body` (it regenerates, checks your tracker file and prints the body). After every push run `delphi forge preflight <PR>` and do what its `next` says. Do not read `gh pr view` or `gh pr checks` by hand first. Preflight prints one line per check and `next`; with `--json`, `next` is `{run, say, who}`:

| `who` (exit) | Do |
| :-- | :-- |
| `builder` (1, blocked) | Run `run` (for example `delphi forge sync <PR>`, `delphi ci why <PR>`, `delphi forge ready <PR>`), or do what `say` says when `run` is empty; push; run preflight again. |
| `wait` (3, waiting) | Wait (`gh pr checks <PR> --watch`), then run preflight again. Do not push to hurry it. |
| `operator` (0 ready, or 1) | Stop. Ready: ask the operator to merge; never run `delphi merge <PR>` yourself. Otherwise give the operator `say` (an unapproved spec, a recovery that closes another pull request). |

To leave draft run `delphi forge ready <PR>` (preflight says when). Exit 4 means `gh` is missing or failing: use "When the command cannot run" below.

## Steps
0. Before any work: branch from `origin/main`, and only once the spec you build is approved **on `main`** (its spec pull request merged). Never stack a slice on a spec branch: it lands on that branch, not on `main` (lesson topic `merge`), and `delphi merge` reads the spec's approval from the base (`specs/094` §20.5).
1. Read your own diff first. Remove debug output, stray files, commented-out code, and anything unrelated.
2. Search the diff for secrets, tokens and absolute home paths. Remove them.
3. Split into atomic commits: each builds and passes tests on its own, with a message saying why.
4. Add the trailer `Implements-Spec: specs/NNN-name.md` where a spec applies. A spec pull request's frontmatter needs both `status: approved` and `approved_by:`; one without the second is refused as not approved.
5. Write the description: what changed, why, how it was verified (commands and results, including anything skipped), and risks. Where a spec applies, add (`specs/133` §2.1.1):
   - a table `| Criterion | Test or check | Result |`, one row per criterion the slice closes; a result is `pass`, `fail`, `not run`, `not run live` or `not verified`;
   - `Deviations:` `none`, or each place the build departed from the spec text (`GOVERNANCE.md` §1.4);
   - `Follow-ups:` ideas outside this slice.
6. Report failures plainly. Do not describe a check as passing unless you ran it and read the output.
7. Record the slice's state in its own file, `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md` (`specs/135` §14.10): frontmatter `state` (`not-built`, `approved`, `built`, `merged`, `run`, `deferred` or `superseded`), `date` (`YYYY-MM-DD`), optional `pr` and `title`, then prose on what was built, verified and left. Never add a row to `spec-tracker.md` (lesson topic `tracker`); `delphi forge tracker --spec <spec>` shows a spec's slices.
8. Push, then follow "In this repository: run the command, act on its `next`" above.

## When the command cannot run
When preflight exits 4, or in another repository, check by hand what it would have:
1. After every push, confirm that checks exist on the new head and that `mergeStateStatus` is not `DIRTY` (`gh pr view <PR> --json statusCheckRollup,mergeStateStatus`). An empty check list means untested, not green: a pull request that conflicts with its base runs no CI at all, and the `conflict` label marks it (`specs/094` §12.2.2; lesson topic `merge`). Merge the base in, then check again. `BEHIND` alone needs nothing (`specs/094` §20.2).
2. Before queueing: check that the pull request names exactly one spec path across all its `Implements-Spec` trailers (`git log origin/main..HEAD --format=%B | grep '^Implements-Spec:' | sort -u` prints one line), and run `delphi merge <n> --dry-run` to see any refusal early.
3. Mark a draft ready with `delphi forge ready <PR>`, not a bare `gh pr ready`: it waits until the CI run of your latest push has registered, then confirms that the ready event started the full run (macOS included), toggling draft and ready once if it did not (`specs/135` §14.13).

## Done when
The diff contains only intended changes, each commit stands alone, and the description's verification claims are all true.

## Pitfalls
- A giant commit titled "fixes".
- Leaving out the test you did not run.
- Pushing to a protected branch or force-pushing.
