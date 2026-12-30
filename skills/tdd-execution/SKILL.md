---
name: tdd-execution
description: "Implement a feature or bug fix with test-driven development: write a failing test first, make it pass, then tidy. Use for any change in behavior."
authorized_agents:
  - builder
input_schema:
  type: object
  required: ["spec"]
  properties:
    spec:
      type: string
      description: "Approved spec path"
    criterion:
      type: string
      description: "The acceptance criterion being implemented"
output_schema:
  type: object
  required: ["result"]
  properties:
    result:
      type: string
      description: "Tests added, red and green evidence, and files changed"
required_permissions:
  - read:all
  - write:worktree
  - shell:scoped_scripts
---
# TDD Execution

Tests written after the code prove only that the code does what it does. Write the failing test first.

## When to use
- Any change in behaviour, a bug fix, or a new feature with acceptance criteria.
- Not for pure formatting or a comment.
- In everyday words: add a feature, fix a bug, fix a crash, wrong result, an error, it broke, the test failed twice, write tests, code this.

## Steps
1. Pick one acceptance criterion. Write the smallest test that expresses it.
1a. **Ambiguity stops the slice before code.** If the criterion can be read two ways and the two readings would behave differently (a different output, refusal, data shape, interface or authority), write no code. Report, as your whole answer: the criterion, the two readings in one line each, what each would change, and the question that settles it. An erratum to the spec is cheaper than rework. Wording that changes no behaviour does not stop you (`spec-driven-build` step 6).
2. **Red.** Run the test and read the failure. It must fail for the reason you expect; a test that fails to compile or errors on setup is not red yet.
3. **Green.** Write the simplest change that passes. Do not add behaviour no test asks for.
4. **Refactor.** With the suite green, remove duplication and improve names. Run the suite again.
5. Repeat for the next criterion. For a bug, the first test reproduces the bug.
6. Before finishing, run the project's full gates (tests, lints, formatters) and read the output unfiltered. Never chain a commit after a command whose failure a pipe could hide.

## Fixing a bug
1. **Reproduce it** with the real input or the real call, never an invented one. Cannot? Say so and stop.
2. **Name the cause** with its evidence: the line, and what shows it is that line.
3. **See a test fail for that cause,** then fix, then see it pass.
4. **Look for the same mistake elsewhere:** search for the pattern and list each place, mended or not.
5. **Run the whole suite** and read its output.
6. The same test fails again after your fix? Your cause is wrong. Go back to step 2; do not try a second patch on the same guess (`hypothesis-flipping`).

## Done when
Every criterion has a test that was seen failing and is now passing, and the full suite is green; or you stopped early and reported the blocker (Step 1a ambiguity, or Fixing a bug step 1 cannot reproduce).

## Pitfalls
- Editing a test to make it pass instead of fixing the code.
- Rerunning a failing test until it passes: investigate flakiness, and quote the evidence if you conclude it is one.
- Spec and code disagree: stop and report drift rather than working around it.
