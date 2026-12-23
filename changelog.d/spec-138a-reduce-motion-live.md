---
section: Fixed
---
- **Reduce motion now stills the whole app window, at once** (spec 138a AC-9): the agent badges stop blinking and looking about as soon as motion is reduced, whether by the system's setting, the workspace's `/reduce-motion` or `DELPHI_REDUCE_MOTION=1`; before, they followed only the system's setting, and only as it stood when their animation started. A `/reduce-motion` changed in a terminal while the window is open now reaches the window, an open card's countdown and drawn diagrams included. Turning it off starts the badges again. Tested against a mounted window with a fake daemon, not yet by eye in the built app.
