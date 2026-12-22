---
id: pilot-governance-architect-notes
title: "Governance trial: architect notes on the first draft"
author: architect
timestamp: 2026-12-22T20:20:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-22-spec-consolidation-governance
tags: [pilot, specs, governance]
---

# Governance trial: architect notes on the first draft

## Appendix

- **Conflicts:** C-2 (what a tainted span may do) and C-3 (builder and specs) matter most. C-3 rests on charter text from `specs/107`, not on a source clause.
- **Unsure placements:** section 4.2 amends spec 001 §6E, which was not supplied; nor were §6F and §6H. It may belong in `specs/087`. The spools, markers and labels of section 10 sit close to specs 105, 121, 141 and 142.
- **Lapsed, so left out:** the interim persona behaviour before P1 [001/6G.2#6, 001/6G.6#7], because this checkout's default pack has `theme_schema: 2` and the two manifests opened carry `persona_core`.
- **Build state** comes from a few files read once: charter, `REVIEW.md`, the red-team and builder manifests, `pathguard.rs`, `artifact.rs`, `host_hooks.rs`, `mcp_project.rs`, `deny.toml`, `advisories.yml`, the invariant map. "Not found" is not proof of absence.
- **Not checked:** whether section 4.2 is live, any workspace's ratified copies, `ci.yml`, any test run. The after-write hook's 150 ms limit differs from the 2 s deadline now in `host_hooks.rs`.
- **Length:** not measured by a tool. Citation ids were checked by eye only; run a script over both.
