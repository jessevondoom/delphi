---
name: navigate-requirements
description: "Find out which rules apply and what a policy, regulation, grant or contract requires, whether you are eligible, what paperwork to send, and how to get permission or approval through governance: what is mandatory and who signs off."
authorized_agents:
  - administrator
required_permissions:
  - read:all
---
# Navigate Requirements

Go from a pile of rules to a short list: what applies, what must be done, who says yes, and what to do first.

## When to use
- A policy, law, standard, contract, grant or tender sets conditions and someone must meet them.
- Work needs approval and it is not clear whose, or in what order.
- Two rules seem to conflict, or a rule seems to block the work.
- In everyday words: am I allowed to, do we need permission, compliance, governance, paperwork, eligibility, application form, company policy, rules, red tape, licence, hold a public event, sign off.
- Not for writing what a new product must do (`spec-authoring`).

## Steps
1. **State what the person wants to do,** where, by when, and who they are in it. Rules apply to a case, not in general.
2. **Collect the rules.** For each: its title, who issued it, its version or date, and whether it is in force. Read the rule itself, not a summary of it. If you cannot open it, list it as `not read`.
3. **Pull out each requirement** with its clause number and exact words. One requirement a row.
4. **Sort each one:**
   - **Must:** the words require it ("must", "shall", "is required").
   - **Should:** advised; leaving it out needs a reason.
   - **Custom:** people do it and no text requires it.
   - **Unclear:** the words can be read two ways. Give both readings.
   - **Does not apply:** say which words put this case outside.
5. **Check against the case.** Met, not met, or not known, with what shows it.
6. **Map the approvals:** who decides, what they need to see, in what order, how long it takes, what can run side by side, and who can grant an exception.
7. **Find the longest wait** and the requirement most likely to stop the work. These come first.
8. **Where two rules conflict,** quote both and say who has the standing to settle it. Do not settle it yourself.
9. **Write the next three steps,** each with a person and what to send them.

## Output format
```markdown
**Short answer:** <can this go ahead, and what stands in the way>

**Rules collected:** <title, issuer, version or date, in force / `not read`>

| Requirement | Source and clause | Exact words | Kind | State | What to do |
| :-- | :-- | :-- | :-- | :-- | :-- |

**Approvals, in order:** <who, what they need, how long, what runs side by side, who can grant an exception>
**Unclear, and who can settle it:** <question: person or office>
**Next three steps**
1. <step>: <who> — send: <what to send them>
```

## Example
A community choir wants to hold a concert in a public park.
- **Must, not met:** written permission from the parks office (park rules, clause 4). It takes the longest, so it is asked for first.
- **Custom:** "everyone tells the police". No text found that requires it.
- **Unclear:** whether a singer's microphone counts as "amplified music" (clause 9). The parks office can settle it; ask in the same letter.

(The rules in this example are made up, to show the form.)

## When facts are missing
- Never supply a clause, a deadline or a fee from memory. Write `not found` and where to look.
- A rule known only from a web page about it is `second hand` until its own text is read.
- A processing time nobody states is a question for the office, not an estimate.
- Where law, safety or much money hangs on a reading, say that a qualified person must confirm it.

## Done when
Every requirement has a clause and a kind; every approval has a person or an office; what was not read is listed; and the person knows what to send, to whom, today.

## Pitfalls
- Treating the strictest reading as the rule, or the easiest one.
- An old version of the policy.
- A long table with no short answer above it.
- Calling something forbidden because no text allows it, without saying so.
