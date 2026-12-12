---
state: built
date: 2026-12-11
title: "S7-fix: Pin Notebook, Approve Direction and Quarantine removed; Settings shows and never changes, with token use in place of dollars (151-A3 §11.1 item 1, §11.3 items 1-3, OD-7)"
---

Built 2026-12-11 against `specs/151-app-control-evolution.md` §11 (amendment 151-A3, approved 2026-12-11; OD-7 answered "replace them with tokens, and show the cap only as 'set at a terminal'").

- **Dropped (§11.1 item 1):** the mission notebook's `Pin Notebook · Not live yet` button (`app/src/screens/Missions.tsx`) and Work Output's `Approve Direction` on a picture (`app/src/screens/Output.tsx`) are removed, not drawn as `Not live yet`. `Continue in Chat` stays.
- **No Quarantine in the app (§11.3 item 1, 146 §13.1 item 2):** the agent page's `Quarantine` button and the Agents & Skills subtitle "Quarantine narrows only" are gone (`app/src/screens/Team.tsx`). Quarantine stays at chat `/quarantine`. `Teach Lesson` stays disabled with `Not live yet` until S9.
- **Settings shows and never changes (§11.3 item 2):** the `Change` and `Narrow` controls on `[routing]`, `[budget]`, `[theme] name`, `[privacy] default_mode`, reduce motion and the guardrails are removed (`app/src/screens/Settings.tsx`). Each row reads "set at a terminal", naming where: `config.toml` for the routing keys, `[theme] name` and `[privacy] default_mode`; `config.toml, then /ratify` for `max_cost_class ◆`; `delphi chat, /budget or /settings` for the budget cap; `delphi chat, /permissions` for the guardrails; `delphi chat, /reduce-motion` for reduce motion, which also shows, read-only, whether this window is still as App computes it (the environment's flag, the workspace's `/reduce-motion`, the system setting; red-team read of #1135, P2-a). The sentence that sent the operator to "the console" now names `delphi chat`.
- **Tokens, not money (§11.3 item 3, OD-7):** `daemonFacts` (`app/src/team.ts`) no longer draws `Budget cap`, `Spent` or `Still available` from `session.snapshot`'s `budget.*_usd`. Routing & Quotas now shows the current mission's token use from `usage.get` (grouped by mission; `usageFacts`: tokens used, input, output, cache read, model calls; `cost_usd` and `budget` in the reply are not read), and says the budget cap is set at a terminal. The `[routing]` row `mission_budget_usd` is shown as `budget cap`, with no dollar key and no value.

Deviation, recorded: `usage.get` is a narrator read the app's key already holds (`app/src-tauri/src/client.rs`, `Method::UsageGet` in `NARRATOR`), but the window had no command that sent it. This slice adds one Tauri command, `usage` (`app/src-tauri/src/lib.rs`: `bridge.call(Method::UsageGet, {"group": "mission"})`, a read), its row in `egress::APP_COMMANDS` (`NotASink`), and an optional `usage()` on the window's bridge (`app/src/bridge.ts`, `app/src/bridge-app.ts`; the sample bridge answers with sample rows). No daemon method, read or grant is added.

Not done, and why:
- "The console" wording elsewhere in the app (cards, Decisions, Org, Knowledge, the daemons list) is not changed: §11.3 item 2 is about Settings, and some of those strings are pinned by tests in the 146 ledger (`app/test/daemons.test.tsx`).
- The `config.toml` tab's `Run delphi doctor` and `Propose Ratified Changes (◆)` stay disabled with `Not live yet`: §11.3 item 2 names neither.

Tests: `app/test/s7_removals_settings.test.tsx` (`specs/151 §11.1 item 1 (S7-fix)`: the notebook, mounted and opened, has no Pin Notebook; a picture in Work Output, mounted and opened, has no Approve Direction; `§11.3 item 1`: no Quarantine on the agent page or the overview; `§11.3 item 2`: no Change, Narrow or Not live yet on the routing and workspace rows, each row "set at a terminal" with its command, reduce motion read-only on and off, no "the console"; `§11.3 item 3, OD-7`: `usageFacts` sums tokens and ignores money, and Settings mounted with a bridge shows token use and no `$`). Updated: `app/test/team.test.ts` (no dollar facts), `app/test/s3_councils_missions.test.tsx` and `app/test/s4_research_output.test.tsx` (the removed controls' old assertions), `app/test/s5_team_settings.test.tsx` (Teach Lesson alone in the head; routing rows say "set at a terminal").

Owed before this slice is recorded conformant (§10.3):
- **Real-daemon capture** (a scratch `--home <tmpdir>`): _to be added._
- **The operator's comparison note:** _to be added._

conformance: owed: real-daemon capture, operator comparison note (§9.5; amendment 151-A2 §10.3).
