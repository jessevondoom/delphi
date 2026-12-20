---
section: Changed
---
- **`route` and the prompt hook pick a role for common duties when none is named** (spec 107-A4 §12, slice D1): a plain-text task to fact-check, edit spec text, write prose, audit or draft outbound text now promotes that duty's default role (for example, "Summarize the draft" goes to the writer); a named role, a Council, red-team or Panel trigger, or a `route(role=…)` filter wins. A task with any markup, a list marker or a negation anywhere promotes nothing. The plugin's routing text has four sentences. Spec commits stay inactive.
