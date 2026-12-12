# Contributing

Delphi is built mostly by its own agents under one operator, and human contributions follow the same rules the agents do. The charter is [`GOVERNANCE.md`](GOVERNANCE.md), the review rubric is [`REVIEW.md`](REVIEW.md), and the specs in [`specs/`](specs/) say what to build.

## The rules that matter most

- **No Spec, No Build.** Build only against a spec whose `status` is `approved`, and name it in the commit: `Implements-Spec: specs/NNN-*.md`. If no spec covers your idea, propose one first (a draft in `specs/`) and get it approved. The rule covers software only; documents, decks, images and media need no spec but are logged by prompt, and Markdown notes and scaffolds are regular operation (`specs/070`).
- **One slice per pull request is preferred**, and record the slice's state in the same PR that changes it. A new slice gets its own file, `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`: frontmatter `state` (`not-built`, `approved`, `built`, `merged`, `run`, `deferred` or `superseded`), `date` (`YYYY-MM-DD`), optional `pr` and `title`, then prose (spec 135 §14.10; schema `schemas/tracker-slice.schema.json`). One file per slice means parallel PRs do not collide. The tracker is these files only: the old table's slice rows were moved into them on 2026-11-23 (spec 135 §14.14), and `missions/2026-10-23-foundational-design/spec-tracker.md` keeps only its prose and the summary table, so never add a slice row there. `delphi forge tracker [--spec <spec>]` prints every slice as one table. `delphi merge refresh` no longer settles a conflict in the tracker; there should be none.
  - **Same-spec bundles** (adopted 2026-12-02, after the trial reviewed on 2026-11-25; the operator can change it back at any time). A pull request MAY carry several slices of the SAME spec, and only the same spec, so that fewer pull requests wait on CI and on updates from main. Conditions:
    - **Size:** up to 5 slices and about 1,200 hand-written changed lines. Tests count. Generated files (`compiled/`, `docs/reference/`), golden snapshots and tracker entries do not. A slice that rewrites text uniformly (a wording pass over many specs) may exceed the line guideline when it travels alone.
    - **One commit per slice**, each with its own `Implements-Spec` trailer and its own tracker entry, and each passing the three gates on its own so that it can be reverted or bisected alone. CI's `commits` job runs `cargo check` and the repo lint at each slice commit before the head (spec 094 §12.2.4). It does not run the tests, so run them locally at each commit, for example with `git rebase --exec '<gates>' origin/main`.
    - **Order:** dependencies first, the riskiest slice last, so that a partial revert is a revert of the tail.
    - **Fresh:** merge main in only when the pull request conflicts (strict mode is off, spec 094 §20), then rerun `delphi specs compile` (never hand-resolve generated files). A bundle branch lives about 3 days, or until its first conflict with main; past that, split what is done into its own pull request.
    - **Review grows with size:** a bundle of 4 or 5 slices gets the cross-family review (spec 135 F2) over the whole bundle, and its body lists the slices one by one (`delphi forge finish --body`).
    - **Unchanged:** no gate-changing paths (`.github/`, the charter, the rubric) mixed with code; cross-spec bundles are refused; the merge uses a merge commit, not a squash. The merge ledger records every spec of a bundle.
