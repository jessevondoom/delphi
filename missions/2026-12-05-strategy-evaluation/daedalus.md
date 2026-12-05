# Daedalus ⟦•o•⟧: divergent strategies (stage 1)

via delphi · single-family run (Claude)

Written blind to the market scan, from `brief.md`, `docs/thesis.md`, `README.md` and the spec list. Five options. Option A is the current path, refined. B to E each break at least one assumption the brief names: that Delphi is a harness, that research is the differentiator, that Delphi is software rather than output, and that there is one operator per install.

One observation runs under all five. In two months Delphi built 153 specs, and the part it exists for (trusted, compounding research) is the part least proven live. Its three strategy research runs ended with "No claim could be drawn". That is not a plumbing gap. It says the product's centre of gravity has been the build machine, not the thing the build machine was meant to make. Any strategy has to answer that first.

---

## Option A: Prove the loop

**One sentence:** keep Delphi as it is, freeze breadth, and spend the next three months making one research-to-decision loop work on real questions, measured.

**Diagnosis.** Delphi has more surface than evidence. The research loop fails on ordinary sources (arXiv PDFs, publisher pages, step budgets), the knowledge base is empty in practice, and nothing yet shows that memory or a larger base helps. Each new spec adds surface while the evidence stays where it is.

**Guiding policy.** Measure before building. No new spec unless it fixes a failure seen in a live research run. Say no to new hosts and carriers, the app control plane (137/138a), Xenia phases 2-3, the agent registry, and console polish.

**Coherent actions.**
1. Pick 10 real questions the operator actually needs answered (the three failed strategy topics among them) and write them down as a fixed test set with "what a good answer contains", before running anything.
2. Run each through `/research` then `@strategist` then `/council`. For every failure, log the stage (fetch, extraction, claim, synthesis) and fix only the top two causes.
3. Re-run the set at a fixed cadence and publish the score in the README status section in place of feature claims.

*Six months:* the 10 questions score well enough that the operator uses Delphi instead of a plain chat for real work, and a second batch of questions shows whether a larger base helps (spec 037 finally has data).

**First user:** the operator, on their own strategy questions.

**Keeps / freezes.** Keeps the daemon, console, roles, Council, library, validator, research runner (112/114), knowledge search. Freezes Xenia, org bundles, relay, connectors, the app control plane, new carriers, the forge beyond its current cut.

**What you would have to believe.**
1. The research failures are a few fixable causes, not a long tail. *Test:* classify failures on the 10 questions; two causes should explain over half.
2. A Delphi answer beats a plain host chat with web search on the same question, as judged blind by the operator.
3. The operator will use it weekly once it works.
4. Proving it for one person is a step toward a "team" claim and not a dead end.

**Cheapest test (3 days).** Run the same 5 questions through Delphi and through a bare Claude Code session with web search. The operator grades the outputs blind. If Delphi does not win at least 3 of 5, the research machinery is adding cost, not value, and A is a polite name for sunk cost.

**Biggest way it fails.** The loop gets fixed, but it ends up only as good as a frontier model with web search. Then all the governance, trust ladder and Council machinery is overhead on a commodity result, and the operator has spent another three months learning that. A has the least upside of the five. It is still the right default unless one of the others tests better, because its cheapest test is also the test every other option needs.

---

## Option B: The forecast ledger

**One sentence:** turn Delphi from a harness into a method and an open file format for strategic decisions, whose core is dated, checkable forecasts that are scored when they resolve, so strategy gets the oracle the thesis says it lacks.

**Diagnosis.** The thesis is right that research and strategy have no test suite. Its answer is wrong. Sources, trust ladders and Councils improve inputs, but none of them tells you, later, whether the decision was any good. Strategy does have a delayed oracle: forecasts resolve. Nobody keeps score, so nobody, human or agent, gets calibrated. The plumbing is commodity, and a scored decision record is not.

**Guiding policy.** Ride on hosts and do not build a harness. A decision is a plain file (proposition, options, chosen bet, verbatim dissent, forecasts with dates and probabilities, tripwires). Delphi's contribution is the format, a skill pack that writes it from any host, and a small resolver that comes back on the date and asks "did it happen?". Say no to: the console as the primary interface, new carriers, the multi-role fleet as the selling point, Xenia.

