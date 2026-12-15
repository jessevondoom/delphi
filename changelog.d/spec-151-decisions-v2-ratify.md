---
section: Changed
---
- **Decisions in the app has prototype v2's tabs, with a working Ratify tab** (spec 151, spec 138b-A8 §19.5 and §19.9): All, Approvals, Ratify, Digest and Lessons. Source and fetch cards are under Approvals. Ratify lists research held back from the knowledge base (ratified as noted, not validated), provisional decisions and changes staged for `/ratify`, and opens "Change a setting", which shows the daemon's whole diff (a Red change in full, one Apply) and applies it with the `ratify` grant; without the grant it shows the one terminal line that gives it. A change staged for `/ratify` is still answered at a terminal: no app method ratifies it yet. Not run against a live daemon.
