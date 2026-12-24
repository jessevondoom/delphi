---
id: rewrite-tests-and-ci
title: "Tests and CI"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, building-delphi]
---

# Tests and CI

CI is the set of GitHub Actions jobs that build and test Delphi's own repository. It runs on every pull request and on every push to `main`. Builders and the operator read its result before a merge. This chapter says what runs and when, how one job judges the rest, what happens when a test or a runner fails, how to write a test that does not fail by chance, and how to ask why a run is red.

The parts fit together like this:

- `.github/workflows/ci.yml` holds the jobs. Its last job, `ci-gate`, judges all the others and is the one check GitHub requires.
- A first small job, `changes`, decides whether a pull request may take the **fast path**: a short run for documentation and specs only.
- An ordinary pull request runs on Linux. macOS runs on `main` and on rollups.
- A failing test is run once more. A pass on that second try is recorded, not hidden.
- Two helper workflows act outside a run: one labels conflicting pull requests, the other reruns macOS jobs that never got a machine.
- `delphi ci why` explains a red or missing run.

Terms used below:

| Term | Meaning |
| :-- | :-- |
| rollup | a pull request that batches others; its branch starts with `delphi-rollup/` (see "Merging to main") |
| slice commit | a commit that carries an `Implements-Spec:` trailer |
| bundle | a pull request with several slices of one spec as separate commits |
| flaky | a test that failed, then passed on its one retry |
| load-sensitive | a test whose result changes with what else the machine, or another test in the same binary, is doing `[125/2#2]` |
| turn | a lock a test holds while it uses a resource that all tests of a binary, or all processes of a user, share `[125/2#3]` |
| soak | the same test run many times in a row while busy loops hold every core `[125/2#4]` |
| review-date test | the test that fails when an exception in `deny.toml` is past its review date |

When a merge may go ahead, and who may merge a change under `.github/`, is in "Merging to main". The checks a builder runs before a pull request are in "Claims, preflight, finish and the tracker".

## What runs when

The kind of event decides which jobs run.

| Event | What must pass | What may be skipped |
| :-- | :-- | :-- |
| Ordinary pull request | every Linux job | macOS |
| Pull request on the fast path | `changes`, `lint`, `deny`, `commits`, `app` (it passes with its steps skipped), and the spec checks in `test-linux-integration` | macOS, `test-linux-lib`, `ui`, `linux-sandbox` |
| Ready rollup, off the fast path | every job, macOS included | nothing |
| Push to `main` | every job except `commits` | `commits` |

**CI-1. macOS runs on `main` and on rollups.** `build-macos`, `clippy-macos` and the two `test-macos` halves run on every push to `main`. On a pull request they run only when its branch starts with `delphi-rollup/`, it is not a draft, and it is not on the fast path. An ordinary pull request runs Linux only. The author chooses the branch name, so the name can only add macOS runs to a pull request; it can never remove a rollup's. `[094/20.3#2]`

**CI-2. Why macOS is not on every pull request.** The macOS jobs were the whole critical path of CI and take scarce slots: the account may run five at once. The operator adopted optimistic merging instead: Linux-only CI on pull requests, macOS after the merge and on rollups, and a revert when `main` turns red. `[094/14.1#2, 094/20.3#15]`

**CI-3. How the Linux tests are split.** `test-linux-lib` runs the library unit tests. `test-linux-integration` runs the binaries' tests and the integration tests. Doc tests run with `cargo test --doc`. The macOS jobs run all three kinds. `[125/10.5#2]`

**CI-4. The review-date test.** Pull request CI can skip this test through a nextest filter. The Linux integration job and each macOS half check that the filter's name matches exactly one test; each half checks this over the whole archive. When the skip applies belongs to the dependency policy, not to this chapter. `[125/10.5#2, 125/11.2#4]`

**CI-78. What each job runs.** This list follows `.github/workflows/ci.yml`. `[review:g5-f40, review:g5-f34]`

| Job | What it runs |
| :-- | :-- |
| `changes` | the self-tests of `docs_only.sh` and `ci_gate.sh`, then the fast-path decision |
| `test-linux-lib` | the library unit tests |
| `test-linux-integration` | the static spec checks (`spec_refs`, `compiled_specs`), then the binaries' tests and the integration tests, then the doc tests |
| `build-macos`, `clippy-macos`, `test-macos` | see "The macOS jobs" |
| `lint` | Clippy, the repository lint, and four data or script checks: `delphi train validate`, `delphi bundle validate dev/bundles/acme-platform --claude`, the self-test of `dev/bench/bench.py` and the self-test of `dev/train/avail.py` |
| `deny` | `cargo deny`, the dependency policy |
| `ui` | the terminal console: its dependency gate, type check and tests, then tests against the real daemon, from source and with the compiled executable |
| `app` | the desktop app: the window's dependency gate, type check, tests and build, then the tests and Clippy of its native part (`app/src-tauri`) |
| `linux-sandbox` | the sandbox tests with bubblewrap installed, which must run and not skip |
| `commits` | see CI-21 |
| `ci-gate` | the judgement of all the others (CI-5) |

**CI-79. The pack size check.** The tests hold each role's instructions to a size limit. On a pull request, CI reads the pull request's own budget file, so that a raised limit and the text that needs it pass together (decided, not built: the limits are still constants in the test file). A budget file that is missing or cannot be read fails the job. The limits are in "Role packs, worker files and session hooks" (PACK-89). `[review:g3-d14]`

## The one required check: `ci-gate`

