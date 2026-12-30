---
name: knowledge-compaction
description: "Condense long notes, logs and scratch files into a short summary that keeps the decisions, reasons, open questions and pointers. Use at the end of a project or a long session."
authorized_agents:
  - orchestrator
input_schema:
  type: object
  required: ["work"]
  properties:
    work:
      type: string
      description: "Mission id whose notes to compact"
output_schema:
  type: object
  required: ["summary"]
  properties:
    summary:
      type: string
      description: "Path of the compacted summary"
required_permissions:
  - read:all
  - write:project
---
# Knowledge Compaction

Keep what a future agent needs to continue or avoid repeating the work; drop the rest.

## When to use
- A project or a long session closes, or its notes have grown past what a handoff can point at usefully.
- In everyday words: wrap up, tidy the notes, archive, what do we need to remember, compress.

## Steps
1. List the artifacts worth keeping: decisions with reasons, results, open questions, and links to the final files.
2. Write the summary in a few short sections. Link to detail with `path#L-L` pointers instead of copying it.
3. Carry the lowest trust forward: a summary containing outside or unverified material is itself unverified, and says so.
4. Say at the top who wrote it, when, from which files, and what was not checked.
5. Leave the originals in place; compaction adds a summary, it does not delete history.

## Done when
The summary is a fraction of the source size while still answering "what was decided and why".

## Pitfalls
- Raising your confidence because the summary reads well.
- Summarizing without pointers, so nothing can be verified.
