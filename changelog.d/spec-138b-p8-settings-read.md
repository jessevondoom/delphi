---
section: Added
---
- **The app's Settings shows each role's settings, read-only** (spec 138b P8): under Routing & Quotas, each role's shipped tier, your override and the tier in force, the pace, the token budget (tokens used this mission and the Council's token ceiling, never dollars), and how many settings proposals are waiting. Nothing there changes a setting: each row names the command that does, at a terminal (`/settings`, `/pace`, `/budget`; `◆` through `/ratify`), and proposals are answered there. A key holding `read` gains the new daemon read `app.settings_get`, which returns a count of proposals and never their text. An older daemon shows a notice to update it. Not yet tried in the built app against a live daemon.