**CI-5. `ci-gate` judges every other job.** It is the final job of `ci.yml`. It `needs:` every other job, runs `if: always()`, reads `toJSON(needs)`, and fails unless every needed job succeeded or was skipped in a case that CI-6 allows. A cancelled or failed job fails it. It runs on pushes to `main` too, so that `main`'s own runs carry it. `if: always()` matters because GitHub counts a skipped required check as passing, so the gate must run and judge skips itself. `[094/12.2#2, 094/12.3#4, 094/20.3#4]`

**CI-6. The skips it accepts.** These cases are exact; any other skip fails the gate. `[094/20.3#4, 094/20.3#5, 094/20.3#6, 094/20.3#7, 094/20.3#8, 094/20.3#9, 125/12.4#2]`

| Job | A skip is accepted on | A skip is not accepted on |
| :-- | :-- | :-- |
| `build-macos`, `clippy-macos`, `test-macos` | a pull request that is a draft, is not a rollup, or is on the fast path | a ready rollup off the fast path; a push to `main` |
| `test-linux-lib`, `ui`, `linux-sandbox` | a pull request on the fast path | every other pull request; a push to `main` |
| `commits` | a push to `main` | a pull request |
| `changes`, `test-linux-integration`, `lint`, `deny`, `app` | never. On the fast path `app` skips its steps and succeeds, so the gate needs no skip rule for it `[review:g5-f34]` | always required |

A draft may skip macOS because GitHub cannot merge a draft, and marking it ready reruns the whole workflow. `[094/12.2#2]`

**CI-7. `changes` must succeed.** When `changes` fails, every job runs (each condition starts with `!cancelled()`) and the gate still fails, even if all of them pass. The run is rerun, never judged on a guess. `[094/20.3#10, 094/14.2#16]`

**CI-8. The judgement is a tested script.** It lives in `.github/scripts/ci_gate.sh` so that it can be tested. `changes` runs the self-tests of both scripts, this one and `docs_only.sh`, before it answers, so a script that answers wrong fails the run. The self-test of `ci_gate.sh` includes the `app` job among its sample results (decided, not built). `[094/20.3#4, 094/20.3#10, review:g5-f34]`

**CI-9. `ci-gate` holds no extra power.** It checks out only the `.github/scripts` folder, for its script. It uses no token beyond the default `contents: read` and no third-party action `[review:g5-f37]`. GitHub Actions alone satisfies it, so Delphi stays optional for merging. It is GitHub's own status check: it restricts merges, and gives no identity, no review requirement and no signed ledger. `[094/12.2#2, 094/12.2#8, 094/12.4#2]`

**CI-10. Only `ci-gate` is required, by name.** The ruleset on `main` ("main branch protection", id `25768711`) names `ci-gate` alone, with `integration_id` `15368`. That is the GitHub Actions app, so only a check from Actions satisfies the name. Jobs are not required one by one, because a renamed job would block every merge and an added job would silently not be required. A job that is added or renamed is covered as soon as it is in `ci-gate`'s `needs`, and the required name never changes. `[094/12.2#3, 094/12.2#4, 094/12.2#5, 094/12.3#3, 094/12.3#4]`

**CI-11. What the requirement does.** A pull request with no checks, such as one that conflicts with `main`, cannot merge. The rule also applies to a direct push to `main`; none is expected, because every change arrives by pull request and a release tags `main` without pushing to it. The setting that would make every pull request catch up with `main` first ("strict") is off, because under it every merge puts every other pull request behind. `[094/12.2#5, 094/20.3#13, 094/20.3#15]`

**CI-12. Only the operator changes the ruleset.** An agent never does. The change is one call. A ruleset update replaces the whole rule list, so the call must restate the two other rules, `deletion` and `non_fast_forward`. It must also keep the strict setting `false`, because `true` would make every pull request catch up with `main` again (CI-11). To switch the requirement off, make the same call without the `required_status_checks` rule. `[094/12.2#3, 094/12.2#4, 094/12.2#5, 094/12.4#2, review:g5-f33]`

```sh
gh api -X PUT repos/jessevondoom/delphi/rulesets/25768711 --input - <<'EOF'
{"rules":[{"type":"deletion"},{"type":"non_fast_forward"},
 {"type":"required_status_checks","parameters":{
   "strict_required_status_checks_policy":false,
   "do_not_enforce_on_create":false,
   "required_status_checks":[{"context":"ci-gate","integration_id":15368}]}}]}
EOF
```

**CI-13. No GitHub Merge Queue.** It is offered for repositories owned by an organization, and the operator decided not to move this one. `[094/12.3#5, 094/20.3#14]`

## The fast path

The fast path lets a pull request that changes only documentation or specs merge in minutes. It fails closed: any doubt means the full run.

**CI-14. `changes` decides.** This small Linux job runs first. It checks out the test merge commit with its first parent and runs `.github/scripts/docs_only.sh`, which reads `git diff --name-status` between the base and the merge commit. It uses plain git, because a third-party "changed files" action would do the same with more code and a new supplier with access to the run. It writes one output, `fast`, and prints the answer and its reason in the job's log. `[094/14.2#2, 094/14.2#7, 094/14.3#4, 094/20.3#3]`

**CI-15. When `fast` is true.** It is true only when all of these hold. Anything else, an error of any kind included, is `false`. `[094/14.2#2, 094/14.2#3, 094/14.2#4, 094/14.2#5, 094/14.2#6, 094/14.2#7, 094/20.3#3]`

1. The event is a pull request. A push to `main` always takes the full run.
2. The list of changed files could be read and is not empty.
3. Every entry is an added or modified file. A rename, a copy, a deletion or a change of type is `false`.
4. Every path is on the allow list (CI-16). A path that git has to quote never matches it.

