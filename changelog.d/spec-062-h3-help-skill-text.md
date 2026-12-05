---
section: Changed
---
- **The skills say how to ask for help within a budget** (spec 062 §6.5, H3): the host plugin's `delphi` skill and the builder's `spec-driven-build` skill now tell an agent to call `request_help` with at most 10 `context_pointers` carrying line ranges, to read the answer's `read` and `next`, and to ask again with narrower pointers when the budget was hit. `dev/skill-evals/help_requests/` checks the call a builder writes (`run.py selftest` offline; the live run is not done yet). Update the plugin (`delphi plugin export`) to get the new text.
