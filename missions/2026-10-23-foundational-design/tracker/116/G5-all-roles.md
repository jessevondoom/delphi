---
state: built
date: 2026-12-18
eval_waived: the only ranking change is the one spec 116 §4 item 3 and AC-16 require, removing the findings zone from automatic span-start and per-turn retrieval; no other zone's query, scoring or order changes; the before-and-after kb eval run was not made in this build
title: "`record_finding` for every dispatched role and for hosts in any role (§5 as amended, AC-14 to AC-17)"
---

Follows [G5](G5.md), which built the tool for the investigator and the scout.

| Spec | Slice | Content | State |
| :-- | :-- | :-- | :-- |
| 116 | G5-all-roles | `record_finding` for every role inside the daemon and for a host in any role; optional `role_note`; `supersedes` refused, with the field named and nothing written, for every role but the investigator and the scout (the architect and red-team among them) and for hosts in those roles; every role's worker tool list and charter gain the tool; findings leave span-start and per-turn retrieval (§4 item 3, AC-16) | built (pull request open): AC-14 to AC-17 are tests in `tools.rs` and `service.rs`; the host worker files are regenerated |

Red-team hold fixes (same branch): a finding is stamped at its final bytes on both write paths and the stamp survives a supersession rewrite, and an unstamped file under `findings/` reads at the lowest tier; a host `supersedes` is refused outright because the daemon holds no grant that proves a host's role; a supersession target is resolved without following a symlinked ancestor and refused before anything is written; a handoff renders a finding pointer as a path only; the AC tests use the real read-only dispatch permissions and check retrieval behaviourally. The operator consolidation path (`retire`) does not stamp its rewrite, so those bytes read at the lowest tier.

Second red-team hold (same branch): provenance classifies and looks up the one normalised logical path the guard opens (`./`, doubled slashes and zone-prefix case), and the tainted-glob match folds case; a handoff classifies a finding pointer after normalising it; a host's `supersedes` is back to main's behaviour (honoured for a host naming the investigator or the scout, refused with the field named for every other role) and the tier check bounds a spoofed role, since a host's finding is stored untrusted and cannot retire one stored at a higher tier; the operator's retirement stamps the rewritten bytes at the tier the finding was stored at.
