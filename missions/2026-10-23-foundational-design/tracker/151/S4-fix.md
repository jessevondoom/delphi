---
state: built
date: 2026-12-11
title: "S4-fix: Research front page, breadcrumbs, infobox and section expand; Work Output grid under ARCHIVE (AC-7, AC-8)"
---

Built 2026-12-11 against `specs/151-app-control-evolution.md` §2.3 items 1 and 3 and §9 (151-A1, approved 2026-12-11); the prototype `specs/assets/151-app-control-evolution/app-evolution-prototype.html` is normative for layout. OD-2 was answered before this slice, so §9.2 item 1 (Work Output under ARCHIVE) is built here.

- **Research front page (`app/src/screens/Encyclopedia.tsx`, AC-7):** `PageHead`, then a centred 920px column in the prototype's order: the `Research` breadcrumb, the large recessed search (`.front-search`), **Bookmarked Pages** (always present; says how to add one when empty), **Recently built** (the four pages built last; the daemon serves no "featured" flag, §9.3, so the section is not called Featured and says why), **Topics & Knowledge Sources** (the topics by letter or by project, with their `☆ Bookmark` toggles; the mounted org bundles from `org.view`, the read the Org view already uses, tagged `Org Bundle Source` and `Mounted`; a refused read is said, never drawn as none; research with no page yet), then New and changed (with `All changes`), Due for a rebuild and With open questions, which the audit allowed below Topics.
- **Breadcrumbs, no back button:** every level of the encyclopedia's trail is a crumb (`Research › Tides`, `Research › Tides › Source`); a click goes back to that level. This replaces the back button on the topic, source, claim, research, changes and document pages.
- **Article page:** a `☆ Bookmark` / `★ Bookmarked` toggle (the operator's marks, as before) beside the crumbs; a `.wiki-grid` with a sticky 248px **About this page** infobox holding the status chips, version, built, looked-at-again-by and due, the Export, Print, Rebuild and Ask a follow-up actions (all kept, moved out of the row above the article), and Contents (moved from the inline box). Article text 14.5px/1.7 and 16px section headings with a rule. No "Vouched by" row: the page reply carries no such field.
- **Section expand:** each section's "Research this section further" button is now the prototype's low-contrast `+` at the heading's right, whose `Expand this section` label shows on hover or keyboard focus. It opens the same `Ask` flow and sends the same `sectionRequest` (or copies the same command); routing to scout or investigator stays the daemon's, and nothing claims a route.
- **Work Output (`app/src/screens/Output.tsx`, AC-8):** opens on the grid (the list stays, `?view=list`), two columns in a 920px column. Each tile: a 150px thumbnail area with the kind icon, the kind as a tag, the date, the title, the author's chip and name, and one action by kind (`tileAction` in `app/src/output.ts`): `Open in Browser ↗` for an HTML page (system browser, on that click only), `Review Inline` for pictures, `Open in the reader` for a document, else `Details`. An opened item sits under `Work Output › <title>` crumbs; a picture's file opens with `Open Original`; `Approve Direction` is drawn disabled with `Not live yet` (no daemon method, §9.3).
- **Sidebar (`app/src/components/Chrome.tsx`):** Work Output moved from KNOWLEDGE to ARCHIVE (§9.2 item 1); `app/test/chrome.test.tsx` updated to match.
- **Shared:** `app/src/components/NotLive.tsx` (`NotLive`: a disabled control with a dashed `Not live yet` tag; `NotWired`: a `Not wired` line in place of data). `Ask` takes a node label and a class for its closed button.

Not done, and why:
- **Real image thumbnails and the inline image view (AC-8):** the tile shows the kind icon. Drawing the picture needs its bytes; the app's image read serves pictures inside a document only, so a thumbnail needs a read this slice may not add (§9.3). The picture opens outside with `Open Original`.
- **Head pills All / Topics / Lessons / Sources and the head search:** not drawn; the front page's own search does what they would, and an inert filter would be a control with no method.

Tests: `app/test/s4_research_output.test.tsx` (`specs/151 AC-7 (S4-fix)`: front-page order, no "Featured", no back button, crumbs from the trail, infobox and `+`; `specs/151 AC-8 (S4-fix)`: grid by default in a centred column, crumbs, `Approve Direction` not live), `app/test/output.test.ts` (`specs/151 AC-8: a tile has one action by kind`), `app/test/chrome.test.tsx` (ARCHIVE holds Work Output). `app/test/held.test.ts` passes unchanged (the export and print buttons keep both rules).

Visual check (`npm --prefix app run check-visual`, fixture data, 1440x900, dark and light): 150 checks, 146 ok, 4 pending (S2/S3 and S5 items), 0 failed; Work Output under ARCHIVE now passes. Research front page, a topic page (`?topic=tides`) and Work Output compared against the prototype's `view-research` and `view-output`. Pairs are on the pull request; no PNG is committed.

Review follow-up (red-team and advocate reads of #1125, 2026-12-11):
- The trust warnings (claims only, seed draft, contested) also sit above the article title, so a window under 980px (infobox below the article) still shows them first; in print the article grid is one column.
- Citations are small numbered marks in the bibliography's order (the label on hover and in the accessible name; the bibliography shows the numbers); "Add a note" shows on hover or focus within the passage and stays keyboard reachable.
- Front page: Topics & Knowledge Sources is a row per project (or letter) with its page count, the first titles and `Browse →`, which opens its list; `due` is one colour (amber). No head search or filter pills.
- Work Output: a large thumbnail only for a picture or a page; other items are compact tiles with the kind icon; tags tinted (picture blue, page green, recorded change amber); times relative to the read (`4m ago`, `Today`), the absolute time on hover.
- Light mode: the `Not wired` / `Not live yet` tag text uses `--muted` and the FIXTURE DATA banner text is mixed toward the text colour, for contrast.
- Tests now render: `specs/151 AC-7 (S4-fix)` draws the front page and checks the order in the HTML; `specs/151 AC-8 (S4-fix)` draws tiles (large vs compact, tag colour, relative time) and `NotLive` (`disabled=""`); `app/test/output.test.ts` adds `ago`.

Owed before this slice is recorded built under §9.5:
- **Real-daemon capture** (a scratch `--home <tmpdir>`): _to be added._
- **The operator's comparison note:** _to be added._

conformance: owed: real-daemon capture, operator comparison note (§9.5; amendment 151-A2 §10.3, draft).
