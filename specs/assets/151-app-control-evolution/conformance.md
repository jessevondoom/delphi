---
id: spec-151-conformance
title: "151: conformance ledger of the desktop app against prototype v2"
author: builder
timestamp: "2026-12-23T00:00:00Z"
status: draft   # a ledger, not a spec: each row carries its own state (§14.4)
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [app, prototype, conformance]
---

# Conformance ledger: the app against its prototype

The rules are `specs/151-app-control-evolution.md` §14.2 to §14.4 (amendment 151-A6). This file is the only place that says whether a screen is done; a passing test or visual check does not.

- Prototype: `app-evolution-prototype-v2.html`
- SHA-256: `784129bce1cc6d6398ed77b2e6c98cdc5c3da06b67542da67c5db226a515341b`

A pull request that changes the prototype first adds a row here for each visible change, then updates the hash here and in §14.2 rule 3. `app/test/conformance.test.ts` fails until all three agree.

**States.** `owed`: the app does not draw it. `built`: the builder says it does, and nobody else has compared it. `done`: someone other than its builder compared the installed app, on a real daemon with real data, light and dark. `accepted`: the operator accepted the difference in their own words. An agent never writes `accepted`. The last column holds, for `done`, who compared, the date and the app's version (and each picture's SHA-256 when an agent compared); for `accepted`, the operator's words.

**Since** is the version of the prototype that first drew it: `v1` (2026-12-10), or v2 by its date: `v2 12-13`, `v2 12-16`, `v2 12-20` (the brand update, the version named above). "any" means every version. "not drawn" marks a deviation from the text of `specs/138b` that the prototype has no picture of.

The exceptions of §14.3 are not differences and have no row. Codes such as F1 are those of the investigation of 2026-12-23 (§14.1).

