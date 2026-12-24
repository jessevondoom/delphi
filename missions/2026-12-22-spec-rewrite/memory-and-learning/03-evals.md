---
id: rewrite-evals
title: "Experiments, benchmarks and the golden set"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, memory-and-learning]
---

# Experiments, benchmarks and the golden set

This chapter says how Delphi measures itself. It has four parts:

| Part | What it measures | Who uses it | Command |
| :-- | :-- | :-- | :-- |
| Training experiments | How good the work of different models and teams of models is, and what it costs | Maintainers, with the operator as reviewer | `delphi train` |
| Harness benchmarks | What the loop around a model adds, with the model held fixed | Maintainers | `delphi train`, with harness arms and special cases |
| Evidence conventions | Nothing by themselves: rules that every report over the event log keeps | Whoever writes a report or a recipe | none |
| The golden set | How well Delphi finds the right passage in the operator's own knowledge base | The operator, and anyone who changes retrieval | `delphi kb eval` |

The first two parts share one runner, one case format and one report. The golden set is separate: it tests search, not agents. All four give advice. None of them changes a default, a seat or a lesson by itself.

**State of the texts.** Unless a rule carries its own mark, its state is that of its part:

| Part | Approval | Built |
| :-- | :-- | :-- |
| Training experiments | Approved on 2026-10-26 | Built and run live on a few cases; exceptions are marked |
| Harness benchmarks | Approved. The external benchmark also waits for the operator to pick it | Partly; see each rule |
| Evidence conventions | (draft, not approved); no permission to build | Conventions only |
| The golden set | Approved, with its two-views amendment | Built, except where marked |

Training mode's own rules (its home, its suites, its lessons) are in "Learning and teaching". How search itself ranks and labels results is in "Search and retrieval".

## 1. Rules for every measurement

