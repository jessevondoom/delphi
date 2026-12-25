---
id: pilot-spec-consolidation-results
title: "Spec consolidation pilot: results"
author: orchestrator
timestamp: 2026-12-22T19:15:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-22-spec-consolidation-pilot
tags: [pilot, specs, daemon]
---

# Spec consolidation pilot: results

**Rewriting is feasible, but only with independent checking and repair, and it will not produce ten short specs.** The final daemon text has no known loss across 849 clauses. It is half the length of the text it replaces, not the third we aimed for.

Nothing here is approved. The eight source specs remain the authority.

**Update, 2026-12-22:** the second trial area, governance, failed two of its five pass marks. Its recommendation replaces the one below: [`RESULTS.md`](../2026-12-22-spec-consolidation-governance/RESULTS.md).

## Against the criteria

| # | Result | Evidence |
| :-- | :-- | :-- |
| P1, every clause has a verdict and every citation resolves | **Pass** | 849 of 849 clauses; 0 unknown citations |
| P2, no loss left unlisted | **Pass, after repair** | 534 clauses kept, 244 not rules (history, reasoning, headings), 64 named as staying in their own specs, 7 overridden by later approved text |
| P3, exam | **Failed on the first exam, passed on the second** | Exam 1, after one repair: old text 60 and 60 of 60, new text 54 and 54. Exam 2, new questions after a second repair: all four 60 of 60 |
| P4, at most a third of the words | **Fail** | 15,183 words against 30,277: 50% |

The last six small edits came after the final recheck. The orchestrator took them from the source text; nobody else has checked them. The second exam was taken before the last 14 edits.

## What went wrong on the way

- **First draft:** 37 of 594 rule-bearing clauses (6.2%) had lost something: 14 medium, 23 low, none high.
- **After the first repair:** a fresh pass found six more low-severity gaps. The first exam showed the more important pattern: a prohibition was kept, but its reason or its strength was dropped. Three of the five questions that lost marks were of this kind. A fourth was about installing, which the draft had left in spec 154 on purpose.
- **Second repair:** 128 edits, adding about 2,000 words. A checker then found eight edits, across the first two repairs, that said more than the sources. All were corrected.
- **Final recheck:** of the 178 clauses that had been flagged, repaired or used for planted faults, three low-severity details were missing. All were added.

## How far to trust the check

- 18 faults were planted in a copy of the draft. Fresh checkers caught 15. For two of the three missed, the checkers' notes say another rule still carried the point. One was a plain miss.
- One checking pass is therefore not enough, and some small losses may remain. "No known loss" is not "proven no loss".
- All writers, checkers, readers and graders were from one model family. A second family could see different gaps.
- Everyone scored full marks on the second exam, so it cannot show small differences.
- Parts of 005, 104, 136 and 154 were out of scope. With headers, that is about 26,000 of the eight files' 56,058 words. A real daemon spec must account for them.
- Code was read only to describe conflicts. This does not show that the code follows the specs.

## What it gains

- One place to read the daemon rules instead of eight.
- Readers spent about 103,000 tokens on the second exam with the new text, against 183,000 to 207,000 with the old.
- The rewrite exposed ten conflicts and open questions between approved specs (`daemon.md` section 17). They exist today, whether or not this work goes on.

## Size of the full work

Measured: 165 spec files, 161 of them approved, 1.17 million words. The pilot's eight files are 4.8% of that.

The rest is extrapolated from one area, so treat it as rough:

| | Estimate | Basis |
| :-- | :-- | :-- |
| Final length | 315,000 to 585,000 words | 27% of the files if the unexamined sections add nothing; 50% if they shrink like the rest |
| Number of specs | about 20 to 40, not ten | at about 15,000 words each, the size of this one |
| Model use, same method | about 80 million subagent tokens | the pilot used 3.8 million |
| Model use, without the exams | about 45 million | the exams took 1.7 million of the 3.8 |
| Conflicts to decide | possibly 200 | ten in this area; other areas may differ a lot |

A cap of 5,000 words per spec and "no loss" cannot both hold. The acceptance checks alone are 2,199 words here.

## Recommendation

1. **Go one area at a time, never as one switch.** Each new spec replaces its old ones only when the operator approves it.
2. **Finish the daemon first.** Settle the ten conflicts, add the out-of-scope sections, then take it through normal review and approval.
3. **Drop the 5,000-word cap.** Use about 15,000 words, with acceptance checks in a separate part that a reader can skip.
4. **Keep the method:** an independent loss check, repair, a second check with planted faults, and a check that repairs add nothing. Tell the author from the start to keep the reason with every prohibition. Use another model family for one of the checks.
5. **Do one more area, unlike the daemon, before committing to all of them.** Governance is a good test. Stop if a high-severity loss survives repair.

## Decisions for the operator

- Continue with the daemon as a real spec, on these terms?
- The ten conflicts. C-4 comes first: settle it before spec 155 is built. C-3 affects whether the app's list and host calls work while an unsandboxed command runs.

## Files

- `daemon.md`: the consolidated text, a pilot draft.
- `units/`: the old text, clause by clause.
- `map/`: the final verdict for each clause.
- `repairs.json`, `repairs-2.json`, `repairs-3.json`, `repairs-4.json`: every edit after the first draft.
- `evidence/`: earlier verdicts, planted faults, both exams, the anonymous answers and the marks.