**CI-16. The allow list.** `[094/14.2#8, 094/14.2#9, 094/14.2#10, 094/14.2#11, 094/14.2#12, 094/14.2#13, 094/20.3#3]`

| Path | Why it is on the list |
| :-- | :-- |
| `README.md`, `CHANGELOG.md` (the root files only) | no build script or `include_str!` embeds them; the spec reference check reads the changelog as text, on Linux |
| `changelog.d/*.md` | release-note fragments, read at release time, not by the program |
| `docs/**/*.md` except `docs/reference/` | guides; the few that a test reads are compared as text, the same on every system. `docs/reference/` is embedded by `crates/delphi/build.rs` and generated from the program's own output |
| `missions/**/*.md` | notes, plans, trackers and Council records; the tests that read some of them compare text, and `delphi lint`, which reads the Council records, runs on Linux |
| `specs/**/*.md` | so that a spec pull request merges in minutes; CI-18 says what this gives up |
| `compiled/**` | the compiled spec views, judged by the compile drift check |

**CI-17. What is left off on purpose.** `skills/`, `agents/`, `themes/` and `schemas/` are read by the program, its lint and its tests. `GOVERNANCE.md`, `SPEC.md` and `REVIEW.md` are embedded in the binary. `AGENTS.md` and `CONTRIBUTING.md` are read by tests. Also off the list: every file that is not Markdown (`llms.txt` included), except under `compiled/`, and everything under `crates/`, `ui/`, `app/`, `dev/` and `.github/`. For the same reason the list is not "every `*.md` outside `crates/`". Widening the list is a change to this spec. `[094/14.2#14, 094/14.3#5, 094/20.3#3]`

**CI-18. What the fast path skips, keeps and gives up.** `[094/20.3#3]`

- Skipped: `test-linux-lib`, `ui`, `linux-sandbox`, macOS, and Clippy inside the `lint` job.
- Passed without running its steps: `app`. `[review:g5-f34]`
- Shortened: `test-linux-integration` runs only its first step, the static spec checks `spec_refs` and `compiled_specs`.
- Kept: the repository lint, `deny` and `commits`.
- Given up: any other test that reads a spec's text runs on `main` after the merge, not on the pull request. Examples are `train_options`, and the `about/` seed that `crates/delphi/build.rs` embeds.

**CI-19. No path filter on the workflow.** The skip is a condition on each job. A workflow skipped by `paths-ignore` never reports, so the required `ci-gate` would stay "Pending" and the pull request could not merge. `[094/14.3#3, 094/20.3#16]`

**CI-20. The script can be changed only through a gated path.** It runs from the pull request's own checkout, so a pull request could change it to answer `true`. It could as well delete jobs from `ci.yml`. Both are changes under `.github/`, which only the operator merges. A pull request that changes only files on the list cannot change the script. `[094/14.4#2]`

## Each slice of a bundle builds

**CI-21. The `commits` job.** It runs on pull requests only. It lists the pull request's slice commits (`base..head`, merge commits left out). `[094/12.2#9]`

- With fewer than two, it says so and succeeds at once.
- Otherwise it checks out each one except the head, and runs `cargo check --workspace --all-targets --locked` and `delphi lint --repo .` on it. The full suite already tests the head.
- It fails naming the first commit that does not pass.
- It restores the Linux lint job's build directory, saves none, and has a time limit.

**CI-22. Why it exists.** A bundle keeps its slices as separate commits so that one can be reverted alone. The other jobs build only the head, so a slice that does not build on its own would go unseen until somebody reverted a later one. Squashing a bundle into one commit would lose that per-slice revert. `[094/12.1#4, 094/12.3#8]`

**CI-23. What it does not catch.** It does not run the tests at each commit, because that would multiply the slowest jobs by the number of slices. A slice whose tests fail only without the later slices is still unseen. `[094/12.2#9, 094/12.3#7]`

## The macOS jobs

The macOS tests are built once and run in two halves on two runners, with Clippy beside the build. This keeps the critical path short.

| Job id | Name shown | What it does |
| :-- | :-- | :-- |
| `build-macos` | `macos build` | builds and packs the tests, then runs the doc tests |
| `clippy-macos` | `macos clippy` | runs Clippy and the two Python self-tests |
| `test-macos` | `macos tests (1)`, `macos tests (2)` | each runs half of the tests |

**CI-24. One build.** `build-macos` compiles every test binary of the workspace once and packs them with `cargo nextest archive`. It hands the archive to the test jobs as a workflow artifact kept one day. The doc tests stay in this job because they need its build directory. It saves the build directory on a push to `main`. Each half does not build for itself, because that would pay for the build twice for the same gain and double the cache traffic. `[125/11.2#2, 125/11.4#3, 125/11.4#5, 125/12.3#8]`

**CI-25. Two halves.** `test-macos` is a matrix of two. Each downloads the archive into a fresh checkout and runs `cargo nextest run --archive-file … --partition slice:N/2` under the `ci` profile. Each writes its own JUnit report (`junit-macos-1`, `junit-macos-2`) and its own summary of flaky tests. A failure in one half does not cancel the other (`fail-fast: false`). `[125/11.2#3]`

**CI-26. Every test is in exactly one half.** `slice` takes every Nth test of the one sorted list the filter selects. It gives halves of equal size and spreads the long test families across both. `hash` can leave the halves uneven, and `count` balances each binary but not the whole run. `[125/11.2#4, 125/11.4#6]`

