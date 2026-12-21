---
section: Changed
---
- **One gate for every governed write, and the overlap check** (spec 126 A2-S3): each write tool now goes through the single governed-write gate in `delphi-engine`, with the same path guard and a taint veto, and a write that overlaps a path the gate governs is refused instead of landing beside it. A draft written through `write_file` to a governed path no longer lands under `team/specs/`.
