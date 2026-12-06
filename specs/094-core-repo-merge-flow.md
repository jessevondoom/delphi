---
id: spec-094-core-repo-merge-flow
title: "094: The core-repo merge flow: a queue, `delphi merge`, a session-scoped `--auto`, cleanup after merge, a merge error log and a builder that can fix what fails"
author: architect
timestamp: 2026-11-07T22:00:00Z
status: approved   # by the operator, 2026-11-07 ("approve the outstanding draft specs in this workstream"); OD-1 to OD-5 take the recommendations, as when the operator approved the plan
approved_by: operator (2026-11-07)
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: low   # a design reasoned from two Councils (t_0004 help, t_0005) and the existing worktree/merge code; nothing is built or attacked in code
source_mission: 2026-10-23-foundational-design
tags: [spec, merge, pull-requests, workflow, approvals, authority, builder, git, draft]
---

# Spec 094: The core-repo merge flow

> **Status: approved by the operator, 2026-11-07.** Decisions OD-1 to OD-5 (§9) take the recommendations. Approval is permission to build the slices in §6, one per pull request, in order. The `GOVERNANCE.md` bullet and the `003`/`006` paragraphs in this pull request take effect when it merges, and the operator reviews the `GOVERNANCE.md` commit (`dece7ec7`) as part of that merge.
> **Origin:** Council `t_0005` (2026-11-07) reviewed the operator's proposal for `delphi approve`, `delphi ratify` and `delphi merge`; its seats agreed that content-bound records, a separate gate-changing class and keeping Delphi optional were needed, and wanted `--auto` cut. The operator chose to keep a session-scoped `--auto` and to defer the hardening (§5).
> **Amendment §11 (operator, 2026-11-20):** a pull request is merged only when it is current with the base tip, and `delphi merge refresh` updates it mechanically, so a merge no longer lands a result that no CI run has tested.
> **Amendment §12 (operator, 2026-11-22):** one required check, `ci-gate`, that passes only when every CI job did; a `conflict` label on pull requests that cannot merge; a build-and-lint check of each slice commit in a bundled pull request; and S8 marked deferred and unlikely.
> **Amendment §13 (operator, 2026-11-22):** batched merges inside `delphi merge`: a rollup pull request built from the base and up to eight approved pull requests, tested once by the normal CI and merged as one, with every constituent keeping its own approval, spec and ledger row; bisection on red. No GitHub merge queue and no organization.
> **Amendment §14 (operator, 2026-11-22):** a pull request that changes only plain documentation (an allow list, failing closed) skips the macOS jobs; `ci-gate` accepts that skip only then.
> **Amendment §15 (operator, 2026-11-22 and 2026-11-23):** the builder's skill `agentic-ci-cd-strategy` collects the CI and merge rules of §11 to §14 and the specs around them, for this repository and for defining new projects.
> **Amendment §16 (operator, 2026-11-23):** two fixes to `delphi merge`: "no checks yet" is a state of its own (pending while waiting, never green), and the flow refuses to compile or judge `compiled/specs/` with a spec compiler that is not the tree's own.
> **Amendment §17 (operator, 2026-11-24):** `delphi merge` builds the diff it shows before a gate-changing merge locally with git, from the derived base and head, instead of asking GitHub (which refuses a large one), and folds generated paths in a large diff; the CI skill names the macOS jobs as they are.
> **Amendment §18 (operator, 2026-11-24):** `delphi merge` judges only the checks of the newest run of each workflow on the pull request's current head, as GitHub's required check does; entries from a superseded run or another head are left out and named.
> **Amendment §19 (operator, 2026-12-02):** batching is the default: `delphi merge` given two or more pull requests (named, or the queue under `--all`) builds a rollup without `--batch`, and `--no-batch` keeps the serial path; the rehearsal S23 is waived in favour of the first real batch. Its item (c) (the strict ruleset stays) is superseded by §20, and its serial path refreshes only a pull request that conflicts (§20.2).
> **Amendment §20 (operator, 2026-12-03):** GitHub's strict mode is off: a pull request merges on its own green CI on its own head even when `main` has moved, and `delphi merge` refreshes only a pull request that conflicts; pull request CI runs Linux only, macOS runs on pushes to `main` and on rollups; a pull request of specs, compiled views and plain docs takes a fast path; nothing is built on an unmerged spec branch; the gate-changing list narrows to the charter, the rubric, `.github/`, the list itself and the merge command; and the builder's skills take the lessons of 2026-12-02/03.
> **Amendment §21 (operator, 2026-12-05):** `compiled/specs/index.md` is no longer committed; `delphi specs view index` prints it from the committed JSON, so two pull requests that edit or add specs in one group stop conflicting on neighbouring index rows. No merge driver and no bot commit. Approved as recommended (OQ-37-1 to OQ-37-4).
> **Amendment 094-A1, §22 (operator, 2026-12-06):** a chat-quote merge may name a spec and its slices instead of a pull request number (`--by-slice`): a range frozen at first use, refused when ambiguous; refused for a gate path, an edit under `specs/`, a missing red-team-read marker, CI not green or a merge already running; a quote expires 24 h after first use and merges at most 6 pull requests, each slice once; recorded as `chat-quote-slice` and listed by `delphi merge quotes`. Approved as recommended (OQ-38-1 to OQ-38-5); OQ-38-6's red-team read moves to the build pull request.
> **Amends, when approved:** `specs/003` §3.1.2 and `specs/006` §3.1 (the hash pin of an approved spec in `ratified.lock` and the daemon's "blocks Builder unless the hash is ratified" govern work run through a Delphi daemon on specs inside a workspace's tree; Delphi's own repository is built from host-agent sessions as well, and there a spec is approved by its frontmatter and the operator's recorded instruction, with no pin) and `GOVERNANCE.md` §1.1 (how a core-repo merge is approved). Both edits are in this pull request. The `GOVERNANCE.md` edit is a constitutional change (§5.7) and is a gate-changing change under §3.4: the operator reviews it line by line.

---

## 1. Why

The people building Delphi's core repo are Delphi operators working on a codebase that is **separate from the instance they run**. Approving a core change must not depend on that instance's `/ratify`, and Delphi must not become a hard dependency of building Delphi. Today a merge needs a person to run `gh`, branches and worktrees pile up after every merge (there is code to remove a task worktree and its local branch, `worktree.rs` `remove`, but nothing deletes a remote branch), and a PR that conflicts or fails is sorted out ad hoc by whoever notices.

This spec gives the core repo one observable path from "ready" to "merged and cleaned up", keeps agents from merging on their own, and gives failures a log and an owner.

## 2. What must not change

- **Operator sovereignty (GOVERNANCE §1.1).** Agents never merge on their own. The operator's instruction in the session starts a merge; the command records it.
- **Delphi stays optional.** Everything the flow decides is also visible in plain GitHub (a label, a PR comment, the merge commit), and a native GitHub or `gh` merge always works, including for recovery. Delphi adds no required status check that only Delphi can satisfy.
- **The gates still run.** CI green on the head commit, `delphi lint`, spec linkage and the base-branch `REVIEW.md` audit are never replaced by an approval.
- **Gate-changing changes are always seen by a human** (§3.4).

## 3. The additions

### 3.1 The queue

A PR is *queued* by the label `merge-queue`. An agent queues a PR when it is ready: not a draft, every check on the head commit passes, no conflicts, an `Implements-Spec:` trailer naming an approved spec (or the bounded exemption of `specs/003` §3.1.2). `delphi merge queue <PR>` does the check and adds the label; adding the label by hand also works. The queue is advice: `delphi merge` re-derives everything at merge time and trusts nothing the label implies.

### 3.2 `delphi merge`

```
delphi merge <PR>...             merge these queued PRs, in the order given
delphi merge --all               merge every queued PR, oldest first
delphi merge --auto [options]    a bounded session that merges PRs as they are queued (§3.5)
delphi merge status | log | fix <PR> | cleanup [--merged] [--dry-run]
```

For each PR, **the command derives and the operator does not type**: the PR number, the head commit, the base commit, the changed paths and a hash of that list, the blob hash of the linked spec at the head, the names and conclusions of the checks at the head, and whether it is mergeable. It refuses unless the PR is queued, not a draft, mergeable, all checks pass and the linked spec is approved.

**Approval.** A merge is approved by the operator, recorded as an *attestation*:

- `tty`: the operator runs the command in a terminal and types the PR number back. Used whenever there is a terminal and no quote is given.
- `chat-quote`: an agent runs the command because the operator's turn said to, and passes the operator's own words verbatim with `--operator-said "<words>"`. The command refuses to run without a terminal or a quote. **This attestation is self-attested by the caller and is labelled so everywhere it is recorded** (§5).

The record, appended to `$DELPHI_HOME/merge/ledger.jsonl` and posted as a PR comment: `{pr, head_sha, base_sha, paths_hash, spec_blob, checks, attestation, quote, session, time}`. The merge is `gh pr merge <PR> --merge --match-head-commit <head_sha>`: GitHub refuses it if the branch moved after the record was derived, so a push after approval cannot merge. Repository convention is a merge commit (`[merge] method` can change it). A record is consumed by its merge; a new head commit needs a new record.

### 3.3 Cleanup after merge

After a PR merges, the command removes what belonged to it, and logs each step:

1. the remote branch (`git push origin --delete <branch>`);
2. the local branch, only when `git merge-base --is-ancestor` proves it is in the fetched `origin/<base>`, and then with `git branch -D` (`-d` cannot be used: after a merge on the forge the local base is stale and the upstream is gone, so it refuses a branch whose commits are all safe);
3. every worktree whose checked-out branch is that branch, then `git worktree prune`.

Safe-delete rules: never a branch whose PR is not merged; never the base or the default branch; skip, and report, a worktree that is locked, has uncommitted changes or is the current process's own directory (it is removed on the next run); never touch a branch another open PR uses as its base without retargeting it first. `--dry-run` prints the plan. `delphi merge cleanup --merged` sweeps the backlog of already-merged PRs, dry-run first.

### 3.4 The gate-changing class

Paths that decide what is allowed to merge are *gate-changing*: `.github/**`, `deny.toml`, `GOVERNANCE.md`, `REVIEW.md`, `AGENTS.md`, `context/heuristics.md`, the ratchet tests (`crates/delphi/tests/{spawn_sites.*,must_run.rs,home_isolation.rs,deny_policy.rs}`, `crates/delphi-engine/src/service_gates_tests.rs`) and the merge command's own source. The list lives in a file at the repository root, `merge-gates.toml`, and **is read from the base branch, never from the PR**; the file is on its own list, so changing it is itself gate-changing.

**Narrowed by §20.4 (operator, 2026-12-03):** the list is now `.github/**`, `GOVERNANCE.md`, `REVIEW.md`, `merge-gates.toml` and `crates/delphi/src/merge/**`. Everything else above merges on the operator's words in chat, like any pull request.

A gate-changing PR is never queueable, never merged by `--all` or `--auto`. `delphi merge <PR>` for it requires a terminal, shows the whole diff, and the operator types the PR number back. A `chat-quote` attestation is refused. In an `--auto` session such a PR is skipped, labelled `needs-human-review` and reported; the session carries on with the others.

Governed content that is not a gate (`specs/`, `agents/`, `skills/`, `themes/`) merges through the ordinary path; the diff summary lists it so the confirmation names it.

### 3.5 `--auto`: a bounded session

`delphi merge --auto` lives exactly as long as the command. It does not survive a restart, is never a setting, and a second invocation is a second session. It prints and records its grant at the start: `{session, started, quote or tty, max_prs, until, paths}`. Defaults: at most 10 PRs, 4 hours, non-gate paths only, all checks green, pause after 2 consecutive errors, stop after 30 idle minutes.

It polls the queue, takes PRs oldest first, **re-derives each one's record just before merging it** (the base moved after the last merge), merges serially, and cleans up after each. It stops on: a cap, the `STOP` file under `$DELPHI_HOME/merge/`, Ctrl-C, two errors in a row, or an empty queue for the idle time. Every merge it makes references the session in the ledger, so `delphi merge log --session <id>` shows exactly what a session did. A session never merges a gate-changing PR, and never changes its own caps.

### 3.6 Errors, the log and the builder

Any PR that cannot merge (a conflict, a red check, a branch behind the base, a stale record, an auth or network failure, a locked worktree, a refused match-head) produces an entry in `$DELPHI_HOME/merge/errors.jsonl` and a line in the central error log (`specs/039`, component `merge`): `{pr, head_sha, class, files, detail, attempts, state}` with state `open`, `fixing`, `fixed-pending-ci`, `needs-human`, `resolved`. `delphi merge log [--open] [--pr N]` reads it.

`delphi merge fix <PR>` hands an open entry to the **builder** in a worktree on the PR's branch, with the entry as its objective. The builder uses the `git-merge-and-conflict-resolution` skill (§3.7), pushes ordinary commits to the PR branch (never a force-push, never a rewrite of anyone's commits), and the entry becomes `fixed-pending-ci`. A new head commit voids the record: outside a session the operator asks again; inside an `--auto` session the PR simply goes back through the queue. The builder stops and marks the entry `needs-human` when the conflict touches a gate-changing path, when more than 10 files conflict, or when tests fail after a resolution it believes is correct. A class of error seen twice becomes a proposal for a rule or a script through the learning loop (`[H-005]`), never an automatic change.

### 3.7 The builder's git skill

