# Council t_0002 (panel round 1, formal seats)

Daemon Council, blind barrier held by Delphi. Record in Delphi: `missions/host-1d5f986d98dde106/councils/001-strategy-decision-for-delphi-itself-how.md`, decision RD-001. Cost 59,409 of 400,000 tokens on Delphi's seats.

**Option letters in this Council are positional:** A = Option 0 (current trajectory), B = Finalist 1 (prove the loop, A+G3), C = Finalist 2 (research desk, D), D = Finalist 3 (shared team KB, E+G2).

| Seat | Model (receipt) | Heard | Tokens | Round 2 |
| :-- | :-- | :-- | --: | :-- |
| architect (Daedalus) | claude-sonnet-5-5 via claude | yes | 154,528 | PROCEED-WITH-CHANGES (B, sharper) |
| strategist (Odysseus) | gpt-6.2-sol via copilot, toolless | yes | 67,919 | OPTION B (leaner, time-capped) |
| red-team (Ares) | gemini-4-carbon-medium via agy | **no, empty answer** | 44,643 | abstained |

**Decision:** needs the operator. Both heard seats choose B (prove the loop); they differ on its shape. One unresolved P0.

## Dissent (verbatim from the record)

> - [P0] strategist: No binding continuation rule — By Jan 16 require at least 7 outright wins on 10 untouched pairs, fewer unsupported material claims at comparable coverage, and zero fabricated citations; a miss or miss
> - [P1] architect: 6/10 passes by chance about 38%: require 7 outright wins (about 17%), fewer unsupported claims at comparable coverage, zero fabricated citations
> - [P1] architect: Add a simpler rival arm, one strong model with search and quote check; if it ties Delphi, drop extra roles and Council from research
> - [P1] architect: Days 1-3 first: replay a failed topic with supplied readable sources to separate retrieval failure from extraction or validation failure
> - [P1] architect: Pre-commit failure: any miss or no result by 2027-01-16 freezes new research building, keeps the library, returns the next bet to operator
> - [P1] architect: Tuning on graded questions overfits: use failed topics and 3 pilot pairs for development, 10 preselected held-out questions to judge
> - [P1] strategist: Breadth freeze has loopholes — Stop carriers, host parity, app polish, forge expansion, connectors, relay, federation, Xenia, org bundles, and routine Councils. Use briefs to show provenance, trust st
> - [P1] strategist: Citation plumbing can crowd out the actual test — Confirm the existing checker live before building anything. Blind and normalize the paired outputs; sample material claims for whether the passage sup
> - [P1] strategist: Unbounded operator cost — Cap operator time at four hours per week and pre-set Delphi token caps; record host usage where visible, plus latency and hand-fix time. Allow at most two spec-approved live-

## Where it flips (both seats agree)

- Business goal → C (research desk) leads once one brief gets 2 of 3 named readers to name a changed action and one to commit to a paid pilot.
- Real group of 2+ this month → D (no-code git trial) beside or ahead of B; retire Xenia/bundles only after cross-person reuse shows.
- Open source or personal instrument → B.
- A (Option 0) only if building Delphi is itself the goal.

## Seat positions (Round 1, verbatim)

### Daedalus (architect, claude-sonnet-5-5)

OPTION: B, with a sharper test

B is the only option that tests what A, C and D all assume: that the research loop yields something better than a host's own deep research. It is also the most reversible. C and D add an audience or a team on top of an unproven loop. I would change B in four ways.

1. **Localise the failure first (days 1–3).** This is the cheapest test. Replay one failed topic with hand-picked, readable sources supplied. If claims appear, fix retrieval and parsing. If there are still none, the fault is in extraction or validation, so stop and redesign that stage before benchmarking.
2. **Don't rebuild citation checking.** Specs 040, 098 and 100 describe daemon-refetched, quote-verified citations. I saw search matches only, so confirm it works live. A matching quote also doesn't show that it supports the claim.
3. **Repair the kill test.** Winning 6 of 10 happens by chance about 38% of the time. Fix failures on 5 development questions and judge on 10 held-out ones. Pass needs at least 7 preferences and fewer unsupported claims in a pre-sampled hand check. At 3 or fewer wins, freeze the machinery. Anything between gets no new building and an operator decision. Even 7 of 10 is weak evidence (about 17% by chance). A script should normalise formats and record tokens and time.
4. **Add the simpler rival.** On the same questions, run one strong model with search plus the quote check. If it ties full Delphi, keep the checker and library and drop the extra roles and Council from the research path.

**Stop:** Xenia, bundles, federation, relay, new carriers, app control plane, forge expansion, console polish and routine Councils. Fixes still need specs: write one narrow spec per observed failure cause.

**Tripwires:** 12-12: no usable claims even with supplied sources. 12-19: no two causes cover over half the failures. Any week: more feature specs than completed research runs. 01-16: held-out result missing. Count that as a fail, not an extension.

**Risks:** The operator grades their own product and may recognise its output; one outside grader would help. Ten questions cannot detect a small edge, and holidays squeeze the six weeks. Fixes may overfit the development questions. Hosts may change during the test, so run both arms on the same day. Delphi may tie on quality while its value lies in reuse over months, which six weeks cannot measure. A loss should freeze expansion, not delete the library. Market figures are not validated, and I relied on the supplied slices. My README search was refused.

### Odysseus (strategist, gpt-6.2-sol)

OPTION: B — Prove the research loop

Make the six-week bet on research the operator can verify and use, not on a broader harness. B is the most reversible choice while the goal is unstated. The brief's three zero-claim runs are a warning, not a diagnosis.

Cheapest ranking-changing test: before writing code, blind-score three paired answers against one host deep-research mode: one previously failed topic and two fresh decisions. Same inputs and operator time allowance; record tokens where observable. Score usefulness, coverage, and whether cited passages actually support material claims. If Delphi produces no usable answer and failures don't cluster around a fixable stage, stop B early rather than spend six weeks tuning.

Otherwise, fix at most two observed bottlenecks and judge ten preselected real questions, mostly outside Delphi development, held out from tuning. By 2027-01-16, continue only with at least six outright blind wins, a lower unsupported-material-claim rate at comparable coverage, and zero fabricated citations. If B misses, freeze research development rather than move the bar. Show claim provenance, trust state, and dissent in the brief itself. On follow-up questions, compare KB on versus off for verified reuse and operator review time. For strategy, record dated predictions and which dissent would change the decision; reserve Councils for costly calls, not routine review.

Stop new carriers, host parity, app polish, connectors, Xenia, and org bundles.

### Ares (red-team, gemini-4-carbon-medium)

Abstained: empty answer.
