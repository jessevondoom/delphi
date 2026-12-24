---
section: Fixed
---
- **What you do in the app happens in the mission on the screen** (spec 138b-A10, slice S1): a turn, a Council, a research question, a new session, a handoff's resume, the restart banner, Keep and Revert of a provisional decision and a Stop of one task now go to the mission the window drew, also when another window or `delphi chat` opened another one in between. Before, they went to whichever mission the daemon had open by then, and a research question from the app always ran in the daemon's own. The window also leaves out the events of other missions. An app from this release with an older daemon refuses these acts and says to update the daemon; turns, Keep and Revert still work. Live reply text is kept by mission too (slice S1b, below).
