---
section: Changed
---
- **Source triage is a list, not cards, by default** (spec 098 §22.2, slice A3-T1): research no longer raises a source card per untrusted host. `delphi sources pending [--json]` lists the hosts awaiting triage with counts only, and `delphi sources not-now <host>` snoozes one as a card's "not now" did; the weekly digest gains one line naming up to five. `[research] triage = "cards"` brings the cards back (read at daemon start). In list mode an answer to a `source` card is refused from every surface, and a daemon that starts in list mode expires the open ones. `delphi sources trust user@host` now acts on `host`. Not run against a live daemon.
