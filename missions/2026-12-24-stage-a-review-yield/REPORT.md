---
id: stage-a-review-yield
title: "Stage A: what each cross-family red-team read buys (a retrospective count since spec 153)"
status: active
tags: [review, red-team, cross-family, spec-153, yield, stage-a]
author: investigator
timestamp: 2026-12-24T00:00:00Z
source_type: internal_empirical
confidence: medium
source_mission: 2026-12-24-stage-a-review-yield
---

# Stage A: what each cross-family red-team read buys

Run 2026-12-24 on the operator's words, "and yes have an investigator start stage A please". No new generation runs: reading only, plus one blind cross-family judging pass (approved as part of Stage A). Agent finding, not validated.

## The plain answer

**Reads 3 and later still find things, but they rarely find defects.** Per read, the estimated count of findings that would have shipped a user-visible or security defect falls from about 0.96 (read 1) to 0.76 (read 2), 0.40 (read 3) and 0.19 (reads 4 and later). Reads 4+ are 40% of all reads (142 of 359) and yield about 14% of the estimated defect-preventing findings (27 of 194). What reads 3+ do buy is mostly more internal inconsistencies and test gaps in the text the previous read made the author write (inconsistency rises from 10% of findings at read 1 to 22% at read 4+).

Code reads hold their value longer than spec-text reads through read 2 (37% and 42% of coded findings were defects, against 16% and 12% for spec text), then drop to the same low level (14% at read 3, 9% at 4+).

The red-team seat almost never says "accept": 14 of 359 reads, 13 of 104 last reads. Series end on the operator's approval, in 28 of 46 approved spec changes with the Council waiver. The read loop has no stopping signal of its own.

These numbers rest on a coded sample, and the defect call is the weak part: agreement with the blind OpenAI judge is fair at best (kappa 0.17 to 0.37), and the blind subset (16 findings per bucket) does not show the fall on its own (see Agreement). What needs no judgement: findings per read fall from 4.3 to 2.4, the P0 share falls from 21% to 15%, 40% of reads are fourth or later, and the seat says "changes" on 96% of reads. Treat the fall in defects after read 2 as likely, not proven.

## Method

