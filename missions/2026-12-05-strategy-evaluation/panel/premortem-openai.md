# Pre-mortem, cross-family (panel round 1, replacing the empty red-team seat)

`ask_family` t_0003, receipt: carrier `copilot`, family **openai**, served model `gpt-6.2-sol`, 12,945 tokens, toolless, `unverified_against_repo: true`. Asked to act as red-team; Delphi seated it as strategist (see issues.md #5). Saw only the question text (the converged plan and the outside-readers alternative).

## Verbatim

Keep the breadth freeze and the two-fix cap. But don't let seven wins authorize a roadmap. First show that Delphi can produce supported claims without hand-fed sources, then test whether those claims help someone make a real decision.

1. The replay fixes the wrong stage. Hand-supplied sources bypass retrieval and can hide the very failure that produced zero claims on three prior topics. By 2026-12-31: the assisted run works, but there's no unassisted run with counts for readable sources, extracted claims, and claims that survive validation. Cheapest change: run the same failed topic both ways before choosing either fix. Inspect why claims were dropped; don't weaken validation just to get nonzero output.

2. The test has no strategic target. "Real research questions" can still be irrelevant to a business, an OSS project, a team, or the operator's own work. By 2026-12-31: nobody can name the intended user, a recurring decision, and what Delphi must improve over that user's current workflow. Cheapest change: write that sentence before locking the ten questions. If the operator can't, treat January as a capability test, not a strategy decision.

3. The operator recognizes Delphi and grades it differently. Removing labels won't hide a familiar structure or citation style. By 2026-12-31: the operator can identify Delphi in a masked dry run, or no outside readers are booked. Cheapest change: use three independent readers who do the intended kind of research. Normalize presentation without editing substance, randomize order, and have readers score independently and record their guesses about authorship. The operator can define what matters without casting the deciding vote.

4. The seven-win rule is too easy to reinterpret. Delphi can beat different rivals on different tasks, look clean by saying very little, or benefit from a weaker setup for the simple rival. By 2026-12-31: there's no written rule for ties, empty answers, source access, or what counts as a win. Cheapest change: lock the ten questions, rubric, and comparable time and access budgets before seeing outputs. Count a win only when Delphi beats both rivals on the same question; ties and empty answers aren't wins. Check material claims for support separately from usefulness, require fewer unsupported material claims than either rival, and keep zero fabricated citations as a hard gate.

5. The solo operator becomes the critical path. Debugging, writing two specs, running thirty answers, and auditing citations can consume the judging window even if breadth stays frozen. By 2026-12-31: no spare question has gone through all three systems and a timed citation audit, or a proposed fix needs a frozen subsystem. Cheapest change: run that dry run on a non-holdout question, reserve judging time first, and drop the second fix if it threatens the January 16 gate. Don't turn a missed gate into a rolling extension.

Yes, it can pass and still be wrong. Delphi might write better reports but demand enough setup, supervision, or maintenance that the intended user keeps choosing the simpler workflow. A pass earns a small live trial, not renewed breadth: on the next few real decisions, check whether the intended user chooses Delphi again and gets a better decision or spends less total time after review.

I'm least sure which stage caused the zero-claim runs and who the intended user is. This ranking uses the supplied brief only; the knowledge base, trusted research, project files, and wider web were unavailable in this session (not_connected).
