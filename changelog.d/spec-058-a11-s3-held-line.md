---
section: Changed
---
- **A moved project's folder now names the fix** (spec 058-A11 S3): `delphi project scope` and the start notes of `delphi` say ``project <name> isn't at <old path>: run `delphi relink` in its new folder``, point a copy to `delphi project clone`, and give the long form `delphi project relink <id> <folder>` when the old folder cannot be judged. An agent is told to ask the operator to run `delphi relink`, with no path and no private project's name. `delphi setup` and `delphi agent promote|nerf` now write `config.toml` under the registry lock into a fresh read, changing only their own settings, so a relink while setup asks its questions keeps the project list; both refuse a `config.toml` that is a symbolic link.
