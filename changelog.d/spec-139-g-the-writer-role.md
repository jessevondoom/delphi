---
section: Added
---
- **The writer role, used properly** (spec 139 G): a topic page's writer call carries the whole `encyclopedia-synthesis` page skill (which now has a section for the `long` depth), the writer's charter excerpt and its ratified lessons; lessons and heuristics are shortened first, and a build that cannot carry the skill whole writes no page and raises a notice. Each written page records `built_with` (the writer's role text and model, the validator's pack and model). When the operator ratifies a change to the writer, the pages built under the old one are due ("the writer role changed"); the idle rebuild takes `[library.pages] stale_writer_per_day` of them a day (default 3), oldest first, and `delphi pages rebuild --stale-writer` rebuilds them all now.