**Coherent actions.**
1. Write the decision-record format as one short spec plus a JSON Schema. Take this very strategy run (`missions/2026-12-05-strategy-evaluation/`) as record #1, with its forecasts and tripwires.
2. Ship it as a skill plus a Panel template for Claude Code, Copilot and Codex. It runs on the existing plugin and Panel work (086, 123), with no daemon required.
3. Add `delphi ledger due`, which lists forecasts that have resolved, asks the operator for the outcome, and keeps a Brier score per person, per seat family and per role.

*Six months:* the operator has 30 to 50 scored forecasts, of their own and of their agents, a calibration chart, and evidence on whether cross-family dissent predicted the misses. The format is published openly and someone outside has used it once.

**First user:** the operator making product and strategy calls about Delphi itself, then one person they already advise or work with who makes quarterly bets (a product lead, a founder).

**Keeps / freezes.** Keeps the Council and Panel (as the generator of dissent), the plugins, the trust ladder (forecasts are claims with a resolution date), the event log. Freezes the console UI, the library and encyclopedia pages, connectors, org bundles, Xenia, harness seats beyond the existing ones. Delphi mostly becomes a format, a skill and a CLI verb.

**What you would have to believe.**
1. People will write explicit probabilities. *Test:* do the operator's own records carry them without nagging?
2. Enough forecasts resolve within 3-6 months to give a signal (short-dated tripwires, not 5-year bets).
3. Scored dissent changes behaviour: once a family or role is shown to be better calibrated, the operator weights it more.
4. A format can spread without a product around it (like ADRs did).
5. The research claim matters less than the decision claim.

**Cheapest test (2 days, then a wait).** Take the last 20 recorded Council verdicts and decisions in Delphi's history. Write down, after the fact, what each implied would happen, and check how many can be scored today. If under a third are checkable, decisions are not being framed as forecasts and the method needs teaching before tooling. Then put 10 dated forecasts in this strategy run and check them at 30 and 60 days.

**Biggest way it fails.** Forecast scoring is an old idea with a long record of people trying it and stopping: it is unrewarding, slow, and exposes the forecaster. A one-person ledger may never reach enough resolved items to mean anything, and by the time it does the operator has lost interest. There is also a real chance the format is too thin to matter as a product and too opinionated to spread as a standard. It would leave most of the 153 specs idle, and abandoning built work is emotionally harder than the analysis suggests.

---

## Option C: The glass box

**One sentence:** make Delphi the place a person goes to see, correct and curate what their agents (in any host) know, remember and were shown, and let the research claim be one use among several.

**Diagnosis.** Of the operator's two differentiators, the second is the stronger one, and the first may be wrong. Every host now has memory files, context compaction and subagents, and none of them lets a person see clearly what the agent saw, what it carried over, what is stale, and where a wrong belief came from. The failure that hurts users is not a missing library. It is not knowing why the agent believes something. Delphi already has the hard parts: an event log agents cannot write, memory derived from it, layers, staged notes, ratification.

**Guiding policy.** Be the inspector and editor of agent context, not the agent. Read the host's own transcripts and memory files (Claude Code project memory, CLAUDE.md/AGENTS.md, Codex sessions) as well as Delphi's own, and show them in the desktop app as one timeline: what entered context, from where, at what trust, and what was dropped at compaction. Allow edits that flow back as staged, ratified changes. Say no to running models yourself, the fleet of 13 roles as a headline, research as the headline, and the console as a work surface.

**Coherent actions.**
1. Build a read-only importer for one host's session transcripts and memory files into Delphi's event log. It is deterministic code, with no model.
2. In the app, a "what did it know" view for one session: each context item with its source, age and trust, plus the memory changes the session made.
3. One write path: the operator retires or corrects a memory item, and the change goes back to the host's file as a reviewed diff.

*Six months:* the operator opens the app after every significant host session. Two people outside use it to debug why their Claude Code "remembered" something wrong. Delphi's own fleet is optional.

**First user:** a heavy Claude Code user with a large CLAUDE.md and memory directory (the operator is one: their MEMORY.md index runs to over a hundred entries) who has been bitten by stale memory.