1. **Collect.** The primary source is the daemon's own event logs (`$DELPHI_HOME/workspaces/*/local/sessions/*/events/*.jsonl`): every `task.created` (the question), `task.output` (the full answer) and `seat.receipt` (served model and family). Kept: council-flow tasks created on or after 2026-12-11 (spec 153 approved that day), with exactly one seat of kind `red-team`, and an answer containing a verdict. 412 asks; 2 non-reviews (a connectivity check, a live decision test) dropped. Spec review sections, tracker files and PR bodies were used to map reads to changes and to code dispositions. `missions/2026-11-20-forge/F4-REPORT.md` predates spec 153 (2026-11-21) and is outside the window.
2. **Key.** Each read is keyed by (change, read number within that change, session, ask id), since ask ids restart per session. The change was parsed from the question (erratum or amendment id; for code, the PR number; 40 manual overrides, listed in the scripts). Duplicate re-asks of the identical question (41) count once, keeping the first answer; parallel batches of one round ("read 1 of 4" at one head) count as one read. Read numbers were checked against the number stated in 101 questions: 79 agree; the 22 that differ count earlier reads in other sessions or restart numbering per erratum within one PR. Result: **359 reads of 104 changes**, 10 sessions, 2026-12-11 to 2026-12-24, served by OpenAI (305), Gemini (52), and 2 of unknown or Claude family.
3. **Segment.** Each answer was split into findings by its severity headers (P0/P1/P2), with summary and sub-lines dropped. 1,243 items; 75 are confirmations that an earlier finding is closed; **1,168 findings raised**. Every one is in `ledger-all-findings.csv` (severity, parsed status, change, read number, gate, kind).
4. **Code.** A stratified random sample of 400 raised findings (100 per read bucket 1, 2, 3, 4+; seed 20261224) was coded by four Claude subagents with one codebook (`CODEBOOK.md`), each given a shuffled mix of buckets and not told the read number. They looked up dispositions in the next read's question, the spec's review records (by ask id), tracker files and PR bodies. 3 items were not real findings; 397 coded. Ledger: `ledger-coded-sample.csv`.
5. **Gate path.** A change is gate-path if any of its PRs touches a `merge-gates.toml` pattern (001-A10, 070-A3, 138b-A10, PR #1212, the GOVERNANCE §5.7 ratify amendment, the 094-A1 merge branch). 14 reads.
6. **Blind judging.** 64 findings (16 per bucket) with read numbers, ask ids, change ids and PR numbers stripped, cut to about 230 characters each, were judged by the OpenAI family (gpt-6.2-sol) through `ask_family`, seat `red-team`, in batches of 5 (asks t_0249 to t_0265 of this session). I coded the same 64 from the same excerpts before sending them (`my-blind-codes.txt`).

## Data

### Findings and defect-preventing findings per read number

| read | reads | findings raised | per read | P0 | P1 | new (not carried) | coded | defect=yes in sample (95% CI) | unclear | est. defect-preventing | per read |
| :-- | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: | --: |
| 1 | 104 | 452 | 4.3 | 94 | 262 | 426 | 100 | 22 (22%, 15-31%) | 27% | 99 | 0.96 |
| 2 | 65 | 245 | 3.8 | 51 | 145 | 223 | 99 | 20 (20%, 13-29%) | 28% | 49 | 0.76 |
| 3 | 48 | 136 | 2.8 | 20 | 85 | 128 | 99 | 14 (14%, 9-22%) | 28% | 19 | 0.40 |
| 4+ | 142 | 335 | 2.4 | 50 | 204 | 292 | 99 | 8 (8%, 4-15%) | 28% | 27 | 0.19 |

"Est. defect-preventing" is findings raised times the sample's defect=yes rate. About 28% of findings in every bucket are "unclear", so the true count could be up to roughly twice the estimate in each bucket; the ratio between buckets is the more robust figure. Severity tracks the defect call: 27 of 65 coded P0s were defects, 37 of 243 P1s, 0 of 89 P2s.

### Spec text vs code

| kind | read | reads | findings | per read | coded | defect=yes |
| :-- | --: | --: | --: | --: | --: | --: |
| spec | 1 | 70 | 312 | 4.5 | 70 | 11 (16%) |
| spec | 2 | 50 | 191 | 3.8 | 73 | 9 (12%) |
| spec | 3 | 36 | 101 | 2.8 | 77 | 11 (14%) |
| spec | 4+ | 103 | 217 | 2.1 | 66 | 5 (8%) |
| code | 1 | 34 | 140 | 4.1 | 30 | 11 (37%) |
| code | 2 | 15 | 54 | 3.6 | 26 | 11 (42%) |
| code | 3 | 12 | 35 | 2.9 | 22 | 3 (14%) |
| code | 4+ | 39 | 118 | 3.0 | 33 | 3 (9%) |

### Gate path vs not

| gate | read | reads | findings | per read | coded | defect=yes |
| :-- | --: | --: | --: | --: | --: | --: |
| non-gate | 1 | 98 | 426 | 4.3 | 92 | 20 (22%) |
| non-gate | 2 | 61 | 227 | 3.7 | 92 | 18 (20%) |
| non-gate | 3 | 46 | 131 | 2.8 | 94 | 13 (14%) |
| non-gate | 4+ | 140 | 331 | 2.4 | 98 | 8 (8%) |
| gate | 1 | 6 | 26 | 4.3 | 8 | 2 (25%) |
| gate | 2 | 4 | 18 | 4.5 | 7 | 2 (29%) |
| gate | 3 | 2 | 5 | 2.5 | 5 | 1 (20%) |
| gate | 4+ | 2 | 4 | 2.0 | 1 | 0 |

Gate-path changes are too few (14 reads) to say anything about them apart.

### Class mix per read number (coded sample)

| read | n | false-claim | inconsistency | missing-test | hardening | premise-scope | process-format |
| :-- | --: | --: | --: | --: | --: | --: | --: |
| 1 | 100 | 4% | 10% | 12% | 61% | 5% | 8% |
| 2 | 99 | 1% | 11% | 13% | 68% | 1% | 6% |
| 3 | 99 | 3% | 12% | 11% | 67% | 2% | 5% |
| 4+ | 99 | 1% | 22% | 16% | 53% | 1% | 7% |

### What a deterministic check could have caught, by class

| class | n | det-check-able | defect=yes |
| :-- | --: | --: | --: |
| false-claim | 9 | 2 (22%) | 0 |
| inconsistency | 55 | 2 (4%) | 4 (7%) |
| missing-test | 52 | 0 | 0 |
| hardening | 246 | 1 (0%) | 60 (24%) |
| premise-scope | 9 | 0 | 0 |
| process-format | 26 | 9 (35%) | 0 |
| all | 397 | 14 (4%) | 64 (16%) |

Only 4% of findings could have been caught by a check that exists or could cheaply exist (a fresh-main diff, an AC-to-slice coverage check, pointer-path existence, a grep for a cited test or crate, `delphi lint` role IDs). None of those 14 was a defect. All 64 defect findings are hardening (60) or inconsistency (4): races, bypasses, failure paths and edge cases that only a reader finds. Two of the checkable ones are reads of a stale local `main` (a fresh-base diff would have removed them).

### Dispositions (coded sample)

| read | n | fixed | rejected | deferred | accepted-residual | unknown |
| :-- | --: | --: | --: | --: | --: | --: |
| 1 | 100 | 75 | 6 | 3 | 2 | 14 |
| 2 | 99 | 91 | 1 | 0 | 2 | 5 |
| 3 | 99 | 76 | 3 | 4 | 3 | 13 |
| 4+ | 99 | 87 | 0 | 1 | 4 | 7 |

Authors fix almost everything raised, at every read number: 83% fixed overall, 3% rejected. Fixing is not evidence of value: a finding at read 4+ is fixed at the same rate as one at read 1, though it is a defect a third as often. "Unknown" (10%) is mostly reads whose findings appear in no later record (several 138a-A2/A3 reads whose text the approval did not fold in).

### Reads per change and waivers

| kind | changes | mean reads | median | max | changes with 4+ reads |
| :-- | --: | --: | --: | --: | --: |
| spec | 69 | 3.9 | 3 | 23 | 23 |
| code | 35 | 2.7 | 1 | 10 | 9 |

- Spec changes with an operator approval quote found in `specs/`: 46. Mean 4.4 reads, median 3.
- Approved with a waiver: 28 of 46, all "with the Council waiver" (spec 124 §20's premise-check Council, or 153's Council option); none waived the red-team read itself. Waiver approvals took a mean 5.4 reads, those without 2.8.
- The longest series: 135-A9 (23 reads), 135-A10 (15), 001-A9-E1 (10 plus earlier), 058-A12-E7 (12), 126-A3-E2 (12), spec 157 (14, still draft).
- Verdict of the last read: "changes" 90, "accept" 13, "unsure" 1. Across all reads, "accept" 14 of 359.

### Agreement (Cohen's kappa, 64 blind findings)

| comparison | defect (yes/no/unclear) | defect (yes vs not) | class (6 values) |
| :-- | --: | --: | --: |
| me vs OpenAI judge | 0.32 (53% agree) | 0.37 | 0.64 (75%) |
| coding subagents vs OpenAI judge | 0.25 (50%) | 0.17 | 0.44 (64%) |
| me vs coding subagents | 0.29 (50%) | - | 0.61 (78%) |

On the 26 items where both I and the judge gave a definite yes or no, agreement is 92% (kappa 0.83). The disagreement is about "unclear": the judge called 35 of 64 unclear (it saw a 230-character excerpt and said so in every batch), I called 35 yes, and the subagents, who had full context, were strictest (14 yes). **Class coding is moderately reliable (kappa 0.44 to 0.64). The defect call is fair at best (0.17 to 0.37).** It is also directional: I am more liberal than the subagents, so the defect rates in the tables (subagent-coded) are the conservative estimate.

**The blind check does not confirm the falling trend.** On the 64 blind items (16 per bucket, reads 1, 2, 3, 4+), defect=yes counts were: OpenAI judge 2, 3, 6, 7; me 5, 9, 12, 9; the subagents' own codes on the same 64 items 2, 4, 5, 3. At 16 per bucket none of these differs from flat (the subagents' 100-per-bucket codes, 22 to 8, differ at about p = 0.009 by Fisher's exact test, read 1 vs 4+). So the fall rests on context-aware coding by Claude subagents, who were not told read numbers but could see the next read's question and the spec record. Judged blind on short excerpts, a late-read finding looks about as serious as an early one. Either the context is what reveals that late findings are narrower (the coders' notes often say "edge case needing unusual conditions"), or the coders were biased by it; this study cannot separate the two. Severity does fall with read number on the full population and needs no coder: P0s are 21% of findings at read 1 (94 of 452), 15% at read 3 and 15% at 4+.

## Limits

- **Coverage.** Reads outside the daemon's logs are not counted: host-only reads, Councils and Panels, and any read in a workspace other than those under `~/.delphi/workspaces/`. Stated read numbers differ from the computed ones in 22 of 101 cases, mostly because earlier reads ran in another session.
- **Segmentation** is by regex over free-form answers. Some items are restatements or headings (3 of 400 in the sample were not findings); some bundled items hold several criticisms and were coded on their first.
- **Sampling.** The semantic codes (class, disposition, defect, deterministic check) are on 397 of 1,168 findings, 100 per bucket; per-bucket figures carry the confidence intervals shown, and spec/code and gate splits are thinner still.
- **The defect call is a counterfactual** judged by models, with fair agreement at best. A defect is coded "yes" only if a concrete wrong behaviour would have shipped; "unclear" is 27-28% in every bucket.
- **The judging seat would not label.** The red-team seat rewrote the first three labelling requests as reviews; a strategist-seat try also returned prose. The fourth form (a bullet per item ending in fixed tags) worked and was used for all 64 items (B01 to B05 were re-asked in that form). Four asks (t_0249 to t_0252) were spent on format attempts and are not used. The 2,000-character question limit forced 230-character excerpts, which drove the judge's "unclear" rate.
- **Selection.** Later reads happen on changes that are harder or larger, and authors may hold back. Fewer defects at read 4+ may mean the first reads did their job, or that later reads look at narrower deltas; the data cannot tell these apart. It does show later reads are not finding defects the earlier ones missed at a useful rate.
- **Gate path** has 14 reads; no conclusion is drawn about it.
- The coding subagents and I are both Claude; only the judge is another family.

## Files

- `ledger-all-findings.csv`: all 1,243 segmented items (1,168 raised), mechanical fields.
- `ledger-coded-sample.csv`: the 400 coded findings with class, deterministic check, disposition, defect and a note.
- `reads.csv`: the 359 reads with change, read number, kind, gate, asks, family, verdict.
- `blind-set.json`, `judge-labels.txt`, `my-blind-codes.txt`, `kappa.json`: the blind judging set, the judge's labels (with ask ids), my labels and the agreement figures.
- `CODEBOOK.md`: the codebook the coders used.

The extraction and table scripts are not committed (they are executable files, which need a spec here). They are kept outside the repository with the scratch data.
