---
state: built
date: 2026-12-12
title: "§12.3 (U3c): `delphi update` refreshes the files Delphi owns in file hosts"
---

| Slice | Content | State |
| :-- | :-- | :-- |
| U3c | §12.3: at the operator's own terminal, `delphi update` rewrites the stale files Delphi wrote for Codex (by `delphi connect`), Gemini CLI and Antigravity, only when unchanged since Delphi wrote them; records in Delphi's home; `..` refused for refresh and `--remove`; launch path held unless unchanged or the stable path; no symlink on the way; `--no-hosts`, `--check` | built (2026-12-12): unit tests `spec_074_u3c_*` in `host_install.rs`, the connect/remove migration test in `connect_files.rs`. Needs a cross-family red-team read before it is ready (spec 074 §12.5); not yet run. Not run: a real `delphi update` at a terminal with a host connected |
