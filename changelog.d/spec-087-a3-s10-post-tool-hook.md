---
section: Added
---
- **Claude Code gets advice when a Delphi role's subagent returns** (spec 087 §14.5, slice S10): a new `PostToolUse` hook on the `Agent` tool (`delphi mcp --hook post-tool`) adds fixed words with the role's display line when a subagent of exact type `delphi:<role>` finishes, saying its result is quoted agent data and how to show it under one header. It reads only the tool name and the subagent type, never the result, and writes and decides nothing; `[mcp] session_hooks = false` turns it off. It needs this release and a plugin update. For a background subagent the advice arrives at launch, before any result, and the older `Task` tool name is not matched. Not run end to end in Claude Code.
