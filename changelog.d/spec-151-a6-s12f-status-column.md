---
section: Added
---
- **Settings says which tools Delphi is set up in** (spec 151 §18.2). The first page has a Status column: Connected, Out of date, Partly set up, Not connected, Not compatible or Not known, for claude, agy, codex, copilot and gemini on this computer. It is about Delphi's own parts there, not about being signed in or having quota left. It is read when the page opens, when you come back to the window, after a new connection or a Connect run, and with Refresh. What `delphi connect <program> --status` prints stays out of the window: only the tag, and which part is missing or old, get there.
