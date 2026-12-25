---
id: chapter-exams-2026-12-24
title: "Meaning exams on two rewritten chapters: claims-and-finishing and approving-a-spec"
author: investigator
timestamp: 2026-12-24T22:00:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-24-chapter-exams
tags: [spec-rewrite, exam, research]
---

# Meaning exams on two rewritten chapters

The operator approved this exam and the other family's tokens for it in their own turn: "yes to B and to all 4 of your questions". This is a measurement. It approves nothing, and the numbered specs stay in force.

## Result

**Neither chapter passes.** A pass means the new text scores at least as well as the old once the marks lost to review decisions are added back. Both chapters fall short of that.

| Chapter | Questions | Old text | New text | New, plus decision changes | New, plus decision changes and unclear items | Pass |
| :-- | --: | --: | --: | --: | --: | :-- |
| claims-and-finishing | 38 | 140 / 152 (92%) | 112 / 152 (74%) | 116 | 132 | **No** |
| approving-a-spec | 42 | 157 / 168 (93%) | 134 / 168 (80%) | 139 | 154 | **No** |

Each question was worth 2 marks per reader, and each text had two readers, so a question is worth 4 marks per text. By reader, claims: old 70 and 70, new 56 and 56. Approving: old 78 and 79, new 67 and 67.

| Chapter | Kept | Changed by decision | Lost | Unclear |
| :-- | --: | --: | --: | --: |
| claims-and-finishing | 24 | 2 | 4 | 8 |
| approving-a-spec | 28 | 3 | 3 | 8 |

The gap is mostly **unclear** items, not losses. On these the rule is in the new text, but the readers did not find it. On 9 of the 16, the question named a label from the old spec that the rewrite renamed or dropped: F3, T2, K2, OD-5, R4, A3-V1, `scope-creep-detection`, "specs/001 and 003 unchanged". Even if every unclear item counted as kept, both chapters would still fall short. The real losses cost claims 8 marks and approving 8 marks.

**No loss is high or medium severity. No tested rule widens authority without a review id.**

## Losses

All are low severity: none removes a prohibition, a refusal or an authority limit.

| Q | Rule (new) | Old clause | What is missing | Severity |
| :-- | :-- | :-- | :-- | :-- |
| C07-2 | CLAIM-33 | 135/14.11#12 | The evidence for custom claim refs on GitHub: two HTTPS creates and leased deletes observed; the REST reference; take-over, sweep and SSH not verified; GitHub's rulesets for `main` and the conflict-label workflow do not see refs outside `refs/heads`. The authority half and the branch fallback are kept | low |
| C09-2 | Preflight section (CLAIM-85 on) | 135/15.2#14 | Why preflight is not gate-changing: it calls the merge module's public functions and reuses `merge::forge::Gh`, so no file under `merge/**` changes, and it adds no spawn site | low |
| C18-1 | CLAIM-146 | 135/22.7#3 | "CI's trailer step is unchanged". CLAIM-145 (keys are ignored by merge, preflight and the stop check) and the operator merging `deny.toml` at a terminal are kept | low |
| C19-1 | CLAIM-149 | 135/22.9#6 | The reason a message cannot act on a key: "no message field reaches" the CLI. The rule itself is kept | low |
| A02-2 | APPR-17 template | 133/2.1.1#2 | The report template's Deviations line no longer points to specs/134; it keeps GOVERNANCE §1.4 only | low |
| A05-1 | APPR-10, APPR-23, APPR-26 | 134/1.1#2 | That the drift amendment added no code, and that mechanical enforcement of `reviewed_by` was pointed at the deferred 133 §2.4 check (since overtaken by the 153 verifier) | low |
| A18-2 | APPR-71 | 153/13.2#40 | Where A3-V1 sits in the build order (before L1 exposes approvals, before CI1 makes `spec_review.rs` a gate path) and its fixture-record fallback when R1 is unbuilt | low |

## Changed by decision

| Q | Rule (new) | What changed | Review |
| :-- | :-- | :-- | :-- |
| C12-1 | stop check, line on a builder with no claim | Trailer only. The old text checked the trailer and the gates | g5-d15 (operator) |
| C14-2 | CLAIM-124, CLAIM-81 | The stop check no longer asks for a gate receipt for now | g5-d15 (operator) |
| A12-1 | APPR-58, APPR-62 | The operator may accept a Panel even when another family could review. `why_unavailable` is recorded only when there is a reason. The old text needed a reason from the closed list | g5-d04 (operator) |
| A12-2 | APPR-59 | `covers_to` is always on a waiver, not only for a delta. Also in the old text at 153/13.2#13 | g5-d03 (operator) |
| A16-2 | APPR-63 | An unresolved asking family gets a Panel suggested only. The old text said council or panel | g5-c05 (followed) |

A12-1 widens what counts as approval evidence. It widens the operator's discretion only: an agent gains nothing, and the record still says it was a Panel. The operator decided it.

## Unclear