**CI-27. The archive is unpacked into the checkout.** The options are `--extract-to .` and `--workspace-remap .`. The build directory then sits at `target/` under the same absolute path it had when it was compiled. Tests rely on compiled-in paths (`CARGO_MANIFEST_DIR`, `env!("CARGO_BIN_EXE_delphi")`), and nextest reads `.config/nextest.toml` from the checkout. `[125/11.2#5]`

**CI-28. When the halves run.** `test-macos` runs when `!cancelled() && needs.build-macos.result == 'success'`. This is written out because a job's default condition also looks at the jobs before the one it needs, so a failed `changes` would otherwise skip the halves. `[094/14.2#15]`

**CI-29. Clippy beside the build.** `clippy-macos` has the same condition as `build-macos` and runs at the same time. A job that needs another waits for all of it, so Clippy inside the build job would delay both halves. It has its own build directory key (`cargo-target-macOS-clippy-…`, saved on a push to `main` when new) and falls back to the test build's directory. Clippy is not placed in a half, because the restore and Clippy lengthen that half more than they shorten the build. `[125/12.3#2, 125/12.3#8]`

**CI-30. macOS slots.** A run makes four macOS requests and holds at most two slots at once: build and Clippy, then the two halves. The account may run five at once. There are two halves and not more, because each extra half costs a slot and about a minute of setup for a shrinking gain. Three is a one-line change, to try if the macOS path stays more than a few minutes longer than every Linux job. `[125/12.3#8, 125/11.3#2, 125/11.4#4, 125/11.6#5]`

**CI-31. Names that read well when skipped.** `test-macos` is named `macos tests`, with no matrix value in the name. GitHub adds the value itself when the job runs. A skipped matrix job is never expanded, so a name with the matrix in it would show raw template text. `ci-gate` reads job ids, not names, so a name can change without touching the required check. `[125/12.2#2]`

## When GitHub gives a macOS job no runner

GitHub's pool of hosted macOS machines is sometimes short. A job that gets no machine ends `cancelled` after about 15 minutes, with no steps and no runner. The cause is outside the workflow, which cannot add machines. It can only recover. `[125/12.1#4, 125/12.1#6, 125/12.1#8]`

**CI-32. One rerun by itself.** The workflow `macos-rerun.yml` runs when a `ci` run completes with the conclusion `failure` on its first attempt. Its script, `.github/scripts/macos_rerun.sh`, reruns that run's failed jobs (`POST …/runs/<id>/rerun-failed-jobs`) only when all of these hold. Otherwise it says why not in its log and does nothing. `[125/12.1#9, 125/12.1#10, 125/12.1#11, 125/12.1#12, 125/12.1#13]`

1. It is the run's first attempt, so this workflow reruns a run at most once.
2. At least one job whose name starts with `macos` ended `cancelled` with no steps and no runner, and each such job carries GitHub's "not acquired" annotation. A job cancelled by a person does not carry it.
3. Every other job succeeded or was skipped, apart from `ci-gate`, which failed because of point 2. A real failure is left for a person.
4. The run is still the newest `ci` run of its branch and event. Rerunning an older pull request run would cancel the newer one, because both share a concurrency group.

**CI-33. Its limits.** It runs as the default branch has it (`workflow_run`), never a pull request's copy. It checks out only the default branch's `.github/scripts` and runs no code of the run it judges. Its permissions are `actions: write`, `checks: read` and `contents: read`, and nothing else. It is a separate workflow because a run cannot rerun its own jobs while it is in progress. `[125/12.1#14, 125/12.5#6]`

**CI-34. The fallback.** When the automatic rerun does not apply, a person runs `gh run rerun --failed`. `[125/12.5#3]`

**CI-35. Fixes that do not help.** Do not serialise macOS work with a concurrency group: the account had free slots when this happened, so it would only add waiting. Do not move to an Intel pool: it changes the architecture tested. Do not go back to one macOS job: it gives up the faster split to save a few requests. `[125/12.1#5, 125/12.5#4, 125/12.5#5]`

## A failing test is retried once

One retry keeps a chance failure from turning the run red. The record of that retry keeps the failure from being forgotten.

**CI-36. One retry, never two.** Every failing test is run once more, alone, in a fresh process. If it passes, it counts as passed, the run goes on, and the test is recorded as flaky. If it fails again, the run fails. CI makes this one retry by itself. Rerunning the whole job after that is a person's choice, made after reading the failure. `[125/10.2#2, review:g5-f35]`

**CI-37. A flaky pass is visible.** The job's summary page lists every flaky test by name. The JUnit report, kept as an artifact of the run, records the first failure with its output (`<flakyFailure>`). The test log marks it `FLAKY`. `[125/10.2#3]`

**CI-38. A test flaky twice gets an owner.** A test recorded flaky in two runs, on `main` or on any pull request, gets an issue that names the runs, and a person who owns it. The owner delivers a fix (CI-46) or a written finding why no fix is possible. The retry never closes such an issue. The check for such tests is made before each release (CI-39). `[125/10.2#4, review:g5-d21]`

**CI-39. The flaky record across runs.** `dev/flaky_record.py` downloads the `junit-*` artifacts of the last N `ci` runs, read-only. For each test that was flaky or failed in any of them it prints the flaky count, the failed-twice count, the runs it ran in, and the first and last run. It then lists the tests flaky in two or more runs under "needs an owner". It files no issue, so it needs no new token permission: the operator or a builder files it, naming the runs it prints. `self-test` checks it on built-in samples. `[125/10.8#5]`

