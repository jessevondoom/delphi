# Prometheus ⟦•^•⟧: first-user lens (panel round 1)

via delphi · Claude seat · single-family run, blind to the other seats

Lens: the first real user, other than the operator. I read `brief.md`, `process.md`, `odysseus.md`, and skimmed `market.md`, `daedalus.md`, `cross-family-diverge.md`. Market figures are from `market.md` and are not validated.

## The finding that runs through all four

Delphi's two differentiators, compounding knowledge and visibility into what the agents know, both pay off in week 3 or later. A user decides on day 1 or 2. Nothing compounds in an empty library, and a memory view has nothing to show before there is memory. So in every option below, the differentiator is either invisible in the first week or shows up in one place only: **the output**, as a claim you can check in under a minute. Any option whose first week depends on the user appreciating trust states or memory views will lose them before those features have anything to show.

## Option 0: current path

**Named first user:** nobody. Option 0 doesn't name one, which is the diagnosis.
**Realistic first user:** a heavy Claude Code user who finds the plugin or the repo.

- **Day 1.** Runs `install.sh`. The desktop app is unsigned (a standing decision), so macOS warns them on first launch. They run `delphi init` and meet 13 roles with theme names, 66 skills, Councils, Red cards and a spec-governed workflow. They ask a real research question. Going by the brief's own evidence (three scout runs, zero claims), they get "No claim could be drawn from the sources read", or a thin answer that took longer than Claude Research would have.
- **Decision:** they quit on day 1 or 2. The parts that work (failover, Councils, plugins) are things they already get from the free tools listed in the brief.
- **Week 3:** they don't come back.
- **What they tell a colleague:** "Very impressive, very governed, and I couldn't tell what it's for."
- **Visibility:** it never shows up. They never get far enough.

## Finalist 1 (A+G3): prove the loop

**Named first user:** the operator.

That is not a user test. It is the builder grading the build, and two problems follow.

1. **"Blind" grading by the operator can't be blind.** The operator designed Delphi's output format: trust labels, a dissent section, claim lists. They will recognise it within a paragraph.
2. **The rubric favours Delphi's own features.** It scores traceable claims and stated dissent, which are Delphi's features. Delphi can win the rubric and still lose the user.

The operator will be back in week 3 whatever happens, so their return tells us nothing.

**Realistic outside user:** a strategist or analyst at a 20-200 person company who already uses Claude Research or Gemini Deep Research at work. If A's ten answers were handed to them, they would read Delphi's answer next to the host's. The host's is longer, more fluent and arrived in eight minutes. Delphi's is shorter and labelled. If they can click a claim and see the quoted passage that supports it, that is the moment it earns its keep. If all they see is "validated" with no quote, they can't tell it apart from a confident citation.

## Finalist 2 (D): the research desk

**Named first user:** an engineering or product leader choosing agent tooling, who reads a fortnightly brief.

- **Day 1.** An email or a PDF arrives. They read it in six minutes.
- **Visibility:** this is the only option where it reaches a non-operator in week 1, and only as the brief's claim lines. Each line shows source, trust state, age and a dissent line.
- **Decision:** made on the content, not the machinery. They value it if it tells them something the free newsletters and vendor blogs in agent tooling don't. In a crowded field that is a hard bar.
- **Week 3:** if brief #1 changed one decision, yes. The credit goes to the operator, not to Delphi, and for a test that is fine.
- **What they tell a colleague:** "Jesse's brief is good, and he shows where each claim comes from." The second half of that sentence is the differentiator, said in a user's words.

**Realistic first user:** someone at a small firm who answers the same kind of question every month, such as a competitive-intelligence lead or a founder's chief of staff. For them the compounding claim can show by brief #3: "last time we said X at 'noted'; it is now 'contested' because of Y." No host deep-research mode does that, because each of its reports starts from zero. That one sentence is the strongest form the visibility differentiator takes for a real person.

## Finalist 3 (E+G2): shared team knowledge

**Named first user:** a three-person group sharing a GitHub organisation and arguing about the same market.

- **Day 1.** They receive a git repo of claim files and an instruction to propose claims by pull request.
- **Who it suits:** engineers get it at once. Strategists and analysts don't work in pull requests; to them this is homework.
- **Week 1:** one person (the operator) contributes and the other two read.
- **Week 3:** review fatigue. Odysseus's own forecast is 0.35 for review within 48 hours, and I'd put it lower.
- **Visibility:** this is where it would matter most. "Who said this, from where, and who agreed" is exactly what teams fight about. It is also where it is least reachable, because the content needs a working loop (A) underneath and a format non-engineers will touch.

