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
load_when:
  commands:
    - "gh pr create#In this repository: run the command, act on its `next`"
    - "gh pr ready#In this repository: run the command, act on its `next`"
    - "delphi forge finish#In this repository: run the command, act on its `next`"
    - "delphi merge#In this repository: run the command, act on its `next`"
---
# Git and PR Packaging

A reviewer should be able to understand the change from the commits and the description alone.

## When to use
- The task's tests are green and the work is ready for review.
- Pushing, opening a PR and merging are outward-facing: do them only when the task or the operator authorizes it.

## In this repository: run the command, act on its `next`
Before you open the pull request run `delphi forge finish --body` (it regenerates, checks your tracker file and prints the body). After every push run `delphi forge preflight <PR>` and do what its `next` says, before reading `gh pr view` or `gh pr checks` by hand. It checks, in order, the `Implements-Spec` paths (exactly one), the spec's approval on `main`, the base branch, gate paths mixed with code, `mergeStateStatus`, whether checks exist on the head and passed, and `delphi merge <PR> --dry-run`'s refusals; it exits 0 ready, 1 blocked, 3 waiting (`specs/135` §15.2). With `--json`, `next` is `{run, say, who}`:

| `who` (exit) | Do |
| :-- | :-- |
| `builder` (1, blocked) | Run `run` (for example `delphi forge sync <PR>`, `delphi ci why <PR>`, `delphi forge ready <PR>`), or do what `say` says when `run` is empty; push; run preflight again. |
| `wait` (3, waiting) | Wait (`gh pr checks <PR> --watch`), then run preflight again. Do not push to hurry it. |
| `operator` (0 ready, or 1) | Stop. When preflight says `ready`, ask the operator to merge. Never run `delphi merge <PR>` yourself. Otherwise give the operator `say` (an unapproved spec, a recovery that closes another pull request). |

To leave draft run `delphi forge ready <PR>` (preflight says when), not a bare `gh pr ready`: it waits until the CI run of your latest push has registered, then confirms that the ready event started the full run (`specs/135` §14.13). Exit 4 means `gh` is missing or failing: use "When the command cannot run" below.

## Which command first (`specs/135` §15.6)
| Situation | First command |
| :-- | :-- |
| `gh pr view` shows `mergeStateStatus: DIRTY` | `delphi forge sync` |
| `delphi merge` refused: "cross-spec bundle", two `Implements-Spec` paths | `delphi forge preflight <PR>` |
| `delphi merge` refused: the spec "is not approved on main" | `delphi forge preflight <PR>` |
| the pull request's base is a `spec/...` branch | `delphi forge preflight <PR>` |
| `gh pr checks` prints nothing after a push | `delphi forge preflight <PR>` |
| a CI job cancelled after 15 minutes with no steps | `delphi ci why <run>` |
| `gh` answers 502 for every call and a job is stuck queued | `delphi ci why <run>` |
| a CI job red on one test | `delphi ci why <run>` |
| a merge of `main` stopped on `docs/reference/` or `compiled/` files | `delphi forge sync` (never a hand edit) |
| slices done, about to ask the operator to merge | `delphi forge preflight <PR>` |
| a clean merge of `main`, then the docs test fails on a count line | `delphi forge sync` |
| a test fails locally before any commit | not `ci why`: `delphi forge finish --gates`, or the test itself |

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
7. Record the slice's state in its own file, `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md` (`specs/135` §14.10): frontmatter `state` (`not-built`, `approved`, `built`, `merged`, `run`, `deferred` or `superseded`), `date` (`YYYY-MM-DD`), optional `pr` and `title`, then prose on what was built, verified and left. One tracker file per slice is load-bearing for `--by-slice` merges (`specs/094` §22.3). Never add a row to `spec-tracker.md` (lesson topic `tracker`); `delphi forge tracker --spec <spec>` shows a spec's slices.
8. Push, then follow the opening section ("In this repository").

## When the command cannot run
Only when preflight cannot run (exit 4: `gh` missing or failing, or another repository): read `gh pr view <PR> --json statusCheckRollup,mergeStateStatus` yourself. An empty check list means untested, not green (a pull request that conflicts runs no CI); `DIRTY` needs the base merged in; `BEHIND` alone needs nothing (`specs/094` §20.2).

## Done when
The diff contains only intended changes, each commit stands alone, and the description's verification claims are all true.

## Pitfalls
- A giant commit titled "fixes"; leaving out the test you did not run; pushing to a protected branch or force-pushing.
