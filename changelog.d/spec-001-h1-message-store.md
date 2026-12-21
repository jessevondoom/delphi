---
section: Added
---
- **`[mcp] session_messages` switch** (spec 001): a new `config.toml` key, on by default, that will turn off messages between sessions on their own. The message store behind it is a library only in this release: no command, hook or MCP tool uses it yet, and nothing was tried with a live host.
