---
name: quota
description: "Check each host's usage meter and limits before long work or spawning workers, and move remaining work to a host with room before a session is cut off."
authorized_agents:
  - orchestrator
required_permissions:
  - read:all
---
# Quota

Read each host's own usage meter before a limit cuts off a session with uncommitted work. A reading grants nothing and starts nothing: only the operator sets the threshold and decides when to move work.

## When to use
- Before starting a long piece of work.
- Before spawning workers on a host.
- Periodically while several workers are running at once.
- In everyday words: running out, how much is left, usage limit, tokens left, budget.

## Command
Run `delphi quota` to read each meter that needs no model call (Antigravity via `agy usage`, Codex via `codex app-server`), or `--host <name>` to read one host only. `--probe` also makes the small model call that reads Claude Code. Add `--json` for structured output and `--at <percent>` with `--host <name>` to test against the operator's threshold (exit `0` below, `1` at or above, `2` if unknown).

- **Probing Claude Code costs a small call.** Claude Code's meter can only be read through a model call, so it reports `unknown` unless `--probe` is passed (`delphi quota --probe` or `--host claude-code --probe`). Do not probe on a tight loop.
- **No default threshold.** The threshold belongs to the operator; ask for it or use the one they named. Never invent a default percentage.
- **Unknown is not empty or full.** A missing CLI, a timed-out reader, Copilot (whose old `gh` path read a credential), or Claude Code without `--probe` reports `unknown`. Treat it as unread, never as having room or being spent.

## Near the limit
When a host's tightest window approaches or reaches the operator's threshold:
1. Have every running worker on that host commit its finished changes or write its exact next step into its notes or handoff.
2. Start no new worker and no new long task on that host.
3. Hand the remaining work to a host whose meter shows room.
4. Keep only light coordination on the nearly full host, or let the operator pause until the window resets.

## Done when
Every host in use has been checked, any worker on a nearly full host has saved or recorded its state, and remaining work is queued on a host with room.

## Pitfalls
- Treating an `unknown` meter as empty and spawning more workers.
- Probing Claude Code repeatedly when a single check was enough.
- Leaving workers mid-edit on a host near its reset boundary instead of having them commit or record the exact next step first.
