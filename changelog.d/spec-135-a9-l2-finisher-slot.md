---
section: Changed
---
- **`delphi forge finish --gates` takes a build slot before it runs cargo** (spec 135 §23.2.5, slice A9-L2): with none free within `--slot-wait` (default 10m) no gate runs and it exits 1 with `gates: not run (no build slot)`. Each cargo child gets `CARGO_BUILD_JOBS`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0` and niceness 19; if the load leaves the build band, the next gate waits, then the rest print `not run (band <band>)`. `--no-slot` skips the slot at your own terminal and is refused inside a Delphi seat.
