---
state: built
date: 2026-12-24
title: "S13 follow-ups: nine small points of a second review of #1473 (151-A6 §14.6, §17.1, §17.2 item 6, §18.1)"
---

Built 2026-12-24 on S13 (#1473). No new method, grant or look. The tests are in `app/test/projects_151_s13.test.tsx` and `app/src-tauri/src/projects_tests.rs`.

- **A shortcut** that names no line cancels none pressed before it. Of several presses the last one that names a line counts, and only that one opens. A list that could not be read says so in the strip.
- **A pairing ticket** that could not be used where it came from is dropped when the app has started, and is never given to another project's daemon.
- **The start** holds the bridge before the window can reach it, so the last project, opening while the ticket is still waited for, is not put away again. The hold comes after the window is built and before the bridge is handed to the app: no command can reach it before that, and a test asks that the guarded window is built first.
- **Pairing while another project opens:** if that one fails, the project on the screen is opened with the new key.
- **The open project refused after a lost connection, and another pick failing too:** one strip says both.
- **A turn answered after another pick** draws no state and takes away no cite. **A turn refused** after the operator left and came back is in the box again, with why, unless something else was typed.
- **A connect run that ends after its project was left** is said in a line under the title bar, in its card's words, until it is dismissed.
- **The menu's first read** is drawn also when the pointer is already on it; from then on no line moves.

**Not built:** a connection of its own for a connect run. In another project of the same workspace, reads can still wait for a run, at most 20 seconds.
