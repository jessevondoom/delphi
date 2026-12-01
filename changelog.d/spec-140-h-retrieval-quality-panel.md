---
section: Added
---
- **The app's "Retrieval quality" panel** (spec 140 H): the knowledge view shows the golden set's history from the daemon's ledger, each set and path with its `default` and `reading` views side by side, the newest numbers, the trend, the gap between the views and every run. It reads `/v1/eval/history` through the knowledge base read the app already has (`kb.get`), served to the operator's console and app only, never over HTTP.
