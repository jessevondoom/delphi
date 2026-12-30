---
name: council
description: "Run a Council or Panel: three to five agents give separate views on one costly decision, then answer each other once, with a second AI model where there is one. Use when asked for a panel review or several views."
authorized_agents:
  - orchestrator
required_permissions:
  - read:all
---
# Council

Three to five separate views on one decision, then one round of replies. The operator decides.

## When to use
- The operator asks for a Council, a Panel or several views on a decision that is costly to undo.
- Never start one unasked; at most, offer it in one line.
- In everyday words: second opinion, different experts, different agents weigh in, argue both sides.
- Not for a question with an answer you can look up.

## The folder
Keep the Council in one folder, so that code can check it. `delphi check council <folder>` reads it, starts nobody and says what is missing. No shell? Go through the same points by eye.

- `brief.md`: the question, what is known with its sources, the limits, what the answer must decide, the files every seat reads, and a line such as `Length: 900 words`.
- `round1/a.md`, `b.md`, `c.md`: one paper a seat, named by letter, never by role.
- `round2/a.md` and so on: the replies.
- `answer.md`: the result.
- `seals.txt`: written by the check, never by you.

## Steps
1. **Write the brief.** Say how many agents it takes.
2. **Round 1, blind.** Start the seats together, each a separate worker given the brief and its letter, on different models where you can. Keep the other papers out of its reach, not only out of its prompt. Its paper has five headings: `## Position`, `## Reasons`, `## Case against` (the strongest one), `## What would change it`, `## Not known`. Each point it makes has its own heading: `### A1 …`, `### A2 …`. It captures the pages it quotes and cites them as `[s-…]` on the same line.
3. **Seal it.** Run the check. Hand a failed paper back to its seat; never mend it yourself. When all pass, the check writes the seals, and nothing in round 1 changes after that.
4. **Round 2.** Give every seat all the papers and the captured pages they cite. It opens the sources behind the claims it doubts, answers every point of the others on a line of its own, `- B1: agree, because …` (or `disagree`, `unsure`), and says what it now changes in its own.
5. **Outside critic, also in round 2.** With a shell and no second model among the seats, run `delphi ask --family <other> <file>` on the papers in one file. Read the findings file it names.
6. **Write the answer,** naming every point by its id, then run the check again. A seat that writes it has a side: have an agent that held no seat read it against the papers. Is each dissent there, in its own strength? Does each "all agree" hold?
7. **Stop.** No third round.

One model family only? Say so plainly. No workers on this host? Say so, take the seats in turn, and mark the result as weaker. A paper cut off by a time limit is an error, never an answer.

## Output format
`answer.md`, and what you show the operator:
- **Decision needed,** in one sentence.
- **Recommendation,** with its main reason.
- **How the seats split,** by point, and who moved in round 2.
- **Strongest dissent,** in its own words.
- **Still unknown,** and what would settle it.

Add what the outside critic found, or that there was none. If the answer proposes a test, say how often its pass mark or stop rule would go wrong by chance. Save the decision only when the operator makes it, in their words.

## Example
Should a museum sell a building to fund repairs? Seats: strategist, advocate, administrator, red-team.

## When facts are missing
A seat writes `not known`, never a guess, and says whether knowing would change its position.

## Pitfalls
- Counting agreement between seats of one model as evidence.
- Smoothing a split into "broad agreement".
- Taking a passed check for a fair answer: it counts points and compares words, no more.
