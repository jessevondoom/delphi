---
section: Fixed
---
- **`delphi forge sync --continue` no longer blames your resolution for main's changes** (spec 135 §15.3): when `origin/main` moved during a sync, `--continue` compared the result against the new `origin/main` and reported files only main had changed as "the resolution changed what the branch changes". It now compares against the commit the sync merged.
