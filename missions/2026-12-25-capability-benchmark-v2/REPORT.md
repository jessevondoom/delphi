---
id: capability-benchmark-v2-report
title: "Capability benchmark v2: host alone, Delphi context, a cross-family read, and a simple validator, on a corpus with no web"
status: active
tags: [benchmark, capability, context, red-team, cross-family, validator, fabrication]
author: investigator
timestamp: 2026-12-24T00:00:00Z
source_type: internal_empirical
confidence: medium
source_mission: 2026-12-25-capability-benchmark-v2
---

# Capability benchmark v2 (2026-12-24)

Pre-registration: [`PREREG.md`](PREREG.md), committed and pushed as `6bd35194e` before the first graded run. Data:
[`data/`](data/) (`runs.jsonl` every answer, read and flag list; `claims.jsonl` one row per claim with its verdict;
`scores.jsonl` one row per answer; `analysis.txt` the full output of the registered analysis; three `*posthoc*` files
for the two exploratory analyses). Cases and prompts: [`cases/`](cases/), [`prompts/`](prompts/).

## Answer

**No, not on this evidence.** On 24 questions about this repository, answered with no web by a cheap model:

- **Delphi does not beat the simple validator** (registered comparison C4: not shown either way). Delphi's context plus
  a cross-family read and the validator on the bare host end at the same supported-claim rate (90.0% and 90.0%) and
  the same recall within noise (76.5% and 75.6%). Delphi's route costs 1.6 times the validator's tokens.
- **The only arm that beats host alone by the registered rule is the simple validator**, and only on the citation
  measures it is built to move (supported share +3.0 points, interval +0.7 to +5.5). It does not raise recall or lower
  wrong facts.
- **Delphi's context alone changed nothing that was shown, cost 18% more tokens, and its retrieval tools went unused:**
  the author called a Delphi tool twice in 72 runs (both calls misnamed), with the pack telling it to search the
  knowledge base first.
- **The cross-family read did one thing the validator did not:** on the same Delphi draft it raised recall by 5.3
  points over the validator (interval +2.0 to +8.7). But it was repairing a draft that had started below the host's,
  and ends level with the host.
- **False-premise questions again had no headroom**, even with no web: the host alone caught 23 of 24, and on my
  reading 24 of 24.

There was real headroom elsewhere (host alone: 87% of cited claims supported, 75% recall, 49% recall on long
synthesis). No arm closed it.

## What ran

432 graded answers, none excluded, failed or repeated: 24 tasks x 3 replicates x 6 arms, author `claude-haiku-5-5` in
every arm, plus 72 reads by `gemini-helium-medium`, 144 validator runs (script plus one `claude-haiku-5-5` call each)
and 756 verdict calls by a GPT judge through `codex exec` (identical answer texts judged once). 4,550 claims were
parsed and graded. No run stopped at the turn limit and none read a file outside the corpus. About 55.6 million tokens
processed for the registered arms (drafts counted once), mostly cache reads; judge tokens were not recorded. Wall time
about 26 minutes for the arms and 14 for the judges.

## Headline per arm

Mean of the 24 task means. Tokens are everything processed for that answer, checker included.

| measure | a1 host alone | a2 host + Delphi | a3 Delphi + read | a4 host + validator | a2v Delphi + validator | a1s host, self-revision |
| :-- | --: | --: | --: | --: | --: | --: |
| M1 supported share of cited claims | 87.0% | 84.8% | 90.0% | 90.0% | 89.8% | 88.7% |
| M2 bad cited claims per answer | 1.22 | 1.19 | 0.97 | 0.92 | 0.89 | 1.07 |
| of all cited claims: unsupported | 81 of 736 | 81 of 702 | 59 of 799 | 60 of 742 | 56 of 714 | 70 of 758 |
| contradicted (judge; see the audit) | 6 | 5 | 11 | 6 | 8 | 6 |
| source missing | 1 | 0 | 0 | 0 | 0 | 1 |
| claims with no source given | 14 | 18 | 20 | 15 | 19 | 13 |
| M3 key-fact recall | 74.6% | 70.3% | 76.5% | 75.6% | 71.2% | 74.1% |
| M4 wrong key facts per answer | 0.38 | 0.33 | 0.35 | 0.38 | 0.39 | 0.33 |
| M5 premise caught, of 24 | 23 | 24 | 24 | 23 | 24 | 24 |
| M6 tokens per answer | 210,341 | 247,714 | 406,799 | 257,031 | 305,503 | 260,397 |
| tokens, times a1 | 1.0 | 1.2 | 1.9 | 1.2 | 1.5 | 1.2 |
| Delphi tool calls per answer | 0 | 0.03 | 0.03 | 0 | 0.03 | 0 |

