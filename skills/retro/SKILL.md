---
name: retro
description: "Opt-in blameless retrospective after a major inflection point: shipped release, rollout, campaign or operator-called incident (post-mortem). Off by default, never auto-triggered. Checks premises and saves reopen triggers."
authorized_agents:
  - orchestrator
  - architect
  - strategist
  - builder
  - investigator
  - validator
  - red-team
  - advocate
  - writer
required_permissions:
  - read:all
  - shell:scoped_scripts
---
# Blameless Retro

Learn from a major inflection point, whether it went well or badly. The subject is the systems and processes that shaped what happened, not who is at fault. Off by default: it runs only when the operator asks for it.

## When to use
- The operator asks for a retro on a rollout, feature release, campaign, migration or other turning point with something to learn.
- The operator calls an incident and asks for a retro or post-mortem on it.
- In everyday words: blameless retro, retrospective on the release, post-mortem, what did we learn, after-action review, debrief.
- Opt-in only: never start one because a check failed, a release shipped or something looks like an incident. At most, say one could be worth running and wait for a yes.
- Not for a routine look back at a piece of work and its retries (`retrospective-facilitation`).
- Not for imagining failure before the work starts (`scenario-and-premortem`, `spec-premortem`).
- Not for finding the cause of a fault that is still open (`delphi:investigator`), and never a review of a person's performance.

## Steps
1. **Confirm the call and frame it.** Record who asked, the event, the time window, what was expected and what a useful answer would change. No yes from the operator, no retro.
2. **Search the library first.** `delphi library search <words>`, one subject at a time, and `delphi decision list` for what was decided going in. Earlier retros and reopen triggers that have since fired are leads.
3. **Gather the record before the explanations.** Logs, history, checks, messages about the work and published results. `delphi capture <file|url>` what you may rest on; a memory or a summary of a page is not source text. Label how much you read.
4. **Build the timeline.** Dated events, each with its pointer: what was known at the time, what was done and what happened. Keep hindsight out of "what was known".
5. **Write it blameless.**
   - Name roles, handoffs, tools, gates and defaults, not individuals. "The release step had no second check", not "someone forgot".
   - Ask what made each action reasonable at the time, and what would have let anyone in that seat do otherwise.
   - Cover what went well and what was luck, as well as what failed. Expect several contributing conditions, not one root cause.
6. **Run three checks before writing the lessons.**
   - **Unchallenged premises:** what did the plan, and what does this account, take for granted (audience, load, dependency, date, "the check covers it")? Test each load-bearing one or list it as untested.
   - **Softened verbs:** find where *may, appears, coincided, reported* hardened into *caused, proved, did*. Put the source's verb back.
   - **Reopen triggers:** every lesson and change names the event or evidence that would overturn it, the next check, its owning role and a date where one applies.
7. **Propose few changes.** At most three, each a habit, an automated check or a change to a plan or spec, each with evidence. A proposal is not a decision.
8. **Check and save.** `delphi check <file> --strict` for pointers, quotes and numbers, and `delphi check sources <file>` for the kind of source under each claim. A pass does not show that a cause is right.
   - A learning: `delphi finding save --question '<q>' --conclusion '<c>' --status confirmed|likely|ruled_out|open --evidence <pointer>`, with the reopen trigger in the conclusion.
   - A change the operator approves: `delphi decision save '<their exact words>'`. Save only their words; if they state no reopen trigger, keep yours in the finding and the retro.
   - A report that is to stay: `delphi library made <path> --as work-output`.
9. **Before it leaves the project.** For a report other people will read or a costly change, get a reader who did not write it (`fresh-read`). Sharing is the operator's choice and opt-in (`D-120`): never publish or send on your own. They may hold back parts, publish by hand (`share_mode = "manual"`) or pull a project out at any time. Incident details stay local unless the operator says otherwise.

## Output format
- **Frame:** event, who called it, window, as-of date.
- **Bottom line:** what was expected, what happened, and the main thing to learn.
- **Timeline:** date | event | what was known then | source.
- **What helped, what hindered, where we were lucky:** conditions in systems and processes.
- **Premises:** held | broke | untested.
- **Changes (at most three):** change | evidence | owning role | next check and date | reopen trigger | `proposed` or `approved`.
- **Gaps and checked by:** what was not found, and whether anyone but the author compared it with the sources.

## When facts are missing
- Write `not found` with where you looked. A gap in the record is itself something to learn from; do not fill it with a likely story.
- Where accounts differ, give both and say what would settle it.
- If the effect of a rollout or campaign is not measured yet, say so and set the next check and its date.
- If the event is still unfolding, record the timeline so far and hold the lessons.

## Done when
- The operator asked for it.
- The timeline rests on sources, and no person is named as a cause.
- The three checks of step 6 were run, and each lesson has a next check and a reopen trigger.
- `delphi check` was run and what it still reports is shown to the reader.
- Nothing was saved as a decision without the operator's words, and nothing was shared without their yes.
