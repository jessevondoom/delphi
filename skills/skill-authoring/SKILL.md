---
name: skill-authoring
description: "Write or revise a Delphi skill in skills/<name>/SKILL.md: frontmatter, SKILL-16 checks, fetch-on-demand design, whole-skill replacement (LAYER-15) and real CLI commands only. Use when authoring or replacing a skill."
authorized_agents:
  - orchestrator
  - architect
  - writer
  - administrator
required_permissions:
  - read:all
---
# Skill Authoring

A skill is a short Markdown instruction sheet for one kind of work (`SKILL-1`). It lives in `skills/<name>/SKILL.md` and is fetched when needed, not loaded into every session.

## When to use
- Drafting a new skill for the release (`core`), an organisation bundle, a team repository, or the user layer (`LAYER-1`).
- Replacing an existing skill at a more specific layer (`LAYER-15`).
- Turning a repeated decision into a draft skill after the operator approves (`SKILL-17`).
- Not for prose that a deterministic check, template or hook already enforces (`GOV-11`).
- Not for adding a trigger row without a measured effect pilot (`SKILL-6`, `SKILL-9`).

## Steps
1. **Check what already exists.** Run `delphi skill find <words>` and `delphi skill list` to see whether a skill already covers the task. Look up any active replacement with `delphi settings show <name>`.
2. **Choose the right name and layer.**
   - Adding new capability: pick a new kebab-case folder name (`skills/<name>/SKILL.md`).
   - Replacing a shipped or broader skill: reuse its exact name. Under `LAYER-15`, a matching name replaces the broader skill **whole** — nothing is merged. Never write a partial patch expecting it to extend `core`.
   - For a personal skill offered after repeated decisions (`SKILL-17`), place it in the user layer's `skills/` directory only after the operator's yes.
3. **Write compliant YAML frontmatter (`SKILL-16`).**
   - `name`: must match the folder name exactly.
   - `description`: at most 240 characters. Make it rich with plain search words (`skill find` matches against `name`, `description`, and `When to use`).
   - `authorized_agents`: list the roles that use the skill (e.g. `orchestrator`, `architect`, `writer`, `administrator`).
   - `required_permissions`: list only the permissions the skill actually needs (e.g. `["read:all"]`).
4. **Keep the body tight and fetch-friendly (`SKILL-15`).**
   - Write the required sections in order: `When to use`, `Steps`, `Output format`, `When facts are missing`, `Done when`.
   - Under `When to use`, add `Not for ...` lines so `delphi skill find` excludes false matches (`SKILL-14`).
   - Do not assume the skill is always loaded. Sessions find it with `delphi skill find` and fetch it with `delphi skill <name>` (or `delphi skill show <name> [--section <heading>]`). Use `delphi skill core:<name>` when you need the shipped version explicitly.
   - Never send a worker without a shell to a command it cannot run (`SKILL-15`); tell the caller to paste the text instead.
5. **Prefer code and templates over prose (`GOV-11`).**
   - If a rule can be checked by code, a template, or a hook, cite that command instead of repeating the rule in prose.
   - Remove duplicate instructions whenever a gate or hook already enforces them, keeping only the command name or fallback for hosts without that hook.
6. **Cite only real commands (`SKILL-16`).**
   - Verify every `delphi` command you mention against `delphi help` before finishing.
   - Never invent flags, subcommands, or unbuilt features.
7. **Label layer skills honestly (`SKILL-11`).**
   - Skills from a bundle or team layer are served under their layer's label (`<bundle>:<name>`, `team:<name>`, `user:<name>`), never as release text.
   - If a bundle or team replaces a shipped skill, confirm the replacement shows up cleanly with `delphi role <id> --added` and `delphi settings show <name>`.
8. **Validate the file.**
   - Confirm `name` equals the directory name and `description` is ≤240 characters.
   - Run `delphi skill table` if touching trigger rows (`SKILL-8`); otherwise keep it out of `skills/TRIGGERS.toml` until measured with `delphi skill effect <row> [--run]` (`SKILL-9`, `SKILL-13`).
   - If in the Delphi repository, run `python3 scripts/gen-claude-workers.py --check`.

## Output format
```markdown
---
name: <kebab-case-folder-name>
description: "<concise summary with search terms, <=240 characters>"
authorized_agents:
  - <role>
required_permissions:
  - read:all
---
# <Title>

## When to use
- <when to apply>
- Not for <what to exclude>

## Steps
1. <concrete step naming exact command or template>

## Output format
<short template or bullet schema>

## When facts are missing
<what to mark unknown, ask, or leave out>

## Done when
<observable completion checks>
```

## When facts are missing
- If the exact CLI command or flag is not in `delphi help`, omit it and note it as unbuilt or ask the operator.
- If a replacement would drop a section a trigger row serves (`LAYER-15`), flag it before shipping — the trigger row will serve nothing when that section is missing.
- If the skill was drafted from repeated decisions (`SKILL-17`), do not write it to disk until the operator says yes.

## Done when
- Folder name matches `name` in frontmatter, and `description` is ≤240 characters.
- `When to use`, `Steps`, `Output format`, `When facts are missing`, and `Done when` are all present and concise.
- Every cited command exists in this release (`SKILL-16`).
- Replacements are whole-file under the exact name, not partial merges (`LAYER-15`).
- Prose does not duplicate checks or hooks already enforced by code (`GOV-11`).
