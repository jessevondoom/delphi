---
section: Added
---
- **`send_message`, `inbox` and `sessions` MCP tools and `delphi messages`** (spec 001): host sessions in one project can now send each other messages through the messenger, and an operator can read the store with `delphi messages` (a terminal only). A message's text arrives fenced and marked untrusted, and a subagent's `inbox` call is refused. This is a partial build: the writer stamp on every write, the brief's presence lines and the daemon mirror are not in it, and nothing was tried with a live host.
