---
name: scope-creep-detection
description: "Flag changes that go beyond what was asked or approved: extra files, features, dependencies or refactors. Use on a spec, a diff or a pull request before approval."
authorized_agents:
  - strategist
input_schema:
  type: object
  required: ["change"]
  properties:
    change:
      type: string
      description: "Diff or document under audit"
    spec:
      type: string
      description: "The approved spec that defines scope"
output_schema:
  type: object
  required: ["audit"]
  properties:
    audit:
      type: string
      description: "In-scope and out-of-scope items with evidence"
required_permissions:
  - read:all
  - write:project
---
# Scope Creep Detection

Good ideas outside the spec are still outside the spec.

## When to use
- Before approving a spec for build, and again before merging the PR that implements it.
- In everyday words: more than we asked for, extra, unrelated changes, getting too big, unrequested.

## Steps
1. Extract the in-scope list from the spec: its goals and acceptance criteria. Extract the non-goals too.
2. Walk the diff by file. For each hunk ask which criterion it serves.
3. Mark hunks that serve none: new dependencies, new options, unrelated cleanup, extra abstraction, speculative extensibility.
4. Separate **harmless** (a tiny rename in a touched line) from **expansion** (new behaviour, new files, new surface).
5. For each expansion, recommend: remove, move to a follow-up, or amend the spec through its owner.
6. Report the ratio: lines or files serving the spec versus not.
7. If the organization's bundles are added (the `@runtime/org-context` slice is in your context), add an **Alignment** section after the scope audit: run `check_alignment` on the document first and list its findings as given, then a table with one row per active goal in the slice, in the slice's order:

   | Goal | Verdict | Reason |
   | :-- | :-- | :-- |
   | `[G-acme-01]` | serves / neutral / conflicts / unclear | one line, citing the part of the document |

   then one line per perspective: honored, or the exception argued. A `conflicts` on a goal whose `Measure` names a production metric is `P1`; every other alignment finding is `P2`. Never `P0`: alignment advises and blocks nothing.

## Done when
Every out-of-scope item is listed with its location and a disposition, and the in-scope remainder maps to the criteria.

When finalizing the review, return each reusable finding with affected `rules:` and project `paths:` when known. The root session saves it with `delphi finding save`, then runs `delphi recall record --from <pointer> --cue <plain retrieval cue>`. The lesson must stay local-only under ignored `lessons/`; do not share or bundle it. Never put the finding itself in the cue; with no durable pointer, the session records no lesson.

## Pitfalls
- Letting a refactor ride along because it is "small".
- Treating missing scope as the only failure: a change that skips a criterion also drifts.
