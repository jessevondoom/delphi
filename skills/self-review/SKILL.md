---
name: self-review
description: "Run an internal second-family self-review of your own draft, design, or argument and consolidate the result under one role badge header (W-8, ROLE-10). Use before presenting consequential non-coding or design work."
authorized_agents:
  - orchestrator
  - architect
  - strategist
  - builder
  - validator
  - red-team
  - investigator
  - scout
  - writer
  - advocate
  - administrator
  - assistant
  - messenger
required_permissions:
  - read:all
  - shell:scoped_scripts
---
# Self-Review

An internal stress-test before you speak to the operator. Any Delphi role — for example `@daedalus` (`architect`), `@odysseus` (`strategist`), `@hephaestus` (`builder`), or `@apollo` (`writer`) — may spawn an internal second-family instance of itself to attack its own draft, design, or argument, then deliver **one consolidated reply under that single role's badge header** (`W-8`, `ROLE-10`).

## When to use
- You hold a draft design, strategy, memo, argument, or plan that matters and has no compiler to catch quiet failures (`docs/PHILOSOPHY.md` §6).
- You want an independent second-family read *before* presenting your position to the operator.
- In everyday words: sanity-check my draft, stress-test this before sending, second-family self-check, check my blind spots.
- Not for trivial, reversible, or mechanical edits.
- Not for a separate multi-role panel or Council (`council`).
- Not for a formal external sign-off before publishing or sharing (`fresh-read` `Before it goes out`).

## Steps
1. **Finish your draft first.** Write the draft, design, or argument — plus the sources, assumptions, and proposed decision it rests on — to a temporary file or self-contained block. Do not include your doubts or hints about where you expect trouble.
2. **Choose a second model family.**
   - Preferred: call `delphi ask --family <other> <file>` where `<other>` is a distinct model family (in another CLI or as a distinct model family inside the same CLI, per `D-127`).
   - If you have no shell or cannot run `delphi ask`, use a fresh subagent/worker running a different model family inside the same CLI with the draft pasted whole.
   - **Honest degradation (`PURP-3`, `D-124`):** if only one model family is reachable, run the peer anyway if it helps break framing bias, **or** note the skip — and label the check **`same-family`**. Never present a same-family pass as cross-family independence.
3. **Ask for non-coding rigor, not copyediting.** Give the internal peer the draft and its sources, and ask it to check all four failure modes from `docs/PHILOSOPHY.md` §6:
   - **Unchallenged premises:** What does the draft take for granted that would break the conclusion if false?
   - **Softened verbs / unproven leaps:** Where does a hedged claim (*"reported"*, *"suggests"*, *"one sample"*) silently harden into fact (*"known"*, *"proves"*, *"causes"*)?
   - **Convergent cliché:** Where does fluent, familiar wording hide a vague answer, a recycled framework, or a false consensus?
   - **Missing falsification / reopen triggers:** Which load-bearing claims lack the one piece of evidence that would kill them, or fail to record what would change your mind?
   Ask for concrete lines, quotes, or claims — not formatting polish or polite agreement.
4. **Verify findings before adopting them.** Check each objection against the underlying source, code, or spec yourself. Drop findings that misread the source, and keep real flaws even if they hurt your draft. Do **not** paper over a flaw by hedging every sentence; fix the premise, verb, or missing trigger.
5. **Consolidate into ONE reply (`W-8`, `ROLE-10`).** Never emit two separate role reports, a second badge header, or a fake back-and-forth transcript. Report back once under your own single role badge header (first person, `I`), folding in:
   - your final revised position,
   - what the internal self-review found and changed (or rejected, with why),
   - the provenance label (`cross-family: <peer-family>` or `same-family`), and
   - what remains unresolved or unchecked.

## Output format
One message under your single role badge header (`**⟦…⟧ Name (role, via delphi)**`, hard line break, text on the next line — no second badge header anywhere in the reply):

- **Position:** your final, revised draft, design, or recommendation in first person (`I`).
- **Self-review label:** `cross-family: <model-family>` (or `same-family` — explain briefly if no second family was reachable).
- **Changed after self-review:** bulleted fixes for unchallenged premises, softened verbs / unproven leaps, convergent cliché, or missing falsification / reopen triggers (one line each: what was weak → what changed).
- **Rejected or open objections:** any peer finding you declined (with the reason) and any flaw that still stands for the operator to decide.
- **Reopen triggers:** the concrete evidence that would overturn your final position.

## When facts are missing
- If the peer cannot read a cited source, label those claims `not checked` — never let them pass as reviewed.
- If no second model family is reachable, label the run `same-family` (`PURP-3`, `D-124`) rather than omitting the label or implying independence.
- If the self-review call times out or errors out, say `self-review failed (<reason>)` and present the draft as author-only.

## Done when
- The internal peer checked unchallenged premises, softened verbs / unproven leaps, convergent cliché, and missing falsification / reopen triggers.
- Every accepted or rejected objection was checked against the actual source or artifact.
- The check is honestly labelled `cross-family: <model-family>` or `same-family` (`PURP-3`, `D-124`).
- The output is **one consolidated reply under one role badge header** (`W-8`, `ROLE-10`), with no second badge header or separate peer report emitted.
