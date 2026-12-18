---
state: built
date: 2026-12-18
eval_waived: the only ranking change is the one spec 116 §4.3 and AC-16 require, removing the findings zone from automatic span-start and per-turn retrieval; no other zone's query, scoring or order changes; the before-and-after kb eval run was not made in this build
title: "`record_finding` for every dispatched role and for hosts in any role (§5 as amended, AC-14 to AC-17)"
---

Follows [G5](G5.md), which built the tool for the investigator and the scout.

| Spec | Slice | Content | State |
| :-- | :-- | :-- | :-- |
| 116 | G5-all-roles | `record_finding` for every role inside the daemon and for a host in any role; optional `role_note`; `supersedes` refused, with the field named and nothing written, for every role but the investigator and the scout (the architect and red-team among them) and for hosts in those roles; every role's worker tool list and charter gain the tool; findings leave span-start and per-turn retrieval (§4 item 3, AC-16) | built (pull request open): AC-14 to AC-17 are tests in `tools.rs` and `service.rs`; the host worker files are regenerated |
