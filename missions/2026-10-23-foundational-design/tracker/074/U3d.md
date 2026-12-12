---
state: built
date: 2026-12-12
title: "§12.4 (U3d): one question at a terminal for the marketplace hosts"
---

| Slice | Content | State |
| :-- | :-- | :-- |
| U3d | §12.4: after the §12.1 lines, `delphi update` asks `update the Delphi plugin in <host> now? [y/N]` once per stale marketplace host (Claude Code, Copilot CLI, Codex), on `/dev/tty`, only at an interactive terminal (stdin, stdout and stderr terminals, the terminal's foreground job, not inside an agent seat) and never under `--check` or `--rollback`; a yes executes `current_exe()` as exactly `connect <host> --update` with `/dev/tty` as its input, so that command's plan and typed phrase remain the gate | built (2026-12-12): unit tests `spec_074_u3d_*` in `connect_cmd.rs`. The workspace step runs with stdin null, so the program that ran `delphi update` passes an internal `--ask-hosts` when its own stdin was a terminal; the first update from a release without U3d asks nothing (the §12.1 lines still name the command). Not run: a real `delphi update` at a terminal (check steps sent to the coordinating session) |
