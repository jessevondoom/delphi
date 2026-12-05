---
section: Added
---
- **`delphi ci why <run | PR>`** (spec 135 §15.4): says why a CI run is red or did not run, as one class (`no-run`, `starvation`, `outage`, `flake`, `failure`, `green`, `pending`) with its evidence and one next command; `--json` follows `schemas/ci-why.schema.json`. It reads GitHub through `gh`, asks githubstatus.com once or twice (`--offline` skips it), and keeps the runs' JUnit reports under `<home>/ci/junit/` to compute the flake record. `delphi forge preflight` now points red or missing CI at it. Run live on a few real runs only; the flake record over many runs is unmeasured.