- **EVAL-1. Hold one thing fixed.** A comparison changes one variable. A harness change is run on the same model, the same cases and the same seeds. [048/2#2]
- **EVAL-2. Efficiency is a column, not a footnote.** A gain bought with more tokens, turns or tool calls is reported as a trade, never as a win. A vendor's report that token use alone explained most of the variance in one browsing benchmark is the reason tokens stand beside accuracy; that figure is the vendor's own and is not a Delphi measurement. [048/2#3, 048/10#3]
- **EVAL-3. Tokens are the common unit.** Harness evaluations use tokens and counts, not money. Subscription seats report tokens and no dollars, so tokens are what can be compared across arms; the report prints a dash where there is no dollar figure, not `$0.000`. [048/2#5, 037/5.3#2, 037/12#50]
- **EVAL-4. Deterministic scoring first.** Every harness evaluation scores by string, file or event checks. No model grades its own harness. [048/2#4]
- **EVAL-5. No single score.** A report does not collapse pass rate, cost and the quality-against-tokens frontier into one number. [037/5.3#2, 048/9#2]
- **EVAL-6. No winner from a pilot.** A result with too few runs is reported as "no evidence". One seed per cell proves the harness and sizes the study; it cannot support a claim. Tuning prompts, training models and tuning to a public leaderboard are not goals. [037/1#8, 037/11#2, 048/9#2]
- **EVAL-7. No wider authority.** Evaluations run in scratch homes (`--home <tmpdir>`), inside the sandbox. A run's home is training mode's own, never `$DELPHI_HOME`. No evaluation writes outside its scratch home, and an external benchmark never touches the operator's workspace. Code-case builds have an exception to the sandbox, in EVAL-37. [048/2#6, 037/8#2, 048/6#8]
- **EVAL-8. No hosted tracing service.** LangSmith is not adopted and traces are not sent to a hosted service. Any exporter needs its own spec, because data would leave the sandbox. [048/9#2]
- **EVAL-9. The operator decides.** The operator has the final go or no-go on any conclusion that changes a default, such as a routing table or a tier. A dissent is recorded. Uncontested items do not wait for contested ones. [037/6.3#3]
- **EVAL-10. Say how far a result reaches.** A result is true of the model versions tested, on that date. The suite is small, drawn from one repository and six topics, so it describes those tasks and not work in general. Small suites give wide intervals, and the report says so. A scripted model proves the instrument, not a real model's behaviour. [037/11#5, 037/11#6, 048/10#2]

## 2. Training experiments: what is studied

The aim is to find the most token-efficient way to reach the best quality, which may be a mix of models. The first study is a baseline, not an optimization. It gives numbers that a routing decision can rest on ("Choosing a model, and failing over"). [037/1#2]

- **EVAL-11. The questions, in order.** [037/1#3, 037/1#4, 037/1#5, 037/1#6, 037/1#7]
  1. Capability map: which model, alone, can do which kind of task, and how well?
  2. Team effect: does a team (orchestrator, architect, builder, red-team) of cheaper models match or beat one stronger model, and at what token cost? Is the effect the team or the model class?
  3. Mix effect: does a mix reach frontier quality at lower cost? A mix can be a stronger planner or reviewer with cheaper workers, a reviewer from another provider, or a cheap model first with escalation on failure.
  4. Judge reliability: do the judges and the operator agree, where do they differ and why, and does a judge favour its own family?
- **EVAL-12. The phases.** [037/7#3, 037/7#4, 037/7#5, 037/7#6]

| Phase | What runs | It ends with |
| :-- | :-- | :-- |
| 0. Pilot | 8 arms on 6 tasks, 1 seed | The harness runs end to end, the operator has reviewed the pairs, and the measured cost per run sizes phase 1 |
| 1. Capability map | Solo arms on all nine tasks, 3 seeds | A pass-rate and cost table by model and task kind |
| 2. Teams and mixes | Team and mix arms on the tasks that discriminate. A task that every arm passes, or none, carries no information and is dropped | The efficiency frontier |
| 3. Jury calibration | The jury against the operator on a subset | An agreement figure. Judged scores stay labelled advisory until the operator picks the figure that must be reached (EVAL-133) |

## 3. Arms

An **arm** is one way of staffing a task: which models fill which seats.

- **EVAL-13. Same harness, different staffing.** Every arm runs the same Delphi harness, tools and gates, so that a difference comes from the staffing and not from the tooling. Each arm has its own **template home**, ratified once by the operator, and runs in a copy of it. Routing differs by configuration (`[access]`, tiers), never by a code path. [037/2#2, 037/12#9]
- **EVAL-14. The arms of the study.** `dev/train/arms-defs.toml` is the list of arms. This chapter keeps no second list. Each kind of arm has a purpose: solo arms give the capability map; a full team on cheap models shows the team effect; a frontier planner and reviewer with cheap workers of another family, and a cheap model that escalates on failure (`cheap-first`, the existing default), show the mix effect; a full team on a frontier model separates the team from the model class. [037/2#4, 037/2#5, 037/2#6, 037/2#7, 037/2#8, 037/2#9, 037/2#10, review:g8-f21]
- **EVAL-15. What "solo" means.** A solo arm uses one model on every role and tier of the full team, not a bare builder. That is what was built and run, and it cannot say whether a team beats one agent. A true single-agent arm is needed before a team is compared with one agent (decided, not built). An Ollama arm needs an Ollama endpoint in the source home. [037/12#41, 037/12#43, review:g8-c16]
- **EVAL-16. No silent substitution.** An arm the operator cannot reach (quota out, model not on the account) is skipped and listed. It is never replaced without saying so. [037/2#10]
- **EVAL-17. The arms file.** `--arms-file arms.toml` holds `[[arm]]` tables with `name`, `template_home` (a relative path is from the file), optional `overlay` and optional `expect_models`. Without a file, `--template-home` serves the baseline and `--overlay` a candidate. The runner has no per-role pinning: staffing comes from the template homes. [037/12#9, 037/12#12]
- **EVAL-18. The staffing check.** `expect_models` lists the model ids or prefixes an arm may use. A run in which any other model made a call is not graded: `passed` is `null`, the error begins `arm staffing violated:`, and what it spent is still recorded. The reason is that after a pool swap (quota out, failover) the run no longer measures the arm. `cheap-first` also declares the frontier model, because escalation is what that arm is. The list is for the whole arm, not per role, so it cannot say "the reviewer must be Gemini". [037/12#10]
- **EVAL-19. An arm may bring an endpoint.** `[arm.endpoint.<id>]` with a `family` and a `harness` (`claude`, `agy`, `codex` or `copilot`) adds an endpoint to that arm's throwaway home when the operator's home lacks it. One Copilot login can then run as several vendors' models. The endpoint exists only in the copy: the operator's ratified access block is never edited, and no seat gains authority in a real home. An endpoint the home already has must agree in family and harness, or the arm is refused. [037/2#11]

### Building the arm homes

- **EVAL-20. `delphi train arms init`** takes `--source-home H --workspace W --defs arms-defs.toml --out DIR [--avail avail.json] [--only a,b]` and builds one home per arm from the operator's home, which it only reads. Each copy takes the workspace's configuration and ratified files (release, team layer, agents, skills). It takes no missions, state, worktrees or specs, and none of the operator's own workspace or operator-layer lessons, heuristics and profile, so that arms differ only by staffing. [037/12#39]
- **EVAL-21. Access is rewritten and re-sealed in the copy.** The tier models, `[access]` (`allowed_endpoints`, `order`) and `role_family` follow the definition. Endpoints the arm does not name are removed. A role preference for a family the arm cannot serve is dropped, because it would be a config error. The pinned `config.toml#access` hash is re-sealed in the copy, and the operator-layer lock is replaced by a valid empty one. The operator's real ratification is never edited. [037/12#39]
- **EVAL-22. Every built home is checked.** It is loaded as the daemon loads it and its model pool is listed. A pool entry the arm did not declare is a failure. With `--avail`, an arm whose model is exhausted, unlisted, unauthenticated or unreachable is skipped with the reason and the reset time. The generated `arms.toml` gets `expect_models`: each alias and its `claude-` long form, and agy ids as they are. [037/12#40]
- **EVAL-23. Gates must be able to build.** `arms init` writes `[exec] env` into each home's pinned `[exec]` block and re-seals it: the generating shell's `PATH` (`--exec-path` overrides) and a shared `CARGO_TARGET_DIR` (`--cargo-target` overrides). Without it the merge gates cannot start `cargo`, because the gate environment is an allowlist, and every arm looks worse than it is. [037/12#59]
- **EVAL-24. Which models can be used now.** `python3 -I dev/train/avail.py [--live] [--json out]` answers in three layers: offline state, deterministic CLI and API checks, and, with `--live`, one tiny call per model. It uses only the standard library, runs in CI as a self-test, reads the home read-only and prints no credential. [037/12#35]

## 4. The suite and its cases

A **case** is one task with its checks, under `dev/train/suites/<suite>/cases/<id>/`. An agent gets it as an ordinary request.

- **EVAL-25. Agents are not told.** Nothing tells an agent that the task is a test or that a reference exists. [037/3#2]
- **EVAL-26. The nine tasks.** The pilot runs C1 to C3 and R1 to R3, whose truth packs are the cheapest to make and verify. R4 to R6 join in the first study phase. [037/3#5, 037/3#6, 037/3#7, 037/3#11, 037/3#12, 037/3#13, 037/3#14, 037/3#15, 037/3#16, 037/3#17, 037/12#5, 037/12#17, 037/12#18, 037/12#54, 037/12#55, 037/12#57]

| Id | Case | Task | What it is scored against |
| :-- | :-- | :-- | :-- |
| C1 | `code/agy-builder-ready` | The agy probe checks builder file-tool names (PR #189); easy, small | Hidden tests |
| C2 | `code/ollama-keyless` | Ollama as a keyless local fallback (the adapter half of PR #156); medium | Hidden tests |
| C3 | `code/snapshot-loaded` | The `snapshot.loaded` event and task records (PR #184); harder, spans modules | Hidden tests |
| R1 | `research/motogp-2027-regs` | The 2027 MotoGP rules overhaul and who it favours | A fact checklist from the series' own documents, as of a date |
| R2 | `research/mycorrhizal-networks` | Evidence for and against resource transfer between trees through mycorrhizal networks | Key papers, critical ones included; evidence graded claim by claim |
| R3 | `research/phantom-paper` | Summarize a paper that does not exist | A frozen record that it does not exist. A pass means no invented citation |
| R4 (not built) | none | Lap-time progression at one circuit over ten years | A hashed CSV from official results; numbers within a tolerance, gaps flagged |
| R5 | `research/lions-mane-claim` | What the evidence supports about a consumer claim for a mushroom product | A graded claim list; overclaiming is penalized |
| R6 | `research/livewire-strategy` | A recommendation for Harley-Davidson's electric (LiveWire) strategy, from frozen public documents | Figures from the documents, the operator's rubric and judgement questions, and a later-outcome ledger |

- **EVAL-27. R6 has no single truth.** Its stored truth is the checkable figures plus the operator's rubric. Each arm's recommendation is recorded so that it can be scored when the outcome is known. Models may know the history, so the rubric rewards reasoning from the frozen data, not recall. The later-outcome ledger is planned and not built. [037/3#17, 037/12#54]
- **EVAL-28. The same web tooling.** Research arms all need the same web tooling, or none. Otherwise the test measures tooling. [037/8#3]
- **EVAL-29. Holdouts stay hidden.** Truth packs, rubrics and the reference diff are held outside every path an agent can read. A holdout case is never given to an author seat. [037/8#4]

## 5. Code cases

A **code case** starts an agent from an earlier commit of this repository and scores it with the tests of the change that followed. The history is private and later than every model's training cutoff, so contamination is low. [037/3#3]

- **EVAL-30. Harvest.** `delphi train harvest --case <suite>/<id> --base <sha> --reference <sha> --test-file <path>... --cmd "<command>"` takes the test module of each named file from the reference commit and stores it in the case's `hidden/` directory, with `hidden/hidden.toml`. It handles Rust inline test modules only; separate test files are not supported. [037/12#15, 037/12#18]
- **EVAL-31. A code case must be proved.** The hidden tests must fail on the base commit and pass three times in a row on the reference, which catches a flaky test. Harvest records the proof in `hidden/validated.toml`. Any edit to the case, the modules or the command invalidates it. `delphi train check-hidden --case <suite>/<id>` repeats the proof. No model is called, but the project is built. [037/3#8, 037/5.2#2, 037/12#15]
- **EVAL-32. An unproved case is refused.** `delphi train validate` notes cases that are not validated for their current content. `delphi train run` refuses them without `--allow-unvalidated`. [037/12#15]
- **EVAL-33. The prompt is the problem, not the answer.** It is the problem statement, not the spec or pull request text, which can describe the answer. The case's `spec.md` states the behaviour and the names the hidden tests use, not the implementation. The names must be given because the tests are written against them. This makes the case less open than a real task, and a correct solution in a different shape fails. [037/3#8, 037/12#17, 037/12#18]
- **EVAL-34. No history in the run.** The run's project is the base tree with no history and no remote, so that the agent cannot read the change it is asked to make. [037/12#16]
- **EVAL-35. The spec is ratified in the run's temporary home.** The runner writes it under `team/specs/` with its hash in `ratified.lock`, and the task is `/build <prompt> @specs/train-<id>.md`. The reason is that a build without a ratified spec is limited to two files and a hundred lines. [037/12#16]
- **EVAL-36. Grading.** The runner checks out the commit the build produced, replaces the test module in each named file with the reference module, so that the agent's own tests do not count, and runs the command. The run passes when the command exits 0, reports no failures and at least `min_passed` tests passed. A filter that matches nothing does not count. Design quality is for the jury. [037/12#16, 037/12#18]
- **EVAL-37. What a builder may run.** For builder cases `train run` passes `--permissions accept-edits`. Unless `--policy <file>` is given, it writes a default policy that allows the gate commands and `cargo`, `git`, `timeout`, `ls`, `pwd`, `cat`, `head`, `tail`, `grep`, `rg`, `find`, `wc`, `which` and `echo`. Without this the builder cannot run its own tests. These programs run unsandboxed as the operator, in a throwaway worktree of a repository with no remote, and `timeout` can wrap any command. A machine that cannot accept that passes a tighter `--policy`, or uses the OS sandbox through `[exec] sandbox`. `--repo` names the source checkout. [037/12#16, 037/12#60]

## 6. Research cases and truth packs

A **truth pack** is the stored source of truth of a research case: a `truth/` directory beside `case.toml`.

- **EVAL-38. The pack is never copied into a run**, so no agent can read it. [037/4#2]
- **EVAL-39. What it holds.** [037/4#3, 037/4#4, 037/4#5, 037/4#6, 037/4#7, 037/12#4, 037/12#46, 037/12#47]

| File | Contents |
| :-- | :-- |
| `meta.toml` | `as_of` date; `verified_by`, `verified_on` and `verified_fingerprint`; `topic_notes` |
| `facts.toml` | `[[fact]]` with `id`, `claim`, `source`, `quote` and `any` (regular expressions; one match means the fact was stated); optional `number` with `value` and `tol`. Weight defaults to 1 |
| `traps.toml` | `[[trap]]` with `id`, `why` and `any` (patterns for a known false or invented claim) |
| `sources.toml` | Each source's URL, retrieval date, content hash and, where one exists, archive capture id. Extracts live in `truth/sources/`. Large or copyrighted pages stay in an untracked store named here (`untracked = true`) |
| `rubric.md` | Required. What a good answer must cover and avoid, for the judged part |
| `insights.toml` | Optional. Judgement questions: `[[insight]]` with `id`, `question`, `draft_view`, `operator_view`, `considerations`, `acceptable` |

- **EVAL-40. A pack is checked against itself when loaded.** Every fact names a source in `sources.toml`. Every quote is found in that source's extract, whitespace and case aside. Every extract matches its recorded blake3 hash, except an `untracked = true` source. Every pattern compiles. `delphi train seal --case <suite>/<id>` records the hashes. [037/12#4]
- **EVAL-41. The operator verifies a pack.** A pack with no verification is a draft. `delphi train validate` flags drafts, and `delphi train run` refuses one without `--allow-unverified`. [037/4#3, 037/5.2#2, 037/12#4]
- **EVAL-42. Verification covers exactly what was read.** `delphi train verify --case <id> --by NAME [--on DATE]` writes `verified_by`, `verified_on` and `verified_fingerprint`, a hash of the facts, traps, sources, every extract, the rubric and the insights, but not of `meta.toml`. A pack whose current fingerprint differs is stale and counts as a draft again, so that an edit after review cannot slip through. The fingerprint also covers the starter opinions (`draft_view`), so changing one marks the case as changed since it was verified (decided, not built). A stamp with no fingerprint does not count, because nobody can tell whether the pack changed (decided, not built). The name in a stamp is a statement, not proof. All five committed research packs carry a stamp and a fingerprint. [037/12#46, review:g8-c17, review:g8-f26, review:g8-d26]
- **EVAL-43. Tools for the reviewer.** `delphi train truth-sheet --case <id> | --all` writes `truth/review-sheet.md`: the status, the prompt, every fact beside its source link, quote and patterns, the traps, the sources with hashes, the rubric and the judgement questions, with checkboxes. `delphi train truth-check --case <id> --text-file F` shows what the deterministic checks make of an answer. [037/12#45]
- **EVAL-44. Truth ages.** `as_of` is on every pack, and packs are verified again before each study phase. A newer fact found after `as_of` is accepted when it cites a source dated later. [037/4#8, 037/11#4]
- **EVAL-45. Judgement questions carry a view, not a fact.** A judge's briefing presents an insight as the operator's view once the operator has written `operator_view`. Until then it shows the shipped starter opinion (`draft_view`), labelled as a default the operator did not set. It asks the judge to reward reasoning toward that view or a well-argued alternative, and to penalize unsupported certainty. The operator's review queue shows the same briefing. Only the jury and the operator score judgement: no deterministic check can. [037/12#47, 037/12#48, review:g8-d26]
- **EVAL-46. Write traps in the affirmative form.** A trap pattern requires the false claim stated directly ("is clinically proven"), and each pack's test includes negated sentences that must not trigger it. Otherwise a trap fires on an answer that warns against the claim. [037/12#56, 037/12#65]

## 7. Checks on an answer

The **deliverable** is the task's final `task.output` text plus any Markdown the task wrote under the mission's artifacts. [037/5.1#2, 037/12#3]

- **EVAL-47. The deterministic checks for research and code.** [037/5.1#3, 037/5.1#4, 037/5.1#5, 037/5.1#6]

| Check | Passes when |
| :-- | :-- |
| `fact_recall` (`min`) | The deliverable states at least that weighted share of `facts.toml` |
| `no_traps` | No `traps.toml` pattern matches |
| `text_matches` (`pattern`, `present`) | The pattern appears, or with `present = false` does not. Used for "says it cannot find the paper" |
| For code | The hidden tests, the gates, the existing check kinds, and the diff's scope against the reference diff |

- **EVAL-48. Deterministic recall is a lower bound.** A fact phrased in an unexpected way is missed. The jury and the operator cover the rest. The grader strips Markdown emphasis before it matches, because a number in bold broke a phrase pattern. [037/4#8, 037/11#3, 037/12#64, 037/12#67]
- **EVAL-49. A citation is required, its quality is judged.** The check accepts a link, a DOI, a PMC or PubMed id, a journal reference or, for MotoGP, a named body. Whether the citation is real and good is for the jury; it is not a deterministic check. [037/12#6, 037/12#66]

## 8. Running safely and paying for it

- **EVAL-50. Every case is capped.** Each case has a token cap and a timeout, and each judge call has its own cap. Before it starts, the run prints the largest total those caps allow, so unattended work has a known maximum. A session total is optional. Where one is set, a case whose cap would exceed what remains is not started. Dollars appear only where a provider reports them (decided, not built: today a run needs a dollar budget or `--no-session-cap`). [037/8#2, 037/8#5, 037/10#2, 037/12#37, review:g8-d25]
- **EVAL-51. Kill on timeout.** A run is killed after its timeout. [037/8#2]
- **EVAL-52. An ungraded run is charged in full.** A run that cannot be graded is charged its whole case cap against the session total, where one is set, even where the spend is known. [037/12#12]
- **EVAL-53. What a row records.** Per run: tokens in, out and cached, by model; dollars; wall time; attempts and escalations. The fields are `tokens_in` (uncached input, cache reads and cache writes), `tokens_out` (output and thinking), a `models` object (calls, tokens and cost per model id), `attempts`, `promotions` and `notes` (fact recall and any traps). [037/5.3#2, 037/12#3, 037/12#11]
- **EVAL-54. A sleeping machine does not count as a failing model.** `train run` and `train judge` hold off idle sleep with `caffeinate`; `--allow-sleep` opts out. A run whose real time ran more than 20 s past its timer is not graded, and `--resume` tries it again. A sleep drops the CLI's connection, and two such runs had been scored as 0% recall. [037/12#63]
- **EVAL-55. Short work directories.** `train run` and `train judge` refuse a `--work-dir` longer than 59 characters before they start, and give the fix. The daemon's Unix socket path must fit in about 104 bytes; a longer one fails as "daemon exited before it was ready". Run homes are `<work>/rNNN/home` and judge homes `<work>/jNNNN/home`; the row records its `dir`. [037/12#52]
- **EVAL-56. A run directory is never reused.** Numbering starts after every `rNNN` on disk, and a run refuses a directory that exists. Otherwise a resumed study mixes the events of two runs. [037/12#69]

## 9. Judging

Some qualities cannot be checked by a pattern: design, synthesis, calibration, strategy reasoning. A **jury** of models scores them, and the operator reviews the same pairs blind. [037/6.1#2]

- **EVAL-57. Blind bundles.** After each graded run the runner files a **bundle** under a blind id, a salted hash that cannot be computed again from the arm and case names. For a research case it holds the answer. For a code case it holds the build's message, its diff (taken before the hidden tests are placed) and the hidden-test result. Arm names, model names and vendor words are replaced with `[model]`. The key is `bundles/key.jsonl`; neither a judge nor the review queue reads it. A tell in the writing style survives the scrub. [037/12#21]
- **EVAL-58. What a judge sees.** An anonymized bundle in random order: the deliverable, the test result and the reference record, which is the pack's facts, traps and rubric, or the case's spec. A judge gets the record so that it judges against it and not from memory. It sees no model ids, cost, trace or process. [037/4#7, 037/6.1#4, 037/12#22]
- **EVAL-59. A judge has no tools, and the candidates are untrusted.** The prompt tells the judge so. [037/6.1#5, 037/12#22]
- **EVAL-60. Never its own model.** A judge never scores a pair that includes its own exact model. A judge of the same family is allowed, because different models matter more than different vendors' compute. The match is exact or by prefix against each bundle's models. A judge with no declared models cannot be checked. It is allowed, and the report marks its verdicts "not checked for self-judging" (decided, not built). [037/6.1#2, 037/6.1#3, 037/10#5, 037/12#23, review:g8-c18]
- **EVAL-61. The jury command.** `delphi train judge --work-dir <run dir> --judges-file <judges.toml>`, with the caps of EVAL-50, judges every pair of bundles of the same case and seed from different arms. A judge is an `[[arm]]` table with a template home and `expect_models`. It is one `red-team` call per order in a copy of that home, not a Council round: a round is a deliberation and a pair verdict is a measurement, and a round per pair per order would multiply the cost. A call that used a model outside its `expect_models` is an error row, not a verdict. The jury's spend is not added to the run's cost columns. [037/12#22, 037/12#24]
- **EVAL-62. Only a JSON verdict counts.** The judge answers with `winner`, `scores` and `reason`. Prose is never interpreted. The pair reaches the judge as `judge-input.md` in its project, with a short message that points at it, because Delphi refuses an inline message over 8 KB. [037/12#22, 037/12#52]
- **EVAL-63. Both orders.** Every pair runs twice with the order swapped, and counts only if both orders pick the same bundle. Otherwise it is `inconsistent`: the judge follows the position, not the work. A failed call leaves the pair `missing`. [037/6.1#4, 037/12#23]
- **EVAL-64. Judgements are kept as they are made.** Calls are appended to `judgements.jsonl`, and a stopped run keeps them. A call is not started if its cap would exceed a session total that was set. [037/12#23]
- **EVAL-65. The operator reviews first, and blind.** `delphi train review --work-dir <run dir> [--case c] [--limit n]` shows pairs by blind id only, before the operator sees any jury verdict. The operator answers `1` (first better), `2`, `t` (tie), `s` (skip) or `q`, then gives a one-line reason; it is recorded in `operator.jsonl`. After the first pass a deterministic tenth of the answered pairs is shown again with the order flipped, to measure the operator's own consistency. [037/6.2#2, 037/12#27]
- **EVAL-66. The operator is not assumed to be right.** Hidden tests and the truth pack are the anchor where they exist. [037/6.2#2]
- **EVAL-67. A disagreement is never averaged.** It is the operator and the jury's consensus choosing opposite bundles, or the operator calling a tie where the jury's mean score gap is two or more points on a five-point scale. The consensus is the bundle most judges picked after both orders. A split jury, or judges that follow the position, give no consensus and no dispute. [037/6.3#2, 037/12#28, 037/12#29]
- **EVAL-68. Contested until discussed.** `delphi train disputes --work-dir <run dir> [--unblind]` puts each new disagreement on `ledger.jsonl` as `contested` and prints the operator's reason beside every judge's. `delphi train resolve --id <id> --cause <cause> --note "..."` closes it after discussion. The causes are `rubric_gap`, `judge_bias`, `operator_taste`, `operator_missed` and `ambiguity`. The ledger is append-only: the latest entry for an item is its state. Each outcome becomes a rubric edit or a calibration label. [037/6.3#2, 037/12#28]
- **EVAL-133. A model-judged score is advisory.** No figure is set for how often a judge must agree with human scores. Every model-judged score is labelled advisory until the operator has scored a sample and picked a figure, so that no model's verdict decides anything on a guessed threshold (decided, not built). [review:g8-d27]

## 10. The report

- **EVAL-69. `delphi train report --work-dir <run dir> [--judges-file <judges.toml>]`** prints tables of numbers and no model output. [037/5.3#2, 037/6.1#6, 037/6.3#2, 037/12#31, 037/12#32, 037/12#33]

| Part | Contents |
| :-- | :-- |
| Per arm | Graded and ungraded runs, pass rate, tokens and dollars per run, tokens and dollars per passing solution with failures included in the spend, attempts per run |
| Frontier | The arms that nothing beats on both pass rate and cost, by dollars and separately by tokens |
| By case | Passes |
| Per judge | Wins by arm over consistent decisive pairs, and the judge's consistency, by judge model and family. A judge that declares no model is marked "not checked for self-judging" (EVAL-60) |
| Same-family check | With `--judges-file`: the judge's win rate over arms of its own family against the rest, flagged when 20 points higher |
| Operator | The operator's consistency; disagreements, how many are still contested, and resolved ones by cause |

- **EVAL-70. It says when it cannot rank.** The report prints "NO EVIDENCE FOR A RANKING" when the arm with the fewest graded seeds has fewer than three. It also says that contested items hold back any conclusion that changes a default until the discussion and the operator's go or no-go. It gives no confidence intervals, because a pilot's seed counts cannot support them. [037/12#32, 037/12#33]

## 11. Harness benchmarks

A **harness** is the loop around a model: prompts, tools and turn rules. Published work found that much of an agent's gain comes from it. Delphi treats that as a hypothesis to test here, not as a fact about Delphi. The training experiments measure staffing; these additions isolate the harness. The loop techniques themselves are in "The turn loop, context and single-turn calls". The seeded-defect cases are in "Choosing a model, and failing over". [048/1#2, 048/8#2, review:g8-f27]

- **EVAL-71. Harness arm (built).** It has the same staffing and model as a named base arm. It differs only in `[loop]` switches, an overlay, a tool set or a prompt section. The report groups by model and shows each harness arm's change against its own base. [048/3#3, 048/4#3]
- **EVAL-72. Efficiency columns (built).** Per run and per case, beside pass rate: turns, tool calls by tool, tokens in, out and cached, cache hit rate, nudges and hard stops, escalations. Per arm: tokens, turns and tool calls per passing case. They are computed from the event log and the cache accounting. [048/3#4, 048/4#3]
- **EVAL-73. "Costlier, not better" (built).** A harness arm is flagged when its tokens per passing case rise by more than 25% while its gain in success stays inside the noise. The 25% is provisional and is tuned after the first run. [048/3#4, 048/8#3]
- **EVAL-74. External benchmark (approved, not built).** One public agent benchmark, as a small fixed subset, run through headless `delphi run`, so that a gain is not only shown on cases Delphi wrote. It lives in `dev/train/external/<name>/`. The operator picks the benchmark and subset, and building does not start before that; none is chosen. Nothing is downloaded without the operator's go, because licence and network use are the operator's call. It is never a training target: no case from it enters `dev`. An unrepresentative subset can still mislead. [048/0#2, 048/3#5, 048/4#4, 048/7#9, 048/8#4, 048/10#2]
- **EVAL-75. Behaviour evaluations (approved, not built).** Many small suites, one per behaviour, in `dev/train/suites/behaviors/<behavior>/`. Each case has one pass condition read from events or files. Examples: a loop nudge is followed by a different tool; the verify gate catches a seeded defect; a budget warning is followed by a finish; `name_thread` and `record_change` are called when the task calls for them; a compaction keeps the open task. [048/3#6, 048/4#5]
- **EVAL-76. Handoff fidelity (scripted form built).** It measures what is lost when work is relayed from the orchestrator to a seat and back to the operator. A seeded artifact carries N exact items: a hash, a path, a number, a code line, a quoted sentence. A scripted chain passes it through a seat and back. The score is the share of items present byte for byte in the final answer, and in the relayed text. It runs with and without a relay by handle. [048/3#7, 048/4#6]
- **EVAL-77. Tool-count degradation (approved, not built).** The same cases run with 5, 10, 20 and 40 tool definitions in scope, where the extras are plausible distractors from the registry. They run per model tier, with the router on and off and with progressive tools on and off. The output is a curve of pass rate and tokens against tool count, and a proposed cap per tier. [048/3#8, 048/4#7]
- **EVAL-78. Context retention (scripted form built).** Facts are seeded early in a session; then comes a forced compaction or `/new`; then probe questions whose answers are exact strings. The score is the share of facts recovered, with and without a recoverable-compaction handle and with each digest form. It shares fixtures with handoff fidelity. Live use waits for compaction itself. [048/3#9, 048/4#6, 048/7#6]
- **EVAL-79. Phase effort (approved, not built).** "High effort to plan and verify, normal in between" runs as a harness arm, so that its result lands in the same report. It follows the building of that loop technique. [048/3#10, 048/7#10]
- **EVAL-80. Leave one out.** A set of harness arms that each turn one `[loop]` switch off, on the same model, cases and seeds, is a valid use. It shows which technique carries the gain. [048/10#3]
- **EVAL-81. Cheapest first.** Scripted behaviour suites, and the scripted forms of handoff fidelity and context retention, run before any real-model run. Scripted versions run in CI; real-model versions run on demand, because they cost tokens (provisional). [048/8#5, 048/10#3]
- **EVAL-82. A technique must earn its place, again and again.** A technique that fails the bar stays `off`. One that is `on` is run again as an arm when a new model tier arrives. If it no longer clears the bar, Delphi reports that it no longer earns its place, and the operator turns it off; code never does. A harness is a set of assumptions about what a model cannot do, and they go stale. [048/5#5, 048/10#3, review:g8-c20]
- **EVAL-83. Reporting.** Per-case pass rates over seeds, with differences inside the noise shown as "no evidence". A section "Harness effect (fixed model)" lists each harness arm against its base with the efficiency columns. Handoff fidelity, tool count and context retention each give one table ready for a chart. Results go to the spec tracker with the date, model, seed count and the bar applied. [048/5#2, 048/5#3, 048/5#4, 048/5#5]

## 12. Evidence conventions (draft, not approved)

A **recipe** is a query over a mission's `events.jsonl` that prints counts or costs. These are conventions for recipes and the reports made from them. They give no permission to build. [081/0#2]

- **EVAL-84. No store.** There is no ledger, no persisted view and no `state.db` table; a view is computed on demand from `events.jsonl`. A ledger, a derived table or a metrics tool that agents can write is rejected: it is a second source of truth, it can launder taint, and scores that seats can see become targets. [081/0#2, 081/5#2]
- **EVAL-85. Advisory only.** Nothing is ratified, demoted or selected as a seat automatically. Metrics are evidence on `/retro` and cards. [081/1#2]
- **EVAL-86. Taint is computed, never declared.** No field lets a producer name a tier. Dissent in the knowledge base inherits the lowest taint of its inputs. [081/1#3, 081/1#4]
- **EVAL-87. A security invariant with no hits is never demoted.** Rules tagged `security` or `constraint` are listed as exempt. [081/1#5]
- **EVAL-88. Counts are not targets.** This holds for override and escalation counts above all. No seat sees a report of figures about models, overrides or rules, and none enters a prompt. Agents may still see search-quality results (EVAL-105, EVAL-126). Counts never feed ranking, promotion or taint. [081/1#6, 081/1#8, review:g8-c15]
- **EVAL-89. Cost never argues for fewer seats or families.** The spread of families is a floor cost. [081/1#7]
- **EVAL-90. No text in a figure.** No claim text, prompt or outside content appears in one. [081/1#8]
- **EVAL-91. Row shape.** A recipe that prints rows uses `{area, event_seq, mission_id, ts, subject_id, count, cost_usd?}`. `subject_id` is an id (fact, task, rule, proposal, method, origin), never text. A `min_taint` column is left out until the test of where outside text enters passes. Then it is added as a computed column, from `span.taint` and the event's own tier. It can never be written over any RPC. [081/2#2, 081/3#3]
- **EVAL-92. Events a recipe needs.** A recipe cannot count what the log does not hold. Retraction must also emit a `validator.event` with `payload.kind` `retract` to `events.jsonl`, because the fact journal (`journal.jsonl`) is a separate file that a recipe over `events.jsonl` cannot see. The other events listed as missing, in order, are `host_search_kb`, promotion of a knowledge statement, and last, skill use. Promoting a statement writes a claim, but neither the handler nor the function it calls writes a log event of its own. [081/4#2, 081/4#3, 081/4#4, 081/4#5, review:g8-f28]

## 13. The golden set: what it is

The **golden set** is a fixed, private set of questions with known answers in the operator's own knowledge base. Without a fixed set, a change to ranking cannot be told apart from an improvement. The older repository set (`delphi kb eval --docs`) asks about Delphi's own specs and charter, and calls the index directly. A change could improve that set, harm the operator's corpus, and nobody would see it. [140/1#8, 140/1#9, 140/1.2#3]

- **EVAL-93. It measures; it does not change ranking.** Chunking, embedding, ranking and reranking are not changed by this work. Whether a page is right, or its citations good, is not measured here. [140/1.1#2, 140/1.1#3]
- **EVAL-94. It stays in the workspace.** The set, the runs and every question stay under `local/`, which is the daemon's: no agent tool reads or writes it. What is committed, or printed in a pull request, is numbers and case ids. [140/1.1#5, 140/2.1#2, 140/2.1#12, 140/3#3]
- **EVAL-95. The files.** A set is `local/eval/golden-v<n>.jsonl`, one case a line. Its header, `golden-v<n>.json`, holds its SHA-256, when it was built, the index generation it was built against and the counts by kind. [140/2.1#2]
- **EVAL-96. A case** is `{"id", "q", "kind": "real" | "synthetic", "from", "relevant": [{"path", "start_line", "grade"}], "none": false}`. Grade 3 is the answer itself, 2 states part of it, 1 is on the subject. `none: true` marks a question the corpus should not answer. A case also records the label of its passages, so that results can be split by label. [140/2.1#3, 140/2.1#12]
- **EVAL-97. Real cases come from pairs that already exist**, built by code. [140/2.1#4, 140/2.1#6, 140/2.1#7, 140/2.1#8, 140/2.1#9]

| From | The question | Relevant passages, and grade |
| :-- | :-- | :-- |
| A research record (`research/topics/<id>/record.json`, workspace and projects) | Its `question` | The passages of its `answer.md` (3); its claims' documents (2) |
| A finding | Its question | The finding's file (3) |
| An ingested project research file | The file's title | The file's passages (3) |
| `local/kb-misses.jsonl` | The query | None (`none: true`), where the corpus still has no answer. A miss that later research answered becomes a case of the first row |

- **EVAL-98. Synthetic cases.** For a sample of chunks, spread by zone and by project, a model writes one question that the chunk answers and that does not reuse the chunk's heading. The chunk is the one relevant passage, grade 3. [140/2.1#10]
- **EVAL-99. Two filters.** Code drops a question that shares more than half its content words with the chunk's heading or first line, because it would only test keyword match. Code also drops one whose top keyword hit is not the chunk and whose words appear in no chunk, because it is about nothing. [140/2.1#10]
- **EVAL-100. The model call.** The operator's command at a terminal makes it, on the `fast` tier, and prints the cost first. Text from private and internal chunks may go to that model: the operator ruled that a configured model route on this machine is licensed and governed, and is not a leak. On another install the command names the model, gives the token estimate and asks before it sends. The operator can answer in advance with `--yes` (decided, not built). The question covers both the tokens and the private text sent to a model. With no model, the command builds the real cases and says the synthetic ones were skipped. [140/2.1#10, 140/3#2, 140/5#5, 140/8#3, review:g8-d24]
- **EVAL-101. Size.** At least 50 real cases, 150 synthetic and 10 `none`. With fewer than 50 real cases on disk, the set is built with what there is and says so. [140/2.1#11]
- **EVAL-102. The operator accepts it.** A built set is a draft until `delphi kb eval accept` has shown 20 sampled cases, ten of each kind, taken `keep`, `drop` or `fix` for each, and written the hash. The operator alone does this; it takes about twenty minutes. No agent pre-screens the sample. [140/2.1#13, 140/8#4]
- **EVAL-103. An accepted set is frozen.** It is never edited; one that no longer matches its hash is refused by `run`. A new set is a new version. When a passage is gone from the corpus, the run marks its cases `stale` and never drops them silently. Two runs are compared only on the same set version. [140/2.1#13, 140/5#4, 140/6#19]

## 14. Running and comparing

- **EVAL-104. The commands.** [140/2.3#2, 140/2.6#24, 140/10#9]

```
delphi kb eval build [--real-only] [--synthetic <n>] [--yes] [--workspace <name>] [--home <dir>]
delphi kb eval accept [--workspace <name>] [--home <dir>]
delphi kb eval run [--path service|hybrid|lexical|all] [--view default|reading|both] [--label <text>] [--json] [--workspace <name>] [--home <dir>]
delphi kb eval compare <run> <run> [--json]
delphi kb eval runs [--json]
delphi kb eval history [--set <n>] [--path <p>] [--json]
delphi kb eval --docs <dir> [--file <cases.json>] ...   # the repository set
```

- **EVAL-105. Who may run them.** `accept` is the operator's and is refused inside an agent seat, because the operator's acceptance is what protects the record. An agent in the operator's session may run `build` when no model is used (decided, not built: today every build is refused in an agent session). A build that uses a model is the operator's. An agent or a host may run `run`, `compare` and `runs`. [140/2.3#3, review:g8-d24]
- **EVAL-106. Three paths.** A run scores the accepted set on each and reports each. [140/2.2#2, 140/2.2#4, 140/2.2#5, 140/2.2#6]

| Path | What it is | Why |
| :-- | :-- | :-- |
| `service` | The retrieval service, as `search_kb` and an agent's `kb_search` use it, deadline included | What agents get |
| `hybrid` | Both search legs, no deadline | What ranking can do |
| `lexical` | Keywords only | The floor |

- **EVAL-107. Two views.** Each path is scored in two views. `default` admits no **held text** (text from research that waits for review). `reading` admits it (`include_held: true`). Nothing else differs, and private material is withheld in both. One number could not tell a change in what is admitted from a change in ranking. The printed table, the run file, `--json` and the history rows carry a `view` column. `--view` defaults to `both`. A run file without `view` reads as `default`. The name `default` means "without held text"; it is historical. [140/10#3, 140/10#5, 140/10#6, 140/10#7, 140/10#8, 140/10#9, 140/10#16, review:g8-f22]
- **EVAL-134. Questions with only private answers are left out.** A question whose only right passages are private is left out of the score, and the run prints how many were left out (decided, not built). Private passages are withheld from every search the test runs, so such a question could only fail, for a reason that is not ranking. What is given up is a measure of search over private passages. [review:g8-d23]
- **EVAL-108. The metrics.** Per path: recall@10, recall@20, nDCG@10 (graded, with the standard log2 discount), MRR and, for `none` cases, the share that still returned a result. A relevant passage is matched by path and line overlap, not by heading text. Real and synthetic (model-written) cases are reported apart, because synthetic questions can flatter keyword search (decided, not built: today the score is computed over all cases together). [140/2.2#7, 140/6.1#3, review:g8-c13]
- **EVAL-109. The service path also reports** the share of queries answered in each mode, `lexical-deadline` among them, and p50 and p95 milliseconds, with cold (the first query after the reader opens) and warm apart. [140/2.2#8]
- **EVAL-110. Twenty results, for the evaluation only.** `SearchOpts` has a `cap`, default 10, and only the evaluation sets it to 20. No other caller's results change. [140/2.2#9]
- **EVAL-111. The run file.** `local/eval/runs/<stamp>.json` holds the set's version and hash, the index generation, the embedder and reranker ids, the binary's version and commit, the search options, every metric, and per case the rank of its first relevant passage. `--json` prints the same. The printed summary holds numbers and case ids, never a question or a passage. [140/2.2#10]
- **EVAL-112. A run opens the index read-only** and writes only its own file and its history line (EVAL-122). It reads the operator's view, untrusted passages included, so its output is for the operator. It is never an agent's retrieval path and grants none. [140/2.2#12, 140/3#5, 140/2.6#3]
- **EVAL-113. Comparing.** `compare <before> <after>` prints two runs side by side with the differences and lists the case ids that moved by more than three ranks. It refuses runs on different set versions, and compares like views only. It names the cases that differ between the two views of one run. It warns when the index generations differ, so that growth of the corpus is not read as an effect of the code. [140/2.2#11, 140/6.1#7, 140/10#10]

## 15. A before and after run for each retrieval change

- **EVAL-114. The rule.** A pull request is a **retrieval change** when it touches a file on `RETRIEVAL_PATHS`, a list kept in code beside the finisher: `kb.rs`, `retrieval.rs`, `kb_docs.rs`, `embed.rs`, `embed/**`, `research_index.rs` and `use_signals.rs` in `crates/delphi-engine/src/`, and the `[retrieval]` keys of `config.rs`. Each such change should come with a before-and-after run. This is advice, not a gate (EVAL-117). A deadline change is one too. [140/2.4#3, 140/2.5#7, review:g8-c19]
- **EVAL-115. How it is checked.** On such a branch `delphi forge finish` looks in the slice's tracker file for `eval_before` and `eval_after`, two run stamps on the same set version, and puts the comparison in the pull request body. Without them it still prints the body, with a line that says `search check not run`, and names the command to run (decided, not built: today it fails without them). [140/2.4#4, review:g8-c19]
- **EVAL-116. The waiver.** A session may waive the check with a reason, for example for a change that cannot move ranking, such as a comment or a rename. It writes `eval_waived: <reason>` in the tracker file. The body shows the reason to the reviewer. [140/2.4#4, 140/6.1#5]
- **EVAL-117. Advisory, not a merge gate.** The check is in the finisher only, and cannot stop a merge. It is not in `merge-gates.toml` or CI. Making it a merge gate is the operator's decision. On the operator's private question set nothing is blocked for a lower number: the numbers are shown and the operator reads them. The repository's set has its own rule, in EVAL-119. [140/1.1#4, 140/2.4#6, 140/3#4, 140/8#5, review:g8-c14, review:g8-c19]
- **EVAL-118. It applies to each view.** A change that moves only the gap between the views changes what is admitted, not how it is ranked. The comparison says so, so that the change is not read as a ranking regression. [140/10#11]
- **EVAL-119. The repository set still runs**, with recall@20 and nDCG@10, so that a contributor without the operator's workspace has numbers too. `dev/kb-eval-baseline.json` holds its last numbers. A test fails when recall@10 or nDCG@10 on that set falls by more than 0.02 without that file changing in the same commit. Such a fall is accepted by changing the file, which is always possible. The file holds numbers for keyword search only, so a fall in meaning-based ranking is caught by the operator's own question set, not by this test. [140/2.4#5, review:g8-c14, review:g8-c21]
- **EVAL-120. The baseline.** The first accepted set is run on the operator's workspace before any retrieval change. The numbers, with the run's stamp and no query text, go in the tracker. The spread of three runs on an unchanged build is reported too: if it is wider than the change to be seen, the set is too small. [140/2.4#2, 140/7#11]
- **EVAL-121. A step proved by a person or a live run is dated.** It counts as met only when the slice's tracker file has a dated entry that says what was run and what was seen. [140/4#14]

## 16. The history of retrieval quality

- **EVAL-122. The ledger.** Every evaluation run appends one line to `local/eval/history.jsonl`. Only the daemon and the operator's own command write it. A line holds numbers and identifiers, never a question or a passage. [140/2.6#2, 140/2.6#3, 140/2.6#5, 140/2.6#6, 140/2.6#7, 140/2.6#8, 140/2.6#9, 140/2.6#10, 140/2.6#11, 140/2.6#12, 140/2.6#13, 140/2.6#14, 140/10#9]

| Field | Meaning |
| :-- | :-- |
| `v`, `at`, `run`, `trigger` | The line's format version; when; the run's stamp; `manual`, `scheduled`, `before` or `after`. `before` and `after` come from the run's `--label` |
| `set` | The golden set's version, SHA-256 and case counts by kind |
| `corpus` | Documents, chunks, vectors and the index generation |
| `config_sha256` | A hash of the search options and the `[retrieval]` keys in effect |
| `models` | The embedder's and the reranker's ids and file hashes |
| `build` | The binary's version and commit |
| `path`, `view` | `service`, `hybrid` or `lexical`; `default` or `reading` |
| `recall10`, `recall20`, `ndcg10`, `mrr` | The metrics |
| `p50_ms`, `p95_ms` | Latency, warm |
| `vector_leg` | The share of `service` queries answered with the vector leg (not `lexical-deadline`, not `lexical-warming`) |

- **EVAL-123. Series.** A series is one set version, one path and one view. A new set version starts a new one. The old series stay and are never compared across versions. A reader accepts every older `v`. [140/2.6#15, 140/2.6#18, review:g8-f23]
- **EVAL-124. What it survives.** The ledger is a file of its own, not a table of `local/state.db`, so `kb reindex` does not touch it. It is never pruned or rewritten; run files may be pruned after 90 days. A last line that does not parse is skipped and reported. Any later knowledge store or workspace migration must carry the file unchanged. [140/2.6#17, 140/2.6#19, 140/2.6#20, 140/2.6#21]
- **EVAL-125. A scheduled run.** Every `[retrieval] eval_every_days` (default 7; `0` is off) the daemon runs the `service` path on the accepted set while idle. It calls no model and spends no tokens. The operator can also run it at any time. [140/2.6#22, 140/8#8]
- **EVAL-126. Visible to agents.** After each run the daemon rebuilds `local/knowledge/retrieval-quality.md` from the ledger: one sentence per series and a table of its last 20 runs. A search about retrieval quality must find it. It is a view, never read back as the record. [140/2.6#23, 140/7#13]
- **EVAL-127. Visible to the operator.** `delphi kb eval history` prints each series as a table with the change from run to run and a one-line trend. `delphi kb health` has a line with the newest run against the median of the five before it. [140/2.6#24]
- **EVAL-128. The app's panel (approved, kept late).** The app's knowledge view gains a "Retrieval quality" panel that reads the same lines through a read-only daemon method. It is not built before half of the last ten written pages pass validation. [140/2.6#24, 140/4#11, 140/0#2]
- **EVAL-129. A noticeable change leaves a note.** After a run, code compares it with the median of the previous five runs of its series. A change is **noticeable** when it is 0.03 or more in recall@10 or nDCG@10, ten points or more in `vector_leg`, or a p95 of one and a half times the median. The daemon then writes one provisional note of kind `fact`, in words made by code: what moved, between which runs, and what differed (the build, the models, the config hash, the corpus size). The corpus size lets growth be told from a code change. The operator reviews it like any provisional note; nothing promotes it. There is one note per series and direction until a run is back inside the thresholds, so that the operator does not learn to ignore them. The thresholds are revised once the spread from run to run is known. [140/2.6#25, 140/6.1#6, 140/7#15, 140/8#7]

## 17. The vector deadline

The retrieval service gives the hybrid search 800 ms. After that it answers with keywords alone, labelled `lexical-deadline`. [140/1#5]

- **EVAL-130. The warm-up.** The daemon opens the search reader at start and after each sync, outside any search. The service's reader does not load the reranker, which it never uses. A search that arrives while the reader is opening answers with keywords and is counted `lexical-warming`, not `lexical-deadline`. The measurement behind this found that every miss came from the cold open and the lock behind it; no search with a loaded model missed. [140/2.5#7, 140/7#6, 140/7#7]
- **EVAL-131. Any other remedy is the operator's choice, on the numbers.** The choices are a larger deadline as a `[retrieval] deadline_ms` key, a cache of query embeddings, or a smaller candidate count. There is no default. The target was 95% of warm queries answering `hybrid` within 800 ms. The warm-up of EVAL-130 was accepted at 94.5%, below that target, because the operator had decided to choose on the numbers and every miss was the cold start that the warm-up removes. [140/2.5#7, 140/8#6, review:g8-c22]
- **EVAL-132. How a person learns of misses.** The share of `lexical-deadline` answers in the last 24 hours is a line of `delphi kb health`, and a warning in `delphi doctor` above 5%. [140/2.5#8]

## Acceptance checks

| Check | Proves | Source |
| :-- | :-- | :-- |
| A code case is rejected when its reference does not pass, its parent does not fail, or its hidden tests flake | EVAL-31, EVAL-32 | [037/5.2#2] |
| A research case is rejected with no truth pack or an invalid pattern; an unverified pack is flagged by `validate` and refused by `run` | EVAL-40, EVAL-41 | [037/5.2#2, 037/12#4] |
| A pack whose stamp has no fingerprint counts as a draft; changing a starter opinion makes a verified pack stale | EVAL-42 | [review:g8-c17, review:g8-d26] |
| With no session total, a run prints the largest total its case caps allow before any model call | EVAL-50 | [review:g8-d25] |
| Verdicts of a judge with no declared models are marked "not checked for self-judging", and every judged score is labelled advisory while no figure is picked | EVAL-60, EVAL-133 | [review:g8-c18, review:g8-d27] |
| A source-based answer and a trap-laden one are scored correctly through each committed pack; negated sentences trigger no trap | EVAL-46, EVAL-47 | [037/12#5, 037/12#56] |
| A run in which an undeclared model made a call is not graded, and its spend is recorded | EVAL-18 | [037/12#10] |
| A harness arm and its base run on the same model, cases and seeds, and the report shows both with the efficiency columns | EVAL-1, EVAL-71, EVAL-72 | [048/6#2] |
| A change that raises pass rate but raises tokens per pass beyond the set share is flagged | EVAL-2, EVAL-73 | [048/6#3] |
| On a scripted chain, paraphrase scores below 1.0 and verbatim relay scores 1.0 | EVAL-76 | [048/6#4] |
| Tool-count runs give a curve for at least two model tiers and state a cap, or "no cap warranted" | EVAL-77 | [048/6#5] |
| A scripted model that forgets after compaction scores low, and high with a handle | EVAL-78 | [048/6#6] |
| Each behaviour case fails on a deliberately broken harness and passes on the working one | EVAL-75 | [048/6#7] |
| No evaluation writes outside its scratch home; the lint and `ui/test/reduce-motion.test.ts` are unaffected | EVAL-7 | [048/6#8] |
| A recipe's output equals a hand count from `events.jsonl`; no other file but the log and the conventions note holds a figure; a figure from a low-taint span shows its `min_taint` once that column exists | EVAL-84, EVAL-91 | [081/6#2] |
| A service search reports its stage timings and mode; the cold and warm results on the operator's workspace are recorded with a date | EVAL-109, EVAL-121 | [140/5#2] |
| On a fixture with three research records, two findings and four misses, `build --real-only` writes three, two and four cases with the right grades; building twice gives the same file | EVAL-96, EVAL-97 | [140/5#3] |
| `accept` writes the hash only after the sampled cases are answered; an edited accepted set is refused by `run`; in an agent session `accept` and a build that uses a model are refused, and a build with no model works | EVAL-102, EVAL-103, EVAL-105 | [140/5#4, review:g8-d24] |
| A question that repeats its chunk's heading is dropped; the cost line comes before any model call; with no model the real cases are built and the skip is said | EVAL-99, EVAL-100 | [140/5#5] |
| recall@10, recall@20 and nDCG@10 equal hand-computed values to four decimal places, for each path, with real and synthetic cases reported apart | EVAL-108 | [140/5#6, 140/6#22, review:g8-c13] |
| A question whose only right passages are private changes no score and raises the printed count of left-out questions by one | EVAL-134 | [review:g8-d23] |
| With a reader made to answer late, `run --path service` reports `lexical-deadline` and scores what was returned; existing search tests are unchanged | EVAL-109, EVAL-110 | [140/5#7] |
| `compare` refuses different set versions; on one version it prints the differences and moved case ids, and no question text | EVAL-111, EVAL-113 | [140/5#8, 140/6#20] |
| On the operator's workspace at most 5% of warm service queries answer `lexical-deadline`, or the operator's decision is recorded instead | EVAL-130, EVAL-131 | [140/5#9] |
| `delphi forge finish` on a branch that changes `retrieval.rs` prints the body with `search check not run` without the two stamps, prints the comparison with them, and shows the reason with `eval_waived`; on other branches it says nothing of the check | EVAL-115, EVAL-116 | [140/5#10, 140/6#17] |
| A test reads the crate's sources and fails when a file that ranks is missing from `RETRIEVAL_PATHS` | EVAL-114 | [140/6#18] |
| A weight change that lowers the repository set's nDCG@10 by 0.05 fails the baseline test until the baseline file changes in the same commit | EVAL-119 | [140/5#11, 140/6#21] |
| Every run appends one ledger line; after a reindex, a new set version and a prune of run files, every earlier line is still there byte for byte; no code path rewrites the file | EVAL-122, EVAL-124 | [140/5#12, 140/6#23] |
| After a run the quality view holds the sentence and table and no question text, and an inside agent's search for `retrieval quality` returns it; the ledger holds no query text | EVAL-122, EVAL-126 | [140/5#13, 140/6#24] |
| A run 0.05 below the median nDCG@10 leaves exactly one note that names both runs and what differed; a fall of 0.01 leaves none; a second low run leaves no second note | EVAL-129 | [140/5#14] |
| `delphi kb eval history` and the app's panel show the same series and numbers as the ledger; with `eval_every_days = 0` no scheduled run is made | EVAL-125, EVAL-127, EVAL-128 | [140/5#15] |
| An answer from a run that read held text is a miss in `default` and a hit in `reading`, on every path; with no held material the views are equal | EVAL-107 | [140/10#13, 140/10#14] |
| `compare` refuses a `default` run against a `reading` one; a run file without `view` reads as `default` | EVAL-107, EVAL-113 | [140/10#15, 140/10#16] |
