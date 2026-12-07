---
id: build-plan-2026-12-07-post-checkpoint
title: "Build plan 2026-12-07: everything after the 138b checkpoint"
author: orchestrator
timestamp: 2026-12-07T12:00:00Z
source_type: internal_generated
confidence: medium
status: active
source_mission: 2026-10-23-foundational-design
tags: [plan, app, control-plane, retire-tui, forge, merge-flow, messenger, handoff]
---

# Build plan: after the 138b checkpoint (2026-12-07)

The operator asked for this plan on 2026-12-07, in their words: "please write a build plan for everything post-checkin. if claude's limits get too close to full for the week i'll pivot to another environment to build the rest". It is written so that any environment, agent or person can pick it up without the conversation that produced it. Repository files are the only source of truth: specs in `specs/`, slice state in `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`, and rules in `AGENTS.md`.

Plain Markdown, mission notes only: no code, no spec change.

## 0. Where things stand when this plan starts

**The checkpoint** is 138b §4's "a checkpoint, not a stop". Before P4b starts, the operator sees 138a §2.7's counts (the app's share of answers, and cards denied on timeout) and decides whether the rest of 138b goes ahead. If they halt there, read 138b §4 item 3 for what stays open.

**Merged by 2026-12-07:**
- **0.7.0 is released.**
- **138b:** H1-H4, P1, P2, K1, K1b, and the errata 138b-A1 to A4 (§12-§15).
- **146:** C1, C2, O1, A1-C3.
- **001:** A6-S1 to A6-S3 (the messenger envelope, its wiring, the relay line).
- **135:** A5-H1 and V1 (`forge heavy`, `forge status`).
- **Specs:** 135-A6 (§20, coordination practice), 094-A1 (§22, merge by slice quote), 011-A1 (§13, Xenia's local tier).
- **098-A1:** S1-S4, F1, F2 and S6a (the other session's work).

**In flight at the checkpoint.** Check each PR's state; the trackers are authoritative.

| Work | PR | Status |
| :-- | :-- | :-- |
| 138b P4a, export and pin | #1071 | red-team fixes, round 3; TERMINAL merge |
| 138b P3, handoffs, sessions, missions | #1072 | red-team fixes; TERMINAL merge |
| 138b K3, marking rejected-host links | #1073 | red-team fixes |
| 138b K2, the `fetch_request` card | not yet open | building; red-team read required |
| 135-A6 D1 + T1 + R1 | not yet open | building |

**Waiting on the operator:**
- the terminal merges of #1071 and #1072;
- the checkpoint decision;
- the console `/resume-host` fix: approved 2026-12-07 ("yes fix /resume-host please"); build it after #1072 merges.

## 1. Rules every builder follows (summary; AGENTS.md governs)

1. **Build only against an approved spec.** Read it with `delphi specs show <n> --for <slice>`; the source spec decides.
2. **Claim first:** `delphi forge claim <spec> <slice>`. **Finish:** `delphi forge finish --body`, then open a pull request and run `delphi forge preflight <PR>`.
3. **Gates before every commit:**
   - `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .`;
   - for app work, also `npm run check` in `app/`, and `cargo test` plus `cargo clippy --all-targets -- -D warnings` in `app/src-tauri`. CI runs these too since #1059.
   - **Never commit past a failing gate.** A failure that passes alone and happens only under load is a flake: name it in the PR with evidence.
4. **Sharing the machine** (135 §19-§20):
   - register heavy runs with `delphi forge heavy start "<what>" --pid <pid> --expect <min>` and `forge heavy done`, using a delphi built from current main;
   - start heavy steps only when the 5-minute load is under 13;
   - **never SIGSTOP a running `cargo test`** (it breaks delphi-core's git-timeout tests);
   - run cargo at `nice -n 19`, `-j 2`, with your own `CARGO_TARGET_DIR`, `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`.
5. **Merges.**
   - Never merge on your own. `delphi merge <PR> --operator-said "<their words naming the PR>"` runs only on the operator's words.
   - **Terminal merges:** gate paths (`merge-gates.toml`: `.github/**`, `crates/delphi/tests/app_grants.toml`, `crates/delphi/src/merge/**`, the charter, the rubric) are merged by the operator at a terminal.
   - **One merge at a time;** announce it to other sessions.
6. **Approvals.** Only the session holding the operator's words writes `approved_by:` lines or flips a status to approved (135 §20.3). A subagent never does.
7. **No stacking:** never branch from an unmerged PR. Wait for it to merge, then branch from main.
8. **One spec per PR.** Same-spec bundles are allowed: up to 5 slices and about 1,200 lines, each slice its own commit.

## 2. The red-team read (required on most 138b slices)

138b §4 lists the slices that need a read. Use a model family other than the builder's own:
- Delphi's `ask_family`, with batched diffs once 135-A6 R1 lands;
- until then, stage the diff in the registered checkout's git-ignored `scratch/rt/`, in files of **390 lines or fewer**, with **150 KB or less per call** (each pointer is cut at 400 lines; the prompt at 150 KB);
- send authority code (grants, seat, daemon handlers, bridge) in its own batch.

Fix every P0/P1, and the P2s where cheap, in the same PR, then re-read P0 fixes. Record the read and its fixes in a PR comment and the tracker file.

**Findings that recurred, so build them in from the start:**
- **Nonces:** every bound act spends an H2 nonce bound to the drawn item's id **and** hash (and its mission or council), before parameters are checked, with a 500 ms guard. Each tick or layout change re-arms it.
- **Seats:** no agent seat reaches a widening path, even in a PTY. Seat methods are fenced at commit time.
- **Copyable commands:** quote ids only when they have the daemon's form; otherwise use a placeholder.
- **Text:** agent- or host-written text is never a label, link, command or confirmation, and is always drawn inert. Refusals are fixed words, matched by anchored patterns.
- **State:** views clear on a workspace switch, and late replies are dropped.
- **Links:** they go through `open_url` (no userinfo, a host shown, rejected-host check after K3).
- **Files:** written with `O_EXCL` and `O_NOFOLLOW`; a symlinked directory is refused; mode 0600.
- **Privacy:** labels are joined across every role and session, and checked on assembled outputs, not only per part.
- **Single use:** handoffs and approvals are consumed atomically; no double resume or double commit.

## 3. The plan, in order

The hours are the spec's estimates of programmer time. "Terminal" means the operator merges at a terminal.

### 3.1 Finish what the checkpoint left open (before or alongside 3.2)

| Order | Work | Spec | Est. h | Depends on | Notes |
| --: | :-- | :-- | --: | :-- | :-- |
| 1 | Land #1071 (P4a), #1072 (P3), #1073 (K3), K2 and 135-A6 D1/T1/R1 | 138b, 135 | — | red-team fixes | P4a and P3 are terminal |
| 2 | The console `/resume-host` fix: run a host handoff at L0 with the host as author, never as the operator's prompt; reuse P3's `deliver_handoff` | the spec owning `handoff.resume` | 1-2 | #1072 merged | approved by the operator 2026-12-07 |
| 3 | A 138b erratum for build drift: P3 and P4a are stricter than the spec (P3 binds hashes and nonces on `session_new`/`mission_open`; P4a has an export nonce and unbuilt passage, Encyclopedia and typed pins) | 138b | <1 | 1 | needs approval; record it per §1 item 6 |
| 4 | 135-A6 R2, cross-family reads by PR number (adds one read-only `gh` process site) | 135 | 1-2 | R1 | `spawn_sites.toml` change |
| 5 | Release 0.7.1 when a set of the above lands | 036 | — | — | see §5 |

### 3.2 After the checkpoint (only if the operator says go)

Order per 138b §4 items 4-6:

| Order | Slice | What | Est. h | Depends on | Merge |
| --: | :-- | :-- | --: | :-- | :-- |
| 6 | 138b P4b | save a reply to the knowledge base (`app.kb_save`, the prompt-quote check), drop a file in | 5-7 | P4a; D2 (merged) | terminal, red-team |
| 7 | 138b P5 | rows 7 and 11 (see §2.2) | 4-6 | P1 | terminal, red-team |
| 8 | 138b P6 | recovery; timers fenced by the seat generation | 5-7 | P1 | terminal, red-team |
| 9 | 138b P7 | Org view, rows 3 and 26 | 4-5 | H1 | terminal |
| 10 | 138b C1 | app settings that only narrow (`SETTINGS_FROM_APP` uses `settings_narrow::allowed`, shared with chat since 146 A1-C3) | 6-8 | H2, P1 | terminal, red-team |
| 11 | 138b C2 | lessons and retro (`review` grant) | 6-8 | H2, C1 | terminal, red-team |
| 12 | 138b C3 | review queues (`app.decisions_review`, `app.pending_*`) | 5-7 | C2 | terminal, red-team |
| 13 | 138b H6 | write `docs/guides/app-live-checks.md`; the operator runs the six no-fallback workflows and 138a's owed live checks on a release | 3-4 + the operator | the critical-path slices on a release | the operator |
| 14 | 146 T1 (widened) | the pty tests ported to `delphi chat`, the parity ledger and `check_parity_ledger` in lint | 5-7 | C2, O1, A1-C3 (all merged) | — |
| 15 | 146 R1 | delete `ui/` and the TUI; `.github`, install and docs changes | 5.5-7.5 | T1 and the parity gate (146 §12.3), H6's evidence | terminal |

### 3.3 Independent work (any time, fills gaps)

| Work | Spec | Est. h | Merge |
| :-- | :-- | --: | :-- |
| A6-S4, envelope guidance (the `relay` field, the skills, AGENTS.md, the orchestrator manifest) | 001 §6E | 2-3 | — |
| A6-S5, end-to-end and adversarial envelope tests | 001 §6E | 4-6 | — |
| A5-L1, the machine-wide merge lane | 135 §19 | 2-3 | terminal; red-team first |
| S38a and S38b, merge by slice quote | 094 §22 | 15-19 | terminal |
| B1 and B2, the forge notes and the briefing | 135 (135-A2) | 12-17 | — |
| 138b H5, Linux: `nap.rs`, the Dock badge, X1 on Linux | 138b | 3-5 | needs a Linux machine with a display |

### 3.4 Other sessions' work (spec 098-A1, coordinate, don't duplicate)

The "delphi novelty comparison" session owns 098-A1:
- **S6b:** query items on the `fetch_request` card. When it lands, K2 already draws query items.
- **S7:** org-bundle trusted hosts.

Check `gh pr list` and `delphi forge status` before starting, and claim slices.

## 4. Totals

| Group | Est. h |
| :-- | --: |
| 3.1, finishing and fixes | about 5-8, plus landing the in-flight PRs |
| 3.2, after the checkpoint, 138b | about 44-56, plus H6's operator time |
| 3.2, after the checkpoint, 146 | about 11-15 |
| 3.3, independent | about 38-53 |
| **In all** | **about 100-130** |

## 5. Releases

Follow the release process in memory and the 0.7.0 precedent (#1060):
1. Bump the version, regenerate the man page and ecosystem files, fold the `changelog.d` fragments, and add the trailer `Implements-Spec: specs/036-signed-releases-and-start-time-refresh.md`.
2. Run the dry run.
3. The operator merges and pushes the tag.

The tag run's Homebrew step cannot open its PR ("GitHub Actions is not permitted to create or approve pull requests") until that repo setting is changed. Open it by hand from `release/brew-<version>`, as #1064 was.

## 6. Open operator decisions carried forward

1. The checkpoint go or halt (138b §4 item 3).
2. The 138b erratum for P3/P4a drift (3.1 item 3).
3. The repo setting for Actions-created PRs (Homebrew).
4. Live checks owed on a release: #1019 T4 (stop check), #1024 C4 (command advice), H6's workflows, bare `delphi` opening the real app.
