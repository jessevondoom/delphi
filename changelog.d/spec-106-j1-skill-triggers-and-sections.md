---
section: Added
---
- **Skills say when they apply, and load one section at a time** (spec 106 §14.2, J1): a skill's frontmatter may carry `load_when` (`paths` globs and `topics` words; `delphi check skill` and the lint check it), and its index line in a compact pack or a daemon seat then reads `<name> (only when …)`. A seat whose handoff names paths lists the path-triggered skills that match none of them under "not for this task"; every skill stays readable. `get_skill` takes an optional `section` (a heading's number or text) and returns the skill's title, its "When to use" and that section; `list_skills` returns each skill's `load_when` and headings; in a seat, `read_file` on `skills/<name>/SKILL.md#<heading>` does the same. Not verified: that a model honours the `only when` line.
