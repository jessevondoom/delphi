---
state: not-built
date: 2026-12-11
title: "S6-fix: remove the Chat copy of the roster (Agents & Skills carries it)"
---

Required by amendment 151-A2 §10.5 (approved 2026-12-11). #1126 kept the roster under Chat's Work view while #1125 was open; #1125 drew it in Agents & Skills. This slice deletes the Chat copy (`Roster` in `app/src/screens/Activity.tsx` and its use). Built after spec 146's P6 merges, because P6 edits `Activity.tsx` and `Work.tsx`. Spec 146 row 44's test (`app/test/view.test.ts`, the roster) is unaffected.
