# Odysseus ⟦•u•⟧: evaluation and finalists (stage 2)

via delphi · single-family run (Claude)

Inputs: `brief.md`, `daedalus.md` (A-E), `market.md` (unvalidated, search-summary only), `cross-family-diverge.md` (Gemini, G1-G3, tool-less, blind to both), `docs/thesis.md`. No web used. Every market figure below is from `market.md` and is **not validated**.

## The one-paragraph verdict

The current trajectory (Option 0) loses. The refined current path (A) wins on almost every goal, but only as a three-to-six-week bet with a pre-committed kill test. Two independent model families, blind to each other, put the same test first (Delphi against a bare frontier model on real questions) and the same freeze first (Xenia and org bundles). That convergence is the strongest evidence in this run, not because two models agreeing proves anything, but because it removes the "Claude talking to itself" objection on the two moves that matter most. The finalists are A (merged with Gemini's G3), D (the research desk), and E/G2 (a shared team knowledge base) held as conditional on an operator answer. B and C are not strategies; they are features that belong inside the finalists.

## 1. Option 0 and how it differs from A

**Option 0: current trajectory unchanged.** Keep opening specs across every pillar at today's pace (153 specs in about six weeks): app control plane (136/137/138a), carriers and harness parity (020, 046/047, 132), Xenia phases, org bundles, forge (135), console polish, knowledge v2, teaching pipeline. Research and memory get their share, not priority. Governance stays as it is.

What 0 buys: the most complete harness one person has ever directed agents to build. What it does not buy: any evidence on the thesis. Its default end state at 2027-06 is a larger version of today's status table, with "proven live" still dominated by plumbing, and the research loop still unrun on a real question. The brief's own evidence against us (three scout runs, zero claims) does not change under 0, because nothing in 0 points effort at it.

**A differs from 0 in one way that matters: it stops things.** A is the same product, the same thesis, the same assets, with breadth frozen and one loop measured. If A's kill test passes, A is "we are on the right path, refine it", earned. If it fails, A has cost three to six weeks instead of six months.

## 2. Options with depth, corrections and hybrids

### A + G3: Prove the loop (merged)

Daedalus's A and Gemini's G3 are the same bet: the research loop is the product; prove it before anything else. G3 is the harder version (also freeze installers, plugins, public docs). Cross-family convergence noted.

**Correction from the market scan.** Daedalus's kill test compares Delphi with a bare Claude Code session plus web search. That bar is too low. The real competitor is the host's own deep-research mode: Claude Research, Gemini Deep Research and OpenAI deep research all ship, all cite, and all now read the user's own files (market.md §1). G3 already names this ("standalone frontier deep research"). Test against it.

**Strengthened by the market scan.** Citation accuracy in audited deep-research systems runs about 40-80%; 3-13% of citation URLs are invented, and a URL-checking tool cut that to under 1% (§1). That says the cheapest validator, a deterministic "does this source exist and contain this passage" check, is buyer-visible value and is pure code. It fits the operator's own rule (deterministic work in code). It is the first thing to build or confirm under A.

**What the decision rests on (unvalidated):** that no major vendor exposes a claim-level trust state (§1, §6). This is an absence found by one light search. If Claude Research or NotebookLM shows "contested" or "validated" on a claim next quarter, A's differentiator narrows to "local and cross-family".

### B: Forecast ledger (fold into A/D)

Not a strategy on its own. The market scan neither helps nor hurts it: the forecasting evidence is about LLMs as forecasters (ForecastBench, the disputed FRI parity claim, §4), not about whether people keep a ledger. From model memory, not sourced: forecast-scoring practices exist (Good Judgment, Metaculus) and personal ledgers are routinely abandoned. B's real value is as the **oracle for strategy outputs** under A and D, where no ground truth exists. Daedalus's own labyrinth warning is right: a markdown table plus a date check, no schema, until 10 forecasts resolve. This document's forecasts are record #1.

### C: Glass box (demote to a feature)

**Contradicted by the market scan.** Daedalus's riskiest belief was "hosts will not ship a native inspector within six months." They already have, partially: Claude memory is viewable and editable, Claude Code has `/memory` and `/context`, ChatGPT has a saved-memories list, Mem0 and Letta ship memory dashboards (§3). An importer for host formats would be a third-party viewer of formats the host changes at will.

**What survives.** The scan found no view for a non-developer that shows provenance, trust state and what is in context in one place, and memory-poisoning research (attack success near 50% on one benchmark, §3) gives that view a security purpose. So the operator's second differentiator is real only in a narrow form: **show the trust and provenance of Delphi's own claims**, where Delphi controls the format. That is a requirement on A, D and E's output, not a product.

### G1: Epistemic MCP sidecar (score separately)

G1 overlaps C (context visibility) and Delphi's existing host-first direction (098-102), but its core differs: Delphi stops being a harness and becomes a service other harnesses call for three things, cross-family Councils, taint-tracked citations, and an inspector. It is the most honest reading of "multi-CLI plumbing is commodity": keep only the epistemic parts. It also matches the Crayon pattern in the scan (deliver validated intelligence *into* the assistants people already use, §2).

Its weakness is that its headline service is the Council, and the scan's debate evidence cuts against that (section 5 below). Its cheapest test is well chosen, though, because it scores *flaws caught*, not accuracy. G1 is a packaging decision, not a direction: it can be applied to A or E late, once the loop works. Doing it first repeats Option 0's mistake (re-architecting before proving).

### D: Research desk

D is A with an outside judge and a narrow domain. Same bet (the loop works), different evidence (readers act on it). The market scan supports D's logic more than its domain: the money is in vertical, document-grounded seats at $3-15k a year for finance and law, enterprise search, and consultancies building their own tools (§2, §5, estimates). A one-operator local tool cannot sell into those. Selling *output* sidesteps that. D's domain choice (agent tooling) is convenient because the operator tracks it, but it moves fast and is crowded with free commentary. A domain where the operator has paid standing would test better.

### E + G2: Shared team knowledge (merged, with a variant)

Daedalus (git repo as the server) and Gemini (one shared daemon on a VM) independently say the same thing: the thesis is about teams and the architecture forbids teams; Xenia and bundles are the most complex way to share a baseline and have never run. Cross-family convergence noted. The two differ only in mechanism. E keeps "no server" in letter; G2 breaks it. E is cheaper to test and needs no auth work; G2 gives faster ratification. Start with E's mechanism.

The market scan is mixed: vendors ship team sharing (shared projects, Spaces, shared notebooks), so "a team shares files" is solved; "a team shares *validated, contested* claims" appears unsolved (§1, unvalidated absence). The thesis's first falsifier (people accept the baseline without reading it) is E's main failure mode, and both families name it.

## 3. Scorecard

H = strong, M = mixed, L = weak. Justifications are the point; the letters are shorthand.

| | (a) Fit with goals and thesis | (b) Market gap and pull | (c) Likelihood, one operator, loop unproven | (d) Reversibility | (e) Leverage of what's built |
| :-- | :-- | :-- | :-- | :-- | :-- |
| **0 Current path** | L: serves all four tests on paper, measures none; research and visibility get a share, not priority | L: adds to the commodity layer (multi-CLI, councils) the operator already says is commodity | L: capacity spent on breadth; nothing aims at the zero-claim runs | M: each spec is reversible, the attention is not; six months is the real cost | H on paper: uses everything; in fact keeps adding unproven assets |
| **A+G3 Prove the loop** | H: trust and honest uncertainty directly; compounding becomes measurable; serves research/strategy differentiator | M: "validated, not just cited" is a visible pain (citation audits, Deloitte refund); no evidence anyone pays for it from a local tool | M: narrowest scope; unknown whether failures are a few causes or judgment | H: three to six weeks to the kill test; freezes are thaws | H: runner, library, validator, search, Council all used |
| **B Forecast ledger** | M: honest uncertainty, strong; trust and compounding, weak | L: no pull found; old idea, often abandoned (from model memory) | M: cheap, but too few forecasts resolve in six months | H: a markdown table | L alone; H as A/D's scoring layer |
| **C Glass box** | M: hits the visibility differentiator, misses research | L: feature every vendor ships; narrow non-developer gap only | L: depends on host formats and host inaction; the market says they are already acting | M: importers rot quietly | M: event log, memory lifecycle, app |
| **G1 MCP sidecar** | M: keeps trust and dissent, drops the harness | M: delivery-into-hosts has precedent (Crayon); Council as wedge is weak | M: plugins already work live; the loop still unproven underneath | M: dropping the console and `/build` is hard to undo emotionally, easy technically | M: plugins, Council, search; idles console and build |
| **D Research desk** | H: tests the thesis on real readers; compounding finally measurable in one domain | M: sidesteps product market; pull is per-reader and testable in a week | M: workable for one operator; publisher load is real | H: stop publishing at any issue | H: same assets as A plus writer/document output |
| **E+G2 Shared team KB** | H: the only option that tests the thesis's actual claim (teams, alignment) | M: team file sharing is solved; shared *validated* claims appears open (unvalidated absence) | L unless a team exists; recruiting costs scarce attention; depends on A's loop working | M: reverses a twice-confirmed decision; test itself is cheap | M: library and trust ladder; retires Xenia/bundles (11, 12, 22-27) |

## 4. How the ranking changes with the goal

| Goal | Ranking | Why |
| :-- | :-- | :-- |
| (i) Business others pay for | D > A > E > G1 > C > B > 0 | Money is in vertical seats and enterprise search a local tool can't reach (§2, unvalidated). Selling *output* is the only cheap pull test. A is D's prerequisite. |
| (ii) Open-source adoption | A > G1 > C > E > B > D > 0 | Adoption needs one sharp, measured claim ("validated, not just cited", with numbers) delivered inside hosts people use. **Flips here:** G1 and C rise; D falls, since a private desk grows no users. |
| (iii) Tool for the operator's own team or employer | E > A > G1 > D > B > C > 0 | **Flips here:** E goes from last-ish to first. It is the only option that tests the team claim, and a real team removes its biggest risk (recruiting). |
| (iv) Personal instrument | A > D > B > 0 > G1 > C > E | The operator is the only judge. 0 rises to fourth because building Delphi may itself be the reward; that is legitimate, but then call it a hobby, not strategy. |

A is first or second under every goal. Option 0 is last under three of four. That is the robust part of this analysis.

## 5. Debate gains vanish at equal compute; visibility is a feature

**The Council.** The scan's literature (§4, preprints, unvalidated) says: debate mostly reduces to majority voting; it does not reliably beat self-consistency; it can lower accuracy; it costs 2.1-3.4 times the tokens of self-correction. Mixing families is the one lever with support, and a re-analysis says even that does not reliably beat the best single model. Delphi's own experiment fits: a single-family Panel reached the same decision 5 times in 6.

What that means, bluntly:

1. **Stop claiming, or implying, that the Council makes answers more correct.** It probably doesn't, per token.
2. **Its defensible job is the one nobody has measured:** surfacing dissent and escalating to a human for a *decision*. Delphi's Panel-vs-Council result (same decision, far less escalation) is a finding about exactly that, and the scan found no study of it. That is a small research contribution Delphi is placed to make, with B's ledger as the oracle: did the dissent the Council escalated predict the misses?
3. **Use it far less.** Councils on routine spec review are a token cost the evidence does not support. Reserve them for decisions that are expensive to reverse.
4. **Test it at equal tokens.** Council against best single model with self-consistency on the same token budget, scored on flaws caught (G1's metric, which is the right one).

**Visibility.** Seeing and editing memory is shipped by Anthropic, OpenAI, Mem0 and Letta (§3). As a category, it is gone. What remains is a property of Delphi's output: every claim the operator reads shows its source, trust state, age and dissent, in a form a non-developer can read. That is the trust ladder made visible, and it serves the thesis's trust and honest-uncertainty tests. Build it as the face of A or D's output, not as a host-memory inspector. The memory-poisoning research (§3) is a reason to keep "outside content never raises its own trust", not a market.

## 6. Finalists

### Finalist 1: A+G3, prove the loop (the refined current path)

**Sharpest version.** For six weeks Delphi has one job: answer 10 real questions the operator needs answered, better than Claude Research or Gemini Deep Research, judged blind by the operator on a rubric written before any run (traceable claims, invented sources, stated dissent, usefulness). The three failed strategy topics are in the set. Fix only failures seen in these runs. Pre-commit now: if Delphi loses, the research machinery is frozen too, and the next decision is between D-without-Delphi, E or stopping.

**Stop doing (freeze).** Xenia and org bundles (011, 012, 022-027), federation (007), relay, connectors; app control plane and switcher (136, 137, 138a); new carriers and harness parity (020 extensions, 046/047, 132 follow-ups); forge beyond its current cut (135); agent registry (041); console polish and new panes; Councils on routine specs. Ask the operator (not decided here) whether No Spec No Build can run in a lighter mode for fixes found by the test set: the governance overhead is the largest attention sink both families name.

**First 30 days.**
- Days 1-3: write the 10 questions and the rubric; confirm or build the deterministic URL/passage check; classify the three failed runs by stage.
- Days 4-10: run all 10 through Delphi and through one host deep-research mode; operator grades blind.
- Days 11-25: fix the top two failure causes only; rerun.
- Day 30: publish the score in the README status section in place of feature claims; decide.

**Forecasts.**
- Forecast (2026-12-19): two causes (fetch failures and step budget) explain at least 60% of failures across the 10-question set. Probability 0.55.
  Tripwire: the classification shows four or more causes, none above 20%, meaning the problem is judgment, not plumbing.
- Forecast (2027-01-16): after fixes, Delphi wins at least 6 of 10 blind comparisons against a host deep-research mode. Probability 0.35.
  Tripwire: at the first run (by 2026-12-15), Delphi wins 2 or fewer, or produces any invented source the URL check missed.
- Forecast (2027-03-05): the operator has used Delphi on at least one non-Delphi question every week for four consecutive weeks.
  Tripwire: two consecutive weeks with zero such uses.

### Finalist 2: D, the research desk (A with an outside judge)

**Sharpest version.** Same machinery as Finalist 1, but the judge is three named readers, not the operator. One domain where the operator has standing; a brief every two weeks; each brief shows claims with source, trust state and dissent (the visibility differentiator, in the only form the market leaves open). Run it after or alongside A's first blind round, not instead of it. Under goal (i) this is the only cheap pull test available.

**Stop doing.** Everything Finalist 1 freezes, plus plugin and host parity work and installability for others: no one but the operator runs the binary for six months.

**First 30 days.**
- Week 1: pick the domain and three named readers; get a yes from each to read two issues.
- Weeks 2-3: brief #1 through Delphi; log every hand fix with time and cause.
- Week 4: ask each reader "would you want the next one, and what would you do differently because of this one?"; fix the top hand-fix cause.

**Forecasts.**
- Forecast (2027-01-08): at least 2 of 3 readers ask for brief #2 and name one action it changed. Probability 0.45.
  Tripwire: zero readers name an action after brief #1.
- Forecast (2027-03-05): operator hand-fix time on brief #5 is at least 30% below brief #1. Probability 0.4.
  Tripwire: brief #3 takes longer than brief #1.
- Forecast (2027-06-04): at least 25% of claims in briefs 8 onward reuse validated library entries (the thesis's compounding claim, first real test).
  Tripwire: fewer than 10% reuse by brief 6.

### Finalist 3 (conditional on operator question 2): E+G2, shared team knowledge

**Sharpest version.** Only if a real group of two or more people already exists that argues about the same questions. Export the library to a git repo; members propose claims by pull request with their own host and agent; a human merge is the "validated" step. No new code for the first month. Measure one number: claims cited by someone other than the finder. If it works, G2's single shared daemon is the next step, and Xenia and bundles are retired, not frozen.

**Stop doing.** Xenia, bundles, federation and relay retired; everything Finalist 1 freezes. Keep A's test running in parallel: a shared base of unproven claims spreads errors faster, which is the thesis's own first falsifier.

**First 30 days.** Week 1: export, invite two people, one shared question area. Weeks 2-4: each member answers one live question and contributes back; track review time and cross-person reuse.

**Forecasts.**
- Forecast (2027-01-08): at least half of the first 10 knowledge PRs are reviewed by someone other than the author within 48 hours. Probability 0.35.
  Tripwire: any week with no review at all.
- Forecast (2027-03-05): at least 10 cross-person claim reuses.
  Tripwire: over 50% of proposed claims still unreviewed after 14 days (Gemini's tripwire, adopted).

**Not finalists.** Option 0 (it fails every goal except a hobby and measures nothing). B (a method; it lives inside all three finalists). C (contradicted by shipped vendor features; its surviving part is a requirement on output). G1 (a later packaging of whichever finalist wins; doing it first is re-architecture before proof).

## 7. Questions only the operator can answer

1. **What is Delphi for: business, open-source adoption, your team or employer, or your own instrument?** Business pushes D up; open source pushes A and G1; team pushes E to first; personal keeps A and D, and makes 0 defensible only if building is the point.
2. **Is there a real group of two or more people who would use a shared knowledge base on questions you share, within a month?** Yes makes E a live finalist and is the only route to testing the thesis's team claim. No removes E and makes Xenia and bundles candidates for retirement, not freezing.
3. **Will you pre-commit to the result of the blind test: if Delphi loses to a host deep-research mode, do you freeze the research machinery?** Yes makes A cheap and honest. No makes A a polite name for Option 0, and D (outside readers) the better test because you cannot overrule them.
4. **How many hours a week can you give for the next three months, and will you stop building features in that time?** Under about 5 hours rules out D (publisher load) and E (recruiting); A remains.
5. **Is there a domain where you have standing and three named people who would read a fortnightly brief?** Yes raises D above A under goals (i) and (iv).
6. **Can No Spec No Build run in a lighter mode for fixes found by the test set?** Yes speeds all finalists; no means every finalist's 30 days stretch, and A's loop of "find failure, fix it" pays the full governance cost each turn.

## 8. What I am least sure of

Whether Delphi's research output can beat a host's own deep-research mode on the operator's real questions at all. Every finalist assumes it can be made to; there is no evidence either way, and the host modes improve every quarter. Second: the market claim that no vendor shows a claim-level trust state is an absence from one light search. Both are checked by Finalist 1 in its first ten days.

## Rungs used / skipped

- Rung 1 (what Delphi holds on the mission): used. `brief.md`, `process.md`, `daedalus.md`, `cross-family-diverge.md`, `docs/thesis.md`, `agents/strategist/AGENT.md`, `skills/strategy-kernel/SKILL.md`. The knowledge base was not queried; the brief reports it empty on these topics.
- Rung 2 (trusted sources, scout): skipped, `not_approved`. Stage 2 is convergence on a scan already run; no new research request was made.
- Rung 3 (close sources: team chat, email, documents): skipped, `not_connected` for this task; none were needed for an evaluation of the repo's own strategy.
- Rung 4 (wider world): skipped by instruction (no web unless decisive). All outside claims come from `market.md` and are marked not validated. Two statements are labelled from model memory, not sourced (forecast-scoring practices and their abandonment); no recommendation rests on them alone.
