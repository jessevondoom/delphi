---
section: Changed
---
- **A help request reads under a budget** (spec 062 §6.5, H2): a `request_help` task may read 60,000 tokens beyond its excerpts (30,000 with no `context_pointers`; `reading_budget` chooses 10,000 to 200,000). At 80 percent the helper is told to answer from what it has; at 100 percent Delphi refuses its reads. Each of its spans stops at 200,000 tokens, and a span stopped there answers `unanswered` with `reason: "budget"` and what it read, instead of failing with nothing. The answer's `read` says what was read and spent, and `next` says to ask again with narrower pointers when the budget was hit. Not verified with a live model.
