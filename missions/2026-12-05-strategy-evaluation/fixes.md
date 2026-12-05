# Proposed fixes for the issues log (Athena, 2026-12-05)

Numbers refer to `issues.md`. Checked against main (2026-12-05), the spec tracker, the open PRs and the live forge claims.

**What the builders are doing now** (live claims and open PRs): 138a app control plane (D1 #989, L1 #991, W1 #992), 094 S37a merge flow, 106 J4 skills (#995), plus #879 (capability build plan, markdown, since 2026-11-22). **None of them touches the research test, the panel issues or a team pilot.** 138a gives the operator control and live status in the app; it is visibility into *work*, not into agents' context and memory.

## A. Re-check after upgrading (do not build anything yet)

| Issue | Expected after upgrade | Check |
| :-- | :-- | :-- |
| 1, 1a: empty research | v0.6.8 has the bridge (143) and knowledge v2 (139-145) | Configure the bridge on the main workspace; run one fresh strategy question; count sources → claims → validated |
| 14: empty Gemini red-team | v0.6.8 retries an empty finish once, then reports `failed`/`empty_answer`; #971 (agy parse, main only) fixes the cause for agy 1.5.23 | agy is now **1.5.25**, past the version #971 locked to: re-run one Council with a Gemini seat; if still empty, record a new agy stream sample before touching code |
| 4: `ask_family` looks stalled | spec 104 R1-R4 (progress, jobs) are built; the agy seat reports no tokens until it ends | Re-check on 0.6.8; if agy still shows nothing, the progress fields need an agy-specific "working, no stream yet" state instead of `stalled: true` |
| 16: architect's README search refused | unknown | Re-check; likely a path or label rule |

**Recommendation:** update now. 0.6.8 carries everything above except #971; `delphi update --dev` would add #971 but the dev build can lag main. Either way, restart the daemon after updating (it has been up since 2026-12-03).

## B. A strategy-panel spec (one new spec, draft for review)

These are one feature, so one spec: **"Strategy panel: a staged decision with lens seats, the operator as a seat, and stable options."** Issues 5, 6, 7, 8, 13, 15, 18 plus the round-1 learnings.

1. **Stage 0 asks the operator** the goal type, horizon and who the decision is for, before any ideation (issue 13).
2. **Stages are structured**: diverge (≥2 families, blind to the market), market scan (research job, Horkos validates the claims a ranking rests on), converge, panel, operator turn, re-rank. Each stage writes a file; later stages receive them as pointers, not a 2,000-character question (issue 8).
3. **Stable option IDs** assigned at the first stage and carried into Council/Panel options and the ruling card (issue 15). `request_council` gains `options_source` (issue 18).
4. **Lens seats.** A strategy panel may seat any role as a lens (advocate, builder, red-team as pre-mortem, scout as competitor) under the same barrier, verbatim dissent and receipts as a Council (issue 7). Option 0 (the current path) is always an option.
5. **Foreign seats take a role.** `ask_family` and Panel foreign seats accept the role/lens to sit as, within the roles a foreign seat may hold (issue 5). An empty seat counts as unheard and is **replaced once**, on another family if one is free, before the ruling (issue 14's process half).
6. **Foreign-seat cap.** A strategy panel uses the daemon Council's seating (3 families today) or raises `[seats] max_foreign_seats` for this kind only (issue 6). Operator decides which.
7. **Output**: ranked bets, the cheapest test that would change the ranking, a kill rule fixed in advance, tripwires (`forecast` + date), what to stop doing, and operator questions. Round 2 re-ranks after the operator answers.
8. **Measure it.** Pre-register a comparison: a strategy panel vs a single strong model on 3 past decisions the operator has outcomes for.

Builds on: specs 086/089 (Panel), 104 (foreign seats; R5 "a Panel in four calls" is still not built), 123 (Council from a host), 131 (who was heard), 026 (team alignment and the strategist).

## C. Small fixes, each its own slice or amendment

| Issue | Fix | Where |
| :-- | :-- | :-- |
| 3: research records untracked | Decide: keep `research/` local by design (private material) or commit public topics; today worktrees and history cannot see them | operator decision; a note in spec 142 or 144 |
| 2: host market scan unvalidated | In a strategy run, the market scan goes through `request_research` (now that the bridge works), and Horkos validates the ranking-critical claims | the strategy-panel spec, stage 1b |
| 17: uneven, unpredicted seat cost | Panel/Council plan estimates are from 2026-11-07 small samples; refresh from today's receipts | spec 104 or 123 amendment, measurement only |
| 12: long stage documents | A fixed one-page summary per stage, full text behind it | the strategy-panel spec |

## D. For the pilot and benchmark (round 2), not code

- **Agent readers on other families** than the arms they judge (Horkos on OpenAI, Hades on Gemini), each with its own rubric: Horkos claim support (fabrication is a hard gate, not a vote), Hades operability (tokens, time, hand-fixes), the operator usefulness.
- **Team pilot**: an org bundle for the team; teammates enter through the Claude Code plugin; measure cross-person reuse, ratification latency and staleness caught.
