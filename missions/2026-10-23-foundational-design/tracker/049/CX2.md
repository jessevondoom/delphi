---
state: superseded
date: 2026-12-21
title: "recoverable compaction (folded into 045 H3)"
---

Moved from `spec-tracker.md` by `delphi forge tracker migrate` (spec 135 §14.14) on 2026-11-24; the date is the day of the last commit that changed the row.

The row (line 281, under `Benchmarking, context and memory (specs 048, 049, 050; drafted 2026-10-28)`):

| Spec | Slice | Content | State |
| :-- | :-- | :-- | :-- |
| 049 | CX2 | recoverable compaction (folded into 045 H3) | not started |

**2026-12-21, tracker audit:** superseded: folded into 045 H3 (049 §7: "CX-3 recoverable compaction, folded into 045 H3"). Evidence read on `main` at ee8b93185 (investigator audit, spot-checked by the orchestrator). 045 H3 is deferred, not dropped (operator, 2026-12-21), so this work is kept there.
