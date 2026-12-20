---
section: Changed
---
- **One header per message, and agent text cannot pass for one** (spec 087 §14, slice S9): Council and Panel ruling cards and `delphi chat`'s relay display go through one renderer. A payload that already starts with its header is not given a second one, and any other header-shaped or delimiter-shaped line in agent text (a badge line, a relay line, a code fence, a `---` rule) is shown as text after a `\`. The header and relay rules in the plugin, `AGENTS.md`, the `delphi-attribution` and `cross-session-coordination` skills and the orchestrator's pack are reworded to match. A host that shows plain text will see backslashes in a ruling card's text, such as `no\_recommendation`; whether host models follow the new rules is not verified.
