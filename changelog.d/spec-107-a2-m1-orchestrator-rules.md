---
section: Changed
---
- **The orchestrator's pack carries four more rules** (spec 107 §10.2): it does not build (no edits to code, specs, skills, manifests or docs beyond its mission notes, handoff records and approval lines; it diagnoses for the brief and dispatches); a cross-family read counts only on its receipt (`family_served` differs from `host_family`, `cross_family: true`, and `seat: red-team` for a red-team read); merges follow `delphi forge preflight`, `delphi merge queue`, then `delphi merge <PR> --operator-said`, only on the operator's words; and each writing worker runs in its own worktree from `origin/main`. Its compact pack grows to about 25 KB, within the 26,624-byte bound. Whether hosts follow the rules better was not measured.