## Title bar

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| TB-1 | Logo: the app drew six coloured squares; the prototype draws three overlapping circles, in a light and a dark variant (F12). S12 | v2 12-20 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-2 | Wordmark: the app wrote "delphi" in bold sans; the prototype writes a spaced "DELPHI" in grey mono (F12). S12 | v2 12-20 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-3 | Connection popover: the prototype has a Refresh button, the app had none (138b V7). It reads the mission on the screen again and starts nothing. S12 | v2 12-13 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-4 | On macOS the sidebar button and the lockup started 6 px further left (78 px from the window's edge; the prototype 84 px). S12 | v2 12-13 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-5 | With the sidebar hidden, the count sat small on the corner of the sidebar button; the prototype has it beside the icon, in the text's colour, and the lockup moves right for it. S12 | v2 12-13 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-6 | The switcher button was 32 px high, padded 11 px, at most 320 px wide, with a grey chevron, and stood out from the bar; the prototype's is 30 px, 10 px and 240 px, its chevron in the text's colour, on the bar's own colour. S12 | v2 12-13 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-7 | The dots of the switcher and connection buttons were 9 px; the prototype's are 8 px. S12 | v2 12-13 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-8 | The sidebar button's icon sat half a pixel higher. S12 | v2 12-13 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-9 | Connection popover: it was 300 px wide, on a lighter ground than the bar, its status in the monospaced font, its other values 12 px, with a row for the workspace's folder; the prototype's is 270 px, on the bar's own colour, its status in the text font, its values 12.5 px, with no such row. S12 | v2 12-13 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-10 | The space beside the lockup was 14 px and between the two buttons 12 px; the prototype has 12 px and 10 px. S12 | v2 12-13 | done | The operator, 2026-12-24, of the title bar as built in pull request #1449 (after 0.7.5): "the title bar and all the rest look perfect. merge pull requests 1451, 1448, 1449 and 1452 once their checks pass" |
| TB-11 | Connection popover: a fifth row, "Grants", which the prototype has not. `specs/120` §6 item 2 asks that the window shows them, and nothing else does. Found by S12; exception 6 (S13) leaves no such row | v2 12-13 | built | |
| TB-12 | On macOS the window's three buttons stand where the system puts them, higher than the middle of the bar and nearer its left edge; the prototype has them in the middle, 16 px from the edge. Seen in the installed 0.7.5; no page can draw or measure them. Found by S12 | v1 | owed | |

## Switcher

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| SW-1 | Menu: the app draws cards in two columns with state, Start, Stop, a command, Copy command, a pairing line and Close; the prototype draws one line for each entry with a dot, a name and a shortcut (F1). S13 | v2 12-13 | built | |
| SW-2 | A running workspace was shown as "stopped" (F2); changed in pull request #1241 | any | built | |
| SW-3 | Shortcuts: ⌘1 to ⌘9 number the running workspaces by name, not by their place in the menu (138b V7). S13 | v2 12-13 | built | |

## Chat

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| CH-1 | The thread did not open at its newest message or follow it (F6); S10d, pull request #1430 | any | built | |
| CH-2 | The "after a restart" banner covered Chat or left an empty band (F15); S10d, pull request #1430 | any | built | |
| CH-3 | A reply's menu let a long hash run outside its box (F14); pull request #1430 | v2 12-13 | built | |
| CH-4 | Chat refused every message in 0.7.4 (F4); pull request #1235 | any | built | |
| CH-5 | Enter did not send (F5); pull request #1239 | any | built | |
| CH-6 | Composer: the app draws a box inside a box; the prototype draws one box (F16). S14 | any | owed | |
| CH-7 | Send is not the prototype's solid primary button (F16). S14 | any | owed | |
| CH-8 | Stop all sits in the running-tasks strip below the stream; the prototype has it in the page's head (F16, 138b V7). S14 | v2 12-13 | owed | |
| CH-9 | A long reply is cut at 600 characters and "Show more" names its length; the prototype cuts at a height and says "Show more" (138b V7) | v2 12-13 | owed | |
| CH-10 | "Pin to notebook" and Save are offered only on a task's finished output; part of a reply has Copy alone (138b V7). The prototype offers Pin on each reply | v2 12-13 | owed | |
| CH-11 | A Council opened from Chat does not take the thread as an excerpt, and the sheet says so; the prototype's link is "Open Council with excerpt" (138b V3) | v2 12-13 | owed | |
| CH-12 | The Work view, opened from Chat's strip, can draw a finished reply a second time (138b V7) | not drawn | owed | |
| CH-13 | A conversation of no project, or one started outside the app, has in place of the composer a sentence that says it is read only and a button to this project's own conversation. 138b A10-S4 | not drawn | built | |
| CH-14 | The daemon's notices (a timer that waits, a conversation that could not be opened) stand in a band under the title bar, each with Dismiss. 138b A10-S4 | not drawn | built | |

## Decisions

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| DE-1 | Wrong tabs, and only Defer on many items (F11); pull requests #1230 and #1249 | v2 12-13 | built | |
| DE-2 | An item from a host session carries no tag that says so (138b V2) | v2 12-13 | owed | |
| DE-3 | "Edit" on a digest entry, "Mark" on a rule and "Keep all" on staged notes are not offered (138b V2, C2) | v2 12-13 | owed | |
| DE-4 | A provisional decision's body is not drawn; its row gives the terminal command (138b C3) | v2 12-13 | owed | |
| DE-5 | Held research is in the Ratify tab, and not in the sidebar's count (138b C3; 151 decisions-v2) | v2 12-13 | owed | |
| DE-6 | A governed file has no entry to edit it in place (138b R2, R5-staged) | not drawn | owed | |
| DE-7 | A notice asks for attention without its text in the system's notification list (138b V2) | not drawn | owed | |
| DE-8 | A source card has no "Show claims" (138b K1) | not drawn | owed | |
| DE-9 | A lesson proposed for the shared roles is only counted, with its terminal command (138b C2) | not drawn | owed | |
| DE-10 | An open card was cut off in a box of its own, 480 px high, with empty space under it; the prototype's detail has one scroll, the answer buttons at the end of the card. S14-layout-fixes | v2 12-13 | built | |
| DE-11 | An approval's answers are stacked, Allow first, with a line for a reason; the prototype has Deny at the left and Allow at the right of one line. Found by S14-layout-fixes | v2 12-13 | owed | |

## Councils

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| CO-1 | Panel is shown and disabled in the start sheet (138b V3) | v2 12-13 | owed | |
| CO-2 | A choice made in a host session says "a host session", without its name (138b V3) | v2 12-13 | owed | |
| CO-3 | A Council of another mission opens read-only (138b V3) | not drawn | owed | |
| CO-4 | The estimate is the same for every depth (138b V3) | v2 12-13 | owed | |
| CO-5 | Councils of held missions are not in the list (138b V3) | not drawn | owed | |

## Library

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| LI-1 | The page is the older Research page: title, subtitle, both tab sets, and the sections "Featured page", "Did you know", "Recently answered" and "New sources" (F7) | v2 12-13 | owed | |
| LI-2 | A passage or a page cannot be pinned (138b P4a) | not drawn | owed | |
| LI-3 | A long status tag ran out of the page's side box and of the window; the prototype's rows stay inside it. S14-layout-fixes | v2 12-13 | built | |

## Work Output

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| WO-1 | The page is the older list and grid; the prototype has Deliverables, Specs by area and All specs, and another subtitle (F8, 138b V4 not built) | v2 12-13 | owed | |

## History

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| HI-1 | No milestone for a spec approved, a release or a deliverable (138b V5) | v2 12-13 | owed | |
| HI-2 | A title is a fixed word for the kind of event, and a chapter's title is an id, not words from the record (138b V5) | v2 12-13 | owed | |
| HI-3 | Epics and spec builds are not chapters (138b V5) | v2 12-13 | owed | |
| HI-4 | A handoff is resumed in its own view, not on the timeline, and one already resumed is not drawn (138b V5) | v2 12-13 | owed | |
| HI-5 | "Mission details" opens the list of missions, not the mission (138b V5) | not drawn | owed | |
| HI-6 | The mark in the page's head shows only with the permission to read private records (138b V5) | not drawn | owed | |
| HI-7 | No "Rewind to here" (138b V5, R3 not built) | v2 12-13 | owed | |
| HI-8 | History and Missions list the picked project's conversations, and under the heading "No project" those of no project; the prototype has one project and no such heading. 138b A10-S4 | not drawn | built | |
| HI-9 | With the permission "Send, pause and stop work" off, History shows a note with the one command that gives it, above the project's timeline. 138b A10-S4 | not drawn | built | |

## Agents & Skills

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| AG-1 | The page is one list; the prototype has Live & Recent, Agents and Skills, "Working now", "Recently used", and another subtitle (F9, 138b V6 not built) | v2 12-13 | owed | |

## Settings

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| SE-1 | The prototype's fifth tab, "Terminal-Only & Charter", is not in the app, nor are the subtitle's words on charter edits (F10). The third tab's name and the rest of the subtitle are the prototype's since S12e | v2 12-16 | owed | |
| SE-2 | Connectors & CLIs has parts that say "Not wired" (F10): nothing reports the list of connectors or a current value, so none is drawn. The status is SE-10 | v1 | owed | |
| SE-3 | A row shows a setting's name and not its value; the old value shows only in the preview (138b R2) | v2 12-13 | owed | |
| SE-4 | Pace is under Routing & Quotas; the prototype has it under Workspace & Appearance (138b P8, whose §18.2 says so) | v2 12-16 | owed | |
| SE-5 | Workspace & Appearance has the list "What this app may do" (§14.7, §16.1), which the prototype does not draw. S13a | not drawn | built | |
| SE-6 | Connectors & CLIs, the table: it had a heading, boxed signs and a notes column, and its rows wrapped. It is the prototype's, in a 940 px column, but for exceptions 10 and 11 of §14.3 and the rows of §2.5 it leaves out. S12e | v1 | built | The operator, 2026-12-24, on pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "keep the connect work these screens look good" |
| SE-7 | Connectors & CLIs, the card "MCP Connectors" was not drawn. S12e | v2 12-16 | built | The operator, 2026-12-24, on pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "keep the connect work these screens look good" |
| SE-8 | Connectors & CLIs, the card "Web Search Providers" was not drawn. S12e | v2 12-16 | built | The operator, 2026-12-24, on pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "keep the connect work these screens look good" |
| SE-9 | Connectors & CLIs, the card at the top of the column where a setting is previewed and applied was not drawn. It also lists what changes in words, above the diff (138b §19.9). S12e | v2 12-16 | built | The operator, 2026-12-24, on pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "keep the connect work these screens look good" |
| SE-10 | Connectors & CLIs, the column "Status" was not drawn, as nothing was thought to report one. It stands before "Connect", which the prototype has no column for, with Refresh in its heading. Its tags are §18.2's: "Connected" green as in the prototype, "Out of date", "Partly set up" and "Not compatible" amber, the rest grey. There is no "Detected" and no "Healthy"; endpoints have a dash. S12f | v1 | built | |

## Every screen

| # | What differs | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| AL-1 | Colours of the surfaces, lines and text: they were warm brown and cream; the prototype's are cool near-black and white (F13). Seven shades stay apart from it so that small text reads (§15.2). S12b | v2 12-20 | done | The operator, 2026-12-24, of the colours as built in pull request #1463 (after 0.7.5), from pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "colors look great" |
| AL-2 | Fonts: the app used the system's; the prototype names Space Grotesk, Inter and JetBrains Mono (F13). They are now files of the app. Exact text (cards, changed files, commands to copy, addresses) is drawn without joined signs, so `->` stays two characters. S12c | v2 12-20 | built | The operator, 2026-12-24, on pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "the fonts look good to me" |
| AL-3 | Agent badge colours, such as the orchestrator's purple for blue and the builder's amber for red (F13). The colours are still the app's own; S12b made five of them lighter in dark, so that the names read at 4.5 to 1 | v2 12-20 | owed | Of the five shades only, the operator, 2026-12-24: "change the five colors to the closest perceived match that meets needed contrast specs" |
| AL-4 | Cards: outlined in the app; flat tinted blocks in the prototype (F13) | v2 12-20 | owed | |
| AL-5 | The accent blue was sky; the prototype's is the brand's blue (F13). S12b | v2 12-20 | done | The operator, 2026-12-24, of the colours as built in pull request #1463 (after 0.7.5), from pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "colors look great" |
| AL-6 | Councils, History, Agents & Skills, Work Output and the Library still show some ids in their first lines (138b V7) | v2 12-13 | owed | |
| AL-7 | In light, the tint and the border of a red, amber or green tag, button or notice were mixed from the light theme's red, amber and green; the prototype draws them from the dark theme's, which are brighter. A blue tag's were the brand's blue, and the older sky in the prototype, in both modes. The words keep §15.2's readable shades. Found by S12b. S12c | v2 12-13 | built | The operator, 2026-12-24, on pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "the fonts look good to me" |
| AL-8 | A link inside a text was underlined in the text's colour; the prototype's is blue with a dashed line, and red where its page does not exist yet. The words keep §15.2's readable shades. Found by S12b. S12c | v2 12-13 | built | The operator, 2026-12-24, on pictures of the app beside the prototype, light and dark, on sample data; not the installed app: "the fonts look good to me" |

## The 13 owed comparisons

The build of 2026-12-10 was far from the prototype on all ten screens (F3). Each slice record below says it repaired its part and still says `conformance: owed`. A row is closed when its screen is compared by §14.2 rule 1.

| # | The slice of this spec, and what it changed | Since | State | Compared by, date, app version; or the operator's words |
| :-- | :-- | :-- | :-- | :-- |
| CMP-1 | S1-fix: title bar, sidebar, shared parts and tokens | v1 | built | |
| CMP-2 | S2-fix: Chat's stream and composer, the Decisions inbox | v1 | built | |
| CMP-3 | S3-fix: the Councils front page, Missions | v1 | built | |
| CMP-4 | S4-fix: the Research front page, Work Output | v1 | built | |
| CMP-5 | S5-fix: Agents & Skills, Settings | v1 | built | |
| CMP-6 | S6-fix: the roster removed from Chat | v1 | built | |
| CMP-7 | S7-fix: Settings shows and does not change; tokens for dollars | v1 | built | |
| CMP-8 | S8: `@` completion in Chat's composer | v1 | built | |
| CMP-9 | S9: Teach Lesson | v1 | built | |
| CMP-10 | S10a: an agent's page | v1 | built | |
| CMP-11 | S10b: a mission's status line | v1 | built | |
| CMP-12 | S10c: Handoffs, a Council's head, a relay in Chat | v1 | built | |
| CMP-13 | decisions-v2: the tabs of Decisions, and Ratify | v2 12-13 | built | |

## Deviations of `specs/138b` with no row

Its slice records also list deviations that change nothing a screen shows, or that a later slice closed. They stay in those records: V3 (its two reads, the seats it takes, a first choice that the console may still follow differently), V5 (its records, page sizes, cache, and the project report it no longer draws), V7 (Missions and Handoffs, closed by V5; links in a reply that are shown and not followed, a safety rule; the grants, now in the popover, which S13b moves), C2 and C3 (no seat, C1, a batch's writes, the wording of "noted, not validated"), P4b and P6 (stricter checks), P8 (the request log).