The script covers all recent `ci` runs, of any branch. `delphi ci why` counts fewer (CI-68). `[review:g5-f36]`

The release steps hold one line for it (decided, not built): run the script, and give each test that failed at random in two or more runs an owner. The agent preparing the release does this, not the operator. It is a release step and not an unattended job, so nothing gets new rights. What is given up: a flaky test may wait until the next release to be noticed. `[review:g5-d21]`

**CI-40. Doc tests are not retried.** nextest does not run them. They stay on `cargo test --doc`, and none has been seen to fail by load. `[125/10.2#5]`

**CI-41. The same rule locally.** Where nextest is installed, `delphi forge finish --gates` uses it with the `ci` profile, and runs doc tests with `cargo test --doc`. Without it, the command reruns a failing test once by name and reports it flaky. `[125/10.2#6, 125/10.6#7]`

**CI-42. How the retry is built.** It is cargo-nextest's: `retries = 1` in a `ci` profile in `.config/nextest.toml`, with `fail-fast = false`, a `slow-timeout` and a JUnit file. nextest runs each test in its own process, which by itself ends failures caused by state that tests of one binary share. It is installed at a pinned version from its release archive and checked against a SHA-256 written in the workflow. `[125/10.5#2, 125/10.6#4]`

**CI-43. Test groups.** `[test-groups]` with `max-threads = 1` runs a few named families one at a time among themselves, where they share a scarce thing. Each group is justified in the file. A group never replaces the retry or a fix. `[125/10.5#2, 125/10.6#5]`

**CI-44. Why a retry does not hide a bug.** `[125/10.3#2, 125/10.3#3, 125/10.3#4]`

- A regression that fails every time fails twice, so the run still fails.
- A new race that fails some of the time can pass a run: one that fails a third of the time passes eight times in nine. Each of its failures is still recorded with its output, and its second record gives it an owner. When people reran jobs by hand, nothing was recorded.
- The guarded sandbox and seat tests assert what never happens. A forbidden effect fails on the retry too, unless it is itself a race, which is then recorded.

**CI-45. What was rejected.** Reporting a flaky pass as a failure keeps the run as red as before, so it saves nothing. Moving flaky tests to a job that may fail, or marking them ignored, means they protect nothing while they wait, and the list grows quietly. `[125/10.4#4, 125/10.4#5]`

## Writing a test that does not fail by chance

A test that fails on a pull request it has nothing to do with costs a job each time, and teaches people to rerun instead of read. `[125/1#2]`

**CI-46. Remove the dependence.** When a load-sensitive test's cause can be shown, fix the cause. The retry in CI is a separate measure and does not replace a fix. `[125/1#3, 125/1#4, 125/4#2, 125/10#3]`

- Never add a retry of the test or of the assertion in the test.
- Never use `#[ignore]`.
- Never widen a tolerance to hide a failure. A longer sleep keeps the dependence, and the next slower runner brings the failure back.
- Wait only for an event that must happen, with a generous bound that turns a hang into a failure. Never wait as a guess at how long something takes.

`[125/4#2, 125/7~Simpler-Alternative-Co#2]`

**CI-47. Keep what the test protects.** A fix loosens no assertion, and ignores or removes no test. If something must be given up, say so plainly. `[125/1#4, 125/8#3]`

**CI-48. Find the cause first.** Ask what would make the test fail for certain, and remove exactly that. Where the bad interleaving can be forced, force it, then show that the fixed test passes with the same forcing. When no cause is shown, first catch a failure with its output: a change made before that is a guess. `[125/7#5, 125/6#2, 125/6#3]`

**CI-49. Do not serialise or split binaries as a cure.** Running whole crates with `--test-threads=1` costs minutes and removes no cause. Moving tests into their own binaries does not help a race over time or over the user's process table, and adds link time to every job. `[125/7#3, 125/7#4]`

**CI-50. Say what cannot be made deterministic.** The authorized sandbox profile limits processes to the user's count at launch plus 128, and the kernel counts every process of the user. If other programs start more than that during one command, its `fork` fails. That is the product's documented behaviour (it fails closed), not a test fault, and it gets no retry in the test. When a sweep or a probe gives an unexpected verdict, the failure message carries the user's process count before and after the run and the end of the command's standard error, so the reader sees the cause and not a riddle. `[125/5#2, 125/3#4]`

**CI-51. Test fixes are software.** Each carries an `Implements-Spec:` trailer and a tracker update. The tracker says, for each test, what was reproduced, what was not, and what remains load-sensitive. `[125/8#5, 125/9#13]`

### Shared resources that take turns

**CI-52. The user's process table.** A test that floods, or that starts or ends hundreds of processes, takes the turn exclusively. Every other test in the sandbox crate that launches a command under the authorized profile's process limit takes it shared. The turn is also a file lock (`flock` on one file per user in the temporary directory), so that two copies of the test binary take turns too. The lock is advisory, its file is empty, and it is released when the test process ends. The profile, the headroom and the sweep do not change, so the real limit is still what is tested. `[125/4#4, 125/8#4]`

**CI-53. The engine's sweeps.** The two engine sweep tests take the same turn file alone, which ends their overlap with each other and with the sandbox crate. A failing sweep prints the user's process count at its turn and at its end. `authorization_use::tests::a_weakened_profile_fails_the_sweep_through_the_seat` is still not deterministic: a test cannot stop everything else on the machine from starting processes. `[125/10.11#4]`

**CI-54. Signal dispositions.** Every test thread of a process shares them. The tests that change them take one lock for their whole body. The product has one prompt at a time, so nothing in the product changes. `[125/4#6, 125/3#6]`