**Realistic first user:** Gemini's version (G2) is closer: a technical founding team, five to twelve people, already living in Claude Code. Even then the first week is setup, not value. If no such group exists today, E has no first user.

## The research and strategy claim, tested skeptically

What does a strategist or analyst need that Claude Research, Gemini Deep Research and OpenAI deep research don't give them? Things they do **not** need: more sources, longer reports, or a second model agreeing with the first. The Strategy Science result (more overload, less sense of ownership) says longer output hurts.

What they plausibly need, in order of how testable it is:

1. **Checkable in 30 seconds.** Citation accuracy runs 40-80% and 3-13% of URLs are invented, so the analyst re-checks everything anyway (67% "still double-checking", §5). The value is the five load-bearing claims, each with the exact quoted passage and a link that resolves, checked in code. A "validated" label from another model is not trust; it is a second opinion from the same kind of system. Only the deterministic check is something a user can believe without reading it.
2. **What changed since last time.** Memory with dates: "in October we believed X; this source moved it to contested." Host modes are stateless per report, apart from file-sharing in Projects. This is Delphi's one structural edge, and it needs repeat questions in one domain to show. That is an argument for D.
3. **The strongest case against their own framing.** Deep research answers the question as asked and tends to confirm its premise. A dissent line that disagrees with the premise, not just with a detail, is rare and valuable. The evidence says Councils don't improve accuracy per token. Their user-facing value is exactly this: one dissent the reader didn't ask for.
4. **Not their own files.** Hosts now read Drive and Gmail, so that edge is gone.

**Bottom line:** the research claim holds for a narrow product. It is a short, recurring, checkable brief with a change log and one real dissent. It does not hold for "better deep research"; on breadth and fluency, hosts win and keep improving every quarter.

## Disagreements with Odysseus

1. **Sharpest: Finalist 1 has no user, so it can't be the first test.** Odysseus ranks A first under every goal because it is cheap and reversible. From my lens, A's judge is the one person who can't judge it. Keep A's ten questions and its URL/passage check, but have outside readers who already use a host mode do the grading. That makes D's judge the gate for A, not a follow-on.
2. **The visibility differentiator is not just a requirement on output. It is a week-3 retention feature.** Odysseus puts it on the face of the output, and I agree. But the trust state alone is weak on day 1. What survives is the quoted passage now, and the change since last time later. Put the "noted → contested" change log in brief #2. It is the clearest demonstration Delphi has, and none of the finalists schedules it.
3. **Option 0 is worse than "last": it actively costs first users.** Every week of install, plugin and app polish under 0 makes the day-1 experience richer and the day-1 answer no better. First users quit on the answer.

## Ranking (first-user lens)

1. **D, with A's head-to-head built in.** It is the only option with a real outside user in week 1, and the only one where compounding and visibility can show by week 3.
2. **A.** The right machinery work, but judged by the wrong person.
3. **E/G2.** The best fit for the visibility differentiator, but it has no user until a group exists, and its first week is setup.
4. **Option 0.** Its first user quits on day 1.

## Cheapest user test

- **Who:** three outside people, not friends of the project, who use a host deep-research mode at work at least weekly. Ideally analysts, strategists or CI leads.
- **What:** each brings one real question they must answer this week. The operator runs it through Delphi and through their usual host mode. Both outputs go back unlabelled, with formatting stripped to plain text and claims kept with their quotes and links.
- **What to ask:**
  - Which did you act on?
  - Pick one claim and check it. Did it hold, and how long did checking take?
- **The real signal:** whether they bring a second question unprompted within ten days. Two of three is a pass; zero kills the "better research" claim. Re-run the same person's question a month later to test "what changed".
- **Cost:** five working days and about six to eight operator hours.

## Questions only the operator can answer

1. **Name the first outside person.** Who are they, and do they already use a host deep-research mode? If you can't name three within two weeks, D and the test above fall, and A is the only option left.
2. **Will the user's choice be the judge, even against your rubric?** If outside readers pick the host output while Delphi scores higher on traceability and dissent, which verdict do you accept? If it is the rubric, A ranks first. If it is the readers, D does.
3. **Should the first user run Delphi themselves, or only receive its output?** If they must install it, the unsigned app, the onboarding and the role surface become day-1 blockers, and some of Option 0's installability work moves up. If they only receive output, freeze all of it.
