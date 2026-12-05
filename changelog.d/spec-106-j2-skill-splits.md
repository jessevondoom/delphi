---
section: Changed
---
- **`tui-design` loads only for console work, and CI for a new project is its own skill** (spec 106 §14.3, J2): `tui-design` carries `load_when: {paths: ["ui/**"]}`, so its index line says it is only for `ui/**` work. Part B of `agentic-ci-cd-strategy` (CI for a new project, with `templates/new-project-ci.md`) is now the builder's skill `new-project-ci-strategy`, triggered by `specs/external/**` and the topic `new-project`; `agentic-ci-cd-strategy` covers Delphi's own repository only. Not verified: that a model picks the new skill for a new-project task.
