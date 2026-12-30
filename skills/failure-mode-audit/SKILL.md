---
name: failure-mode-audit
description: "Audit a script (installer, updater, migration) for what happens when a step fails, is interrupted, crashes or runs twice: partial state, exit codes, races, recovery, with file and line."
authorized_agents:
  - investigator
input_schema:
  type: object
  required: ["target"]
  properties:
    target:
      type: string
      description: "The script or code path to audit"
    concern:
      type: string
      description: "A failure already suspected, if any"
output_schema:
  type: object
  required: ["failure_modes"]
  properties:
    failure_modes:
      type: string
      description: "Each failure mode with its file:line evidence, the state it leaves and how to recover"
required_permissions:
  - read:all
  - shell:scoped_scripts
---
# Failure-Mode Audit

A script that works on the happy path can still leave a machine half-changed. This audit names each way it can stop part-way, and what it leaves behind.

## When to use
- An installer, updater, migration or other script changes state, and the question is what happens when a step fails or is interrupted.
- In everyday words: what could go wrong, halfway, outage, goes down, killed, power cut, roll back, how bad.

## Steps
1. Read the whole path from its entry point. List every step that changes state (a file written, moved or deleted, a download, a permission, a process started) in order, with its file and line.
2. For each step, ask what happens if it fails, is interrupted, or runs twice: is the exit code checked, is the error reported, does a later step assume it succeeded?
3. Look for partial state: a temporary file left behind, a half-written target, an old and a new version side by side, a lock never released.
4. Look for races: two runs at once, a check followed by a use, a path another process can change between steps.
5. Look for recovery: can a second run finish the job, or does it fail on what the first run left? Is there a rollback, and does it run on every failure?
6. Where it is safe, confirm a failure by running the step in a scratch folder or a worktree, never against the operator's own install.
7. Report each failure mode with its file:line evidence, the state it leaves, and how a person recovers. Say what you could not check.

## Done when
Every state-changing step has its failure modes listed with evidence, and each names the state it leaves.

## Pitfalls
- Reporting a failure mode without the line that causes it.
- Running a destructive step to prove a point on a real install.
