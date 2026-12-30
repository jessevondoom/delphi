---
name: retrospective-facilitation
description: "Run a short retrospective after a project or incident: what went well, what cost time, what kept repeating, and at most three changes with an owner."
authorized_agents:
  - orchestrator
input_schema:
  type: object
  required: ["work"]
  properties:
    work:
      type: string
      description: "Mission id to review"
output_schema:
  type: object
  required: ["retro"]
  properties:
    retro:
      type: string
      description: "Path of the retrospective note"
    candidates:
      type: array
      items: {type: string}
      description: "Proposed lessons or script promotions"
required_permissions:
  - read:all
  - write:project
---
# Retrospective Facilitation

Find the few things that cost the most and change how the team works next time.

## When to use
- A project or a piece of work is finished, or it took repeated retries.
- In everyday words: look back, lessons, sprint wrap-up, what should we do differently, post-mortem, debrief.

## Steps
1. Gather the facts first: time and turns used, retries, review rounds, escalations, and failed checks per task, from the log or the history. Do not rely on memory.
2. Ask each person or role involved three things: what slowed it down, what it would do differently, what rule or tool was missing.
3. Separate causes from symptoms. A flaky test is a symptom; a missing isolation rule is a cause.
4. Pick at most three changes. For each, say whether it is a habit to change, a rule an automated check should enforce, or a change to the plan or spec.
5. Write a short retrospective: facts, causes, the chosen changes, and who owns each.

## Done when
Every proposed change names an owner and the evidence behind it, and nothing is promoted without verification.

## Pitfalls
- A list of ten lessons: the cap is deliberate.
- Turning an unverified finding into a standing rule.
