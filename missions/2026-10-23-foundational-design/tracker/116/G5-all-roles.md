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

Third red-team hold (same branch): a supersession or operator-retirement rewrite is stamped at the verified stamp of the exact bytes it replaced (at most `L3`, and `L0` when there was none), never at the file's own `source_type`; a stamp is keyed on the path as the guard opens it, spelled as it was, while zone and glob policy fold case.

Fourth red-team hold (same branch): the tier a rewrite keeps is the effective tier of the bytes it replaced (`Index::tier_of`, with the workspace record's cap), not the bare mission stamp; `finding_record::retire` and `consolidate::act` return the hash they consumed and the bytes they wrote, and those are what is stamped (no second read). The stamp key keeps the guard's original casing for every zone prefix, `context/` and `specs/` included; folding is for policy matching only.

Fifth red-team hold (same branch): the guard folds the mission prefix and maps it to `sessions/`, so `zone_of` collapses every spelling of `missions/` to one provenance key and keeps case only in the components after it; the other prefixes are opened as spelled and keep their case in the key.

Sixth red-team hold (same branch): reads and writes key a file's stamp by its on-disk spelling (`tools::identity`, found component by component under the guard's zone root), so two spellings a case-insensitive volume opens as one file are one key; a file that does not exist yet keeps `zone_of`'s key. The test detects the volume's case behaviour and asserts the other branch on a case-sensitive one.

Seventh red-team hold (same branch): the key now comes from the descriptor the guard opened (`pathguard::Opened`: `fcntl(F_GETPATH)` on macOS, `/proc/self/fd/N` on Linux), relativised to the zone root, rather than from a separate path walk; `identity` no longer lists directories. When the identity cannot be established (no descriptor path, a file that is not what was read, a non-UTF8 name) a file in a stamped zone reads at `L0`, never the origin default (`observe_opened`). A write is stamped under the identity of what is at the path after the write (`write_atomic_opened`), falling back to the policy key (which a read then misses and reads at `L0`). A symlinked component is refused by the guard, so there is no identity through it. Findings the daemon itself writes keep their canonical key. Not yet bound to the very same fd: the read tools identify the file by a second open that must hold the bytes just read.

Eighth red-team hold (same branch): the second open is gone. `read_file_opened` takes the identity from the descriptor it read (its path from the kernel, relativised to the zone root, accepted only when the path it names is that same file by device and inode, never a `(deleted)` path, and never for a partial read); every read tool, the search tool and the artifact readers pass that identity to `observe`, and an unresolved one reads at `L0`. A write keeps the descriptor it wrote through the rename and checks the target is still that inode; if not, the write is refused, so no stamp is keyed by a guessed policy key.

Named follow-ups, deferred on purpose:

- **Host supersession role bound by the daemon.** A host's `supersedes` is gated on the role the host reports, as on main; spec 116 §5 item 4 and AC-17 keep that. The follow-up is a role the daemon binds to a host session, and `supersedes` honoured only for that.
- **Verified finding stamps visible to the receiving mission.** A finding's stamp lives in the log of the mission that wrote it, so another mission reads it at `L0` (it fails closed; nothing is raised). The follow-up is to make a verified finding stamp visible to the mission that reads it.
