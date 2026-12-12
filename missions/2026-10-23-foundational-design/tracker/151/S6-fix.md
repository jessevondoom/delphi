---
state: built
date: 2026-12-12
title: "S6-fix: remove the Chat copy of the roster (Agents & Skills carries it)"
---

Built 2026-12-12 against `specs/151-app-control-evolution.md` §10.5 (amendment 151-A2, approved 2026-12-11), after spec 146's P6 merged (#1129). #1126 kept the roster under Chat's Work view while #1125 was open; #1125 drew it in Agents & Skills (`app/src/team.ts`, from `roster()` in `view.ts`).

- `app/src/screens/Activity.tsx`: the `Roster` component and its use under the Work view are removed; the unused `Agent` import goes with them. `roster()` stays (Chat still reads each role's family from it).
- `app/test/s2_chat_decisions.test.tsx`: the assertion that Chat draws the roster becomes one that it does not, and that `team.ts` reads `roster()`. Spec 146 row 44's cited test (`app/test/view.test.ts`, the roster) is unchanged.
- No daemon read, method or grant.

Gates: `npm --prefix app run check` 287 pass, 0 fail; `delphi lint` below.

conformance: owed: real-daemon capture, operator comparison note (§9.5; amendment 151-A2 §10.3).
