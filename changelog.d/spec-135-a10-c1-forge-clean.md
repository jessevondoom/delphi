---
section: Added
---
- **`delphi forge clean` reports merged worktrees and stale build caches, and deletes nothing** (spec 135 §24, slice A10-C1): for each worktree of a project it prints `remove` or `keep: <reason>`, for each cache under `[forge] cache_globs` `remove-cache` or `keep-cache`, and the disk use per filesystem against `[forge] disk_clean_percent` (default 85). A worktree is `remove` only when its work is on the default branch and nothing of yours is live in it; a cache only when it holds a `CACHEDIR.TAG` and has been idle for `[forge] cache_idle_hours`. Each removable row comes with a command, guarded by `--check` or `--check-cache`, for your host to run. Not verified against real GitHub squash and rebase merges.