**Keeps / freezes.** Keeps the event log, episodic memory (065), memory lifecycle (050), the teaching pipeline (129), the desktop app (111, 117, 130), provenance and taint labels (141, 145), the trust ladder. Freezes the Council as a product line, the research runner, harness seats and carriers, the build forge, org bundles, Xenia.

**What you would have to believe.**
1. Stale or wrong agent memory is a felt, frequent pain. *Test:* count incidents in the operator's own recent sessions.
2. Host formats are stable enough to import without constant breakage.
3. Hosts will not ship a good native inspector within six months. This is the riskiest belief.
4. A read-mostly app is used, not just admired.

**Cheapest test (2 days).** By hand, with a script and no product, take 5 of the operator's recent Claude Code sessions where something went wrong, and reconstruct "what was in context and why". If the reconstruction would have changed what the operator did in at least 2 of 5 cases, the value is real. If the operator shrugs, C is a feature.

**Biggest way it fails.** Hosts own their context, and they can ship this view natively in a release cycle. Anthropic, OpenAI and GitHub all have reasons to. Delphi would then be a third-party viewer chasing private formats that change without notice. Visibility is also something people say they want and rarely open: observability tools tend to be used during incidents and ignored otherwise.

---

## Option D: The research desk

**One sentence:** stop treating Delphi as a product for others to run, and use it as the operator's own instrument for producing sourced research briefs in one narrow domain for real readers, so that output quality, not features, is what gets judged.

**Diagnosis.** Nobody but the operator has used Delphi, and the operator mostly uses it to build Delphi. No outside human has ever judged a research result. A software product for research teams needs adoption to get feedback, and adoption needs proven quality, which is circular. Break the circle by selling (or giving) the output, not the tool.

**Guiding policy.** One domain, one reader, recurring deliverables. The software exists to make the operator's briefs faster and better sourced. Say no to: installability for others, plugins as a priority, the multi-host story, org bundles, signed releases as a focus, generality of any kind. Breaks the assumption that Delphi is software for other people. It may be one later.

**Coherent actions.**
1. Choose a domain where the operator has standing and where sources are reachable and checkable: for example, the AI developer-tool and agent-harness market itself, which the operator already tracks. Commit to a fortnightly brief for 3 to 5 named readers.
2. Every brief is produced through Delphi and carries its claims, trust levels and dissent. After each one, record what the operator had to fix by hand, and fix the top cause in code.
3. After six issues, ask the readers what they acted on and what they distrusted.

*Six months:* 12 briefs, a library that has really compounded in one domain (so the compounding claim gets its first real test), a list of what readers valued, and an evidence-based answer to "is this a product, a service, or neither?".

**First user:** a specific reader, such as one engineering or product leader the operator knows who has to decide which agent tooling to adopt, and who would read a fortnightly sourced brief.

**Keeps / freezes.** Keeps the research runner, library, validator, sources cache (142), evidence packs (144), writer and document output (095), Council for the "so what" section. Freezes plugins and host parity, the app control plane, carriers, Xenia, org bundles, the forge, relay.

**What you would have to believe.**
1. A narrow domain makes the research loop work where broad questions failed. *Test:* the first brief's claims are mostly from primary sources.
2. The compounding claim shows up within one domain over 6 to 12 issues: later briefs take less operator time and reuse validated claims.
3. Real readers value traceable claims and visible dissent over a fluent summary.
4. The operator wants to be a publisher for a while.

**Cheapest test (5 days).** Produce one brief on one live question for three named readers, with Delphi, and time how much was fixed by hand. Ask each reader one question: "Would you want the next one, and what would you do differently because of this one?" Two yeses is a signal. Zero ends the option.

**Biggest way it fails.** The operator turns into a part-time analyst, and the hand-fixing never shrinks because the hard part of good research is judgment, not plumbing. Delphi then becomes a private tool with a single user, which may be fine as a personal instrument but does not "matter" in the sense the brief asks about. There is also a risk that the chosen domain, agent tooling, moves faster than any library can stay current, which would test the 30-day recheck design harder than it can stand.

---

## Option E: The shared repo

**One sentence:** drop "one operator per install" as the unit, make a small team's knowledge a git repository that every member's agents read from and propose into through pull requests, and test the thesis's actual claim about teams.

