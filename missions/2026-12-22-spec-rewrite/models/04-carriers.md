---
id: rewrite-carriers
title: "The carrier contract and each CLI"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, models]
---

# The carrier contract and each CLI

Delphi does not talk to a model directly in most installs. It starts a program the operator already has, such as `claude`, and lets that program reach the model on the operator's own login. This chapter says what such a program must do before Delphi trusts it with a job, how Delphi proves that, and which parts of each program Delphi uses, leaves to the operator or refuses.

Terms used here:

- A **carrier** is a command-line program (CLI) or an API path that runs one seat.
- A **seat** is one model doing one role's work, for example a reviewer, a Council member or a Panel member. A **reader** is a seat that cannot change anything. A **Builder** is a seat that can.
- A **span** is one run of a seat.
- A **harness** is a carrier that is a subscription CLI: `claude` (Claude Code), `agy` (Antigravity), `codex` (Codex CLI) or `copilot` (GitHub Copilot CLI).
- An **endpoint** is one `[[endpoints]]` entry in `config.toml`: one way to reach one model family.
- A model **family** is the vendor line a model belongs to, such as `claude`, `gemini`, `openai`, `kimi` or `mai` (Microsoft).
- A **receipt** is the record a seat leaves: which model served it, its family, the tools it was offered and what it cost.
- The **bridge** is the channel through which a CLI uses Delphi's own tools and asks Delphi for approvals.
- A **probe** is a small live run that shows what an installed CLI version really does.

The parts fit together like this. Every flag, command and API feature has one recorded disposition (section 1). All carriers share a thin set of options (section 2) and one contract of nine rows (section 3), which one probe checks (section 4). Sections 5 and 6 cover the two points where carriers differ most: structured answers and tools. Sections 7 to 11 describe each carrier. Sections 12 and 13 cover choosing among carriers and reading their quota. Section 14 explains how Delphi notices that a CLI has changed.

In this chapter "planned" means approved, not built. "Unproven" means built or designed, but not yet shown on the installed version. The same CLIs used as hosts are in "What differs by host". Endpoint credentials and the tool bridge itself are in "Access, credentials and the tool bridge". Launch refusals for untrusted text are in "Taint, provenance and launching a turn".

## 1. Rules for every carrier

