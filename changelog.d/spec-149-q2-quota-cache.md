---
section: Added
---
- **`delphi quota`** (spec 149 Q2) prints what each carrier's own usage meter says (agy, Claude, Codex, Copilot), with when it resets and how old the reading is; `--refresh` reads them now, `--json` prints the cache. The daemon refreshes the meters every ten minutes, a Claude run records its own, and `council_frame` and `delphi capabilities` show the headroom beside each seat. Display only: nothing routes on it yet.