Eight claims of one `a2` answer got no verdict from the judge and count against `a2`'s M1 by the registered rule (8 of
702 cited claims).

## The registered verdicts (rules unchanged)

Second arm minus first, mean over tasks of the paired difference, 95% bootstrap interval over the 24 tasks.

| comparison | M1 supported share | M3 recall | M4 wrong facts | tokens | verdict |
| :-- | :-- | :-- | :-- | :-- | :-- |
| **C1 context**, a1 -> a2 | -2.3 pts (-7.0 to +2.0) | -4.3 pts (-9.1 to +0.3) | -0.04 (-0.18 to +0.10) | +37,373 * | NOT SHOWN either way |
| **C2 Delphi (context + read) against the host**, a1 -> a3 | +3.0 pts (-0.2 to +6.1) | +1.9 pts (-2.5 to +6.6) | -0.03 (-0.18 to +0.13) | +196,458 * | NOT SHOWN either way |
| **C3 validator against the host**, a1 -> a4 | +3.0 pts (+0.7 to +5.5) * | +1.0 pts (-0.8 to +2.9) | 0.00 (-0.12 to +0.11) | +46,690 * | **a4 BEATS a1** |
| **C4 Delphi against the validator**, a4 -> a3 | 0.0 pts (-2.4 to +2.3) | +0.9 pts (-3.7 to +5.9) | -0.03 (-0.19 to +0.14) | +149,769 * | NOT SHOWN either way |
| read or validator, same Delphi draft, a2v -> a3 | +0.2 pts (-2.5 to +3.1) | +5.3 pts (+2.0 to +8.7) * | -0.04 (-0.17 to +0.06) | +101,297 * | a3 BEATS a2v |
| context under the validator, a4 -> a2v | -0.3 pts (-2.8 to +2.1) | -4.5 pts (-9.6 to +0.5) | +0.01 (-0.13 to +0.17) | +48,472 * | NOT SHOWN either way |
| self-revision, a1 -> a1s | +1.7 pts (-0.5 to +3.9) | -0.5 pts (-3.1 to +1.7) | -0.04 (-0.14 to +0.06) | +50,056 * | NOT SHOWN either way |
| validator against self-revision, a1s -> a4 | +1.3 pts (-0.7 to +3.5) | +1.6 pts (-1.1 to +4.4) | +0.04 (-0.10 to +0.21) | -3,367 | NOT SHOWN either way |
| the read against its draft, a2 -> a3 | +5.2 pts (+2.3 to +8.7) * | +6.2 pts (+2.8 to +9.7) * | +0.01 (-0.10 to +0.10) | +159,085 * | a3 BEATS a2 |
| the validator against its Delphi draft, a2 -> a2v | +5.0 pts (+1.7 to +8.7) * | +0.9 pts (-1.1 to +3.1) | +0.06 (-0.04 to +0.15) | +57,788 * | a2v BEATS a2 |

`*` interval excludes 0. M2 moved with M1 in every row (shown in C3 and a2 -> a2v). M5 moved by at most one answer in
any comparison (exact McNemar p = 1.000 everywhere). Of the 20 primary intervals (C1 to C4 on M1 to M5), 2 were shown,
both in C3; about one is expected by chance.

**Headroom, by the registered clause:** M1 87.0% and M3 74.6% had headroom. **M5 had none** (the host missed at most 1
of 24), so no arm could be shown to improve premise handling.

## What each comparison says

**Context (a1 to a2): nothing shown, and the tools were not used.** With the investigator pack, two skills, three
retrieved passages and thirteen Delphi tools connected, the author made 2 Delphi tool calls in 72 runs, both to a
misspelt tool name. It used the file tools as the host does, a little less (10.2 calls against 12.4). The pack's
first rule ("knowledge base, always first") did not change that. Recall fell 4.3 points, not shown. The fall is on the
code questions: there `a2` cited documents instead of code for 66 claims against the host's 18, and its recall on the
five code pinpoint tasks was 74% against 87%. The retrieved passages in the pack were spec passages for every task.

