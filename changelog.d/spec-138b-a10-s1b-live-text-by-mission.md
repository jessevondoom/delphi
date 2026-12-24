---
section: Fixed
---
- **Live reply text names its mission** (spec 138b-A10, slice S1b, erratum 138b-A10-E1): the daemon keeps live text, token totals and estimates by mission and span, and sends each mission's text in its own frame. Two missions writing under the same span id are no longer run together, and the app draws only the mission on its screen, also before its first read of which mission that is. `delphi chat` and the console are unchanged. An older daemon's frames are drawn as before. Not verified: the built app against a live daemon with two missions writing at once.
