---
name: contradiction-pruning
description: "Find documents that disagree with each other, stale claims, broken links and superseded pages in a library or a set of docs, and propose fixes. Use periodically and before a release."
authorized_agents:
  - orchestrator
input_schema:
  type: object
  required: ["root"]
  properties:
    root:
      type: string
      description: "Directory to audit, usually the repository or workspace root"
output_schema:
  type: object
  required: ["report"]
  properties:
    report:
      type: string
      description: "Path of the audit report"
    fixes:
      type: array
      items: {type: string}
      description: "Proposed edits"
required_permissions:
  - read:all
  - write:project
---
# Contradiction Pruning

A knowledge base that disagrees with itself teaches agents the wrong thing.

## When to use
- Before a release, after a spec is superseded, or when two documents seem to disagree.
- In everyday words: the wiki or handbook clashes, says two different things, out of date, duplicate pages, inconsistent.

## Steps
1. Find what a tool can find: broken links, missing or bad frontmatter, and live documents that still link to superseded ones. Use the project's own link or docs check where it has one; in a Delphi library run `delphi check <page>` on each page.
2. Triage each finding: fix the link, update the claim, or mark the document `superseded` with `superseded_by`.
3. Then read for contradictions the tool cannot see: two documents that state different values for the same thing. Quote both with `path:line`, and decide which governs using the hierarchy the project states (commonly: its rules, then its specs, then the code).
4. Record the fixes as proposals for anything that needs approval; apply direct fixes only where your role may write.

## Done when
The link and page checks are clean and every remaining contradiction is listed with both locations and the proposed winner.

## Pitfalls
- Deleting a superseded document instead of marking it.
- Resolving a contradiction by editing the lower-tier document to match the higher one without telling anyone.
