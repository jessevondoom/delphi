---
section: Changed
---
- **`delphi forge claim` refuses to start a slice in a checkout with uncommitted changes, on main, or in another spec's worktree** (spec 107 §10.3, amending 135 §4.2): every acquisition is checked before anything is recorded (a first claim, `--take`, `--local` and the remote claim), and the refusal exits 1 and names up to ten changed paths. Only a renewal (the same live claim, by the same holder, from the same worktree) is exempt, and a second slice of the same spec may share a worktree, so a bundle claims all its planned slices while the checkout is clean or commits the current slice before claiming the next. A checkout whose git state cannot be read is refused too.
