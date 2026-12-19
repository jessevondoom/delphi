---
id: build-plan-host-lessons-2026-12-19
title: "Build plan: host lessons (2026-12-15 to 2026-12-19)"
author: writer
timestamp: 2026-12-19T02:20:00Z
source_type: internal_generated
confidence: medium   # code citations checked at main 3f1ec1fa7; hours are estimates
status: draft
source_mission: 2026-12-19-host-lessons
tags: [plan, hosts, hooks, packs, daemon, pointers, skills]
---

# Build plan: host lessons (2026-12-15 to 2026-12-19)

Status: a plan, not an approval. Every spec and amendment below is a draft. Each needs the operator's approval, after the required cross-family red-team read (`AGENTS.md`; `specs/153`), before any of its slices may be built. The skill and manifest lines (item 1) are text only.

Source: lessons that host sessions on several CLIs recorded while working in one repository, read as data by an architect subagent on 2026-12-19. The writer checked every code citation in the drafts at `main` 3f1ec1fa7 and corrected the plan where the drafts duplicated approved text.

## What changed from the architect's draft

- **Messages between host sessions are not a new amendment.** Spec 001 §6H (amendment 001-A9, approved by the operator on 2026-12-18) already specifies them: presence, the `send_message`, `inbox` and `sessions` tools, a per-machine store and pointers through each host's hooks, built in its slices H0.5 to H5 (§6H.14). Its erratum is draft PR #1299. The architect's messages draft is dropped.
- **Compaction is a 105 amendment** (draft PR #1337, a new last section of spec 105), not a new amendment of the architect's own design. It takes over 001-A9's `stop` and `pre-compact` items, as 001-A9's OD-16 recommends, and adds the adopted role to the reprint after a compaction. 001-A9 keeps only the unread pointer on a compact start.
- **Pointer windows are a 099 amendment** (draft PR #1336, a new last section of spec 099), amending spec 099's R3 item 2, which already describes the cut notice.
- **The daemon login service is spec 155 and the pack cost report is spec 156**, both checked free on `main` and in the last 100 pull requests.

## Order and dependencies

| # | Item | Depends on | Hours | Gate path? | Operator at a terminal? | Red-team read |
| --: | :-- | :-- | --: | :-- | :-- | :-- |
| 1 | Skill and manifest lines: `spec-authoring` (the design-spiral section), `tdd-execution` (step 1a, the ambiguity stop; `spec-driven-build`'s body is pinned by spec 106-A7 AC-9, so the line went here and its pointer line was dropped), `handoff-packaging` (pointers for a daemon seat), and two lines in `agents/orchestrator/AGENT.md` (the design spiral; read other sessions before an approval) | none | 2-3 | no | no | no (no spec); a reviewer reads the diff |
| 2 | the pointer-window amendment (#1336): its S1, then S2 (S3 only on its OD-1) | approval of #1336 | 7-10 (+4-6) | no | no | yes, before approval |
| 3 | 156: S1, S2, S3 | approval of 156 | 13-19 | no | no | yes |
| 4 | the compaction amendment (#1337): its S1 first (needs only approval); S2 to S5 after 001-A9's H0.5 report | approval of #1337; the H0.5 report and fixtures | 12-18 | no | no | yes |
| 5 | 155: S0 (probe by hand), S3, S1, S2, S4 | approval of 155, including the 137 §4.2 and AC-11 change (its OD-1) | 15-20 | no | **yes for S0**: a real login on macOS and on Linux | yes, with a read of 137 §4.2 |
| (6) | 001-A9 (spec 001 §6H): not part of this plan; its own slices H0.5 to H5 | already approved; erratum #1299 open | (50-69, its own estimate) | no | per §6H.14 | done for 001-A9 |

Items 2 and 3 are small and independent; build them first, because they remove the two failures that cost the most that week: a seat that saw a fraction of a file without anyone knowing, and CI red from a one-sentence charter change. The compaction amendment's S1 (the role line on Claude Code, where a compact start already runs the brief) can go as soon as #1337 is approved. 155's S3 (the brief's down line) does not wait for its probe.

Total for items 1 to 5: about 49-70 hours plus optional slices. Slice estimates are not measured.

## Proposed for the 001-A9 erratum (not in this plan's scope)

- The architect's messages draft also put an advisory unread count in `delphi merge`, `delphi forge preflight` and `delphi forge finish` (count only, never blocking, since a message approves nothing). Spec 001 §6H does not have it: it puts `N unread` in the brief and the hooks (§6H.5), and nothing in those three commands. Proposed as one item for the 001-A9 erratum (draft PR #1299, or the next one), for the orchestrator to raise; this plan does not edit #1299.

## Rules for every item

- Claim before building (`delphi forge claim <spec> <slice>`); one slice per pull request, or a same-spec bundle of up to 5 slices where `CONTRIBUTING.md` allows.
- Never commit past a failing gate (the three `AGENTS.md` commands).
- No slice touches a `merge-gates.toml` path. A slice that comes to touch one is gate-changing and needs the operator at a terminal shown the whole diff.
- A slice that changes the charter excerpt, a manifest or a skill runs the pack-size test (`cargo test --locked -p delphi pack_size`), and `delphi packs size --against origin/main` once 156's S3 exists.

## Cross-family red-team reads (required; tokens may be spent without asking)

For each spec or amendment: `ask_family` with `seat: red-team` and `operator_confirmed: true`. A pointer shows at most 400 lines, the range goes in the uri, and a call takes at most 10 pointers; split into a second call, with its own receipt, for more. A read counts only with a receipt; a verdict with no findings is asked again. Line ranges below are at `main` 3f1ec1fa7 plus each draft's own branch.

- **The pointer-window amendment** (#1336): spec 099's R3 (`specs/099-…md#L77-L81`) and the new section by range on its branch; `crates/delphi-engine/src/tools.rs#L1590-L1640`; `crates/delphi-engine/src/mcp_host.rs#L185-L222`, `#L945-L962`, `#L1736-L1742`, `#L1805-L1818`; `crates/delphi-engine/src/host_rpc.rs#L525-L556`, `#L1526-L1550`; `crates/delphi-engine/src/harness_run.rs#L1188-L1200`; `crates/delphi-engine/src/service.rs#L2236-L2250`.
- **The compaction amendment** (#1337): spec 105 §3 and the new section by range on its branch; spec 001 §6H.8 and §6H.12 OD-16 (`specs/001-governance-and-manifests.md#L855-L874`, `#L943-L950`); `crates/delphi/src/hook_cmd.rs#L30-L72`; `crates/delphi-engine/src/host_hooks.rs#L408-L460`, `#L728-L755`, `#L1326-L1432`.
- **155** (#1338): the spec whole if under 400 lines; spec 137 §2 and §4.1 to §4.2 and AC-11 by range; `crates/delphi-core/src/starter.rs#L1-L120`; `crates/delphi-core/src/presence.rs#L100-L115`; `crates/delphi-engine/src/host_hooks.rs#L408-L460`.
- **156** (#1339): the spec whole; `crates/delphi/src/pack_size_tests.rs#L1-L229`; spec 106 §3 and §14.6 by range.

## What needs the operator

- Approval of each draft, in their own words, recorded by the session that holds their turn; no agent writes `approved_by`.
- Answers to the open decisions, especially 155 OD-1 (amending 137 AC-11), the OD-1 of #1336, 156 OD-1 and the OD-1 of #1337.
- 155's S0 probe on a real macOS and Linux login.
- Whether to add the unread count to the 001-A9 erratum (above).
- Merges, on their words in chat. No slice here is gate-changing.
