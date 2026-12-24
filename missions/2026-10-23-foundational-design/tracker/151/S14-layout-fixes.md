---
state: built
date: 2026-12-24
title: "S14-layout-fixes: an open card is whole in the Decisions pane, and a long tag stays inside its box (151 §14.2)"
---

Built 2026-12-24 against `specs/151-app-control-evolution.md` §14.2. Two faults the operator's pictures of the day showed; the app only.

| Fault | Cause | Now |
| :-- | :-- | :-- |
| An open card stopped 480 px down, its buttons out of sight, empty space under it | The card views drew a `<main class="main">` inside the pane, and `.main` has a basis of 480 px and a scroll of its own | A plain `.card-view` box, as tall as the card; the pane has the one scroll, and the page has one main landmark (`app/src/screens/Card.tsx`, `Decision.tsx`, `app/src/theme.css`) |
| Status tags passed the edge of "About this page" and of the window | `.chip` and `.tag` never wrap, so a long one is wider than the 248 px box | In a side box, a list row and the detail pane they wrap, a long word too (`app/src/theme.css`) |

- **Allow and Deny are not kept in view.** The prototype puts them at the end of the card, after the exact arguments, and nothing there sticks. The app does the same, so a long card is scrolled past its arguments to be answered.
- **Another item opens at its top.** With one scroll for every item, the next one could have opened at the place of the last one's buttons. `Split` puts the pane back to the top when the item changes (`app/src/components/Page.tsx`). The guard, the nonce, the keys and the focus are as they were.
- **The same rule elsewhere:** Handoffs uses the same pane; its text had no box of its own, and its tags and hashes now wrap. In a 1,024 px window the hash of a staged change and of a build's decision ran out of the pane; it wraps.
- **Checked by** `app/dev/visual-check.mjs`, at 1024x700, 1280x800 and 1440x900, light and dark: an item of each kind the pane draws, "Change a setting", every tag of the eight screens and of two Library pages, and a long word put in a tag. On the code before this slice the card and tag checks fail. After the merge with #1462 and #1464 it was measured again in Inter, with a project on the cards and two questions of one id from two missions. It is run by hand, not by CI.
- **What it is not:** done. Only the builder has compared it, on sample data in Chrome; the installed app was not run on a real daemon (§14.2 rule 1).
- **Left:** DE-11, the order and place of an approval's buttons, which this slice found.