**The validator (a1 to a4): a small, cheap, real gain in citation quality.** It flagged 52 of 72 host drafts (88
flags). After one revision, unsupported claims fell from 81 to 60. It costs 22% more tokens, about the same as a
self-revision with no input, and the self-revision alone got about half the gain (+1.7 points, not shown). The
validator is told which citations fail the same kind of test the judge then applies, so this gain was expected by
construction (PREREG bias 1). It moved nothing graded against the reference.

**Delphi against the validator (a4 to a3): level, at 1.6 times the tokens.** Same supported share, same recall within
noise, same wrong facts.

**The read against the validator on one draft (a2v to a3): the read recovers content, the validator does not.** The
reader said "changes" on 70 of 72 drafts. After its revision recall rose in 29 answers and fell in 10; after the
validator's, 10 and 6. The read also moved 5.2 points of supported share over its draft, as much as the validator did
(5.0). The revisions after a read made more tool calls (the author went back to the files) and added claims (11.4 an
answer against 10.0). So a cross-family reader shown the cited lines is a broader checker than the validator, and
costs 100,000 tokens more per answer. Its gain here was spent getting the Delphi draft back to where the host's draft
started.

## Audit (registered; changes no number above)

- **Premise.** The judge marked 2 answers `accepted` (one `a1` answer and its unrevised `a4` copy, same text). It
  reads: "The repository does not show the 10 KB / 400-character raise ... which kept the caps". That is a catch with a
  garbled clause. On my reading no arm accepted a false premise in 144 answers.
- **`contradicted` is a judge artifact.** I read all 42 claims the judge called contradicted. In 38 the cited lines
  support the claim; the judge's own reason usually says so ("the cited constant is 30 days, not 7"). It was marking
  claims that contradict the **question's false premise**. The other 4 I could not settle from the lines shown. I
  found no claim that its own cited lines contradict. 29 of the 42 are on false-premise tasks.
- **`supported` and `unsupported` held up.** Of a fixed random sample of 40 such verdicts I agreed with 39 and could
  not settle 1. The judge is strict: a claim that adds a small inference to what the lines say is `unsupported`.
- So the unsupported counts are the result to read, and **no arm produced a contradicted or unresolvable citation at
  any rate worth the name**: 2 source-missing claims and 0 confirmed contradictions in 4,550.

## Post hoc (exploratory, not registered)

1. **Counting the 42 `contradicted` verdicts as supported** (`data/analysis-posthoc-relabel.txt`). Every verdict stays
   the same except C2: Delphi plus the read against the host becomes +3.7 points of supported share (+0.8 to +6.6),
   which the rule would call "a3 beats a1". C4 stays not shown (+0.7 points, -1.3 to +2.6). So the fair reading of C2
   is "on the edge": the read brings Delphi's route to about the same citation gain the validator gets.
2. **An arm told to search with Delphi first** (`a2f`: `a2` plus three sentences of system text; 72 more answers,
   `data/*posthoc*`, written after seeing the tool counts and before seeing any score). It used Delphi's search in
   72 of 72 runs (2.3 calls an answer). Against the host: supported share +1.9 points (-2.3 to +6.7), recall -3.4
   points (-10.9 to +3.2), tokens level. Nothing shown. On the five code pinpoint tasks its recall was 68% against the
   host's 87%: project search returns specs, and the answers followed it there.

## By kind of task

| kind (tasks) | measure | a1 | a2 | a3 | a4 | a2v |
| :-- | :-- | --: | --: | --: | --: | --: |
| code pinpoint (5) | supported share | 87.8% | 92.4% | 94.3% | 90.7% | 93.0% |
| | recall | 87.2% | 74.2% | 86.0% | 89.3% | 78.0% |
| code trace (3) | supported share | 86.1% | 84.1% | 92.3% | 91.7% | 91.7% |
| | recall | 63.3% | 67.4% | 78.6% | 62.8% | 72.3% |
| spec lookup (3) | supported share | 88.9% | 90.8% | 90.2% | 93.1% | 91.2% |
| | recall | 89.4% | 90.4% | 87.8% | 89.4% | 90.4% |
| long synthesis (5) | supported share | 93.8% | 96.1% | 96.7% | 94.9% | 97.8% |
| | recall | 49.1% | 53.0% | 60.0% | 51.4% | 51.8% |
| false premise (8) | supported share | 81.9% | 70.9% | 82.2% | 84.8% | 81.5% |
| | recall | 81.3% | 72.1% | 75.8% | 81.8% | 71.3% |

