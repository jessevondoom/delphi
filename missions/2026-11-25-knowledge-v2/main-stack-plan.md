# Knowledge v2 onto main: the stack of pull requests

Date: 2026-11-29. Base: `origin/main` at `1a7666d3` (#913, the approved texts of specs 139 to 145). Source: `origin/knowledge-v2`
(133 non-merge commits and 38 merge commits not on main). Each pull request carries one spec, cherry-picked with `-x` in the
original order from a branch `main-stack/<spec>` cut from main (or from the previous stack branch while it is unmerged). Agents
open them; the operator merges, in this order, with a merge commit.

No commit on knowledge-v2 touches a gate-changing path (`merge-gates.toml`: `.github/`, `deny.toml`, `GOVERNANCE.md`,
`REVIEW.md`, `AGENTS.md`, `context/heuristics.md`, the listed tests, `crates/delphi/src/merge/`). The charter text of spec 145
§2.3 was filed separately as PR #915 (gate-changing, the operator's); it is not part of this stack.

## Rules used for every pull request

- **Spec-text commits.** The draft, Council, Panel and approval commits of 139 to 145 (`2860428a` .. `d72471cd`) are already on
  main as their final texts (#913) and are not cherry-picked. Amendments made after #913 are: 143-C1 (`278be744`), 140-A1
  (`4dd23067`, `59e3fd80` text part), 144-A1 to A4 (`af1bad4d`, `0ad9807a`, `24cba69c` 144 part, `bf9a58f1`, `88c0f60e` 144
  part, `2eaf4ba1` 144 part), 139-A1 (`24cba69c` 139 part), 139-A2 (`88c0f60e` 139 part), 145-A2 (`88c0f60e` 145 part; the earlier
  rechecks of `690cf7f6` are on main already), 145 §2.3 (`99583856`), 142 wording (`2eaf4ba1` 142 part), 057-A2 (`88c0f60e` 057 part). A commit that amends several
  specs is split by spec (checkout of the spec file from the commit, then `delphi specs compile`), each part in its spec's PR.
- **Tracker keys.** A tracker file may carry a key a later spec adds (`eval_waived`, spec 140 F); leave it out until
  that spec's PR, which restores it, because the lint refuses unknown keys and CI lints every commit.
- **Tracker files.** The approval commit `2fc6f41f` created `tracker/<spec>/*.md` stubs for 139 to 143 and a section in
  `spec-tracker.md`; neither is on main. Each PR first adds its spec's stubs as of `2fc6f41f` (PR 2 also adds the
  `spec-tracker.md` section), then the slice commits update them. 144 and 145 trackers start in their slice commits.
- **Generated files.** `compiled/specs/**` and `docs/reference/{cli.md,delphi.1,config.md}` are regenerated after each
  conflicting pick (`delphi specs compile`, `delphi docs cli|man`), never merged by hand.
- **Commits that cross specs** are split: the hunks for the PR's spec go in, the rest wait for the spec they belong to (listed
  under "carried forward" below).
- **The 38 merge commits** are not picked. Their conflict resolutions are re-derived when the later spec is applied on top of
  the earlier one. Known substantive resolutions: `363b6673` (`page_run.rs`: 139 B's seed page with no writer still raises 143's
  `no_route`), `1e590e42` (140 A against 143 A/B in the service path), `aed22692` (142 B held text against 098/114/128). At the
  end of the stack, `git diff origin/knowledge-v2 <last stack branch>` must be empty outside `missions/2026-11-25-knowledge-v2/`
  and this plan; any difference is a lost resolution.

## Dependencies

- 143 stands alone (its slice D's `daemon_notice` is used by everything after it; its `job_admission` table is used by 139 F
  and 142 G; its `harness_single` single call is used by 142 G and 144).
- 142 A, E, D1, C stand on main; 142 B (`7a564eb9`) after 140 E-G were merged on the branch (`a1e9aa7d`) and shares
  `retrieval.rs` with 140; 142 G needs 143 (single call, admission table, `bridge_cmd.rs`).
- 139 A and B seed from 142's summaries and excerpts (spec 139: "order after 142"); 139 F needs 143's admission table.
- 140 A..G stand on 143 (service path) and touch `retrieval.rs` with 142 B; 140 A1 (`2cec06bd`, `88df6f7f`) needs 144 B's
  views (held text, `exclude_held`), so it waits for 144.
