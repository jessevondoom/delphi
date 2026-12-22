---
id: pilot-spec-consolidation-governance-results
title: "Spec consolidation, second trial area (governance): results"
author: orchestrator
timestamp: 2026-12-22T20:29:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-22-spec-consolidation-governance
tags: [pilot, specs, governance]
---

# Second trial area, governance: results

**The trial failed.** It missed two of the five pass marks set before drafting, and all five were needed. The full rewrite should not go ahead on this evidence.

Nothing here is approved. The four source specs remain the authority.

## Against the pass marks

| # | Result | Evidence |
| :-- | :-- | :-- |
| G1, every clause has a verdict and every citation resolves | **Pass** | 822 of 822 clauses; 0 unknown citations |
| G2, no loss left unlisted, and no high-severity loss after the first repair | **Pass** | After the first repair the checkers found one medium and two low gaps, none high. All are repaired |
| G3, the exam, taken once | **Fail** | Old text 80 and 80 of 80; new text 74 and 73. On authority questions, 20 and 20 against 18 and 18 |
| G4, at most half the words | **Fail** | 16,335 words against 26,742: 61% |
| G5, at least 15 of 18 planted faults caught | **Pass** | 17 of 18 |

The ten edits in `repairs-2.json` were taken from the source text after the checks and the exam. Nobody else has checked them, and the exam was not retaken.

## What the exam found

Six questions lost marks on the new text:

| Question about | What was missing | Kind |
| :-- | :-- | :-- |
| Usage check | why two kinds of call are left out | Real loss, missed by the clause checkers |
| Daily dependency check | how the operator learns of a failure | Real loss, missed by the clause checkers |
| Builders and typos in specs | half of the reason for the ban | Real loss, missed by the clause checkers |
| Charter size | the measured room left by the last change | History, left out on purpose |
| Persona switch | behaviour of an interim stage that has passed | Superseded, left out on purpose |
| Agent-seat check | nothing; one reader added a false remark | Reader error |

The three real losses matter most. Both rounds of checkers marked those clauses as kept, although they caught 17 of 18 planted faults. **Planted faults measure whether checkers notice a missing rule. They do not show that checkers notice a missing reason.** Leaving out the other three questions would not have made the exam a pass.

## Compared with the daemon

| | Daemon | Governance |
| :-- | :-- | :-- |
| Old text, words | 30,277 | 26,742 |
| New text, share of the old | 50% | 61% |
| Clauses that lost something in the first draft | 6.2% | 3.5% |
| Planted faults caught | 15 of 18 | 17 of 18 |
| Tokens saved by a reader in the exam | about half | about 22% |
| Conflicts found | 10 | 8 |
| Subagent tokens used | 3.8 million | 2.4 million |

- Telling the author from the start to keep reasons nearly halved the first-draft loss rate. It did not remove the problem.
- Governance shrinks less because much of it is exact rules and test cases, mainly host artifact capture and the acceptance checks. Tightening the wording saved 327 words and lost three details, since restored.

## Which specs change most

Over the 30 days to 2026-12-22, 25 of 164 numbered specs received 81% of the spec commits. 75 specs, about 223,000 words, were not touched. Any further work should follow that, not cover everything.

## Recommendation

1. **Do not rewrite all the specs.** The gain falls as the text gets denser, and small losses get past the checks.
2. **Settle the 18 conflicts and open questions** the two trials found. They are real today, they mislead agents today, and fixing them needs only short amendments. Rough effort: 15 to 25 programmer hours.
3. **Decide on the daemon by itself.** It is the area where a rewrite clearly paid: half the reading for the same answers after repair. Finishing it needs the sections the pilot left out. Rough effort: 30 to 40 programmer hours.
4. **Leave governance as it is,** apart from its eight conflicts.
5. **For the busiest large specs** (058, 135, 138b), consider a lighter step first: move history, review records and completed slices out of the main text into an appendix, without rewording any rule. This is untested. It would keep every rule's exact words, which removes the risk that failed this trial.

## Limits

- All agents were from one model family.
- One exam of 40 questions samples the text. It does not cover it.
- Sections 6E, 6F and 6H of spec 001 were out of scope.

## Files

- `governance.md`: the consolidated text, a trial draft.
- `units/` and `map/`: the old text by clause, and the final verdict for each.
- `first-draft-losses.json`, `repairs-1.json`, `repairs-2.json`: what was lost, and every edit.
- `evidence/`: both rounds of verdicts, planted faults, the exam, anonymous answers and marks.
