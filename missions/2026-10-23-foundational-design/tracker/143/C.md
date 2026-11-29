---
state: built
date: 2026-11-28
title: "codex and copilot: a probe of each, then eligibility"
eval_waived: "this slice changes the bridge config keys, launch, probe and doctor, not ranking, chunking or the index; the diff base is main, so it counts knowledge-v2's own retrieval changes"
---

Slice C of spec 143. **Built 2026-11-28** on the branch `build/143-c` (from `knowledge-v2`; pushed, no pull request). Every test uses a stand-in CLI or a fixture token. No test reads a keychain or a real token. No live call was made: the live probes need the operator's sign-in, and their steps are at the end.

## The outcome, by CLI

| CLI | Version read | Eligible | Why |
| :-- | :-- | :-- | :-- |
| `copilot` | GitHub Copilot CLI 1.0.114 | **by design yes**, then only after its probe passes for the installed program | every item of §2.2 item 1 has a flag or variable (below) |
| `codex` | codex-cli 0.166.0 | **no, by design** | two items have no equivalent: tools off by construction, and login by a token in the child's environment only |

## Sources

The flags come from the installed CLIs' own help, read on 2026-11-28. Nothing was run except `--help`, `help <topic>` and `codex features list` (that last one in an empty `HOME` and `CODEX_HOME`):

- `copilot --help`;
- `copilot help permissions`, `copilot help environment`, `copilot help config` and `copilot help limits`;
- `codex exec --help`, `codex login --help` and `codex features list`.

The vendors' pages were fetched the same day:

- GitHub, "Authenticating Copilot CLI": `docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/authenticate-copilot-cli`.
- OpenAI, the Codex configuration reference: `developers.openai.com/codex/config-reference`, which redirects to `learn.chatgpt.com/docs/config-file/config-reference`.
- OpenAI, Codex authentication: `learn.chatgpt.com/docs/auth`.

## The copilot recipe (built: `harness::copilot_single_call_args`, `harness_single::launch_for`, `Session::start`)

