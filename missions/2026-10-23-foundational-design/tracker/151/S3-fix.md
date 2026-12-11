---
state: built
date: 2026-12-11
title: "S3-fix: Councils front page with live and saved views and the sidebar live dot; Missions list then notebook (AC-5, AC-6)"
---

Built 2026-12-11 against `specs/151-app-control-evolution.md` §2.2 item 3, §2.3 item 2, §9.3 and §9.6 OD-3 (amendment 151-A1, approved 2026-12-11; the prototype is normative for layout). Per §9.5 the slice counts as recorded built only once the two placeholders at the end are filled.

- **Councils (`app/src/screens/Council.tsx`):** opens on its front page by default (a `view` prop; the sidebar item always lands there, an escalated Council's `Open in Councils` from Decisions opens its detail). Front page: a 920px column, `New Council` in the head (opens the existing `CouncilStart`), the recessed search, All / Active / Decided pills with counts, an amber `ONGOING COUNCIL (LIVE EPHEMERAL STATE)` section of live rows (`LIVE · ROUND n OF 3 · …`, seats, `Watch live →`) and `SAVED COUNCIL RECORDS` (`VERDICT READY` or `NEEDS YOUR DECISION`, a `N Dissent (Minority Report)` tag counted from the record's unresolved items, `Open record →`). Detail: breadcrumbs `Councils › <question>` in place of the "All councils" button, one round tag in place of the five stage pills; seats, verdict, `CouncilFollow`, the minority report and the activity feed unchanged (their restyle to the prototype's 4-column seat grid is not in this slice).
- **Councils live dot (§9.6, OD-3; `app/src/components/Chrome.tsx`, `app/src/theme.css`, `app/src/App.tsx`):** the Councils item carries no count. While at least one Council is in round 1 or 2 (`!isDecided`) it shows a 7px `--live` dot (`.nav-live`, `aria-hidden`) fading between full and 35% opacity (2.4 s, ease-in-out, alternating), pure CSS, no clock; with none live it shows nothing. Under reduce motion it is solid and still twice over: `@media (prefers-reduced-motion: reduce)` and `.still .nav-live` (the root's `still` class covers the bridge's word and the workspace's `/reduce-motion`). The number is in the item's accessible name and tooltip ("Councils, 2 councils in session"), never announced. An escalated Council is a Decisions row (S2-fix); a decided verdict waiting on `Choose & Follow` is not, because `observe.state` does not say whether it was followed (see S2-fix).
- **Missions (`app/src/screens/Missions.tsx`):** a list first (Active / Closed pills; each mission's tag `ACTIVE` or `CLOSED`, id, last activity; `Open Notebook →` on the one this app works in, `Choose` on the rest, opening the unchanged `ReopenPanel`). The notebook: breadcrumbs, `Pin Notebook · Not live yet` (disabled), `Continue in Chat`, the mission id with its tag, the session with `New session` (moved here, unchanged), `HUMAN INTENT & WHY`, `GUARDRAILS & NON-GOALS` and `WORKSTREAMS` each saying `Not recorded for this mission: no daemon read serves it yet` (§9.3: nothing invented), `WHERE WE LEFT OFF` from the existing session context read, and the scratchpad (labelled as kept on this computer only).

Visual check (`npm --prefix app run check-visual`): Councils opens on its front page — ok. Pairs: `councils-{dark,light}-{app,prototype}.png`. Missions cannot be compared on the fixture (it holds no private records, spec 111; §9.4): `missions-*-app.png` shows the refusal. The Missions comparison is the real-daemon capture below.

Tests: `app/test/s3_councils_missions.test.tsx` (`specs/151 AC-5`, `AC-6`, §9.6 OD-3: front page by default with live and saved sections and dissent; the detail's round tag and breadcrumbs; the mission list's tags and notebook opener, the notebook's sections and its disabled Pin; the live dot's markup, accessible name, nothing when none is live, and both reduce-motion rules). `inert.test.ts` draws the front page and each detail (`view: 'detail'`).

Review of #1126 (red-team P1), folded in: `Open in Councils` on an escalated Council's Decisions row passes that row's task id; the frame resolves the Council by it (`councilAt` in `app/src/decisions.ts`), so a live default Council never takes its place; the sidebar clears it and lands on the front page.

Real-daemon capture (scratch `--home <tmpdir>`, Councils and Missions): _pending_.

Operator's comparison note: _pending_.

conformance: owed: real-daemon capture, operator comparison note (§9.5; amendment 151-A2 §10.3, draft).
