---
section: Changed
---
- **Agents can now find a project's own notes and agent memory through `kb_search`, by pointer** (spec 058 §24.12; slice A12-S3, part 3a). A project's `memory/agents/<role>/` folder is now indexed, and each role sees only its own. `kb_search` now also returns matches from the session's own project layer (its context, knowledge and agent memory). Those files are untrusted, so the agent gets a pointer that Delphi writes itself (an id, the store, the tier, the date and the size), never their text, title or file name. Another project's layer never comes back.
