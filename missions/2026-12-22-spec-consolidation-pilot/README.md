---
id: pilot-spec-consolidation-method
title: "Spec consolidation pilot: method"
author: orchestrator
timestamp: 2026-12-22T19:15:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-22-spec-consolidation-pilot
tags: [pilot, specs, daemon]
---

# Spec consolidation pilot: the daemon

Feasibility test only. Nothing here is an approved spec or permission to build. The eight source specs remain the authority.

The operator, 2026-12-22, after the recommendation to rewrite the specs into about ten short current ones with an archive, starting with the daemon: "i agree with this direction. kick it off, prove feasibility and no loss and we'll look at scoping the final work".

## Method

1. A script, `split.py`, cuts the in-scope sections of specs 005, 039, 104, 130, 136, 137, 154 and 155 (at main 8776a54a8) into numbered units, in `units/`.
2. The architect writes `daemon.md` from the units and cites the units each rule carries.
3. Agents who did not write it give every unit a verdict, in `map/`. A second script, `check.py`, fails on a unit with no verdict, a dangling rule or an open loss.
4. An exam written from the old text only is answered by separate agents, some holding only the old specs, some only the new one. A blind grader marks both.

The two scripts are not committed: `specs/070` counts scripts as software, which needs an approved spec. The full work would need one for them.

Results: [`RESULTS.md`](RESULTS.md).

## Criteria, fixed before any result

| # | Pass |
| :-- | :-- |
| P1 | Every unit has a verdict and every citation resolves (`check.py`) |
| P2 | After repair, no unit is `lost` or `changed` without being listed for the operator |
| P3 | Exam: the new spec scores at least as high as the old set, and gets no authority question wrong that the old set gets right |
| P4 | The new spec costs a reader at most a third of the old set's words |

A first-draft loss rate is reported, not hidden by the repair: it predicts what the full rewrite would risk.