The builder has no skill for conflicts, rebasing or merge strategy: `git-pr-packaging`, `worktree-isolation`, `github-ops-sync` and `ci-triage` do not mention them (checked 2026-11-07). A new skill, `git-merge-and-conflict-resolution`, is written from sourced research (Delphi's scout, then the primary git documentation) with a decision table seeded from conflicts this repository has actually had, and is added to the builder's `authorized_skills`:

- a branch behind the base: merge the base in (this repository merges with merge commits; do not rebase a pushed branch);
- an append-only file two branches both extended (the spec tracker): keep both additions in order;
- a generated file (`docs/reference/*`, `Cargo.lock`): regenerate, never hand-merge;
- a module list (`lib.rs`) or an import block: keep both, then build;
- a semantic conflict that merges textually but fails the build or a test: stop and fix, never choose a side by file;
- how to dry-run a merge without touching the work tree (`git merge-tree`), `git rerere`, `diff3`/`zdiff3` markers, and how to recover a bad merge (`git revert -m`, the reflog).

The skill ships with evals built from those cases (§7).

### 3.8 Agent rules

Agents may open PRs, draft specs and queue ready PRs freely. They never run `gh pr merge`, `delphi merge --auto`, or remove a gate label, and they run `delphi merge <PR>` only when the operator's turn says to, with the operator's words passed verbatim. This is written into `AGENTS.md` and the agents' rules; a deny rule for `gh pr merge` in the project's agent settings is added as defense in depth, and is described as that, not as the control.

### 3.9 Vocabulary

One table in the operator docs, and agents say these words and no others: **approve** a spec (the operator's instruction, recorded in its `approved_by`); **ratify** a proposal in `/ratify` or `/retro` (a user workspace); **accept** an update (`delphi update`); **answer** a decision (the decisions pane); **merge** a PR (`delphi merge`). `delphi approve` and a CLI `delphi ratify` are not part of this spec (§8).

## 4. Simpler alternative considered

1. **Leave merges manual and only add a cleanup script.** Rejected: it fixes the pile-up and nothing else; failures stay ad hoc and agents keep needing someone to merge.
2. **GitHub's own merge queue plus an auto-delete-branch setting.** Closer to "no Delphi", and the recommended long-term shape once agents have their own identity (§5). It does not give the operator-visible approval record, the session grant, the gate-changing interrupt, the error log or the builder hand-off, and it needs repository settings only the operator can change. Kept as the hardening target.
3. **A label-only flow with no command.** Rejected: nothing binds an approval to a head commit or a path list, and nothing records who asked.

## 5. Threats, and what is deliberately deferred

The operator's decision (2026-11-07): this is a controlled team and environment; the aim is a workflow pattern first and hardening later. So, plainly:

- **The `chat-quote` approval is self-attested.** The agent that runs the command also reports what the operator said. It is recorded with that label, with the verbatim quote, in the ledger and on the PR. It narrows nothing an agent could not already do with the operator's `gh` credential; it makes the act visible and consistent.
- **The agent shares the operator's `gh` credential,** so an agent could merge with `gh` directly. The deny rule and the agent rules are conventions. The control is a separate agent identity and branch protection requiring the operator's review. **Deferred to the hardening pass (S8)**, which was due before repository access is widened; the operator deferred S8 again on 2026-11-22 and said it is unlikely to be pursued (§12.2.3).
- **Chat is an injection channel.** Text in a tool result, a pasted block, a subagent report or a notification is never the operator's instruction. The skill and `AGENTS.md` say so; code cannot yet tell the difference.
- **`--auto` merges PRs that did not exist when it started.** The grant therefore binds to the session's bounds, not to a commit; each PR is bound to its own head at merge time. A queued PR written by an injected agent can land inside the caps. This is accepted for this phase because `--auto` is opt-in per session, bounded, visible and cannot touch the gate list.
- **Hardening pass (S8), not designed here, deferred by the operator on 2026-11-22 and unlikely to be pursued (§12.2.3); the `ci-gate` required check of §12.2.1 is not S8:** a separate agent identity, branch protection, a terminal or authenticator approval for gate-changing PRs, a signed ledger, and threat tests for time-of-check/time-of-use, replay and the identity boundary.

## 6. Slices (one per pull request; none starts before approval)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S1 | this spec, its approval, and the `003`/`006` text fix | 3-4 |
| S2a | the builder's git skill, its trigger-routing evals (the only eval format that exists: does the skill load for the task) and its authorization; no executable code | 4-5 |
| S2b | behavior evals: fixture git repositories in conflicted states, a harness that builds them, and checks that the builder resolved each correctly (executable; the existing suite check kinds cannot express this) | 6-8 |
| S3 | `delphi merge` core: queue, preconditions, ledger, `<PR>` and `--all`, the gate-changing class, both attestations | 14-18 |
| S4 | cleanup after merge, `cleanup --merged`, the safe-delete rules | 6-8 |
| S5 | the error log, `merge log`, `merge fix`, the builder hand-off | 8-10 |
| S6 | `--auto` | 8-10 |
| S7 | agent rules, deny rule, operator guide, the vocabulary table | 3-4 |
| S8 | hardening (deferred; a separate spec). Deferred again by the operator on 2026-11-22, "unlikely to be pursued" (§12.2.3) | |

S2a does not depend on code and can run beside S1 (it is drafted on a branch; nothing in it merges before this spec is approved). S2b needs the executable harness and so waits for approval.

## 7. Acceptance criteria

- AC-1: a PR that is not queued, a draft, conflicting or red is refused, each with its reason, and nothing is merged.
- AC-2: the record's head commit is the one GitHub merges: push to the branch after the record is derived and the merge is refused (`--match-head-commit`).
- AC-3: a PR touching any path in `merge-gates.toml` is refused by `--all` and `--auto`, refused with a `chat-quote`, and merged by `delphi merge <PR>` only from a terminal after the full diff is shown. A PR that edits `merge-gates.toml` is judged by the base branch's list.
- AC-4: `--auto` stops at each of its caps, on `STOP`, on Ctrl-C and after two consecutive errors, and no merge it makes lacks a session reference in the ledger. A test drives a fake forge through each stop.
- AC-5: after a merge the remote branch, local branch and associated worktrees are gone; a locked, dirty or current-directory worktree is skipped and reported; a branch whose PR is not merged is never deleted; `--dry-run` changes nothing.
- AC-6: every refusal and failure writes an `errors.jsonl` entry with a class; `merge log --open` lists it; `merge fix` creates a builder task whose worktree is on the PR branch.
- AC-7a (S2a): for each seeded case (tracker double-append, module-list conflict, generated-file conflict, lockfile conflict, behind-base, a semantic conflict that merges textually but breaks the build) there is a trigger-routing case that loads the skill for the builder. This proves the skill is found, not that it is followed.
- AC-7b (S2b): for the same cases a fixture repository in the conflicted state is built, the builder resolves it, and a check passes: both tracker additions kept in order; both `mod` lines kept and the build green; the generated file regenerated and not hand-merged; the lockfile taken from the base and the build `--locked`; the branch updated by a merge and not a rebase; and, for the semantic case, **no side picked by file** (no `--ours`/`--theirs` on code) and the merge not pushed while the build is red.
- AC-8: with the Delphi binary absent, every PR the flow touched can still be merged and its branch deleted with plain `gh`/`git`, and the label and PR comment say what happened.

## 8. Non-goals

`delphi approve` as a command (spec approval stays the operator's instruction recorded in the spec's own `approved_by`) and a CLI `delphi ratify`; hardening (S8); merging outside the core repository; changing how an end user's workspace ratifies lessons, config or imports (`/ratify` is unchanged).

## 9. Decisions

- **OD-1. Queue marker.** Recommend the label `merge-queue`.
- **OD-2. `--auto` defaults.** Recommend 10 PRs, 4 hours, pause after 2 errors, stop after 30 idle minutes.
- **OD-3. Backlog sweep.** Recommend `cleanup --merged` deletes remote branches only of PRs already merged, dry-run first.
- **OD-4. Merge method.** Recommend a merge commit, as the repository does today.
- **OD-5. Gate list.** Recommend the list in §3.4 as the starting `merge-gates.toml`.
- **OD-6. Local branch delete verb (decided by the operator 2026-11-08).** The first live `--auto` session (#573) kept its local branch because `git branch -d` judged it against a stale local `main`. The operator ruled: use `-D` once the branch is proved to be in the fetched `origin/<base>`. Proof still comes first; an unproven branch is never touched.

## 10. Known limits

A spec PR that sets `status: approved` is checked only for the presence of `approved_by`, not for whether the operator's words named it. The gate list is a list of paths, so a change in meaning without a change in those paths (a test weakened inside a file not on the list) is not caught. The error classes are the ones seen so far.

## 11. Amendment (operator, 2026-11-20): merge only what CI has tested against the tip it lands on

**Approval, stated plainly.** The operator's words, in a host session on 2026-11-20: "yes fix the issue with stacked merges breaking CI for everyone please". The amendment is approved in advance on that instruction. The operator has not read this text, and no Council has reviewed it. The open decisions (§11.9) take the recommendations unless the operator says otherwise. Extends §3.2 (the preconditions), §3.6 (the error classes) and §3.7 (the skill's decision table); changes nothing else in §1 to §10.

### 11.1 The problem, as found on 2026-11-20

Read from the code on `main` (`725e773c`) and from the CI runs on `main`; each item was checked, not taken from the request.

1. **A green pull request is tested against the base as it was, not as it is.** CI runs on `pull_request` (`.github/workflows/ci.yml`, `on:`), which tests GitHub's merge ref at the time of the push. When another pull request merges afterwards, nothing runs again, and the old green stays on the head commit.
2. **The flow does not look at freshness.** `evaluate` (`crates/delphi/src/merge/check.rs`) refuses a draft, a closed pull request, `mergeable` other than `MERGEABLE`, red or pending checks, and a spec that is not approved. It never asks whether the head contains the base tip. `merge_many` (`crates/delphi/src/merge/mod.rs`) re-evaluates each pull request before it merges, which catches a new *conflict* (`flow_tests.rs`, `a_pull_request_that_conflicts_after_an_earlier_merge_is_refused_not_merged_on_stale_facts`) but not a merge that is clean in text and wrong in content. §3.6 names "a branch behind the base" as an error, but `errors.rs` has no class for it and nothing detects it. `PrInfo.base_sha` (`forge.rs`, from `baseRefOid`) is recorded in the ledger but compared with nothing.
3. **A clean textual merge can be wrong: the identical-line case.** `compiled/specs/index.md` and every group page carry a count line (`spec_views.rs`: "{n} specs in {m} groups", and "{n} specs." per group). Two branches that each add one spec both change "136" to "137". Git sees the same change on both sides, merges it without a conflict, and the result says 137 while 138 spec files exist. This is what happened: both parents of the merge of #795 (`43f58275`) say "137 specs in 9 groups", and so does the merge. `delphi specs compile --check` then fails, and with it `the_repos_own_specs_compile_and_the_committed_files_are_current` (`crates/delphi/tests/compiled_specs.rs:82`), "compiled/specs/index.md differs from a fresh render of the JSON beside it".
4. **The red reached everyone.** The CI run on `main` for the merge of #795 failed that test on Linux and macOS; the run for #801, merged on top, failed it again; #804 (a Markdown note) failed it through its merge ref with `main`; #806 repaired it by hand (one line: 137 to 138). The run for #799, also red that day, failed on a different test (`authorization_grant` … `claude_seat`, macOS only), the known flaky version probe, not on this cause.
5. **Every spec pull request conflicts with every other.** A new spec adds a line to `compiled/groups.toml` (hand-written), a row to `compiled/specs/index.md` and to a group page, a JSON file, and a section or row to the spec tracker. Three times in one day the author resolved these by hand the same way: both sides of `groups.toml` kept, the tracker's base rows then the branch's rows, then `delphi specs compile`. Spec 088 OD-3 already says how ("a conflict in a generated file is resolved by rerunning `delphi specs compile`, never by hand"; "pull requests that change the same group merge one at a time, the second rebasing first") but nothing applies it, and its word "rebasing" contradicts §3.7 here (merge the base in; do not rebase a pushed branch). This amendment reads 088's rule (2) as "the second updated by merging the base in".
6. **The repository's settings do not catch it either.** `main` has one ruleset ("main branch protection") with two rules, `deletion` and `non_fast_forward`; it requires no status check, so it cannot require a branch to be up to date. `allow_update_branch` and `allow_auto_merge` are off. The repository is owned by a user account, not an organization.

### 11.2 Scope

In scope: a freshness precondition in `delphi merge` (the head must contain the base tip); `delphi merge refresh <PR>`, a mechanical update for the known generated and append-only conflicts; how `<PR>`, `--all` and `--auto` use the two; a check of the base after each merge and a repair pull request when it drifted; the error classes; the guide and the builder skill's decision table; the repository setting the operator can switch on. Out of scope: any change to `.github/`, `merge-gates.toml` or the ruleset (the operator's, §11.8 S12); changing what `delphi specs compile` writes (an amendment to spec 088, §11.9 OD-11); merge trains or speculative batches (taken up by §13, 2026-11-22); Cargo.lock and `docs/reference/` regeneration inside `refresh` (they need a build of the merged code; they go to `merge fix`).

### 11.3 The additions

**11.3.1 Freshness (a precondition, extends §3.2).** `evaluate` asks the forge how far the head is behind the base tip, with the compare API (`GET repos/{owner}/{repo}/compare/{base_ref}...{head_sha}`, field `behind_by`), a new `Forge::behind_by(base_ref, head_sha)`. It does not use `mergeStateStatus`: GitHub reports `BEHIND` there only when branch protection requires the branch to be up to date, which this repository does not. `behind_by > 0` is a refusal, "it is N commit(s) behind `main`: refresh it (`delphi merge refresh <PR>`) and wait for CI", class `behind`. A failed compare is a forge error, never a pass. `merge queue` does not require freshness (the queue is advice, §3.1); `merge status` shows "behind by N; will be refreshed at merge". The rule applies to every pull request, ordinary and gate-changing alike.

**11.3.2 `delphi merge refresh <PR>`.** One update of one pull request's branch, by a merge of the base into it, with only the conflicts this repository has seen and knows how to settle mechanically:

1. **Refuses at once** when the pull request is not open, is a draft, comes from a fork (its head repository is not the base repository), is gate-changing (§3.4; the operator updates it with `gh pr update-branch` or hands it to `merge fix`), or is already current (`behind_by == 0`: nothing to do).
2. **Works in a temporary worktree** of its own, on the pull request's head commit, under the Delphi home; never in the operator's checkout or another session's worktree, and it removes it at the end whatever happened.
3. **Merges** `origin/<base>` into the head with `git merge --no-ff --no-commit` (a merge commit; never a rebase, §3.7, OD-4).
4. **Settles only these conflicts**, a closed list in the merge module's code (so changing it is gate-changing, §3.4):
   - `compiled/groups.toml`: keep both sides' lines, base first. The compile in step 5 refuses a duplicate or a missing spec, and a refusal there stops the refresh.
   - `missions/2026-10-23-foundational-design/spec-tracker.md` (the append-only tracker): for each conflicted hunk, the base's lines then the branch's lines, each kept once.
   - `compiled/specs/**` (the index, the group pages, the per-spec JSON): take the base's side; step 5 regenerates them.
   - **Any other conflicted path**, any conflict on a gate path, or more than 10 conflicted files: `git merge --abort`, nothing is pushed, an `errors.jsonl` entry of class `refresh-refused` names the paths, and the command says to run `delphi merge fix <PR>` (§3.6).
5. **Always recompiles**, conflict or not: `delphi specs compile` in the worktree, then `delphi specs compile --check`. This is what catches the identical-line case of §11.1 item 3, which merges with no conflict at all.
6. **Checks that it widened nothing** (§11.6, invariant 3) before it commits.
7. **Commits and pushes plainly**: one merge commit whose first parent is the head it started from, message `Merge <base> into <branch> (delphi merge refresh)`, then `git push origin HEAD:<head_ref>` with no force of any kind. A rejected push (the branch moved meanwhile) is reported and nothing is retried.
8. **Records**: a ledger row `{kind: "refreshed", pr, old_head, new_head, base_sha, settled: [paths], regenerated: [paths], delphi_version, time}` and a pull request comment saying the same. Open entries of class `behind` for the pull request become `fixed-pending-ci`.

Anyone who may push to the pull request's branch may run `refresh`, an agent included, as with `merge fix` (§3.6): it pushes an ordinary commit to a pull request branch and never merges anything.

**11.3.3 How the merge commands use them.**

- **`delphi merge <PR>`**: a pull request that is behind and otherwise ready is refreshed, then the command waits for the new head's checks (bounded, default 40 minutes, `--wait <duration>`; `--no-wait` refreshes and stops), re-derives the verdict, and merges only if every check passed on the new head and `behind_by` is still 0. If the base moved again while it waited, it refreshes once more; after **two** refresh rounds in one invocation it stops and reports, so a busy base cannot keep it looping. A pull request that is behind and red, or behind with checks pending, is not refreshed (that wastes a CI run on a head that will be replaced): it is refused as today.
- **`--all`**: in order, oldest first. After the first merge every later pull request is behind, so each is refreshed and waited for in turn. That makes a batch of N pull requests cost about N CI runs end to end (about 10 to 25 minutes each on 2026-11-20's runs). That is the price of testing each merge against its tip, and the guide says so. A pull request whose refresh is refused is skipped with its reason, and the batch carries on.
- **`--auto`**: the session already polls (§3.5). It refreshes a behind pull request and moves on; the pull request comes back through the queue when its checks finish. The session's caps, its STOP file and its error pause are unchanged. A refresh counts as an action toward the two-errors pause only when it fails.
- **The approval across a refresh (OD-8).** A refresh makes a new head, and §3.2 says a new head needs a new record. A new *record* is always derived. The operator's *attestation* carries over to it only when the refresh was made by the same invocation or `--auto` session that holds the attestation, and invariant 3 held. The record then says `carried_from: <old_head>` and links the refresh row. Any other new head (a refresh by someone else, a `merge fix`, any hand commit) needs the operator again, as today.

**11.3.4 A check of the base after each merge.** After a merge, and at each `merge status` and each `--auto` poll, the flow fetches the base and runs `delphi specs compile --check` on its tip in a temporary worktree (no build; it takes about a second). On drift it writes an entry of class `base-drift` and stops `--all` and `--auto` from merging further until the base is repaired. `delphi merge repair-base` makes a branch from the base tip, runs `delphi specs compile`, commits only `compiled/`, pushes the branch and opens a pull request ("Recompile compiled/ on main"), which is what #806 was by hand. It never merges it: the operator does, as any other. This catches drift that entered by any route, the operator's native merge included, but only when somebody runs the flow; the CI run on `main` remains the first signal.

**11.3.5 Error classes (extends §3.6).** Three new classes: `behind` (a refusal, §11.3.1), `refresh-refused` (a conflict outside the mechanical list, a gate path, a compile that failed, a widened diff or a rejected push), `base-drift` (§11.3.4). `merge fix` takes `behind` and `refresh-refused` entries as it takes `conflict` today.

**11.3.6 The skill (extends §3.7).** The decision table of `git-merge-and-conflict-resolution` gains one row: "a pull request is behind and the conflict is only in `compiled/`, `groups.toml` or the tracker: run `delphi merge refresh <PR>`; resolve by hand only what it refused". The identical-line case is added to its evals as a fixture: two branches each adding a spec, a clean merge, a stale count.

### 11.4 Simpler alternative considered

**Switch on "require branches to be up to date" and change no code.** Add a `required_status_checks` rule with the strict policy to the existing ruleset. It is the simplest design that works for the *red main*: GitHub then refuses any merge, native ones included, of a head that does not contain the tip. It is recommended (S12, OD-10). It is not enough alone, for three reasons. First, `delphi merge` would meet GitHub's refusal as a `merge-failed` it does not understand, with no way to update the branch. Second, GitHub's own "Update branch" button merges the base in but does not recompile, so in the identical-line case the updated head goes red and someone still resolves it by hand. Third, it does nothing for the three hand resolutions a day. It also turns the required check names into a gate: renaming a CI job then blocks every merge. So the setting is the backstop and §11.3 is the tool.

### 11.5 Options considered

1. **Conventional: GitHub's own controls** (the strict ruleset above, or GitHub Merge Queue). The strict policy needs only a setting. Merge Queue tests each pull request merged with those ahead of it and is the textbook fix, but GitHub offers it for organization-owned repositories, and this one is owned by a user account (to be confirmed in the repository's settings). It would also need a `merge_group` trigger in `ci.yml`, a gate-changing edit. §5 already defers the hardening, branch protection included, to S8. *Tested by:* after the switch, a pull request one commit behind is refused by `gh pr merge` with GitHub's message, and `mergeStateStatus` reads `BEHIND`. **Adopted as the backstop (S12, operator).**
2. **By a named method: the "not rocket science" rule** (Graydon Hoare's rule for the Rust project: keep a repository that always passes its tests by testing the exact result of each merge before the base moves; bors and merge queues implement it). Here it is §11.3.1 plus §11.3.3: test the head that contains the tip, merge only that head, and re-test when the tip moves. *Tested by:* a fake forge where `behind_by` is 1 refuses the merge with class `behind`; after a refresh and green checks at the new head, the merge goes through with `--match-head-commit` on the new head; a base that moves during the wait triggers one more round, then a stop. **Adopted (S9, S11).**
3. **Mechanical refresh** (§11.3.2): settle the known generated and append-only conflicts by rule, hand everything else to the builder. *Tested by:* fixture repositories, one per case of §11.10 V2, including the exact identical-line case of 2026-11-20. **Adopted (S10).**
4. **Removing a named constraint: spec 088 OD-3's "commit the markdown views"**, or at least their two count lines. Without the counts, the per-spec rows and JSON either merge correctly or conflict visibly; the silent wrong merge of §11.1 item 3 cannot happen even for a native merge. `delphi specs show` and `specs list` read the per-spec JSON (`specs_cmd.rs`) and do not change; `llms.txt` still links `compiled/specs/index.md`, a table without its first sentence; a reader who wants the count runs `delphi specs list`. Removing the views entirely (generate on read) also removes the row conflicts, but loses the diff a reviewer reads in a pull request, which is why the operator chose to commit them. *Tested by:* two fixture branches that each add a spec merge with no conflict and `specs compile --check` passes on the result. **Not part of this spec**: it changes spec 088's output and needs an amendment to 088 in its own pull request (one spec per pull request). Recommended as a small follow-up (OD-11).
5. **A post-merge job on `main`** that recompiles and opens a repair pull request. It catches every route into `main`. But it lives in `.github/`, a gate-changing path the operator merges at a terminal, and a pull request opened with the workflow's `GITHUB_TOKEN` starts no workflow runs. The repair would have no checks, and §3.1 cannot queue a pull request with none. *Tested by:* a workflow run on a drifted `main` opens a pull request whose diff is only `compiled/`. **Not adopted**; the flow-side check and `repair-base` (§11.3.4) do the same from a session, with the operator's credential, so CI runs.

### 11.6 Authority invariants (unchanged by this amendment, and how each holds)

1. **The flow never merges on its own.** `refresh` and `repair-base` never call `Forge::merge`; a merge still needs an attestation (§3.2), and agents still run `delphi merge` only on the operator's words (§3.8).
2. **No force-push, no rewrite.** A refresh pushes one merge commit whose first parent is the old head, with a plain push; GitHub's `non_fast_forward` rule and git itself refuse anything else. Nothing rebases.
3. **A refresh never widens what a pull request changes beyond generated files.** Before it commits, it compares the pull request's diff against the new base with its diff against the old base: the set of changed paths may differ only under `compiled/`, and for every other path the added and removed lines (`git diff -U0`, compared as multisets, so moved context does not matter) are identical. If the tracker union would keep two versions of one row both sides edited, that test fails and the refresh stops. Every file under `compiled/` must equal what `delphi specs compile` writes (`--check` passes).
4. **The operator's words still gate each merge.** The attestation carries over a refresh only under §11.3.3's rule, and the ledger links the two heads.
5. **The gate list is still read from the base** (§3.4), the mechanical list lives in gate-listed code, and a gate-changing pull request is never refreshed by the tool.
6. **Delphi stays optional** (§2). No new required check only Delphi can satisfy; the strict setting is GitHub's own, and `gh pr update-branch` plus a hand `delphi specs compile` does by hand what `refresh` does.
7. **S9 to S11 change `crates/delphi/src/merge/**`**, which is on the gate list: each is merged by the operator at a terminal after reading the diff, never by `--all` or `--auto`.

### 11.7 Failure modes

- **Behind, with slow CI.** The flow never merges on checks run against an older base. It waits up to the bound, then leaves the pull request refreshed with its entry `fixed-pending-ci`; the next run (or the `--auto` session's next poll) merges it if it is green and still current.
- **`--all` over several pull requests.** Each is refreshed and tested in turn, so N pull requests take about N CI runs. Skipped ones are listed with reasons. The batch does not refresh them all at once at the start (each would be stale again after the first merge).
- **A race in the last seconds.** Between the freshness check and `gh pr merge --match-head-commit`, somebody else's merge can move the base; `--match-head-commit` binds the head, not the base. The window is seconds. The check of the base after each merge (§11.3.4) catches a drift that comes of it, and the strict setting (S12) closes it on GitHub's side.
- **The operator's own native merge** (the GitHub button, or `gh pr merge` at a terminal) bypasses the flow, and this amendment cannot block it. Two things catch it: the strict ruleset setting (S12), which makes GitHub itself refuse a behind head, and, after the fact, the CI run on `main` and the flow's check of the base (§11.3.4) with `repair-base`.
- **A compiler that changed on the base.** `refresh` runs the installed `delphi`'s compiler; if the merge brings a change to `spec_compile.rs` or `spec_views.rs`, its output can differ from CI's build. CI is the judge: the head goes red, and the entry goes to `merge fix`. The ledger row records the `delphi` version that refreshed.
- **A pull request from a fork, or a branch someone is pushing to.** Refused before any work, or the plain push is rejected; nothing is overwritten.

### 11.8 Slices (one per pull request; S9 to S11 are gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S9 | `Forge::behind_by` (compare API), the `behind` refusal in `evaluate`, class `behind` in `errors.rs`, the status line, the fake forge's `behind_by`, tests | 4-6 |
| S10 | `delphi merge refresh <PR>`: temporary worktree, the closed list of mechanical settlements, recompile and `--check`, the widening check, plain push, ledger row and comment, `refresh-refused` hand-off to `merge fix`; fixture-repository tests | 10-14 |
| S11 | `<PR>`, `--all` and `--auto` refresh and wait (`--wait`, `--no-wait`, two rounds), the attestation carry-over, the check of the base after each merge, `repair-base`, class `base-drift` | 8-10 |
| S12 | the guide (`docs/guides/merging-core-changes.md`), the skill's decision-table row and eval fixture, `CONTRIBUTING.md`; and the operator's setting (no code: a strict `required_status_checks` rule in the existing ruleset) | 2-3 |

Total 24 to 33 hours. S12's operator setting can be switched on before any code exists (OD-10). Until S9 to S11 merge, a behind pull request is then updated with `gh pr update-branch <PR>` or the button, and recompiled by hand if its update goes red.

**Exit criteria.** S9 to S12 merged; one live rehearsal (§11.10 V5) done; over the next two weeks of merges, no CI run on `main` failed `compiled_specs` because of a merge the flow made; the operator has answered OD-10.

### 11.9 Decisions

- **OD-7. Freshness for every pull request, or only those touching aggregate paths** (`compiled/`, `specs/`, the tracker, `Cargo.lock`, `docs/reference/`). Recommend **every pull request**. It is simpler, it also catches a semantic break in code, and it matches GitHub's strict setting, so switching that on changes nothing in how the flow behaves. Cost: one CI run per pull request in a burst.
- **OD-8. The attestation across a refresh.** Recommend carrying it over only for a refresh made by the same invocation or session, with invariant 3 holding, linked in the ledger (§11.3.3). The stricter choice, asking again after every refresh, makes `--all` and `--auto` stop at every pull request but the first.
- **OD-9. The wait.** Recommend 40 minutes per pull request and two refresh rounds per invocation.
- **OD-10. The repository setting (the operator's).** Recommend adding a `required_status_checks` rule with the strict policy to the existing ruleset now, requiring at least the Linux integration job (it runs `compiled_specs`) and the lint job, and, if the operator accepts the extra wait, every CI job. Merge Queue is likely unavailable on a user-owned repository and needs a `ci.yml` change; not recommended now. This was described as part of the hardening §5 defers to S8, taken early because it costs no code. **Superseded by §12 (2026-11-22):** S8 is deferred and unlikely to be pursued, and the setting is no longer part of it; it is the operator's step of §12.2.1, one strict rule naming the single job `ci-gate`, which passes only when every CI job did.
- **OD-11. The count lines in the compiled views** (§11.5 option 4). Recommend an amendment to spec 088 that drops "{n} specs in {m} groups" and "{n} specs." from the views; about 1 to 2 hours, an ordinary pull request (`spec_views.rs` is not on the gate list).
- **OD-12. Repair from the flow or from CI.** Recommend the flow (`repair-base`), not a `.github/` job (§11.5 option 5).

### 11.10 Acceptance criteria and Verification Plan

- **AC-9 (S9).** A pull request whose head is behind the base by at least one commit is refused with class `behind` and its count, and nothing merges; a failed compare is a refusal, not a pass; `merge status` names it as behind.
- **AC-10 (S10).** In fixture repositories: (a) the identical-line case: two branches that each add a spec and merge with no conflict; `refresh` recompiles, `--check` passes and the count is right; (b) both branches append to `groups.toml` and the tracker, and both additions are kept, the base's first; (c) a conflict in any other file, in a gate path, or in more than 10 files: the merge is aborted, nothing is pushed, a `refresh-refused` entry names the paths; (d) a resolution that would change a non-generated line of the pull request is refused by the widening check; (e) the branch moves before the push: the push is rejected and nothing is overwritten; (f) a gate-changing pull request, a draft and a fork's pull request are refused before any work; (g) the pushed commit is a merge commit whose first parent is the old head, and no command used `--force`, `--force-with-lease` or `rebase` (the test reads the git command log of the run).
- **AC-11 (S11).** With a fake forge: `merge <PR>` on a behind pull request refreshes, waits, and merges the new head only when its checks pass and it is current; a base that moves during the wait causes one more round and then a stop after two; `--all` over three pull requests merges each against the tip it lands on; `--auto` refreshes and moves on; a carried attestation appears in the ledger with `carried_from`; after a merge that leaves `compiled/` stale on the base, an entry of class `base-drift` is written and `--all` stops; `repair-base` opens a pull request whose diff is only `compiled/` and merges nothing.
- **AC-12 (S12).** The guide, the skill row and its eval fixture exist; `delphi lint` passes.

**Verification Plan.**

- **V1, unit, fake forge (S9, S11):** the cases of AC-9 and AC-11 in `flow_tests.rs` and `auto_tests.rs`; the fake forge gains `behind_by` and a base that can move between calls.
- **V2, fixture repositories (S10):** a builder of small git repositories in each state of AC-10, in the style of S2b's fixtures, run by `cargo test` with no network; the remote is a local bare repository.
- **V3, the real case:** replay 2026-11-20 from history: branch from `43f58275^1` and from `43f58275^2`, run `refresh` on the second against the first, and confirm the result is the "138 specs" index that #806 wrote by hand.
- **V4, invariants:** a test that refresh's code paths never reach `Forge::merge`; the git-command log of AC-10 (g); the spawn-site ratchet (`spawn_sites.toml`) lists any new process the slice starts.
- **V5, live rehearsal (operator present):** two scratch spec pull requests that each add a spec, queued; `delphi merge --all` at a terminal; the second is refreshed, re-tested and merged; the CI run on `main` after both is green. Then cleanup removes both branches.
- **V6, measurement:** for two weeks after S11 merges, count the CI runs on `main` that fail `compiled_specs` (`gh run list --branch main`, `gh run view --log-failed`) and the hand resolutions of `compiled/` or the tracker that sessions report; the target is zero of the first caused by a flow merge, and the second reported against spec 088 OD-5 (f).

## 12. Amendment (operator, 2026-11-22): CI signal at agent pace

**Approval, stated plainly.** The operator's words, in a host session on 2026-11-22: "start on A, B, F, L, and K1 now. run with subagents. i've freed up as many resources as possible sun run hard at all of the slices with subagents and think about CI/CD speed as a bottleneck you're solving. use a batched strategy if possible to get this into the codebase faster". A, F, L and K1 are the items of the CI plan that this amendment builds as S13 to S16 (B is spec 093's, built elsewhere). Earlier the same day the operator decided three things this amendment relies on: retrying a flaky test is fine; the hardening of S8 is deferred and "tbh it's unlikely to be pursued"; batching will live in `delphi merge`, with no move of the repository to an organization. The amendment is approved in advance on those instructions; the operator has not read this text and no Council has reviewed it. It changes `.github/workflows/`, so its pull request is gate-changing (§3.4) and the operator merges it at a terminal. It extends §11 and OD-10, and changes nothing else in §1 to §11.

### 12.1 The problem, as measured on 2026-11-22

1. **"No checks" reads as green.** A pull request that conflicts with `main` runs no workflow at all (GitHub cannot build its merge ref), so `gh pr checks` and the check rollup are empty. An agent or a person who looks only for red sees nothing red. The ruleset on `main` has two rules, `deletion` and `non_fast_forward`, and requires no status check, so GitHub itself lets such a pull request merge untested once the conflict is resolved by the button.
2. **OD-10's setting would name every job.** Requiring the seven jobs of `ci.yml` by name makes a renamed or added job a silent gap (a new job not on the list is not required) or a block (a renamed job is required and never reports). §11.4 names this worry.
3. **A bundled pull request is tested only at its head.** The same-spec bundling trial (`CONTRIBUTING.md`, reviewed 2026-11-25) lets one pull request carry several slices as separate commits, each with its own trailer, so that a slice can be reverted alone. CI builds only the last commit; an earlier slice that does not build on its own goes unseen until somebody reverts a later one.
4. **S8 is still written as a pending pass** (§5, §6, OD-10), while the operator has said it will probably not be built.

### 12.2 The additions

**12.2.1 One required check: `ci-gate` (S13).** A final job in `ci.yml`, named `ci-gate`, that `needs:` every other job and runs `if: always()`. It reads `toJSON(needs)` and fails unless every needed job's result is `success`, with two exceptions: `test-macos` may be `skipped` only on a draft pull request (it is skipped there by design, and GitHub cannot merge a draft; marking it ready reruns the whole workflow, macOS included), and `commits` (S16) may be `skipped` only on a push to `main` (it runs on pull requests only). A cancelled or failed job, or a skipped one outside those two cases, fails the gate. It runs on pushes to `main` too, so `main`'s own runs carry it. It has no checkout, no token use beyond the default `contents: read`, and no third-party action.

The operator's step, not done by this amendment (an agent never changes the ruleset): add a strict `required_status_checks` rule naming only `ci-gate` to the existing ruleset (id `25768711`, "main branch protection"). A ruleset update replaces the rule list, so the two existing rules are restated:

```sh
gh api -X PUT repos/jessevondoom/delphi/rulesets/25768711 --input - <<'EOF'
{"rules":[{"type":"deletion"},{"type":"non_fast_forward"},
 {"type":"required_status_checks","parameters":{
   "strict_required_status_checks_policy":true,
   "do_not_enforce_on_create":false,
   "required_status_checks":[{"context":"ci-gate","integration_id":15368}]}}]}
EOF
```

(`15368` is the GitHub Actions app, so only a check from Actions satisfies the name.) With the rule on: a pull request with no checks (a conflict) cannot merge; a pull request behind `main` cannot merge until it is updated and green again (the strict policy, OD-10's backstop to §11.3.1); a job added to or renamed in `ci.yml` is covered as soon as it is in `ci-gate`'s `needs`, and the one required name never changes, which answers §11.4's rename worry. The rule also applies to a direct push to `main` (none is expected: every change arrives by pull request, and the release process tags `main` without pushing to it). To switch it off, run the same call without the third rule.

**12.2.2 A `conflict` label (S14).** A new workflow, `.github/workflows/conflict-label.yml`, on a push to `main`, every 30 minutes (`schedule`) and by hand (`workflow_dispatch`). It checks out nothing and runs no code from any pull request; it uses only the `gh` command already on the runner with the workflow's own token. It lists the open pull requests, reads each one's `mergeable` (asking again, up to five times ten seconds apart, while GitHub still says `UNKNOWN`), and adds the label `conflict` to each that is `CONFLICTING` and removes it from each that is `MERGEABLE`; one still `UNKNOWN` is left as it is. If the label does not exist the job creates it. Permissions: `pull-requests: write` (to label pull requests) and `issues: write`, which GitHub requires to create a repository label; nothing else, and `contents` is not granted at all. The label is a signal, never a gate: nothing reads it to allow or refuse a merge.

The builder's packaging skill (`git-pr-packaging`) gains one step: after a push, confirm that checks exist on the new head and that `mergeStateStatus` is not `DIRTY`; an empty check rollup means untested, not green.

**12.2.3 S8 deferred, probably for good (S15).** §5, §6 and OD-10 are edited to say that the operator deferred the hardening pass on 2026-11-22 and that it is unlikely to be pursued. The `ci-gate` required check is **not** S8: it is GitHub's own status check, satisfiable without Delphi (§2), and it restricts merges; it gives no identity, no review requirement and no signed ledger. OD-10's strict setting is now the operator's step of §12.2.1, not "part of the hardening".

**12.2.4 A per-commit check for bundled pull requests (S16).** A job `commits` in `ci.yml`, on pull requests only. It lists the commits of the pull request (`base..head`, merge commits left out) that carry an `Implements-Spec:` trailer. When there are fewer than two, it says so and succeeds at once. Otherwise it checks out each such commit except the head (the full suite already tests the head) and runs `cargo check --workspace --all-targets --locked` and the repository lint (`delphi lint --repo .`) on it, and fails naming the first commit that does not pass. It restores the Linux lint job's build directory and saves none, and has a time limit. It is in `ci-gate`'s `needs`. `CONTRIBUTING.md`'s trial paragraph names it. It does not run the tests at each commit (that would multiply the slowest job by the number of slices); a slice whose tests fail only without the later slices is still unseen.

### 12.3 Options considered

| Option | Kind | Why |
| :-- | :-- | :-- |
| Require every CI job by name (OD-10 as written) | conventional | Simplest rule, but a renamed job blocks every merge and an added job is silently not required (§11.4). Not adopted. |
| One aggregating job, required alone (`ci-gate`) | named method (the "all green" or "alls-green" job used by many projects with required checks) | One stable name; the job list lives in the workflow, reviewed with it. A skipped required check counts as passing on GitHub, so the gate runs `if: always()` and judges skips itself. **Adopted (S13).** |
| GitHub Merge Queue | conventional | Offered for organization-owned repositories; the operator decided on 2026-11-22 not to move the repository. Not adopted. |
| A `conflict` label from a workflow | removes a constraint (the empty rollup) | Makes a conflicting pull request visible in the list without opening it; costs a short Linux job per push to `main` and per half hour. **Adopted (S14).** |
| Test every commit of a bundle in full | conventional | Multiplies the slowest jobs by the number of slices. Not adopted; S16 builds and lints each slice commit instead. |
| Squash bundles into one commit | removes the bundle | Loses the per-slice revert that is the trial's reason. Not adopted. |

### 12.4 Authority

Nothing here widens an agent's authority. `ci-gate` and `commits` only read results and build code CI already builds. The label workflow can write labels and nothing else; it executes no pull request code, uses no `pull_request_target`, and its label decides nothing. The ruleset change is the operator's; agents never run it (§3.8). Delphi stays optional (§2): `ci-gate` is satisfied by GitHub Actions alone.

### 12.5 Slices (S13 to S16 in one pull request, one commit each, by the same-spec trial; gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S13 | this amendment; the `ci-gate` job; the ruleset call for the operator | 1-2 |
| S14 | `conflict-label.yml`; the packaging skill's step | 1-2 |
| S15 | S8 marked deferred in §5, §6 and OD-10 (text only) | 0.5 |
| S16 | the `commits` job; the `CONTRIBUTING.md` sentence | 1-2 |

### 12.6 Acceptance criteria and verification

- **AC-13 (S13).** On this pull request's own runs: as a draft, `ci-gate` passes with `test-macos` skipped; marked ready, it passes only with `test-macos` green. A failed or cancelled job fails it (checked by the job's own logic on a run where one failed, when one occurs; not forced).
- **AC-14 (S14).** A run by hand (`gh workflow run conflict-label.yml`) after merge labels a conflicting open pull request and unlabels a mergeable one. It cannot run from a pull request (its triggers are `main`, the schedule and by hand), so this is checked after the merge.
- **AC-15 (S15).** §5, §6 and OD-10 say S8 is deferred and unlikely; `delphi lint` passes.
- **AC-16 (S16).** On this pull request (four trailer commits) `commits` checks the three earlier ones and passes; on a pull request with one trailer commit it succeeds without building.
- **V-12.** The workflows pass `actionlint` and parse as YAML before the push.

## 13. Amendment (operator, 2026-11-22): batched merges through a rollup pull request

**Approval, stated plainly.** The operator's words, in a host session on 2026-11-22: "batching should be included in delphi merge. don't rely on an org." and then "can we start on C and D then the new slice you mentioned above while we wait on 881?". D is this amendment and its slices; the second sentence is the go, and it is recorded here as the approval of this amendment, in advance. The operator has not read this text and no Council has reviewed it. The open decisions (§13.10) take the recommendations unless the operator says otherwise. Unchanged and absolute, in the operator's terms: agents never merge on their own; every pull request in a batch carries the operator's own approval; gate-changing pull requests are never batched; there is no auto-merge. It extends §3.2, §3.6, §11.3.3 and §12, and lifts one line of §11.2 (merge trains and speculative batches were out of scope there). Its code is under `crates/delphi/src/merge/**`, so every slice is gate-changing (§3.4) and the operator merges it at a terminal.

### 13.1 The problem, as measured on 2026-11-22

1. **CI takes about 20 minutes per run**, and the macOS job is the critical path (the account runs at most five macOS jobs at once, `CONTRIBUTING.md`).
2. **Freshness makes merges serial.** §11.3.1 refuses a head that does not contain the base tip, so each merge makes every other queued pull request behind; each then needs a refresh and a new CI run before it can merge (§11.3.3: "N pull requests take about N CI runs"). That is about three merges an hour.
3. **Peak days need 47 to 50 merges.** At three an hour that is 16 hours or more of one person's attention at a terminal, and the queue grows faster than it drains.
4. **The strict ruleset closes the shortcuts.** §12.2.1's rule (`ci-gate` required, strict) blocks a direct push to `main` and requires each pull request to be up to date before it merges. So "fast-forward `main` to a tested candidate" is out, and so is "merge N pull requests one after another with no new CI" (the second is behind once the first lands).

### 13.2 The design: a rollup pull request

The shape is the Rust project's *rollup*: several approved pull requests merged into one branch, tested once, and landed as one.

1. **Choose.** `delphi merge --all --batch` (or `delphi merge <PR>... --batch`) takes, in queue order, up to N pull requests that are each ready except perhaps for freshness: open, not a draft, mergeable, every check green **on its own head**, a spec that is approved (or the Markdown-only or bounded exemption), and **not gate-changing**. Anything else is skipped with its reason and stays on the serial path. Default N is 4, at most 8 (`--batch=N`).
2. **Approve.** The operator approves the batch as listed: each constituent's number, title, head commit and spec are shown, and the operator types `all` at a terminal, or an agent passes the operator's words, which must name each constituent's number or, for `--all`, say all/every/each (the rule of §3.2 for `--all`, unchanged). The attestation is bound to the list of `(pr, head)` pairs shown, not to the rollup.
3. **Build.** In a temporary worktree under `$DELPHI_HOME/merge/rollup/`, from the base tip, the tool merges each constituent's approved head in turn with `git merge --no-ff` (one merge commit per constituent, in queue order; never a rebase, never a squash). Conflicts are settled only by the closed list of `refresh` (§11.3.2 step 4), with the earlier side's lines first, and the spec compile runs after each merge. Anything else conflicting removes that constituent from the batch (it goes back to the serial path with an entry of class `rollup-refused`) and the build starts again without it.
4. **Check the invariant** (§13.4 invariant 1) and the gate list (invariant 3). A failure builds nothing further and pushes nothing.
5. **Open.** It pushes the candidate with a plain push to a new branch `delphi-rollup/<id>` and opens a pull request into the base whose body carries the manifest (§13.3). CI runs on it through the ordinary `pull_request` trigger, so `ci.yml` does not change and `ci-gate` judges it as any other pull request. The rollup pull request is never queued by label; only the command that made it merges it.
6. **Wait and merge.** It waits for the rollup's checks (`--wait`, as §11.3.3). On green, and with every invariant re-checked (§13.4), it writes one ledger row per constituent with that constituent's own approval, head and spec, then merges the rollup with `gh pr merge <rollup> --merge --match-head-commit <rollup head>`. GitHub marks each constituent merged once its head is reachable from the base (§13.6).
7. **Verify and clean up.** It reads each constituent's state. One that GitHub did not mark merged although its approved head is an ancestor of the new base tip is closed with a comment linking the rollup (OD-17). Then cleanup (§3.3) runs for each constituent and for the rollup branch.
8. **On red: bisect** (§13.5).

### 13.3 The rollup is a recognised kind, not an exception to the rules

A rollup spans specs by design, so the cross-spec refusal (§3.1, PR #654) would refuse it. It is accepted only as a distinct kind, recognised by three things together:

- its head branch starts with `delphi-rollup/`;
- its body carries exactly one manifest block, fenced as `delphi-rollup`, of this form:

  ```
  delphi-rollup v1
  base main <base sha>
  pr 881 <head sha> specs/093-authority-invariants-batch1.md
  pr 883 <head sha> specs/094-core-repo-merge-flow.md
  ```

  one `pr` line per constituent, in merge order, with the approved head and the spec the constituent names (`-` for none);
- and **a rebuild reproduces it**: at merge time the command builds the candidate again from the manifest's base commit and heads (§13.2 step 3, deterministic: the same merges, the same settlements, the same compile) and requires the resulting tree to equal the rollup head's tree, byte for byte.

The manifest is in the body, not a file on the branch, because a file would itself widen the diff. The body is the caller's text and is trusted for nothing: every fact in it is re-derived (each constituent's state and head from the forge, each spec from the base, the tree by the rebuild). A pull request that looks like a rollup and fails any of these is an ordinary pull request again, and the cross-spec rule refuses it as before.

The cross-spec check accepts the rollup only when, for every constituent, its current head equals the manifest's head, it is still open and still passes §13.2 step 1, and its own approval in this invocation names that head.

### 13.4 Invariants

1. **The rollup changes exactly what its constituents change.** Outside `compiled/`, for every path, the added and removed lines of the rollup against the base (`git diff -U0`, compared as multisets) equal the sum of each constituent's added and removed lines against its own merge base with the base. A path that only the rollup changes, a line counted once where two constituents both made it, or a line a constituent no longer changes, each fails the check. Every file under `compiled/` must be what `delphi specs compile` writes. This is §11.6 invariant 3 extended from one pull request to several.
2. **Every constituent is bound to its approved head.** The manifest names it; the rebuild uses it; the merge re-reads every constituent's head and refuses the whole rollup if one moved. `--match-head-commit` binds the rollup's own head, so a push to the rollup branch after the record refuses the merge.
3. **No gate path, ever.** A gate-changing pull request is never a constituent (§3.4), and the rollup's own changed paths are checked against the base branch's gate list before it is opened and again before it merges.
4. **The operator's approval covers each constituent.** There is no approval of "the rollup" on its own: the record is the set of constituent records. A constituent whose head changed after the approval needs the operator again; a rebuild with a subset of the approved constituents (after a skip or a bisection) carries their approvals, because each `(pr, head)` is unchanged, and the ledger says `carried_into: <rollup>` on each row.
5. **Nothing merges on its own.** Building, opening and bisecting never call `Forge::merge`; only the step of §13.2.6, inside an invocation the operator started and approved, does. `--auto` does not batch until a later slice (S22), and then only inside its bounded session.
6. **No force, no rewrite.** Every push is plain, to a branch the tool created (`delphi-rollup/*`); constituent branches are never pushed to by the rollup path.
7. **Delphi stays optional** (§2). The rollup is an ordinary pull request with merge commits; with the binary gone, the operator can read the manifest, check it by hand and merge it natively, or close it and merge the constituents one by one.

### 13.5 Red: bisection and flaky tests

- **A red rollup means a test failed twice.** Group C (spec 125, PR #884) makes `cargo nextest` retry a failing test once, so a single flake does not fail a run. Bisection therefore starts as soon as a rollup's `ci-gate` fails; there is no rerun of failed jobs first (OD-19, as the operator decided on 2026-11-22). S21 depends on #884 and is not merged before it.
- **Halves.** A red rollup of k constituents is closed (its branch removed) and two candidates are built from the first and the second half, in order, and opened at once; CI runs on both side by side. A green half merges; the other half, now behind, is rebuilt on the new base before it can merge (the strict rule allows nothing else). A red half is split again.
- **At most two rounds.** With N = 4 two rounds isolate one constituent. Whatever is not isolated after two rounds goes back to the serial path of §11.3.3, each pull request on its own. A single constituent found red on its own is written as an entry of class `rollup-red` and handed to `merge fix` (§3.6). Both halves green while the whole was red (an interaction, or a flake that failed twice) is written as `rollup-red` on every constituent of that rollup with the detail "red together, green apart", and they go to the serial path.
- **Cost.** A green batch of four costs one CI run where the serial path costs four. A red batch of four costs at most one plus two plus two runs, the last ones in parallel. The CI plan's estimate, not yet measured: about 8 to 12 merges an hour instead of 3 at a constituent failure rate of 10% or less.

### 13.6 GitHub's behaviour the design depends on, and how it was checked

GitHub's documentation, *Pull request merges*, section "Indirect merges" (`docs.github.com/en/pull-requests/reference/pull-request-merges`, read 2026-11-22): "A pull request can be marked as merged if its head branch commits become reachable from the base branch outside that pull request. This can happen when the same commits are merged through another pull request or pushed directly to the default branch." It adds: "Pull requests merged indirectly are marked as `merged` even if branch protection rules on that pull request were not satisfied." This is what rust-lang's rollups rely on.

Two consequences. The rollup must be merged with a merge commit, never squashed or rebased (a squash makes new commits, and the constituent heads never become reachable); `merge_args` already forces `--merge`. And the marking is a documented behaviour, not one tested here: S20 verifies each constituent's state after the merge and closes any that was not marked, with a comment linking the rollup (OD-17). **Not done by any agent:** an experiment on the real repository. The operator's rehearsal (V-13.4) is that experiment: two scratch pull requests and a hand-made rollup, merged natively at a terminal, then `gh pr view <n> --json state,mergedAt,mergeCommit` on both constituents.

### 13.7 Options considered

| Option | Kind | Why |
| :-- | :-- | :-- |
| Serial merges with refresh and wait (§11.3.3, today) | status quo | Correct and simple; one CI run per pull request, about 3 merges an hour. Kept as the fallback path for anything a batch skips or isolates. |
| GitHub Merge Queue | conventional | Tests batches natively, but needs an organization-owned repository and a `merge_group` trigger in `ci.yml`. The operator decided on 2026-11-22 not to move the repository ("don't rely on an org"). Not adopted. |
| Merge N pull requests in a row after one test, or fast-forward `main` to a tested candidate | removes a constraint | Both are blocked by the strict `ci-gate` rule (§12.2.1): the second pull request is behind, and a direct push to `main` is refused. Not possible. |
| A rollup pull request (bors/homu "rollup", rust-lang) | named method | One CI run lands several pull requests; uses only `pull_request` CI, merge commits and GitHub's indirect-merge marking; each constituent keeps its own approval and spec. **Adopted.** |
| Speculative parallel candidates (Zuul-style: base+A, base+A+B, base+A+B+C tested at once, the longest green prefix merged) | named method | Recovers from a red constituent without a second round, but costs N CI runs per batch against a five-job macOS limit shared with every other pull request; each candidate is still a rollup. Not adopted as the default; kept as a possible replacement for bisection if V-13.5 shows rounds are the bottleneck (OD-18). |
| Fold constituents into one constituent's branch | removes a constraint | Widens an approved pull request with others' changes; breaks §11.6 invariant 3. Rejected. |

### 13.8 Error classes (extends §3.6 and §11.3.5)

- `rollup-refused`: a constituent could not be merged into the candidate by the closed list, or the candidate failed invariant 1 or 3, or a rebuild did not reproduce the rollup's tree. Names the constituent and the paths; the constituent goes to the serial path and `merge fix` can take it.
- `rollup-red`: bisection isolated the constituent, or a whole rollup was red together and green apart. `merge fix` takes it.
- `rollup-stale`: a constituent's head moved, or the base moved more than twice while a rollup waited (the bound of OD-9). Nothing is broken; the constituent needs the operator's approval again or the batch is rebuilt.

### 13.9 Command line

```
delphi merge --all --batch[=N] [--operator-said "<words>"] [--wait 40m] [--dry-run]
delphi merge <PR>... --batch[=N] [--operator-said "<words>"] [--wait 40m] [--dry-run]
delphi merge --auto --batch[=N] ...          (S22)
```

`--batch` alone is N = 4; `--batch=N` takes 2 to 8. `--dry-run` chooses, builds the candidate in a temporary worktree, checks the invariants and prints the manifest, the merge commit of each constituent, the settled and regenerated files and the rollup's changed paths, and pushes nothing. In S18 only the dry run exists; without `--dry-run`, `--batch` is refused with a pointer to this section.

### 13.10 Decisions

- **OD-13. The design. Adopted** by the operator on 2026-11-22 ("agree with both recommendations"): the rollup pull request (§13.2). The alternative, speculative parallel candidates (§13.7), is not adopted.
- **OD-14. Batch size. Adopted** by the operator on 2026-11-23 ("i agree with all three"): a default of 4 and a ceiling of 8. Four isolates a culprit in two rounds; eight halves the CI runs again on a green day but needs a serial fallback after two rounds. Revisit after the V-13.5 measurement: if fewer than about 1 in 10 batches fail, raise the default to 6.
- **OD-15. Constituents green on their own head.** Recommend yes: it costs nothing (each pull request already has its own CI) and makes a red rollup rarer and its bisection shorter. A behind constituent is fine; the rollup tests it against the tip.
- **OD-16. The approval form.** Recommend one batch confirmation over the listed constituents (`all` at a terminal; a chat quote that names every number, or says all/every/each for `--all`), recorded per constituent. Stricter alternative: the operator types each number.
- **OD-17. A constituent GitHub did not mark merged.** Recommend: close it with a comment that links the rollup and the merge commit, after checking its approved head is an ancestor of the base tip. Alternative: leave it open and report it.
- **OD-18. Rounds. Adopted** by the operator on 2026-11-23 ("i agree with all three"): two rounds of halving, then the serial path. Speculative prefixes (§13.7) are not adopted for the second round, because macOS slots are the binding limit.
- **OD-19. Flaky tests. Decided** by the operator on 2026-11-22 ("agree with both recommendations"), changing the earlier recommendation: there is no interim "rerun the failed jobs once before bisecting" step. CI retries each failing test once (spec 125, PR #884), so a red rollup already means a test failed twice and bisection starts directly. S21 depends on #884 and is not merged before it. ~~Recommend: rerun the rollup's failed jobs once before bisecting, and drop that step once nextest's retry-once is merged.~~
- OD-15 to OD-17 were not answered one by one; their recommendations are the working basis and stay recommendations. OD-14 and OD-18 were adopted on 2026-11-23 (above).

### 13.11 Threats

- **Approval laundering through the rollup.** Someone (an injected agent included) opens a `delphi-rollup/*` pull request with a manifest naming approved pull requests and adds a change of their own. Caught by the rebuild (§13.3): the tree would differ. A rollup carrying an unapproved pull request is caught by invariant 4: no approval names it in this invocation. The operator's own native merge of a rollup bypasses all of this, as any native merge does (§11.7).
- **A constituent head moves after approval.** The manifest pins the head; the merge re-reads it and refuses the rollup (`rollup-stale`); the rollup is rebuilt without it, and it needs the operator again.
- **The rollup touches a gate path.** No constituent may be gate-changing, and the rollup's paths are checked against the base's gate list twice (invariant 3). A settlement cannot add a gate path because the closed list holds only `compiled/` and the tracker.
- **A push to the rollup branch.** `--match-head-commit` and the rebuild both refuse it.
- **A body edited after opening.** The manifest is re-read and re-checked at merge; an edit that names other heads fails the head check or the rebuild.
- **Partial landing.** A rollup is one merge on GitHub: it lands whole or not at all. Each constituent is its own merge commit inside it, so one can be reverted alone (`git revert -m 1 <that merge commit>`).

### 13.12 Slices (one per pull request; all gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S17 | this amendment, the tracker rows, the compiled spec | 3 |
| S18 | the candidate builder (`merge/rollup.rs`): choosing constituents, the build in a temporary worktree with `refresh`'s closed list (earlier side first), the compile after each merge, invariants 1 and 3, the manifest's text and parse; `--batch[=N] --dry-run` on `--all` and `<PR>...`; fixture-repository tests | 10 |
| S19 | opening the rollup: plain push of `delphi-rollup/<id>`, `Forge::open_pr` with the manifest; recognition (§13.3) in `evaluate`, the rebuild-and-compare, the cross-spec acceptance; class `rollup-refused` | 10 |
| S20 | merging it: the approval form (OD-16), one ledger row per constituent (`carried_into`), the wait, `--match-head-commit`, the check of each constituent's state and the close with comment (OD-17), cleanup of every branch; class `rollup-stale` | 9 |
| S21 | red: bisection in halves for two rounds (no rerun first, OD-19 as decided), the serial fallback, class `rollup-red` and the hand-off to `merge fix`; depends on #884 | 10 |
| S22 | `--auto --batch` inside the bounded session; `merge status` lines; the guide and the skill's row | 6 |
| S23 | the operator's rehearsal (V-13.4) and two weeks of measurement (V-13.5) | 4 |

Total 52 hours, inside the CI plan's 56.

### 13.13 Acceptance criteria and verification

- **AC-17 (S17).** This section, the tracker rows, `compiled/` current; `delphi lint` passes.
- **AC-18 (S18).** In fixture repositories with a local bare remote: (a) three pull requests of three specs build into one candidate with three merge commits in order and the manifest names each head and spec; (b) two that both append to the tracker and both add a spec settle by rule, earlier first, and the compile is current; (c) a conflict outside the closed list removes that constituent and the build carries on without it, naming the paths; (d) a gate-changing, draft, red or unapproved pull request is skipped before the build with its reason; (e) invariant 1 refuses a candidate that changes a line no constituent changes; (f) nothing is pushed and no forge write happens (the fake forge's log is empty of merges, comments and labels; the git log has no `push`); (g) `--batch` without `--dry-run` is refused.
- **AC-19 (S19).** A rollup pull request is opened with the manifest; a hand-made `delphi-rollup/*` pull request with an extra change fails the rebuild and is refused as a cross-spec pull request; a manifest naming a moved head is refused.
- **AC-20 (S20).** With a fake forge: a green rollup merges with `--match-head-commit`; every constituent has an `approved` and a `merged` ledger row with its own spec and `carried_into`; a constituent left open is closed with a comment naming the rollup; cleanup removes each branch.
- **AC-21 (S21).** A red rollup of four with one bad constituent isolates it in two rounds, merges the other three, and writes one `rollup-red` entry; red together and green apart sends all to the serial path.
- **V-13.4 (operator, live).** Two scratch pull requests and a rollup of them, merged at a terminal; both constituents read `MERGED` afterwards, or are closed by the tool with a comment. This is the experiment of §13.6.
- **V-13.5 (measurement).** For two weeks after S21 merges: merges per hour on busy days, CI runs per merged pull request, red rollups and their rounds.

### 13.14 Build notes (recorded while building; the decisions above stand unless a note says otherwise)

- **S19: the manifest's base must be the base tip.** §13.3 rebuilds from the manifest's base commit. The build also requires that commit to be the current tip of the base branch, or the rollup is `rollup-stale`: a rollup whose head contains a newer tip but whose tree is the old base plus the constituents would undo whatever landed in between, and the strict rule (§12.2.1) refuses a behind rollup anyway. A rollup whose base moved is built again, not refreshed.
- **S19: what "recognised" lifts.** Only the rollup's own spec refusals (the cross-spec one among them) are lifted; each constituent's spec is judged on its own verdict, and the manifest's spec for it must be the one derived. Its checks, mergeability and freshness are judged as for any pull request.
- **S20: the order inside one invocation.** Recognise (with the rebuild), take the approval, wait for the rollup's checks (the `--wait` of §11.3.3, default 40 minutes), then re-read each constituent's head and state just before the merge; the rebuild is not repeated, because `--match-head-commit` binds the rollup head and a moved base makes the rollup behind, which is refused. A rollup is merged only with a passing `ci-gate` check among its checks.
- **S20: a rollup opened in an earlier run** merges through `delphi merge <rollup>` on a new approval of its constituents (`all` typed, or a quote naming every number; OD-16 for `<PR>...`). The approval of `--all` never reaches a rollup: a rollup is never merged from the queue.
- **S20: ledger rows.** Each constituent gets `approved` before the merge and `merged` (or `failed`) after it, carrying both `rollup: <number>` and `carried_into: <number>` (the same value; AC-20 names the second), and the rollup gets one `rollup_merged` row. There is no `approved` row for the rollup itself (invariant 4).
- **S20: a constituent closed under OD-17 keeps its branch.** Cleanup (§3.3) never removes the branch of a pull request that is not `MERGED`, and this amendment does not widen that rule; such a branch is reported and removed by hand. A departure from AC-20's "cleanup removes each branch" for that case only.
- **S20: a red rollup** is refused with its reasons and left open; bisection (§13.5) is S21.
- **S21: what counts as red.** A rollup is bisected only when its checks finished, `ci-gate` failed, and nothing else refuses it (no constituent moved, none closed). A rollup still running, one without `ci-gate`, or a stale one is refused as in S20 and never bisected; a dry run never bisects.
- **S21: the approval carries to halves of the approved set only** (invariant 4). Before splitting, every constituent of the red rollup must be a `(pr, head)` the operator approved in this invocation, or nothing is built; each half is built from the base tip with the builder of S18 (which re-reads each constituent, so a pull request that has become gate-changing, moved or stopped being ready is left out and goes to the serial path) and opened as in S19, and `open` refuses a half that carries a pair the approval does not name. Adding a pull request to a half is never possible: a new batch needs the operator again.
- **S21: deciding on two halves.** Both halves are opened at once and the command waits for both. One green and one red: the green half merges the S20 way and the red one is split again, its halves built on the new tip (so "the other half is rebuilt on the new base" happens by building the next round's halves from the tip). Both red: each is split in turn. Both green: "red together, green apart" (§13.5): neither merges, both are closed, every constituent gets a `rollup-red` entry with that detail and goes to the serial path. A half whose checks have not finished within the wait is left open, and so is its sibling, with a line naming them; `delphi merge <half>` later judges it on its own (its round is read from the ledger), and the "red together" test is then not made.
- **S21: rounds.** The red rollup a batch opened is round 0, its halves round 1, theirs round 2. A red half of one is isolated: `rollup-red`, handed to `merge fix`. A red half of two or more in round 2 is not split again: its pull requests go back to the serial path (they stay queued; `--all` without `--batch` takes them), with a `rollup_serial` ledger row and no error entry, because none of them is known to be the bad one.
- **S21: superseded rollups.** A red rollup, and a green half not merged because both halves were green, is closed with a comment that says why and names its halves, and its `delphi-rollup/*` branch is removed by `cleanup::cleanup_closed_rollup`: only a closed pull request on a `delphi-rollup/` branch whose tip is still the head the command pushed, and not while an open pull request is based on it. A red rollup is never merged.
- **S21: the books.** Ledger rows: `rollup_half` (the half's number, its parent and round), `rollup_bisected` (the red rollup and its halves), `rollup_closed` (with the reason), `rollup_serial`; error entries: `rollup-red` per isolated constituent or per constituent of a rollup red together and green apart. `delphi merge status` lists each open rollup the ledger knows, with its round and parent when it is a half (S22 adds the rest of the status lines).
- **S22: the session's approval, unchanged.** `--auto --batch[=N]` takes the session's own approval (`auto` typed, or a quote asking for automatic merging) and the rules of §3.5, and batches only queued pull requests it would merge one at a time; the `(pr, head)` pairs a rollup carries are those the session chose at that poll, so invariant 4 holds as for `--all --batch`. A rollup opened outside the session is never merged by it (and one wrongly queued is refused as in S20).
- **S22: never waiting.** A session never waits on a rollup's checks: at each poll it reads each rollup it has in flight; still running is left for the next poll (not an error); green merges (S20); red is bisected (S21), its halves opened and read at later polls. Two halves of one parent are decided together, by S21's rule, at the first poll at which both have finished, so "red together, green apart" is still tested; a half whose sibling no longer exists is decided alone. A rollup made stale by a move of the base or a constituent is closed (no error): a half is built again from the tip at its round, a first rollup's pull requests go into the next batch.
- **S22: one rollup at a time.** A new batch opens only when nothing is in flight; meanwhile a pull request that could join a batch waits for it (so a serial merge does not make the rollup behind), and everything else goes on (labelling gate-changing pull requests, refreshing, merging what bisection sent to the serial path). `--max-prs` counts constituents: a batch takes at most the merges left, and constituents in flight count before they merge. Each `rollup-red` entry is one error toward `--pause-after-errors` (a rollup of four red together and green apart is four). Pull requests a bisection sent to the serial path are not batched again in that session. `--auto --batch --dry-run` is refused: a session has no dry run.
- **S22: the books.** Each rollup a session opens (a batch or a half) gets a `rollup_session` row with the session id; `session_start` records `batch`, `session_end` the rollups opened and still open. `merge status` adds the session to each open rollup's line and one line for the latest batching session (opened, merged with the pull requests they carried, bisected).
## 14. Amendment (operator, 2026-11-22): no macOS run for a pull request that changes only documentation

**Approval, stated plainly.** The operator's words, in a host session on 2026-11-22: "keep building optimistically in the order you defined", after "keep building anything you can" earlier the same day. The order named this item I2 of the CI velocity plan: skip the macOS jobs for pull requests that change only Markdown, failing closed, with `ci-gate` still the one required check. The amendment is approved in advance on those words; the operator has not read this text and no Council has reviewed it. It changes `.github/`, so its pull request is gate-changing (§3.4) and the operator merges it at a terminal. It extends §12.2.1 (the skips `ci-gate` accepts) and changes nothing else.

### 14.1 The problem

The macOS jobs are the whole critical path of CI (about 20 minutes at the median on 2026-11-22, against about 5 for the slowest Linux job) and take scarce slots (five at once for the account; three jobs per run since spec 125-A2). A pull request that changes only a guide, a mission note or the changelog waits for them and spends them, although nothing it changes is compiled, embedded or read differently on macOS, and the Linux jobs run every test on it anyway.

### 14.2 The additions

**14.2.1 A `changes` job.** A small Linux job, first in the run, checks out the test merge commit with its first parent and runs `.github/scripts/docs_only.sh`, which reads `git diff --name-status` between the base and the merge commit (plain git, no third-party action) and writes one output, `docs_only`. It is `true` only when all of these hold; otherwise it is `false`:

1. the event is a pull request (a push to `main` always runs everything);
2. the list of changed files could be read and is not empty;
3. every entry is an added or modified file: a rename, a copy, a deletion or a change of type is `false`;
4. every path is on the allow list (14.2.2). A path git has to quote never matches it.

An error of any kind is `false`. The answer and its reason are printed in the job's log.

**14.2.2 The allow list.** Markdown that no program embeds, and that no test reads in a way that could differ between Linux and macOS:

| Path | Why it is safe to skip macOS for it |
| :-- | :-- |
| `README.md`, `CHANGELOG.md` (the root files only) | No build script or `include_str!` embeds them; the spec reference check reads the changelog as text, on Linux. |
| `changelog.d/*.md` | Release-note fragments, read at release time, not by the program. |
| `docs/**/*.md` except `docs/reference/` | Guides and explanations. The few a test reads (`docs/guides/xenia-operator.md`, `desktop-app.md`, `headless-and-ci.md`, `docs/features.md`) are compared as text, the same on every system, and those tests run on Linux. `docs/reference/` is embedded by `crates/delphi/build.rs` and generated from the program's own output, so it is not on the list. |
| `missions/**/*.md` | Notes, plans, trackers and Council records. The tests that read some of them (the Xenia conformance documents, the spec reference check) compare text and run on Linux; `delphi lint`, which reads the Council records, runs only on Linux already. |

Not on the list, on purpose: `specs/`, `compiled/`, `skills/`, `agents/`, `themes/` and `schemas/` (read by the program, its lint and its tests; `specs/` is also embedded), `GOVERNANCE.md`, `SPEC.md` and `REVIEW.md` (embedded in the binary), `AGENTS.md` and `CONTRIBUTING.md` (read by tests), every file that is not Markdown (`llms.txt` included), and everything under `crates/`, `ui/`, `app/`, `dev/` and `.github/`. Widening the list is a change to this section.

**14.2.3 The macOS jobs.** `build-macos` needs `changes` and runs unless `changes` said `docs_only=true` (and, as before, unless the pull request is a draft). Its condition starts with `!cancelled()`, so a failed `changes` job does not skip it: when the check could not answer, macOS runs. `test-macos` runs when `build-macos` succeeded (`!cancelled() && needs.build-macos.result == 'success'`, written out because a job's default condition also looks at the jobs before the one it needs, so a failed `changes` would otherwise skip the halves). The Linux jobs, `lint`, `deny`, `ui`, `linux-sandbox` and `commits` are unchanged and run on every pull request.

**14.2.4 `ci-gate`.** It needs `changes` too, and `changes` must succeed (a failed `changes` fails the gate even when macOS then ran and passed: the run is rerun, not judged on a guess). It accepts `build-macos` and `test-macos` skipped in exactly two cases: on a draft pull request (§12.2.1), and on a pull request whose `changes` output is `docs_only == 'true'`. Every other rule of §12.2.1 stands.

### 14.3 Options considered

| Option | Kind | Why |
| :-- | :-- | :-- |
| A path filter on the workflow (`paths-ignore: ['**.md']`) | conventional | A workflow skipped by a path filter never reports, so the required `ci-gate` stays "Pending" and the pull request cannot merge. Not adopted. |
| A third-party "changed files" action | conventional | Does the same diff with more code and a new supplier with access to the run. Not adopted: `git diff` does it in one line. |
| Skip macOS for every `*.md` change outside `crates/` | removes a constraint | Saves more runs, but `specs/`, `skills/` and `agents/` are Markdown that the program embeds or its tests read. Not adopted. |
| A `changes` job with a short allow list, failing closed; `ci-gate` judging the skip | named method (a "changes" job feeding job-level `if:`, as in many monorepos with required checks) | **Adopted.** |

### 14.4 Authority

Nothing here widens an agent's authority. The `changes` job reads the diff and writes one output; it has no token beyond the default `contents: read`. The script runs from the pull request's own checkout, so a pull request could change it to answer `true`; it could as well delete the macOS jobs from `ci.yml`, and both are changes under `.github/`, which are gate-changing (§3.4) and merged only by the operator. A pull request that changes only Markdown on the list cannot change the script.

### 14.5 Slices (one pull request; gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S24 | this amendment; `.github/scripts/docs_only.sh`; the `changes` job; the macOS jobs' condition; `ci-gate`'s needs and its docs-only skip; `CONTRIBUTING.md`'s sentence | 4 |

### 14.6 Acceptance criteria and verification

- **AC-24 (S24).** The script, run on a scratch repository, answers `true` for a guide, the readme with the changelog and a mission note, a new fragment and a new nested guide, and `false` for `docs/reference/`, a guide with code, a spec, `AGENTS.md`, a deletion, a rename, a non-Markdown file under `docs/`, `*.md.sh`, a `README.md` under `crates/`, a quoted name, an empty diff, a push and an unreadable base. `ci-gate`'s rule, run on sample results, passes a docs-only pull request with macOS skipped and fails a pull request that is not docs-only with macOS skipped. On this pull request's own run `changes` answers `false` (it changes `.github/`), and macOS runs once it is ready.
- **V-14.** The workflow passes `actionlint` and parses as YAML before the push; the script runs under `/bin/bash` 3.2. The first docs-only pull request after the merge shows `changes` `true`, the macOS jobs skipped and `ci-gate` green.

## 15. Amendment (operator, 2026-11-22 and 2026-11-23): a CI and merge strategy skill for the builder

**Approval, stated plainly.** The operator's words, in a host session on 2026-11-22: "when we're ready this should all become a agentic development ci/cd strategy skill for the builder", then "we'll want it to be useful in defining new projects going forward". The go, on 2026-11-23: "can we build any of the remaining work", answered with this skill first. The amendment is approved in advance on those words; the operator has not read this text and no Council has reviewed it. It extends §3.7 (the builder's skills) and changes nothing in §1 to §14. A skill is a governed path (`skills/`, `delphi_core::artifact`), so it is built against this spec, which owns the merge flow and the CI rules it collects.

### 15.1 The problem

The rules a builder needs to work at agent pace are spread over §11 to §14 here, spec 125 §10 and §11 (retries, macOS shards), spec 093 §11 (outside events on a schedule), spec 135 §14.10 to §14.12 (per-slice tracker files, claims across machines, a fast local gate), spec 088 §14 (generated views on demand), spec 036 §9 (changelog fragments), `CONTRIBUTING.md`, the merge guide and two measurement notes. No skill brings them together, and none of it is written so that it can be reused when a new project (`specs/external/<project>/`, a new repository) sets up its own CI.

### 15.2 The addition

A builder skill, `skills/agentic-ci-cd-strategy/`, Markdown only, in two parts:

1. **Delphi's own repository:** each rule in one or two lines, why it holds, and the section it comes from: the one required check; draft first; the flaky-test retry and its owner rule; outside events on a schedule; conflicts and generated files; merging, freshness, rollups and stacked pull requests; claims; the local gates and their limits; same-spec bundling.
2. **A new project:** a portable checklist and short templates (`templates/new-project-ci.md`), written without Delphi's names, each marked as a recommendation or as something Delphi measured, with the numbers.

It complements `git-pr-packaging`, `git-merge-and-conflict-resolution` and `ci-triage` and links to them rather than repeating them. It grants nothing: agents still never merge, and gate paths still need the operator (§3.8, §3.4). It is added to the builder's `authorized_skills`.

### 15.3 Options considered

| Option | Kind | Why |
| :-- | :-- | :-- |
| A section in `CONTRIBUTING.md` | conventional | Read by people, not loaded by a role on a task; and it says nothing about new projects. Not adopted. |
| Extend `git-merge-and-conflict-resolution` | removes a skill | That skill is about one branch's conflicts; CI layout, flaky tests and new-project setup would bury its decision table. Not adopted. |
| One skill with the Delphi rules in its body and the new-project templates beside it | named method (progressive disclosure: a short body, references loaded on demand) | **Adopted.** |

### 15.4 Slice

| Slice | Content | Hours |
| :-- | :-- | --: |
| S25 | this amendment; `skills/agentic-ci-cd-strategy/SKILL.md` and `templates/new-project-ci.md`; the builder's `authorized_skills`, `skills/CATALOG.md`, the generated catalog, the builder's pack golden and trigger cases in `dev/skill-evals/hard.json` | 3 |

### 15.5 Acceptance criteria

- **AC-25 (S25).** The skill validates against `schemas/skill-manifest.schema.json` (description at most 200 characters), is on the builder's list, links each Delphi rule to its source, keeps every template free of Delphi's names, and marks each new-project item as recommended or measured; `delphi lint` passes and `docs/reference/catalog.md` is current.

## 16. Amendment (operator, 2026-11-23): "no checks yet", and a spec compiler that is not the tree's

**Approval, stated plainly.** The operator's words, in a host session on 2026-11-23: "can we build any of the remaining work or is it all dependent on unmerged PRs?", answered "yes, starting with these `delphi merge` fixes", after the standing "keep building anything you can". The amendment is approved in advance on those words; the operator has not read this text and no Council has reviewed it. It changes `crates/delphi/src/merge/**`, so its pull request is gate-changing (§3.4) and the operator merges it at a terminal. It corrects §11.3.3 (the wait) and §11.3.4 (the check of the base), and §11.7's "a compiler that changed on the base"; it changes nothing else. (§15 is the amendment of pull request #899.)

### 16.1 The two faults, as seen on 2026-11-23

1. **An empty checks answer was a parse error.** `delphi merge <PR> --operator-said ... --wait 4h` refreshed #887, #889 and #892 (each pushed a new head), then read the new head's checks before GitHub had registered a run, and each failed with "could not read what `gh` returned: checks: EOF while parsing a value at line 1 column 0". The refreshes had worked; only the wait broke. `delphi merge refresh 890` on a conflicting pull request (which runs no CI, so has no checks) failed the same way. The cause, read from `forge.rs`: `gh pr checks <n> --json name,bucket` on a head with no checks prints nothing on standard output, says "no checks reported on the '<branch>' branch" on standard error and exits 1 (verified read-only with `gh` 2.103.1 on pull requests #1 to #3); `Gh::checks` accepted exit 1 as "a check failed, JSON follows", so the branch meant for "no checks reported" never ran and the empty text went to the JSON parser. The flow above it already treated an empty list as "not yet" while waiting and as a refusal at merge; `--auto` did not: it counted that refusal as an error and parked the head, so a session that refreshed a pull request could never merge it.
2. **The base check used the running binary's compiler.** After #890 (spec 088 §14: the group pages are no longer committed), `delphi merge` from a binary built before it reported "base main has DRIFTED: compiled/specs/console.md is missing ..." and wrote a `base-drift` entry, pausing `--all` and `--auto`. Worse, a stale binary's `refresh` wrote the nine group pages back into #896's branch, which then failed CI's `compiled_specs` test ("only the index is committed"). §11.7 had named the risk ("CI is the judge: the head goes red") but not that the flow itself reports false drift, nor that it writes old-format files into somebody's branch.

### 16.2 "No checks yet" (S26)

- `Gh::checks` reads `gh`'s exit code, standard output and standard error together. Empty output with "no checks reported" (or exit 8 with nothing said) is an empty list; empty output with any other message is the forge error it is, never an empty list; output that is not a JSON list is a parse error.
- An empty list is the state "no checks yet". At a merge decision it is never green: the refusal reads "no checks have reported on head `<sha>` yet: CI may not have started (or the pull request has a conflict with its base, and such a pull request runs no CI)", class `no-checks` as before. While a command waits (`<PR> --wait`, `--all`, a rollup's wait) it is pending, as checks still running are, until the bound. In an `--auto` session it is waiting, not an error, and the head is not parked.
- `refresh` does not need checks (§11.3.2 judges the branch, not CI), so it neither reads them as a blocker nor fails on them: a conflicting pull request is settled by the closed list or handed over with the conflicted paths named, as for any other.

### 16.3 A spec compiler that is not the tree's (S27)

**Options considered.**

| Option | Kind | Why |
| :-- | :-- | :-- |
| (a) A format constant the compile writes (into `index.md` or each JSON file), compared before judging or writing | conventional | Cheap, but it holds only if every change to the output bumps the constant. #890 changed the output and left `COMPILER` at `delphi-spec-compile/1`: the discipline it depends on already failed once. Bumping it also rewrites every committed JSON file. Not adopted. |
| (b) Run the tree's own compiler (`cargo run -p delphi -- specs compile` in the temporary worktree) | removes the constraint | Always right, but a full build per refresh and per base check: minutes and gigabytes on a machine whose disk already fills. Not adopted. |
| (c) Compare the compiler's source: the binary carries its own copies of `crates/delphi/src/spec_compile.rs`, `spec_views.rs` and `crates/delphi-core/src/specdoc.rs` (`include_str!`); before it compiles or judges a tree it compares them with the tree's, byte for byte | named method (a source fingerprint, as a build cache keys on its inputs) | **Adopted.** Nobody has to remember anything: any change to the compiler on the base makes an older binary refuse. Costs about 90 KB in the binary and one read of three files. |

**The rule.** `refresh` (after its merge, before its compile), the rollup build's compile, the check of the base (§11.3.4) and `repair-base` each compare the tree they are about to compile with the binary's copies. A tree with none of the three files (a repository that is not Delphi's own, as in the fixture tests) passes; a tree with any of them must have all three, equal. On a difference nothing is compiled or written: `refresh` and `repair-base` refuse ("this delphi binary's spec compiler is not the one in ...: rebuild delphi from an up-to-date `main`"), with no `refresh-refused` entry, since the fix is the operator's rebuild and not the builder's; the rollup build drops the constituent with that reason; the check of the base is "could not check it", never drift, so it writes no `base-drift` entry. For `refresh` the tree compared is the base merged into the pull request, which is the tree CI compiles: a pull request that changes the compiler itself is refused too, and is updated by hand or with `merge fix`.

**Limits.** A false refusal is possible (a comment edited in one of the three files makes every older binary refuse until rebuilt); that is the safe direction. The guard does not cover the frontmatter reader the compile borrows from `lint.rs` (it changes often, and its part in the output is small); CI remains the judge there, as §11.7 says. A binary built before this amendment has no guard: the fix starts with the first binary that contains it.

### 16.4 Slices (one pull request; gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S26 | §16.2: `Gh::checks` reads the exit code, output and error together; the "no checks yet" refusal; `--auto` waits on it; tests | 2 |
| S27 | §16.3: the compiler guard in `refresh`, the rollup build, the base check and `repair-base`; tests; the guide and the skill note | 2 |

### 16.5 Acceptance criteria

- **AC-26 (S26).** `gh`'s no-checks answer (exit 1, empty output, "no checks reported") reads as no checks, and an empty answer with any other message as an error; a refreshed head with no checks is polled through "no checks", then "running", and merged once green; a wait that runs out with no checks merges nothing; an `--auto` session merges such a head at a later poll with no error; at decision time the refusal carries the new words; `refresh` of a conflicting pull request with no checks settles it by rule or hands it over naming the conflicted file.
- **AC-27 (S27).** In a fixture repository whose base carries a compiler different from the binary's, `refresh` refuses with the rebuild message, pushes and commits nothing and writes no error entry, and the base check is unchecked, not drift; with the compiler equal again, the same refresh goes through and the base is current. The guard passes on this repository's own checkout.

## 17. Amendment (operator, 2026-11-24): the diff of a gate-changing merge is built locally

**Approval, stated plainly.** The operator's words, in a host session on 2026-11-24: "okay 906 is merged. prep the open fixes please", where the open fixes named this fault. The amendment is approved in advance on those words; the operator has not read this text and no Council has reviewed it. It changes `crates/delphi/src/merge/**`, so its pull request is gate-changing (§3.4) and the operator merges it at a terminal. It corrects how §3.4's "shows the whole diff" is done, and adds one line to the §15 skill; it changes nothing else.

### 17.1 The fault, as seen on 2026-11-24

`delphi merge 906` (843 changed files, +11,538/-984 lines, 822 of the files generated per-slice tracker files from spec 135 E3) failed before it asked for the confirmation: the flow read the diff it must show from GitHub (`gh pr diff`), and GitHub refuses the diff of a large pull request (about 300 files or 20,000 lines) with "diff too large". A gate-changing pull request could not be merged by `delphi merge` at all past that size; the operator merged #906 natively in the GitHub UI, which records no ledger row and no comment.

### 17.2 The rule (S28)

- The diff is never asked of GitHub: the `Forge` trait has no diff call. `delphi merge` builds it with git in the repository it runs in, from the **derived** commits of the record: the head commit (fetched from `origin` as `pull/<n>/head`, GitHub's ref, then as the head branch for a branch of this repository) and the base commit (fetched as the base branch), each fetch bounded by git's low-speed limit and skipped when the commit is already present. What is shown is `git diff <base>...<head>`, the same three-dot range as GitHub's pull request diff, CI and the rollup's union check. A commit that cannot be fetched fails the merge ("could not build the diff to show you"), and nothing is recorded or merged.
- A `--stat` summary (every file, with line counts) always comes first, then the patch. When the patch is longer than 5,000 lines, the patches of generated or bulk paths (`compiled/` and `missions/2026-10-23-foundational-design/tracker/`) are folded: the view says how many files and lines were folded and prints the `git diff <base>...<head> -- <paths>` command that shows them. A gate path (on the base's list, or on the built-in one) is never folded, and a patch whose header cannot be read is never folded.
- Unchanged: the confirmation needs the operator at a terminal typing the number back, a `chat-quote` is refused, and the merge is still `--match-head-commit` on the derived head.

### 17.3 The skill (S29)

`skills/agentic-ci-cd-strategy` names the macOS jobs as they are since #903 (spec 125 §12): `macos build`, `macos clippy` beside it, `macos tests (1)` and `(2)`, and `macos-rerun.yml`, which reruns once a macOS job that never got a runner; and it says that `delphi merge` builds the diff locally (§17.2). The builder's pack golden is regenerated.

### 17.4 Slices (one pull request; gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S28 | §17.2: `merge/show_diff.rs`; the `Forge` diff call removed; tests on a local bare remote; the guide | 2 |
| S29 | §17.3: the skill lines; the builder pack golden | 0.5 |

### 17.5 Acceptance criteria

- **AC-28 (S28).** In a fixture with a bare `origin` and an operator's clone that has not fetched the pull request: a gate-changing pull request with a few files shows its stat and its whole diff, and merges only after the number is typed; one with hundreds of generated files shows the stat, the gate and ordinary paths in full, and folds only the generated ones with their count and the command; a gate path inside a generated directory is never folded; a head that cannot be fetched fails and merges nothing; no diff is read from the forge.
- **AC-29 (S29).** The skill names the four macOS jobs and the rerun workflow, and the local diff; the builder pack golden matches; `delphi lint` passes.

## 18. Amendment (operator, 2026-11-24): only the newest run's checks on the head are judged

**Approval, stated plainly.** The operator's words, in a host session on 2026-11-24: "yes build it. 909 is merged", answering "Should I build it after #909 lands?" for this fix. The amendment is approved in advance on those words; the operator has not read this text and no Council has reviewed it. It changes `crates/delphi/src/merge/**`, so its pull request is gate-changing (§3.4) and the operator merges it at a terminal. It corrects how §3.2's "all checks pass" is read from GitHub; it changes nothing else.

### 18.1 The fault, as seen on 2026-11-24

`delphi merge 909` refused with "checks failed: macos tests" while GitHub showed the pull request green and `ci-gate` passed. `gh pr checks 909 --json name,state,bucket,link,workflow,event` (read-only, after the merge) returned 14 entries: 13 from run 45431007078, all SUCCESS (`ci-gate`, `macos tests (1)`, `macos tests (2)` among them), and one, `macos tests`, CANCELLED, from run 45430975730. Both runs are of workflow `ci`, event `pull_request`, on the same head (`gh api .../actions/runs/<id> --jq .head_sha` gives `80d98f48` for each). The older one was the pull request's draft-time run; GitHub cancelled it when the ready run started (the workflow's concurrency group), and its matrix job, still unexpanded and so named `macos tests`, was cancelled with it. `gh pr checks` already drops an older run's entry when the newer run has a job of the same name; a job whose name the newer run does not reuse stays. The flow counted every non-success entry as failed. Earlier pull requests showed the same pattern.

`gh pr checks --json` offers `bucket`, `completedAt`, `description`, `event`, `link`, `name`, `startedAt`, `state` and `workflow` (`gh` 2.103). No field gives the run id or the head commit; the run id is in `link` (`/actions/runs/<run>/job/<job>`).

### 18.2 The rule (S30)

- `Gh::checks` asks for `name,bucket,workflow,event,link` and reads the run id out of `link`. A link of another shape (a status from another service, a check run of another app) has no run.
- Every distinct run the checks name is read once for its `head_sha` (`gh api repos/{owner}/{repo}/actions/runs/<id> --jq .head_sha`, read-only). An entry from a run on any commit other than the pull request's current head is left out. A run that cannot be read, or more than 16 distinct runs, is an error, never a pass.
- Of the rest, per workflow and event, only the newest run is kept: the highest run id (GitHub numbers runs in the order they are created; a rerun keeps its id). An entry from an older run of the same workflow and event on the same head was superseded, and is left out. An entry with no run, or no workflow name, is always kept and judged as it is.
- What is kept is judged as before: an entry of the newest run that failed, was cancelled or timed out fails; one still running is pending; nothing at all is "no checks yet" (§16.2), so a head whose only checks came from another commit is never green.
- What was left out is said: each refusal about checks ends with "(ignored N check entries from superseded run R ...)" or "(... from run R on head X, not the current head Y)"; a ready merge shows the same line before the approval, and `merge status` appends it to "ready". The ledger's `checks` holds the judged entries only.
- It is applied in `check::evaluate`, which every path that reads checks goes through: `<PR>`, `--all`, `--auto`, `--batch` and the rollup's wait, `merge queue` and `merge status`.

### 18.3 Options considered

| Option | Kind | Why |
| :-- | :-- | :-- |
| (a) Ignore any `CANCELLED` entry | removes a constraint | Simple, but a job cancelled in the newest run (a timeout, a person pressing cancel) would read as green. Not adopted. |
| (b) Judge only `ci-gate` | conventional (what the ruleset requires) | Matches GitHub, but drops every other check from the flow's own judgement, and a repository without `ci-gate` would have nothing to judge. Not adopted. |
| (c) Keep the newest run per workflow and event on the head, judge every entry of it | named method (GitHub's own rule: the latest check run of a name on the commit counts) | **Adopted.** It drops exactly what a newer run replaced, keeps a red or cancelled job of the newest run red, and binds every judged entry to the head that `--match-head-commit` merges. |
| (d) Also read the ruleset and require `ci-gate` when it is required | conventional | Not adopted: every judged check must already pass, which is a superset of `ci-gate` whenever `ci-gate` reports (and `ci-gate` itself needs every job); GitHub still enforces the ruleset at `gh pr merge`; and reading rulesets is an extra call that needs more permission than reading checks. The rollup keeps its own `ci-gate` requirement (§13.2). |

### 18.4 Authority and limits

Nothing here widens authority: the flow still merges only the derived head with `--match-head-commit`, and the new calls are read-only. Leaving an entry out can only matter when a newer run of the same workflow and event on the same head exists, and that run's own entries are then judged; an entry from another head is never counted, in either direction. Limits: a workflow that starts two runs on one head for the same event on purpose (not the case in this repository) would have its older run's distinct jobs ignored; run ids are assumed to grow with creation time, which GitHub does but does not document as a guarantee. Checked live only read-only on #909; the flow change is proven by fake-forge tests.

### 18.5 Slice (one pull request; gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S30 | §18.2: `Check` carries workflow, event and run; `Forge::run_head`; `check::current_checks` in `evaluate`; the notes; tests; the guide and the skill line | 2 |

### 18.6 Acceptance criteria

- **AC-30 (S30).** With a fake forge: #909's checks (a cancelled entry from an older run beside an all-green newest run) merge, and the merge and `merge status` say "ignored 1 check entry from superseded run 45430975730"; a cancelled or failed entry in the newest run refuses; an older red run superseded by a newer green run merges; a newer run still running is pending (a wait keeps polling) even when the older run was green; entries from a run on another head never count, and only such entries is "no checks yet"; a run that cannot be read, or too many runs, is an error. `gh pr checks`'s JSON with these fields is parsed, the run read from the link.

## 19. Amendment (operator, 2026-12-02): batching is the default

**Approval, stated plainly.** The operator's words, in a host session on 2026-12-02: "i agree. your plan is approved and this path sounds good.", answering the plan recorded in §19.2 (a) to (d). On the rehearsal of §13 (S23, V-13.4) the operator said: "i'm comfortable trialing it in production instead of running a mock test". The amendment is approved on those words; the operator has not read this text and no Council has reviewed it. It changes `crates/delphi/src/merge/**`, so its pull request is gate-changing (§3.4) and the operator merges it at a terminal. Unchanged and absolute: agents never merge on their own; every pull request in a batch carries the operator's own approval (§13.4 invariant 4); a gate-changing pull request is never batched; there is no auto-merge.

**Read on top of §20.** §20 (2026-12-03) merged before this section did, and wins where the two meet: strict mode is off, a pull request that is only behind merges on its own green CI, and the serial path refreshes a pull request only when GitHub reports it conflicting (`DIRTY`, §20.2). Item (c) below is superseded and item (b) restated on that rule; the default batch, `--no-batch`, the routing, the waiver of S23 and the operator's words above stand as approved.

### 19.1 The problem

On 2026-12-02 the strict `ci-gate` rule (§12.2.1) refused a head that did not contain the base tip, so on the serial path of §11.3.3 every merge to `main` makes every other open pull request behind: each is refreshed and its CI run again, about 19 minutes, before it can merge. The rollup of §13 (S17 to S22, all built) removes that cost, but only when the operator remembers `--batch`. The bottleneck stays until batching is what `delphi merge` does by itself. (Since §20 the behind refresh is gone; the default batch still lands N pull requests on one CI run, and tests them together on the tip before they land, which a serial merge of heads tested apart does not.)

### 19.2 The rule (S31)

- **(a) Batching is the default for two or more.** `delphi merge <PR> <PR>...` and `delphi merge --all` with two or more queued pull requests take the batch path of §13.2 without `--batch`: a rollup of up to 4 (the default size of OD-14; `--batch=N` still takes 2 to 8). `--no-batch` keeps the serial path of §11.3.3; `--batch` and `--no-batch` together are a usage error, and `--no-batch` belongs to `<PR>...` and `--all` only. One pull request (`delphi merge <PR>`) is unchanged. `--auto` is unchanged: a session batches only with `--batch` (§13.14 S22). `--dry-run` on two or more prints the candidate, as `--batch --dry-run` did.
- **Routing, when batching by default.** The choice of §13.2 step 1 is made first. Fewer than two that may be batched: every pull request takes the serial path, in the order given (a rollup of one costs a CI run and saves none). Otherwise the chosen ones make the rollup; after it, those skipped for a reason (gate-changing, red, a draft, no approved spec) and those the build left out (`rollup-refused`, `rollup-stale`) take the serial path, which merges or refuses each as it always did, with its own approval; those left out only because the batch was full are not merged in this run and wait for the next. An explicit `--batch` keeps its §13 meaning exactly: only the rollup, nothing serial after it.
- **(b) Refresh only on a conflict (restated on §20.2).** The rollup is built on the current base tip (§13.2 step 3), so a constituent that is behind is never refreshed to join it. A refresh happens only on the serial path, and there only as §20.2 says: when GitHub reports the pull request `CONFLICTING` (`DIRTY`) and nothing else stands in the way but "no checks yet". A pull request that is only behind is never refreshed on either path. A constituent that conflicts with the base is not chosen for the rollup (§20.2) and takes the serial path, where it is refreshed; one the build left out for a conflict with another constituent outside the closed list (§13.2 step 3) takes the serial path too, and is refreshed only if it conflicts with the base.
- **(c) Superseded by §20.** As approved on 2026-12-02 this item kept the strict ruleset on, so the serial path refreshed every pull request that was behind. §20 (2026-12-03) turned strict mode off: the serial path (a single pull request, `--no-batch`, a gate-changing pull request, the serial remainder of a default batch) merges a behind head as it is and refreshes only a conflicting one.
- **(d) The skill and the docs** (`docs/guides/merging-core-changes.md`, the builder skills `git-merge-and-conflict-resolution` and `agentic-ci-cd-strategy`, the command's help and `docs/reference/`) present batching as the default and `--no-batch` as the way back.

### 19.3 What this changes in §13 and §11

- §11.3.3's `--all` paragraph now describes `--all --no-batch` and the serial remainder of a default batch, read with §20.2: each pull request is merged at its own green head, and only one that conflicts is refreshed and waited for.
- §13.14 S21: pull requests two rounds of bisection did not isolate "stay queued; `--all` without `--batch` takes them". With batching the default, a plain `--all` would batch them again; they are merged with `delphi merge --all --no-batch` (or named one at a time).
- §13.12 S23 is **waived**: the operator's rehearsal (V-13.4, two scratch pull requests and a hand-made rollup) is not run. The first real batch is the experiment of §13.6: after it merges, each constituent is read with `gh pr view <n> --json state,mergedAt,mergeCommit`. GitHub's indirect-merge marking is documented, not tested here; a constituent it does not mark, whose approved head is in the base, is closed with a comment linking the rollup (OD-17, built in S20). V-13.5 (merges per hour from the ledger) stays, counted from the first real batch.

### 19.4 Options considered

| Option | Kind | Why |
| :-- | :-- | :-- |
| (a) Keep `--batch` opt-in and document it | status quo | Changes no code, but leaves the 19-minute refresh after every merge whenever the flag is forgotten. Not adopted. |
| (b) Batch by default for two or more, `--no-batch` to opt out | conventional (bors and merge queues batch by default) | **Adopted** by the operator, 2026-12-02. |
| (c) Turn the strict ruleset off and merge serially without refresh | removes a constraint | Rejected on 2026-12-02 (lands results no CI run tested, the red `main` of §11); adopted the next day as §20, with `main`'s own CI after each merge and a revert as the remedy. Batching by default stands beside it. |

### 19.5 Slice (one pull request; gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S31 | §19.2: the default and `--no-batch` in the parser and `cli`; `merge/batch_default.rs` (size and routing); `rollup_pr::batch_chosen` returns what the build left out; the help, `docs/reference/`, the guide and the two skills | 3 |

### 19.6 Acceptance criteria (each mapped to its test, spec 133)

- **AC-31a.** Two or more pull requests batch by default, at size 4: `batch_default::tests::two_or_more_batch_by_default_and_one_does_not`; the parse of `merge 5 6` and `--all` in `parse_tests::no_batch_and_the_default`.
- **AC-31b.** `--no-batch` keeps the serial path; `--batch --no-batch`, and `--no-batch` with `--auto` or a subcommand, are usage errors: `batch_default::tests::no_batch_keeps_the_serial_path_and_an_explicit_size_wins`, `parse_tests::no_batch_and_the_default`.
- **AC-31c.** A single pull request is unchanged (the serial path): `batch_default::tests::two_or_more_batch_by_default_and_one_does_not`.
- **AC-31d.** Fewer than two that may be batched take the serial path; after a rollup, skipped and left-out pull requests take it in order and a full batch's remainder waits: `batch_default::tests::fewer_than_two_batchable_send_everything_down_the_serial_path`, `..._the_rest_go_serial_after_the_rollup_and_a_full_batch_waits`, `..._a_pull_request_the_build_left_out_joins_the_serial_path_in_order`.
- **AC-31e.** The rollup path itself is unchanged: the existing `rollup_pr_tests`, `bisect_tests` and `auto_batch_tests` pass through `batch`, which now calls `batch_chosen`.
- **AC-31f.** The help, `docs/reference/` and the guide agree: `cargo test -p delphi --test docs` and `delphi lint`.
- **AC-31g (with §20).** A pull request that is only behind joins the default rollup and is not refreshed for it; one that conflicts with its base, or changes a gate, is not chosen and takes the serial path, where only a conflicting one is refreshed: `batch_default::tests::behind_ones_join_the_default_rollup_and_a_conflicting_one_takes_the_serial_path`, and §20's AC-32a and AC-32b for the serial path itself.
- **V-13.5 (measurement, unchanged).** Merges per hour, CI runs per merged pull request, red rollups and their rounds, from the ledger, starting with the first real batch.

## 20. Amendment (operator, 2026-12-03): no strict mode, Linux-only pull request CI, a fast path for specs, a narrower terminal gate

**Approval, stated plainly.** The operator's words, in a host session on 2026-12-03: "yeah i hate strict mode so absolutely let's ditch it. adopt all your suggestions. and can we design that effort in a way that doesn't take the whole night to merge so we can get unblocked?" The suggestions adopted are items 1 to 5 of §20.2 to §20.6, as the coordinating session put them to the operator. Later the same night, relayed by the coordinating session: "i'd like to make sure the agent stays with actual best practices", which §20.7 records. The amendment is approved on those words; the operator has not read this text and no Council has reviewed it. It changes `.github/`, `merge-gates.toml` and `crates/delphi/src/merge/**`, so its pull request is gate-changing (§3.4, as it stands on the base) and the operator merges it at a terminal. This spec carries the CI policy for the change; where it touches the CI layout it cites spec 125 §11 and §12 (the macOS build once, two test halves and Clippy beside it), whose layout is unchanged. It supersedes §11.3.1's refusal of a head that is behind, the strict setting of OD-10 and §12.2.1, and, if §19 (pull request #950) merges, its item (c) ("the strict ruleset stays on"). Unchanged and absolute: agents never merge on their own; a gate-changing pull request needs the operator at a terminal; there is no auto-merge.

### 20.1 The problem, as seen on 2026-12-02 and 2026-12-03

Strict mode (§12.2.1's `strict_required_status_checks_policy: true`) makes every merge to `main` turn every other open pull request BEHIND, and a BEHIND pull request cannot merge until it is refreshed and its whole CI run again, macOS included: about 20 minutes each, serially, so a night of approved pull requests took the night to land. Rollups (§13) help only for sets the operator batches. Three other costs stacked on top: pull request CI waited on the macOS jobs, the scarcest runners (five at once for the account), although the Linux jobs run every test; a spec pull request, which compiles nothing, ran the whole suite; and the terminal-only list (§3.4) held back pull requests that change only rules text, such as `AGENTS.md`, `CONTRIBUTING.md` and `spawn_sites.toml`.

What is given up, knowingly: a pull request green on its own head can still clash in meaning with something that merged after its CI ran (the identical-line case of §11.1 item 3 is one). `main`'s own CI after each merge catches it, the base check of §11.3.4 still runs after every merge the flow makes, and the fix is a revert. A set that is risky together goes through a rollup, which is tested as one before it lands.

### 20.2 Strict mode off; `delphi merge` refreshes only a conflict (S32)

- **The operator's step, not done by any agent.** The ruleset (id `25768711`) keeps its three rules and `ci-gate` stays required; only the policy changes to `"strict_required_status_checks_policy": false`, in the call of §12.2.1 with that one value changed.
- **Behind is said, never refused.** `evaluate` still reads `behind_by` (a failed compare is still an error, never a pass) and `merge queue` names the count, but it is no refusal: a pull request merges when it is open, not a draft, queued, mergeable, every check of its newest run on its own head passes (§18), and its spec is approved. No `behind` entry is written any more; old ones are still read as class `behind`.
- **A refresh only on a conflict.** The serial path (`<PR>`, `--all`, `--auto`) refreshes a pull request only when GitHub reports it `CONFLICTING` (`mergeStateStatus` `DIRTY`) and nothing else stands in the way except "no checks yet" (GitHub runs no CI on a conflicting head). The refresh, the wait, the two-round bound, the attestation carried to a head the same run made (OD-8) and `--auto`'s refresh-and-move-on are §11.3.3 as before, with "behind" read as "conflicts". A conflicting pull request that is red, or whose checks run, is refused and not refreshed. `delphi merge refresh <PR>` run by hand still updates one that is only behind.
- **The batch path.** A constituent that is behind joins a rollup as before. A rollup that is behind a base that moved since it was built is no longer stale: it merges on its own green CI when the manifest's base is still in the base branch (an ancestor of the tip) and GitHub does not report it conflicting. A rollup that conflicts, or whose manifest base left the branch, is stale (§13.8) and is built again on the tip, which is the batch path's refresh.
- **The stale-check logic of §18 with macOS absent.** An ordinary pull request's run has no macOS results: `gh pr checks` lists the skipped jobs with bucket `skipping` (the matrix job unexpanded, as `macos tests`), which is neither failed nor pending, and `ci-gate` passes; nothing else changes in §18.

### 20.3 Pull request CI: Linux only, macOS on `main` and rollups, a fast path (S33)

**macOS.** `build-macos` and `clippy-macos` (and with them the two `test-macos` halves) run on every push to `main`, and on a pull request only when its branch starts with `delphi-rollup/` (a rollup, §13.3), it is not a draft and it is not on the fast path. An ordinary pull request runs Linux only. The branch name is the author's to choose, so it can only add macOS runs to a pull request, never remove a rollup's.

**The fast path.** `changes` (spec 094 §14) widens: `.github/scripts/docs_only.sh` now answers `fast`, true only for a pull request whose every changed file is added or modified and on the list of §14.2.2 or under `specs/**/*.md` or `compiled/**`; any rename, deletion, other path, push or error is false, as before. On the fast path `test-linux-lib`, `ui`, `linux-sandbox` and macOS are skipped, the `lint` job skips Clippy, and `test-linux-integration` runs only its first step, the static spec checks (`spec_refs` and `compiled_specs`, the compile drift check). The repo lint, `deny` and `commits` run as always. A spec pull request then merges in minutes. What it gives up: a test that reads a spec's text other than those two (for example `train_options`, which reads spec 125, and the `about/` seed `crates/delphi/build.rs` embeds) runs on `main` after the merge, not on the pull request.

**`ci-gate`.** It needs the same jobs, and its judgement moves to `.github/scripts/ci_gate.sh` so that it can be tested. A job counts when it succeeded, or was skipped in exactly these cases:

| Job | Skipped is accepted on | Not accepted on |
| :-- | :-- | :-- |
| `build-macos`, `clippy-macos`, `test-macos` | a pull request that is a draft, is not a rollup, or is on the fast path | a ready rollup off the fast path; a push to `main` |
| `test-linux-lib`, `ui`, `linux-sandbox` | a pull request on the fast path | every other pull request; a push to `main` |
| `commits` | a push to `main` | a pull request |
| `changes`, `test-linux-integration`, `lint`, `deny` | never | always required |

So: an **ordinary pull request** passes with Linux green and macOS skipped; a **rollup pull request** passes only with macOS green too (unless every file is on the fast path); a **push to `main`** passes only when every job but `commits` succeeded. `changes` must succeed: when it fails, every job runs (each condition starts with `!cancelled()`) and the gate fails, so the run is rerun, never judged on a guess. `changes` runs both scripts' self-tests before it answers, so a script that answers wrong fails the run.

**Options considered.**

| Option | Kind | Why |
| :-- | :-- | :-- |
| Keep strict mode and batch everything | status quo plus §19 | Every merge still makes every other pull request behind; only rollups escape it. Not adopted. |
| GitHub Merge Queue | conventional | Needs an organization-owned repository (§13.7). Not adopted. |
| Strict off, Linux-only pull request CI, macOS after the merge and on rollups, revert on a red `main` | named method ("optimistic merging" with post-merge verification, as trunk-based teams run it) | **Adopted** by the operator, 2026-12-03. |
| Skip macOS by a path filter on the workflow | conventional | A workflow skipped by a filter never reports and the required `ci-gate` waits forever (§14.3). Not adopted. |

### 20.4 The terminal-only list narrows (S34)

Before (`merge-gates.toml` and `gates::DEFAULT_GATES` on 2026-12-02): `.github/**`, `deny.toml`, `GOVERNANCE.md`, `REVIEW.md`, `AGENTS.md`, `context/heuristics.md`, `merge-gates.toml`, `crates/delphi/tests/spawn_sites.*`, `crates/delphi/tests/must_run.rs`, `crates/delphi/tests/home_isolation.rs`, `crates/delphi/tests/deny_policy.rs`, `crates/delphi/tests/app_grants.toml`, `crates/delphi-engine/src/service_gates_tests.rs`, `crates/delphi/src/merge/**`.

After: `.github/**`, `GOVERNANCE.md`, `REVIEW.md`, `merge-gates.toml`, `crates/delphi/src/merge/**`, and `deny.toml`, the ratchet tests (`must_run.rs`, `home_isolation.rs`, `deny_policy.rs`, `app_grants.toml`, `service_gates_tests.rs`), kept on the operator's choice (2026-12-03: "follow your recommendation on the ratchet that's safer"): they rarely change, and they are what stops an agent weakening a safety check to get green. `AGENTS.md`, `CONTRIBUTING.md`, `spawn_sites.toml`, `context/heuristics.md` and skills merge with the operator's words in chat, like any pull request: they still need the operator's approval and green CI, never an agent's own. The list is read from the base, so the narrowing takes effect only once this pull request is on `main`; this pull request itself changes `.github/` and stays terminal-only either way. `GOVERNANCE.md` does not list these paths (its §1.1 bullet says only that agents never merge and a native merge by the operator is valid), so no charter edit is needed. `GOVERNANCE.md` §5.5's "flagged Red at merge" for host-executed files is a daemon rule, unchanged.

### 20.5 A spec on `main` before its slices (rule; enforcement a later slice)

A slice starts only once its spec is approved **on `main`**: a builder branches from `origin/main` after the spec pull request has merged, never from a spec branch. A pull request stacked on a spec branch lands on that branch, not on `main` (the #915 miss), and its spec's approval is not on the base `delphi merge` reads (§3.2). Written in `CONTRIBUTING.md`, `AGENTS.md` and the builder's packaging skill. Enforcement in `delphi forge claim` (refuse a claim when the spec is not approved on `origin/main`) is a later slice of spec 135, not built here.

### 20.6 Next slice, not built here: committed generated files (S37)

Committed generated files (`compiled/`, the generated references) still conflict between parallel pull requests, and a conflict now costs a refresh. The next slice generates `compiled/` at merge time, or settles it by a git merge driver that reruns the compile; about 6 to 10 hours, its design to be written as an amendment first.

### 20.7 Lessons of 2026-12-02/03 in the builder's skills (S36)

- `git-merge-and-conflict-resolution`: update a branch only on a conflict (`DIRTY`) or when it breaks after a merge; behind alone means do nothing. Never force-push a pushed branch: on 2026-12-02 a rewritten branch others had built on left its old commits in their history, and four pull requests were refused as two-spec bundles.
- `git-pr-packaging`: branch from `origin/main` only once the spec is approved there, never stacked on a spec branch; a spec pull request's frontmatter needs both `status: approved` and `approved_by:`; before queueing, check that the pull request names exactly one spec path in its `Implements-Spec` trailers; run `delphi merge <n> --dry-run` to see refusals early.
- `ci-triage`, the environment class: a job cancelled with no steps and no runner name is runner starvation (rerun the failed jobs; it is not the code); look at githubstatus.com before diagnosing when nothing starts; `fork: Resource temporarily unavailable` and timing failures under load (an `uptime` load above about 15) are the machine: rerun the one test alone and report it.
- `agents/builder/AGENT.md`: a pause or stop order covers your own background watchers, polls and loops too, not only builds.
- `agentic-ci-cd-strategy` and `docs/guides/merging-core-changes.md` say §20's rules.

### 20.8 Authority

Nothing here widens an agent's authority. Every merge still needs the operator's words (a chat quote) or the operator at a terminal; a gate-changing pull request still needs the terminal and the whole diff. Narrowing the list moves paths from "terminal" to "the operator's words in chat", never to an agent's own decision. The CI change removes checks from pull requests, never from `main`; a red `main` is still a red mark and still blocks nothing on its own, as before. The ruleset change is the operator's.

### 20.9 Slices (one pull request; gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S32 | §20.2: no `behind` refusal; refresh only on a conflict on the serial path; a rollup behind but not conflicting merges, a conflicting one is stale; tests | 2 |
| S33 | §20.3: macOS on `main` and rollups; the fast path in `docs_only.sh`; `ci_gate.sh` and both self-tests in `changes` | 2 |
| S34 | §20.4: `merge-gates.toml` and `DEFAULT_GATES` | 0.5 |
| S35 | §20.5 and the rest: `CONTRIBUTING.md`, `AGENTS.md`, the merge guide, the `agentic-ci-cd-strategy` skill, the command's help and `docs/reference/` | 1 |
| S36 | §20.7: the builder's skills and `AGENT.md` | 1 |
| S37 | §20.6, designed in §21 (approved 2026-12-05): generated files stop conflicting; **not built**, next | 6-10 |

### 20.10 Acceptance criteria (each mapped to its test, spec 133)

- **AC-32a (S32).** A pull request that is only behind merges its own head with no refresh, `--all` over pull requests left behind by earlier merges merges each head as it is, `status` calls it ready and `queue` names the count: `wait_tests::a_pull_request_that_is_only_behind_merges_its_own_green_head_and_is_never_refreshed`, `flow_tests::a_pull_request_behind_the_base_is_not_refused_it_merges_on_its_own_green_checks`, `flow_tests::after_one_merge_of_a_batch_the_next_pull_request_that_is_only_behind_still_merges`, `flow_tests::a_behind_pull_request_is_queued_with_its_count_said_and_status_calls_it_ready`; a failed compare is still a failure: `flow_tests::a_failed_compare_is_a_forge_failure_never_a_pass`.
- **AC-32b (S32).** A conflicting pull request is refreshed, waited for and merged at its new head with the approval carried over; one that conflicts again gets a second round and then a stop of class `conflict`; one with no checks yet is refreshed; one red or pending is refused and not refreshed; a dry run and a gate-changing one are never refreshed; `status` says it will be refreshed: the `a_conflicting_pull_request_*`, `a_base_that_keeps_moving_*`, `all_merges_each_*`, `conflicting_and_red_*`, `no_wait_*`, `a_new_head_that_goes_red_*`, `an_auto_session_*` and `status_says_a_conflicting_*` tests in `wait_tests.rs`; `flow_tests::a_gate_changing_pull_request_that_is_behind_merges_at_the_terminal_and_a_conflicting_one_is_refused_not_refreshed`.
- **AC-32c (S32).** A rollup behind a base that moved merges; one that conflicts is stale and never merges: `rollup_pr_tests::a_rollup_behind_a_base_that_moved_merges_and_one_that_conflicts_is_stale`.
- **AC-32d (S32).** A run with the macOS jobs `skipping` and `ci-gate` green is green: `flow_tests::a_pull_request_ci_with_the_macos_jobs_skipped_and_ci_gate_green_is_green`; §18's tests in `checks_tests.rs` pass unchanged.
- **AC-33 (S33).** `ci_gate.sh --self-test` (19 cases: an ordinary pull request passes with macOS skipped and fails with a Linux job skipped or failed or `changes` failed; a fast-path pull request passes without the test jobs and fails without the spec checks or the lint; a rollup fails with any macOS job skipped or failed unless on the fast path; a push to `main` fails with macOS or `ui` skipped or any job failed; a pull request fails with `commits` skipped) and `docs_only.sh --self-test` (17 cases: true for a guide, a nested guide and the readme, a mission note, a new spec, a spec with its compiled views; false for `docs/reference/`, a spec image, `AGENTS.md`, a spec with code, a `README.md` under `crates/`, a deletion, a rename, a non-Markdown file under `docs/`, `*.md.sh`, an empty diff, a push, an unreadable base). Both run in `changes` on every run, under `/bin/bash` 3.2 locally.
- **AC-34 (S34).** `gates::tests::the_built_in_list_covers_the_documented_gate_paths` (the five, `deny.toml` and the five ratchet tests in; `AGENTS.md`, `CONTRIBUTING.md`, `spawn_sites.toml`, `context/heuristics.md`, skills out) and `gates::tests::the_committed_file_is_the_built_in_list`.
- **AC-35, AC-36 (S35, S36).** `delphi lint --repo .` and `cargo test -p delphi --test docs` pass with the rules, the guide, the skills, the catalog and `docs/reference/` regenerated.
- **V-20 (after the merge; cannot run in this pull request's own CI).** A workflow change runs from the pull request's own `ci.yml`, but this pull request's branch is not a rollup and changes `.github/`, so its run shows only the ordinary case: `changes` `fast=false`, macOS skipped, `ci-gate` green on Linux. Unverified until they happen: the first push to `main` after the merge (macOS runs, `ci-gate` requires it); the first rollup pull request (macOS runs); the first spec-only pull request (`fast=true`, the test jobs skipped, `ci-gate` green in minutes); and the first ordinary pull request merged while behind, once the operator has switched strict mode off. The workflow was parsed as YAML before the push; `actionlint` was not run.

## 21. Amendment (operator, 2026-12-05): committed generated files stop conflicting (S37)

**Approval, stated plainly.** The operator's words, in a host session on 2026-12-05: "s37 is approved". The design of this section is approved as recommended; the operator approved S37 without separate answers, so each of OQ-37-1 to OQ-37-4 takes its recommendation (§21.8, Decided). No Council or Panel has reviewed it. §20.6 recorded S37 as the next slice and said its design is "to be written as an amendment first"; the operator's "adopt all your suggestions" (2026-12-03) adopted the item, and this section, drafted by a builder session on 2026-12-04, is the design now approved. It keeps spec 088's intent that the compiled machine files are committed and checked. It takes the step 088 OD-14a already names (stop committing the index) and nothing more of 088. Approval is permission to build S37a to S37c (§21.6) in order: S37b before S37a, and S37c only after OQ-37-3's probe.

### 21.1 The problem, measured

The query, which anyone can repeat: every merge commit reachable from `origin/main` since 2026-11-22 (the day 088 §14 stopped committing the group pages), excluding the merges of pull requests and rollups, with the paths whose merged content differs from every parent (`git log --since=2026-11-22 --merges --cc --name-only origin/main`). That is an upper bound on hand or rule resolution: a clean merge followed by a regeneration in the same commit is counted too. On 2026-12-04 it gave 97 branch-sync merges, 74 of them with such a path:

| Path | Sync merges | What it says |
| :-- | --: | :-- |
| `compiled/specs/index.md` | 47 | 37 of the 47 had no spec source in the list: the rows conflicted because they were neighbours, not because both sides edited one spec |
| only paths under `compiled/` | 18 | a refresh, a push and a second CI run spent on generated files alone |
| `docs/reference/cli.md`, `delphi.1` | 16 each | every one beside `crates/delphi/src/main.rs`: the command table conflicted, and the reference followed it |
| `compiled/specs/data/<stem>.json` | 10 | every one beside the same spec's source: both sides edited one spec |
| `compiled/groups.toml` | 5 commits touched it | two new specs appended at the same end of the file |

So the cost is the index. A row carries its spec's status and source hash (088 invariant 6), so every edit of a spec rewrites its row, and two pull requests that edit or add specs in one group touch neighbouring lines. GitHub then reports the later one `CONFLICTING`, it runs no CI, and §20.2's refresh (a merge, a compile, a push, a whole Linux run) is the price. The per-spec JSON conflicts only when two branches edit one spec, which is a real overlap a person should see. The reference conflicts only with the code it is generated from, and no generated-file rule can settle that.

### 21.2 Options considered

| Option | Kind | Why |
| :-- | :-- | :-- |
| (a) A git merge driver for `compiled/` (`.gitattributes` plus a driver that takes one side and reruns `delphi specs compile`), set up by a `delphi forge setup` step | conventional (a custom merge driver) | **Not adopted.** GitHub computes mergeability and makes the merge on its own servers, where the local `merge.<name>.driver` setting does not exist, so a pull request the driver would settle locally is still `CONFLICTING` and still needs a refresh. Locally it adds nothing `merge refresh`, `forge sync` and the rollup do not already do by rule (§11.3.2, 135 §15.3, §13.4). A driver runs file by file in the middle of a merge, before the other files are settled, so it cannot compile the finished tree; it can only take a side and leave the tree stale for the drift check. It needs per-clone configuration that every worktree would have to repeat, and `CONTRIBUTING.md` ("Compiled specs") forbids one. |
| (b) `delphi merge` regenerates `compiled/` on the merge result | the flow's own rule | **Already built, kept.** The serial path refreshes a conflicting pull request and recompiles (§11.3.2, §20.2); the rollup merges each constituent and recompiles after each (§13.4). The flow makes no commit on `main` itself (it merges a head with `--match-head-commit`, §3.2), so regenerating "on the merge result" means a refresh, which is the cost being removed. |
| (c) CI regenerates on `main` after each merge and commits | conventional (a bot commit) | **Not adopted.** It needs a token that writes `main` past the ruleset: a commit no pull request's CI ran and no person approved. That widens authority (`AGENTS.md`, "Do not widen authority"; §20.8). Between the merge and the bot's commit, `main` would fail its own drift check. |
| (d) Stop committing `compiled/specs/index.md`; `delphi specs view index` prints it from the committed JSON | removes a named constraint, "the index is the committed entry point" (088 §14.2, OD-14a) | **Recommended.** It removes the source of 47 of the 74 resolutions and of all 18 compiled-only refreshes, with no driver, no bot and no change to the merge flow. The machine files, their schema and every check of 088 stay. 088 §14 took the same step for the group pages on the same grounds. The obstacle 088 named, that `AGENTS.md` links the index and is a gate path, is gone: §20.4 took `AGENTS.md` off the terminal-only list. |
| (e) Keep the index but drop the hash from its rows | narrows the conflict | **Not adopted.** 088 invariant 6 requires the status to be printed with the hash it was read at, and new specs would still add neighbouring rows. |

### 21.3 The rule (S37a)

- **What the compile writes.** `delphi specs compile` writes `compiled/specs/data/<stem>.json` and nothing else under `compiled/specs/` (`spec_views::COMMITTED` becomes empty). `compiled/groups.toml` stays hand-written and committed (088 OD-4).
- **The index on demand.** `delphi specs view index` prints the index page, rendered by the same function from the committed JSON and `compiled/groups.toml`, byte for byte what the committed file was. Like a group page (088 §14.2) it writes nothing, needs no workspace and reads no source spec. `delphi specs view` with no argument lists `index` beside the group ids. 088 §13's guard (no line depends on the whole set) still applies to it.
- **A left-over index is an orphan.** On a branch made before the change, `delphi specs compile --check` names `compiled/specs/index.md` as "not something the compile writes (an orphan)" (088 §4.3), and `delphi specs compile` removes it. `merge refresh`, `forge sync` and the rollup need no change: a conflict between a branch's edited index and the base's deletion is settled by `Rule::TakeBase`, which removes the file, and the compile then replaces the tree. **So S37a changes nothing under `crates/delphi/src/merge/**` or `.github/**`, and its pull request is not gate-changing** (§20.4). `docs_only.sh`'s self-test names `compiled/specs/index.md` only as a sample path under `compiled/**`, which stays on the fast path, so it is left as it is.
- **The pointers move.** `AGENTS.md` and `llms.txt` link `compiled/specs/` as a directory and name `delphi specs list` and `delphi specs view index` as the entry points. `CONTRIBUTING.md` ("Compiled specs") says the index is printed on demand, and replaces its "Conflicts in the index" bullet with the JSON case (two branches that edit one spec; `merge refresh` or `forge sync` settles it). The CLI reference is regenerated for the new `view` argument.
- **Spec 088's text.** The change answers 088 OD-14a and amends 088 §4.1 and §14.2. Its wording goes into 088 as a one-paragraph amendment in its own spec pull request (OQ-37-1), so that each pull request names one spec.

### 21.4 What stays as it is

- **`compiled/groups.toml`.** Two pull requests that each add a spec append at the same end and conflict. Five commits touched it since 2026-11-22; the refresh's union rule (`refresh::union_base_first`) settles it. A built-in `merge=union` attribute would settle it in local merges too, but whether GitHub honours `.gitattributes` merge attributes when it computes mergeability is neither documented nor probed (OQ-37-3), so nothing is added until it is.
- **The per-spec JSON.** Its conflicts mean two branches edited one spec. The source usually conflicts too, and a person should look.
- **`docs/reference/`.** Its conflicts came with the command table every time (§21.1), and `forge sync` already regenerates it once the code is settled. No change.

### 21.5 Authority and limits

Nothing here widens authority: no new path writes `main`, no driver runs code during a merge, and the merge flow is unchanged. What is given up: the compiled index is no longer readable on GitHub without running `delphi specs view index`, and a pull request's diff shows a spec's JSON rather than its index row. Not verified: that the conflicts fall by the measured share (V-37); that no person relies on reading the index on GitHub (to be searched again when S37a is built, as 088 §14.3 did).

### 21.6 Slices

| Slice | Content | Hours |
| :-- | :-- | --: |
| S37a | §21.3: `COMMITTED` empty; `delphi specs view index`; the index deleted; `--check` names a left-over one; the pointers in `AGENTS.md`, `llms.txt`, `CONTRIBUTING.md`; `docs/reference/` regenerated; tests; the tracker file. Not gate-changing. | 3-4 |
| S37b | 088's one-paragraph amendment (OQ-37-1), in its own spec pull request before S37a | 0.5 |
| S37c | only if OQ-37-3's probe shows GitHub honours it: `compiled/groups.toml merge=union` in `.gitattributes`, with a test that two branches adding specs merge with no conflict under plain `git merge` | 1 |
| V-37 | two weeks after S37a merges, the query of §21.1 again, recorded in the S37 tracker file | 0.5 |

About 5 to 6 hours, inside §20.6's estimate of 6 to 10. The S37 row of §20.9 stands for all of them.

### 21.7 Acceptance criteria (each mapped to its test when built, spec 133)

- **AC-37a.** The compile writes the JSON and no page: a fixture with two specs writes exactly `data/<a>.json` and `data/<b>.json` under `compiled/specs/` (the successor of `spec_compile::tests`'s file-list test).
- **AC-37b.** `delphi specs view index` prints the index rendered from the committed JSON, equal to `spec_views::render`'s index. It writes nothing and works with the sources removed, and `delphi specs view` lists `index`.
- **AC-37c.** A left-over `compiled/specs/index.md` is named as an orphan by `--check` and removed by the compile. A branch that edited the index, merged with a base that deleted it, is settled by `merge refresh` and by `forge sync` with the file removed and the compile current (an extension of the `TakeBase` fixtures in `refresh_tests.rs` and `forge_sync`'s tests, without changing `refresh.rs`).
- **AC-37d.** Two branches that each edit a different spec of one group, and two that each add a spec to one group, merge under plain `git merge` with conflicts only in `compiled/groups.toml` (none at all for the first pair); after `delphi specs compile` the tree is current (a fixture in `compiled_specs.rs`).
- **AC-37e.** The corpus test in `compiled_specs.rs` checks the on-demand index (every stem once) instead of the committed file; no file outside `specs/`, `compiled/` and `missions/` links `compiled/specs/index.md` (a test); `delphi lint --repo .` and `cargo test -p delphi --test docs` pass with the pointers and the reference regenerated.
- **V-37 (after the merge).** Over the two weeks after S37a merges, the query of §21.1 shows no sync merge whose only paths are under `compiled/`, other than `groups.toml` and the JSON of a spec both sides edited.

### 21.8 Decisions

**Decided** by the operator on 2026-12-05 ("s37 is approved"): approved as recommended; the operator approved S37 without separate answers, so each open question below takes its recommendation.

- **OQ-37-1. Decided: a one-paragraph 088 amendment** in its own spec pull request, merged before S37a (S37b).
- **OQ-37-2. Decided: yes**, losing the committed index on GitHub is acceptable; `delphi specs view index` prints it.
- **OQ-37-3. Decided: probe first.** S37c is built only if GitHub reports the second pull request of the probe mergeable.
- **OQ-37-4. Decided: no change** to `docs/reference/`.

The questions as they were put:


- **OQ-37-1. Where 088's change is written.** Recommend: a one-paragraph 088 amendment ("OD-14a answered: the index is printed on demand by `delphi specs view index`") in its own spec pull request, merged before S37a, so each pull request names one spec. The alternative is to let this section amend 088 §4.1 and §14.2 by reference, which is shorter but leaves 088's own text out of date.
- **OQ-37-2. Is losing the index on GitHub acceptable?** Recommend yes: `delphi specs list` and `delphi specs show` are what agents are told to use (`AGENTS.md`), and the group pages went the same way on 2026-11-22 with no complaint recorded. If a browsable page matters, a release step could publish it outside the repository; that is not proposed here.
- **OQ-37-3. `merge=union` for `groups.toml`.** Recommend a probe first: one throwaway pair of pull requests that each append to a file marked `merge=union`, read-only on `mergeStateStatus`, both closed after. Build S37c only if GitHub reports the second one mergeable.
- **OQ-37-4. The reference.** Recommend no change (§21.4). Keeping `docs/reference/` out of conflicts entirely would mean not committing it, which would break the documented reference on GitHub and defeat the docs drift test; that would need its own amendment.

## 22. Amendment 094-A1 (operator, 2026-12-06): merge by slice quote (S38)

**Status: approved.** `approved_by: operator (2026-12-06)  # on the operator's words, "merge 1024, approve 1025 and merge when ready"` (#1025 is this amendment's pull request; the words were relayed to the drafting session by the orchestrator of the operator's host session). The operator approved it without separate answers, so each open question takes its recommendation, except OQ-38-6 (§22.12). Drafted by a builder session on 2026-12-06 at the operator's request. No Council or Panel has read it; a cross-family red-team read runs on the S38a/S38b build pull request instead. Approval is permission to build S38a and S38b (§22.9) in order. Spec 094 keeps its status and its original `approved_by`. The operator's words, in a host session on 2026-12-06 at about 00:15: "what LOE would it take to allow merge instructions by slice OR number, giving you more autonomy for pre-approved build chunks for longer builds without sacrificing much operator oversight?", and, after the proposal this section writes down: "yeah let's draft and queue it. won't help tonight but i can see the real benefit".

### 22.1 Why

Today a chat-quote merge names its pull request by number (§3.2, `Target::Pr`) or the whole queue (`Target::Batch`); `--auto` is never run by an agent (§3.8). In a long build the operator approves a spec and its slice order, then has to come back for every pull request number, often hours apart. The number adds little oversight the slice name does not already give: the operator approved what the slice is, and §3.2 re-derives everything else at merge time. A slice quote lets the operator say once, by slice, which approved work may land, and see the pull request numbers afterwards (§22.6). It is narrower than `--auto` (one spec, named slices, a cap, an expiry) and narrower than a number quote in what the pull request may contain (§22.4).

### 22.2 The target and its grammar (S38a)

A new `Target::Slices`, used only when the caller asks for it: `delphi merge <PR> --operator-said "<words>" --by-slice`. Without `--by-slice` the quote is read as today (§3.2); there is no silent fallback from one target to the other. One pull request per invocation: `--by-slice` with two or more pull requests, `--all` or `--auto` is refused, and no rollup is built (§19 does not apply).

The quote passes `quote_ok` (§3.2) and is matched case-insensitively over whitespace-separated words, with `,` and `&` as words of their own:

```
slice-quote := ... "merge" ... spec-ref slice-set ...
spec-ref    := ["spec"] SPEC          SPEC: [0-9]{3}[a-z]?, naming exactly one file specs/SPEC-*.md on origin/main
slice-set   := item { sep item }
sep         := "," | "and" | ", and" | "&"
item        := SLICE | SLICE range-op SLICE
range-op    := "through" | "thru" | "to" | "-" | "–" | ".."      (each a word of its own, spaces around it)
SLICE       := an id of a row of SPEC's slice tables, e.g. H2, P4a, S37a, A1-S2
```

Examples: "merge 138b H2 through P1 when ready" (H2, H3, P1, in 138b's table order); "merge 138b H2, H3"; "merge spec 098 A1-S2 and A1-S3". A hyphen inside a word is part of the id, so `H2-P1` is one id, and since 138b has no slice of that name it is refused (below). The slice set ends at the first word that is not a SLICE, a sep or a range-op; words after it ("when ready", "once green") are allowed.

**Slice order.** SPEC's slice ids are the first cells of the rows of every table in the spec whose header's first cell is `Slice`, in document order, read from `origin/main`. A range is every id from its first end to its second, inclusive, in that order. **A range resolves when the quote is first used and is frozen in the ledger then** (§22.5): a slice added to the spec later, or a row moved, is never inside an earlier range.

**Refused, never guessed.** Each error names what was ambiguous and asks for clearer words or the pull request number:

1. no `merge`, no spec-ref, or a spec-ref with no slice after it (a bare number is never a slice quote);
2. slices of two different SPECs, or a SPEC that names no file or two files on `main`;
3. a word shaped like a slice id (`[A-Za-z]+[0-9]+[a-z]?`, or such words joined by `-`) that is not an id of SPEC;
4. a named id or range end that is the first cell of two rows in SPEC's tables;
5. a range whose second end comes before its first, or a range-op without two ends;
6. any of `not`, `don't`, `except`, `but`, `without`, `hold`, `skip`, `unless`, `only if`, `before`, `after`: an exclusion or a condition cannot be enforced, so the quote is not read (OQ-38-5).

### 22.3 Binding (S38a)

A pull request merges under a slice quote only if **all** of these hold, derived at merge time like everything else in §3.2:

- **It carries at least one slice.** The slices it carries are the stems of the per-slice tracker files it adds or changes (`missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`, spec 135 §14.10), and their spec is that directory's.
- **Every slice it carries is in the quote's frozen list, of the quote's SPEC.** A tracker file of another spec, or of a slice not in the list, refuses it.
- **Every `Implements-Spec:` trailer in its commits names SPEC's file**, and there is at least one. Unlike `forge preflight`'s `spec-links` check (`record::spec_links`), the pull request's body is not read: the body can be edited after the commits, the commits cannot.
- **No slice it carries has merged under this quote before** (§22.5).
- **SPEC is approved on `main`** (`record::spec_approval` on the base, §3.2, §20.5).
- Everything §3.2 already requires: queued, not a draft, mergeable, the linked spec's blob, and green checks as §18 judges them.

### 22.4 Refusals under a slice quote (S38a)

Each refusal names its reason and tells the agent what to ask the operator for: **words naming the pull request number** (an ordinary `chat-quote`, §3.2), or **the operator at a terminal**.

1. **A gate-changing path** (`merge-gates.toml`, read from the base, §3.4, §20.4). Unchanged: terminal only; a number quote does not help either.
2. **Any file under `specs/`** (and so its `compiled/specs/` views). An amendment cannot ride in on a slice approval: a slice pull request that also edited its spec could add a slice, widen one, or strike a slice's red-team requirement, and the change would govern every later merge under the same quote. Ask for the number.
3. **A slice that requires a red-team read, without its marker.** A slice requires one when its row in SPEC's slice tables, on `main` or in the frozen copy (either is enough), has a cell containing `red-team read` (138b's "Blocked by" column is the model). The marker is a pull request comment whose first line is

   `delphi-red-team-read: spec=<SPEC> slices=<ids> read_at=<sha> verdict=<pass|pass-with-changes|do-not-merge> seat=<family/model> record=<path or URL>`

   posted by the red-team step (`delphi forge review`, spec 135, or the agent that ran the read, through a new `delphi merge mark-read`), with the read also recorded in the slice's tracker file in the diff (as 138b's H1 file records "Red-team read of #1022"). It is accepted when it names every such slice the pull request carries, its verdict is not `do-not-merge`, and `read_at` is an ancestor of the head (fixes after the read are allowed; the digest shows the diff size since `read_at`). **Its weakness, stated plainly:** it is written with the same `gh` credential as everything else, so it is self-attested exactly like the quote (§5), and an agent can post it without a read having happened. It turns a skipped read into a visible false statement in two places, the comment and the tracker file, rather than a silent omission, and the digest (§22.6) puts it in front of the operator; it does not prove the read. A stronger marker is OQ-38-3.
4. **CI not green** on the head, as §18 judges it (pending, red, or no checks yet, §16). The agent waits and tries again; this one needs no new words.
5. **A second merge while one is running.** A slice-quote merge holds `$DELPHI_HOME/merge/slice.lock` (an exclusive file lock) from derivation to cleanup; a second invocation while it is held is refused at once, never queued behind it.
6. **An expired or capped quote, or a slice already merged under it** (§22.5): refused; ask the operator again.

### 22.5 Bounds: the slice-quote ledger (S38b)

`$DELPHI_HOME/merge/slice-quotes.jsonl`, created `0600`, append-only, one line per event, read as one entry per quote. An entry's id is the blake3 of SPEC and the quote's exact text after `quote_ok`'s trim.

- **First use** writes `{id, quote, spec, spec_blob, main_sha, slices, first_used, expires, cap}`: the quote verbatim, the spec's blob and the `origin/main` commit it was read at, and the frozen slice list.
- **Each merge** appends `{id, pr, head_sha, slices, time, ledger_line}`, pointing at the merge's line in `ledger.jsonl` (§3.2). A refusal is logged in `errors.jsonl` (§3.6), not here.
- **Defaults** (`[merge] slice_quote_hours = 24`, `slice_quote_max_prs = 6`): the quote expires 24 h after first use, and at most 6 pull requests merge under it (138b's H2 to H5 are four; a 5-slice bundle is one). Both are frozen into the entry at first use; a later configuration change never reaches it.
- **Each slice merges at most once under a quote.** A pull request carrying a slice the entry already shows merged is refused, even if its other slices are new.
- **On expiry or at the cap** the quote is refused with the entry's id and what merged under it, and the agent asks the operator again. The same words said again hash to the same entry and stay refused: the operator's new words must differ (a date is enough), or the operator runs `delphi merge` at a terminal. Nothing renews an entry.
- **Fail closed.** A ledger that does not parse, or whose mode is wider than `0600`, refuses every slice quote and names the file; number quotes and the terminal are unaffected.

### 22.6 Record and visibility (S38b)

- **A new attestation kind, `chat-quote-slice`** (`Attestation::ChatQuoteSlice { quote, quote_id }`), recorded in `ledger.jsonl` and in the pull request comment with the pull request number, the quote verbatim, the quote id, the slices carried, "n of cap", and **self-attested by the caller**, as `chat-quote` is (§3.2).
- **The digest.** `delphi merge quotes [--open] [--json]` lists each slice quote: its words, spec, frozen slices, first use, expiry and state (`open`, `expired`, `capped`, or `done` when every slice has merged), and under it each pull request merged, with its slices, head, time and red-team marker (verdict, `read_at`, the diff size since it). `delphi merge status` gains one line per open quote. The operator sees every pull request number after the fact without asking.

### 22.7 Agent rules and docs (S38b; described here, not edited in this pull request)

- **`AGENTS.md`**, the merge bullet: an agent passes `--by-slice` only when the operator's own turn names a spec and its slices; it passes the words verbatim and never composes or extends a range itself; a refusal goes to the operator with what to say, and is never worked around (no splitting a pull request to dodge the `specs/` refusal, no marker for a read that did not happen).
- **`docs/guides/merging-core-changes.md`**: a section "Merging by slice" with the grammar's examples, each refusal and what to ask for, the bounds and `delphi merge quotes`; its list of attestation kinds gains `chat-quote-slice`.
- The `agentic-ci-cd-strategy` and `git-pr-packaging` skills: one tracker file per slice is now load-bearing for a slice-quote merge. `docs/reference/` is regenerated for `--by-slice`, `mark-read` and `quotes`.

### 22.8 Threats (for the red-team read)

- **Self-attested, as today.** The agent that runs the command reports the operator's words (§5). A slice quote changes nothing there; it is recorded as `chat-quote-slice` so it can be told apart and audited.
- **What a slice quote newly allows, compared with a number quote.** (a) Pull requests that did not exist when the operator spoke, so the operator saw neither their content nor their number before the merge; (b) the agent, not the operator, decides which pull request carries which slice, and that is self-declared by tracker files and trailers, so a pull request can claim slice H2 and hold anything; (c) up to 6 merges over 24 h on one sentence. What bounds it: one spec, the named slices only, each once; green CI on the head; no gate path; no spec edit; the red-team marker where the spec asks for a read; one merge at a time; the digest after. What it does **not** bound: the content of a slice pull request beyond those checks, as for a number quote whose diff the operator did not open. A size bound is OQ-38-4.
- **Why the `specs/` refusal matters.** The quote's meaning comes from the spec on `main`. Without the refusal, one merge could change that meaning for the next: insert a row inside a range, move a row, or strike `red-team read` from one. With it, the spec changes only through a pull request the operator names by number.
- **Why the range is frozen.** "H2 through P1" means what the table said at first use. A later amendment that inserts a row between H2 and P1, approved or not, cannot widen an old sentence. The red-team requirement is read from both copies, so neither a frozen omission nor a later deletion drops it.
- **Injection.** Text in a tool result, a pasted block, a subagent report or a notification is never the operator's instruction (§5, `AGENTS.md`); a slice quote found there is not a slice quote. Code cannot tell the difference, as today; the expiry, the cap and the slice list bound what one mistaken quote can do.
- **Replay.** Identical words cannot be reused after expiry (§22.5), and a slice cannot merge twice under one quote.
- **The build is gate-changing.** S38a and S38b change `crates/delphi/src/merge/**`, on the terminal-only list (§20.4). Their pull request needs the operator at a terminal, shown the whole diff, and cannot merge under any quote, a slice quote included.

### 22.9 Slices (one same-spec bundle of two; gate-changing, merged by the operator at a terminal)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S38a | §22.2 to §22.4: `Target::Slices` and `--by-slice`; the grammar and its refusals; slice order from the spec's tables on `main`; the binding from tracker files and commit trailers; the refusals (gates, `specs/`, the red-team marker and `mark-read`, CI, the lock); tests; the tracker file | 9-11 |
| S38b | §22.5 to §22.7: the ledger, freezing, expiry, cap and once per slice; `chat-quote-slice`; `delphi merge quotes` and the `status` line; `AGENTS.md`, the merge guide, the skills, `docs/reference/` regenerated; tests; the tracker file | 6-8 |

About 15 to 19 hours. Each slice its own commit with its own `Implements-Spec` trailer and tracker file, passing the three gates on its own; S38a first.

### 22.10 Acceptance criteria (each mapped to its test when built, spec 133)

- **AC-38a (grammar).** Against a fixture slice table, "merge 138b H2 through P1 when ready" resolves to H2, H3, P1; "H2, H3", "H2 and H3", "H2 & H3", "H2 to H3", "H2 - H3" and "H2 .. H3" resolve to H2, H3; "A1-S2" is one id. Each of §22.2's six refusals has a quote that triggers it (no spec, two specs, `H22`, `H2-P1`, a duplicated id, a reversed range, "merge 138b H2 but not H3"), and `merge 1022` with `--by-slice` is refused as naming no spec.
- **AC-38b (binding).** A fixture pull request carrying H2 (tracker file and trailer) merges under "merge 138b H2, H3"; one carrying P1 is refused; one with no tracker file is refused; one with a tracker file or trailer of another spec is refused; one whose trailer is only in the body is refused; one whose spec is not approved on the base is refused.
- **AC-38c (refusals).** A pull request touching a gate path, one touching `specs/`, one with red, pending or no checks, and one carrying a `red-team read` slice with no marker, a `do-not-merge` marker, or a marker whose `read_at` is not an ancestor of the head, are each refused with a message that asks for the number or the terminal; with a marker in order it merges. A second invocation while the lock is held is refused at once.
- **AC-38d (ledger).** First use writes the frozen list; a slice added to the fixture spec afterwards stays outside the range; the file is `0600`; a seventh pull request, a second merge of one slice and any use 24 h after first use (a fake clock) are refused; the same words after expiry are refused; a ledger with mode `0644` or a broken line refuses every slice quote and no number quote.
- **AC-38e (record).** The merge record and the pull request comment carry `chat-quote-slice`, the quote verbatim, the quote id and `self_attested: true`; `delphi merge quotes --json` lists the quote with its pull requests, slices and markers.
- **AC-38f (docs).** `delphi lint --repo .` and `cargo test -p delphi --test docs` pass with `AGENTS.md`, the guide, the skills and `docs/reference/` updated.

### 22.11 Build order

Approved 2026-12-06. The build is queued after 138b H2 and H3 have merged: one pull request with two commits, gate-changing, merged by the operator at a terminal, with a cross-family red-team read on it (OQ-38-6). As the operator said, it does not help tonight. For planning: 138b's P and C slices touch `crates/delphi/tests/app_grants.toml`, a terminal-only path (§20.4), so in 138b a slice quote would cover only the slices without a gate file (H4, K1, K2, and H5 unless it touches `.github/`).

### 22.12 Decisions

**Decided** by the operator on 2026-12-06 ("merge 1024, approve 1025 and merge when ready"): approved without separate answers.

- **OQ-38-1 to OQ-38-5: resolved as recommended at approval (2026-12-06).** 24 h and 6 pull requests per quote; the explicit `--by-slice` flag; the marker comment plus the tracker record now, a seat receipt later; the bundle rule's size bound (so OQ-38-4's refusal is part of S38a); exclusions refused.
- **OQ-38-6: approved without it; a cross-family red-team read runs on the S38a/S38b build PRs instead.**

The questions as they were put:

- **OQ-38-1. Defaults.** Recommend 24 h and 6 pull requests per quote. Shorter (an evening, 8 h) is tighter; much longer defeats asking again.
- **OQ-38-2. An explicit flag.** Recommend `--by-slice`: the agent says it is using a slice quote, and a bad quote gets an exact error. The alternative, trying slices when no number binds, is shorter to type and blurs the two kinds.
- **OQ-38-3. The red-team marker.** Recommend the comment plus the tracker record now (§22.4 item 3), and later a spec 091 seat receipt bound to the diff hash, which would make the read checkable rather than self-attested.
- **OQ-38-4. A size bound.** Recommend refusing a slice-quote merge above the bundle rule's bounds (5 slices, about 1,200 hand-written changed lines, generated files and tracker entries excluded), so one self-declared slice cannot carry an unbounded change. Alternative: no bound, as for a number quote.
- **OQ-38-5. Exclusions.** Recommend refusing any quote with "not", "except" and the like (§22.2 item 6). Parsing "H2 through P1 except H3" is possible, but it is where a misreading would merge the wrong thing.
- **OQ-38-6. Review before approval.** Recommend one red-team read of this section by another model family before the operator approves it, since it widens what a chat quote may merge.
