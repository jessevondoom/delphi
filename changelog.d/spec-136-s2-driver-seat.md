---
section: Changed
---
- **One console drives a workspace at a time** (spec 136 S2): a second console for the same workspace stops before drawing anything, says which terminal has it open and since when, and exits with code 4. `delphi --take` (or `delphi chat --take`) takes the console over; the old one stops at its next reconnect and names the new terminal. Every other client (`delphi run`, `pages`, `decisions`, `status`, `delphi mcp`, the relay, the app, the job runner) attaches as before. During an upgrade, a console and a daemon of different releases cannot keep this promise, and the new console says so once.
