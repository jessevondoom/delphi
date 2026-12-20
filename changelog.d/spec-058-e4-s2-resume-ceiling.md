---
section: Security
---
- **A resumed task whose start recorded no trust ceiling resumes at `L0`** (spec 058 §24.15, slice E4-S2 part 2a): before, such a task resumed at full trust. Only logs written before the ceiling was recorded are affected. The orchestrator's attended chat turn also writes a `planner.inputs` event, an audit trail of each input's class and tier with no text, and a test checks that the tools it is offered are the same as in the previous release. Tested with a scripted model only.
