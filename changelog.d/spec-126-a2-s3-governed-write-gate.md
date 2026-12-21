---
section: Changed
---
- **One gate for every governed write, and the overlap check** (spec 126 A2-S3): each write tool now goes through the single governed-write gate in `delphi-engine`, with the same path guard and a taint veto, and a write that overlaps a path the gate governs is refused instead of landing beside it. A draft written through `write_file` to a governed path no longer lands under `team/specs/`.
- **Command routes are gated too** (spec 126 §16, AC-A3-2/A3-3): the engine's own dispatcher now puts every route in a class and refuses an unclassified one, and a worktree `run_command` or `shell` run that changes a governed file (`specs/**`, `missions/**/specs/**`) has the change undone and is reported as denied, whether or not it ran in the sandbox.
- **A command that names a governed path is refused before it runs** (spec 126 §16, AC-A3-2): an argument or shell line naming `specs/**` or `missions/**/specs/**` of the team or local zone, or a worktree inside one, is denied up front; a write the text does not show is still undone after the run.
