---
section: Changed
---
- **Role-named subagents in the Claude Code plugin** (spec 106 §13, G8): a role's worker subagent is now named by its role ID, so Claude Code shows it as `delphi:<role>(...)`, and the four Panel seats moved to `delphi:<role>-seat`. The `delphi` skill, the prompt hook and the orchestrator's manifest tell the starting agent to write the task description as `<display name>: <task>`, so the row also carries the role's themed name. The subagent-start hook matches `delphi:<role>` and, for one release, the older `<role>-worker` names; a bare `<role>` (an operator's own agent) never matches. Copilot, Antigravity and Codex keep `delphi-<role>-worker`. Not verified: how Claude Code draws the row for a plugin agent (one pty check is left for the operator).
