---
section: Added
---
- **`delphi relink` re-points a moved project** (spec 058-A11 S2): run it yourself, at a terminal, in the project's new folder. It reads that folder's own `.delphi-project` marker, refuses a copy (use `delphi project clone`), an old folder it cannot judge (use `delphi project relink <id> <new-path>`, which now takes the same checks and `--workspace`) and a folder that is `/`, your home, the Delphi home or another project's, and prints the workspace, the old and new paths and the git `origin` remote. It does not ask. Every writer of a workspace's project list now takes a lock, and a relink interrupted half-way is finished or undone by the next one. Without a terminal it writes nothing; agent seats are kept out by their sandbox, not by the terminal check.
