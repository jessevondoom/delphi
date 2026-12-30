---
name: security-theater
description: "Test a guard before it goes in: does this prompt, limit, refusal or warning stop anything, or only slow the user down? Use when writing or reviewing a rule, a security finding or an approval step."
authorized_agents:
  - architect
  - red-team
  - orchestrator
  - builder
required_permissions:
  - read:all
---
# Security theater

A guard that the same person, program or attacker can simply go round protects nobody. It costs the user something every day, and teaches them to click through the guards that matter. Keep it out, however real the danger it names.

## When to use
- You are about to write, propose or defend a prompt, a limit, a refusal, a confirmation, a warning or an approval step for safety's sake.
- A security review, a threat model or a red team asks for one.
- A user says something keeps asking, blocks them for no reason, or gets in the way.
- In everyday words: pointless friction, annoying prompt, why does it ask, too strict, unnecessary confirmation, is this check worth it.
- Not for judging whether a kept guard is well built: that is `threat-modeling`.

## Steps
1. **Say what it stops, in one sentence:** who does what, and what is lost. "Untrusted text" or "defence in depth" is not an answer.
2. **Go round it.** Take the same actor, with what they already hold at that point: a shell, the files, the host's own tools, the account, another program. Can they get the same result without passing the guard? Look at what the host allows, asks and refuses here; do not guess it from its manual.
3. **If they can, ask what is left.** Does it catch an honest mistake? Does it keep a record true? Name the mistake or the record. "It raises the bar" is not one.
4. **Give one verdict:**
   - **Protects:** someone is stopped who has no other way. Keep it, at the point where it works, and say what it does not stop.
   - **Helps:** it stops nobody, but catches a named mistake or keeps a record true. Keep the lightest form: show it, and stop only where going on would lose something or make a record false. Never call it security.
   - **Theater:** neither. Leave it out, or take it out.
5. **Check the reason too.** A sound rule with a false reason grows more rules like it. Mend the words.

## What usually protects
Do not cut these because the user finds them slow; make them quicker. **Never ask twice:** a request that names the thing is the yes. Ask again only when something they could not have known has turned up, such as a password in the folder.
- **What leaves the computer:** publishing, sending, sharing, and secrets inside it.
- **What cannot be undone,** or spends money, or acts in someone's name.
- **Other people:** their accounts, their data, other users of the same computer.
- **What comes from outside and will be trusted later:** a download, a package, a colleague's file.
- **Work nobody is watching.**
- **A limit the host or an organisation sets.** Never offer a way round it; where the host asks, ask at least as much.

An attacker who already controls the agent is past most guards inside it. Put the effort where they come in, or where the harm leaves.

## In a review
- **Proposed theater is never a finding to fix.** A proposed guard that fails the test gets no severity and no work. Name the danger in one line under **Known, not pursued**, with how the guard would be gone round.
- **Write it down once,** so that the next review does not raise it again: `delphi finding save --status ruled_out`, with that line as the conclusion and the review as evidence.
- **Reopen it** when the way round closes, for example when the host starts to refuse the same action.
- **An existing guard already in place** that fails the test is itself a finding proposing removal: say what it costs the user, and propose taking it out.

## Output format
One line for each guard: what it stops, the way round or "none found", the verdict, and what to do.

## When facts are missing
If you cannot tell what the host allows, the verdict is **unknown**: say which observation would settle it. Do not add the guard meanwhile, except on something that leaves the computer or cannot be undone.

## Pitfalls
- Answering an objection by adding a guard.
- Taking a real danger as proof that this guard helps against it.
- Calling everything theater. A guard someone could go round only with effort they do not have, or access they do not hold, still protects.
- Adding a prompt because the action is on the list above, when the user has just asked for that very thing.
- Cutting a check that finds damage or a slip. That is care, not security.
