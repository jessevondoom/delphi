---
section: Added
---
- **`delphi mcp` asks the host for its roots when the launch folder gives no project** (spec 062 §3.3.2, S13a part 2). A host that declares roots is asked `roots/list` once, only when the folder it launched Delphi from is in no registered project; a call that needs the project waits at most 2 seconds for the answer, and a change notification, an error, silence or a hostile reply falls back to the home layer. A root names the project only when every root that is in a registered project is in the same one. The first project a session gets stays its project until the next part. `session_brief` ends with a `project source:` line, and a call bound from roots carries that binding to the daemon, which refuses it with `scope_changed` if its own check no longer agrees.
