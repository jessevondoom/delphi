---
state: built
date: 2026-12-12
title: "§12.3 (U3c): `delphi update` refreshes the files Delphi owns in file hosts"
---

| Slice | Content | State |
| :-- | :-- | :-- |
| U3c | §12.3: at the operator's own terminal, `delphi update` rewrites the stale files Delphi wrote for Codex (by `delphi connect`), Gemini CLI and Antigravity, only when unchanged since Delphi wrote them; records in Delphi's home; `..` refused for refresh and `--remove`; launch path held unless unchanged or the stable path; no symlink on the way; `--no-hosts`, `--check` | built (2026-12-12): unit tests `spec_074_u3c_*` in `host_install.rs`, the connect/remove migration test in `connect_files.rs`. Cross-family red-team read 1 (2026-12-12, ask_family diff, seat strategist asked to read as red-team, family_served openai, served_model gpt-6.2-sol via copilot, ask t_0003): P0-FOUND (4 P0, 3 P1: terminal test, path pinning, copied-ahead migration, record trust, launch guard open, record sync, audit); all seven fixed in the second commit (pinned directory reads and renameat, re-hash before rename, terminal foreground check, record trust, no copy-ahead, launch guard closed, audit before write). Red-team read 2 (same family and model, ask t_0004): P0-FOUND (root reopened by path after canonicalize, record checked then reread by path, legacy entries outside the plan carried over; P1 audited set vs written set); fixed in the third commit (walk from `/` per component with ancestor checks, record read and replaced through its pinned folder, legacy entries kept only for planned files, writes limited to the audited set, audit folder synced). Red-team read 3: pending. Not run: a real `delphi update` at a terminal with a host connected |
