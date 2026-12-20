---
section: Changed
---
- **A short reply in the app goes to the agent you are answering** (spec 138a §13.3, slice D5): an app turn with no target and no @mention that is five words or fewer, or opens with a reply word or a number, goes to the latest interactive, non-quarantined author among the last eight messages, and to the builder only when it wrote the message just before. Any other turn goes to the orchestrator, and `turn.routed` says `how: "inferred"` when the rule chose. Only who spoke is read, never what was said, and no reranker is used (a labelled eval showed no gain). Not run against a live app session.
