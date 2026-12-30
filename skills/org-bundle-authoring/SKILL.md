---
name: org-bundle-authoring
description: "Design and package a Delphi organisation bundle: structure, skills, specialists, guidance, agreed decisions, pinning, LAYER-7 limits and bundle commands. Use when authoring or updating an org bundle."
authorized_agents:
  - orchestrator
  - architect
  - writer
  - administrator
required_permissions:
  - read:all
---
# Organisation Bundle Authoring

An organisation bundle is one validated directory (or `.xbundle` archive) carrying what an organisation knows, has agreed, and how it works (`LAYER-5`). It is advice pinned by the operator, never executable code or host authority.

## When to use
- Designing, authoring, or updating a reusable organisation bundle (skills, role guidance, specialists, knowledge pages, or `knowledge/agreed.md`).
- Preparing a bundle for installation with `delphi bundle add` or checking how one applies with `delphi settings show`.
- Not for a guided end-user interview to gather institutional knowledge from scratch — use `bundle-what-you-know` for that.
- Not for sharing one person's research findings alone — use `delphi package take` and `delphi package make`.
- Not for shipping hooks, commands, or executables (`LAYER-7`).

## Steps
1. **Start from a clean bundle folder.**
   - Run `delphi bundle start <folder> --name "<name>"`.
   - Do not name a bundle `core`, `org`, `team`, `user`, `delphi`, or `none` — those names are reserved (`LAYER-4`).
   - Optionally pull selected library findings, pages, and sources with `delphi bundle take <folder> [<id or path>...]`. It excludes captured full text, local paths, lessons, and non-shareable projects.
2. **Use the allowed bundle structure (`LAYER-5`, `LAYER-6`).**
   - `bundle.toml`: metadata and `[extends.<role>]` declarations naming what the bundle adds to each core role (skills, one guidance file, or specialist agents).
   - `knowledge/`: Markdown pages (each needs only a title) and `knowledge/agreed.md` (one line per organisational decision).
   - Skills: Markdown files under the bundle's `skills/<name>/SKILL.md` (follow `skill-authoring` and `SKILL-16`).
   - Role guidance and specialists: Markdown only. Any unlisted file or unknown frontmatter key causes the bundle to be refused.
   - Single-file size ceiling is 1 MiB (`LAYER-6`).
3. **Decide carefully between replacing and adding skills (`LAYER-15`).**
   - A skill with the same name as a `core` skill replaces it **whole** — nothing is merged.
   - To add instructions alongside a shipped skill, give the bundle skill a new name.
   - `delphi bundle make` and `delphi bundle add` list every shipped skill the bundle replaces before asking for confirmation.
   - Call a bundle skill explicitly with `delphi skill <bundle>:<name>`, or a specialist with `delphi role <bundle>:<specialist>`.
4. **Respect `LAYER-7` limits honestly.**
   - `LAYER-7` forbids any layer or bundle from changing the charter text, widening a tool scope, pre-approving a tool, adding a hook, built-in command, or self-declared trust, or fetching.
   - Bundles cannot add trigger rows (`SKILL-2`, `LAYER-6`).
   - Optional `[[tools]]` are carved out under `LAYER-5`/`LAYER-7`/`LAYER-9`: never pre-approved or auto-run; operators manage per-tool SHA-256 opt-in pins explicitly in a terminal via `delphi bundle tool list|approve|run|revoke`.
5. **Handle guidance and agreed decisions cleanly (`LAYER-3`, `LAYER-6`, `LAYER-12`).**
   - Role guidance is displayed after `LAYER-3`'s fixed line, prefixed with `>`, and labelled as neither checked nor measured. View it with `delphi role <id> --added`.
   - `knowledge/agreed.md` holds one decision per line. It is shown after the operator's own decisions under a fixed heading saying it is not the operator's and permits nothing (`LAYER-12`). Where they differ, the operator's decision holds.
6. **Build, inspect, and pin (`LAYER-8`, `LAYER-9`, `LAYER-13`).**
   - Run `delphi bundle make <folder>` in a terminal. It writes the index, manifest hash, version, and signature into the `.xbundle` file after showing all contents and web addresses and asking for confirmation. Never answer that prompt for the operator.
   - Install or update with `delphi bundle add <file|folder|https-url> [--all]` (accepts `.xbundle`, a signed folder, or an `https://` URL to an `.xbundle` or `.tar.gz` archive; refuses `http://` and embedded credentials, and installs the exact previewed in-memory bytes; `--all` shows the full diff on updates instead of truncating long lists). This pins origin, publisher key, version, and content hash in `.local/layers.toml`.
   - An older version is warned as older; the same version with changed contents is refused; a changed publisher key requires typing `new maker` in place of `yes` (this catches both legitimate key rotation and an impersonated bundle — confirm the new key with the sender out of band first). Age never stops a pinned bundle.
   - Remove with `delphi bundle remove <name>` (removes pin first, keeps user records).
   - When two or more bundles are installed, bind each project with `delphi project start --organisation <bundle|none>` (`LAYER-13`).
7. **Verify what actually applies (`LAYER-16`).**
   - Run `delphi settings show` to see the project, its active organisation, active skills/replacements, specialists, signing keys, and anything set aside, switched off, or refused.
   - Run `delphi settings show <name>` to inspect every level's file for one skill, role, or specialist.

## Output format
```markdown
- **Bundle:** <name> (version <n>, folder `<path>`)
- **Includes:** <knowledge pages, agreed.md lines, skills, guidance, specialists>
- **Replaces core skills:** <names, or "none">
- **New names added:** <skill/specialist names>
- **Pin & scope:** <publisher key status, `project start --organisation <name>` needed yes/no>
- **Not allowed (`LAYER-7`):** <note if any request asked for hooks, commands, executables, or wider permissions>
- **Next:** <one command, e.g. `delphi bundle make <folder>` or `delphi settings show`>
```

## When facts are missing
- If the author wants hooks, built-in commands, or pre-approved tools in the bundle, stop and say `LAYER-7` forbids them; optional scripts belong in `[[tools]]` with explicit terminal opt-in via `delphi bundle tool approve`.
- If the target project has multiple bundles installed and no `organisation` set in `.delphi-project`, do not guess which applies — report it and give `delphi project start --organisation <bundle|none>`.
- If a file exceeds 1 MiB, uses unknown frontmatter, or fails its pin, name the file and reason rather than working around the check.
- If asked to run `bundle make` or `bundle add` non-interactively, stop and hand the command to the operator's terminal.

## Done when
- Every file in the bundle is valid Markdown (or `bundle.toml` / manifest / signature) under 1 MiB with no reserved name (`LAYER-4`, `LAYER-5`, `LAYER-6`).
- Replacements vs. new skill names are listed explicitly (`LAYER-15`).
- `LAYER-7` restrictions are stated accurately, with no hooks, built-in commands, pre-approved tools, or trigger rows included.
- Every command cited matches this release (`SKILL-16`): `bundle start`, `bundle take`, `bundle make`, `bundle add`, `bundle remove`, `bundle tool list|approve|run|revoke`, `project start --organisation`, `settings show`, `role`, and `skill`.
- The operator has the exact terminal command to confirm `bundle make` / `bundle add` and verify with `delphi settings show`.
