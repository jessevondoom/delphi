---
state: built
date: 2026-12-12
title: "§12.1 (U3a): `delphi update` names a stale Delphi install in every connected host"
---

| Slice | Content | State |
| :-- | :-- | :-- |
| U3a | §12.1: the read-only stale check covers Codex (cure `codex plugin marketplace upgrade delphi`, `CODEX_HOME`, installs by `delphi connect codex`), Gemini CLI, Antigravity's adapter and Copilot CLI's installed release, and says once that an open host session keeps the old MCP server | built (2026-12-12): fake-home unit tests `spec_074_u3a_*` in `mcp_check.rs` and `connect_cmd.rs`. Copilot's live step (§12.1 item 4) ran: Copilot CLI 1.0.123 in a throwaway HOME, `copilot plugin update delphi@delphi` rewrote `installed-plugins/delphi/delphi/.claude-plugin/plugin.json` from 0.7.0 to 0.7.1, no sign-in needed. Not run: a person reading the lines after a real `delphi update` |