**CI-55. Temporary names never come from the clock.** Every temporary file or folder that would be named from the process id and the clock takes its name from `delphi_core::tempname` (`fresh_path`, `create_file`, `create_dir`): the process id and a process-wide counter, created exclusively. A folder is readable by its owner only (mode 0700). On macOS the clock moves in whole microseconds, so two callers in one process could share a name, and the first to end removed or overwrote the other's file. In the product, that could turn away one of two seats whose CLI versions were read at once. `[125/10.8#4, 125/10.9#4]`

**CI-56. No fixed names in the shared temporary directory.** A test writes into a temporary folder of its own. With a fixed name, two test runs at once write, remove and check the same file. The turn file of CI-52 is shared on purpose. `[125/10.10#5]`

### How particular tests are kept deterministic

**CI-57. The tests below keep these designs.**

| Test or family | Design | Why |
| :-- | :-- | :-- |
| A tool call that is not Delphi's own is stopped before it runs (`harness_run`) | The stand-in CLI writes its process id, prints the `tool_use` line, then waits for a gate file that the test creates only after `run_task` has returned. The test asserts in order: the span ended without `Done` and with `authorization.refused`; the CLI's process no longer exists; the marker does not exist. A 60-second bound turns a hang into a failure. `[125/4#3]` | It proves the order, not a speed. No number of milliseconds is promised, and none can be asserted without a clock. |
| The host probe's `Stale` case (`doctor`) | A socket file that was bound and closed without `listen`. `[125/4#5, 125/3#11]` | A `connect` to it is refused even if a copy of its descriptor is still open in a child process. |
| Mission tests that harvest an episode | The mission sits one level down in the test's own temporary folder. `harvest_settled` waits up to 60 seconds, then fails naming the harvests still running. `[125/10.10#4]` | A resolved episode scans every sibling of the mission folder. In the shared temporary directory that scan is slow and could mark another test's episode superseded. |
| Seat clock and stall tests | The stall is waited for on tokio's paused clock. It is paused only once the stand-in has written that it has gone quiet, and resumed as soon as that run's receipt is written. The clocks themselves are 60 seconds. `[125/10.11#4]` | With a short real clock, a slow start was taken for a stall. |
| Tests that wait for an approval card | `testkit::pending_card_where` waits up to `testkit::LIVENESS`, 120 seconds. `[125/10.11#4]` | A fixed 2 to 6 seconds of polling ran out under load. |
| The timed-out drawing that keeps its slot (`research_svg`) | The test waits for the slot with `Gate::wait_until_free`. The refusal of an overdue slot has its own test. `[125/10.11#4]` | `Gate::acquire` refuses at once a slot held by an overdue drawing. |
| An idle CLI is killed with everything it started (`harness`) | The stand-in prints one event once its background process has started and its pid is on disk. The test waits up to 120 seconds for it, and only then gives the idle clock its half second. `[125/10.12#4]` | The kill can no longer come before the pid is written. |
| The first turn waits for the account's connectors (`harness`) | `MCP_ANSWER_WAIT` is 3 seconds in the daemon and 30 seconds in the crate's own tests. The no-wait half checks which line the stand-in read first, and does not time it. `[125/10.12#4]` | Under load the stand-in answered later than 3 seconds. |

## Conflicts and missing checks

**CI-58. No checks means untested, not green.** A pull request that conflicts with `main` runs no workflow at all, because GitHub cannot build its merge commit. Its check list is empty, so a reader who looks only for red sees nothing red. `[094/12.1#2]`

**CI-59. The builder checks after a push.** The packaging skill (`git-pr-packaging`) has this step: confirm that checks exist on the new head and that `mergeStateStatus` is not `DIRTY`. `[094/12.2#7]`

**CI-60. The `conflict` label.** `.github/workflows/conflict-label.yml` runs on a push to `main`, every 30 minutes, and by hand (`workflow_dispatch`). It reads each open pull request's `mergeable` value, asking again up to five times, ten seconds apart, while GitHub says `UNKNOWN`. It adds the label `conflict` to each that is `CONFLICTING` and removes it from each that is `MERGEABLE`. One still `UNKNOWN` is left as it is. If the label does not exist, the job creates it. `[094/12.2#6]`

**CI-61. The label is a signal, never a gate.** Nothing reads it to allow or refuse a merge. `[094/12.2#6, 094/12.4#2]`

**CI-62. What the label workflow may do.** It checks out nothing, runs no code from any pull request, and does not use `pull_request_target`. It uses the `gh` command already on the runner with the workflow's own token. Its permissions are `pull-requests: write`, to label, and `issues: write`, which GitHub requires to create a label. `contents` is not granted at all. `[094/12.2#6, 094/12.4#2]`

## Asking why: `delphi ci why`

`delphi ci why <run | PR> [--json] [--runs <n>] [--offline] [--home <dir>]` says why a run is red or did not run. It names one class from a fixed set, with the evidence and one recommended action.

**CI-63. What it judges.** Given a pull request, it judges the newest run of each workflow on the head and reports the worst. It is read-only on GitHub and writes only its cache, under `<home>/ci/`. `[135/15.4#1, 135/15.4#2]`

**CI-64. The classes.** They are tried in this order, so that a cancelled job is never called a test failure, and an outage is checked before a failure is blamed on the code. A real failure decides the result even when another test in the run passed on its retry. A run whose only oddity is such a retry is green. `[review:g5-f39, 135/15.4#3, 135/15.4#4, 135/15.4#5, 135/15.4#6, 135/15.4#7, 135/15.4#8, 135/15.4#9, 135/15.4#10]`

