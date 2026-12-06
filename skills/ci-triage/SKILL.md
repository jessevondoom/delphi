---
name: ci-triage
description: "Diagnose a failing CI or test run: separate real regressions from flakes and environment problems, and say what to do. Use when a pipeline is red."
authorized_agents:
  - builder
input_schema:
  type: object
  required: ["run"]
  properties:
    run:
      type: string
      description: "Failing run, log path, or command"
    change:
      type: string
      description: "The diff or branch under test"
output_schema:
  type: object
  required: ["diagnosis"]
  properties:
    diagnosis:
      type: string
      description: "Classification, evidence, and the next action"
required_permissions:
  - read:all
  - shell:scoped_scripts
load_when:
  commands:
    - "gh run view#In this repository: run `delphi ci why`, act on its class and `next`"
    - "gh run rerun#In this repository: run `delphi ci why`, act on its class and `next`"
    - "gh pr checks#In this repository: run `delphi ci why`, act on its class and `next`"
---
# CI Triage

Red does not mean broken. Classify it before acting.

## When to use
- A CI job or local test run failed and the cause is not obvious.

## In this repository: run `delphi ci why`, act on its class and `next`
Run `delphi ci why <run|PR>` first and act on its class and `next`: `starvation` and `outage` are never debugged, `flake` is rerun once and recorded, `failure` names the test to reproduce (`specs/135` §15.4). For each class:

| Class | Do |
| :-- | :-- |
| `starvation` | Never debug it: it is the runner, not the code. Wait when `next` says the rerun workflow will rerun it; otherwise `gh run rerun <run> --failed`. |
| `outage` | Never debug it. Wait, do not push or rerun, and run `delphi ci why` again once GitHub reports it resolved. |
| `flake` | Rerun once (`gh run rerun <run> --failed`) and record it in your report. Flaky in two runs also needs an owner: give the operator the runs it names. |
| `failure` | Run the `cargo test ... -- --exact` it names to reproduce, then fix. Pre-existing on `main` (`who: operator`): not yours, report it. |
| `no-run` | The pull request conflicts: `delphi forge sync <PR>`. |
| `green` / `pending` | `delphi forge preflight <PR>` / wait (`gh run watch <run>`). |

Classify by hand (below) only when it exits 1 (no class fits) or 4 (`gh` missing or failing), for a local test run, or outside this repository.

## When the command cannot run
1. Find the first failure, not the last. Strip the noise (colour codes, progress output) and keep the failing test name, the assertion, and the stack frames in the project's code.
2. Ask whether the failure relates to the change. Does the failing code path touch files in the diff?
3. Rerun the failing test alone, then the job. Record the result of each run.
4. Classify: **regression** (fails consistently, related to the change), **flake** (passes on rerun, with a plausible race or timing cause), **environment** (runner, cache, network, timeout), or **pre-existing** (fails on the base branch too). Environment signs in this repository (what happened is in the builder's lessons: `query_memory` with role `builder`, facet `lessons`, query `ci`):
   - A job `cancelled` with no steps and no runner name is runner starvation: rerun the failed jobs (`gh run rerun <run-id> --failed`); it is not the code.
   - When nothing starts at all, look at githubstatus.com before diagnosing anything.
   - `fork: Resource temporarily unavailable`, and timing failures while the machine is loaded (`uptime` load above about 15), are the machine: rerun that one test alone, and report both runs.
5. For a suspected flake, find the race and say what it is; a flake that shipped once was sometimes a real bug. Do not call it a flake on a single pass.
6. State the action: fix, rerun, quarantine with an issue, or escalate. Merge conflicts with the base can suppress CI entirely; check that the branch does not conflict (`mergeStateStatus` `DIRTY`). Being behind is fine (`specs/094` §20.2).

## Done when
The diagnosis names a class, cites the log lines and reruns behind it, and gives one next action.

## Pitfalls
- Rerunning until green without reading the failure.
- Waiting on a hung job instead of rerunning it.
