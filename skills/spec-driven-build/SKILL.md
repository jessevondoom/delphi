---
name: spec-driven-build
description: "Build one part of a written spec against its numbered acceptance criteria, with a test or check for each, citing the exact section. Use before building, validating or red-teaming against a spec."
authorized_agents:
  - builder
  - validator
  - red-team
input_schema:
  type: object
  required: ["slice"]
  properties:
    slice:
      type: string
      description: "What you are working on (a slice or branch name); passed as the read label"
output_schema:
  type: object
  required: ["citations"]
  properties:
    citations:
      type: array
      items: {type: string}
      description: "Each spec section relied on: file, section or rule id, and the version read"
required_permissions:
  - read:all
---
# Spec-Driven Build

A spec is a promise in numbered criteria. Build one part of it at a time, against its exact text, and show for each criterion the test or check that proves it. A summary is never the authority: the spec's own text is.

## When to use
- Before building a slice, checking a claim against a spec, or reviewing a change against the specs it cites.
- In everyday words: build what the document says, follow the requirements, implement the next part.

## Steps
1. **Find the spec** and the sections that govern this piece of work. In a project that keeps its spec the way Delphi does, `delphi spec show <rule-id> --for <task>` prints one rule.
2. **Look for what corrects it:** later specs, amendments and notes that supersede or limit the section.
3. **Open the source section you rely on.** A summary is not enough to build against: the section is. Read the acceptance criteria and any section that corrects or limits the one you are using.
4. **Check the status.** Confirm the spec is approved, where the project marks that, before building. A draft is a proposal.
5. **Cite exactly:** the file and the section or rule id, at the version you read. If the text has changed since, say the citation is out of date instead of repeating it.
6. **Report drift.** If a spec you build against changes while you work, two specs disagree, or the spec is wrong or silent, stop and report it instead of choosing. Only wording or a typo, or a stale path, line pointer or file name, proceeds, and only when it changes no criterion, interface, data shape, behaviour or authority: list it under **Deviations** in the pull request. Never edit the spec yourself, and never weaken a test or a guard to fit.

## Build contract (when you build a slice)
1. **Before code, write the slice's contract:** the criteria this slice closes, by number, and for each the test or check that will show it. A criterion no test can show is a spec defect: report it; do not write a test that proves something else.
2. **Name the criterion in the test** (its number in the test's name, comment or assertion message), so a reader can find the test from the spec.
3. **Build only this slice.** An idea outside it goes to the pull request's follow-up list, not into the diff.
4. **Done means every criterion has a row** in the pull request's table (`git-pr-packaging`). A slice is not done while one of its criteria has no row, and a row never says "pass" for a test you did not run.

## Done when
Every criterion in the contract has a named test or check that was run, its result is written down as it was, and nothing outside this slice is in the diff.

## Pitfalls
- Building from a summary or from memory of the spec.
- Choosing between two readings silently. Ask, or report it.
- Treating a draft as permission to build.
