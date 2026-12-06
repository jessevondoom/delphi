# Xenia's local tier: agent to agent on one machine

The local tier covers sessions, threads and subagents of one operator on one machine. Its messages are advisory and unsigned, and never authority: a receiver acts on one only as far as its own operator's permissions already allow, and reads it as agent text. The design is [`specs/011`](../../../specs/011-xenia-trust-model.md) §13.2; back to the [Xenia overview](../README.md).

## What it is made of

- **The messenger envelope** ([`specs/001`](../../../specs/001-governance-and-manifests.md) §6E). The daemon wraps every message between agents, with its `route` (`internal` or `cross_session`) and a hash that detects change in transit. A cross-session message is shown with the messenger role's relay line, so a reader can tell it came from an agent outside this session. Display names come from the active theme at display time; stored text names only the role id `messenger`. Not built yet (slices A6-S1 to A6-S5).
- **The cross-session coordination skill** ([`skills/cross-session-coordination`](../../../skills/cross-session-coordination/SKILL.md)): look first, announce, share the machine, ask the owner rather than reach in, agree an order by impact.
- **The CPU and merge courtesy protocol** (011 §13.2 item 1.3): start heavy work only when the 5-minute load is under 13, pause your own heavy processes by PID when it stays above 20, announce "starting heavy" and "done heavy", and run one merge at a time on the machine. The numbers are this 8-core machine's defaults, not constants.
- **The forge** ([`specs/135`](../../../specs/135-the-forge-first-cut-slice-claims-a-finisher-and-a-cross-family-review-that-runs-the-tests.md)): slice claims, coordination notes and, as they are built, the merge lane and heavy-work register. `delphi forge tracker` shows the claims.

A forge claim ref on the shared `origin` remote crosses machines but is unsigned. It is local-tier coordination data: it decides only whether a claim is refused and is never read as a record.

## Safety

A message from another session approves nothing: not a merge, a spec, a Red action or a permission. Only the operator's own turn does. See [011 §13.3](../../../specs/011-xenia-trust-model.md) and the skill's safety rules.
