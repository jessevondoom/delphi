# What approval cards cover

An approval card asks you before Delphi does something: runs a command outside the sandbox, dispatches a role, or makes a change that needs your word. This page says which work the cards govern and which they don't, so you know where the real boundary is.

## Work Delphi runs: the cards govern it

When Delphi's daemon runs a role, a review or a command, that work goes through Delphi's approvals.

- **With `[exec] sandbox = "prefer"` or `"required"`**, a command runs in the operating system's sandbox: only the worktree, a scratch directory and read-only system paths are visible, and the network is off. A sandboxed command needs no card, because the sandbox, not the card, is the boundary.
- **With `[exec] sandbox = "off"` (the default)**, every command asks for a card unless an allow rule you wrote covers it.

**A sandboxed agent can't answer its own card.** Cards are answered over the daemon's socket, under `~/.delphi/run/`. On 2026-12-19 this was checked live on macOS with Delphi's own sandbox profile: every connection from inside the sandbox to a daemon socket was refused, and the kernel logged the denial, while the same connections succeeded outside it. On Linux the sandbox (bubblewrap with `--unshare-all`) binds only the worktree, scratch and system paths, so the run directory isn't visible at all.

So the place to tighten is the sandbox setting, not the card: a sandboxed agent can't reach the cards to approve itself, and an unsandboxed command asks you first.

## Agents on your machine: their host governs them

A host agent (Claude Code, Copilot CLI, Codex, Gemini CLI) runs as you, outside Delphi's sandbox, under **its own host's permission prompts**. It can already edit files, run commands and push branches as far as its host allows. Delphi's cards don't sit between it and your machine.

- Through `delphi mcp`, a host agent borrows Delphi's roles, specs and memory as **advice and data**. Nothing Delphi returns grants it permission, and an MCP client can't answer a card ([Using Delphi from other tools](using-delphi-from-other-tools.md)).
- To limit what a host agent may do, use that host's own permission settings and sandbox.
- Repository rules that a host agent follows by instruction (for example, that agents never merge on their own) are kept by the agent and by gates on the server side, such as branch protection and Delphi's merge gate for governed paths, not by a local card.

## What no local check can stop

A process running as you, outside any sandbox, can do whatever you can: read your files, write Delphi's records, and reach the daemon. No check inside your user account can bind it. This is Delphi's parity posture: it protects you against the agents it runs and contains, and leaves your own account's processes to your operating system and your hosts. Keep the sandbox on for Delphi's work, and keep unknown software off the account you run Delphi from.

## Where to read more

- The sandbox settings: `[exec]` in [the configuration reference](../reference/config.md).
- The design of cards, their evidence and the sandbox: the [specifications](../specifications.md) (specs 058, 137 and 146).
