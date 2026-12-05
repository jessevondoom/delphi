---
id: build-plan-098-a1-2026-12-05
title: "Build plan: spec 098 amendment A1 (source triage, failed fetches, recall, org hosts)"
author: orchestrator
timestamp: 2026-12-05T15:10:00Z
source_type: internal_generated
confidence: low
status: active
source_mission: 2026-12-05-098-a1-build
tags: [plan, research, sources, trust, spec-098]
---

# Build plan: spec 098 amendment A1 (source triage, failed fetches, recall, org hosts)

Written 2026-12-05 by the orchestrator, from spec 098 §20 (approved 2026-12-05; D1 and D2 brought into scope the same day, §20.10). The spec decides. This file is the order, the hours and the conditions to build under.

**Nothing has started.** The operator's instruction: "do not start until machine load has room. if it rises too high from building or tests, pause to give the other session priority."

## Slices

| # | Slice | What | Hours | Starts when |
|:-:|:--|:--|--:|:--|
| 1 | **A1-S1** | Failed fetches: one block-type failure per host, then free leads; `refused` vs `fetch_failed`; archive copy; replay fixture of `r-t_0004` | 4-6 | Machine load has room |
| 2 | **Measure** | Re-run the day-1 strategy question at survey depth: steps on failed fetches, sub-questions covered, claims kept, coverage lost | 0.5 | S1 is on main and installed |
| 3 | **Red-team read (D1)** | Another model family reads S5 and S6's design (§20.10) with the full text | 1 | Any time; costs no CPU |
| 4 | **A1-S5** | D1a recall through search: the daemon builds the query, with the private-claim filter, the cap and `purpose: recall` | 4-6 | S1 merged and the read (3) is done |
| 5 | **A1-S2** | The triage card: counts only, exact host, punycode, offered after 2 runs or 3 claims, snooze and expiry | 7-9 | **The operator has seen the measure (2)** |
| 6 | **A1-S3** | The write path and authority: `fetch = "observed"`, one network check incl. redirects, reject as a live block, the corroboration recompute, the authenticated operator channel, single-use answers, the CLI | 12-16 | S2 merged |
| 7 | **A1-S6** | D1b operator-approved URLs: the `fetch_request` card and the continuation | 8-11 | S3 merged (reuses its channel) and the read (3) is done |
| 8 | **A1-S7** | D2 org hosts: `sources/trusted-hosts.toml` in bundles, the org tier, precedence, display | 10-14 | S3 merged (reuses R5's host rules) |
| 9 | **A1-S4** | `delphi chat` card answering and the digest measures (R9) | 3-4 | S3 merged |
| — | **138a part** | Answering `source` and `fetch_request` cards in the app: built by the 138a session in one of its slices (agreed 2026-12-05) | (theirs, ~3-5) | We send them the card shapes after S2/S6 |

**Total for this plan:** about **50-67 hours** of build, plus 2-3 h of reads and measures. The app work is counted in 138a, not here.

- Previous scope, S1-S4: 28-38 h.
- D1 (S5, S6): 12-17 h.
- D2 (S7): 10-14 h.

**Deferred:** D3, a tripwire card for a trusted host with disproved claims.

**Critical path:** S1 → measure → S2 → S3 → S6/S7/S4. S5 can run beside S2 once S1 and the read are done.

## Machine-load rule (how "room" is decided)

The other session ("pr 878 interactive app": specs 094, 058-A11, 136-138a) **has priority**. It agreed this protocol on 2026-12-05.

1. **When to start.** A cargo build or test starts only when the 5-minute load average is under **13** (raised from 8 by the operator, 2026-12-05; the machine has 8 cores) and the other session has not announced a heavy run.
2. **How builds run.** At `nice -n 19`, with `cargo -j 2`, using a separate target dir (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`). At most one of our builds at a time, against the machine-wide cap of about 3 concurrent cargo builds.
3. **When to pause.** If the 1-minute load stays above **20** for 2 minutes, pause **only our own** build PIDs (`kill -STOP <pid>`, recorded when we start them). Resume (`kill -CONT`) when the 5-minute load is under 13. Never signal or `pkill` anyone else's process.
4. **Announcing heavy runs.** Before a heavy step (full workspace test, clippy), each session sends the other "starting heavy: <what>, ~N min", and "done heavy" afterwards.
5. **Waiting.** While waiting, nothing polls: a background wait-until-load check wakes the session, or the other session's idle notice does.

On 2026-12-05 at 14:58 the load average was **38** on 8 cores. The other session's two gate runs (094 S37a, 058-A11 S2) were due to finish in 30-60 minutes, followed by 3-4 more builders. Room is expected in gaps between its slices, not continuously.

## Coordination with the other session (agreed 2026-12-05)

- **Theirs; do not touch without agreement:**
  - 138a (the app, including card answering: `app/src/screens/Card.tsx`, `card.ts`, `inert.ts`, `app/src-tauri/src/answer.rs`).
  - Specs 136 and 137.
  - 058-A11 S2's files: `crates/delphi/src/home.rs`, `project.rs`, `crates/delphi-engine/src/scope.rs`, `crates/delphi-core/src/project_marker.rs`.
- **Fine for us:** `crates/delphi-engine/src/research_*`, `crates/delphi-adapter/src/research/trusted.rs`, `host_noted.rs`.
  - If research scope selection is touched, keep 058-A11 S1's rule: a held mission is refused; a project whose root is gone keeps its own scope, never shared.
- **The Ink console** (`ui/`) is frozen to bug fixes (spec 146). New surfaces go to the app (via 138a) and `delphi chat`.
- **Merges:** the operator merges. The other session runs `delphi merge` one at a time, so tell it before any merge of ours lands.

## Per-slice routine

`delphi forge claim 098 <slice>`, then:

1. Branch from `origin/main`.
2. Build at low priority under the load rule.
3. Run the three gates.
4. Run `delphi forge finish --body`.
5. Open one PR per slice with `Implements-Spec`.
6. Tell the other session before queueing.
