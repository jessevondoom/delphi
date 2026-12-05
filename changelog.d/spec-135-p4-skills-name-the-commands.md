---
section: Changed
---
- **The builder's merge, CI and pull request skills name the commands** (spec 135 §15.5): `git-pr-packaging`, `git-merge-and-conflict-resolution`, `ci-triage`, `agentic-ci-cd-strategy` and `spec-driven-build` now say to run `delphi forge preflight <PR>`, `delphi forge sync` and `delphi ci why <run|PR>` and act on their `next`, reading `gh` output by hand only when a command cannot run. Whether a builder picks them is measured by spec 135 P5's eval, not yet run.
