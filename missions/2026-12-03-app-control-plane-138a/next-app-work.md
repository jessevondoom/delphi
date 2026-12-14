---
id: next-app-work-2026-12-14
title: "Next app work: handoff after 0.7.4"
author: architect
timestamp: 2026-12-14T00:00:00Z
source_type: internal_generated
confidence: medium
status: active
source_mission: 2026-12-03-app-control-plane-138a
tags: [spec-138a, spec-138b, app, handoff, plan]
---

# Next app work: handoff (2026-12-14)

The architect's handoff for the desktop app after release 0.7.4. It lists what the operator decided in the screen-by-screen app review of 2026-12-13, what is already specced and waits to be built, what still needs a spec, and the order suggested for both. It is a plan, not permission: under "No Spec, No Build", a builder starts only on a slice of an approved spec, merged on `main`.

Where the decisions live:
- `specs/138a` §13 and §14 (amendments A2 and A3), erratum E2 §14.8: the app has no driver seat; the composer; the app cache.
- `specs/138b` §19 (amendment A8), errata E1 §19.16 and E2 §19.17: the screen pass, the Decisions inbox, ratification in the app.
- `GOVERNANCE.md` §5.7 v0.10: ratification in a paired app under the `ratify` grant.
- `specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html`: the screens as decided. A later operator decision overrides the prototype.

## 1. In 0.7.4 (built and merged)

| Spec | Slices and fixes | What it gives the operator |
| :-- | :-- | :-- |
| 138a | D3, D4, K1, K2; #1204, #1208, #1210 | A composer with no driver seat and no To field, `@` autocomplete, Delivered, working dots, and a progress line at 30 s. A disk cache that keeps private rows off disk and wipes on forget, unpair and key rotation. Task ids and approval grants scoped per mission. |
| 138b | V1, V2, R1, R2 | The Decisions inbox: "If you accept / If you don't" lines, snooze, a keyboard inbox, and notification only for Red items. The `ratify` grant, and Settings that edit and apply in place. |
| charter | v0.10 | §5.7: ratification in a paired app. |

Two small 138a fixes, F1 (epoch raises) and F4 (an ended task stays ended on every merge exit), are going into 0.7.4 if they land before the tag.

## 2. Specced, not built: slice order

The order below puts what the operator sees most first, and what touches authority last.

| # | Spec | Slice | What | Hours | Needs | Merge |
| :-- | :-- | :-- | :-- | --: | :-- | :-- |
| 1 | 138b | V7 | Chat polish, the title bar, the switcher, the Connected popover | 6-8 | none | on the operator's words |
| 2 | 138b | V3 | Councils: front page, start sheet, live seats, ruling card | 13-18 | none | words |
| 3 | 138b | V5 | History timeline (chapters, Day/Week/Month, Asked/Did/Left open) | 12-16 | none | terminal (gate file) |
| 4 | 138b | R3 | "Rewind to here" in History | 3-5 | R1, V5 | terminal if grants change; red-team read |
| 5 | 138b | C2, C3 | Review methods: rules, `/retro`, decisions review, pending items. These also carry the per-kind decision controls (Edit, Keep/Drop/Mark, Keep all) and the `/retro` batch form | see §19.12 | none | words |
| 6 | 138b | V6 | Agents & Skills: working now and available, skill pages, scout health | 8-12 | the 006 amendment (§3 item 4) for the health half | words |
| 7 | 138b | V4 | Work Output: deliverables only, previews, "made for" | 10-14 | host artifact capture (§3 item 3) | terminal (gate file) |
| 8 | 138a | X4, then D5 | A labelled eval of reply inference, then routing short replies (the reranker breaks ties only if the eval shows a gain) | 3-5, then 5-8 | X4 before D5 | words |
| 9 | 138b | R4 | Core-repository branch path for ratify in Delphi's own repo | 4-6 | R1 | words; red-team read |
| 10 | 138a | F2, F3 | A store id on the forget epoch and a limit on drawing the cache offline; a step that closes a mission | small, medium | none | words |
| 11 | 138b | G2, G3, G5 | List held research; the host-session field and tag; V2's side-by-side capture against the prototype | small each | G3 needs a daemon field | words |

About 80-110 hours in all, before the new specs below.

Merge words that parse (`delphi merge --by-slice`): "merge 138b V3 through V7", or "merge 138a X4 and D5". Use the exact word "merge", and put the slice ids straight after the spec number. A fix that is not a slice needs words naming its PR. A slice that changes `crates/delphi/tests/app_grants.toml` is merged at the operator's terminal (138b §19.17).

## 3. Decided in the review, no spec yet

Drafting order: the two small ones first, because V6 and V4 wait on them, then the Library, then the Xenia local tier. Each spec needs a cross-family red-team read before approval (`specs/153`).

1. **097-A Library** (an amendment of `specs/097`; Research is renamed Library). The operator wants "a library for human operators", in the shape of Wikipedia plus library science:
   - article pages, hover previews, and red links (clicking one asks before anything is created);
   - a Main Page and Surprise me;
   - source catalog cards, authority pages, subject headings, facets, and "nearby on the shelf";
   - Contested: the validator's marks, plus model suggestions labelled as such;
   - reading lists, and a workspace view with "All".

   Reading never changes trust: promotion goes only through propose, then ratify. When a topic page failed, the answer is still shown. Plain words, a trust pill, and a Details toggle. Build estimate 54-76 h.
2. **Xenia local tier with messenger relays** (an amendment of `specs/011` and `specs/012`, or a new spec). The messenger relays host sessions into Chat:
   - anything that needs the operator is always one line, answered in the app where possible, otherwise "needs you in the Claude Code thread '…'";
   - finished and failed work, summaries and decisions are relayed too, with an "All" segment, and a digest once 2 or more events arrive while Chat is quiet;
   - the operator's replies are queued for that session's next Delphi call.

   Build estimate 30-45 h.
3. **Host artifact capture** (an amendment of `specs/070` and `specs/142`). Artifacts that host sessions make are always logged and stored locally without asking, keeping their privacy label (private when unknown). V4 needs it. Small, about 6-10 h.
4. **Scout failure notes** (an amendment of `specs/006`, OD-A8-2 in 138b §19). Fetch failures are shown in aggregate as source health in V6, and stop being recorded as lessons in the learning pipeline. Small.

## 4. Waiting on the operator

- **Notifications (138b E2, G4).** Text in Notification Center needs either Tauri's notification plugin (a new dependency) or the system notification API (which needs a bundled app). Until then, a Red item bounces the Dock icon when the window is out of sight.
- **Logo and branding.** Parked by the operator; the branding dots stay.
- **The 146 test sitting on 0.7.4** (test script Part G). It closes ledger rows 67, 68, 70 and 71, and gives the first live run of the seatless composer, the Decisions inbox and ratify in Settings.

## 5. Notes for whoever picks this up

- **Before each slice:** read the spec with `delphi specs show <spec> --for <slice>`, and claim the slice with `delphi forge claim`. Check `gh pr list` for another session building the same slice.
- **Load:** start cargo builds and gates only when the machine's load is under 20; other sessions share the machine. Never stop processes by pattern.
- **Cross-family reads:** the Gemini seat (agy) hung several times on 2026-12-14. When a read fails before it starts, it spends nothing; retry, or leave the family unnamed. If calls fail with "resource temporarily unavailable" before reaching the daemon, the operator restarts the daemon at a terminal.
- **Builder reports:** each slice's builder report listed places where the spec and the code differ. The errata record them as open deviations, not lowered criteria. Keep doing that: an erratum may correct wording and record decisions, but never lower an acceptance criterion to match the code.
