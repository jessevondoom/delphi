---
section: Added
---
- **The carrier's own sandbox for unattended seats** (spec 137 §4.3): `[harness.<cli>] native_sandbox` (`unattended` by default, `always`, `never`). Every seat but the interactive console's own turn starts with the CLI's own sandbox where it has one (Claude Code's through `--settings`, refusing to start without it; agy's `--sandbox`). A seat's receipt says `on` only after the daemon's denial check passed, else `requested`, `none` or `off`; `delphi doctor` lists the carriers that cannot be `on`. Not verified live against any carrier yet.
