---
section: Added
---
- **Research from the app's front page** (spec 138b P9): "Research this" beside the Research search asks the daemon your typed words as a new question, and a Running research list shows the mission's run (its id, age, state and a fixed label, never its topic) with a Cancel that stops that exact run. A new question, a follow-up and a continue now need the driver seat on the app socket, as other work-starting acts do; a cancel does not. A key holding `read` gains `app.research_running`, and one holding `request` gains `app.research_cancel`. An older daemon shows a notice to update it. Not yet tried in the built app against a live daemon.
