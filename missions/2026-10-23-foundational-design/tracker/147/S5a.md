---
state: built
date: 2026-12-09
title: "S5a: Antigravity read-only health check, duplicate global MCP detection & doctor integration (AC-13)"
---

Built 2026-12-09 against `specs/147-antigravity-first-class-host.md` §2.6:

- **AC-13 (`mcp_check.rs`, `doctor.rs`, `connect_cmd.rs`):** Added `mcp_check::check_agy(home, binary_release)`, `agy_has_global_mcp(home)`, and `check_agy_adapter(home, expected_json)` reading `~/.gemini/config/plugins/delphi/plugin.json`, `adapter.json`, and `~/.gemini/config/mcp_config.json` with `O_NOFOLLOW | O_NONBLOCK`, uid, and 1 MiB caps; wired `"agy"` into `mcp_check::check_host`, `doctor.rs` check 15, and `connect_cmd::host_plugin_notes`.

Tests:
- `mcp_check::tests::agy_check_reads_plugin_version_adapter_and_duplicate_global_mcp`
