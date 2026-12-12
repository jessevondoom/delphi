---
state: built
date: 2026-12-12
title: "evidence for the parity ledger's app rows 12, 40, 50, 53 and 58 (§12.3): a test that does each row's act, the rows that it closes closed; 1-2 h"
---

Built 2026-12-12 on `main`, as T1's follow-up (§12.6: writing the evidence lines for the rows already covered falls in T1, or in whichever pull request adds them). It changes no feature.

- **The tests**, `app/test/parity_146_rows.test.tsx`, each mounting its view with `react-dom/client` in `test/mount-dom.ts` and doing the act with clicks, the hostile fixture drawn inert:
  - row 12: a 3,000-character reply in Chat shows its start; Show all draws the whole of it in place; Show less folds it again;
  - row 50: Chat's Tool calls filter shows each tool call (`Read`, `search_kb`) under the agent that made it, with its arguments one click away;
  - row 58: `useLight` (exported from `App.tsx` for this test, no other change) follows the system, and `data-theme` pins dark or light; Settings' Workspace & Theme tab sends each choice, and the window keeps it; `theme.css`'s light palette is the same from the system and when pinned, its text tokens clear 4.5:1 on every surface in both themes, and each role's light text colour clears 4.5:1 on white and the light surfaces.
- **The ledger.** Rows 50 and 58 closed with those tests. Rows 12, 40 and 53 stay open, each with what is missing:
  - 12: the reply is read whole in place, not on a page of its own as §5.1 says;
  - 40: the app's Settings shows no role tier, override or waiting proposal (no app read serves `settings.get`);
  - 53: both methods work (`an_app_request_to_continue_starts_the_run_the_terminal_starts_and_takes_only_ids_and_typed_text`), but the app sends `app.research_ask` only as a follow-up to a topic; a new question (`/research <topic>`) and `/research cancel` have no app control.

Tests: the three above; `delphi lint` (`check_parity_ledger`) on the edited ledger.

**Not verified.** No live app or daemon was run; the mounted DOM has no layout engine and no CSS, so the theme test reads `theme.css` and the tokens, not what a screen paints.
