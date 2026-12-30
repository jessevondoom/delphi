---
name: handoff-packaging
description: "Write a brief for another agent, worker or session: the objective, pointers to files and lines, constraints, when it is done and when to stop. Use before delegating work."
authorized_agents:
  - orchestrator
input_schema:
  type: object
  required: ["objective"]
  properties:
    objective:
      type: string
      description: "What the receiving agent must produce and why"
    target:
      type: string
      description: "Receiving role"
    sources:
      type: array
      items: {type: string}
      description: "Files and line ranges that matter"
output_schema:
  type: object
  required: ["envelope"]
  properties:
    envelope:
      type: string
      description: "Path of the validated handoff envelope"
required_permissions:
  - read:all
  - write:project
---
# Handoff Packaging

An agent never receives a transcript. It receives a short envelope that points at what it needs.

## When to use
- Before handing work to another agent, another session or another person.
- In everyday words: delegate, pass this on, instructions for someone else, take over my work, brief a colleague.

## Steps
1. Write the objective as the artifact wanted and the reason, in a few sentences.
2. Add `context_pointers`: for each, a workspace-relative `uri` with a line anchor (`docs/design.md#L40-L72`), the `heading` it falls under, and a one-line `reason` it matters. Point at the smallest range that answers the need.
3. List constraints that cannot be violated (spec clauses, review rules) and name the `expected_output.artifact_type`.
4. Say which class of model the work needs, if the default is wrong for this task.
4a. Add `done_when` (one to eight items, each a `kind` of `command`, `file_exists`, `artifact_field` or `operator_judgment` and a `value`) and `stop_when` (what the receiver does when it cannot proceed, such as "stop and report what blocks you; do not guess"). Give both, and write criteria a stranger could check.
5. Start from `templates/handoff-envelope.yaml`. Keep it under about 2,000 tokens.

## A brief in plain text
Where an envelope is too much, a brief in the worker's prompt should still state five things:
- **Deliverable:** one named artifact or answer.
- **Done when:** what finished looks like, checkable by someone who was not there.
- **Stop when:** what to do when it cannot proceed. If the receiver cannot be told what finished looks like, say so in the brief.
- **Scope:** the paths, pointers or limits that bound the work.
- **Tools:** each tool the task needs, or `none`.

## Done when
A reader who has not seen this conversation could do the task from the envelope and the files it points at.

## Pitfalls
- Pasting file contents instead of pointing at them.
- Whole-file pointers: they defeat the cap and bury the relevant lines.
- Stuffing history into the objective.
