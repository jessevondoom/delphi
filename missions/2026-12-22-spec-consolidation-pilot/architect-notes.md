---
id: pilot-spec-consolidation-architect-notes
title: "Spec consolidation pilot: architect notes on the first draft"
author: architect
timestamp: 2026-12-22T19:15:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-22-spec-consolidation-pilot
tags: [pilot, specs, daemon]
---

# Architect notes on the first draft


## Appendix

**Length.** The spec is well over 5,000 words. Fixed strings, the acceptance table and section 15 account for much of the excess.

**Conflicts.** Nine. C-1 was known. The most consequential new ones are C-3 (an unsandboxed command blocks the app list and host calls) and C-4 (154's and 155's fixed command texts break 136's selector rule). C-4 should be settled before 155 is built.

**Unsure placements.**
- Section 19 routes the bridge and installer criteria (27 criteria units and more) out of the daemon. A strict checker may count them as losses. They are routed because their rules sit in out-of-scope sections of 154.
- D-73 to D-81 come only from 136's criteria. §3.2 was not supplied.
- D-150 to D-152 (standing consent, Panels) are not daemon rules, but 104 §12 is their only full text in the units.
- 137/2#11 and 137/4.3 may fit a "seats" area better.
- 155/3.1#9 needs a marker comment on a plist's first line, which leaves no place for an XML declaration. Not tested with launchd; the S0 probe could cover it.

**Judged obsolete.**
- 005 §2.1's client-held lock, `--ready-fd` and `--lock-fd`, except for authorized runs.
- 005's two-socket count; there are five.
- 136 §2 items 2, 3, 11 and 13, which describe code since replaced.
- 130's per-daemon key and its start command.

**Checked.** All eight unit files read in full. Code read in part: `mcp_daemon.rs`, `mcp_host.rs`, `starter.rs`, `presence.rs`, `spawn.rs`, `core_main.rs`, `server.rs`, `elog.rs`, `daemon_env.rs`, `proto.rs`.

**Not checked.** App code, consoles, recovery code, tests run, or build state beyond 155. I had no search tool, and did not open the original specs or call `get_agent`; the role pack came from the start hook.
