---
section: Added
---
- **`delphi connect codex --update`** (spec 074 §12.2): updates the Delphi plugin Codex installed from its marketplace by running `codex plugin marketplace upgrade delphi` after showing the plan and asking for the typed `UPDATE codex …` phrase, as Claude Code and Copilot already do. It runs only when Codex's `delphi` marketplace is this project's repository; it acts on the folder `CODEX_HOME` names when it is set, and the plan says so. `delphi connect codex` without `--update` still writes Delphi's own files. Not yet run by a person at a terminal.
