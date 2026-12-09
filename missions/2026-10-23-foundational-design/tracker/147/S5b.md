---
state: built
date: 2026-12-09
title: "S5b: consented delphi connect agy plugin install, external manifest & dev/hosts/agy.sh (AC-14)"
---

Built 2026-12-09 against `specs/147-antigravity-first-class-host.md` §2.6 (OD-1 decided `(A)`):

- **AC-14 (`host_install.rs`, `connect_files.rs`, `dev/hosts/agy.sh`):** Added `"agy"` to `FILE_HOSTS`, `host_root` (`$AGY_HOME` else `~/.gemini`), `owned_dir` (`config/plugins/delphi`), `plan`, `check`, and `write_owned_manifest` / `remove_owned_manifest` storing the install manifest at `<delphi_home>/operator/agy-installed.json` (outside the plugin directory). Materialized both `mcp_config.json` and `hooks.json` with identical `absolute_command()` without inlining workspace packs, added terminal-consented `agy mcp remove delphi` offer when global `mcp_config.json` has a duplicate `"delphi"` entry, and added `dev/hosts/agy.sh`.

Tests:
- `host_install::tests::an_agy_install_uses_same_absolute_command_never_inlines_and_keeps_manifest_outside`
- `connect_files::tests::only_codex_gemini_and_agy_are_handled_here`