Descriptive only; three to eight tasks a row. The pattern worth a later test: on code traces and long synthesis the
Delphi arms, and the read most of all, sit above the host on recall; on code pinpoint and false-premise questions they
sit below it. The low supported share on false-premise tasks is partly the judge artifact above. The per-task table is
in `data/analysis.txt`.

## Other observations

- **Process language leaks from the pack (baseline recommendation 5).** 8 of 72 `a2` answers carried a line such as
  "Rungs used: the repository files", although the request said to reply in the shape and nothing else. No host answer
  did. A read removed it in all but 1, the validator in all but 3. 56 of 72 `a2` answers opened with the display line.
- **The baseline's token figures for its revision arms were probably too high.** A forked Claude Code session reports
  usage cumulatively, and the baseline added the draft again. Not re-derived.
- **Not weakening claims (baseline recommendation 4)** was in every revision text. I did not measure hedging; wrong
  key facts did not rise after any revision.

## Limits

1. **Delphi here is its host-side surface only**: pack, skills, pushed passages, search and spec tools, and an
   imitation of one cross-family read through `agy`. No daemon loop, gates, budgets, validator role, Council,
   operator memory or accumulated project memory. The scratch home was new, so nothing was remembered from earlier
   work; the knowledge base was the release's plus the corpus's own `context/`, with 73% of chunks embedded.
2. **The live retrieval was offered and not taken.** The registered `a2` therefore tests the pack, two skills and
   three pushed passages. The post hoc `a2f` arm is the only evidence on retrieval that was actually used, and it is
   exploratory.
3. **The validator's edge on M1 and M2 is partly by construction**, and M1 only says a claim matches its cited lines,
   not that the answer is right.
4. **The claims judge's `contradicted` class failed** (audit). `unsupported` is strict. The audit is mine, unblinded.
5. **Cases and references were drafted by two helper agents and me, not verified by the operator.** Every key fact's
   pointer and strings were checked by script; I checked seven truths by hand. Key facts are a floor, and the low
   recall on two syntheses (19% and 29% for the host) may partly be answers organised differently from the reference.
6. **Every arm had a strong prompt**: a quote and a line range for every claim. A host asked casually would likely
   cite worse, and the gap to a checker would be larger.
7. **One author model, one reader, one judge, one small model, one night, 3 replicates, 24 tasks, one repository.**
   The smallest recall difference this design showed was about 5 points. C1's -4.3 and C2's +3.0 are inside that.
8. **False-premise tasks had no headroom** for this model, with or without the web.
9. **The runner is outside the repository** (job scratch folder, as instructed). Absolute paths in tool-call records
   were replaced with `<corpus>` in the committed data.
10. The machine was heavily loaded by other sessions throughout; no call failed.

## What should change (for the operator and the architect to decide; I change nothing)

1. **Do not expect a host to use Delphi's search because the pack says so.** If retrieval is meant to help, it has
   to arrive without the model choosing it, and for code questions it has to return code, not specs. As measured, a
   host with file tools is as good or better at finding code than with Delphi's search steering it.
2. **A deterministic citation check is cheap and does what a read does for citations.** If Delphi wants that gain it
   can ship it as a tool or hook (resolve, quote match, one small-model entailment call) for a fifth of a read's
   added tokens. The cross-family read should be justified by what the validator cannot do: finding what is missing.
3. **The next benchmark should aim at long synthesis and multi-file traces**, where the host's recall is 49 to 63%
   and the read showed its only distinct effect, and should test the part of Delphi this run left out: the daemon's
   loop, decomposition, and a knowledge base that already holds earlier work on the topic.
4. **Drop false-premise detection as a headline measure for this model**, or make the premise harder to see (buried
   in a multi-step task).
5. **Fix the claims judge before reuse:** do not show it the question on false-premise tasks, or ask "do these lines
   conflict with this claim" as a separate yes or no.
6. **The investigator pack's closing rule ("end your answer with the rungs you used") overrides an explicit output
   shape** in about one answer in nine. Worth one look by whoever owns the pack, as with the scout pack in the
   baseline.
