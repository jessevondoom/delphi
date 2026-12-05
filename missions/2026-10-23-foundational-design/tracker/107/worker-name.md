---
state: built
date: 2026-12-04
title: the briefing names a role's worker as the calling host starts it (§2 item 1, §8.3 item 1)
---

Built 2026-12-04, a follow-up to B3 (§8.3 item 1). §2 item 1 defines the roster's `worker` as "the worker subagent name of `specs/106`", and 106 names it per host: `delphi-<role>-worker` on Copilot, Antigravity and Codex, and in Claude Code the plugin's agent, `delphi:<role>` since 106 §13 A6 (G8, PR #970; `delphi:<role>-worker` before it). The briefing gave `<role>-worker` to every host, which was never a name a host starts outside Claude Code and stops being one in Claude Code with G8 (#970's tracker says so: "a follow-up should make it host-aware (spec 107 owns the field)").

`briefing::worker_name` asks `mcp_hosts::worker_agent_name(host, role)` for the name, with the host from the MCP client's `clientInfo` (`host_of_client`; a client Delphi cannot place gets `delphi-<role>-worker`). It feeds the roster's `worker`, the hand-on's `worker` and its `why` ("Start the <name> subagent"), and the research default's `why`, which also stops naming a worker when the role has none. `briefing::worker_of` (whether a role has a worker) is unchanged, so `host_hooks` is untouched.

Merge order with #970: this pull request first added `worker_agent_name` with the pre-A6 Claude Code name (`delphi:<role>-worker`); #970 merged first, and the sync with main (2026-12-04) kept #970's function (`delphi:<role>`), so this pull request no longer changes `mcp_hosts.rs`. The tests compare against `worker_agent_name` rather than a literal Claude Code name.

Tests: `briefing::tests::the_worker_name_follows_spec_106_and_the_suggestions_follow_their_rules` (each host, the `why` text, the research default with and without a worker) and `the_tier_follows_the_role_default_and_the_stakes_and_the_answering_line_says_why` (the roster's `worker` per host). Not verified: a live host reading the new name.
