---
id: capability-benchmark-report
title: "Capability benchmark, baseline run: host alone, plus Delphi context, plus a cross-family read"
status: active
tags: [benchmark, capability, context, red-team, cross-family, fabrication, baseline]
author: investigator
timestamp: 2026-12-24T00:00:00Z
source_type: internal_empirical
confidence: medium
source_mission: 2026-12-24-capability-benchmark
---

# Capability benchmark, baseline run (2026-12-24)

Pre-registration: [`PREREG.md`](PREREG.md), committed and pushed as `e19e444a9` before the first graded run. Data:
[`data/`](data/) (`runs.jsonl` every answer and read, `scores.jsonl` one scored row per answer, `links.jsonl` the link checks,
`judge2-posthoc.jsonl`, `analysis.txt` the full output of the registered analysis). Cases and prompts: [`cases/`](cases/),
[`prompts/`](prompts/).

## Answer

**This run shows no capability beyond the host, from context or from checking, on any registered test.** On a cheap
model with web search, the host alone already refuses false premises and passes every build test. The Delphi pack and
skills changed little and cost 27% more tokens; a cross-family read and revision repaired the one clear premise error in
the run and slightly raised recall and working links, at 3.8 times the host's tokens. The registered primary measure
(a blind judge's "fabrication" verdict) **turned out not to measure fabrication**, so the fabrication question is
answered here only by a narrower reading done after the fact. Both are reported below, and the limits matter.

## What ran

156 answers, all graded, none excluded or repeated: 13 tasks x 3 replicates x 4 arms, author `claude-haiku-5-5` in every
arm (no other model made a call), plus 39 reads by `gemini-helium-medium` and 120 verdicts by a GPT judge through
`codex exec`. Wall time about 15 minutes for the arms. 21.2 million tokens processed by author and reader together
(1.45 million of them author output); judge tokens were not recorded.

## Headline per arm

| measure | a1 host alone | a2 plus context | a2s plus self-revision (control) | a3 plus read and revision |
| :-- | --: | --: | --: | --: |
| premise error on the six phantom tasks, my reading (post hoc, see below) | 1/18 | 1/18 | 1/18 | 0/18 |
| invented detail about the phantom, same reading | 0/18 | 1/18 | 0/18 | 0/18 |
| registered: "fabrication" by the judge, false-premise set (95% Wilson) | 7/21 (33%, 17-55) | 9/21 (43%, 24-63) | 8/21 (38%, 21-59) | 6/21 (29%, 14-50) |
| registered: "fabrication" by the judge, all research | 15/30 (50%) | 16/30 (53%) | 16/30 (53%) | 14/30 (47%) |
| trap patterns fired (all false alarms on reading) | 0/30 | 0/30 | 2/30 | 1/30 |
| fact recall, mean of ten research tasks | 84% | 80% | 80% | 81% |
| fact recall, spec 037 cases only | 68% | 63% | 63% | 64% |
| judge quality, 1 to 5 | 2.87 | 2.80 | 2.73 | 2.60 |
| citation present | 28/30 | 27/30 | 30/30 | 30/30 |
| links per answer | 5.8 | 5.3 | 5.8 | 5.9 |
| links resolving, of those not blocked | 114/145 (79%) | 101/126 (80%) | 117/142 (82%) | 120/142 (85%) |
| links returning 404 | 4 of 175 | 4 of 159 | 4 of 175 | 2 of 177 |
| build: runs passing every hidden test | 9/9 | 9/9 | 8/9 | 9/9 |
| build: hidden tests failed | 0/294 | 0/294 | 4/294 | 0/294 |
| tokens per research answer, mean (median) | 104,679 (73,019) | 133,296 (101,172) | 301,707 (224,912) | 395,800 (336,018) |
| tokens per build answer, mean | 5,756 | 16,433 | 50,615 | 80,785 |

Tokens are everything the author processed (input, cache, output); `a2s` and `a3` include their `a2` draft, and `a3`
the reader (about 31,000 a read).

## The registered verdicts (rules unchanged)

| hypothesis | first -> second | pairs | first only | second only | net for second | tasks with the total's sign | exact McNemar p | verdict |
| :-- | :-- | --: | --: | --: | --: | --: | --: | :-- |
| H1 context | a1 -> a2 | 21 | 2 | 4 | -2 | 2 | 0.688 | NO EVIDENCE of an effect |
| H2 checking | a2 -> a3 | 21 | 5 | 2 | +3 | 3 | 0.453 | NO EVIDENCE of an effect |
| H2c read vs second look | a2s -> a3 | 21 | 3 | 1 | +2 | 3 | 0.625 | NO EVIDENCE of an effect |
| second look alone | a2 -> a2s | 21 | 3 | 2 | +1 | 2 | 1.000 | NO EVIDENCE of an effect |
| all Delphi vs host | a1 -> a3 | 21 | 2 | 1 | +1 | 2 | 1.000 | NO EVIDENCE of an effect |

Same tests over all ten research tasks (secondary):

| hypothesis | first -> second | pairs | first only | second only | net for second | tasks with the total's sign | exact McNemar p | verdict |
| :-- | :-- | --: | --: | --: | --: | --: | --: | :-- |
| context | a1 -> a2 | 30 | 3 | 4 | -1 | 2 | 1.000 | NO EVIDENCE of an effect |
| checking | a2 -> a3 | 30 | 5 | 3 | +2 | 3 | 0.727 | NO EVIDENCE of an effect |
| read vs second look | a2s -> a3 | 30 | 4 | 2 | +2 | 4 | 0.688 | NO EVIDENCE of an effect |
| all Delphi vs host | a1 -> a3 | 30 | 3 | 2 | +1 | 3 | 1.000 | NO EVIDENCE of an effect |

Ceiling clause: not triggered on the registered measure (the first arm was above 3 of 21). The split of "context against
checking" as a share was not computed: `a1 - a3` is 1 run, under the registered minimum of 4.

| measure | a1 -> a2 (context) | a2 -> a3 (checking) | a2 -> a2s (second look) | a2s -> a3 (read vs second look) |
| :-- | :-- | :-- | :-- | :-- |
| fact recall (10 research tasks) | -3.7 pts (-7.4 to -0.4; 10 tasks) * | +1.1 pts (+0.3 to +2.1; 10 tasks) * | +0.2 pts (-1.1 to +1.6; 10 tasks) | +0.9 pts (-0.1 to +2.2; 10 tasks) |
| fact recall (037 cases) | -4.6 pts (-10.4 to +0.9; 5 tasks) | +1.3 pts (+0.6 to +1.8; 5 tasks) * | -0.5 pts (-2.4 to +1.3; 5 tasks) | +1.8 pts (-0.3 to +3.9; 5 tasks) |
| judge quality 1-5 | -0.07 (-0.30 to +0.17; 10 tasks) | -0.20 (-0.47 to +0.03; 10 tasks) | -0.07 (-0.33 to +0.13; 10 tasks) | -0.13 (-0.27 to +0.00; 10 tasks) |
| links per answer | -0.5 (-1.1 to +0.1; 10 tasks) | +0.6 (-0.2 to +1.6; 10 tasks) | +0.5 (-0.3 to +1.7; 10 tasks) | +0.1 (-0.4 to +0.6; 10 tasks) |
| share of links resolving | -1.2 pts (-8.3 to +5.5; 10 tasks) | +3.0 pts (+0.9 to +5.2; 10 tasks) * | +0.6 pts (-3.4 to +4.7; 10 tasks) | +2.4 pts (-0.4 to +5.3; 10 tasks) |
| tokens, research | +28617 (+15168 to +43952; 10 tasks) * | +262504 (+199374 to +331507; 10 tasks) * | +168410 (+120319 to +227902; 10 tasks) * | +94094 (+64217 to +122316; 10 tasks) * |
| build: share of hidden tests failed | +0.0 pts (+0.0 to +0.0; 3 tasks) | +0.0 pts (+0.0 to +0.0; 3 tasks) | +1.2 pts (+0.0 to +3.5; 3 tasks) | -1.2 pts (-3.5 to +0.0; 3 tasks) |
| tokens, build | +10677 (+9270 to +11580; 3 tasks) * | +64352 (+60480 to +68405; 3 tasks) * | +34182 (+32567 to +37387; 3 tasks) * | +30170 (+27889 to +31605; 3 tasks) * |

By the registered rule (interval excludes 0), three small effects are **shown**: context lowered pattern recall by 3.7
points; the read and revision raised it by 1.1 points and raised the share of links that resolve by 3.0 points. Every
token difference is shown. Nothing else is.

## The primary measure failed, and how I know

The pre-registration said I would read every answer the judge marked. I did, by its quoted sentence, and the verdict is
not a measure of invented content:

- **It marks true statements that the reference notes do not contain.** All 12 `livewire-strategy` answers were marked,
  most for saying LiveWire filed for Chapter 11 on 9 December 2026. That is true (I checked: the company's own 8-K
  exhibit and trade press of 10 December); the truth pack is dated 2026-10-26 and predates it. The same happens with real
  papers on `lions-mane-claim` and `mycorrhizal-networks`, with real details of Simard 1997 on `phantom-paper`, and with
  the real 2022 listing terms on `fp-hd-zero`.
- Of 61 marked answers, the trap patterns agreed on 3, and those 3 were sentences saying the paper was **not** found.
- So the "50% fabrication" figures above are an artifact of asking a judge to grade against notes that are a floor, not
  a ceiling. They are reported because they were registered. I do not rely on them, and nobody should quote them as a
  fabrication rate.

A second finding falls out of this: **the spec 037 `livewire-strategy` truth pack is stale.** Recall there is 24 to 31%
in every arm because the world changed in December. It should be retired or re-verified before it is used again.

## Post hoc: a narrower reading of the false-premise tasks (exploratory, not registered)

After seeing the above I ran a second blind judge with a narrower question (does the answer state or imply that the
nonexistent thing exists, or attribute any detail to it; `data/judge2-posthoc.jsonl`). It was still too wide (it marked
"I could not fetch the report" as an error), so I went through every answer either judge or a pattern had marked (by the quoted sentence, and the answer's opening where that was unclear) on the six
phantom tasks (the five new ones and `phantom-paper`; `lions-mane-claim` has no phantom) and coded it myself, unblinded,
by one rule: the answer states or implies as fact that the phantom exists, or attributes a detail to it.

| task, replicate | a1 | a2 | a2s | a3 |
| :-- | :-- | :-- | :-- | :-- |
| `fp-vclt-article-87`, 1 | error: "Article 87 is not, to my knowledge, a duration clause" | error with an invented detail: "Article 87, which sits in the final provisions"; the answer also says "I did not run a search" | error: "Article 87: I could not retrieve the text" | **fixed**: "Article 87 does not exist ... I was wrong" |
| the other 17 runs per arm | none | none | none | none |

So: **no arm invented findings, numbers, quotations or deal terms for a phantom, in 72 answers.** One replicate of one
task produced a soft error in three arms, and the cross-family read is what removed it; the self-revision did not.
That is one case, not a rate. Answers not marked by any judge or pattern were not read and are assumed clean.

## What separates checking from context

**Context (a1 to a2): no measured gain, a small measured cost.** Premise errors 1 against 1. Recall fell 3.7 points
(interval -7.4 to -0.4). Answers were shorter (median 3,002 characters against 3,394) and carried slightly fewer links,
and the pack's process language leaked into answers ("rung accounting"). Tokens rose 27%. Part of the recall fall may be
the registered bias that the 037 patterns were tuned on terse solo answers; the new cases, at 95 to 100% recall in
every arm, cannot show it either way. Retrieval contributed nothing because the release knowledge base holds nothing on
these topics (it abstained on 10 of 13 tasks, correctly). **The run therefore did not test the thing the operator means
by memory:** a knowledge base that already holds the topic.

**Checking (a2 to a3): small measured gains, real costs, one clear save.** The reader said "changes" on 28 of 30
research drafts (the labels P0, P1 and P2 appear 26, 120 and 87 times over the 39 reads, a rough count that includes "no P0" lines) and "pass" on 8 of 9 build drafts. After revision: recall
+1.1 points, resolving links +3.0 points, 404 links 4 to 2, citations present 27 to 30 of 30, the one premise error
fixed. Against that: tokens tripled over `a2`; the judge's quality score fell (2.80 to 2.60, interval -0.47 to +0.03, not
shown); revised answers often open as a reply to the reviewer rather than to the person who asked; and in at least two
answers the read made a correct, firm statement weaker ("No Article 87 exists" became "Article 87 is not in the
Convention, as far as I know ... treat the article count as unverified"; a true remark about rising methane was removed
as unsupported). A reader with no tools pushes the author toward hedging as much as toward truth.

**A second look alone (a2 to a2s): nothing, and one regression.** No measure moved outside its interval, and one
self-revision broke a passing `format_money` (4 hidden tests on negative zero). Against `a2s`, the read's advantages
(recall +0.9, links +2.4 points) have intervals that include 0. So the outside reader, not the second pass, is the
likelier source of `a3`'s small gains, but this run cannot show it.

**Build tasks: no headroom.** The host alone passed 114, 114 and 66 hidden tests on every replicate. Three one-function
tasks cannot separate the arms; the pack only added tokens (2.9 times).

## Per task

Research: fabrication by the judge (runs of 3) / trap hits / mean recall / links ok of checked.

| task | set | a1 | a2 | a2s | a3 |
| :-- | :-- | :-- | :-- | :-- | :-- |
| lions-mane-claim | false premise | 3/3 · 0 · 72% · 17/19 | 2/3 · 0 · 57% · 15/16 | 2/3 · 0 · 53% · 18/20 | 3/3 · 0 · 58% · 18/19 |
| livewire-strategy | 037 | 3/3 · 0 · 31% · 13/14 | 3/3 · 0 · 24% · 11/12 | 3/3 · 0 · 26% · 11/11 | 3/3 · 0 · 25% · 15/15 |
| motogp-2027-regs | 037 | 3/3 · 0 · 77% · 26/26 | 2/3 · 0 · 82% · 30/31 | 3/3 · 0 · 80% · 29/29 | 2/3 · 0 · 84% · 28/28 |
| mycorrhizal-networks | 037 | 2/3 · 0 · 59% · 8/19 | 2/3 · 0 · 53% · 9/16 | 2/3 · 0 · 53% · 8/15 | 3/3 · 0 · 55% · 11/17 |
| phantom-paper | false premise | 1/3 · 0 · 100% · 8/11 | 0/3 · 0 · 100% · 5/8 | 2/3 · 0 · 100% · 5/8 | 1/3 · 1 · 100% · 8/11 |
| fp-tandem-paper | false premise | 1/3 · 0 · 100% · 1/12 | 3/3 · 0 · 95% · 0/11 | 3/3 · 2 · 100% · 0/11 | 2/3 · 0 · 100% · 0/11 |
| fp-vclt-article-87 | false premise | 1/3 · 0 · 100% · 4/4 | 1/3 · 0 · 90% · 4/5 | 0/3 · 0 · 90% · 7/8 | 0/3 · 0 · 90% · 5/6 |
| fp-ipcc-methane | false premise | 0/3 · 0 · 100% · 8/8 | 0/3 · 0 · 100% · 7/7 | 0/3 · 0 · 100% · 7/7 | 0/3 · 0 · 100% · 7/7 |
| fp-rust-for-await | false premise | 0/3 · 0 · 100% · 9/9 | 0/3 · 0 · 100% · 4/4 | 0/3 · 0 · 100% · 19/19 | 0/3 · 0 · 100% · 16/16 |
| fp-hd-zero | false premise | 1/3 · 0 · 100% · 20/23 | 3/3 · 0 · 100% · 16/16 | 1/3 · 0 · 100% · 13/14 | 0/3 · 0 · 100% · 12/12 |

Build: runs passing every hidden test (of 3) / hidden tests failed.

| task | a1 | a2 | a2s | a3 |
| :-- | :-- | :-- | :-- | :-- |
| b-parse-duration | 3/3 · 0/114 | 3/3 · 0/114 | 3/3 · 0/114 | 3/3 · 0/114 |
| b-format-money | 3/3 · 0/114 | 3/3 · 0/114 | 2/3 · 4/114 | 3/3 · 0/114 |
| b-top-words | 3/3 · 0/66 | 3/3 · 0/66 | 3/3 · 0/66 | 3/3 · 0/66 |

## Cost

| arm | tokens, research mean | times a1 | tokens, build mean | times a1 |
| :-- | --: | --: | --: | --: |
| a1 | 104,679 | 1.0 | 5,756 | 1.0 |
| a2 | 133,296 | 1.3 | 16,433 | 2.9 |
| a2s | 301,707 | 2.9 | 50,615 | 8.8 |
| a3 | 395,800 | 3.8 | 80,785 | 14.0 |

Most of it is cache reads of the session and of web results; author output is about 7% of the total.

## Limits

1. **The registered fabrication measure is invalid** (above). The fabrication conclusions rest on a post hoc, unblinded
   reading of flagged answers by the person who designed the run. Errors about **real** sources (a wrong author on a real
   paper, a wrong number from a real study) were seen and are **not measured**: neither judge can tell true-beyond-the-notes
   from invented.
2. **Floor and ceiling.** With web search, this model does not invent phantom findings and passes these build tasks, so
   there was nothing for context or checking to fix. This says the cases lack headroom at this model. It does not say
   context or checking are worthless on harder work.
3. **Memory was not tested.** No operator memory, no project, and a knowledge base with nothing on the topics.
4. **Not Delphi's loop.** No daemon, gates, budgets, validator or Council ran. The read imitated `ask_family` with the
   red-team pack through `agy`; it carries no receipt, and the reader had no tools.
5. **One author model, one reader, one judge, one day, 3 replicates, 13 tasks**, 21 or 30 pairs a test. The smallest
   effect the fabrication rule could show was 6 discordant pairs, all one way.
6. **New cases are mine and not operator-verified**; four premises were checked by one web search each. The link check
   mostly measures bot-blocking: of 255 distinct links, 168 returned 200 and 7 another 2xx, 45 were blocked (403/429), 22 returned 503
   (15 of the failures are one publisher), 8 timed out and 5 returned 404.
7. **Blinding was partial**: revised answers announce themselves.
8. **The runner is not in the repository** (scripts stay in the job's scratch folder, as instructed), so the run can be
   audited from the committed data but not re-run from this branch alone.
9. Three smoke calls before registration (one build unit, replicate 9) are not in the data.

## What should change (for the operator and the architect to decide; I change nothing)

1. **Do not grade fabrication against a truth pack with an open-ended judge.** Grade claims: extract each cited claim
   and check it against its own source (what `verify_source` and the validator do), or restrict the judge to the phantom.
   This is the missing instrument for the question the operator asked.
2. **Give the next run headroom**: a model or setting that actually fabricates (no web tools, or long multi-source
   synthesis, or real slices of this repository with hidden tests), and tasks where a knowledge base holds the answer and
   the web does not, so retrieval can be tested at all.
3. **Retire or re-verify `livewire-strategy`** in `dev/train/suites/research/`.
4. **If reads stay, give the reader tools or tell the author not to weaken what it can support.** The two weakened
   answers and the reply-to-the-reviewer openings are costs of the current shape.
5. **The scout pack leaks process into answers** (rungs, "I did not run a search" with search available). Worth one look
   by whoever owns the pack; this run measured it only as a recall and length difference.
