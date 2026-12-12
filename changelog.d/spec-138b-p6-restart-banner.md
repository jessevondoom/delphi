---
section: Added
---
- **A restart banner in the app** (spec 138b P6, #1129): after the daemon restarts, the app lists the tasks that were running (id, role and planned action) with **Resume** and **Leave paused**. It never acts on its own. Resume sends exactly the list shown and resumes all of those tasks or none; it arms only once the list has stopped changing for half a second and every row is shown whole, and it needs the driver seat. Leave paused needs no seat. A paused choice is kept only until the next restart. The app gets no timer prompts; timers stay in `delphi chat` and the console, unchanged. Not verified: run in tests only, never with a real restart in the built app.
