---
section: Added
---
- **`[mcp] session_messages` switch** (spec 001): a new `config.toml` key, on by default; `false` turns off messages between sessions on their own. It governs the message store that the `send_message`, `inbox` and `sessions` tools, `delphi messages` and the notice hooks below use (slices H2 and H3). Nothing was tried with a live host.
