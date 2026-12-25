---
id: pilot-spec-consolidation-governance-method
title: "Spec consolidation, second trial area: governance"
author: orchestrator
timestamp: 2026-12-22T20:13:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-22-spec-consolidation-governance
tags: [pilot, specs, governance]
---

# Second trial area: governance

A feasibility test. Nothing here is an approved spec or permission to build. The source specs remain the authority.

The operator, 2026-12-22, after the daemon pilot (`missions/2026-12-22-spec-consolidation-pilot/RESULTS.md`): "i think we should try building a second area and if that still shows we can succeed we can go ahead and build the rest".

Results: [`RESULTS.md`](RESULTS.md). The trial failed.

## Why this area

The daemon specs are mostly behaviour and values. Governance is mostly authority rules, changed by many amendments and mixed with approval history. If the method only works on the first kind, this area should show it.

## Scope

At main 8776a54a8: spec 001 without sections 6E, 6F and 6H, which are about messages between agents and belong to a messaging area; and specs 070, 093 and 134 whole. That is 822 clauses and 26,742 words, in `units/`. `GOVERNANCE.md` and `REVIEW.md` are not rewritten.

## Method

The daemon pilot's method, with its lessons applied: the author is told from the start to keep the reason with every prohibition. Draft; independent loss check; repair; a check that repairs add nothing; a second loss check on a copy with planted faults; an exam on the repaired text, graded blind; a last repair and recheck.

## Pass marks, set before any drafting

| # | Pass |
| :-- | :-- |
| G1 | Every clause has a verdict and every citation resolves |
| G2 | After repair, no clause is lost or changed without being listed for the operator, and no high-severity loss is found after the first repair |
| G3 | The exam is taken once, on the repaired text. The new text scores at least as high as the old and gets no authority question wrong that the old gets right |
| G4 | The new text is at most half the words of the old |
| G5 | Checkers catch at least 15 of 18 planted faults |

The daemon pilot aimed for a third of the length and reached half, so G4 is a looser mark than its P4. The trial succeeds only if all five pass. A miss is reported as a miss.
