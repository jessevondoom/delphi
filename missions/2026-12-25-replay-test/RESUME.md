---
id: replay-test-resume
title: "Replay test: paused, how to resume"
status: active
tags: [benchmark, replay, resume, handoff]
author: investigator
timestamp: 2026-12-25T00:00:00Z
source_type: internal_empirical
confidence: medium
source_mission: 2026-12-25-replay-test
---

# Replay test: paused 2026-12-25 08:15 EST, how to resume

Paused at the operator's request, relayed by the coordinator ("pause but only when they can resume cleanly"). Nothing
is running. **No score has been computed or read**: the registration says scores are looked at only after all runs of
both authors end, so there are no partial results to report, only counts.

The design is unchanged from [`PREREG.md`](PREREG.md) (pushed as `7438793d8` before any graded run): nine arms, two
authors, 32 tasks, 3 replicates.

## Where things are

- Scripts, raw runs and judge verdicts: the job scratch folder `~/.claude/jobs/66079adc/tmp/replay/` (`scripts/`,
  `runs/<author>/<task>__s<replicate>__<arm>.json`, `judge/`). A copy made at the pause is beside it:
  `~/.claude/jobs/66079adc/tmp/replay-backup-2026-12-25.tgz`. The scripts are not in this repository (they are
  software; the runner stays outside, as in benchmark v2). **If the scratch folder is lost, the runs are lost.**
- Working directories of the arms: `roots/` in the scratch folder, rebuilt by `scripts/build_corpus.py` then
  `scripts/make_roots.py` if missing.
- The exact list of every run's state at the pause: `inventory-pause.json` in the scratch folder.

## Runs

A run is one answer by one author for one task, replicate and arm. Each `a5` answer also needs one validator run
(`val`) and one read (`read`).

| author | answers complete | by replicate (of 288 each) | validator runs | reads |
| :-- | --: | :-- | --: | --: |
| `claude-opus-5-5` | 863 of 864 | 288, 287, 288 | 96 of 96 | 95 of 96 |
| `claude-haiku-5-5` | 786 of 864 | 288, 288, 210 | 88 of 96 | 87 of 96 |

**Complete and to be counted:** every run with a file and no `error` field: 1,649 answers.

**Excluded by the registered rule (not to be rerun):** Opus `p-builder-fixes-spec-as-wording`, replicate 2: the read
came back empty on the runner's attempts and again on the rerun (the reader reached for a shell, which headless mode
refuses), so that `a5` answer has no read and is excluded. Its draft (`a2`) counts.

**Not complete: Haiku, replicate 3, ten group C tasks, 78 answers and 17 checker runs.** The tasks are
`c-late-red-team-reads`, `c-measurement-token-budget`, `c-model-pool-review-triage`, `c-routing-pyramid-council`,
`c-spec-issues-report-council`, `c-spec137-confinement-rereview`, `c-step2-sweep-triage`, `c-v2-contradicted-claims`,
`c-v2-retrieval-use`, `c-xenia-review-approval`. Of these:

- **68 runs were cut off by the account's usage limit** in the first pass (03:27 to 04:29 EST) and had not been reached by
  the rerun when it was stopped. Their files hold the limit message and an `error` field. They are **not counted** and
  the runner reruns them.
- **27 runs have no file**: not started, or in flight when the runner was stopped at the pause (at most 9 calls were in
  flight; their output was discarded, so none is half-counted).

**What the usage limit did.** The first pass started at 02:59 EST. From 03:27 the account was out of usage credits and
every call returned the limit message at once: 871 runs failed that way (868 answers and 3 validator runs), and 3
reads failed for the reader's own reason. No run that hit the limit produced an answer, and I found no answer cut short: every counted
answer has the registered shape. The list is `limit-cutoff-1.json` in the scratch folder. The rerun began at 07:27
after the limit reset and repeated only the failed and missing runs.

**Deviation to record in the report:** the registration allows a failed call one retry by the runner and one rerun.
The 68 limit failures above have used both without a model ever being called. Rerunning them once more is a deviation
I intend to take and state: a refused call is not a failed answer.

## Judging

Judging is resumable and cached by answer text. At the pause 436 of about 1,700 claim verdict files exist and none of
the answer verdicts. No collected score file exists.

## Exact commands to continue

From the scratch folder `~/.claude/jobs/66079adc/tmp/replay/`, in this order. Check machine load first; at the pause
the runner at these settings held it near 10.

```sh
# 1. the missing Haiku runs (replicate 3); resumable, skips every finished run
caffeinate -i python3 scripts/run.py --author haiku --seeds 3 --workers 3 --inner 3
# 2. judges (GPT through codex exec); resumable
caffeinate -i python3 scripts/score.py claims 4
caffeinate -i python3 scripts/score.py answer 4
# 3. collect into data/ in the mission folder (local paths are replaced), then the registered analysis
python3 scripts/score.py collect
python3 scripts/analyze.py > ~/projects/work/delphi-wt-replay/missions/2026-12-25-replay-test/data/analysis.txt
# 4. the blind pairs for the operator, and the audit samples
python3 scripts/make_pairs.py
python3 scripts/audit.py sample
python3 scripts/audit.py original
```

Then: write `REPORT.md`, run `delphi lint --repo .` (a theme name inside a quoted answer in `blind-pairs.md` fails the
`canonical-names` check and needs handling), commit and push to `research/replay-test` (draft pull request #1488).

## Still to do after the runs

1. `REPORT.md`: the kill rules per author and per group, the brief rules, intervals, tokens, the audit, limits.
2. `blind-pairs.md` for the operator to mark; I do not judge them.
3. `record_finding`.