- **A spec on `main` before its slices.** A slice starts only once its spec is approved on `main`: branch from `origin/main` after the spec pull request has merged, never from a spec branch (a pull request stacked on another lands on that branch, not on `main`). Enforcement in `delphi forge claim` is a later slice (spec 094 §20.5).
- **Merging (spec 094 §20, 2026-12-03).** GitHub's strict mode is off: a pull request merges when its own CI on its own head is green, even if `main` has moved since. `main`'s CI after each merge catches a rare clash, and the fix is a revert; a set that is risky together goes through a rollup (`delphi merge --batch`). Do not merge `main` into a branch just because it is behind; update it only when it conflicts or breaks after a merge. Only the charter (`GOVERNANCE.md`), the rubric (`REVIEW.md`), `.github/`, `merge-gates.toml`, `crates/delphi/src/merge/**`, `deny.toml` and the safety ratchet tests (`must_run.rs`, `home_isolation.rs`, `deny_policy.rs`, `app_grants.toml`, `service_gates_tests.rs`) and the app window's permissions (`app/src-tauri/capabilities/**`, `app/src-tauri/tauri.conf.json`, spec 138a OD-2) merge at the operator's terminal; everything else, `AGENTS.md`, this file, `spawn_sites.toml` and skills included, merges on the operator's words in chat like any pull request.
- **A format is a spec.** If you change a file format, change its schema in [`schemas/`](schemas/) and its spec together.
- **Agents are data.** Role behavior lives in `agents/<role>/AGENT.md`, `skills/*/SKILL.md` and the charter, never in a theme. Use role IDs in specs, config and manifests; display names appear only under `themes/` (the repo lint refuses them elsewhere).
- **Nothing consequential without a card.** Do not add a code path that acts outside the sandbox, reads outside its scope, or approves its own action. Red actions always ask the operator, live or, in a headless run only, through an authorization the operator ratified for that run (`specs/092`: one sandboxed `/bin/bash <pinned script>` kind only; an agent may request one, never grant one).

## Build and test

```sh
cargo test --workspace --locked                      # everything; e2e console tests need ui/node_modules, else they skip
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run -q --locked -p delphi -- lint --repo .     # this repository's own Delphi files
cargo run -q --locked -p delphi -- bundle validate dev/bundles/acme-platform --claude
python3 -I dev/bench/bench.py self-test
python3 -I dev/train/avail.py self-test
python3 -I dev/flaky_record.py self-test

cd ui
npm ci --ignore-scripts && npm run check-deps        # pinned dependencies, no install scripts
npm run typecheck && npm test
```

CI runs the same on Ubuntu, plus the UI suite and pty end-to-end tests against the real daemon; macOS runs the same on every push to `main` and on rollup pull requests (`delphi-rollup/*`), not on an ordinary pull request (spec 094 §20.3). Gates must pass before merging; do not merge past a failing one.

How the jobs are laid out (`.github/workflows/ci.yml`): on Ubuntu the workspace tests are two jobs (`test linux (unit)` runs `--lib`; `test linux (integration, bins, doc)` runs the spec checks first, then `--bins --test '*'`, then `--doc`), which together run what `cargo test --workspace --locked` runs. macOS is built once and tested on two runners (spec 125-A2): `macos build` packs every test binary with `cargo nextest archive` and runs the doc tests, then `macos tests (1)` and `macos tests (2)` each run half of the tests from that archive; `macos clippy` runs beside the build, off the critical path (spec 125-A3). That is four macOS jobs per run, at most two at once; the account may run only 5 macOS jobs at once. When GitHub's macOS pool is short of machines, a macOS job can end `cancelled` with no steps after waiting 15 minutes for a runner; `macos-rerun.yml` then reruns that run's failed jobs once, by itself, when nothing else failed (spec 125-A3). A pull request that adds or modifies only specs and plain documentation (`specs/**/*.md`, `compiled/**`, `missions/**/*.md`, `docs/**/*.md` outside `docs/reference/`, `README.md`, `CHANGELOG.md`, `changelog.d/*.md`, nothing else) takes the fast path: the cargo test jobs, Clippy, the UI and sandbox suites are skipped, and the repo lint and the spec checks (`spec_refs`, `compiled_specs`) run, so it merges in minutes (spec 094 §20.3, `.github/scripts/docs_only.sh`). `ci-gate` judges every skip by `.github/scripts/ci_gate.sh`: macOS skipped on an ordinary pull request, required on a ready rollup and on `main`. Clippy runs on both systems; the repo lint and the data checks (`train validate`, `bundle validate`) run once, in `lint (ubuntu-latest)`. Every job has a `timeout-minutes`.

