---
state: deferred
date: 2026-12-21
title: "compaction threshold arms; default decisions"
---

Moved from `spec-tracker.md` by `delphi forge tracker migrate` (spec 135 §14.14) on 2026-11-24; the date is the day of the last commit that changed the row.

The row (line 285, under `Benchmarking, context and memory (specs 048, 049, 050; drafted 2026-10-28)`):

| Spec | Slice | Content | State |
| :-- | :-- | :-- | :-- |
| 049 | CX6 | compaction threshold arms; default decisions | not started |

**2026-12-21:** deferred, not dropped, on the operator's words: "keep compaction in the daemon context for the sake of app chat... mark it deferred for now so we don't start it but don't delete". Compaction stays in the daemon for app chat; not started until the operator lifts the deferral.

**2026-12-21, erratum 098-E1 (`specs/098` §23):** kept for app chat (operator, 2026-12-21); deferred (098 §23.2).
