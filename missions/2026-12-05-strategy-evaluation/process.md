# Strategy evaluation: process (trial run, 2026-12-05)

Operator's ask: Athena dispatches Daedalus (divergent ideas) and Odysseus (convergent evaluation), then a strategy-focused panel, potentially interactive. This file is the process as run, so it can become a Delphi feature later.

## Why not just a Council

A Council tests a **proposition** against falsifiable critique: is this spec right, is this claim true. Strategy is different in kind:

| Council assumption | Strategy-panel assumption |
| :-- | :-- |
| There is a right answer; critique converges on it | There is no oracle; we choose a **bet** under irreducible uncertainty |
| Seats are interchangeable judges, answering blind | Seats are **distinct lenses** (customer, competitor, capacity, pre-mortem), each obliged to argue from its lens |
| Output: verdict + strongest dissent | Output: ranked bets, the **cheapest test** that would change the ranking, tripwires, and what we stop doing |
| Operator reads the result | Operator is a **seat**: the panel ends with the questions only the operator can answer, and the ranking is re-run after the answers |
| Status quo is implicit | Status quo (current path + refinements) is **always Option 0**, scored like the rest, so novelty bias has to beat it |

## Stages

0. **Frame** (Athena). One brief: goal, current state, evidence (including evidence against us), constraints, unknowns. `brief.md`.
1. **Diverge** (Daedalus), run **blind to the market scan** on purpose, so ideas are not anchored on what exists. 3-5 high-level strategies, at least one that breaks a current assumption. Each as a strategy kernel (diagnosis, guiding policy, coherent actions) plus "what you would have to believe". `daedalus.md`.
1b. **Market scan** (scout duty, in parallel with 1). Sourced, with every claim marked not validated. `market.md`.
2. **Converge** (Odysseus), with the brief, the ideas and the market scan. Scores every option against goals, market and likelihood of success; adds depth; narrows to 2-3 finalists that include Option 0. Forecasts carry a date and a tripwire. `odysseus.md`.
3. **Strategy panel**, round 1: lens seats in parallel (blind to each other), then Athena synthesises without erasing dissent. Ends with operator questions. `panel/`.
4. **Operator turn** (interactive): the operator answers the questions.
5. **Panel round 2**: re-rank given the answers; decision memo with first reversible moves and tripwires. `decision.md`.

## Known weaknesses of this run

- **Mostly one family.** Planned as all-Claude; the operator then approved other families mid-run. Final mix: Gemini divergence (G1-G3), a three-family Council (Claude, OpenAI, Gemini; the Gemini red-team came back empty) and an OpenAI pre-mortem. Daedalus, Odysseus, Prometheus and Hephaestus stages were Claude subagents, host-reported, unwitnessed. Delphi's own experiment found single-family Panels object far less, so their agreement is weak evidence.
- **Market scan is web-sourced in one pass**, unvalidated.
- **Goal ambiguity**: the brief records unknowns (commercial or not, team size, horizon) instead of guessing them; the panel turns them into operator questions.

## What this run taught about a strategy-panel feature (Athena, after round 1)

- **Ask the goal-type question at stage 0**, with the operator present. It was the biggest lever in every seat's ranking and the one thing no agent could supply.
- **Seats must be configurable lenses** (advocate, builder/capacity, red-team pre-mortem, competitor), not the fixed architect/red-team/strategist trio; today two lenses ran outside Delphi with no barrier or receipt.
- **Foreign seats need a role/lens parameter** (`ask_family` re-seats every ask as strategist) and must count as missing when empty, with a retry or a replacement seat (today the Gemini red-team was empty and the pre-mortem was re-asked of OpenAI by hand).
- **Stable option IDs through every stage**; stage outputs passed as structured input, not squeezed into a 2,000-character question.
- **Diverge across families on purpose.** Claude and Gemini diverging blind, then converging on the same two moves, was the strongest evidence of the day.
- **The rest of the pipeline is cheap.** All stages ran in about one hour of wall time; Delphi's seats cost about 72k tokens (Council 59k + pre-mortem 13k) plus the first `ask_family` at 43k.
- Issues to investigate: `issues.md`.