| Q | Why unclear |
| :-- | :-- |
| C01-1 | The key covers only 4.4 (claims stay in one home). Section 14.11 of the same old text superseded that with remote claim refs, and the new text states 14.11 |
| C03-2 | The AC table says the claim warning reads both row shapes; readers missed it |
| C04-2 | Kept as CLAIM-138 without the "F3" label; only "after F4" is gone |
| C10-1 | Kept as CLAIM-91 and the gate-file reason; the "OD-5" label is gone |
| C13-2 | Kept as CLAIM-126 and CLAIM-127; readers missed them |
| C15-1, C15-2 | History. The T2 mismatch is resolved in the new text, with the recommended reason (no row for a finished slice) |
| C19-2 | Poor question. K2 is renamed "the second stage", and old readers also scored 1 of 4 |
| A01-1 | Kept as APPR-10; the audit label "R4" is gone |
| A01-2 | Kept as APPR-16 ("so that no manifest widens"); the skill's name is gone |
| A04-2 | Kept as APPR-1; readers missed it |
| A05-2 | Kept as APPR-23; readers wanted the spec numbers |
| A08-1 | Kept as APPR-22; one reader missed it |
| A08-2 | Kept as APPR-27 ("because approval is the operator's"); readers missed it |
| A09-1 | Partly kept (intro, APPR-33); one old reader missed the same facts |
| A14-1 | One new reader omitted what the other gave in full |

Two answer keys were wrong or incomplete against the source: C06-1 (a lease failure is handled in 14.11) and A20-2 (`model_mismatch`). Both scored equal on the two texts and are counted as kept.

## Authority check

- I scanned every numbered rule in both chapters for one with no source citation and no review id. There are none. CLAIM-10 and CLAIM-17 carry their citations in their lists and tables.
- Rules that cite only review ids: CLAIM-150 (g5-d18), APPR-85, APPR-86 (g5-d01), APPR-87 (g5-c04), APPR-89 (g3-d19, g3-d25), APPR-90 (g3-d12). Each has its review id.
- APPR-70 cites `153/10~Options-considered#n`, and one rule cites `153/14~Review-of-2026-12-11-f_2#3`. These ids are not in the `NNN/section#n` form, and my clause splitter could not resolve them. They should be checked by hand.
- The questions only sample the chapters, so this is not a full check for widened authority.

## Method

The governance trial's exam (`missions/2026-12-22-spec-consolidation-governance`, on its branch) was copied: 2 old and 2 new readers per question, with marks of 0, 1 or 2 given blind. Its scripts had been removed from that branch, so I wrote new ones outside the repository.

1. **Old text.** I split specs 133, 134, 135 and 153 at main `0c93d5796` into clauses, using the trial's unit rule. On spec 134 the split matched the trial's units for all 71 clauses. The old text for each chapter is the clauses that chapter cites, in source order: 422 clauses and 16,526 words for claims, 282 clauses and 9,797 words for approving (`evidence/old-text-*.md`). Every citation resolved. The new chapters run 15,040 and 8,890 words.
2. **Questions from the other family.** The seat was `ask_family` with `seat: red-team` and `family: openai`. Every receipt shows gpt-6.2-sol, served family openai, cross-family. A context pointer to a file in this worktree could not be read by the seat (t_0266), so I put the excerpts inline, within the 2,000-character limit. I chose 19 to 21 excerpts per chapter, of about 1,500 characters each. Each section got a share by the square root of its size, and within a section I took the excerpts densest in prohibition and limit words. I added the core claim-authority clauses (135/1.1, 4.4, 10) and the drift and authoring rules (133/2.3, 134/2.1, 134/3, 153/6) by hand. The first wording asked for "exam items, not a review", and the red-team seat refused it four times out of four per chapter (t_0268 to t_0275). The prompt was reworded as a red-team task: find where a rewrite could lose meaning, and give each finding as an exam probe. Each excerpt gave 2 questions: 38 for claims and 42 for approving, against the 30 to 40 asked for.
3. **Blind readers.** Claude subagents, each given one text file and the questions without keys, were told to answer from that file only. There were two readers per text per chapter.
4. **Marking.** One Claude grader per chapter marked the four answers to each question under random labels A to D. The grader had the old source so it could flag a wrong key.
5. **Classifying.** I checked every question where new scored below old against the new chapter and `DECISIONS.md`. "Changed by decision" needs a review id that covers the change. "Unclear" means the rule is in the new text but the readers missed it, or the question or key is faulty.

## Limits

- **One family.** The chapters, the readers and the grader are all Claude. Only the questions came from another family.
- **I chose the excerpts the questions came from,** not the other family. The questions sample about a fifth of each chapter's sources.
- **The questions use old-spec vocabulary.** A rewrite that drops labels such as F3, T2 and R4 is penalised for it even when the rule survives. This is most of the unclear group, and it is also a real cost: a reader who knows the old label cannot find the rule.
- The classification is mine and has not been checked by anyone else.
- The exam was taken once, and nothing was repaired.

## What should change

These are proposals for the architect; I changed no chapter.

1. Put back the four reasons and limits lost from claims (C07-2, C09-2, C18-1, C19-1) and the three from approving (A02-2, A05-1, A18-2). Each is a sentence or less.
2. Where the rewrite renames an old label (F3, T2, K2, OD-5, R4, A3-V1), keep the old label once in brackets, so a search for it finds the rule.
3. Check the two `~` citations by hand.
4. Then retake the exam. The losses are small enough that one repair should close them, but the readers' misses on rules that are present suggest the new text is no easier to search than the old, at about the same length.

## Files

- `evidence/exam-<chapter>.json`: the questions with their keys, their clause ids and the ask id that wrote each one
- `evidence/exam-answers-blind-<chapter>.json`, `evidence/exam-who-<chapter>.json`, `evidence/exam-marks-<chapter>.json`: the anonymous answers, the key to the labels, and the marks
- `evidence/exam-result-<chapter>.json`: scores by reader and the classification of each question
- `evidence/old-text-<chapter>.md`: what the old readers read
- `evidence/question-excerpts-<chapter>.json`, `evidence/question-writer-raw.json`, `evidence/question-writer-receipts.json`: what the other family saw and wrote, and the receipts, including the refused first round