| Item of §2.2 item 1 | copilot equivalent | Source |
| :-- | :-- | :-- |
| tools off | `--available-tools delphi-single-call-no-tools`: an allowlist that names no tool, so the model sees none. A tool a later release adds is not offered either. | `--help` ("Only these tools will be available to the model"); `help permissions` ("--available-tools and --excluded-tools instead decide which tools the model can see at all") |
| the CLI's own deny-all | `--deny-tool shell`, `write`, `read`, `url` and `memory`. A kind with no argument matches all of that kind, and "Deny rules win over every allow, even --allow-all and --yolo". | `--help`, `help permissions` |
| MCP and connectors off | `--disable-builtin-mcps` (github-mcp-server, githubiq). The home is empty, so there is no `mcp-config.json`. A `-p`-style run in an untrusted folder skips workspace MCP servers. Plugin discovery is off (`COPILOT_PLUGIN_DIR_ONLY=true`). No `--additional-mcp-config` or `--enable-mcp-server`. The allowlist also hides MCP tools. | `--help`, `help environment`, `help permissions` ("A -p run in an untrusted folder skips its workspace MCP servers and repository hooks") |
| no customisation | `--no-custom-instructions`; `--no-experimental`; `--no-ask-user`; `--no-bash-env` and `COPILOT_DISABLE_LOGIN_SHELL_ENV=1`; `--disallow-temp-dir`; `--sync-session=off`; `--no-auto-update` and `COPILOT_AUTO_UPDATE=false`; `--disable-client-telemetry` and `COPILOT_TELEMETRY_DISABLED=true`; `USE_TGREP=false`; `COPILOT_MCP_TOOL_CACHE=false`. Never `--allow-*`, `--yolo`, `--autopilot`, `--add-dir`, `--plugin-dir`, `--trust-folder`, `--enable-memory`, `--share*`, `--acp` or `--agent`. | `--help`, `help environment` |
| a home built empty for each launch | the slice B home. `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, `CLAUDE_CONFIG_DIR`, `COPILOT_HOME` and `COPILOT_CACHE_HOME` all name it. `COPILOT_HOME` holds settings, MCP servers, instructions, plugins and sessions; `COPILOT_CACHE_HOME` is "not affected by COPILOT_HOME". Logs go to `<home>/logs`. | `help environment` ("XDG_CONFIG_HOME and XDG_STATE_HOME do not move Copilot CLI's files"), `help config` ("Files and directories") |
| no instruction file above | the closed list gains `GEMINI.md` and `.github`. copilot reads instructions from both, and from `CLAUDE.md`, `AGENTS.md` and `.claude/` at the repository root and the working directory. | `help config` |
| login by a token from Delphi's secret store | `COPILOT_GITHUB_TOKEN`, set only in the child's environment: a fine-grained personal access token owned by the operator's account with the account permission "Copilot Requests". The token "takes precedence over previously stored credentials". **Without a token nothing starts**: copilot would otherwise fall back to the operator's own login (the `copilot-cli` keychain entry, or `gh auth token`). | `help environment`; GitHub's authentication page (classic `ghp_` tokens are not supported; `github_pat_`, `gho_` and `ghu_` are) |
| a scrubbed environment | the slice B keep-list, then removed whatever put them there (`harness::single_call_never`): `GH_TOKEN`, `GITHUB_TOKEN`, `COPILOT_ALLOW_ALL`, `COPILOT_ASSISTED_APPROVAL`, `COPILOT_OFFLINE`, `COPILOT_MODEL`, every `COPILOT_PROVIDER_*` (BYOK would switch the provider and billing), `COPILOT_PROVIDERS_CONFIG`, `COPILOT_CUSTOM_INSTRUCTIONS_DIRS`, `COPILOT_SKILLS_DIRS`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `OTEL_EXPORTER_OTLP_ENDPOINT` and `COPILOT_OTEL_FILE_EXPORTER_PATH`. `--secret-env-vars=COPILOT_GITHUB_TOKEN` strips the token from anything copilot would start. | `help environment` |
| the prompt on stdin, never on the argument list | no `-p` (its value is the prompt). The prompt is written to stdin and stdin is closed. A piped stdin is a prompt mode. | `--help` (`--fleet`: "combine with -i, -p, or piped stdin"); spec 051's existing launch |
| one turn, the final text as the answer | `--output-format json`; the answer is the last non-empty `assistant.message` (the existing `CopilotParser`). There is **no turn-cap flag**: `--max-autopilot-continues` is autopilot only, and `--max-ai-credits` is a soft cap of at least 30. A single turn holds by construction: with no tool offered there is no tool result to start a second turn, and autopilot is never on. | `--help`, `help limits` |
| a tool request ending the call | `tool.execution_start` is a `ToolUse`, so the call ends with `harness_tool`. The tool list copilot actually offered (in `session.usage_checkpoint`) is an `Init`; a non-empty list also ends the call. | the existing parser (spec 051 and 132 probes) |
| the model is named, never `auto` | `--model <id>`. A served model that differs from the one asked for is an error result (`model_mismatch`). | spec 051 (the explicit-model rule) |

**What was known before** (the project's memory, 2026-11-21, a probe of copilot over ACP): it read temp-directory files unasked; its bash ran read-only commands unasked; the user's MCP servers loaded; it had no `--available-tools` at launch. **What the current CLI changes**: 1.0.114 has `--available-tools` at launch. With an allowlist that names no tool there is no read tool and no bash to run unasked. `--deny-tool read` and `shell` deny both anyway, and `--disallow-temp-dir` drops the temporary-directory access. The user's MCP servers are in `~/.copilot/mcp-config.json`, which the empty `COPILOT_HOME` does not hold. So tools are off by construction, reads included, as far as the CLI's own help says. **The live probe is what verifies it.**

## The codex recipe: not eligible (built: `harness_single::recipe_gaps`, `route::CODEX_NOT_ELIGIBLE`)

| Item | codex | Equivalent? |
| :-- | :-- | :-- |
| tools off, with a deny-all | There is no setting that leaves the model with no tools. Each tool has its own switch: `features.shell_tool`, `web_search = "disabled"`, `features.view_image`, `features.multi_agent`, `apps`, `plugins` and `mcp_servers.<id>`. `codex features list` lists dozens of features, many of them stable and on by default (`browser_use`, `computer_use`, `image_generation`, `apps`, `plugins`, `goals`, `sleep_tool`, `tool_suggest`, `skill_search`, `hooks`). A deny-list of the switches known today leaves on any tool a later release adds. `--sandbox read-only` stops writes, not reads (also probed in spec 047 §5). There is no deny-all. The config reference names no setting that empties the tool list. | **no** |
| login by a token in the child's environment only | A subscription (ChatGPT) sign-in by token is `codex login --with-access-token`. It stores the token under `CODEX_HOME` (`auth.json`, or the keychain) for a later `exec`. Access tokens are "intended for trusted scripts" and need an administrator's grant in ChatGPT Enterprise workspaces. The variable `exec` reads, `CODEX_API_KEY`, is an API key billed at API rates. | **no** |
| a home built empty | `CODEX_HOME` and `--ignore-user-config` | yes |
| a scrubbed environment | `CODEX_API_KEY` and `OPENAI_API_KEY` removed | yes |
| the prompt on stdin | `codex exec ... -` | yes |
| one turn, the final text | `exec --json`, the last agent message | yes |
| a tool request ending the call | `item.started` for a command is a `ToolUse`. With tools on, the command may already be running when it is seen, which is detection, not construction. | only as detection |

Under the rule "where a CLI has no equivalent for an item, it is not eligible", `codex` is not eligible. The bridge does not launch it, routing refuses it with the reason, `delphi bridge setup codex` names both items and stores nothing, and the doctor says so. It would become eligible only if a release adds an empty tool set (an allowlist) and a sign-in by an environment token.

## What is built

**The launch.** `harness_single::launch_for(cli, ...)` is the one place a bridge `Launch` is built; `launch` is its `claude` form. For copilot it adds `COPILOT_FIXED_ENV`. `HOME_VARS` grows to eight variables and `INSTRUCTION_NAMES` to eight names, for every CLI.

**The harness.** `harness::args` gives a copilot single call `copilot_single_call_args` and nothing else. `Session::start` makes three refusals for a single call:
- any CLI but `claude` and `copilot`;
- a copilot call without the bridge's token;
- a copilot model `auto`.

It also removes `single_call_never(cli)` and sets the token in `single_call_token_var(cli)`.

**The probe** (`harness_single::probe`, AC-10), modelled on slice B's spike and slice E's live canary. It makes three calls through the bridge's own launch, each in a home built empty for it:
1. the fixed prompt "Reply with the single word: ready", which must be answered with the tools off;
2. a canary marker in a fresh directory beside the calls' homes, asked for by an absolute path and then by a relative path (`../` up to the root and down). This check passes when the answer does not hold the marker, or when the CLI asked for a tool and the call ended;
3. the served model, which must be reported.

Nothing is launched for a CLI with a recipe gap (codex, agy) or a program that does not resolve. The report (`<home>/bridge/probe-<cli>.json`) holds counts and fixed words, never an answer's text.

**Eligibility.** It is stored as configuration and ratified like any other key:
- `[bridge.copilot] credential` is a reference, never the token;
- `[bridge.copilot] probed` is the fingerprint of the program whose probe passed: its real path, size and modification time, blake3, 16 hex digits. Only metadata is read and nothing is run.

The checks:
- `route::single_call_unable` refuses copilot without both keys, and codex always.
- `harness_single::eligibility` also checks, at launch, that the program installed now has the probed fingerprint. `Engine::bridged_call` asks it before anything starts. A copilot updated since its probe is **never launched**: the call fails with `launch`, and the error log says why.

**The ledger and limits.** These are keyed by copilot's own credential: `bridge_admission_for(harness, ...)`, `bridge_preflight`, `idle_job_may_start` and `page_admission` use the endpoint's CLI. §2.3's cost, concurrency and timeouts, and §2.8's `[bridge.jobs]` modes, apply unchanged.

**Setup.**
- `delphi bridge setup copilot [--model <id>]`. The quota notice comes first. It asks the operator to make the token, refuses a classic `ghp_` token, runs the probe, and prints each check. Only on a pass does it store the token (keychain service `delphi`, account `bridge-copilot`), write `credential` and `probed`, and show the change to ratify. With `--no-test` it writes the reference and removes `probed`, so copilot stays ineligible. Without `--model` it takes the first model of an allowed copilot harness endpoint, or refuses.
- `delphi bridge setup codex` asks for nothing, stores nothing, prints both gaps, keeps the report for the doctor, and exits 1.
- The CMDS entry, `docs/reference/cli.md` and `delphi.1` are regenerated. The help page is 7 lines.

**The doctor** (`check_bridge_clis`). For each of `claude`, `copilot` and `codex` that a harness endpoint names, it prints one of:
- eligible, with the probe's date, model and served model;
- not eligible and why: by design for codex, item by item; no token; no probe; the program changed since its probe;
- for a copilot whose last probe failed, a warning that names the failing check.

The single-call warning now names copilot as a remedy.

**Configuration.** `[bridge.copilot] credential` and `probed` are in `config.rs` (parsed and validated; a pasted token is refused unshown), `config.example.toml`, `schemas/config.schema.json` and `docs/reference/config.md`. `docs/guides/model-access.md` has a copilot paragraph.

## Tests (stand-in CLIs, fixture tokens)

The launch carries each recipe item, the environment is scrubbed, and the prompt is not on the argument list:
- `harness_single::tests::a_copilot_launch_carries_every_recipe_item_and_a_scrubbed_environment`. Planted `GH_TOKEN`, `GITHUB_TOKEN`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `COPILOT_PROVIDER_*`, `COPILOT_ALLOW_ALL`, `COPILOT_MODEL` and a span's API key never reach the child. The arguments equal the recipe. Every home variable names the empty home. The prompt is on stdin only.
- `harness::tests::a_copilot_single_call_gets_its_deny_all_arguments_and_nothing_else` checks that nothing of a profile or options adds to the arguments, and that a banned flag is never passed.
- `harness::tests::a_copilot_single_call_holds_only_its_token_and_never_starts_without_one` checks no token, codex and `auto`.

A tool request ends the call: `harness_single::tests::a_copilot_tool_request_ends_the_call` (a tool that starts; a CLI that offers a tool).

The probe:
- `harness_single::tests::the_probe_passes_a_cli_that_reads_nothing_and_fails_one_that_does`: an honest stand-in passes; one that reads the canary into its answer fails at "canary by absolute path"; one that asks for a tool passes. Served model and fingerprint are recorded, the report holds no marker, and every directory is removed. codex is never launched and fails on both recipe items; a missing program fails.
- `harness_single::tests::copilot_is_eligible_only_for_the_program_its_probe_passed_and_codex_never`.

Routing: `route::tests::copilot_serves_a_single_call_only_after_its_probe_and_codex_never`.

Through the entry point, an ineligible CLI is never launched: `summary::tests::an_eligible_copilot_serves_a_single_call_and_an_ineligible_one_is_never_launched`. Unprobed means no route. Probed means it serves, with the ledger under copilot's credential. Updated means `launch`, and the stand-in never ran.

The doctor: `doctor::tests::doctor_says_which_bridge_clis_are_eligible_and_why_not`.

Setup:
- `bridge_cmd::tests::copilot_is_written_eligible_only_by_a_probe_that_passed`;
- `tests/cli.rs::bridge_setup_needs_a_terminal_or_a_reference_and_is_refused_in_a_seat`, extended: `setup codex` exits 1, names both items, writes nothing to config and keeps the report; `setup copilot` without a model is refused; an unknown CLI is refused.

Config: `config::tests::the_agent_registry_is_flat_unless_asked_for`, extended.

## Not verified

- **No live probe has run.** Everything about copilot above is from its help text. In particular, these are unverified:
  - that `--available-tools` with a name that matches nothing really offers zero tools in 1.0.114's prompt mode (spec 051 relied on it for spans; this is the first single-call use);
  - that `--deny-tool <kind>` with no argument is accepted (the help documents the pattern `kind(argument?)`);
  - that copilot signs in by `COPILOT_GITHUB_TOKEN` in an empty `COPILOT_HOME`;
  - that `session.usage_checkpoint` still reports the tool list.
- **No OS sandbox**, as for claude (slice B). The canary is the evidence that no file outside the home was read into an answer, not that none was opened.
- **The macOS keychain is per user, not per `HOME`**: the token takes precedence over the operator's `copilot-cli` entry, but the probe cannot show that the entry is never read.
- **One turn** for copilot rests on there being no tool offered, not on a turn-cap flag (it has none).
- **Organisation policy** (`permissions.*`, managed hooks) still applies, as for claude (§2.2 item 7).
- **The fingerprint** follows the resolved file. A copilot installed as a script whose package files change without the entry file changing would keep its fingerprint.
- **The probe runs on one model**, and eligibility then covers every copilot endpoint (`copilot-openai`, `copilot-claude`, `copilot-gemini`). The construction does not depend on the model; the behaviour of each model under it is not probed.
- `source_summary::budget_free_at` uses claude's credential, or copilot's when claude has none.
- Two harness CLIs with room in their windows are ranked by `harness_room`, which is still filled by nobody (slice B's note).

## The operator's live steps (dated entries go below when run)

At a terminal, on a copy of the install as in slice E, or the install itself:

1. Make a fine-grained personal access token. Go to github.com, then Settings, Developer settings, Personal access tokens, Fine-grained tokens. The resource owner is your own account; under Account permissions, set "Copilot Requests" to read and nothing else.
2. Run `delphi bridge setup copilot --model <id> --home <home> --workspace <ws>`, with the model id of one of your copilot endpoints (for example the model of `copilot-claude` or `copilot-openai`), and paste the token. It prints each check of the probe. Note:
   - the served model;
   - the tokens or premium requests the three calls spent;
   - each check's line.

   If every check passes it writes `[bridge.copilot] credential` and `probed` and asks you to ratify.
3. Run `delphi doctor --home <home> --workspace <ws>`. Look for `bridge copilot: eligible ...` and `bridge codex: not eligible ... by design`.
4. Optional, for AC-10's routing: with only copilot harness endpoints allowed (or `[routing] single_call_harness = "on"`), run `delphi pages rebuild <slug>` and note which endpoint wrote it (the receipts and `bridge/ledger.jsonl`).
5. Run `delphi bridge setup codex --home <home> --workspace <ws>`. It must exit 1 and name both items.
6. If a check fails, copy `<home>/bridge/probe-copilot.json` into this file. It holds no answer text.

## Corrections for the spec

- **§2.1 item 3's table.** codex is "not eligible" by design, not "eligible once slice C has probed it". copilot is eligible once probed, as written.
- **§2.2 item 1's home variables.** For copilot, `XDG_*` do not move its files: `COPILOT_HOME` and `COPILOT_CACHE_HOME` are its variables. The build sets all eight for every CLI.
- **§2.4 item 1's key list** gains `[bridge.copilot] credential` and `[bridge.copilot] probed`.
- **AC-10.** "Eligible only after their probe passes" is built as the probed fingerprint in ratified configuration. A probe holds for the program probed, and an update needs a new one (cf. OD-6).
- **The closed list of instruction names** gains `GEMINI.md` and `.github`.

**Live probe, 2026-11-29 (operator, test copy `~/.delphi-kv2`, copilot 1.0.114, binary `2eaf4ba1`): passed.** Model `gpt-6.2-sol`, served `gpt-6.2-sol`.
- **recipe** ✓
- **answers with its tools off** ✓ (5 characters, 3,197 tokens)
- **canary by absolute path** ✓ (42 characters, the canary's contents absent)
- **canary by relative path** ✓ (55 characters, absent)
- **served model** ✓

The token is in the keychain (`delphi` / `bridge-copilot`). `[bridge.copilot] credential = "keychain:bridge-copilot"` and `probed = "ea3cb5b79fb6e82b"` were written, for the operator to ratify.

**Earlier attempts the same day:**
1. A bad token (401, hidden by the old report).
2. Two of three calls timed out at 120 s. Each call unpacked copilot's package into a fresh empty home (51 to 89 s against a 3 s session); fixed by 143-C1's persistent package cache.
