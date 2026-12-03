---
section: Added
---
- **`delphi forge preflight <PR>`** (spec 135 §15.2): reads, never writes, what stands between a pull request and a merge (spec links, the spec's approval on `main`, the base branch, gate paths, a conflict, CI, and what `delphi merge --dry-run` would refuse) and prints the next command; `--json` gives each check with a `next` of `{run, say, who}`. Exit 0 ready, 1 blocked, 3 waiting. Red or missing CI points at `gh pr checks <PR>` until `delphi ci why` is built.
