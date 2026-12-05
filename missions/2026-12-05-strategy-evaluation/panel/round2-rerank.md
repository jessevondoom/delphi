# Athena ⟦•─•⟧: round 2, re-ranked on the operator's answers

via delphi · draft for a cross-family check (see the end)

## The operator's answers (2026-12-05, paraphrased; verbatim in the session)

1. **Goal:** a personal tool today, built as a tool for the operator's **team at work** and as an **enhancement to default Claude for the employer**. The target is research/strategy *and* shared context and memory for an organisation: team first, then aligning a larger organisation. Hence Xenia and org bundles.
2. **Readers for the first pass:** the operator, Horkos (validator) and Hades (administrator). A benchmark first; outside human readers after.
3. **Kill rule:** sound. With human readers: consensus, all voices equal, majority on deadlock.
4. **A group of 2+ exists** within days; the KB will grow constantly.
5. **Freeze:** yes, at scheduled stable points; not now while other builders are working.
6. **Readers get only the output**; installing Delphi is not required.

## What changes

**Round 1 assumed an unknown goal and no group; both answers reverse that.** Under the operator's goal every seat's own "where it flips" rule points the same way: a real team plus team/org alignment as the goal moves F3 to lead, and "enhancement to default Claude" moves Gemini's G1 (Delphi as a layer inside the host, not a replacement harness) from packaging to *form factor*.

### New ranking

| Rank | Option | Why now |
| :-- | :-- | :-- |
| 1 | **F3′ Team pilot on the real group**, using what is built (org bundle + Xenia library + KB), with F1's research test as its quality gate | The goal is team/org shared context; the group exists; Xenia and bundles are built but have never run against a real organisation (README Status). The pilot is the test of the thesis's actual claim: "every person works from the same trusted understanding, and it grows with research". |
| 2 | **F1′ Prove the research loop** as a benchmark, run at a scheduled stable point | Still the gate: shared knowledge is only worth sharing if the loop produces checkable claims. But it now serves the pilot rather than standing alone. |
| 3 | **G1 as form factor**: Delphi reached from Claude Code (plugin, MCP), not its own console, for the team | "Enhancement to default Claude" means teammates live in Claude Code. The console stays the operator's cockpit; the team's door is the plugin. |
| — | F2 research desk | Folded into F3′: briefs for the team *are* the desk, with in-house readers. External readers come later (operator). |
| last | Option 0 | Unchanged: still last. |

### What round 1 got wrong, and what still holds

- **Wrong for this goal: "freeze Xenia and org bundles".** That was right for an unknown goal and no group ("a supply chain for an empty warehouse"). With a team in days, they are the product. The narrower form of the warning survives: **do not build more Xenia/bundle machinery before the team uses what exists.** Freeze *new* Xenia phases (2, 3) and federation; pilot phase 1 as built.
- **Still holds:** freeze breadth that serves neither the team nor research (new carriers, host parity work beyond Claude Code, forge growth, console polish, routine Councils, connectors not used by the team). The **app control plane (138a)** is the one active build thread; it serves the *operator's* visibility and Red-card answering, not the team's, so let it finish its in-flight slices and pause there.
- **Still holds:** the Council is for dissent on costly calls, not an accuracy engine.
- **Repo vs Xenia** (E/G2 suggested a git repo of knowledge instead of Xenia). Do not decide this in the abstract: the pilot decides it. Run the team on the org bundle as built; if a member cannot get a claim another found within a day, or the ratification queue backs up (G2's tripwire: >50% of staged claims unratified after 14 days), the simpler repo option comes back.

### The readers (operator, Horkos, Hades): accepted, with three guards

A benchmark with two agent readers is fine for a first pass, but LLM judges have known biases (self-preference, verbosity, position; see `research/topics/how-reliable-are-llm-as-judge-setups-for-grading-*`, unvalidated). So:

1. **Run Horkos and Hades on a family other than the arms they judge.** Arms 1, 2 and 4 are Claude-produced and arm 3 is a host deep-research mode, so put both agent readers on non-Claude families (e.g. Horkos on OpenAI, Hades on Gemini), or the judge prefers its own family's prose.
2. **Give each a distinct rubric matching its role.** Horkos (validator) judges claim support: sample material claims, check the passage supports each, count unsupported and fabricated ones. Hades (administrator) judges operability: tokens, wall time, hand-fixes, setup needed. The operator judges usefulness for a real decision. Three lenses, not three copies of one judge.
3. **Strip, randomise and record authorship guesses**, as planned. The operator's guess rate is itself data.

Majority on deadlock works with three readers. Note: this is consensus among judges, so Horkos's fabricated-citation count stays a **hard gate**, not a vote.

### Correction: the research loop is further along than round 1 thought

Knowledge v2 (specs 139-145) is on main and in v0.6.8: the 144 E trial on a test copy published 13 of 15 topic pages through the bridge, mostly 80-100% supported where judged, and the operator judged them good (2026-11-29). So F1 is not "does the loop work at all" but **"does it work on new strategy questions on the main install, and does it beat a host deep-research mode"**. Day 1 shrinks to: upgrade, configure the bridge on the main workspace as on the copy, run one fresh strategy question end to end.

### Freeze at a stable point

The operator can't freeze now while builders work. So: name the stable point as **after the 138a in-flight slices merge and a v0.6.9 (or v0.7.0) release is cut and installed**. That release matters by itself: the installed Delphi is 0.6.7, so the spec 143 research bridge, the empty-answer retry (fixed in 0.6.8) and the agy parse fix #971 (main only) are all missing from what ran today.

### Sequenced plan

| When | What | Who |
| :-- | :-- | :-- |
| Now → stable point | Builders finish 138a D1/L1/W1, 094 S37a, 106 J4. No new specs outside the list below. Cut a release; install it; restart the daemon. | builders, operator |
| Stable point, day 1 | Configure the bridge; rerun one failed strategy topic unassisted and assisted; count sources → claims → validated. | operator ~1 h, Argos |
| Days 1-3 (parallel) | **Team pilot setup**: one org bundle for the team (goals, perspectives, a seed of the team's decisions); install path for 2+ teammates through the Claude Code plugin; agree one recurring question the team actually has. | operator, Hades |
| Days 2-10 | At most two research fixes from day 1 (arXiv PDF→HTML is known); rival-citation check; output normaliser; one dry run. Specs for each. | Daedalus, Hephaestus |
| Weeks 2-6 | Benchmark: 10 held-out questions, 4 arms, readers operator/Horkos/Hades. Team pilot runs in parallel on the recurring question: measure cross-person reuse (a claim found by A cited by B), ratification latency, staleness caught. | all |
| 2027-01-16 | Kill/continue gate for research building (≥7/10 beating both rivals, zero fabrications). Team-pilot gate: cross-person reuse observed at least weekly, and ratification queue under the 50% tripwire. | operator |
| After | External human readers (operator's plan). | operator |

## Forecasts

- `forecast` 2026-12-19: on the upgraded release, the unassisted rerun of a failed strategy topic yields ≥5 validated claims. Tripwire: zero claims again means the reader, not fetching, is broken; stop and redesign before the benchmark.
- `forecast` 2027-01-16: at least one claim found by one teammate is cited by another in their own work at least once a week through the pilot. Tripwire: no cross-person citation in two consecutive weeks means sharing is a label, the thesis's own falsifier ("Lessons diverge between installs until 'shared' is only a label").
- `forecast` 2027-01-16: Delphi's arm 2 (host reads, Delphi checks) beats arm 1 (Delphi's own reader). Tripwire: if arm 1 wins, the daemon-first design is vindicated and G1 is packaging only.