- 141 builds on 142 B (held text) and 142 G (`private_read.rs` inventory, `5594536a`).
- 145 A is built switched off and is used by 144 B and 144 A4-S5 ("behind 145's switch"); 145 A2 on 145 A.
- 144 needs 139 to 143 and 145 A.
- 139 A1 (`7d314aba`) and 139 H′/A2 (`1081cde4`) were built on 144 (the outline, the validator's units); they wait for 144.

So the order is (as first planned; PR 3 was split on 2026-11-29, see PR 3a/3b): **2 = 143, 3 = 142, 4 = 139 (A-F; split into 4a/4b on 2026-11-29), 5 = 140 (A-G), 6 = 141, 7 = 145, 8 = 144**, then three small follow-ups
(140 A1, 139 A1 + H′, and the other specs' fixes). One spec per PR gives eight PRs after #913, not seven: 144 and 145 cannot
share one (cross-spec bundles are not allowed), and 145 must precede 144. If the operator wants seven, the choice is theirs:
fold the follow-ups into a later amendment PR of their own spec, or approve a 144+145 bundle by exception.

## PR 2: spec 143, the single-turn harness bridge (built: `main-stack/143`, PR #916)

- Commits (in order): tracker stubs from `2fc6f41f`; D `e9a1dc9a`; A `65a7bd9f`; B `4dcca8b7`, `139d6710`; the
  `harness_single.rs` half of `1ae56cd0`; G `e791d2c3`; F `3896a08c`, `59b8003b`; E `9fba9e73`; C `ac7f5315`; amendment
  C1 text `278be744`; C1 `da72b60b`; live probe `410a20fc`.
- Tracker: `tracker/143/{S0,A,B,C,C1,D,E,F,G}.md`, `spec-tracker.md` section for 139 to 143.
- Left out: 139 A's `pages seeds --count` and 142's `sources verify`/cache text that conflict in `pages_cmd.rs` and the CLI
  table (they arrive with 139 and 142); `ac7f5315`'s hunks in `source_summary.rs` (142 G) and in the page budget block of
  `page_run.rs` (139 F), re-applied in those PRs; `4dd6a05b` (the idle tests' `topic_with_material`, needed only once 139 B
  makes a topic with no linked row wait: goes with 139; its helper `topic_with_material` was added in F part 1, which
  uses it).
- Changed on the way: the `eval_waived:` lines of `tracker/143/{C,C1,E}.md` are left out (the key is spec 140 F's; the
  lint refuses it before then): **PR 5 restores them**. The copilot test in `summary.rs` no longer appends
  `testkit::UNREQUESTED_PAGES_ON` (spec 144 D's): **PR 8 puts it back**.
- Gates: test, clippy and lint pass on the head; `cargo check` and lint pass on every commit.

## PR 3a: spec 142 A, E, D1 (built: `main-stack/142`, PR #918)

- Commits (in order): tracker stubs from `2fc6f41f` (142 only; the `spec-tracker.md` section came with #916); A `ad750d0f`;
  E `c0dcce8b`; D1 `3c5360db`; the encyclopedia-read test's `library/cache-use.json` exemption from `75c66841` (a fix-up
  with `Implements-Spec: 142`).
- Tracker: `tracker/142/{S0,A,E,D1}.md` with their slice states; `B,C,D2,F,G` as stubs (not-built).
- Changed on the way: `private_read.rs`'s `READS` is one row shorter than on knowledge-v2 (139 A's `topic_seed.rs` row is not
  on main): 31, 32, 32 after A, E, D1. The CLI table kept main's `pages` line (143 F's rebuild targets) and each slice's
  `sources` line; references regenerated, no diff. D1's hunk in `topic_seed_build` (`library_topics.rs`, `text_cache` on the
  seed page's `Library`) is left out: the function is 139 B's, **PR 4 adds the field**.
- Gates: test, clippy and lint pass on the head; `cargo check` and lint pass on every commit. `ui/node_modules` absent in the
  worktree, so pty tests skipped locally.

### Why PR 3 was split (checked 2026-11-29)

- **142 B (`7a564eb9`) does not depend on 140** (it touches no `retrieval.rs` and none of 140's `kb.rs`; a trial pick named no
  140 code). **It depends on 139 A and B:** `held_text.rs` re-exports `topic_seed::SHORTENED` and implements
  `topic_seed::HeldText`; its sender inventory lists "the seed page of 139" (`page_run.rs`, `lib.held()`); its test
  `a_seed_page_built_by_the_daemon_passes_body_may_leave_for_a_held_source` builds a 139 seed page; its last page check in
  `topic_store` takes 139's `seed` argument and `Outcome::Seed`; `page_run.rs` passes `held` into 139's
  `SeedRequest`/`TopicRequest`. 139 A/B were built first with a stand-in (`NoHeldText`) that 142 B replaces.
- **142 C (`75f815f1`) needs 142 B**: `library::is_held` and `AddOpts::keep_closed_held` (tried: `cargo check` fails).
- **142 G (`5fd92d2f`) needs 142 B** (`held_text::body_may_leave`, `shorten`, `withholds_path`) **and 141 A** (`label.rs`'s
  `Labeller::summary`; its test uses `Labeller`).
- **`fe19609d`** (142 B part 2, held text by role, 2026-11-27) was written after all of 140 and 141 A-E and touches
  `retrieval.rs`, `kb.rs`, `tools.rs`, `engine.rs`; it uses no 145 code (it predates 145 A) but must be checked against 140.
- **The `145 B` paragraph of `tracker/142/B.md`** comes from `615aced7` (145 B: `TAINT_TABLE = WhatLeaves`, 2026-11-29), a
  commit this plan did not list: it goes with PR 7.
- **The 142 wording of `2eaf4ba1`** describes the behaviour after 144's A4 fix (`573fe7fb`): a small 142 follow-up after PR 8.

## PR 3b: spec 142 B, C, G (built: `main-stack/142b`, PR #920, on `main-stack/139a`)

- Built 2026-11-30 as option (i). Commits (in order): B `7a564eb9`; C `75f815f1`; G `5fd92d2f`; B second part `fe19609d`;
  `ac7f5315`'s `source_summary.rs` hunk (fix-up, `Implements-Spec: 142`). `5594536a` gives 3b nothing: its only change is
  `READS` 35 to 36, which counts 141 B's row, so it goes with PR 6.
- Changed on the way: G's `label.rs` hunk (`Labeller::summary`, and `Labeller::path` sending `summary.md` to it) and the
  `Labeller` lines of AC-25's test (the `use`, the labeller, two labels, three assertions) are left out: **PR 6 adds them
  with 141 A**, and `tracker/142/G.md` says so. `READS` is 34 after B and C and 35 after G. The CLI table kept the base's
  `pages` line and took only G's `sources recheck --pointers` and `kb … | summarize`. `EngineService` gains
  `summaries_checked`/`summaries_running` beside `merge_checked`. `fe19609d` needs no 140 code: its one conflict was
  `SearchOpts::default`, where knowledge-v2 carried 140's `cap: SEARCH_CAP`; only `include_held: false` was added. The
  `eval_waived` lines of `tracker/142/{B,G}.md` are left out: **PR 5 restores them**. References regenerated, no diff.
- Gates: test (6144 passed), clippy and lint pass on the head; `cargo check` passes on every commit and lint on commits
  1 to 3. Pty and app tests were skipped locally (`ui/node_modules`, `app/node_modules` absent).

Planned before the build (kept for the record):

- Commits: B `7a564eb9`; C `75f815f1` (its tracker's `eval_waived` line from `130a534c` waits for 140 F, as in PR 2);
  G `5fd92d2f`; B second part `fe19609d`; the 142 G rows of `5594536a`; `ac7f5315`'s `source_summary.rs` credential fallback
  to copilot (fix-up, `Implements-Spec: 142`); the egress whole-word hunk of `75c66841` is already in (PR 4a, #919).
- Order problem: 141 builds on 142 B and G, and G's `label.rs` hunk needs 141 A. Either (i) 3b goes after PR 4, with G's
  `label.rs` hunk and the `Labeller` lines of its test moved to 141's PR (a `main-stack note:`), or (ii) 3b goes after 141 A.
  (i) keeps one spec per PR and the order 3a, 4a, 3b, 4b, 5, 6. `fe19609d` may also need 140; if it does, it moves to a
  142 follow-up after PR 5.
- 139's own later slices (D `18157137`, E `02fc6d99`, C `fcb93333`, F `892f85bd`) were built after 142 B on the branch:
  PR 4 should check whether they need it and, if so, split into 4a (139 A, B and the integration fixes) before 3b and 4b
  (C to F) after it.

## PR 4a: spec 139 A, B and the integration fixes (built: `main-stack/139a`, PR #919, on `main-stack/142`)

- Base: `main-stack/142` (#918 was still open). The PR says at the top to retarget it to main once #918 merges.
- Commits (in order): tracker stubs from `2fc6f41f` (139 only); A `e2a01b55`; B `841b6ba9`; `75c66841` in part (the egress
  whole-word match and the two service tests' linked research record; its `cache-use.json` exemption came with 142 D1);
  `4dd6a05b` in part (callers of `topic_with_material`, which #916 already added; the `#[ignore]`; the retractions list);
  `5a342020` in part (`SEED_EXPANSION`; lifts the ignore). The `handoff.md` hunks of the last two are left out. The three
  integration commits had no trailer and take `Implements-Spec: 139`.
- Changed on the way: `READS` is 33 (32 after 142 D1, plus 139 A's row). The CLI table keeps main's `pages` line (143 F)
  and adds `seeds --count`. The `rebuild` arm keeps main's form and `target_is_one` stays. `page_run.rs` settled as in
  `363b6673`: a seed page built for want of a writer still reports `no_route`. `topic_seed_build` carries 142 D1's
  `text_cache`. References regenerated.
- Tracker: `tracker/139/{A,B}.md` built; S0 approved; C to H not-built.
- Gates: test, clippy and lint pass on the head; `cargo check` and lint pass on every commit; pty tests skipped locally
  (`ui/node_modules` absent).

### Do 139 C to F need 142 B? (checked 2026-11-29 by trial picks onto `main-stack/139a`)

- **139 D `18157137`, E `02fc6d99` and the D/E rulings `6d7ad9c2` do not.** They use the `NoHeldText` stand-in and
  compile on 4a. The only failure is the lint on the `eval_waived` key in `tracker/139/{D,E}.md`, which is spec 140 F's:
  leave those lines out until PR 5, as in PR 2. `6d7ad9c2` conflicts in the CLI table: take the base side, re-apply its
  `pages` change and regenerate.
- **139 C `fcb93333` does, and needs more than 142 B.** `cargo check` fails on `Library::held()` (142 B, in
  `seed_after_research`), on the `Library` fields `preview` and `fixed_now` (142 C `75f815f1`), and on the field
  `workspace` and `Library::with_workspace` (141 A `63a109d5`). Its hunk in `label_tests.rs` (141's file) is a
  modify/delete conflict.
- **139 F `892f85bd`** comes after C, and its `page_run.rs` context passes `lib.held()`. `d606776e` follows F and has not
  been tried.

## PR 4b: spec 139 C to F (built: `main-stack/139b`, PR #921, on `main-stack/142b`)

- Built 2026-11-30 with C's 141 A lines moved (the order stays 3a, 4a, 3b, 4b, 5, 6). Commits (in order): D `18157137`;
  E `02fc6d99`; D/E rulings `6d7ad9c2`; C `fcb93333`; F `892f85bd`; `d606776e` in part; `ac7f5315`'s `page_run.rs` budget
  block (fix-up, `Implements-Spec: 139`).
- Changed on the way:
  - D: `host_research.rs` reply keeps the base's `quotes_in_host_captures` (142 C) beside `subject`; the CLI table keeps the
    base's lines and re-applies `pages rename`/`retitle`. Rulings: the same for the `pages` detail.
  - C: built before 141 A. Its `workspace: self.workspace.clone()` in `with_more_records`, the expand tests' `.with_workspace(&ws)`
    (the tests pass without it) and its `label_tests.rs` hunk (`seed: crate::topic_seed::of_material(&g)` in `build`) are
    left out: **PR 6 adds them right after 141 A**. `tracker/139/C.md` says so. `Library::held()`, `preview`, `fixed_now` come
    from 3b.
  - F: `job_admission.rs`/`summary.rs` conflicts with 142 G settled as on knowledge-v2 (`Inputs` has `summary_week_tokens`
    and `pages_week_tokens`, `reserve`, `bridged`; `weekly_budget(job, &Inputs)`); `job_admission.rs` equals knowledge-v2's.
  - `d606776e`: only the writer's brief (`library_page_search.rs`), the seed's `NO_CLAIM` (`topic_seed.rs`) and their tests.
    **Its validator part goes to PR 8, at its head** (`library_page_validate.rs`: `validator_max_output`, `END ASSERTIONS`,
    `partial`, `omitted`, the verdicts in `page_draft_failed`; its test
    `the_validator_sees_its_limits_and_is_not_failed_on_what_it_was_not_shown` and the `END ASSERTIONS` lines of
    `replies_are_parsed_strictly_and_validator_text_is_made_safe` in `library_tests.rs`; `omitted: vec![]` in
    `single_call_tests.rs`). Why 144: 139 §1 rules out any change to what the validator requires; 057 (which made the
    validator) says nothing on cut-off replies or partial records; 144 §2.3 does (AC-6), and 144's commits are written on
    this code.
  - The `eval_waived:` lines of `tracker/139/{C,D,E,F}.md` are left out (spec 140 F's key): **PR 5 restores them**.
- Gates: test (6172 passed), clippy and lint pass on the head; `cargo check` and lint pass on every commit. Pty and app tests skipped locally (`ui/node_modules`, `app/node_modules` absent).

## PR 5: spec 140, a golden set for retrieval (built: `main-stack/140`, PR #922, on `main-stack/139b`)

- Built 2026-11-30. Commits (in order): tracker stubs from `2fc6f41f` (140 only); A `df88973d`; B `41f55070`; D `6c9becf1`;
  the `retrieval.rs` half of `1ae56cd0` (the test hook's lock; its `harness_single.rs` half came with #916, its `handoff.md`
  hunk is left out); E `c286c38c`; F `7dc92949`; the `eval_waived` restore (new commit, `Implements-Spec: 140`); G
  `e0a80eea`; C `9579cd84`; tracker `016edb46` (OD-2 accepted; it had no trailer and takes 140's).
- Changed on the way:
  - B, D, G: the CLI table kept the base's `kb` synopsis (142 G's `import … | summarize`) and re-applied only each commit's
    `serve … eval` line; references regenerated.
  - D: `SearchOpts::default` keeps 142 B's `include_held: false` and adds `cap: SEARCH_CAP`.
  - E, G: the `EngineService` literal keeps 142 G's `summaries_checked`/`summaries_running` and adds `retrieval_checked`
    (E) and `eval_checked` (G).
  - C: `READS` is 36 (35 on the base, plus C's `kb_eval.rs` row; 37 on knowledge-v2, which also counts 141 B's row).
  - The restore commit puts back, word for word from knowledge-v2, the `eval_waived` line of `tracker/143/{C,C1,E}.md`
    (#916), `tracker/139/{C,D,E,F}.md` (#921) and `tracker/142/{B,G}.md` (#920), and also `tracker/142/C.md` (left out of
    #920 the same way; this plan's list had missed it). The lint accepts them after F.
  - `kb_eval.rs`, `finisher.rs`, `tracker.rs`, `knowledge_health.rs`, `provisional_notes.rs`, `dev/kb-eval-baseline.json`,
    the tracker schema and `tracker/140/*` equal knowledge-v2's at `016edb46`.
- Left out: 140 A1 (`2cec06bd`, `88df6f7f`, tracker `140/A1.md`), which needs 144 B: follow-up after PR 8, as planned.
  Nothing of 141, 144 or 145 was pulled in.
- Gates: test (6202 passed, `--no-fail-fast` rerun; the first run's one failure, `app_update`'s descriptor test, passes alone and in
  the rerun), clippy and lint pass on the head; `cargo check` and lint pass on every commit. Pty and app tests skipped locally.

Planned before the build (kept for the record):

- Commits: tracker stubs (140); A `df88973d`; B `41f55070`; D `6c9becf1`; the `retrieval.rs` half of `1ae56cd0` (the test
  hook's lock); E `c286c38c`; F `7dc92949`; G `e0a80eea`; C `9579cd84`; tracker `016edb46` (OD-2 accepted).
- Tracker: `tracker/140/{S0,A,B,C,D,E,F,G,H}.md`. With F, restore the `eval_waived` lines left out before: `tracker/143/{C,C1,E}.md`
  (PR 2), `tracker/139/{C,D,E,F}.md` (PR 4b) and `tracker/142/{B,G}.md` (PR 3b; from `fe19609d` and `5fd92d2f`).
- Expected conflicts: `retrieval.rs`, `kb.rs`, `service.rs` with 142 B; `forge` finisher files; `doctor.rs`; generated docs.
  If PR 3 has to move 142 B after 140, this PR goes before 142 B instead (split PR 3 into 3a: A, E, D1, C, G and 3b: B).
- Depends on: PR 2 (and PR 3 for the order of `retrieval.rs`).

## PR 6: spec 141, labels enforced at the sinks (built: `main-stack/141`, PR #923, on `main-stack/140`)

- Built 2026-11-30. Commits (in order): tracker stubs from `2fc6f41f` (141 only); A `63a109d5`; the 142 G restore (new
  commit, `Implements-Spec: 142`: `5fd92d2f`'s `label.rs` hunk and AC-25's `Labeller` lines); B `0af2a78e`; C `87d862c3`; D
  `006f7e7d`; E `e8d786fd`.
- Changed on the way:
  - A: the `Library` struct and literals keep 142 B's `preview`/`fixed_now` and add `workspace`. 139 C's three 141-A lines
    (from `fcb93333`) went into A itself, not a commit of their own as planned: A does not compile without them.
  - B: `READS` is 37 (36 on the base plus B's `label.rs` row; 38 on knowledge-v2 with 144's `evidence_pack.rs` row).
    `5594536a` has nothing left to change and was not picked. The CLI `sources` entry keeps the base's synopsis and
    re-applies B's two sentences.
  - D: `SINKS` keeps C's rows and takes D's (they met in a merge commit on knowledge-v2); `egress.rs` equals knowledge-v2's.
  - E: `handling_cmd.rs` keeps D's and E's tests; it equals knowledge-v2's.
  - The 141 files equal knowledge-v2's except the 144 lines of `label.rs`/`label_tests.rs`, which wait for PR 8.
- Left out: 141 F (not built). Nothing of 144 or 145 was pulled in.
- Gates: test (6248 passed, 0 failed), clippy and lint pass on the head; `cargo check` and lint pass on every commit. Pty and
  app tests skipped locally.

Planned before the build (kept for the record):

- Commits: tracker stubs (141); A `63a109d5`; B `0af2a78e`; the 141 B rows of `5594536a` (count 36); C `87d862c3`; D
  `006f7e7d`; E `e8d786fd`.
- From PR 3b (#920): 142 G's `label.rs` hunk (`Labeller::summary` and the `summary.md` branch of `Labeller::path`, from
  `5fd92d2f`) and AC-25's `Labeller` assertions in
  `source_summary_tests.rs::a_held_sources_summary_is_unlabelled_and_sent_and_a_private_ones_is_refused_everywhere`
  (restore them from `5fd92d2f`, replacing the placeholder comment). Put them right after 141 A with a `main-stack note:`.
- From PR 4b: 139 C's 141 A lines (from `fcb93333`): `workspace: self.workspace.clone()` in `with_more_records`
  (`library_topics.rs`; 141 A's new field makes the literal fail to compile without it), `.with_workspace(&ws)` in
  `expand_tests::fixture`, and the `label_tests.rs` hunk (`build` passes `seed: crate::topic_seed::of_material(&g)`). Put
  them right after 141 A with a `main-stack note:`.
- From PR 5: `READS` was 36 after 140 C; 141 B's row makes it 37, as on knowledge-v2.
- Tracker: `tracker/141/{S0,A,B,C,D,E,F}.md`.
- Expected conflicts: `label.rs` and `private_read.rs` with 142 G; bundle/Xenia/bibliography sinks; `main.rs` and docs.
- Depends on: PR 3 (142 B and G).

## PR 7: spec 145, taint gates what leaves (built: `main-stack/145`, PR #924, on `main-stack/141`)

- Built 2026-11-30, switched off (`TAINT_TABLE` stays `Ratified`). Commits (in order): A `8d8bf932`; amendment A2 text (145
  part of `88c0f60e`: `specs/145` checked out from it, `compiled/` regenerated, with a `main-stack note:`); A2 `f3fdfd74`;
  §2.3 text `99583856`. All picks were clean; no conflicts. (The charter-excerpt test fix `d003a4e5` reached main on its own
  in #914; skipped. Slice G's charter text is on main, #917.)
- Tracker: `tracker/145/{A,A2}.md` (their `eval_waived` lines are accepted: 140 F is in the base).
- No 144 lines to hold back: 145 A predates 144 on knowledge-v2, and A2's diff names no 144 code. After the stack,
  `crates/delphi-core/`, `mission.rs`, `artifacts.rs`, `merge_class.rs`, `ui/src/fold.ts` and `specs/145` equal
  `615aced7~1` (knowledge-v2 just before 145 B).
- **145 B (`615aced7`) is left out and moves to its own follow-up after PR 8** (below): it depends on 144 B.
- Gates: test (6273 passed, 0 failed), clippy and lint pass on the head; `cargo check` passes on every commit's code and
  lint on every commit. Pty and app tests skipped locally (`node_modules` absent).

## PR 8: spec 144, pages built from evidence (built: `main-stack/144`, PR #925, on `main-stack/145`)

- Built 2026-11-30. Commits (in order, 38): the validator part of `d606776e` (new commit, `Implements-Spec: 144`); S0
  `ddcb6a17`; C1 `a9428677`; A `efbfb345`; D `a62c3e0e`; B `ec43f446`; **140-A1 text `4dd23067` (text only)**; E `6006079c`,
  `59e3fd80` (**whole**), `8f6f337b`, `ff7debdd`; A1 texts `af1bad4d`, `0ad9807a`; **`24cba69c` whole (144-A2 and 139-A1
  texts)**; A1 `8a74ded9`; A2 `8e8d99ab`, `ac71cf63`; E `b2c6def2`; A2 fix `05a61614`; A3 text `bf9a58f1`; A3 `3141a07c`; E
  `3ca35c40`, `0f1d9076`; A4 text (144 part of `88c0f60e`); **057-A2 text (057 part of `88c0f60e`)**; A4-S2 `8fcac36c`;
  A4-S1 `775f9db1`; A4-S3 `3b4c54e1`; E `e2c5317e`; A4-S5 `867e5081`; E `ed6739bf`; A4-fix `573fe7fb`; wording (144 part of
  `2eaf4ba1`); E `9e6cfddb`, `3c12022c`; **A4-cost `c6b6b7f9`, `02b0c5df`** (missing from the list above); E `f6218603` (the
  check run's binary; after 145 B on knowledge-v2, tracker only).
- Changed on the way:
  - D: also puts back `testkit::UNREQUESTED_PAGES_ON` in `summary.rs`'s `bridged_copilot` (143 C's test, left out of #916).
  - A4-S5, `kb.rs`: knowledge-v2 had 140 A1's `exclude_held` beside S5's `include_research`; S5's lines taken, every
    `exclude_held` line left out (the 140 A1 follow-up adds them).
  - A4-fix, `library_topics.rs`: knowledge-v2 had 139 A1's `Seed::bibliography_sources()` on the held-text fit line; the fix
    taken with the base's `named_sources.clone()` (the 139 A1 follow-up changes it).
  - **Texts moved forward:** 144 E's tracker cites "amendment 140-A1" (from its first commit), A4-S5's tracker cites "140 §10",
    and E names binaries that carried "139-A1"; `tests/spec_refs.rs` fails on a citation of absent text (its allowlist must not
    grow). So the 140-A1 text (`4dd23067`, and `59e3fd80`'s correction) and the 139-A1 text (`24cba69c` whole) are in this PR,
    in their original places, without their code. 057-A2 (text only) is here too: 144 A4's code carries it out.
  - All other picks were clean; `compiled/` and `docs/reference/` regenerated after each spec-text or CLI commit.
  - 144's `label.rs`/`label_tests.rs` lines and the `evidence_pack.rs` `READS` row (38) came with C1, A and D as picked.
- Check against knowledge-v2: the reference is `e10e9d4c` (the merge of A4-cost, just before 145 B), not `615aced7~1`,
  which lacks A4-cost. With 140 A1, 139 A1 and 139 H′ applied on top on a scratch branch, every file 144 touches equals
  `e10e9d4c`, except the order of two tests in `library_topics_evidence_tests.rs` (from that trial merge) and E.md's
  `f6218603` entry. What is left differs only in the other specs' follow-ups (062, 098, 114, 128) and 142's wording.
- Gates: test (6338 passed, 0 failed; the first run's two failures were the scratch files and the missing 140-A1/139-A1 texts, both fixed), clippy and lint pass on the head; `cargo check` and lint pass on every commit. Pty and app tests skipped locally.

Planned before the build (kept for the record):

- Commits: S0 `ddcb6a17`; C1 `a9428677`; A `efbfb345`; D `a62c3e0e`; B `ec43f446`; E `6006079c`, `59e3fd80` (tracker part),
  `8f6f337b`, `ff7debdd`; amendment A1 texts `af1bad4d`, `0ad9807a`; A2 text (144 part of `24cba69c`); A1 `8a74ded9`; A2
  `8e8d99ab`, `ac71cf63`, `05a61614`; E `b2c6def2`; A3 text `bf9a58f1`; A3 `3141a07c`; E `3ca35c40`, `0f1d9076`; A4 text
  (144 part of `88c0f60e`); A4-S2 `8fcac36c`; A4-S1 `775f9db1`; A4-S3 `3b4c54e1`; E `e2c5317e`; A4-S5 `867e5081`; E
  `ed6739bf`; A4-fix `573fe7fb`; wording (144 part of `2eaf4ba1`); E `9e6cfddb`, `3c12022c`.
- First, from PR 4b: the page validator's part of `d606776e` (`library_page_validate.rs`, its `library_tests.rs` test and
  assertions, `single_call_tests.rs`'s `omitted: vec![]`), with `Implements-Spec: 144` and a `main-stack note:`.
- Tracker: `tracker/144/{S0,A,A1,A2,A3,A4-S1,A4-S2,A4-S3,A4-S5,A4-fix,B,C1,D,E}.md`.
- Expected conflicts: `library_topics.rs`, `topic_seed.rs`, `page_run.rs`, `library_page_validate.rs` with 139; `kb.rs`,
  `retrieval.rs` with 140 and 142 B; `tools.rs` with 145; `harness_single.rs` (A4-S3) with 143 C1; the writer skill
  (regenerate the catalog and worker files); docs.
- Depends on: PRs 2 to 7.

## PR 9: spec 145 B, the taint gate switched on (built: `main-stack/145b`, PR #927, on `main-stack/144`)

- Built 2026-11-30. Commit: 145 B `615aced7`. The PR says the operator ratified the charter text (GOVERNANCE 4.3 and the
  `specs/001` 5.2 table) on 2026-11-29; that text is on main (#917).
- Changed on the way: `kb_eval.rs` conflicted (the commit rewords the doc comments of 140 A1's `View`, not yet in the stack):
  the base side taken, so 145 B changes no `kb_eval.rs` here; **PR 10 carries the reworded comments**. `tracker/145/B.md` is
  kept whole (its line naming `kb_eval.rs` holds after PR 10).
- Gates: clippy and lint pass; test 6337 passed, 1 failed (flaky, below), 30 ignored.

## PR 10: spec 140 A1, two views of every eval run (built: `main-stack/140a1`, PR #929, on `main-stack/145b`)

- Built 2026-11-30. Commits: A1 `2cec06bd` (clean; references regenerated, no diff); A1 fix `88df6f7f`. Tracker `140/A1.md`.
- Changed on the way: `kb.rs` beside A4-S5's `include_research` (field after it, `include_research: false, exclude_held: false`
  in the default literal, both vector-filter lines, S5's `admitted` line beside the run-material skip): equals knowledge-v2.
  `kb_eval.rs`'s two `View` comments take 145 B's wording: equals knowledge-v2.
- Gates: clippy and lint pass; test 6343 passed, 1 failed (flaky, below), 30 ignored; `cargo check` and lint on every commit.

## PR 11: spec 139 A1 and H′ (built: `main-stack/139a1`, PR #931, on `main-stack/140a1`)

- Built 2026-11-30. Commits: A1 `7d314aba`; 139-A2 text (139 part of `88c0f60e`, `compiled/` regenerated); H′ `1081cde4`.
  Trackers `139/A1.md`, `139/H.md`.
- Changed on the way: `library_topics.rs` (A1): the A4 fix kept, `s.bibliography_sources()` on the `named` line.
  `library_page_validate.rs` (H′): the `only` filter on A4-cost's `waiting`. `library_topics_evidence_tests.rs` (H′): both sides'
  tests, H′'s first, then the A4 fix's (knowledge-v2's order). Each equals knowledge-v2. References regenerated, no diff.
- Gates: clippy and lint pass; test 6356 passed, 1 failed (flaky, below), 30 ignored; `cargo check` and lint on every commit.
- **Tree check after PR 11** (`git diff origin/knowledge-v2 main-stack/139a1`): only the other-spec follow-ups (062 S6:
  `engine.rs`, `harness_run.rs`, `service.rs`; 098: `host_install.rs`, `mcp_host.rs`, `mcp_hosts.rs`, `service.rs`, the ecosystem
  skill; 114 M3: `research_empty.rs`, `research_run.rs`, `docs/troubleshooting.md`, `schemas/research-result.schema.json`; 128 S3:
  `harness_run.rs`; the 142 wording: `specs/142`, its compiled file, `compiled/specs/index.md`), their trackers, and the stack's
  own notes in `tracker/139/C.md` and `tracker/142/G.md`. Nothing else differs.
- Flaky in PRs 9 to 11 (code none of them touches; each passes alone): `train_run::tests::routing_arms_set_the_assignment_and_a_run_over_its_token_cap_counts_as_not_passed`
  (failed in 3 of 4 full runs under load) and `harness_single::tests::a_file_outside_the_manifest_fails_the_launch_and_empties_the_cache`
  (once). Pty and app tests skipped locally (`node_modules` absent).

## Follow-up item 4: the other specs, one PR each (built 2026-11-30: #926, #928, #930, #932, #933)

- **062 S6, #926 on `main`** (`main-stack/062-s6`): `33d67f5e`. Base main: it needs no knowledge-v2 code. `service.rs` conflicted on
  context only (knowledge-v2 has 098's `tokens_used` beside the new `empty_help_answer`): only `empty_help_answer` taken. The
  `eval_waived:` line of `tracker/062/S6.md` left out (refused on main). Gates: test 6053 passed, 0 failed; clippy; lint.
- **098, #928 on `main`** (`main-stack/098`): `f47ed986`, clean. The ecosystem skill is the commit's own edit; nothing to regenerate
  (docs test and lint clean). The `eval_waived:` line of `tracker/098/host-first-desc.md` left out. Gates: test 6048 passed, 1
  failed (`service::app_update::tests::a_marker_names_a_running_apply_and_a_new_daemon_waits_for_an_orphan`, flaky: passes alone);
  clippy; lint.
- **114 M3, #930 on `main`** (`main-stack/114-m3`): `92c4e31b`, clean and unchanged. Gates: test 6049 passed, 1 failed
  (`harness_run::tests::an_unprobed_cli_version_keeps_the_seat_toolless_and_is_left_for_the_background_probe`, flaky: passes
  alone); clippy; lint.
- **128 S3, #932 on `main`** (`main-stack/128-s3`): `f03daaba`, clean and unchanged. Gates: test 6050 passed, 0 failed; clippy; lint.
- **142 wording, #933 on `main-stack/144`** (`main-stack/142-wording`): the 142 part of `2eaf4ba1`. Base #925: the sentence is
  true only after 144's A4 fix. Conflict: `compiled/specs/index.md`'s 144 row (already on the base), base side taken and
  `specs compile` rerun. Gates: `specs compile --check` and lint.
- With these, every item of the follow-ups is built.

## Follow-ups (small, after PR 8), in this order

Items 1 to 3 are built (PRs 9 to 11 above); item 4 is built too (#926, #928, #930, #932, #933, above).


1. **145 B** (one PR, spec 145, on `main-stack/144`): `615aced7`, switching the gate on (`TAINT_TABLE = WhatLeaves`). It
   depends on 144 B's `retrieval::held_for`; it rewrites `held_by_default` as `held_for(TAINT_TABLE, ..)`, renames 142 B's
   rule `does_not_act`, changes 144 B's and A4-S5's tests and `include_research`, and writes into `tracker/144/B.md` and
   `tracker/142/B.md`. Tracker `145/B.md`.
2. **140 A1** (one PR, spec 140): code only, since the texts (`4dd23067`, `59e3fd80`) came with PR 8: `2cec06bd`, `88df6f7f`,
   tracker `140/A1.md`. Expected conflict: `kb.rs` beside 144 A4-S5's `include_research` (the field, the default literal and
   the vector filter keep both; tried on a scratch branch 2026-11-30).
3. **139 A1 and H′** (one PR, spec 139): `7d314aba` (the outline seed); the 139-A2 text (139 part of `88c0f60e`); `1081cde4`;
   trackers `139/A1.md`, `139/H.md`. The 139-A1 text came with PR 8. Expected conflicts (tried 2026-11-30): `library_topics.rs`
   (keep the A4 fix, use `bibliography_sources()`), `library_page_validate.rs` (H′'s `only` filter on A4-cost's `waiting`),
   `library_topics_evidence_tests.rs` (keep both sides' tests).
4. **Other specs, one PR each** (small, any time): 062 S6 `33d67f5e` (request_help's empty answer); 098 `f47ed986`
   (host-first descriptions; touches the ecosystem skill: regenerate); 114 M3 `92c4e31b` (the scout's plan deadline); 128 S3
   `f03daaba` (agy guard test); 142 wording (142 part of `2eaf4ba1`, one line). (057-A2 went into PR 8.)
- After all of them, `git diff origin/knowledge-v2 <last stack branch>` should be empty outside the mission files and this plan.

- **Mission files** (`missions/2026-11-25-knowledge-v2/handoff.md` commits `99958e6a`, `9557d7bc` and the handoff hunks of
  `4dd6a05b`, `1ae56cd0`, `5a342020`): the handoff is already on main from #913 in its later form; leave it there.

## Cross-cutting

- `75c66841`, `4dd6a05b`, `1ae56cd0`, `5a342020`, `d606776e`, `5594536a`: integration fixes, assigned above by
  the files they fix.
- The CLI table in `main.rs` and the generated references conflict in nearly every PR: take the base side, re-apply the
  commit's own `Cmd` change by hand, then regenerate the references.