**Diagnosis.** The thesis is a claim about teams ("every person works from the same trusted understanding"), and the architecture forbids teams: one operator, no server, alignment through org bundles and Xenia, signed records moving between installs. That is the most complex possible way to share a baseline, and none of it has run against a real organisation. Meanwhile teams already share text through git hosting, with review, identity, history and permissions included.

**Guiding policy.** Git hosting is the server; Delphi stays serverless. Claims, sources, decisions and lessons are files in a shared repo. Agents propose by branch and pull request. A human merges, which is the trust ladder's "validated" step, done in review tools everyone already has. Say no to: Xenia's own signatures and transport, org bundle distribution machinery, any hosted Delphi service.

**Coherent actions.**
1. Define the on-disk layout of the library as a plain repo (largely what 055/142 store already) and make `/research` able to open a PR into it instead of writing locally.
2. Make retrieval read from a checkout of that repo at task start, with search over it locally, as now.
3. Run it with the operator plus 2 people for a month on one shared question area. Measure: claims proposed, merged, contested, and reused by someone other than the proposer.

*Six months:* one small team keeps a shared repo with a few hundred reviewed claims, and there is a reuse number: how often person B's agent cited a claim person A's agent found. That number is the thesis's test.

**First user:** a three-person group around the operator (colleagues, a co-founder, a client team) who already share a GitHub organisation and argue about the same market.

**Keeps / freezes.** Keeps the library, trust ladder, validator, local search, roles, plugins (members may use their own host). Freezes or retires Xenia (011, 012, 022), the org bundle trust machinery (023-027) beyond a simple pinned repo, federation (007), relay. Keeps "no server" in letter, bends it in spirit.

**What you would have to believe.**
1. People review knowledge PRs. *Test:* median time-to-review for the first 20.
2. Reuse across people happens: someone cites a claim they did not find.
3. Git's review model is enough trust machinery, and signatures add nothing a small team needs.
4. The operator can recruit two people for a month.

**Cheapest test (4 days).** Without new code: export the current library to a repo, invite two people, and ask each to answer one question using it with their own agent of choice, contributing back what they find as a PR. Watch whether anyone reviews the others' PRs within 48 hours.

**Biggest way it fails.** Knowledge PRs are a chore nobody reviews, so the repo fills with unreviewed "noted" claims or stalls. This is the wiki failure, and the thesis's own first falsifier ("operators accept the baseline without reading it"). It also asks the operator to recruit and manage people, which costs exactly the attention the brief calls scarce. And it reverses a decision the operator has confirmed twice, so it must be argued on evidence, not taste.

---

## Where these overlap

Some moves pay off under every option, or under four of five:

| No-regret move | Serves |
| :-- | :-- |
| A fixed set of 10 real questions with a blind comparison against a plain host session | A, C (baseline), D, E; it is the evidence every option is missing |
| Freeze new carriers, Xenia phases 2-3, the app control plane and federation until a test above passes | all five |
| Write this strategy run's own forecasts and tripwires with dates | B directly; the decision memo needs them anyway |
| Replace feature claims in the README status section with measured results | all five |
| Stop using Delphi-building as the main dogfood; at least half of operator hours on non-software questions | A, B, D, E |

The comparison test against a bare host session is the one experiment that changes the ranking most. If Delphi loses it, A and D weaken and B and C, which do not depend on the research loop, rise.

## The labyrinth warning

My blind spot is building the elaborate thing. Where I suspect it here:

- **B** wants a schema, a resolver and per-family Brier scores before there is a single resolved forecast. A markdown table of forecasts and a calendar reminder would test the same belief. Build nothing until 10 forecasts have resolved.
- **C** quietly assumes importers for several hosts' private formats. One host, read-only, done by hand first, is the real option. Anything more is a platform bet on formats Delphi does not control.
- **E** says "git is the server" as if that were simple. Merge conflicts in claim files, identity mapping and retrieval over a moving checkout are each a spec. The cheapest test deliberately skips all of that.
- **The whole set** shares a trap: each option keeps some of the 153 specs alive "for later". The honest version of any of them freezes more than it says, and the governance apparatus (No Spec No Build for a one-person project, five gates, merge flow) may itself be the largest over-built thing in the repository. It is not among the options because the brief did not ask, but it is where operator attention goes.
