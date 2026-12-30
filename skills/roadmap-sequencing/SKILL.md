---
name: roadmap-sequencing
description: "Build a roadmap: order several projects or deliverables into milestones by dependency and risk, with the riskiest unknown early. Use to plan a quarter or prioritize what comes first."
authorized_agents:
  - strategist
input_schema:
  type: object
  required: ["goals"]
  properties:
    goals:
      type: array
      items: {type: string}
      description: "Outcomes to deliver"
    constraints:
      type: string
      description: "Deadlines, capacity or ordering limits"
output_schema:
  type: object
  required: ["roadmap"]
  properties:
    roadmap:
      type: string
      description: "Path of the validated milestone plan"
    critical_path:
      type: array
      items: {type: string}
      description: "Milestone ids in order"
required_permissions:
  - read:all
  - write:project
---
# Roadmap Sequencing

Sequence by dependency and risk, not by enthusiasm.

## When to use
- Several deliverables depend on each other, or a goal spans several projects.
- In everyday words: which first, in what order, priorities, phases, timeline, next quarter, schedule features.

## Steps
1. Turn each goal into milestones that ship something usable. A milestone with no observable result is a task.
2. Record real dependencies only: what must exist before this can start.
3. Give each milestone a `weight` for relative effort and, where it applies, link the spec it delivers.
4. Put the riskiest unknown early, where discovering it is cheap, and anything the operator must decide or provide ahead of the work that needs it.
5. Write the plan from `templates/milestones.yaml` and check it by eye: every `depends_on` id exists, there is no cycle, and you can name the parallel waves and the critical path.
6. Where the roadmap delivers a strategy written in the `strategy-kernel` layout, match each milestone to an action (`A1…`) in its trace. A milestone with no action in the trace is flagged in the plan: either the strategy lacks an action or the milestone is outside it.
7. Read the critical path. If it is longer than the constraints allow, cut scope or break a dependency; do not just reorder.
8. A date the plan expects and does not control (a dependency landing, a decision arriving, an effect showing) is a forecast: write `Forecast (YYYY-MM-DD): …` on its own line with a `Tripwire:` line under it, an observable that would show it wrong. No tool checks this; check it by eye.

## Done when
There is no cycle or unknown id, the critical path is named, and each milestone states what is true when it ships.

## Pitfalls
- A flat list presented as a sequence.
- Everything on the critical path: that is a sign dependencies are overstated.
