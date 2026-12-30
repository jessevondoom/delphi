---
name: task-decomposition
description: "Split an agreed goal or spec into tasks that one person or agent can finish and someone can check, with their real dependencies. Use before starting or handing out multi-step work."
authorized_agents:
  - orchestrator
input_schema:
  type: object
  required: ["goal"]
  properties:
    goal:
      type: string
      description: "Path to the approved spec or the operator's goal"
    work:
      type: string
      description: "Mission id the plan belongs to"
output_schema:
  type: object
  required: ["plan"]
  properties:
    plan:
      type: string
      description: "Path of the plan file"
    waves:
      type: integer
      description: "Number of parallel waves"
required_permissions:
  - read:all
  - write:project
---
# Task Decomposition

Break a goal into the smallest set of tasks that can each be handed to one agent and verified on its own.

## When to use
- A request needs more than one agent or more than one sitting.
- Not for a single edit or a question: just do it.
- In everyday words: to-do list, break into tasks, who can do what, assign, split the work.

## Steps
1. Read the approved spec (or the goal). If non-trivial software work has no agreed spec, say so and get one first (`spec-authoring`).
2. List deliverables, not activities: each task ends in an artifact someone can check (a file, a passing test, a report).
3. Give each task a short `id`, one owner-shaped sentence, and a `tier`: `deep-reasoning` (design, ambiguity), `code-craft` (implementation), `high-context-discovery` (broad reading), `fast-triage` (mechanical).
4. Add `depends_on` only for a real data or ordering dependency. Fewer edges means more parallel work.
5. Link each task to the spec it implements, where there is one, and give a rough `weight` (1 small, 5 large).
6. Write the plan from `templates/task-dag.yaml`.
7. Check it by eye: every `depends_on` id exists and there is no cycle. A cycle means two tasks are really one, or a dependency points the wrong way.

## Done when
There is no cycle, every task has a verifiable deliverable, and you can name the longest chain.

## Pitfalls
- Tasks named after phases ("research", "implement") instead of deliverables.
- Serial chains where tasks only share a topic, not data.
- Choosing a tier by habit: the tier sets cost, so justify `deep-reasoning`.
