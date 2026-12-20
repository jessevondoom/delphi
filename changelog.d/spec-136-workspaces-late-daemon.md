---
section: Fixed
---
- **A busy daemon is no longer shown as stopped, and a dead socket is no longer an older daemon** (spec 136 §3.4, spec 130 §2): in the app's switcher, its start screen and `delphi workspaces`, a daemon that takes the connection but answers late now shows as `not checked`, with no Start offered, and the window can still attach to it. A leftover socket with no presence file that refuses connections is left out, and a workspace folder that matches it is listed as `not running`. The probe now waits 2 s instead of 1 s. Nothing is deleted. The exact cause of the 0.7.4 app's failed probe is likely, not proven.
