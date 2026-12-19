---
name: handoff-packaging
description: "Package a handoff as a pointer-based envelope: objective, file:line context, constraints, expected output. Use before dispatching any agent."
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
  - write:missions
---
# Handoff Packaging

An agent never receives a transcript. It receives a short envelope that points at what it needs.

## When to use
- Every dispatch from Orchestrator, and every agent-to-agent request.

## Steps
1. Write the objective as the artifact wanted and the reason, in a few sentences.
2. Add `context_pointers`: for each, a workspace-relative `uri` with a line anchor (`specs/002-x.md#L40-L72`), the `heading` it falls under, a `blake3` of the content, and a one-line `reason` it matters. Point at the smallest range that answers the need.
3. List constraints that cannot be violated (spec clauses, REVIEW.md rules) and name the `expected_output.artifact_type`.
4. Set `routing_directive.model_tier` if the default is wrong for this task.
4a. Add `done_when` (one to eight items, each a `kind` of `command`, `file_exists`, `artifact_field` or `operator_judgment` and a `value`) and `stop_when` (what the receiver does when it cannot proceed, such as "stop and report what blocks you; do not guess"). The check requires both. It cannot tell whether a criterion is a good one, so write one a stranger could check.
5. Start from `templates/handoff-envelope.yaml`, save under `missions/<mission>/handoffs/`.
6. Run `delphi check handoff <envelope>`. It enforces the required fields, the anchors, and the size cap (about 2,000 tokens).

No shell? Call the `check` tool with `kind: handoff` and the envelope's path; it returns the same verdict.

## Pointers for a daemon seat (`ask_family`, `request_council`, `council_open`)
- One pointer shows at most **400 lines** (and 256 KiB), starting at the range in its URI. A range goes **in the uri**: `specs/098-x.md#L401-L800`. There is no `lines` field: a pointer takes `uri` and `reason` only, and any other key is dropped without a word.
- A file longer than 400 lines takes several ranged pointers, in 400-line windows (`#L1-L400`, `#L401-L800`, ...), up to 10 pointers a call. Point at the windows that matter, not at the whole file.
- A seat run through `ask_family` has no tools: it cannot read past its window, whatever the excerpt's last line says. The answer does not yet say when a pointer was cut by its window (a draft amendment to `specs/099` proposes it), so pass the ranges yourself for any file longer than 400 lines.
- `request_help` is different: with no range it reads the first 200 lines, and its answer's `read` block says what was cut.

## Briefing a model outside Delphi
A host or an external seat does not run Delphi's gates and does not see this envelope. Whatever you write for it should state five things, and `delphi check brief <file>` reports which are present or absent (it judges shape only, never whether any is good):
- **Deliverable:** one named artifact or answer.
- **Done when:** what finished looks like, checkable by someone who was not there.
- **Stop when:** what to do when it cannot proceed. If the receiver cannot be told what finished looks like, say so in the brief.
- **Scope:** the paths, pointers or limits that bound the work.
- **Tools:** each tool the task needs, taken from `external_available`, or `none`.

## Done when
The check passes and a reader who has not seen this conversation could do the task from the envelope and the files it points at.

## Pitfalls
- Pasting file contents instead of pointing at them.
- Whole-file pointers: they defeat the cap and bury the relevant lines.
- Stuffing history into the objective.
