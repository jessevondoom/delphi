---
section: Added
---
- **`delphi forge slot` reserves build capacity across sessions on one machine** (spec 135 §23, slice A9-L1): `take`, `renew`, `release` and `status` record a slot for the session's host process, refuse it unless the 1- and 5-minute load are under `[forge] build_load` and capacity is left under `[forge] build_slots`, and charge each session for the cargo processes it really runs. `status` shows the band (build, api, host-only), the loads, the entries and cargo's own `build.jobs`. `delphi forge heavy start` now goes through the same admission. Coordination only: a slot grants nothing, and nothing is started or stopped.
