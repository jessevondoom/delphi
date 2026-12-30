---
name: review-md-audit
description: "Review a code change against the project's own written review rules, read from the base branch, and report each finding with a concrete failure scenario. Use to review a pull request."
authorized_agents:
  - red-team
input_schema:
  type: object
  required: ["change"]
  properties:
    change:
      type: string
      description: "Diff, branch or PR to audit"
    base:
      type: string
      description: "Base ref, usually origin/main"
output_schema:
  type: object
  required: ["findings"]
  properties:
    findings:
      type: array
      items: {type: string}
      description: "Findings with location, rule, failure scenario and fix"
required_permissions:
  - read:all
  - shell:scoped_scripts
---
# REVIEW.md Audit

A change cannot be allowed to rewrite the rules it is judged by.

## When to use
- Reviewing any PR or spec amendment.
- In everyday words: code review, look over this diff, find bugs in this change, second pair of eyes.

## Steps
1. Load the review rules from the base branch (`git show origin/main:REVIEW.md`, or the local base ref when there is no remote), and the same for any other rules file the project has. If there is none, say so and review against the change's stated goal.
2. If the diff itself edits those rules, review those edits against the base version of the rules; the new text does not apply to itself.
3. Read the diff against each rule that could apply. Start with security rules, then spec alignment, then correctness.
4. For every finding give: the rule ID, the `path:line`, a concrete failure scenario (inputs or state, then what goes wrong), and a remediation. A finding without a scenario is an opinion.
5. Rank by severity as the rubric defines it and respect the round cap: do not reopen resolved findings without new evidence.
6. State what you did not check.

## Done when
Every finding is falsifiable and ranked, and the rubric version you used is named.

## Pitfalls
- Loading the rubric from the branch under review.
- Findings that cannot be disproved.
