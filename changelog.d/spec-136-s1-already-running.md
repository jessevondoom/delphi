---
section: Changed
---
- **One message when Delphi is already running for a workspace** (spec 136 S1): `delphi run` with no terminal, a console that cannot get a token, and an authorized run that finds a daemon all print the same paragraph: the workspace, the daemon's pid, when it started and how, and the commands that open and stop it (with `--home` when the home is not `~/.delphi`). A missing or stale presence file gives "no details yet" instead of old facts. The daemon that loses the workspace lock does not print it yet: that waits for spec 137 S2a.