**CARR-1. Everything has exactly one disposition.** Every flag, subcommand and API feature of a carrier is classified, so that a test can answer "do we cover it?". Coverage means a disposition, not that Delphi passes the option through. Where a command would change global state or hand work to a vendor, the refusal and its reason are the coverage. The state of each option is the one in the committed coverage lists (CARR-117); the tables in this chapter repeat it. [046/0#4, 046/1#2, 046/11#4, 047/1#2, 051/1#4, review:g4-f22]

| Disposition | Meaning |
| --- | --- |
| `used` | Delphi passes it or calls it today |
| `planned`, with a slice | approved, not built |
| `read-only` | Delphi may run it to learn something |
| `operator-only` | the operator runs it in their own terminal; Delphi never does |
| `refused` | never used, with the reason |
| `na` | does not apply to a span |

**CARR-2. Do not widen authority.** A new option may narrow what a span can do, or read state, with nothing more to ratify than the existing `[harness.*]` block. An option that widens (more directories, more plugins, more network, a vendor's own cloud) lives only in a ratified block and is off by default. One exception was decided by the operator: `--plugin-dir` for bundle skills is on by default (CARR-49). [046/1#3, 046/8#2, 047/1#2, 051/1#4]

**CARR-3. No Delphi path changes the operator's global CLI state.** Commands such as `claude mcp add`, `claude plugin install`, `agy mcp add`, `agy plugin install` and `auth login` write to `~/.claude`, `~/.gemini` or the keychain, which are outside the sandbox and outside Delphi's approval cards. Delphi runs the read-only half of those groups and leaves the writing half to the operator's own terminal. There is no `delphi harness <cli> -- …` passthrough, because it would be a way around the sandbox and the cards. [046/1#4, 046/9#8, 047/1#2, 051/1#4]

**CARR-4. Delphi's approvals stay Delphi's.** A seat may act as a Builder only if Delphi can answer its approval requests, or can deny its tools by a gate Delphi controls. A seat that can run only with `--dangerously-bypass-approvals-and-sandbox`, or with the CLI's own policy answering, is never a Builder. The same rule holds for `agy` until its hook is probed. [047/1#3, 051/1#4]

**CARR-5. The vendor's own cloud is not a seat.** Commands that hand work to a vendor's infrastructure, or leave a session running outside the daemon, are refused. For Codex these include `codex cloud`, `apply` (a cloud diff), `remote-control`, `--remote` and the ChatGPT app. [047/1#4, 051/1#4]

**CARR-6. A missing option is said, not dropped.** Where a backend lacks a shared option, the span records a notice (`harness_opts::problems`) instead of silently leaving the option out. [046/1#5]

**CARR-7. Read-only commands are run safely.** They get only the span's `env_allow` environment, a timeout and no stdin. Their output passes through the redactor and is data, never instructions. [046/8#4]

**CARR-8. A capability is proven live, and separately.** Tests run against stand-in CLIs and a stand-in HTTP server. Each new flag is probed before it is turned on, because a help line is not proof. A Codex or Copilot seat is labelled *unproven* until `delphi endpoints test --probe` has run it on the installed version. [046/7#11, 046/11#2, 047/3#7, 047/6#2, 051/3#8, 051/5#2]

**CARR-9. Live calls show their cost first.** (decided, not built) The conformance probe and every live proof print the calls and the estimated cost first. When the operator typed the command, it then runs, with no second question. When one of Delphi's agents starts it, it refuses or asks for the operator's yes for that run, because spending that an agent starts stays under the operator's control. The one live call that starts by itself is the small test after a CLI update (CARR-14). Because each Copilot probe spends quota, probes are listed first and the cheapest runs first. [132/9#6, 051/3#8, review:g4-d07, review:g4-d26]

**CARR-10. Records hold counts and labels, never prompt or reply text.** [132/9#7]

**CARR-126. An unattended seat's shell has no network by default.** (decided, not built) For Claude Code, the shell of an unattended seat reaches only the sites on a list the operator ratifies. Web research keeps its own tools and is not affected. `agy` is recorded as not controlled until it has been tested. The full rule is POST-116 in "Security posture and authority invariants". Until it is built, the shell's network follows the carrier's own default. [review:g1-d11]

## 2. The shared options

**CARR-11. One neutral option set.** `harness::Opts` in `crates/delphi-engine/src/harness.rs` is the one struct that all CLIs share. It holds `effort`, `max_turns`, `max_budget_usd`, `json_schema`, `fallback_models`, `partial_messages`, `session`, `add_dirs`, `agents_json`, `settings_json`, `mode`, `sandbox`, `print_timeout_secs` and `api_key`. The set is thin on purpose: a flag with no neutral meaning, such as `--betas` or `--autocompact`, is a key in that CLI's own block, for example `[harness.claude]`. [046/1#5, 046/2#2, 046/2#11]

**CARR-12. How the added options map.** These extend the set in CARR-11. Dispositions are in each carrier's section. [046/2#3]

| Neutral option | Claude | agy | OpenAI chat / Responses | Source |
| --- | --- | --- | --- | --- |
| `tools_allow`, `tools_deny` (narrowing) | `--allowedTools`, `--disallowedTools` | not available; the PreToolUse hook is the gate | the span's own `tools` list | [046/2#4] |
| `posture` (`read_only`, `edits`, `ask`) | `--permission-mode plan`, `acceptEdits`, `manual`; `--permission-prompts none`; `--restricted` | `--mode plan`, `accept-edits`, `auto`; `--sandbox` | not applicable | [046/2#5] |
| `session_id` chosen by Delphi | `--session-id <uuid>`, `--name` | `--conversation` (resume only), `--project` | `previous_response_id` (Responses); not used by default, see CARR-96 | [046/2#6] |
| `prompt_cache_hygiene` | `--exclude-dynamic-system-prompt-sections` | not applicable | `prompt_cache_key` | [046/2#7] |
| `structured` | `--json-schema` | `--json-schema` | `response_format` or `text.format`, json_schema | [046/2#8] |
| `reasoning` | `--effort` | `--effort` | `reasoning_effort`, or `reasoning.effort` and `reasoning.summary` | [046/2#9] |
| `diagnostics` | `--debug-file`, into the job's log directory | `--log-file` | request ids, `x-ratelimit-*`, `retry-after` | [046/2#10] |

## 3. The carrier contract

**CARR-13. A carrier must meet nine rows to be a seat carrier.** A carrier is a *seat carrier* for one installed version when it meets rows C1 to C9 and the conformance probe has recorded that on that version. A row that is not met lowers what the seat may do. It never raises trust. The contract is the same for every carrier; only the way each one meets it differs. [132/1#3, 132/4#2]

| Row | Requirement | How it is checked | Source |
| --- | --- | --- | --- |
| C1 configuration | An allowed endpoint names the harness, a family equal to its models' vendor, a credential and a model per tier. `delphi setup` and `delphi doctor` describe it correctly. | config check; the doctor line | [132/4#4] |
| C2 launch | Started headless, prompt on stdin and never in an argument, nothing of the operator's own CLI config, a scratch working directory and home, no write tool and no shell. | the CLI version; arguments seen by a fake CLI in tests; a live bare call | [132/4#5] |
| C3 input budget | The whole input-budget rule, including the task at both ends and the truncation check. | a ladder of prompt sizes that reads the assistant's reply only | [132/4#6] |
| C4 structured answer | A native schema flag when the CLI has one, otherwise the JSON-in-text answer of section 5. Either way Delphi validates the answer against the schema before accepting it. | one schema call and one deliberately fenced reply | [132/4#7] |
| C5 served model and family | The receipt carries the model the carrier reported and the family resolved from it. No reported model gives `unknown`, which never counts toward `require_families`. A mismatch is refused. | the bare call's events | [132/4#8] |
| C6 tool level | The seat is at a declared tool level (section 6). The receipt's `tools_offered` is what the CLI reported it offered, never what Delphi computed. | the stream's tool list; with tools, an allowed read succeeds and a write tool and a native tool are refused | [132/4#9] |
| C7 availability and quota | Out-of-quota output is classified as exhaustion, with its reset time when the text gives one, so the pool marks the endpoint and fails over. Quota can be read without a model call where the vendor allows it. | a captured fixture per carrier, no live call; the doctor quota line | [132/4#10] |
| C8 cost accounting | Each span records the vendor's own unit exactly, fractions included: tokens, and for Copilot premium requests and nano-AIU. | parser tests on captured lines | [132/4#11] |
| C9 version pin | The coverage manifest is pinned to the installed version, and the probe record names the version it ran on. A newer version is "unprobed". | `--version`, the manifest header, the record key | [132/4#12] |

**CARR-14. An unprobed version falls back.** When the installed CLI is newer than its record, its seat drops at once to the limited level: the default input budget and the toolless level (section 6), until it is probed again. An update can break the approval link, so an untested one is never trusted. `delphi doctor` says "unprobed version". [132/4#12, 132/11#13, review:g4-d26, review:g4-c19]

Delphi runs the small test by itself after an update, at the CLI's next use or when idle, and tells the operator the tokens it used. If the test fails, the CLI stays at the limited level and Delphi says what to do. The cost is some tokens, spent without a question, about once a week for each CLI. (decided, not built) A Copilot Builder needs no recorded test (CARR-78), so this rule does not stop one. [review:g4-d26, review:g4-d02]

**CARR-15. The input budget itself is owned elsewhere.** The per-carrier limit (`max_prompt_bytes`), the task at both ends of the prompt, the truncation check and the rule for who was heard are in the Councils and Panels book. This chapter only requires that a carrier meets them. [132/0#2, 132/4#6]

**CARR-16. The family is the served model's.** Planning reads the endpoint's family. Counting reads the family of the model the carrier said it served, resolved through the family table. `unknown` never counts toward `require_families` or diversity. [132/2#11, 132/9#4]

**CARR-17. A model's words never raise trust.** A model's text cannot mark itself as structured, choose a family or count as heard. [132/9#3]

**CARR-18. Codex and Copilot output starts untrusted.** Every Codex span and every Copilot span starts at taint level L0, with the cause recorded, for example `copilot harness`. The reason is that the CLI's own tools are not gated by Delphi. The one way up is CARR-36. This taint level is a different scale from the tool levels of section 6, which have names of their own. [047/0#3, 051/7#5, 132/2#6, review:g4-c19]

## 4. The conformance probe

**CARR-19. There is one probe.** `delphi endpoints test --probe [<endpoint>] [--rows C3,C4,...]` checks every allowed harness endpoint against the contract. It is built. The operator runs it; after a CLI update Delphi runs the small test itself (CARR-14). No carrier gets a probe of its own. [132/1#3, 132/1.1#2, 132/4.1#2, review:g4-f21, review:g4-d26]

**CARR-20. The version comes first.** The probe reads `<cli> --version` for every carrier and refuses to reuse a record from another version. [132/4.1#3]

**CARR-21. The cost is shown before anything runs.** The probe prints the calls it will make and their estimated cost in the carrier's own unit: input tokens for every carrier, plus premium requests for Copilot from the catalog's multiplier. As a scale, a four-step ladder costs about 56 premium requests on `gemini-3.8-flash` at 14 each, and about 1.3 on `claude-haiku-4.5`. When the operator typed the command, it then runs. When one of Delphi's agents starts it, it refuses or asks for the operator's yes for that run (decided, not built). The standing consent for foreign seats does not stand in for that yes, because the probe is not a foreign seat. [132/4.1#4, review:g4-d07]

**CARR-22. The order of rows.** The probe runs, in this order, and stops a row at its first failure: [132/4.1#5]

1. C2, the bare call.
2. C5, the served model, from the events.
3. C3, the size ladder. The Copilot ladder is 200, 400, 600 and 800 KB. [132/10#13]
4. C4, one schema answer, native or fallback, including one reply that the carrier is asked to fence.
5. C6, at the configured tool level. At the toolless level the stream must report zero tools. At the read-tools level it needs one allowed read, one refused write and one refused native tool, each seen in Delphi's bridge log.

**CARR-23. The probe reads the assistant's reply only, never the whole stream.** Copilot echoes the user's prompt in its own events (`user.message`). An early check searched the whole stream for the expected token, found it in the echo and passed when nothing had been proven. [132/3#10, 132/4#6]

**CARR-24. What the probe writes.** `local/carrier-conformance.json` holds one record per endpoint, model and CLI version. Each row is `met`, `not_met` or `unmeasured`, with counts and the measured ceiling, never prompt text. A result is valid for 14 days and only for the version that was tested. The older `agy` gate record has the same limit. That file, `local/agy-gate.json`, becomes the `agy` C6 row and stays readable for one release. [132/4.1#6, review:g4-f24]

**CARR-25. What the operator sees.** `delphi doctor` prints one line per endpoint: version, rows met, budget and where it came from, tool level, and "unprobed version" when the CLI has moved. [132/4.1#7]

**CARR-26. Quota and cost rows use fixtures.** C7 and C8 are proven by captured output in tests. A probe never spends tokens to reach a quota limit. [132/4.1#8, 132/9#6]

**CARR-27. Order of proof: Copilot, then agy, then Codex.** Copilot works today and carries three families. `agy` follows, because its budget rule changed and it must be probed again afterwards. Codex waits for its account or an API key. No Codex step that needs a live run may block a Copilot step. [132/1#3, 132/1#6, 132/4.1#9, 132/7#2]

## 5. Structured answers

Some work needs an answer in a fixed JSON shape. `claude`, `agy` and `codex` have a flag for that. Copilot does not.

**CARR-28. The fallback for a carrier with no schema flag.** It applies to Copilot, and to any carrier whose C4 row is `not_met`. It is built. [132/1#5, 132/6.1#2, review:g4-f21]

1. The prompt asks for one JSON object that matches the schema and nothing else. [132/6.1#3]
2. Delphi looks for a candidate by fixed rules: the whole reply if it parses; else the content of exactly one fenced block, marked `json` or bare; else the single top-level `{...}` span when there is exactly one. Two candidates, or none, is "not found". Nothing is guessed. [132/6.1#4]
3. The candidate goes through the same validator as a native result. If it is valid it becomes the `structured` answer, exactly like a native one. [132/6.1#5]
4. If it is invalid or not found, the same span gets one retry with this fixed message: "Your answer was not one JSON object matching the schema: <the validator's first error path, no reply text>. Reply with only that object." A second failure is `AnswerNotFound`, with the counts. [132/6.1#6]

**CARR-29. One retry in total per seat.** The retry for an empty finish, the retry after a cut-off complaint and the retry for invalid JSON share one allowance. Whichever cause comes first uses it. The operator may still choose one per cause (OD-3, section 15). [132/6.1#8, 132/14#4]

**CARR-30. The Council critique keeps its line format.** A Council Round 2 critique is not refused on Copilot. No schema flag is passed. The prompt asks for lines (`RECOMMENDATION`, `FINDING P0 ...`, `CONCUR`, `ROUND 2 COMPLETE`), and the strict reader `critique_read` parses them. A reply it cannot read stays unreadable and escalates, so the rule fails closed. The JSON fallback replaces only the refusal that other schema-bound spans used to get. The reason for that refusal was that nothing validated a JSON answer there, not that a plain reply is unsafe. [051/9#2, 132/6.1#7]

**CARR-31. A toolless seat is told so.** Its harness note says not to call `finish`, `run_command` or any other tool. No tool grant changes. [051/9#2]

**CARR-32. The fallback is off for agy.** The same function could serve an `agy` seat whose native `--json-schema` result is missing, but only if the operator wants that. [132/6.1#9]

## 6. Tool levels

**CARR-33. A seat may have no tools or only some.** Two levels are defined for a seat on another carrier: **toolless** and **read-tools**. They share no name with the trust levels (L0 to L5), because one name with two meanings in a safety rule invites mistakes. Stored records may keep the old codes, `L0` for toolless and `L1` for read-tools, until they are changed (the new names are decided, not built). No step adds a write tool, a shell, a Builder path or `--allow-all-tools` to these reader levels. A `codex -c` key outside the allow-list needs a probe and a ratified change. [132/6.2#2, 132/9#2, review:g4-c19]

**CARR-34. Toolless: no tools.** A Copilot or Codex reader with no transport for Delphi's tools gets no bridge. The prompt then names no Delphi tool, the sentence "Do not call tools" is true, and the receipt's `tools_offered` is empty. Prompt, note and receipt must agree, because a reader was once told about tools it never received. [132/6.2#3, 132/2#13]

**CARR-35. Read-tools: read-only Delphi tools behind a gate.** This level is unproven until its C6 row is met on the installed version. For Copilot: [132/6.2#4]

- The bridge's MCP configuration is passed with `--additional-mcp-config`.
- The tools offered are exactly the reading set for Council seats. `--available-tools` lists only those, by their Copilot names (`<server>-<tool>`), so no native tool (view, grep, glob, shell, write) is offered.
- `--deny-tool` names every native write and shell tool as a second wall. Deny beats allow.
- `--allow-tool 'delphi(<tool>)'` is passed only for the reading set.
- Every call still reaches Delphi's own bridge, which checks the list at call time. A call outside the set is denied there even if the CLI let it through.
- The receipt's tools come from the stream's own tool list. A Copilot receipt is no longer treated as tool-less by default.

**CARR-36. When a read-tools seat is trusted.** Its output stays untrusted until the probe's C6 row is `met` on the installed version. It is then trusted until the seat reads something from outside. This is the rule `agy` follows. [132/6.2#4, 132/9#2]

**CARR-37. Codex read-tools may not be possible.** (approved, not built) It would need a `-c mcp_servers.<name>...` override, which Delphi refuses because any other key could widen authority. `codex exec` also has no flag to allow or deny a single tool. Work starts with a probe for a gate that can deny: the `app-server` requests `item/tool/call` and `mcpServer/elicitation/request`. If none exists, the work stops with a recorded "not feasible". [132/6.2#5, 132/7#7]

## 7. Claude (`claude`)

Claude is the fullest carrier: it has a schema flag, a permission channel and a bridge. The findings below were made on version 2.1.312.

**CARR-38. Options in use.** `-p`, `--input-format stream-json`, `--output-format stream-json`, `--verbose`, `--permission-prompt-tool stdio`, `--setting-sources ""`, `--no-session-persistence`, `--resume`, `--fork-session`, `--strict-mcp-config`, `--mcp-config`, `--model`, `--append-system-prompt`, `--tools`, `--effort`, `--max-budget-usd`, `--json-schema`, `--fallback-model`, `--settings`, `--include-partial-messages`, `--agents`, `--add-dir` and `--permission-mode` (`auto`, `manual`). Four more are in use only in special launches: `--safe-mode`, `--permission-prompts none` and `--disable-slash-commands` in a single call (see "The turn loop, context and single-turn calls"), and `--disallowedTools` there and in a launch that holds an operator authorization, which also passes `--disable-slash-commands`. Their use in an ordinary span is still planned or not applicable, as below. [046/3.1#3, review:g4-f22]

**CARR-39. Two hidden options in use.** `--max-turns` and `--permission-prompt-tool` are not in `--help` but are accepted, while a made-up flag fails with `unknown option`. The manifest marks both `hidden:`. Every Delphi span depends on `--permission-prompt-tool`. Whether `--max-turns` still ends a span that uses tools with `error_max_turns` has not been shown. [046/3.1#4, 046/10#5, 046/10#7]

**CARR-40. Planned options that narrow.** They can only cause more denials, never fewer, and a Builder keeps Delphi's rules. [046/8#3]

| Option | Use | Source |
| --- | --- | --- |
| `--permission-mode plan` | read-only roles (reviewer, red team), in place of "no tools" | [046/3.1#5] |
| `--permission-mode acceptEdits` | a Builder whose cards were already granted | [046/3.1#5] |
| `--permission-mode dontAsk` | headless runs | [046/3.1#5] |
| `--permission-prompts none` | a span with no bridge (`bridge = false`) denies whatever would prompt, instead of hanging on a request nobody can answer | [046/3.1#6] |
| `--allowedTools`, `--disallowedTools` | narrowing only: a profile may name tools it denies, for example `Bash(rm *)`, never tools beyond the span's own `Tools` | [046/3.1#7] |
| `--restricted` | removes tools that run code and WebFetch, keeps file tools in the working directories, ignores user and project settings. It is accepted and a span with no tools answers normally; its effect on a span with tools must be tested first, because it is new | [046/3.1#8, 046/10#6] |
| `--no-chrome` | always passed, so that no span reaches a browser extension | [046/3.1#21] |

**CARR-41. Planned options for sessions, cost and diagnosis.**

| Option | Use | Source |
| --- | --- | --- |
| `--session-id <uuid>` | Delphi picks the id, so a retry can `--resume` it without waiting for the init event | [046/3.1#12] |
| `-n`, `--name` | the span label (`role/mission`) in `claude agents` and the transcript picker | [046/3.1#13] |
| `--exclude-dynamic-system-prompt-sections` | moves working directory, environment and git status out of the system prompt, so that spans of different workspaces share a prompt cache; measured before it is on by default | [046/3.1#10] |
| `--system-prompt-snapshot` | with `on`, a resumed span keeps its old prompt even if Delphi's has changed; Delphi sets `off` for resumed spans if a probe confirms this | [046/3.1#11] |
| `--debug`, `--debug-file` | under `DELPHI_LOG=debug`, the CLI's debug log goes to a file in the job's log directory and into `delphi debug bundle` | [046/3.1#14] |
| `--include-hook-events` | Delphi logs the hook lifecycle lines | [046/3.1#15] |
| `--forward-subagent-text` | text from the CLI's own subagents, tagged by `parent_tool_use_id`, appears in the agents pane | [046/3.1#16] |
| `--autocompact <auto\|tokens>` | `[harness.claude] autocompact`; helps a long Builder span; changes cost, not authority | [046/3.1#19] |
| `--agent` | picks one of the CLI's own agents from `--agents` | [046/3.1#26] |
| `--betas` | ratified block only, and only in API-key mode, because the CLI says so | [046/3.1#18] |

**CARR-42. Options refused.**

| Option | Reason | Source |
| --- | --- | --- |
| `bypassPermissions`, `--dangerously-skip-permissions`, `--allow-dangerously-skip-permissions` | always refused: they skip every permission check | [046/3.1#5] |
| `--bare` | ignores the subscription login | [046/3.1#22] |
| `--plugin-url` | fetches code from a URL | [046/3.1#20] |
| `--chrome`, `--ide`, `--desktop` | they reach outside the span: a browser extension, an IDE or the desktop app | [046/3.1#21, review:g4-f26] |
| `-c`/`--continue`, `--from-pr`, `-r` with no id, `--teleport` | they pick a session by directory or picker, which depends on global state | [046/3.1#24] |
| `-w`/`--worktree`, `--tmux` | Delphi owns worktrees | [046/3.1#25] |
| `--bg`/`--background`, `--cloud`, `--environment`, `--remote-control`, `--remote-control-session-name-prefix` | they hand the work to the vendor or leave a session running outside the daemon | [046/3.1#27] |

**CARR-43. Options that do not apply to a span.** `--system-prompt` replaces the CLI's default prompt and the safety text in it, so Delphi appends instead. Delphi already keeps the turn it sent, so `--replay-user-messages` adds nothing. For a span, `--safe-mode` adds nothing to `--setting-sources ""` with `--strict-mcp-config`. `--brief`, `--prompt-suggestions`, `--ax-screen-reader`, `--verbose` (config) and `--file` are interactive or cloud-file features. [046/3.1#9, 046/3.1#17, 046/3.1#22, 046/3.1#23]

**CARR-44. Commands Delphi may read.** All but `auth status` are planned.

| Command | Use | Source |
| --- | --- | --- |
| `auth status [--json]` | in use: `delphi doctor` reads login state and method (`loggedIn`, `authMethod`, `apiProvider`) | [046/3.2#3] |
| `doctor` | summarised in the doctor report: installed version against the pinned minimum, and settings files that fail validation | [046/3.2#5] |
| `auto-mode config`, `auto-mode defaults` | shown by `delphi capabilities`. Delphi's default Claude posture is `--permission-mode auto`, so the CLI's classifier rules decide what Delphi never sees | [046/3.2#6] |
| `mcp list`, `mcp get <name>` | the connector inventory behind `claudeai_connectors` and `connector_reads`, shown by `delphi capabilities` | [046/3.2#7] |
| `plugin list [--json]`, `details`, `validate`, `marketplace list` | `bundle validate --claude` can run `claude plugin validate` on an export as a second opinion | [046/3.2#10] |
| `agents --json` | lets `delphi doctor` warn about CLI sessions the operator left running | [046/3.2#13] |

**CARR-45. Commands left to the operator.** `auth login`, `auth logout`, `setup-token`; `auto-mode reset`; `mcp add`, `add-json`, `add-from-claude-desktop`, `remove`, `login`, `logout`, `reset-project-choices`; `plugin install`, `uninstall`, `enable`, `disable`, `update`, `prune`, `configure`; `marketplace add`, `remove`, `update`; and `install`, `update`, `purge`. When the login is gone, `delphi doctor` prints the exact command to type. Delphi reads the CLI's version and compares it with the last version a probe passed on. [046/3.2#4, 046/3.2#6, 046/3.2#8, 046/3.2#12, 046/3.2#15]

**CARR-46. A long-lived token.** `setup-token` prints a long-lived token. The operator may store it as `keychain:` and use it as a credential source. [046/3.2#4]

**CARR-47. Commands refused or not applicable.** Refused for spans: `auto-mode critique`, because it calls a model; `agents`, `attach`, `logs`, `stop`, `rm` and `respawn`, because they manage the vendor's background sessions; and `ultrareview`, because it is billed, hosted by the vendor and, by the CLI's own terms, started by the user. Not applicable: `mcp serve` (Delphi serves its own tools over `__mcp-bridge`), `plugin init`, `eval`, `test` and `tag`, `import` (the operator's own migration; Delphi's is `delphi bundle import`), and `gateway` (an enterprise gateway is already `path = "gateway-native"`). [046/3.2#6, 046/3.2#9, 046/3.2#11, 046/3.2#13, 046/3.2#14, 046/3.2#16, 046/3.2#17]

**CARR-48. The control channel.** Delphi handles `mcp_status` and `can_use_tool`. Other control requests (interrupt, set permission mode, set model, MCP reconfigure, file rewind) are not confirmed and must be probed. Two are worth building if they exist: *interrupt*, which stops a span at the turn boundary instead of killing the process group and so costs less and keeps the transcript, and *set model*, which allows failover without a restart. (approved, not built) [046/3.3#2]

**CARR-49. Bundle skills load through `--plugin-dir`.** (approved, not built) A span loads the skills of every added, hash-verified bundle its role may use, with no opt-in. Only skills and agents travel. `hooks/` and `bin/` are never included, so no code is added that runs. The bundle is already hashed and given a trust tier, and its skills stay data, not instructions. [046/3.1#20, 046/8#2, 046/9#5, 046/7#7]

## 8. Antigravity (`agy`)

**CARR-50. Options in use.** `--input-format`, `--output-format`, `--print=`, `--disable-slash-commands`, `--model`, `--mode`, `--effort`, `--json-schema`, `--print-timeout`, `--conversation`, `--add-dir` and `--sandbox`. [046/4.1#3]

**CARR-51. Options planned.**

| Option | Use | Source |
| --- | --- | --- |
| `--project <id\|name>`, `--new-project` | each workspace gets its own project, so that its conversations never mix with the operator's own `agy` use and `delphi sessions` can list them. A probe must first show whether a headless span creates the project, and where it lives | [046/4.1#4] |
| `--log-file` | the counterpart of Claude's `--debug-file` | [046/4.1#5] |
| `--agent` | picks an `agy agent` by role | [046/4.1#6] |

**CARR-52. Options refused or not applicable.** `--dangerously-skip-permissions` is always refused. `--remote-control` is refused, because it leaves a session outside the daemon. `-c`/`--continue` is refused, because it picks a session by directory. `-i`/`--prompt-interactive` is interactive, and `--prompt` is only another name for `--print`. [046/4.1#7, 046/4.1#8, 046/4.1#9]

**CARR-53. Commands.**

| Command | Disposition | Source |
| --- | --- | --- |
| `models` | read-only, planned, high value: `delphi endpoints test` and `delphi capabilities` read the list, so a seat is not routed to a model the account no longer lists. It runs headless and prints one `id<TAB>label` per line. It shows what the account lists, not what is out of quota | [046/4.2#3, 046/10#9] |
| `agent`, `agents` | read-only, planned: what `--agent` can select | [046/4.2#4] |
| `mcp list`; `plugin list --json`, `plugin validate --json` | read-only, planned | [046/4.2#5, 046/4.2#6] |
| `changelog` | read-only: read when the version moves | [046/4.2#7] |
| `mcp add`, `remove`, `enable`, `disable`; `plugin install`, `uninstall`, `enable`, `disable`, `import`, `link`; `update`, `install` | operator-only. Delphi's own bridge plugin is written into the span's working directory, not installed | [046/4.2#5, 046/4.2#6, 046/4.2#8] |
| `remote-control` / `mic-serve` | refused / not applicable | [046/4.2#9] |

## 9. Codex (`codex`)

Codex runs on a ChatGPT login or a `CODEX_API_KEY`. The findings below were made on `codex-cli 0.165.0`. There are two ways to drive it, and only one can carry approvals.

**CARR-54. A Codex seat is a reader.** A Codex Builder is refused. It stays refused until the file-change approval and a `workspace-write` run limited to its worktree have been probed and a conformance record exists. [047/0#3, 047/4#3, 047/5.1#9, 132/1.1#3]

**CARR-55. The two transports.**

| Transport | What it does | Use | Source |
| --- | --- | --- | --- |
| `codex exec --json` | one prompt in, JSON events out. It can report but cannot ask: a tool run adds only `command_execution` items, and a blocked write is refused by the operating system with no question to the client | reader seats, as built | [047/2.1#3, 047/5.1#3] |
| `codex app-server --stdio` | JSON-RPC in both directions, one object per line, with no `jsonrpc` field. It carries approvals and reports the model | the approval bridge. Built read-only, off by default (`Opts.app_server`), unproven. Its documentation says it may change without notice | [047/2.1#4, 047/5.1#5, 047/5.1#10, 047/6#3] |

`codex mcp-server` has been removed; the app server replaces it. [047/2.1#5]

**CARR-56. How a reader is launched.** `codex exec --json --ephemeral --ignore-user-config --skip-git-repo-check --sandbox read-only --model <m> --config features.shell_tool=false`, with `--output-schema <file>` when a schema is asked for and the prompt on stdin. [132/2#5]

- **No shell, because the read-only sandbox does not limit reads.** A span read a file outside its working directory, and neither transport has a setting for a read root. With the shell tool off, the model has no way to run commands, and the span also uses about half the input tokens. [047/5.1#4]
- `--ignore-user-config` is always passed, as the counterpart of Claude's `--setting-sources ""`. [047/2.2#13]
- `--ephemeral` is the default session mode. [047/2.2#10]
- The schema goes to a file in the span's scratch directory, because Codex takes a path and not text. [047/2.2#4]
- `--skip-git-repo-check` is used only for spans in Delphi's scratch directory. [047/2.2#12]
- The prompt goes on stdin (`-`), never in an argument. [047/2.2#20, 051/6.1#14]
- `-C`/`--cd` is not passed: the process is started in the span's working directory instead. [047/2.2#21, review:g4-f22]

**CARR-57. What the stream says.** `exec` emits `thread.started {thread_id}`, `turn.started`, `item.completed` with an `agent_message` (the text is the JSON that fits the schema, when one was given), and `turn.completed` with input, cached input, cache write, output and reasoning token counts. Progress text goes to stderr. `parse_codex_line` reads these. `-o`/`--output-last-message` does not apply, because the final message arrives as a JSON event. [047/2.2#3, 047/2.2#5, 047/5#9, review:g4-f22]

**CARR-58. `-c` keys come from a short list.** `model_reasoning_effort`, `model_reasoning_summary` and `web_search` are allowed, and Delphi itself sets `features.shell_tool=false`. So far only `model_reasoning_effort` and `features.shell_tool=false` are passed. Anything else is refused, because a config string could widen authority. [047/2.2#15, 047/5.1#4, review:g4-f22]

**CARR-59. API-key mode.** `CODEX_API_KEY` goes only into the child's environment. It is redacted, has a spend ceiling and never falls back to the login. `OPENAI_API_KEY` must not be set as well, because the documentation warns about code run from a repository. Either the ChatGPT login or a key may back the seat. [047/2.2#23, 047/4#4]

**CARR-60. Other options.**

| Option | Disposition | Source |
| --- | --- | --- |
| `--sandbox` | `read-only` for a reader; `workspace-write` for a Builder in its worktree only once CARR-4 holds; `danger-full-access` refused | [047/2.2#6] |
| `-a`/`--ask-for-approval` | planned with the app server. `exec` denies rather than asks. Version 0.165.0 accepts only `on-request` and `never` | [047/2.2#7, 047/5#4] |
| `--add-dir` | planned: only for a span with tools, from the ratified block | [047/2.2#9] |
| `exec resume <id>`, `exec fork <id>` | planned, by id only. `--last` and `--all` are refused, because they depend on the directory | [047/2.2#11] |
| `--search` (live web search) | ratified opt-in, off by default; results are untrusted | [047/2.2#17, 047/4#5] |
| `--image` | planned, off by default | [047/2.2#18] |
| `--no-daemon` | planned: Codex shares a background server across sessions, and a Delphi span must not attach to the operator's | [047/5#6] |
| `--color` | not applicable | [047/2.2#21] |

**CARR-61. Options refused.**

| Option | Reason | Source |
| --- | --- | --- |
| `--dangerously-bypass-approvals-and-sandbox` | always refused; `--full-auto` no longer exists upstream | [047/2.2#8] |
| `--approve-for-me` | sends approvals to the CLI's own automatic reviewer | [047/5#3] |
| `--ignore-rules` | skips the user's execpolicy, a safety layer | [047/2.2#14] |
| `--profile` | reads the operator's config | [047/2.2#16] |
| `--oss` | the local-model route; Delphi has `family = "local"` | [047/2.2#16] |
| `--worktree` | Delphi owns worktrees | [047/2.2#19] |
| `exec-server --remote` | refused with the other remote forms (CARR-5) | [047/2.2#22] |
| `--cyber-access-program` | an experimental access program | [047/5#7] |
| `--enable`, `--disable` | flip a feature flag, which could turn on something Delphi has not classified | [review:g4-f22, review:g4-f26] |

**CARR-62. Commands.**

| Command | Disposition | Source |
| --- | --- | --- |
| `login status` (exit 0 when credentials exist), `doctor` | read-only, for `delphi doctor` | [047/2.3#3, 047/2.3#5] |
| `debug models [--bundled]` | read-only: the account's model catalog as JSON, for finding tiers | [047/2.3#6, 047/5#8] |
| `debug prompt-input` | read-only: shows what the model sees, useful to prove that Delphi's governance text arrives | [047/2.3#7, 047/5#8] |
| `mcp list`, `mcp get`, `plugin list`, `plugin marketplace list` (`--json`) | read-only | [047/2.3#8] |
| `app-server generate-json-schema` | read-only: records the protocol, so that drift shows | [047/5#5] |
| `login`, `logout`, `update`, `mcp add/login/logout`, `plugin add/remove`, `marketplace add/upgrade/remove`, `features enable/disable` | operator-only | [047/2.3#4, 047/2.3#8, 047/2.3#13] |
| `review` (`--uncommitted`, `--base`, `--commit`) | planned: a cheap read-only review lane for the reviewer role | [047/2.3#9] |
| `execpolicy check` | not applicable to spans; a candidate for `delphi lint` of a team's rules | [047/2.3#10] |
| `features list` | read-only: the feature flags and their state | [review:g4-f22] |
| `sandbox`, `completion` | not applicable: Delphi has its own sandbox | [047/2.3#11, 047/2.3#13] |
| interactive `resume` and `fork` | refused: they manage the vendor's sessions; the `exec` forms are planned instead (CARR-60) | [047/2.3#14, review:g4-f22] |
| `agents`, `queue`, `app`, `remote-control`, `cloud`, `apply`, `archive`, `unarchive`, `delete` | refused: vendor cloud or vendor session management | [047/2.3#12] |

**CARR-63. The approval bridge over `app-server`.** The client is `CodexAppServer` in `harness.rs`. [047/5.1#5, 047/5.1#10]

1. The handshake is `initialize {clientInfo:{name,version}}`, the `initialized` notification, `thread/start {cwd, model, approvalPolicy, sandbox:"read-only", ephemeral:true}`, then `turn/start {threadId, input:[{type:"text",text}], effort}`.
2. A command that needs approval arrives as the server request `item/commandExecution/requestApproval`. It maps to `Bash`, and a file change maps to `Edit`, so that the existing `harness_decide` judges it. The file-change mapping comes from the documented shape and has not been captured. [047/5.1#9, 047/5.1#10]
3. Delphi answers with `accept` or `decline` only. `acceptForSession` and `acceptWithExecpolicyAmendment` are never sent, because they grant later commands without asking. [047/5.1#6]
4. Every server request other than the two approvals gets a JSON-RPC error, never a grant. [047/5.1#10]
5. The thread is always `read-only`, and `json_schema` is refused on this transport, because `workspace-write`, `writableRoots` and `outputSchema` have not been probed. [047/5.1#10]
6. Only stdio is used. The websocket options and the `daemon` and `proxy` commands are not. [047/5#5]

**CARR-64. Approval policy matters.** In one probe under `sandbox: "read-only"` with `on-request`, the model declined without asking, and only `untrusted` exercised the bridge. In another probe, `on-request` with `read-only` did produce the request. One of three accepted commands left no file, and the cause was never found. A test must therefore check the item's `status` and the file itself, never "an answer was sent". [047/5.1#5, 051/6.5#7]

**CARR-125. A new test comes before any Codex Builder.** Because the two probes of CARR-64 disagree, a new test fixes which approval setting to use and what happens when a request is not answered. Until then an unanswered card means no, as everywhere in Delphi: the charter treats silence as a refusal. (approved, not built) [review:g4-c20]

**CARR-65. What the notifications give.** Item start and completion, message deltas, `thread/tokenUsage/updated` (total and last turn), `account/rateLimits/updated` (percent used and reset time), `turn/completed`, and `thread/status/changed` with `waitingOnApproval`. The Codex meter is therefore live without polling. [047/5.1#7, 051/6.5#7]

**CARR-66. A Codex `exec` seat has family `unknown`.** `exec` reports no model, so the plan says "family not counted". If the live probe finds a model field in the events, Delphi reads it. If not, the recommendation is to run readers over `app-server`, which reports the model at `thread/start`. [132/2#10, 132/7#5]

**CARR-67. What still waits for a live Codex run.** (approved, not built) The size ladder at 100, 200 and 400 KB, reading only the `agent_message` item; a schema call through `--output-schema` as a Delphi seat, on a Council Round 1 shape and a red-team findings shape, with the fallback of section 5 if it does not validate; the served model; and the live proofs. [132/7#4, 132/7#6, 132/7#8]

## 10. Copilot (`copilot`)

One GitHub login reaches models from several vendors. That makes Copilot the way to seat a third family, and it creates a risk: a seat could be answered by another vendor's model without anyone noticing.

### 10.1 Launch

**CARR-68. How a print-mode reader is launched.** The form is below, with the prompt on stdin, closed after the one turn: [051/2.1#2, 051/7#3]

```
copilot --output-format json --model <id> --no-custom-instructions --disable-builtin-mcps
  --no-auto-update --disable-client-telemetry --no-ask-user --no-experimental --no-bash-env
  --sync-session=off --log-dir <scratch> --available-tools <list> [--reasoning-effort e]
```

- **No `-p`.** Prompts stay out of `ps`, and `-p -` sends a literal `-`. [051/2.2#3, 051/6.4#4]
- **An explicit model, never `auto`** or an Auto tier, because the family would not be known. [051/2.2#5, 051/4#6]
- **No custom instructions.** Delphi supplies the governance text, and the checkout's `AGENTS.md` must not be a second voice. [051/2.2#13]
- **No built-in MCP servers.** The built-in `github-mcp-server` reaches GitHub's cloud. [051/2.2#14]
- **Quiet.** A span must not change the binary, report to the vendor on Delphi's behalf, or stall on a question nobody can answer. [051/2.2#15]
- **No `BASH_ENV`.** `--bash-env` is refused, because it would load the operator's script into the span's shell. [051/6.3#2]
- **No text that begins with `/`.** A span's text must never begin with one: it goes to the model as text. An interactive command such as `/usage` sent this way spent a request and ran a tool. [051/6.3#3, 051/6.1#4]

**CARR-69. The seat has its own home.** `COPILOT_HOME` is always a scratch directory (`<task scratch>/.copilot-home`). `--log-dir` moves only the logs; without a scratch home, prompts and tool output pile up in `~/.copilot/session-state`. The login still works, because it lives in the operating system's keychain. The directory is per task, so retries share it. Delphi deletes it once the task and all its retries have ended and the log has what it needs; if Delphi crashed, it removes leftovers at the next start (decided, not built). The reason is that private prompts and tool output must not pile up in a second place; the cost is that no raw files remain for debugging an old task. [review:g4-d27] On a machine with no keychain, where the token sits in `~/.copilot/config.json`, a scratch home is signed out. That case is not probed; a planned doctor check reports it. [051/2.2#30, 051/2.2#17, 051/6.4#9, 051/7#3, 051/7#10]

**CARR-70. No trust by environment.** Delphi never sets `COPILOT_ALLOW_ALL`. That variable also trusts the working directory and loads its skills, plugins, MCP servers and hooks, including hooks that run shell commands. `COPILOT_*`, `GH_TOKEN` and `GITHUB_TOKEN` are removed from the child's environment, because an inherited token takes precedence over the stored login and would silently switch the seat to another account. `CODEX_API_KEY` does not reach the child either. [051/1#5, 051/2.2#5, 051/7#3]

**CARR-71. Token mode.** The stored login comes first. If the operator configures a token, it becomes `COPILOT_GITHUB_TOKEN` in the child only: a fine-grained token with "Copilot Requests". Classic `ghp_` tokens are not supported. The token is redacted, never printed and never falls back to the stored login. The mode is off unless configured. [051/2.2#29, 051/4#7, 051/7#3]

**CARR-72. Configuration.** `[harness.copilot]` accepts `effort` and `env_allow`. `json_schema` and `session = "persist"` are rejected with a notice. The endpoint uses `harness = "copilot"`, and its `family` is the model vendor's. Usage is billed to the provider `github-copilot`. [051/7#6, 051/7#7]

### 10.2 The model that answered

**CARR-73. A wrong model is an error.** If the model the stream reports differs from the one asked for, the result is the error `model_mismatch`. The span records the model that was reported, never the one that was asked for. A failed model call or a non-zero exit is an error result too. [051/1#2, 051/7#6]

**CARR-74. What the parser reads.** `CopilotParser` turns the JSON stream into Delphi's events. [051/7#6]

| Event | Carries | Source |
| --- | --- | --- |
| `session.tools_updated` | the model in use | [051/2.1#4] |
| `assistant.message_delta` | streaming text (transient) | [051/2.1#5] |
| `assistant.message` | text, `toolRequests[]`, `model`, `providerId`; the last non-empty one is the answer | [051/2.1#6] |
| `tool.execution_start`, `tool.execution_complete` | the tool, its arguments, and the result or error | [051/6.4#5] |
| `session.usage_checkpoint` | `totalPremiumRequests`, `totalNanoAiu`, token details, metrics per model | [051/2.1#7] |
| `model.call_final_result` | the outcome of each call | [051/2.1#8] |
| `result` (last line) | `sessionId`, `exitCode`, `usage.premiumRequests`, `codeChanges` | [051/2.1#9] |

`--usage-output-file` writes the final usage as JSON and is a planned cross-check of the stream. [051/2.1#10, 051/2.2#20]

### 10.3 Tools and permissions

**CARR-75. The tool list is never empty.** An empty `--available-tools` value narrows nothing: all 21 tools stay on offer, which is the unsafe default. A seat with no tools therefore gets a name that matches nothing, `delphi-no-tools`, which yields zero tools. Delphi checks that the tool count in the stream equals what it asked for. The standard read set for a print-mode seat is `view grep glob`. Narrowing also cuts cost, about five times in one Sonnet measurement, because the fixed prompt carries the tool schemas. [051/2.2#7, 051/6.4#3, 051/6.4#8, 051/6.1#12, 051/7#4]

**CARR-76. Headless Copilot already fails closed.** With no allow flags, a headless run reads inside its working directory and denies other reads and writes with a clean error. It does not hang. So `--allow-all-tools` is not needed and is refused. The known hole is the temporary directory (CARR-80). [051/2.2#9, 051/6.4#6]

**CARR-77. Allow and deny rules.** `--deny-tool` beats any allow. `--allow-tool` is used for the reading set of a read-tools seat, and otherwise only for a ratified Builder in its worktree. It can name one exact path, `'write(<path>)'`, as a pre-approved floor. MCP tools are offered as `<server>-<tool>`, and `--available-tools` must use that name: a wrong name gives a seat with no tools and no error. [051/2.2#8, 051/6.4#6, 051/6.5#5, 051/6.5#8]

### 10.4 Seats over the Agent Client Protocol

`copilot --acp` speaks the Agent Client Protocol (ACP), a documented open protocol, on stdio. It can ask Delphi before a write, so it is the transport for a Copilot Builder. [051/6.4#10, 051/2.2#26]

**CARR-78. Delphi answers each request.** A write arrives as `session/request_permission`. Delphi answers from its own approval card with `allow_once` or a reject. It never offers or sends `allow_always`, which presumably widens later calls in the session. A rejected request ends the agent's turn. A Copilot seat may be a Builder whenever this approval link is on. Unlike `agy`, it needs no recorded test pass for the installed version. This saves a step and gives less proof. [051/4#3, 051/6.4#10, 051/6.5#3, 051/6.5#4, 051/6.5#8, 132/17.1#7, review:g4-d02]

**CARR-79. An explicit tool list on every ACP launch.** `--available-tools` names exactly the tools the role is meant to have: Delphi's bridge tools and, for a Builder, the native edit and create tools that reach Delphi's gate as permission requests. `bash` is never offered. Copilot runs commands it classes as read-only without asking, so a Builder runs commands through Delphi's own sandboxed `run_command`. `sql`, `web_fetch` and the agent and workflow tools are never offered either. Without the list, an ACP seat is offered every native tool. [132/17.1#3, 132/17.1#5, 132/17.2#2]

**CARR-80. No unasked reads outside the seat's places.** A `view` in the system temporary directory ran without any permission request, even with `--disallow-temp-dir`. That switch is still passed, but it is not counted as protection, because it failed this live test. The deny rules do the blocking: each ACP launch passes `--deny-tool` rules for reads of `$TMPDIR`, `/tmp`, `/private/var/folders` and `/private/tmp`, except the seat's own scratch. Delphi's gate also refuses every `kind:"read"` request for a path outside the seat's worktree. The live re-test of 2026-11-21 passed: the deny rules stop reads in the temporary directory. So the fallback, moving the seat's working directory and scratch outside the system temporary directory with `delphi doctor` stating what remains exposed, was not needed. [132/17.1#6, 132/17.2#3, review:g4-c21, review:g4-f23]

**CARR-81. The operator's own Copilot configuration stays out.** The seat's configuration home is inside its scratch, so user-level MCP servers, custom instructions and trusted folders do not load. `--disable-builtin-mcps` alone did not stop the operator's own MCP servers from loading. Delphi's bridge is passed with `--additional-mcp-config` where the role needs it, because servers passed in ACP's `session/new` did not load. [132/17.1#4, 132/17.2#4, 051/6.5#6]

**CARR-82. The watchdog detects reads after the fact.** Every `tool_call` of `kind:"read"` is checked against the seat's places. A read outside them that no permission request preceded stops the seat and is logged. The watchdog sees a read only once it has happened, so it is detection and not prevention; the deny rules of CARR-80 do the blocking. [132/17.2#5, review:g4-c21]

**CARR-83. The recorded version is the server's.** On ACP, Delphi records `agentInfo.version`, not `--version` alone, because the two were seen to differ. `delphi doctor` shows a mismatch. [132/17.1#2, 132/17.2#6]

**CARR-84. Copilot review seats stay tool-less.** Confining ACP seats gives them no read tools. [132/17.3#4]

### 10.5 Other options and commands

**CARR-85. Refused options.**

| Option | Reason | Source |
| --- | --- | --- |
| `--allow-all`, `--yolo`, `--allow-all-paths`, `--allow-all-urls` | always refused: they grant everything | [051/2.2#10] |
| `--assisted-approval` | a probabilistic judge answers approvals; it says itself that it "is not a security boundary" | [051/2.2#12] |
| `--autopilot`, `--fleet` | the CLI would run its own sub-agents and spend requests unseen; orchestration is Delphi's | [051/2.2#22] |
| `--enable-memory`, `--sync-session` (other than `=off`), `--share`, `--share-gist`, `memories` | shared memory is Xenia's; `--share-gist` publishes a transcript to GitHub | [051/2.2#23, 051/2.3#6] |
| `--connect`, `--host-environment`, `--host-compute-id`, `--host-ahp`, `app` | the vendor's cloud or a remote session is not a seat | [051/2.2#25] |
| `COPILOT_PROVIDER_*` (bring your own key) | bypasses the account and the ledger; Delphi has its own `openai` and `local` families for endpoints | [051/2.2#28] |
| `--continue`, bare `--resume`, resume by name | depend on the directory or the operator | [051/2.2#18] |
| `--extension-sdk-path`, `--dynamic-retrieval`, `--experimental` | they load other code or keep a choice in the operator's own settings | [051/2.2#27, 051/6.3#2, review:g4-f26] |
| `--enable-mcp-server`, `--mcp-github-auth`, `--allow-all-mcp-server-instructions` and the options that add GitHub MCP tools | they widen what reaches GitHub's cloud or the system prompt | [051/2.2#14, review:g4-f26] |

`--disable-mcp-server` does not apply, because the built-in servers are disabled as a whole. `--prefer-version` is refused or does not apply. `--plugin-dir` is planned as a way to load bundle skills and needs a probe first; hooks and `bin` would never be included. [051/2.2#14, 051/2.2#27, review:g4-f22]

**CARR-86. Planned options.**

| Option | Use | Source |
| --- | --- | --- |
| `--context long_context` | off by default, because it may cost more | [051/2.2#6] |
| `--deny-url` | always passed once a seat has a URL tool; none has one today | [051/2.2#11, review:g4-f22] |
| `--add-dir`, `--allow-url` | only from a ratified block | [051/2.2#11] |
| `--secret-env-vars` | names of any variable Delphi puts in the child's environment | [051/2.2#16] |
| `--session-id <uuid>`, `--resume <id>` | Delphi chooses the id and resumes by id only | [051/2.2#18] |
| `--max-ai-credits <n>` (minimum 30) | a backstop only: it is a soft cap, checked after each response, for one session. The real ceiling is Delphi's own ledger | [051/2.2#19, 051/2.4#2] |
| `--attachment` | vision, off by default | [051/2.2#21] |
| `--plan` | a planning lane, if a probe shows it cannot write | [051/2.2#22] |

`--trust-folder` was not needed in any probe. Display options do not apply. Options that a launch does not pass are recorded as planned or not applicable, not as `used`. [051/2.2#4, 051/2.2#24, 051/7#8]

**CARR-87. Commands.** `version` is read. `help`, `completion` and `sandbox` do not apply. Of `instruction` and `lsp`, only the `list` form is run. `login`, `init`, `update`, `config` and `sessions` are operator-only. So are the forms of `plugin`, `mcp` and `skill` that write; their `list` forms are read-only. `workflow` is refused, because it is the CLI's own orchestration. There is no `login status`: Delphi does not spend a call to check, because a minimal call is not free. [051/2.3#3, 051/2.3#4, 051/2.3#5, review:g4-f22]

**CARR-88. Copilot in `delphi capabilities` and `delphi doctor`.** `delphi capabilities` shows the version, whether a login exists (from the config file's name only, never a token), and its MCP servers if they can be listed without a model call. The catalog appears there only if reading it is free. `delphi doctor` shows, per Copilot endpoint, the family, the models found or missing, the cost class, and the quota line when it is opted in. The Copilot meter and the Codex rate-limit reading in `capabilities` are planned. [132/6.3#2, 132/10#21]

### 10.6 Endpoints, catalog and cost

**CARR-89. One endpoint per family.** Each Copilot endpoint names only one vendor's models. An endpoint that mixes vendors fails the config check, with a sentence naming the model and the family. Planning reads the endpoint's family, so a mixed one would mislead it. [132/1#4, 132/5.1#2, 132/11#7]

**CARR-90. Setup offers one endpoint per family.** `delphi setup` asks once, then offers an endpoint for each family whose models the account's catalog lists, with that vendor's models. Its question says that a Copilot seat can read and, with its approval link on, also build (the corrected words are decided, not built). It writes config only on the operator's answers and never changes an existing endpoint. [132/6.5#2, review:g4-d02]

**CARR-91. The catalog is read, not remembered.** There is no catalog command, and an unknown `--model` only fails with an error. `--acp`'s `session/new`, with no prompt, returns the account's models, each with a multiplier. Delphi reads it at most once per daemon start and CLI version, and caches it with a time limit in `local/`, never in config. If `session/new` turns out to cost a premium request, only `delphi doctor` and the probe read it, never a span. A configured model missing from the catalog makes that tier unusable. `doctor` and the plan say so, and the model is never silently swapped. [051/6.1#13, 051/6.4#7, 132/5.2#3, 132/5.2#4, 132/9#5]

**CARR-92. Cost class.** Each model is `low` (under 1x), `standard` (1x) or `premium` (over 1x). These are the vendor's labels, read and not computed, and they change without notice. The plan shows class and multiplier beside the token estimate, and says before anything runs when a `premium` model would be seated. Delphi never moves a seat to a cheaper model by itself: the multiplier informs the operator's choice of `models`. The operator's cost-class ceiling is in "Choosing a model, and failing over". [132/5.2#5, 132/5.3#2, 132/13#11]

**CARR-93. Two units, one ledger.** The event log is the ledger: each span's `harness.cost` carries `premium_requests` and `nano_aiu`, and there is no other store. Nano-AIU is the ledger's unit, because the account bills by it. Premium requests are shown because the operator's plan screen shows them. [051/2.4#3, 051/6.4#8, 051/8#2, 132/6.4#4]

- Fractions of a request are kept as whole thousandths, so they are exact: 0.33 in, 0.33 out. [132/6.4#2, review:g4-f25]
- Both the checkpoint's total and the final `result.usage.premiumRequests` are read. If they differ, the final one is kept and the difference is noted in the error log. [132/6.4#3]
- Council and Panel plans show premium requests beside tokens. The standing consent stays in tokens. [132/6.4#4]

**CARR-94. Few, large, read-mostly spans.** Every Copilot span carries a large fixed prompt, about 23,000 tokens with all tools offered. If requests are the unit, a one-line verdict costs as much as a long review. [051/1#3]

## 11. OpenAI-style APIs

These are API paths, not CLIs. Two dialects exist: chat completions, which gateways and Ollama also speak, and the Responses API.

**CARR-95. Chat completions.** `POST {base}/v1/chat/completions` is in use, streamed, with `messages`, `max_tokens`, `temperature`, function `tools`, `stream_options.include_usage` and Bearer authentication. The assembler handles text, reasoning text, split tool calls, `finish_reason` and cached and reasoning token counts. It is labelled degraded and serves `gateway-compat`, including a local Ollama. [046/5#2, 046/5#5]

**CARR-96. The Responses API.** (approved, not built) `POST /v1/responses` is the default for `family = "openai"` on a real OpenAI key. Chat completions stays for gateways and Ollama. It is labelled non-degraded, because reasoning items can be replayed, which the compat path cannot do. By default Delphi sends `store = false` and replays encrypted reasoning, never `previous_response_id`, so that conversation state stays in Delphi. [046/5#20, 046/7#9, 046/9#3]

**CARR-97. Safety on both dialects.** No reasoning crosses a family, nothing is stored on the vendor's side, and results from a hosted tool are untrusted. [046/8#5]

**CARR-98. Planned features of chat completions.** Compat gateways differ, so features are declared per endpoint. [046/7#8]

| Feature | Rule | Source |
| --- | --- | --- |
| `response_format: {type: json_schema, strict}` | the API counterpart of `--json-schema`; a switch per endpoint | [046/5#6] |
| `reasoning_effort` | the neutral `effort`: `low`, `medium`, `high`, and newer levels where the endpoint lists them | [046/5#7] |
| `token_param` | `"max_tokens"` (default) or `"max_completion_tokens"`: older gateways reject the new name and reasoning models reject the old one | [046/5#8] |
| `tool_choice`, `parallel_tool_calls` | `required` where a role must call a tool; `false` for Builder tool sets. `stop`, `seed` and `top_p` only if a role asks | [046/5#9] |
| `developer` role | replaces the system message for endpoints that declare it | [046/5#10] |
| Strict function schemas | only for endpoints that declare support | [046/5#11] |
| `prompt_cache_key` | the cost lever for the prompt cache | [046/5#12] |
| `OpenAI-Organization`, `OpenAI-Project` | ratified endpoint keys | [046/5#13] |
| `refusal`, `content_filter` | shown as a refusal, never retried as a transport error | [046/5#14] |
| Images | for roles that attach screenshots; off by default | [046/5#15] |
| `store` | `false` always. `service_tier`, `user` and `safety_identifier` only if an endpoint needs them | [046/5#16] |
| `GET /v1/models` | endpoint discovery | [046/5#17] |
| Rate-limit headers, error `type` and `code` | feed the spend and rate gates and failover | [046/5#18] |
| Azure OpenAI | `compat_flavor = "azure"` on the endpoint, with the `api-key` header | [046/5#19] |

**CARR-99. Hosted tools.** `web_search` is planned, ratified and off by default. Its results are untrusted and never raise trust. `file_search`, `code_interpreter`, `computer_use`, remote `mcp` and `image_generation` are refused: they act in a store or sandbox outside Delphi's, or bring an outside server into the loop. Remote `mcp` would let a vendor call tools Delphi never saw. Background mode, response retrieval and the conversations API are refused, because the vendor holds the state. [046/5#21, 046/5#22, 046/5#23, 046/8#2]

**CARR-100. Embeddings and batch.** (approved as optional, not built) A remote embedder needs an embedder id and a spot check, because vectors shipped in a bundle are used only if they match the installed embedder. Batch runs need a file upload, so they pass the same rule as any content that leaves the machine: the operator's card. [046/5#24, 046/5#25]

**CARR-101. Not applicable.** Moderation, realtime, audio, image generation, fine-tuning, Assistants, vector stores and the evals API. Delphi has its own knowledge index and evaluation harness. Codex models over an API use the Responses dialect; the Codex CLI is section 9. [046/5#26, 046/5#27, 046/5#28]

**CARR-102. Unproven against a live endpoint.** Neither dialect has run against a real OpenAI key. The planned work ships marked that way until someone runs it. The feature list was written from knowledge and is to be replaced by a dated snapshot of the API reference. [046/5#3, 046/7#11, 046/11#3]

## 12. Spreading seats across families

**CARR-103. Use every family that is usable.** With three or more usable families, each seat that shares a family with another seat moves to a usable family that no seat holds. This continues until all seats differ or no family is left. The red-team seat moves first, then the strategist, and the architect last and only if it is not the author. The earlier rules still come first: critics stay off the author's family, and there are at least two families. The result is deterministic, never lowers a tier, and notes every move in the plan. [132/5.4#3]

**CARR-104. The switch.** `[seats] spread = "all" | "two"`. The default is `"all"`; `"two"` keeps two-family Councils. It lives in a ratified block, so only the operator changes it. [132/5.4#4, 132/9#5]

**CARR-105. Two endpoints for one family.** Delphi takes the endpoint whose input budget holds the prompt with no cut. On a tie it takes the one with the higher tested ceiling, then the order in the operator's settings. The receipt records which was used. No carrier is a fixed favourite, for Gemini or any other family, because the settings order already lets the operator express one. [132/5.4#5, 132/5.5#2, review:g4-c18]

**CARR-106. Panels follow the same rule.** N foreign seats go to N different usable families when that many exist. [132/5.4#6]

**CARR-107. A vendor outside the family table is `unknown`.** Its models never count toward diversity. Seating such a vendor as its own family needs an entry in the table and the operator's decision. Kimi and Microsoft's MAI models have entries, so each counts as a family of its own. [132/1.1#6, 132/2#11, 132/8#7, 132/14#6, review:g4-c17]

**CARR-108. Copilot has no fixed place in the failover order.** Operators have different plans and can change them, so no provider is ranked last by design. A seat's place comes from headroom, reset time and what the meter reports. [051/4#5, 051/1#3]

## 13. Reading quota, and running out

How quota is used in routing and shown across Delphi is in "Quota meters and session spend". This section says how these carriers are read.

**CARR-109. One reading, every field optional.** The quota probe returns `{used_fraction?, remaining?, unit?, resets_at?, plan, reached?}`. A missing field means unknown, not empty. A seat that reports nothing stays eligible in the operator's configured order and is not demoted. The probe is run by `delphi doctor` and the router, never inside a span. [051/6.1#10, 051/6.2#2, 051/6.2#4, 051/8#3, 051/8#4]

**CARR-110. Plan names are shown, never branched on.** Behaviour follows the numbers. A plan that is not reported is `unknown`. A seat on an organisation's plan is labelled as one in `delphi doctor`, because what that organisation allows is for its operator to judge. [051/4#9, 051/6.2#3, 051/8#3]

**CARR-111. The two meters are different kinds.**

| | Codex | Copilot | Source |
| --- | --- | --- | --- |
| How it is read | `codex app-server --stdio`, `account/rateLimits/read`; no model call; killed at a timeout; not the operator's shared daemon | Delphi's own ledger from the stream. The server's snapshot (`gh api /copilot_internal/user`) only with `[harness.copilot] quota_source = "gh"` | [051/6.1#4, 051/6.2#2, 051/8#3, 051/8#4] |
| Shape | percent of a window, its length and its reset time | an absolute pool, percent remaining, whether overage is allowed, a reset date | [051/6.1#5] |
| Limits | whole percent of a total that is not disclosed | the server's count lagged behind real calls | [051/6.1#6, 051/6.1#11] |
| Per span | tokens only | premium requests, nano-AIU, token details | [051/6.1#8] |

**CARR-112. The Copilot server reading is opt-in and only reconciles.** It uses a second credential (the operator's `gh` login) and an undocumented endpoint that may change, so it is off by default and read-only. Because the server's count lagged, Delphi's own ledger is the live number and the server reading is never a gate by itself. [051/6.1#11, 051/6.2#2, 051/8#4]

**CARR-113. Codex exhaustion.** The text "You've hit your usage limit ... try again at Nov 27th, 2026 2:49 AM." is classified as exhaustion, and `try again at <Month> <day>th, <year> <h:mm> AM|PM` is read as the reset time. The text names no zone, so it is read as the machine's local time, which is a guess, and the doctor line says so. A text without a date still counts as exhaustion, with no reset time. The run emits `model.exhausted`, the pool marks the endpoint, and failover applies. `delphi doctor` prints "codex: out of quota until <time>". On the app server, `rateLimitReachedType` names the cause. [051/6.1#7, 132/7#3, 132/11#17, 132/13#8]

**CARR-114. Copilot exhaustion is not captured yet.** Until the real text is captured, exhaustion is detected by a non-zero `result.exitCode` plus the quota probe, and labelled unproven. The text is never invented, and the limit is not forced just to see it, because that would burn an organisation's pool for one string. [051/2.4#5, 051/6.2#5, 051/6.3#4]

**CARR-115. A pool that bills past its end is not exhausted.** Whether to go on into overage is the operator's call. [051/8#3]

**CARR-116. Copilot's share is shown, and limited only in unattended runs.** (decided, not built) Delphi does not block Copilot work the operator starts. It shows the share of the allowance the work is expected to use. An unattended run stops at 20% of the current window unless the operator sets another share. The share is taken from the headroom the vendor's meter reports, or from a count where the vendor reports counts. The reason: unattended use stays limited, and the caps on seats from other model families are unchanged. [051/2.4#4, 051/4#4, 051/8#5, review:g4-d16]

## 14. Noticing that a CLI has changed

The CLIs ship weekly, so any list of flags goes stale within a month. Delphi detects this instead of relying on memory. [046/1#6]

**CARR-117. The manifest is the source.** `crates/delphi-engine/coverage/claude.cov`, `agy.cov`, `codex.cov` and `copilot.cov` hold one row per flag, command or feature, with `disposition`, `slice` and `reason`. An `openai.cov` joins them when the API work starts. A `group` row covers everything beneath a command. The files are embedded in the binary, and `docs/reference/harness-coverage.md` is generated from them with `delphi docs coverage`. The tables in this chapter are for reading; the manifest decides. [046/6#3, 046/10#2, 047/5#2, 051/0#4, 051/6.3#2]

**CARR-118. A help snapshot is checked in.** `crates/delphi-engine/coverage/snapshots/<cli>.help` has the version on its first line. Tests fail when: [046/6#4, 046/10#2]

- the snapshot shows a flag or command that no row covers;
- a row names something the snapshot no longer shows;
- `harness.rs` passes a flag that no manifest calls `used`;
- a `used` row names a flag that `harness.rs` does not pass.

**CARR-119. How to refresh it.** After upgrading a CLI, run `cargo test -p delphi-engine --lib coverage::tests::refresh_snapshots -- --ignored`, then classify what is new. [046/10#2]

**CARR-120. `delphi doctor` is the drift alarm.** It runs the installed CLI's `--help`, with no model call, and reports what neither the snapshot nor the manifest knows, for example "claude 2.1.320 has `--foo`; Delphi has no disposition for it". [046/6#5]

## 15. What is not settled or not proven

**CARR-121. Endpoints are the operator's to ratify.** Delphi changes no config by itself. `[[endpoints]]` and `[access]` are Red tier. The proposed set is `copilot-claude`, `copilot-openai`, `copilot-gemini` and `codex-sub` beside `claude-sub` and `agy-sub`, each with `path = "harness"`, `credential = "harness-login"` and `cost_model = "subscription"`: [132/1#7, 132/1.1#5, 132/8#2, 132/8#3]

| Endpoint | Family | `fast` | `workhorse` | `frontier` |
| --- | --- | --- | --- | --- |
| `codex-sub` | `openai` | `gpt-6-luna` | `gpt-6-luna` | `gpt-6-luna` |
| `copilot-claude` | `claude` | `claude-haiku-4.5` | `claude-sonnet-5.5` | `claude-opus-5.5` |
| `copilot-openai` | `openai` | `gpt-6-luna` | `gpt-6-luna` | `gpt-6.1-terra` |
| `copilot-gemini` | `gemini` | `gemini-4-argon` | `gemini-4-argon` | `gemini-4-argon` |

`copilot-claude` adds no family. It is a second path to Claude and may be left out. [132/8#5]

**CARR-122. Open decisions.** Each has a recommendation, not a ruling.

| Question | Recommendation | Source |
| --- | --- | --- |
| Which Gemini model on Copilot | `gemini-4-argon` (listed 1x), probed first; the measured `gemini-3.8-flash` costs 14 premium requests a call | [132/14#3] |
| One retry in total, or one per cause | one in total | [132/14#4] |
| JSON fallback for `agy` | off, unless its native results are seen missing | [132/14#5] |
| A cap on premium requests | none; show them | [132/14#7] |
| How to learn the Codex model | `app-server` readers, if `exec` reports none | [132/14#8] |
| A `delphi review --ultra` wrapper | no; the operator types `claude ultrareview` | [046/3.2#17, 046/9#6] |
| Build embeddings and batch | defer until there is a measured need | [046/9#7] |

**CARR-123. What has been measured on input size.** Every number is one run. Nothing above 400 KB was tried on Copilot. [132/13#2]

| Carrier and model | Result | Source |
| --- | --- | --- |
| Copilot, `claude-haiku-4.5` | whole prompt arrived at 100, 200 and 400 KB; 0.33 premium requests a call | [132/3#4] |
| Copilot, `gpt-6-luna` | arrived at 200 KB; 1 a call | [132/3#5] |
| Copilot, `gemini-3.8-flash` | arrived at 200 KB; 14 a call | [132/3#6] |
| `agy`, Gemini Flash | about 255 KB sent, 69,110 bytes cut from the end | [132/3#9] |
| Codex | nothing measured; the account was out of quota | [132/3#8, 132/13#3] |

**CARR-124. Known limits.**

- One usage field read `tokenCount: 0` for Gemini calls through Copilot. If Delphi's own input count is zero there too, the truncation check would trip. Not checked. [132/3#12, 132/13#9]
- Copilot tells the model that its session is not sandboxed. That is Copilot's text, not a measurement. The scratch home and the tool list are what bound a seat. [132/13#10]
- The same model may behave differently through Copilot, which has its own system prompt, tools and routing. Whether Codex models do Delphi's tasks as well as others is also open. The experiments decide such questions, not this chapter. [047/6#4, 051/5#4]
- What a plan allows is not known: Codex gives a percentage of an undisclosed total. [051/5#3]
- Still unprobed: Claude's `--disable-slash-commands` with a first turn that starts with `/`; an unanswered Codex approval; ACP cancel in mid-turn. [046/10#10, 047/5.1#8, 051/6.3#4]
- A seat that was heard is not thereby right. [132/13#12]

## Acceptance checks

| Check | Proves | Source |
| --- | --- | --- |
| The coverage tests pass in all four directions, and `delphi docs coverage` regenerates without drift | CARR-1, CARR-117, CARR-118 | [046/6#4, 046/10#2] |
| A fake CLI with a newer `--help` and `--version` gives the drift line and the "unprobed version" line | CARR-14, CARR-120 | [132/11#19] |
| A record for another CLI version is ignored; the seat uses the default budget and the toolless level | CARR-14, CARR-20 | [132/11#13] |
| With fake CLIs, the version is read for every carrier, the cost line comes before any call, a probe the operator typed runs with no second question, one an agent starts refuses or asks (decided, not built), and the record holds no prompt or reply text | CARR-9, CARR-10, CARR-20, CARR-21, CARR-24 | [132/11#12, review:g4-d07] |
| A fake that echoes the prompt in `user.message` and replies wrongly is `not_met` on C3 | CARR-23 | [132/11#12] |
| The harness-endpoint error text lists `copilot`; setup with a fake catalog offers one endpoint per family and never a mixed one; the manifest header names the installed version | CARR-13, CARR-90, CARR-117 | [132/11#2] |
| `delphi capabilities` lists `copilot` with version and login presence, and no token | CARR-88 | [132/11#3] |
| A Copilot reader with `bridge = true` and no transport: no bridge starts, the prompt has no `mcp__delphi__` name, "Do not call tools" is the only tool sentence, and `tools_offered` is empty. The same for Codex | CARR-34 | [132/11#4] |
| The Copilot launch never holds an allow-all flag or `-p`, the tool list is never empty, the home is scratch, and the token is only in the environment and never in the log | CARR-68, CARR-69, CARR-71, CARR-75, CARR-76 | [051/7#9] |
| A stream that names another vendor's model gives `model_mismatch`; a Codex `exec` receipt counts as `unknown` | CARR-16, CARR-66, CARR-73 | [132/9#4] |
| A total of 0.33 gives 0.33 in `harness.cost`; whole numbers are unchanged | CARR-93 | [132/11#5] |
| A fake `session/new` is cached with its version; a missing model makes its tier unusable with a doctor line; 14x shows `premium` in the plan | CARR-91, CARR-92 | [132/11#6] |
| A Copilot endpoint with `family = "gemini"` and a `claude-*` model fails the config check with a sentence naming both | CARR-89 | [132/11#7] |
| With three usable families and all roles mapped to `claude`, the plan seats three families, red-team moved first, critics off the author's family; with `spread = "two"` it seats as before | CARR-103, CARR-104 | [132/11#8] |
| A prompt over `agy`'s budget and under Copilot's runs on `copilot-gemini`, and the receipt says so; under both budgets, the higher tested ceiling decides, then config order | CARR-105 | [132/11#9, review:g4-c18] |
| Extractor: bare JSON, one `json` fence, one bare fence, and prose around one object are accepted; two fences, two objects, none, and invalid JSON are not. A valid answer sets `structured` as a native one does | CARR-17, CARR-28 | [132/9#3, 132/11#10] |
| One retry with the fixed message and no reply text; a second failure is `AnswerNotFound`; a seat that used its retry on an empty finish gets no other | CARR-28, CARR-29 | [132/11#11] |
| A Copilot read-tools launch passes the bridge config, only the reading set, the denies and the matching allows; a fake that calls `delphi-write_file` is denied at the bridge; receipt tools come from the stream | CARR-33, CARR-35 | [132/11#14] |
| Without a `met` C6 row the read-tools seat is untrusted; with it, trusted until it reads outside | CARR-36 | [132/11#15] |
| The ACP launch has a tool list without `bash` and the deny rules; the config home is the scratch; a scripted unasked read outside the seat's places stops the seat | CARR-79, CARR-80, CARR-81, CARR-82 | [132/17.3#2] |
| Live, at most 3 premium requests: a `view` in the temporary directory and one under `$HOME`, both outside the working directory; `bash` and the operator's `delphi-*` tools not offered. The result is recorded. Passed on 2026-11-21: the deny rules stopped the temporary read | CARR-79, CARR-80, CARR-81 | [132/17.3#3, review:g4-f23] |
| The captured Codex text gives exhaustion with a reset at Nov 27, 2026 02:49 local and emits `model.exhausted`; a text without a date still classifies | CARR-113 | [132/11#17] |
| A Codex receipt carries a served model and family `openai` when a source exists; otherwise the plan says "family not counted" | CARR-66 | [132/11#18] |
| The Codex app-server test checks the item's `status` and the file, not that an answer was sent | CARR-63, CARR-64 | [051/6.5#7] |
| Live proofs, run by the operator: a Copilot seat on each of two families in one Council, one Panel seat, one red-team pass, one `ask_family`; the same for Codex later. Each records served model, family, who was heard and cost. The check is that it ran and was recorded, not that the result was good | CARR-8, CARR-9 | [132/10#14, 132/11#16] |
| A Copilot seat with its approval link on takes building work with no test record for the installed version; with the link off it does not | CARR-78 | [review:g4-d02] |
| After a fake CLI update the small test runs once at the next use or when idle and its tokens are reported; until it passes, the default budget and the toolless level apply; a failure says what to do (decided, not built) | CARR-14 | [review:g4-d26] |
| A probe record older than 14 days is not used | CARR-24 | [review:g4-f24] |
| The Copilot home exists during a retry, is gone after the last one, and a leftover from a crash is removed at the next start (decided, not built) | CARR-69 | [review:g4-d27] |
| Copilot work the operator starts over 20% of the window shows its share and runs; an unattended run stops there, or at the share the operator set (decided, not built) | CARR-116 | [review:g4-d16] |
| A Kimi model and an MAI model each resolve to a family of their own | CARR-107 | [review:g4-c17] |
