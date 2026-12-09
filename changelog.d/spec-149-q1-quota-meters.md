---
section: Added
---
- **`delphi doctor` shows the usage windows of your agy and Claude plans** (spec 149 Q1), beside Codex and Copilot: agy through its own `agy usage` (no login read, no model call), Claude only when you set `[harness.claude] quota_source = "oauth"`, which reads your plan's five-hour and weekly use with Claude's own login token in one request (an unofficial endpoint; the token is used for that request and never stored or logged). Nothing routes on these figures yet.
