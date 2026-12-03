---
section: Added
---
- **`delphi forge sync [<PR>]`** (spec 135 §15.3): merges `main` into your own branch in your own worktree, settles conflicts in `compiled/`, `docs/reference/`, the ecosystem files and your slice's tracker file by rule, regenerates them, and leaves only code conflicts for you (`--continue` once resolved, `--abort` to undo its own merge). One merge commit, never a rebase or a force; it pushes only with `--push`. Not yet run on a real pull request's branch.