**A red job: rerun the failed jobs, do not push again.** `gh run rerun <run-id> --failed` (or "Re-run failed jobs" in the web page) reruns only the jobs that failed and keeps the green ones; a new push reruns everything, including the macOS jobs that are the scarce resource. CI retries each failing test exactly once (cargo-nextest, `.config/nextest.toml`, spec 125-A1): a test that passes on its retry passes and is recorded **flaky** (listed by name in the job's summary, as a warning annotation, and in the JUnit artifact); a test that fails twice fails the job. Doc tests are not retried. A test recorded flaky in two runs gets an issue and an owner (`python3 -I dev/flaky_record.py` reads the JUnit artifacts of the last 30 `ci` runs and lists those tests under "needs an owner", with their runs; it files nothing, so the operator or a builder opens the issue), and a fix when its cause can be shown (spec 125 section 4), as the flaky ones did before (#154, #631); the retry never closes that issue. A push to a pull request cancels that branch's older run (pushes to main are never cancelled). An ordinary pull request runs the Linux jobs only, draft or ready; a rollup runs macOS too once it is ready, so a set merged through a rollup has the macOS gates on its final head, and anything else meets them on `main` after the merge. Keep a pull request a draft while you are still pushing.

### Documentation is tested

- `docs/reference/cli.md` and `docs/reference/delphi.1` are generated from the command table behind `--help` in `crates/delphi/src/main.rs`. After you change a command, regenerate them and commit the result:
  ```sh
  cargo run -q -p delphi -- docs cli > docs/reference/cli.md
  cargo run -q -p delphi -- docs man > docs/reference/delphi.1
  ```
  `cargo test -p delphi --test docs` fails with this instruction when they are stale.
- The same test validates `config.example.toml`, the golden bundle, every `AGENT.md` and every `SKILL.md` against `schemas/`.
- A user-facing behavior change adds one file under [`changelog.d/`](changelog.d/README.md) (a `section:` line, then a Markdown list item; the README there has the format). Do not edit [`CHANGELOG.md`](CHANGELOG.md): many pull requests editing one file conflicted with each other, and a conflicting pull request runs no CI. The release pull request folds the fragments in with `delphi release changelog --write <version>` (spec 036 §9); `delphi lint` fails a malformed fragment.

## Working in a scratch setting

Bare `delphi` and `delphi init` create a real workspace. Whenever you run the binary to try something, pass `--home <tmpdir>` (or set `DELPHI_HOME`). `delphi help <command>` and `<command> --help` create nothing.

Tests that start daemons hold pseudo-terminals until the process ends; if `openpty` starts failing, stop strays with `delphi daemon stop --home <home>` and check for left-over `delphi __core` processes. To see a leak, count the holders of the pseudo-terminal device: `lsof /dev/ptmx | awk 'NR>1{print $1}' | sort | uniq -c` (hundreds of `delphi` or `node` rows is one). Stop only a stray whose `--home` or `--workspace` is under a temporary directory and that is older than any test (about 30 minutes), by its PID; never a daemon on `~/.delphi`, and never by a pattern (`pkill -f`), which also stops other sessions' identical runs. Builds fill disks quickly: `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` helps. Never point several worktrees at one `CARGO_TARGET_DIR`: `crates/delphi/build.rs` writes absolute paths into `OUT_DIR`, so one worktree's tests can see another's files, and a library built from another branch with a newer timestamp counts as fresh. If two did share one, a failure that names something plainly in your sources (`cannot find X in delphi_core`, a `release::tests` file check, docs drift from a binary of the other branch) is stale output, not your change: `touch` the changed sources and `crates/delphi/build.rs`, then rerun. Opt-in, if you start many worktrees: a compiler cache shared across them, each keeping its own `target/` (`RUSTC_WRAPPER=sccache`, `SCCACHE_BASEDIRS=<the directory that holds the worktrees>`), cut a second worktree's cold `cargo test --workspace --no-run` by about a fifth in a trial and saves no disk ([the trial](missions/2026-10-23-foundational-design/ci-local-gate-cache-trial-2026-11-22.md), spec 135 §14.12). Do not symlink `ui/node_modules` into a worktree (removing the worktree can empty the original); copy it instead (`cp -Rc` on macOS).

## Agent sessions in a worktree

A Claude Code session isolated in a worktree (`.claude/worktrees/<name>`) refuses any shell command it cannot prove stays inside that worktree: heredocs (`<<EOF`), compound commands with `$(…)` around `git` or `gh`, `git -C` or `cd` into the main checkout, and `git log --format` or `gh --jq` strings with quotes or `%(…)`. Work with it, not around it:

- Write scripts, commit messages and pull request bodies to a file in the session's temporary folder, then pass the file: `git commit -F <file>`, `gh pr create --body-file <file>`, `python3 -I <script>`.
- Run `git` and `gh` as plain, separate calls, and use absolute paths: a `cd` into a subfolder can carry into the next call.
- A push of several megabytes can fail with "remote end hung up": `git -c http.postBuffer=524288000 push`.
- Never `git stash` bare: the stash is shared with every other worktree and session. Set work aside with a temporary commit.

## Pull requests

Describe what changed and why, name the spec, and say how you checked it. If a step was skipped or a test is flaky, say so plainly. Releases are cut by the maintainers: bump the version in `crates/delphi/Cargo.toml` in its own PR, in which `cargo run -q -p delphi -- release changelog --write X.Y.Z` moves the fragments under `changelog.d/` into `CHANGELOG.md` (then add the release's summary above them), then tag `vX.Y.Z` on `main`; the release workflow builds, attests and publishes (running it by hand is a dry run).

Words for approvals are fixed: **approve** a spec, **ratify** a proposal (`/ratify`, `/retro`; an end user's workspace), **accept** an update (`delphi update`), **answer** a decision (the decisions pane), **merge** a PR (`delphi merge`). The flow for merging core changes, and what is built so far, is in [Merging core changes](docs/guides/merging-core-changes.md) (spec 094).

**What counts as approved in this repository** (the operator's rule, 2026-10-26). A status report lists only what truly waits on the operator, so it never lists these as awaiting ratification:

- Work merged to `main`. The merge is the operator's act (spec 094), so the work is approved.
- Files a signed release shipped, as the operator accepted them with `delphi update` (`specs/006` §3.7).
- A fact the validator ratified under spec 040. It keeps the tier spec 040 gives it (L3 with `web_corroborated`). This rule raises no tier: only the operator's own ratification reaches `user_ratified`.

Exceptions:

- **Research truth packs** (`dev/train/suites/research/cases/*/truth/`) need the operator's own review (`delphi train verify`), even when merged.
- **A new spec** stays `draft` until the operator approves it.

## Folding spec amendments

When a spec's amendments are folded into its body, move the removed amendment text verbatim to `specs/history/NNN-<slug>.md` (non-normative). Keep every section number: a folded-away section stays as a stub heading, `## N. (folded into §X.Y; was NNN-An)`, and each amendment ID survives as an inline `(was NNN-An)` anchor. `cargo test -p delphi --test spec_refs` fails when a reference (`specs/NNN §X.Y`, `NNN §X`, `NNN-An`) in specs, docs, code comments, the console, schemas, the changelog or mission notes stops resolving. It has a small allowlist of references that were already broken; fix those rather than add to it.

## Spec numbers

A spec number names one spec. Before you create a spec file, run `ls specs` and `gh pr list` and take the next number nobody has; `delphi lint` fails a pull request that adds a second file with a number another spec has, with no allowlist, so if two sessions pick the same number the later pull request gives its new, unmerged spec the next free one.

Three numbers used to be shared. On 2026-11-08 (spec 090) one spec of each pair was renumbered, so a citation of 014, 037 or 061 written before that date may mean either spec of its pair, and commit trailers and merged pull-request text keep the old numbers:

| Number | Was (file name then) | Now | Kept the old number |
| :-- | :-- | :-- | :-- |
| 014 | `014-documents-and-dataviz.md` | `095-documents-and-dataviz.md` | `014-relay-and-away-mode.md` |
| 037 | `037-console-deck-change-log.md` | `096-console-deck-change-log.md` | `037-training-experiments-quality-and-efficiency.md` |
| 061 | `061-encyclopedia-search-pages.md` | `097-encyclopedia-search-pages.md` | `061-shell-tool.md` |

To tell which a pre-2026-11-08 "spec 014" meant: the documents readers, charts and `delphi-docs` are 095; the relay, away mode and step-up are 014. The console's left deck is 096; training experiments, arms, truth packs and the harness for measuring models are 037. Encyclopedia pages, their cache lifetime and inline media are 097; the `shell` tool and the `!` bang are 061.

## Compiled specs

`delphi specs compile` (spec 088) writes one JSON file per spec to `compiled/specs/data/`: a quotation of the spec's summary and `status:` line with byte spans, a hash of the source, and its outline, for agents to read. It writes nothing else under `compiled/specs/`. The pages for people to review are printed on demand from that JSON, never committed: `delphi specs view index` prints the index of every spec, and `delphi specs view <group>` one group's page (`delphi specs view` lists them; spec 088 §14 and §15, spec 094 §21). All of them are derived and never the authority; the source spec governs, and a builder opens the section it implements. The pages state no counts (every line depends on one spec or one group, so two pull requests that each add a spec cannot merge into a stale number); `delphi specs list` gives the count, and `delphi specs list --group <id>` one group's (spec 088 §13).

- **After you edit a spec, run `delphi specs compile` and commit the result.** `cargo test -p delphi --test compiled_specs` fails with the command to run when a compiled file or a page is stale. The JSON files are per spec, so two pull requests conflict there only when they edit the same spec.
- **Conflicts in the compiled JSON.** A spec's JSON file conflicts only when two pull requests edit that same spec, a real overlap, and its source usually conflicts too. **Never resolve a conflict in a generated file by hand and never use a merge driver**: settle the source, then `delphi merge refresh` or `delphi forge sync` takes `main`'s side and recompiles (or merge `main` in and rerun `delphi specs compile`). The index and the group pages are no longer committed (spec 088 §14 and §15, spec 094 §21); a branch that still carries one fails `--check` with it named as an orphan, and `delphi specs compile` removes it. Two pull requests that each add a spec can still conflict in `compiled/groups.toml`, which the refresh settles by a union.
- **To read a spec through the compiled form**, use `delphi specs show <spec>` (a file name without `.md`, a number, or a unique prefix), `delphi specs show <spec> --section <n>` for that section of the source itself, and `delphi specs list`. `show` refuses a compiled file whose source has changed since and says to recompile. Pass `--for <slice or branch>` so the read counter can group reads, and `--home <dir>` for a scratch Delphi home; `delphi specs report` prints the counter. It counts only reads made through Delphi, never a host opening the files directly.
- **A new spec adds one line to `compiled/groups.toml`** (its file name without `.md`, and one of the nine groups). That file is the only place a spec's group is declared; a `group:` line in a spec's frontmatter is ignored and `delphi lint` warns about it. The compile fails when a spec is missing from the file or the file names a spec that does not exist.
- **A spec may cite the review it rests on** with `reviewed_by: [panel:<council id>, council:<council id>]` in its frontmatter (spec 104 §13 G5). `delphi lint` resolves each id to a record under `missions/*/councils/` (the `council_id:` line of the record a Panel or Council writes; records from before that line existed cannot be cited) and fails when an id resolves to nothing, when an entry is malformed, or when a cited Panel's record says `counts_as_independent_review: false` (its seats' first answers were submitted together and the moderator did not witness that they ran apart, or only one model family gave stances; the record's `not_independent_because` says which, spec 104 §12 A8). A spec with no `reviewed_by` is not affected, and no review is required.
- Do not read a compiled file to decide anything in code. The test above fails if any Rust or console source other than the compiler names the directory.

## Security

Report a vulnerability privately to the repository owner (a GitHub security advisory, if enabled, or a direct message) rather than in a public issue. Never include credentials, tokens or customer data in an issue, a test fixture or a spec.
