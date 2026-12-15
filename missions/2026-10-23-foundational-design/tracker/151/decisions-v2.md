---
state: built
date: 2026-12-15
title: "decisions-v2: Decisions in prototype v2's tabs with a real Ratify tab; the Councils demo tabs recorded as an override (151 §1, 138b-A8 §19.5, §19.9)"
---

Built 2026-12-15 against `specs/151-app-control-evolution.md` §1 and §9 (151-A1: the prototype is normative for layout, grouping and flow) and `specs/138b-the-app-control-plane-cut-2-parity-with-the-console-research-cards-and-hardening.md` §19.5, §19.9 and §19.10 with errata §19.17 items 7, 10, 11 and 15; the prototype `specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html` (`#view-decisions`, `#decisions-filter-seg`, the Ratify, Digest and Lessons states) is normative for layout. The operator, 2026-12-15, verbatim: "consider the tabs demo navigation, not part of the final app. you can link to all those items from the main page design. no i didn't put the ratify tab on hold please build it. i only put ratification from the terminal on hold. build it as real". No new daemon method, read or grant; no grant widened.

- **Tabs (`app/src/screens/Decisions.tsx`, `app/src/decisions.ts`):** All, Approvals, Ratify, Digest, Lessons, in v2's order, and v2's subtitle ("Keyboard inbox · ↑↓ move, one key per answer"). The Sources tab is gone (v2 has none): source and fetch cards are approvals, in All and Approvals; none is lost. Ratify holds the changes staged for `/ratify` (`app.owed_list` `proposal`), provisional decisions (Keep / Revert, `app.decisions_review`) and the research held back from the knowledge base (`app.pending_list`, read here with `private`). Digest holds the digest picks; Lessons the proposed rules and staged learn notes.
- **Ratify, real:** a held entry opens with "If you accept / If you don't" and its Ratify (noted, not validated) and Discard, sending `app.pending_ratify` with the entry's id and hash and its nonce. "Change a setting" opens the in-place change (`RatifySettings`): `app.ratify_preview` draws the daemon's whole diff and what changes, a Red change shows the banner and the full diff with the single Red Apply (500 ms guard, no focus, no dialog), and Apply sends `app.ratify_apply` with the preview's id and hash. Without `ratify` the tab says so and shows the one terminal line, `delphi app grant '<name>' ratify`, with Copy. Secrets, `specs/`, pairing, grants and gate paths stay as the daemon refuses them; nothing here changes that.
- **Digest:** answered on the decision card with the choices `app.decision_get` gives, and Defer is the snooze (erratum item 10).
- **Visual check (`app/dev/visual-check.mjs`):** `DEMO_NAV` records the operator's override: the Councils tab set All Councils / Running / Ruling Card is the prototype's demo navigation, not expected in the app.

Visual check, per screen: chat, decisions, councils and history conformant; library, output, team and settings pending their slices (150 checks: 146 ok, 4 pending, 0 failed).

Tests: `app/test/decisions_151_v2_ratify.test.tsx` (tab order against v2's file; no lost source or fetch item; the digest controls; Ratify preview, whole Red diff, guarded single Apply with the hash; the no-grant line; held research through `app.pending_ratify`; a staged change not applied here). Updated: `app/test/s2_chat_decisions.test.tsx` (the groups and pill counts of v2).

Not done, and why:
- **A staged `/ratify` change (`proposal`) is not previewed or applied in the app.** No daemon method reads its diff or ratifies it: `app.ratify_preview` takes only a value the operator types and refuses a target with a staged edit (`ratify_pending`), and `app.pending_ratify` takes only held research (`he-` ids). §19.9 item 6 names `app.pending_ratify` for agents' staged proposals; that part is not built. The row shows its two lines and where it is answered, behind Details.
- **A `file` preview** (a governed file edited in place, which in Delphi's own repository opens a `ratify/<preview_id>` branch) has no entry in the app: no screen offers a file's text to edit.
- Held research is counted in the Ratify tab but not in the sidebar's Decisions badge (the badge counts what `App.tsx` reads; held research is read by the Decisions view).

conformance: owed: real-daemon capture, operator comparison note (§9.5; amendment 151-A2 §10.3).
