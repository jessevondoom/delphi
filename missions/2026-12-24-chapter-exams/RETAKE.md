---
id: chapter-exams-retake-2026-12-24
title: "Retake of the meaning exams on the two repaired chapters"
author: investigator
timestamp: 2026-12-24T23:30:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-24-chapter-exams
tags: [spec-rewrite, exam, research]
---

# Retake of the meaning exams on the two repaired chapters

The operator approved the retake in their own turn: the investigator, whom they named by its display name, "then retakes the exam". This is a measurement. It approves nothing, and the numbered specs stay in force.

The chapters read are the repaired ones at `a0afc4262` (branch `spec-rewrite-exam-repair`, draft PR #1481). The questions and answer keys are the first exam's, unchanged. The first exam is [`REPORT.md`](REPORT.md).

## Result

**approving-a-spec passes, by one mark. claims-and-finishing fails, by one mark.** The pass mark is the new score plus the marks lost to review decisions, against the old score from the first exam.

| Chapter | Old text (first exam) | New, first exam | New, retake | Retake, plus decision changes | Pass |
| :-- | --: | --: | --: | --: | :-- |
| claims-and-finishing | 140 / 152 | 112 | 137 | 139 | **No** (1 short) |
| approving-a-spec | 157 / 168 | 134 | 150 | 158 | **Yes** (1 over) |

By reader, claims: 69 and 68. Approving: 75 and 75.

| Chapter | Kept | Changed by decision | Lost | Unclear |
| :-- | --: | --: | --: | --: |
| claims-and-finishing | 33 (was 24) | 1 (was 2) | 1 (was 4) | 3 (was 8) |
| approving-a-spec | 34 (was 28) | 5 (was 3) | 0 (was 3) | 3 (was 8) |

All seven sentences the first exam listed as lost now score full marks on the new text. One loss remains, in claims (C04-2). It was there in the first exam too, filed as unclear.

**Both margins are smaller than the grader's own variation, so neither verdict is firm.** See "How far to trust the margins".

## What is still short

### claims-and-finishing

| Q | Old | Retake | Class | What is short |
| :-- | --: | --: | :-- | :-- |
| C04-2 | 4 | 2 | **lost**, low | The `F3` label is back, and both readers now give the rule. The order is still missing: the old text says the writer-seat spec comes after F4 ("gated on F4", `135/1.1#2`, `135/8#4`). CLAIM-138 says only "deferred to their own spec" |
| C12-1 | 4 | 2 | decision | A builder with no claim is checked for the trailer only. Review g5-d15 (operator). Unchanged |
| C01-1 | 4 | 2 | unclear | The key covers only 4.4 (claims stay in one home). Section 14.11 of the same old text replaced that with remote claim refs, and the chapter states 14.11. Unchanged; not a loss |
| C15-1 | 4 | 2 | unclear | History. Both readers now find the rule under the `T2` label. They say the text describes no mismatch, which is true: the chapter states the settled rule and not that AC-89 once said otherwise |
| C15-2 | 2 | 0 | unclear | History, as C15-1. The reason is kept (the file shows unfinished slices). The record of a question to the operator and a recommendation is not |

Restoring "after F4" in CLAIM-138 is worth 2 marks and would take claims to 141 of the 140 needed.

C15-1 and C15-2 ask about a correction's history. The rewrite drops history on purpose (its records list those sections as dropped, "history"). No fourth class exists for that, so they stay "unclear". If dropped history counted as a decision, claims would pass by 3.

### approving-a-spec

| Q | Old | Retake | Class | What is short |
| :-- | --: | --: | :-- | :-- |
| A01-1 | 4 | 2 | decision | Both readers now find `R4` and its deferral (APPR-10). The marks lost are for saying the tracker row is closed as dropped and that no written trigger exists. That is APPR-11, review g5-d07 (followed), which replaced `133/2.4#2` to `#4` |
| A12-1 | 4 | 2 | decision | APPR-58, review g5-d04 (operator). Unchanged |
| A12-2 | 3 | 2 | decision | APPR-59, review g5-d03 (operator). Unchanged |
| A14-1 | 4 | 3 | decision | One reader added that the operator may accept a Panel at any time: APPR-58, review g5-d04 |
| A16-2 | 4 | 2 | decision | Review g5-c05 (followed). Unchanged |
| A04-2 | 4 | 3 | unclear | Kept as APPR-1. One reader left out that a spec starts at `status: draft` |
| A05-2 | 4 | 2 | unclear | Both readers now quote the restored label and the unchanged routing. The grader wanted the handoff field described as an existing field that stays as designed |
| A08-2 | 4 | 2 | unclear | APPR-27 has the sentence ("The waiver remains because approval is the operator's, and it is quoted so that it is visible"). Both readers left it out again |

**The pass depends on two calls of mine.** In the first exam A01-1 and A14-1 were "unclear": the readers found nothing, or one left a fact out. In the retake the readers found the rules, and the marks they lost are for stating what reviews g5-d07 and g5-d04 decided. I moved both to "changed by decision" (3 marks). Without that move approving scores 155 against 157 and fails by 2. Nobody has checked this classification.

## What changed per question

Questions not listed scored the same on the new text in both exams.

| Q | Old | New, first | New, retake | Class, first | Class, retake | Repair that touched it |
| :-- | --: | --: | --: | :-- | :-- | :-- |
| C03-2 | 3 | 2 | 3 | unclear | kept | none; readers found the row |
| C04-2 | 4 | 2 | 2 | unclear | lost | `F3` label |
| C07-2 | 2 | 0 | 4 | lost | kept | sentence restored (CLAIM-33) |
| C09-2 | 4 | 2 | 4 | lost | kept | sentence restored (CLAIM-90) |
| C10-1 | 4 | 2 | 4 | unclear | kept | `OD-5` label |
| C12-2 | 2 | 2 | 4 | kept | kept | none |
| C13-2 | 4 | 2 | 4 | unclear | kept | none; readers found CLAIM-126 and CLAIM-127 |
| C14-1 | 2 | 2 | 4 | kept | kept | none |
| C14-2 | 4 | 2 | 4 | decision | kept | none; see the note below |
| C15-1 | 4 | 0 | 2 | unclear | unclear | `T2` label |
| C18-1 | 4 | 2 | 4 | lost | kept | sentence restored (CLAIM-146) |
| C19-1 | 4 | 2 | 4 | lost | kept | sentence restored (CLAIM-149) |
| C19-2 | 1 | 0 | 2 | unclear | kept | `K2` label |
| A01-1 | 4 | 0 | 2 | unclear | decision | `R4` label |
| A01-2 | 4 | 2 | 4 | unclear | kept | `scope-creep-detection` label |
| A02-2 | 4 | 2 | 4 | lost | kept | template line restored |
| A04-2 | 4 | 2 | 3 | unclear | unclear | none |
| A05-1 | 4 | 2 | 4 | lost | kept | sentence restored (APPR-26) |
| A08-1 | 4 | 3 | 4 | unclear | kept | none |
| A09-1 | 3 | 2 | 4 | unclear | kept | none |
| A14-1 | 4 | 3 | 3 | unclear | decision | none |
| A18-2 | 4 | 0 | 4 | lost | kept | sentence restored (APPR-71) |

C14-2 is a rule a review changed (g5-d15: no gate receipt asked for now). The chapter's text for it did not change in the repair, and the retake grader gave it full marks where the first grader gave half. That is grader variation, not a repair.

## How far to trust the margins

The retake's grader marked the first exam's old-text answers again, mixed blind with the new ones. Those answers are word for word the same as before.

| Chapter | Old answers, first grader | Same answers, retake grader |
| :-- | --: | --: |
| claims-and-finishing | 140 | 149 |
| approving-a-spec | 157 | 158 |

On claims the retake grader was 9 marks more generous to the same answers. Five questions moved from 2 or 3 to 4, among them C07-2, C12-2, C14-1 and C15-2. The margins being judged are 1 mark each.

Against the retake grader's own marks of the old answers, which is the like-for-like comparison:

| Chapter | Old, remarked | Retake, plus decision changes | Pass |
| :-- | --: | --: | :-- |
| claims-and-finishing | 149 | 139 | No (10 short) |
| approving-a-spec | 158 | 159 | Yes (1 over) |

So approving passes either way, each time by 1 and only with my two reclassifications. Claims fails either way. On the like-for-like comparison the claims gap is 9 marks of "unclear" (C01-1, C15-1, C15-2 and one mark on C03-2) and 2 marks lost (C04-2). The "unclear" marks are a faulty key and dropped history, not rules missing from the chapter.

The task set the old score from the first exam as the bar, so the headline uses it.

## Citations: the four changed ids do not resolve

The repair changed four citations in approving-a-spec from the `~` form to `NNN/section#n`. **None of the four resolves against the rewrite's own unit ids. The rewrite's records expect the `~` form.**

| Repair wrote | Rule | The rewrite's id for that clause |
| :-- | :-- | :-- |
| `153/14#88` | APPR-46 | `153/14~Review-of-2026-12-11-f_2#3` |
| `153/10#5` | APPR-66 | `153/10~Options-considered#3` |
| `153/10#6` | APPR-70 | `153/10~Options-considered#4` |
| `153/10#4` | APPR-70 | `153/10~Options-considered#2` |

- The four new ids are the first exam's own clause numbers (`evidence/old-text-approving.md`). My splitter numbers straight through an unnumbered heading. The rewrite's splitter starts a `~slug` section there, so in its units section `153/10` has only `#1` and `#2`, and `153/14` has no `#88`.
- The first exam said the `~` citations "should be checked by hand". That was a limit of my splitter, not a fault in the chapter. The `~` ids were right.
- Before the repair, all 422 citations in claims and all 286 in approving resolved against the rewrite's units. After it, claims still resolves in full, and approving has these four unresolved (`evidence/retake-citation-check.json`).
- `records/approving-a-spec.json` on `spec-rewrite` names the sections `153/10~Options-considered` and `153/14~Review-of-2026-12-11-f_2`, and its `unknown_citations` list is empty. With the new ids the rewrite's record builder would report four unknown citations.
- The rewrite's unit files are not committed. I read them from the rewrite session's scratch folder.

**What should change:** put the four citations back to the `~` form.

## Did the repair change any rule beyond its list

No. `git diff origin/spec-rewrite a0afc4262` (base `1eea32fd8`) touches two files, 16 lines each way, and nothing else. `DECISIONS.md` is untouched. Every change is one of three kinds:

- **Seven restored sentences**, each checked against its source clause: CLAIM-33 (`135/14.11#12`), CLAIM-90 (`135/15.2#14`), CLAIM-146 (`135/22.7#3`), CLAIM-149 (`135/22.9#6`), the report template's Deviations line (`133/2.1.1#2`), APPR-26 (`134/1.1#2`, citation added) and APPR-71 (`153/13.2#40`). Each says what its source says. None adds a permission or removes a refusal.
- **Eight old labels** in brackets: F3, T2, K2, OD-5, R4, A3-V1, `scope-creep-detection`, and "no change to `specs/001` or `specs/003`".
- **Four citation ids**, covered above.

Three small points, none a rule change:

1. "(old label: T2)" sits on "a stop that finds the slice finished writes no row". In the old text T2 is the slice that built the stop check (`135/18.1#2`), not a name for that rule. The label did help the readers find it.
2. The sentence added to APPR-71 carries its own status tag, `(draft, not approved)`, after the rule's `(approved, not built)`. That is correct, since `153/13.2` is draft amendment 153-A3. APPR-84 already stated most of the same order.
3. APPR-26 now says the drift amendment pointed `reviewed_by` enforcement at the deferred check of APPR-10. APPR-11 says that check's tracker row is closed as dropped (g5-d07). Both are true to their sources; a reader may want one clause joining them.

## Method

1. **Readers.** Four fresh Claude subagents, two per chapter, each given one text file and the questions without keys, under the first exam's reader brief word for word. The texts are the two chapter files at `a0afc4262`.
2. **Old scores.** Reused from the first exam (`evidence/exam-result-<chapter>.json`). No old-text reader was run again.
3. **Marking.** One fresh Claude grader per chapter, under the first exam's grader brief word for word. So that the grader stayed blind, each question carried four answers under shuffled labels: the two new ones and the first exam's two old-text answers. Only the marks of the new answers count toward the score. The marks of the old answers are the variation check above.
4. **Classifying.** As before: each question where the new text scored below the old was checked against the repaired chapter and `DECISIONS.md`.

## Limits

- **The grader varies by more than the margins.** One more grading pass would show which grader is the outlier. I did not run it.
- One family: the chapters, the readers and the graders are all Claude. Only the questions came from another family.
- Two readers per chapter and one sitting. Both readers of a chapter often miss the same thing, so they are not independent draws.
- The classification is mine and unchecked, and approving's pass rests on it.
- The questions sample about a fifth of each chapter's sources, so a pass here is not a full check.

## What should change

Proposals for the architect; I changed no chapter.

1. Put the four citations back to the `~` form.
2. Add "after F4" to CLAIM-138 (`135/1.1#2`, `135/8#4`).
3. Decide whether a chapter records that a rule was corrected (C15-1, C15-2). If dropped history is a decision, record it with a review id so an exam can count it.
4. Optional: move the T2 label to the stop check itself.

## Files

- `evidence/retake-answers-blind-<chapter>.json`, `evidence/retake-who-<chapter>.json`, `evidence/retake-marks-<chapter>.json`: the anonymous answers, the key to the labels (`y1`, `y2` are the retake's readers; `x1`, `x2` are the first exam's old-text readers), and the marks
- `evidence/retake-result-<chapter>.json`: scores by reader, the first exam's scores beside the retake's, and the classification of each question
- `evidence/retake-citation-check.json`: the citation check before and after the repair
