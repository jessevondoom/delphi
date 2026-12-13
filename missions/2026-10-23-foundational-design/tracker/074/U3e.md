---
state: built
date: 2026-12-13
title: "§13 (U3e): Homebrew's admin-group folders on macOS"
---

| Slice | Content | State |
| :-- | :-- | :-- |
| U3e | §13.2: on macOS a path component writable only by its group passes when that group is id 80 named `admin` (`getgrgid`), it is not world-writable, it is owned by the user or root, and it has no extended ACL (`acl_get_link_np`); the plan (connect, `--update`, `--remove`, and a file host's run question) names each such folder in §13.2's caution line, and `--status`, `mcp --check` and doctor's `launchable` show the caution; any other group- or world-writable component is refused with §13.2's cure line; Linux unchanged | built (2026-12-13): the rule in `delphi_engine::path_trust` (injectable group lookup and ACL probe), used by `connect_cmd::path_is_safe` and the launch path's caution in `mcp_check`; tests `ac_u3e_*` in `path_trust.rs` and `connect_cmd.rs`, and `tests/admin_group_caution.rs` (macOS, skipped where the account cannot set gid 80). Not run: a real Homebrew Copilot under `/usr/local/Caskroom` (check steps sent to the coordinating session); the Linux test runs only on CI |
