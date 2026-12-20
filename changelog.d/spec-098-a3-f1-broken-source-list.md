---
section: Fixed
---
- **A broken source list no longer blocks every web fetch in a host** (spec 098 §22.1, slice A3-F1): when the operator's source list cannot be parsed or read, the host's fetch hook denies only the hosts rejected in its last good copy and lets the rest through with no decision. If the list and its last good copy are both lost, every fetch is denied with a repair line. The daemon's own fetches still refuse on a broken list, and research pictures now pass the same check before each request and redirect (before, they skipped it). The hook was tested in-process only, not in a live Claude Code session.