| Class | Evidence | Recommended action (`next`) |
| :-- | :-- | :-- |
| `no-run` | no run on the head, and `mergeStateStatus` is `DIRTY` | `delphi forge sync <PR>` |
| `starvation` | a job ended `cancelled` with no steps and no runner name and carries GitHub's annotation "The job was not acquired by Runner of type hosted"; or a job is still `queued` after more than 15 minutes | on the first attempt, with `macos-rerun.yml` due to rerun it: wait (`who: wait`), "the rerun workflow reruns it once". Otherwise `gh run rerun <run> --failed` |
| `outage` | GitHub's status page reports Actions, API Requests, Git Operations, Pull Requests or Webhooks not `operational` now, or an incident naming one of them that overlaps the run's start and end | wait (`who: wait`): "GitHub reports <component>: <status> (<incident title>); do not push or rerun until it is resolved, then `delphi ci why <run>` again" |
| `flake` | the test that failed both tries here is recorded flaky in at least one of the last `--runs` (default 20) `ci` runs on `main` or this pull request | `gh run rerun <run> --failed`, once. Flaky in two or more runs: also "needs an owner (spec 125-A1 rule 3): open an issue naming runs <ids>" |
| `failure` | anything else that failed (CI-65) | see CI-65 |
| `green` | every job passed, also when a test passed only on its retry | `delphi forge preflight <PR>` |
| `pending` | some jobs still run | wait, `gh run watch <run>` |

**CI-65. What `failure` reports.** It gives the first failing test and its assertion: the JUnit report's `<failure>` message and the first `panicked at` or `assertion` line of its output. With no test, it gives the first failing step and its first `error` line from `gh run view <run> --log-failed`. It also says whether the test's file is in the pull request's diff, and whether the same test failed in the newest `ci` run on `main`. The action depends on that: `[135/15.4#8]`

- Related to the diff: `cargo test -p <crate> <test> -- --exact`, to reproduce it, then fix it.
- Already failing on `main`: "not this pull request's: report it", `who: operator`.
- Neither: the reproduce command, and "read it against the diff".
- GitHub's own artifact or cache service failed: `gh run rerun <run> --failed`, once. This is recognised from three known error texts, `/twirp/github.actions.`, `Failed to CreateArtifact` and `Failed to FinalizeArtifact`, even when the status page is green. The evidence says that the service failed and not the code. `[review:g5-f41]`

**CI-66. The one outside call.** Only the outage check leaves GitHub. It makes one HTTPS GET of `https://www.githubstatus.com/api/v2/summary.json`. For a run that ended more than 10 minutes ago it also makes one of `https://www.githubstatus.com/api/v2/incidents.json`. Each has a 10-second timeout and sends no credentials, no cookies, no body, a generic user agent, and nothing from the run or the repository. `--offline` skips it. If a fetch fails, the evidence says `outage: unknown` and classification goes on. `[135/15.4#11]`

**CI-67. Status-page text is data.** It is printed truncated and stripped of control characters. Only a component's status value decides anything. `[135/15.4#11]`

**CI-68. The flake record is computed on demand.** No record is committed. The command reads reports by the rules of CI-39, but counts random failures only in runs on `main` and on this pull request. The separate script of CI-39 covers all recent runs. The command downloads the runs' `junit-*` artifacts, read-only, caches each report under `<home>/ci/junit/<run>/<attempt>/`, and reads the `<flakyFailure>` and `<failure>` elements. A finished attempt's artifacts never change, so the cache stays valid. A run whose artifacts have expired counts as not seen. `[135/15.4#12, review:g5-f36, review:g5-f38]`

**CI-69. Output.** `--json` prints the object below. The shape of `next` is in "Claims, preflight, finish and the tracker". `[135/15.4#13]`

```
{"run", "workflow", "head", "attempt", "class", "evidence": [...],
 "first_failure": {"job", "step", "test", "assertion"} | null,
 "related_to_diff": bool | null, "next"}
```

**CI-70. Exit codes.** `[135/15.4#13]`

| Code | Meaning |
| :-- | :-- |
| 0 | a class was given; any class, `failure` included, because the command worked |
| 1 | no class fits; the evidence is printed and `next` is `who: operator` |
| 2 | wrong usage |
| 4 | `gh` is missing or failed |

**CI-71. Where it lives.** The code is `crates/delphi/src/ci_why.rs`, with a top-level `ci` command in `CMDS`. Its `gh` calls go through `finisher_gates::SystemRunner`. The status page is read with the crate's existing HTTP client, which starts no process. `[135/15.4#11, 135/15.4#13]`

## The CI strategy skill

**CI-72. One skill collects these rules.** The builder's skill `skills/agentic-ci-cd-strategy/` is Markdown only and has two parts. `[094/15.2#2, 094/15.2#3, 094/15.2#4]`

1. **Delphi's own repository.** Each rule in one or two lines, why it holds, and the section it comes from. It covers the one required check, draft first, the retry and its owner rule, outside events on a schedule, conflicts and generated files, merging, freshness, rollups and stacked pull requests, claims, the local gates and their limits, and same-spec bundling.
2. **A new project.** A portable checklist and short templates (`templates/new-project-ci.md`), written without Delphi's names. Each item is marked as a recommendation or as something Delphi measured, with the numbers.

It exists because the rules were spread over many specs, and none was written so that a new project could reuse it. `[094/15.1#2]`

**CI-73. It grants nothing.** Agents still never merge, and gate paths still need the operator. It is on the builder's `authorized_skills`. It links to `git-pr-packaging`, `git-merge-and-conflict-resolution` and `ci-triage` and does not repeat them. `[094/15.2#5]`

**CI-74. Why a skill of its own.** A section in `CONTRIBUTING.md` is not loaded by a role on a task and says nothing about new projects. Inside the conflict skill it would bury that skill's decision table. `[094/15.3#3, 094/15.3#4]`

## Changing the workflows

**CI-75. Check before the push.** A changed workflow passes `actionlint` and parses as YAML. Its shell scripts run under `/bin/bash` 3.2. `[094/12.6#6, 094/14.6#3, 125/10.7#4, 125/11.6#2, 125/12.7#2]`

**CI-76. A change to how tests run keeps the same tests.** Compare the lists before and after (`cargo test … -- --list`, `cargo nextest list`). The union must be the same. For partitions, the lists are disjoint and their union equals the whole. `[125/10.7#2, 125/11.6#3]`

**CI-77. Some workflows are proved only after the merge.** `conflict-label.yml` cannot run from a pull request, and `macos-rerun.yml` runs only from the default branch. `[094/12.6#3, 125/12.7#4]`

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| The `ci_gate.sh` self-test passes an ordinary pull request with macOS skipped, a draft, a fast-path pull request, a rollup with every job green, and a push with only `commits` skipped. It fails a ready rollup off the fast path with macOS skipped or failed, a push with macOS skipped, and a pull request with `commits` skipped. It also fails any run with `app` skipped (decided, not built). `[094/20.3#10, review:g5-f34]` | CI-1, CI-5, CI-6, CI-7, CI-8 |
| A failed or cancelled job fails `ci-gate`. `[094/12.6#2]` | CI-5 |
| `docs_only.sh`, on a scratch repository, answers `true` for a guide, the readme with the changelog and a mission note, a new fragment, a new nested guide, a spec, and compiled views. `[094/14.6#2, 094/20.3#3]` | CI-15, CI-16 |
| `docs_only.sh` answers `false` for `docs/reference/`, a guide with code, `AGENTS.md`, a deletion, a rename, a non-Markdown file under `docs/`, `*.md.sh`, a `README.md` under `crates/`, a quoted name, an empty diff, a push and an unreadable base. `[094/14.6#2]` | CI-15, CI-17 |
| A docs-only pull request shows `changes` true, the macOS jobs skipped and `ci-gate` green. `[094/14.6#3]` | CI-1, CI-6, CI-18 |
| On a pull request with four slice commits, `commits` checks the three earlier ones; with one slice commit it succeeds without building. `[094/12.6#5]` | CI-21 |
| Both macOS halves pass; the tests they run, plus those skipped and filtered out, add up to the whole list; the review-date check finds exactly one test; both JUnit artifacts and the flaky summary are there. `[125/11.6#4]` | CI-4, CI-25, CI-26 |
| When macOS runs, the checks read `macos build`, `macos clippy`, `macos tests (1)` and `macos tests (2)`; skipped halves read `macos tests`. `[125/12.7#3]` | CI-29, CI-31 |
| `macos_rerun.sh` with `DRY_RUN=1` on real runs reruns a starved newest run. It refuses a run with a newer one on its branch, a second attempt, and a run with nothing starved. `[125/12.7#2]` | CI-32 |
| A CI run shows the summary page (a list, or "no flaky tests"), the JUnit artifact, and in the integration job's log the review-date test filtered out with the once-only check passing. `[125/10.7#3]` | CI-4, CI-37, CI-42 |
| `dev/flaky_record.py self-test` passes. `[125/10.8#5]` | CI-39 |
| `delphi ci why`, on sample runs: a run with one failed test and one test that passed on its retry reports the failed test; a run with only the retry is `green`; each of the three service error texts gives the rerun; a flaky run on another branch is not counted; the cache path holds the attempt number. `[review:g5-f36, review:g5-f38, review:g5-f39, review:g5-f41]` | CI-64, CI-65, CI-68 |
| Each fixed test passes 50 runs in a row while busy loops hold every core, and the pull request reports the counts before and after. Where the old failure could be forced, the same forcing no longer fails. `[125/9#9]` | CI-46, CI-48 |
| With the stop at the call switched off in the engine, the stopped-tool test fails (checked by hand once). `[125/9#10]` | CI-57 |
| No test is ignored, removed or retried by a fix, and the count of tests does not fall. `[125/9#11]` | CI-46, CI-47 |
| All gates pass for every slice: `cargo test --workspace --locked`, Clippy with `-D warnings`, and `delphi lint --repo .`. `[125/9#12]` | CI-51 |
| Names made back to back, and files and folders made from 16 threads at once, are distinct and keep their own content; a leftover is passed over; a folder is private. `[125/10.9#4]` | CI-55 |
| 16 CLI version reads started at once each get their own CLI's answer. `[125/10.8#4]` | CI-55 |
| A harvest held at its gate makes the wait fail with a message that names it, and finishes once the gate opens. `[125/10.10#4]` | CI-57 |
| A run of `conflict-label.yml` by hand labels a conflicting pull request and unlabels a mergeable one. `[094/12.6#3]` | CI-60 |
| The strategy skill validates against `schemas/skill-manifest.schema.json` (description at most 200 characters), is on the builder's list, links each Delphi rule to its source, keeps its templates free of Delphi's names and marks each new-project item as recommended or measured. `delphi lint` passes and `docs/reference/catalog.md` is current. `[094/15.5#2]` | CI-72, CI-73 |
