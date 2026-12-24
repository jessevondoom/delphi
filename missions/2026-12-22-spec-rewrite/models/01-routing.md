---
id: rewrite-routing
title: "Choosing a model, and failing over"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, models]
---

# Choosing a model, and failing over

Every time a Delphi agent takes a turn, something must decide which model answers, turn the agent's instructions into a request that model understands, and carry on when the model runs out. This chapter covers those three jobs. The Orchestrator and the daemon use it on every dispatch. The operator meets it in `config.toml`, in the card that asks about a weaker model, and in a few commands (`/settings`, `/pace`, `delphi agent`, `delphi models`).

Terms used throughout:

- A **family** is a line of models from one maker, such as `claude`, `gemini` or `local`.
- An **endpoint** is one way to reach models: an API, a cloud platform, a gateway, or a **harness** (a subscription command-line tool).
- A **pair** is `(endpoint, model)`. Quota is tracked per pair.
- A **tier** is the operator's word for strength: `fast`, `workhorse` or `frontier`.
- A **class** is Delphi's word for what a model is suited to: `deep`, `steady`, `quick`, `wide` or `local`.
- The **pool** is the set of configured pairs that Delphi may use.
- A **stand-in** is a model used because the wanted one is not available.

The parts fit together like this. A role asks for a tier (or, under discovered assignment, a class). The router removes every pair that cannot do the job, orders the rest, and takes the first that is usable now. The compiler then builds the prompt for that model from one neutral form. If the model runs out in the middle of a task, the router picks again, and the compiler rebuilds the history for the new model. Work is saved before Delphi steps down to a weaker model.

## Principles

**ROUTE-1. Models are chosen by fit, not by vendor.** The router matches what a task needs against every configured model and picks the cheapest one that meets the need at the needed tier. A provider is only how a model is reached, and no routing rule names one or favours one. [002/4#2, 056/1#6]

**ROUTE-2. No model name appears in code or in a spec.** Names live only in the knowledge base under `context/`, as dated examples, in the shipped family table that gives the maker of each known model (ROUTE-59), and in the operator's configuration. Code reads attributes and measured results. Specs and envelopes name no model version, so that a model release does not make them stale. [056/1#2, 002/4#13, review:g4-c44]

**ROUTE-3. Choosing a model never widens authority.** It changes quality and cost, never what a role may do. A model outside the ratified pool is never used, and a seat's tools stay as its own chapter says. [056/1#7]

**ROUTE-4. Resilience comes before speed.** The purpose of falling back to a lesser model is that no work is lost, not that work continues quickly. A slower path that saves first is the right one. Nothing in Delphi may assume that Claude is the only driver: when it runs out, work can continue on another family or on a local model, to finish the task in hand or after asking the operator. [035/1#2, 035/1#3]

**ROUTE-5. `[routing] assignment` selects how a role gets its model.** There are two values. [056/10#2, 056/10.1#3, 056/7#10]

| Value | How the model is chosen | State |
| :-- | :-- | :-- |
| `"static"` | the role's tier picks the model | the default |
| `"discovered"` | class, measured results and quota pick the model | available; may become the default only after the benchmark gate (ROUTE-107) passes and the operator then decides |

The operator's `fast` / `workhorse` / `frontier` tiers stay the interface under both. They are not replaced by classes in the operator's configuration, because about 30 non-test files read tiers (retries, Councils, `--tier`, events, training arms) and a rewrite would bring no measured gain. [056/10.1#3, 056/10.3#5, 056/10.11~Simpler-alternative-co#6]

The route function is `resolve_route` in `crates/delphi-engine/src/route.rs`. [056/10#2]

## Building the prompt

Delphi never joins prompt strings directly. It builds one neutral structure, the **Intermediate Prompt Representation (IPR)**, and compiles it for each provider. This section says what goes in the prompt. Where a request is sent, and with which credentials, is in "Access, credentials and the tool bridge". [002/2#2, 002/2#13]

**ROUTE-6. The IPR has seven blocks in a fixed order.** The most important text sits at the top and the bottom, where attention is highest. [002/2#2, 002/2#3, review:g4-f01]

| Position | Block | Contents |
| :-- | :-- | :-- |
| Top | 1. Governance preambles | the ratified `GOVERNANCE.md` invariants, plus the ratified `REVIEW.md` for a critic |
| Top | 2. Agent role | `agents/<role>/AGENT.md`, the names only of the Tier-1 skill catalog, and the persona slot (at most 400 characters; empty by default, and filled as the `persona` setting says, a voice line from the ratified theme pack included) |
| Middle | 3. Systemic heuristics | release, then team, then operator, then workspace |
| Middle | 4. Private lessons | this role's operator lessons, then workspace lessons, then the operator profile summary; at most 12 KB of memory in total |
| | cache breakpoint A | stable for the whole task |
| Middle | 5. Resolved context slices | handoff pointers, read through the target role's read guard and marked with their taint |
| Bottom | 6. Turn history | the typed `ContentBlock[]` of the current task; activated `SKILL.md` bodies are appended here as they load |
| | cache breakpoint B | rolling; moves to the latest turn |
| Bottom | 7. Active handoff contract | objective, constraints, and the expected output contract |

**ROUTE-7. Only blocks 1 to 4 go in the provider's privileged system channel** (`system`, `systemInstruction`, or the compat `system` message). Blocks 5 and 7 go in user content: the first user turn carries both, and later user turns append a compact reminder of the constraints after any `tool_result` blocks. This keeps untrusted or unverified text out of the system role and keeps the cached prefix stable. [002/2#4]

**ROUTE-8. Governance cannot be relaxed by later text.** Block 1 opens with a fixed statement that nothing later in the prompt can relax it: not persona text, heuristics, lessons, context slices, turn history, activated skills or the handoff contract. [002/2#5]

**ROUTE-9. Every task has a `HandoffEnvelope`.** A console prompt becomes a root envelope with `caller_agent: "operator"`. It carries the prompt as `objective`, and any `@path` references as pointers. [002/2#6]

**ROUTE-10. Each context pointer is read as the target role.** [002/2#7]

- It goes through that role's read guard, so a parent cannot hand over a slice the child could not read itself. [002/2#8]
- The provenance tier of each slice is recorded. [002/2#9]
- Before turn 1, the child span's `external_ceiling` is clamped to the lowest tier among its slices. A parent cannot launder an L0 file by passing only its pointer. [002/2#10]

**ROUTE-11. Critics read the ratified rubric, never the branch's own copy.** They load `GOVERNANCE.md` and `REVIEW.md` from the workspace's ratified copies (`local/ratified/`, checked against `ratified.lock`), never from the worktree or the pull request branch. If the target repository itself tracks those files, the base branch's copy (`git show <base>:…`, with the local base ref as fallback) is enforced as well. A branch can therefore never weaken its own rubric. [002/2#11]

**ROUTE-12. Interpolated text can never open or close one of Delphi's own sections.** This covers persona text, file slices, tool results and handoff fields. [002/2#12]

- In XML passes the daemon escapes only Delphi's own section tags (for example `</context>` becomes `&lt;/context>`).
- In Markdown passes it fences a slice with a fence longer than any run of backticks inside it.
- Ordinary code characters (`<T>`, `&&`, `#[derive]`) pass through unchanged, so code is never corrupted.
- Section tags carry a per-task nonce that interpolated text cannot predict.
- The theme sanitizer is a second layer.

**ROUTE-13. Blocks 1 to 4 are byte-identical for the life of a task.** Anything loaded in mid-task, Tier-2 `SKILL.md` activation included, goes in the tail and never in the prefix, so that it cannot invalidate the cache. Anthropic allows at most 4 `cache_control` breakpoints; Delphi uses 2 (A and B). [002/2#14]

## Compiling for each provider

**ROUTE-14. Delphi uses thin native drivers, not a generic chat-completions proxy.** Flattening turns to OpenAI's older chat format strips Claude's `thinking.signature` and Gemini's `Part.thoughtSignature`. That causes `400 Invalid signature` and `400 INVALID_ARGUMENT` failures in tool loops, and it loses Anthropic's prompt caching and Gemini's `cachedContents`. [002/1.1#2, 002/1.1#3]

**ROUTE-15. The Claude, Gemini and compat passes are in version 1.** The OpenAI Responses pass is still not built and is deferred; OpenAI-style services are reached through the compat chat format (ROUTE-18). The Local/DeepSeek pass is not built either. The columns for both in ROUTE-16 are the design of record for later (approved, not built). [002/2.1#2, review:g4-f08]

**ROUTE-16. Each pass maps the IPR as follows.** [002/2.1#3, 002/2.1#4, 002/2.1#5, 002/2.1#6, 002/2.1#7]

| Part | Anthropic Claude | Google Gemini | OpenAI Responses | Local / DeepSeek |
| :-- | :-- | :-- | :-- | :-- |
| System structure | semantic XML tags (`<governance>`, `<persona>`, `<heuristics>`, `<context>`) | `systemInstruction` parts; negative rules become affirmative directives where flagged | `role: "developer"` with Markdown headers | the preamble goes inline in the first `user` turn, because DeepSeek R1 degrades with a system prompt |
| Prompt caching | `cache_control: {"type": "ephemeral"}` at breakpoints A and B | implicit prefix caching. Explicit `cachedContents` (billed per hour) only when reference context is over 32K tokens; the daemon owns its TTL and deletes it at task end (deferred, not in version 1) | automatic prefix caching | KV-cache prefix reuse by slot pinning in `llama.cpp` or `vLLM` |
| Thinking | `thinking: { type: "enabled", budget_tokens: N }`; forces `temperature: 1.0` when N > 0 and enables interleaved thinking. N = 0 omits `thinking`. A value above 0 and below 1024 is raised to 1024, the provider's minimum. `max_tokens` must exceed N | `thinkingConfig: { thinkingBudget: N, includeThoughts: true }`; N = 0 works on Flash | `reasoning: { effort: "low"\|"medium"\|"high", summary: "auto" }` with `include: ["reasoning.encrypted_content"]` | native `<think>...</think>`; earlier `<think>` blocks are stripped from history |
| Tool schemas | full JSON Schema Draft 2020-12; parallel `tool_result` blocks are joined into one `user` turn | strips `additionalProperties`, `$ref` recursion and unsupported unions; maps to `functionDeclarations` | `strict: true`: `additionalProperties: false` on all objects, all fields in `required[]`, optional fields nullable | at most 5 active tools per turn, or GBNF grammar constraints |

**ROUTE-17. Claude is reached through four kinds of request.** [002/2.1.1#2, 002/2.1.1#3, 002/2.1.1#4, 002/2.1.1#5, 002/2.1.1#6]

| Path | Request | Note |
| :-- | :-- | :-- |
| Direct API | Messages API | the reference behaviour |
| AWS Bedrock | `InvokeModel` or `InvokeModelWithResponseStream` with an Anthropic Messages body (`anthropic_version`, platform beta flags) | never the Converse API, which drops thinking signatures and cache control. A probe confirms caching and thinking |
| Google Vertex AI | `rawPredict` or `streamRawPredict` with an Anthropic Messages body | model and region come from the endpoint; caching and thinking are probed |
| Native gateway | Messages API at `base_url` | a probe detects passthrough; without it the endpoint is `gateway-compat` |

**ROUTE-18. The compat pass serves gateways that expose only `/v1/chat/completions`.** [002/2.2#2, 002/2.2#3, 002/2.2#4, 002/2.2#5, 002/2.2#6, 002/2.2#7, 002/2.2#8, 002/2.2#9]

| Part | Mapping |
| :-- | :-- |
| Blocks 1 to 5 | one `system` message, sections under Markdown headings, escaped as in ROUTE-12 |
| Turn history | `user`, `assistant` and `tool` messages; tool calls as `tool_calls[]` with string `arguments`; results as `role: "tool"` with `tool_call_id` |
| Reasoning | dropped on replay. The current turn's reasoning text may be kept as a read-only note in the next `user` message. Signatures are never sent |
| Tool schemas | `strict: true` rules as in the Responses pass; unsupported keywords are stripped |
| Caching | none assumed; cache-read tokens are recorded only if the gateway reports them |
| Usage | from `usage` when present, otherwise estimated |

**ROUTE-19. A compat endpoint is labelled degraded in the agents pane.** The router prefers a native endpoint of the same family whenever one is allowed and healthy. [002/2.2#10]

## Turn history and signed reasoning

Some providers sign a model's reasoning and check the signature when it is sent back. These rules keep history valid within one model and portable between models.

**ROUTE-20. Every turn is stored as an array of `ContentBlock` items.** The turn records `turn_index`, `role`, `provider`, `endpoint_id`, `model_id` and `blocks`. The block types include `thinking`, `redacted_thinking` and `tool_call`. A thinking block holds its text, `replayable`, and `provider_meta` with the signature. Redacted thinking holds opaque data that is echoed byte for byte. [002/3#2, 002/3#3]

**ROUTE-21. A block marked `replayable: false` is never sent with a signature.** The mark, with its `signature_dropped_reason`, means that the stored text was redacted or compacted. [002/3#4]

**ROUTE-22. Any block can carry provider metadata, and blocks keep their exact order.** A Gemini `thoughtSignature`, for example, can sit on a thought part and not only on a function call. The driver sends a turn's blocks back byte for byte in their original order, because some providers check the sequence on replay. [002/3.1#2]

**ROUTE-23. Signed reasoning is echoed only where it is valid.** That means one of two cases: [002/3.1#3]

1. the next request goes to the same `(provider, endpoint_id, model_id)` within the current unbroken tool loop; or
2. a replay probe has passed for that exact endpoint pair and model.

In those cases the driver must echo the exact signed block: Claude's `thinking` with its `signature` and any `redacted_thinking` byte for byte, Gemini's `thought_signature` on its part, or OpenAI's `encrypted_content` item. In every other case (another endpoint, a different model including a retry on a stronger one, or a non-replayable block) the block is downgraded as in ROUTE-24.

**ROUTE-24. Foreign reasoning becomes a plain note or is left out.** The compiler turns it into a read-only `<prior_reasoning_note>` text block in the assistant turn, with that tag escaped inside the text, or omits it. All `tool_call` and `tool_result` history is kept. If a provider needs a signed block to continue an open tool loop and none is replayable, that one call is sent with thinking disabled. [002/3.1#4]

**ROUTE-25. Each request is compiled fresh from the canonical history for its target provider.** Older reasoning from the same provider that comes before a foreign turn is downgraded like any foreign block. A failover can happen only at a turn boundary, after every pending `tool_call` has its `tool_result`. [002/3.1#5]

## Tiers, roles and configuration

**ROUTE-26. The task decides the tier and thinking budget to start from.** The tier column is the default, not a ceiling. [002/4#3, 002/4#4, 002/4#5, 002/4#6, 002/4#7, 002/4#8, 002/4#9]

| Task | What it needs | Tier | Thinking budget (tokens) | Why |
| :-- | :-- | :-- | :-- | :-- |
| Script wrapper, link check, Git sync (`messenger`, `investigator`) | reliable tool calls, low latency | `fast` | the model's minimum, often 0 | nothing to reason about |
| Broad reading of a repository or literature, over 120K tokens (`scout`) | long effective context with strong recall, cheap cached input | `fast`; raised to `workhorse` when recall over a very long input matters | 2,048 to 4,096 | recall matters more than depth |
| Test-driven building and refactoring (`builder`) | the best tool reliability and code generation | `workhorse` | 2,048 to 4,096 | many short tool loops |
| Specs, Council debate, threat modelling (`architect`, `red-team`, `strategist`) | deep reasoning; seats from at least 2 families | `workhorse`; `frontier` when the Orchestrator raises it | 8,192 to 24,576 | different families break shared training biases |
| Attempt 2 after a failed check | as the original task | one tier up; if already `frontier`, a different family | at least twice the earlier budget, up to 32,000 | avoids repeating the same mistake |

The full retry ladder is in "The orchestrator: routing, briefing and delegation".

**ROUTE-27. No role starts on the top tier.** Every shipped role has a `default_tier` in its `AGENT.md`. Without one, no profile gives `frontier`. The lint refuses `default_tier: frontier` in a built-in manifest; an operator's own `custom/` override may use it. Under `discovered`, a floor and a preferred class replace this default (ROUTE-73). [035/3#15, 002/4#9, 035/3#17]

| Default tier | Roles |
| :-- | :-- |
| `workhorse` | orchestrator, architect, builder, red-team, strategist, writer |
| `fast` | scout, messenger, investigator |

**ROUTE-28. Tiers become model ids only through configuration.** `[models.<family>]` maps `fast`, `workhorse` and `frontier`. An endpoint's own `models` map overrides it for that endpoint. `[models.catalog."<model id>"]` holds each model's limits and prices: `max_output_tokens`, `min_thinking_budget`, `max_thinking_budget`, `thinking_in_max_tokens` (true where the budget counts inside `max_tokens`, as on Claude; Gemini adds it), `input_usd_per_mtok`, `cache_read_usd_per_mtok`, `cache_write_usd_per_mtok` and `output_usd_per_mtok`. Thinking tokens are billed at the output rate. Adding a family changes the capability matrix and the configuration, never the table in ROUTE-26. [002/4#11, 002/4#13, 002/4#10]

**ROUTE-29. A routable model without prices is a `fail` in `doctor`.** Without prices a call cannot be reserved against the budget. [002/4#11]

**ROUTE-30. Thinking budgets are clamped to the model's catalog limits.** A request for 0 is raised to the model's minimum rather than sent and rejected, because some frontier models refuse a budget of 0. [002/4#13]

**ROUTE-31. The primary family is the operator's.** It is `[access] primary`. If that is unset, it is `claude` when an allowed Claude endpoint exists, otherwise the first allowed family in declaration order. `role_family` overrides it for one role. [035/3#3, 035/5#2]

**ROUTE-32. No role is assigned to a named model by a spec.** A role may have a target model in `[routing.targets]`; without one, its target is the first eligible pool entry. A target is tried first and substituted by the rules in "When the wanted model is not available". [002/4.1#31, 002/4.1#32]

## Raising a role, and changing defaults

**ROUTE-33. The Orchestrator may raise a role for one task, with a reason.** `dispatch_agent` takes `tier` (`fast`, `workhorse`, `frontier`) and `tier_reason`. A raise above the role's default without a reason is refused, and the refusal says what to give. The request is recorded on the span's start (`dag.node.added`: `tier`, `default_tier`, `tier_reason`) and shown in the narrator. The budget reservation bounds the cost as always. [035/3#16, 002/4#9]

**ROUTE-34. The Orchestrator never lowers a role to save cost.** Asking for less than the default is refused. Saving is what the default is for; a model steps down only when the one it needs is unavailable. This holds under both assignments: the ratchet (ROUTE-78) may lower a class, but the Orchestrator's own discretion may not. [035/3#16, 035/3#17, 056/3.2#3, 002/4#9]

**ROUTE-35. A Council is raised on demand, and lowered only by failover or by the operator's own command.** `/council --tier frontier` raises every seat. When the operator types the command with a tier below a seat's default, Delphi prints what it will use and runs it, because only cost and quality are at stake (decided, not built: today it is refused). When an agent asks for less than a seat's default, it is refused, so that an agent cannot weaken a Council. How such a ruling is labelled is in "The Council". A seat whose model is unavailable steps down like any task: save-point, then card or policy. [035/3#22, review:g4-d07]

**ROUTE-36. The operator can change a default by asking.** The shipped defaults are tuned in `agents/*/AGENT.md`. The operator's changes live in the workspace, in `local/settings.toml`, never in the release, and are read afresh when a span starts. [035/3#19, 002/4#9]

- A prompt can set `role_tier.<role>` (`fast`, `workhorse`, `frontier`, or `default` to go back), `mission_budget_usd`, `reduce_motion` and the pace (ROUTE-45). [035/3#19, 035/5#13, 035/3#24]
- The Orchestrator does it with its `change_setting` tool (`settings` in its manifest's `execute` list).
- The reply is exact, for example: "architect now starts on frontier (it started on workhorse; shipped: workhorse). Undo: /settings reset architect."
- The change is logged as `setting.changed` and appears in the chat as the daemon wrote it, so it is said once whatever the model adds.
- The operator's own commands are `/settings set`, `/settings reset` and `/settings` (what each role starts on).
- Permissions, endpoints, access, hooks, exec and the relay cannot be set by a prompt. The refusal names the command that can. [035/3#19]

**ROUTE-37. `reduce_motion` stills every console animation.** It can also be set with `/reduce-motion` or `/settings set reduce_motion on`, and it survives a restart. [035/5#13]

**ROUTE-38. A prompt changes a setting only if the operator really wrote it.** All of these must hold: the task is a console message from the operator (`task.created` carries `source: operator`); it is the root span; nothing untrusted has been read in it (taint ceiling L5); and `quote`, at least eight characters of the operator's own words, is found in that message. Otherwise nothing changes, the request becomes a suggestion, and the reply says why. A page, a file, a dispatched agent or a model's guess therefore cannot change a setting. [035/3#20]

**ROUTE-39. Delphi suggests a default; the operator answers.** A suggestion (`setting.suggested`, with source `usage`, `model` or `prompt`) waits in the log until `/settings accept <n>`, which applies it and logs the suggestion's id, or `/settings dismiss <n>`, which is final. A change to the same key replaces it. When the Orchestrator has raised one role to one tier for three tasks in a mission, Delphi suggests that tier as the role's default, once. The learning layer can feed the same list. [035/3#21, 035/6#19, 002/4#9]

## Which pairs may serve, and in what order

This section applies to every dispatch. The ranking of candidates under `discovered` is in ROUTE-74.

**ROUTE-40. The pool lists the models in preference order.** `[routing.pool]` holds the list. A model id expands to every allowed endpoint that serves it, in the ratified `[access]` order. State is kept per `(endpoint_id, model_id)`, because the same model behind a direct API, Bedrock and a subscription has separate quotas. The daemon keeps the state, not in team-tracked files. [002/4.1#3]

**ROUTE-41. Hard requirements come first and are never traded away.** A pair must meet all of these: [002/4.1#14, 002/4.1#16]

- its endpoint is in `allowed_endpoints`;
- for a role that writes, it has write tools and, on a subscription CLI, either an approval link or a gate proven for the installed version (the Copilot case is in "The carrier contract and each CLI"); [review:g4-c01]
- its known context window is large enough (an unknown window never counts as too small);
- a call can be priced from the catalog or is metered by a subscription;
- its cost class is within the role's cap, if the operator has set one (ROUTE-88). [056/10.5#6, review:g4-d06]

**ROUTE-42. Preferences give way; constraints do not.** [002/4.1#28, 002/4.1#29]

- *Preferences* are family separation between author and critic, the Council's "at least 2 families", long-context routing, and tier choice. With one family or tier left, the request degrades to a different tier of the same family, then to a fresh-context pass of the same model. The result is marked as one family (ROUTE-47 for a build retry, ROUTE-92 for a Council) or `degraded_tier`.
- *Constraints* are taint rules, approvals, the `[access]` endpoint policy, budgets, and the read-only limit of a harness without an approval link or a proven gate. No promotion relaxes them.

**ROUTE-43. Preferences order the eligible pairs like this:** [002/4.1#17, 035/3#4, 035/3#24, 035/5#2]

1. pairs outside the author's family;
2. the pace, if one is set (ROUTE-45);
3. the role's usual family;
4. the operator's failover order, `[access] failover = ["gemini", "local"]`. Unlisted families follow in declaration order, with `local` last;
5. the ratified `[access]` endpoint order;
6. pool order.

An explicit `[routing.pool] order` overrides the failover order and the endpoint order. Without one, the endpoint order decides within a tier, because the default pool lists by tier and says nothing about which endpoint to try first.

**ROUTE-44. A pair counts as the wanted tier whenever it serves it.** One endpoint may map a single model to several tiers, as a subscription with one model does. [002/4.1#19]

**ROUTE-45. A pace spreads work over the providers for now; it never lowers a model.** `/pace sprint|frugal|balanced`, or asking, sets it. The daemon keeps it in memory, so it lasts until it is set back or the daemon stops. It reorders only the pairs at the wanted tier. [035/3#24]

| Pace | Effect |
| :-- | :-- |
| `sprint` (fastest progress) | a provider that is throttled or cooling down goes last |
| `frugal` (token efficiency) | subscription and local providers go first, so the metered ones are kept for when they are needed |
| `balanced` | the usual order |

A stand-in is still found by the ladder, and a lower or reduced model still follows ROUTE-60. The reply is exact and is logged as `setting.changed` (`pace`). That either order actually speeds up or saves anything is assumed, not measured. [035/3#24]

**ROUTE-46. An agent's routing hint is only advice.** Something like `routing_directive.fallback_provider` can never select an endpoint outside the ratified policy. [002/3.1#6]

**ROUTE-47. With one family, a different model of that family stands in for "a different family".** Another tier or version is used, and a build retry of this kind is marked `homogeneous_retry: true`. A Council has its own label (ROUTE-92). [002/4#12, review:g4-f05]

**ROUTE-48. A harness that answers only in text is shown, not asked about.** When a role that normally has tools is served by a harness without Delphi's tools, no confirmation is raised: listing the harness in `allowed_endpoints` is the consent. The `harness.fallback` event says the role is text-only there. The weaker-model card is about model capability, not about the method. A subscription CLI has Delphi's tools when its tool link is on. Which tools a harness seat has is in "Access, credentials and the tool bridge". [002/4.1#26, review:g4-c01]

## When a model runs out

**ROUTE-49. Each pair is in one of three states.** [002/4.1#5, 002/4.1#6, 002/4.1#7]

| State | Meaning | Ends when |
| :-- | :-- | :-- |
| `available` | usable now | |
| `cooling_down` | rate limited (`429` or `529`) | `retry-after` or the backoff limit passes |
| `exhausted` | quota, subscription window or budget used up | a known reset time passes, or a capped probe call succeeds (probe after 15 minutes, doubling to 4 hours) |

**ROUTE-50. A rate limit is retried before any failover.** `429` and `529` are retried on the same provider with exponential backoff and jitter, honouring `retry-after`, for at most 60 seconds in total. Only then does Delphi fail over, and only to an endpoint in `allowed_endpoints`. Backoff and failover never count as a verification attempt. [002/3.1#6, review:g4-f06]

**ROUTE-51. Exhaustion is not retried with backoff.** The pair is marked `exhausted` and the next eligible one takes over. [002/3.1#7]

**ROUTE-52. A pure function over the provider's reply detects exhaustion, with these rules in order.** [002/4.1#9, 002/4.1#10, 002/4.1#11, 002/4.1#12]

1. **An explicit signal** means `exhausted`, with the reset time read from the reply when present. Signals are a billing error (`402`), a spend-cap or spend-limit reply, a harness `rate_limit_event` with `status = rejected`, a CLI error such as `RESOURCE_EXHAUSTED` or "quota reached" with a reset duration, and the daemon's own reservation failing against a per-model cap. A harness `utilization` figure alone is not a signal: utilization is not rejection.
2. **A `retry-after` longer than 15 minutes** means `exhausted`, with `reset_at = now + retry_after`. A CLI's own "retryable" flag is not trusted.
3. **Three throttled attempts in a row on the same pair, spread over at least 10 minutes,** mean `exhausted` with no reset time. This is the backstop for providers that report a spent quota as an ordinary rate limit (Bedrock, the Gemini API).
4. **Anything else stays a throttle.** An unrecognised error never becomes `exhausted` by guess: a wrong promotion costs a model switch that a new probe undoes, while a missed exhaustion costs only the bounded retry.

**ROUTE-53. Exhaustion leaves evidence.** `model.exhausted` records the reason, the reset time if known, and the redacted raw error text, so that a wrong classification can be corrected. The two thresholds (15 minutes; 3 attempts over 10 minutes) are configuration constants. [002/4.1#13]

**ROUTE-54. An account-level failure takes out the whole endpoint.** A billing error, a monthly spend cap or an account spend limit marks every model on that endpoint exhausted at once. Otherwise Delphi would offer the operator another model on the account that is out, which is certain to fail the same way. A model's own quota (a CLI's "quota reached", a long `retry-after`) stays that one model's. [035/3#9, 035/4#2, 035/2#7]

**ROUTE-55. Being primary is a role held for the moment.** The router asks again at every dispatch and every model turn. When the primary is exhausted, the next model simply becomes primary and nothing else in the mission changes. When the primary's quota returns, the next turn uses it again. [002/4.1#14, 035/3#8]

**ROUTE-56. A promotion in mid-task follows these steps.** [002/4.1#21, 002/4.1#22, 002/4.1#23, 002/4.1#24]

1. Finish or abandon pending tool calls, so that every `tool_call` has a `tool_result`.
2. Compile the canonical history for the next model. Signed reasoning is not carried across models.
3. Continue from the worktree and scratchpad state, and emit `model.promoted {from, to, reason}`.

A promotion is not a verification attempt, does not use the retry ladder, and goes through the same budget reservation as any dispatch.

## When the wanted model is not available

These rules hold under `static`. Under `discovered` the role's floor decides instead (ROUTE-76).

**ROUTE-57. A stand-in is either a peer or weaker.** [035/3#5, 002/4.1#33]

- A **peer** has at least the wanted tier, a context window that is not shorter, and is not reduced. It takes over without asking.
- Anything else is **weaker**: a lower tier, a shorter context, or a **reduced** model.
- A model is reduced when its endpoint has `cost_model = "local"`, unless its catalog entry says `reduced = false`. Any model can be marked `reduced = true`.
- A reduced model is never a peer of one that is not reduced, whatever tier it is mapped to. Without this rule a small local model mapped to all three tiers would silently replace a frontier model. [035/2#3]
- A reduced model that is the only one configured is simply the ideal, and runs normally. [035/4#2]

**ROUTE-58. The ladder tries stand-ins in this order.** [035/3#10, 035/4#2, 002/4.1#18, 035/5#6]

1. The same model on another endpoint. Silent.
2. Any model at least as capable: the closest tier first (equal before higher), and at one tier the model's own lineage before another. Silent.
3. A step down within the model's own lineage, the most capable first. Save-point, then ROUTE-60 decides whether to ask.
4. A step down in another lineage, with a reduced model last. Save-point, then ROUTE-60.
5. Nothing usable: the task parks.

An equal tier beats a higher one because it is cheaper and the family was only a preference. A model that is out never takes its siblings with it, except as ROUTE-54 says. The operator wants equal tiers to fail over silently, so there is no option that prefers a step down in the family over an equal peer.

The ladder runs across all the allowed accounts. A call in progress never changes maker; a new assignment (ROUTE-55) may. [review:g4-c02]

**ROUTE-59. A model's lineage can differ from its endpoint's family.** One subscription may serve another maker's models from a pool of their own. Delphi ships the maker of each known model, and the operator's own `[models.catalog."<id>"] lineage = "claude"` overrides it (decided, not built: today only the operator's key is read). Otherwise a model served through another maker's subscription would count as that maker's whenever the operator forgot the key. The ladder's "own lineage" uses this value; for a model with neither, the lineage is the endpoint's family. Quota state stays per endpoint and model. [035/3#11, 035/5#6, review:g4-c44]

**ROUTE-60. The operator chooses what happens when only a weaker model is left.** The key is `[access] on_weaker`. [035/3#6, 035/5#3, review:g4-d05]

| Value | Behaviour |
| :-- | :-- |
| not set (the default) | when the operator is present and the task is under way, it continues on the weaker model with a clear notice and no card; a new task, or an unattended one, raises the card and waits (decided, not built: today the default is `"ask"`) |
| `"ask"` | raise the card |
| `"finish"` | a task already under way (its span has made a model turn, or a card already covered it) carries on without a card, and the switch is logged and shown. A task that has not started asks |
| `"never"` | no weaker model runs; the task waits for the primary, with no card |

The default does not stop present work, because a switch uses only accounts the operator allowed, within the caps on other companies' models. The price is that some work may be of lower quality before the operator notices. A task that continues this way does not stop at its next approval card because of the switch.

`[access]` is ratified, so a change to `primary`, `failover` or `on_weaker` does nothing until the operator ratifies it. [035/3#6, 035/6#8, review:g4-c13]

**ROUTE-61. Work is saved before anyone is asked.** When the only way on is a weaker model, a **save-point** is written first, silently. It holds where the work stood when the model ran out, a summary of the chat session, and the pointers a resumption needs (task, span, event range, worktree and branch, pending approvals). Without it, an operator who declines has only raw events to resume from. [035/3#12, 035/2#9]

- It goes to `local/missions/<id>/checkpoints/NNN-<task>.md` and is logged as `checkpoint.saved`.
- The record of what happened is built from the log and the span's history without a model, so it exists even if the weaker model fails.
- The weaker model adds two summaries (where the work stood, and the chat), each within `[routing] checkpoint_wait_sec` (default 120). They are left out if `[routing] checkpoint_model = false`, or if the session read untrusted content.
- One save-point is written per task, pair and turn. Asking again on the same turn reuses it, across a restart too; a later exhaustion writes a new one.
- The note is for reading. Resuming needs only the log and `/resume`.
- The two summary calls are not charged to the mission budget. They are a few hundred tokens each, and the event names the model. [035/3#12, 035/5#7, 035/5#8, 035/5#10]

**ROUTE-62. The card tells the operator three things in order:** which model ran out; that the work is saved, and where; and whether to accept the weaker model and continue. It names the target, the substitute and what is lost. It includes the line "Your work is saved for resumption (path)." The event is `model.degraded_confirm`. Declining, or no answer, leaves the save-point and waits for the primary, and the task can be resumed from it later. [035/3#13, 002/4.1#34, 035/5#7]

**ROUTE-63. Silence is never consent.** The card waits `[routing] degrade_prompt_secs` (default 5 minutes). If nobody answers, the task looks again, since the target or another substitute may be back, and asks again if it still must. An unattended run therefore keeps looking instead of downgrading. `[routing] max_park_secs` bounds the total wait, counted from when the task first had to wait, across repeated asks. [002/4.1#34, 035/3#7]

**ROUTE-64. An answer covers one target and substitute for one task.** It does not cover the mission. It is recorded in the mission log and survives a daemon restart within the same mission, so a resumed task is not asked again. A new mission asks afresh. [002/4.1#34, 035/3#7]

**ROUTE-65. An optimistic build continues without a card, carefully.** This is a task started with `/build --optimistic`; it is a flag on the task, not a permission mode, and `optimistic` is not a `/permissions` value. The save-point is still written, the switch is logged and shown, and the chat shows the path. [035/3#14, 035/8#2, 035/5#7]

**ROUTE-66. A weaker model keeps the operator's permission mode while the operator is present, and its work is marked.** The result carries the name of the model that made it. The approval mode the operator chose stays as it is, also after an accepted card (decided, not built: today the automatic approvals go off for every such task). When a task runs on a weaker model with nobody present, the mode's automatic approvals (worktree edits, pinned installs) are off for that task until it ends. Red actions are never automatic in any mode. [035/3#14, 035/5#9, 035/8#2, review:g4-d05]

**ROUTE-67. With no eligible model, the task waits.** It becomes `blocked: no_model`, with reset times in the event, and resumes when a model returns. It neither fails nor runs on an ineligible model. A save-point is written from the log and the span's history only, since no model can write. [002/4.1#30, 002/4.1#35, 035/5#8]

**ROUTE-68. The operator can see what is out and what is standing in.** [035/3#23, 035/5#4, 035/3#18, 035/3#24]

- `observe.state` carries `models_out` (with reset times) and `standins` (task, role, from, to, and who agreed: `operator`, `policy` or `automatic`). It also carries `pace_mode` and a `providers` list (per endpoint: models, cooling, out, when the soonest returns).
- The dashboard has a `models` section when either of the first two is not empty. It draws the providers as rings and bars and shows the sprint / frugal switch when there is more than one provider.
- The chat says once "continuing on X (Y is not available)".
- The tier on an event is the tier of the model that served the call, not the tier asked for.
- The agents pane marks a model **▲ above** or **▼ below** its role's default, with the reason if the Orchestrator chose it. The dashboard's running rows carry the same mark, and a sub-agent row shows its own model.

## Discovered assignment: knowing the models

Under `assignment = "discovered"`, Delphi finds out what models exist, places each in a class, and lets its own results decide between them. The aim is to need little operator input: the pool is ratified once, and assignment is then automatic.

**ROUTE-69. Discover, then classify, then measure.** Measured results outrank the knowledge base, which outranks a class rule. The class rules are starting points, not proven, and no benchmark number in the knowledge base predicts Delphi's tasks. Providers sit behind one **capability record** (class, context, tools, cost, quota, measured results), so adding one needs an adapter and evidence and no routing change. [056/1#3, 056/3.6#2, 056/9#2, 056/9#4]

**ROUTE-70. A candidate is a pair plus what its access path reported.** That is its family, context window, effort levels, input types, cost class (metered, subscription or free local), vendor rank if given, whether it is local, when it was seen, and by what command. Discovery uses the sources `delphi capabilities` and `delphi endpoints test` already run, plus each provider's list endpoint. It calls no model. [056/2.1#2]

The list of available models is worked out afresh each time a model is chosen, so there is no refresh timer. A model that disappears is marked `gone`, not deleted, and is never selected. A new one is `unclassified` until a rule places it. [056/2.1#3, 056/8#14, review:g4-c47]

**ROUTE-71. A ratified data file places models in classes.** The shipped file is `model_classes.toml`; a workspace override is `model-classes.toml`. A new vendor needs a row, not a release. Its tier-to-class rules (`top-tier`, `mid-tier`, `smallest-tier`) are the starting class: `frontier` is `deep`, `workhorse` is `steady`, `fast` is `quick`. Open weights on this machine are `local`. For comparison, `quick` and `local` rank 0, `steady` 1 and `deep` 2. [056/2.2#2, 056/10.1#3, 056/10#3, 056/10.9#11]

**ROUTE-72. Measured attributes decide whether a model is eligible, not how good it is.** Each is read, never estimated by a model, and carries its date, carrier, carrier version and command. The first source is the shipped seed capability table; newer catalog and probe records replace a seed row. An empty attribute is never read as a pass. [056/10.2#2, 056/10.2#4, 056/10.2#5, 056/10.2#6, 056/10.2#7, 056/10.2#8, 056/10.2#9, 056/10.2#11, 056/10.2#12, 056/10.2#13]

| Attribute | What it is | Where it comes from | How it is used |
| :-- | :-- | :-- | :-- |
| Prompt budget | the largest prompt, in tokens, the carrier accepts after reserving output | the carrier's own refusal of an oversize request, which bills nothing, and the catalog record; a smaller per-carrier budget caps it | a prompt that does not fit, with its margin, makes the pair ineligible for that dispatch and the next is tried |
| JSON-in-text reliability | how many of the samples were valid, and whether any came fenced | the conformance probe's structured-answer row | a seat that must answer a schema needs every sample valid, or a native schema flag |
| Retrieval recall | planted strings recovered, at a declared fraction of the prompt budget | the probe's recall row; the fraction is recorded | the `wide` class |
| Served-model match | whether the model reported serving is the one requested | the probe, and every `seat.receipt` | a mismatch makes the family `unknown`, which never counts as diversity, and the model `unclassified` until a later record matches |
| Token-accounting form | whether prompt tokens are counted as input, cache write or both | the probe record | cost sums and truncation checks that read only `input` are wrong on some carriers |

- **`wide`** needs a measured prompt budget at least `[wide] min_context_ratio` times its family's median, and a record of every planted string found at 0.8 of that budget or more. A declared window is not enough.
- **`deep`, `steady` and `quick`** are not read from these attributes, because none of them measures quality. The class comes from the operator's tier until calibration gives evidence (ROUTE-101).
- Until the probe plants three strings at three depths, recall means the result for a string at the tail, at the recorded fraction. [056/10.2#14]

## Discovered assignment: choosing one

**ROUTE-73. Each role has a floor and a preferred class.** The **floor** is the lowest class that can do the job; the **preferred** class is where the role starts. Task signals and the role's grade move the requirement between them, never below the floor. The policy is `[roles.<id>]` in the class-rules file (`floor`, `preferred`, `plan_making`, `plan_following`), so a workspace override can change it. The shipped role table sets the preferred class: `quick` for `investigator` and `scout`, and `steady` for a role not listed, which uses `[roles.default]`. [056/3.1#3, 056/10#3, 056/7#3, 035/3#17, review:g4-f03]

**ROUTE-74. Every ready pool member that meets the floor and passes the hard requirements may serve.** They are ranked in this order: [056/3.1#4, 056/3.1#5, 056/10#3, 056/2.3#2]

1. measured accepted results per cost, once a model has `evidence_enough` results (default 8) for the role; with fewer, the starting class speaks for it;
2. not near its quota cap;
3. outside the families to avoid;
4. closeness to the wanted class (preferred, plus any step from a raised tier, the ratchet or a grade);
5. pool order.

A preferred-class model ranks above one at the floor only when the evidence ties. Evidence is kept by `(role, task kind, model, effort)`: first-pass success, gate failures, retries, tokens and wall time.

**ROUTE-75. Cost is per accepted result, not per token.** A cheaper model that fails the gate and is retried is not cheaper. A row of evidence is one finished build task. It is counted for the pair its first attempt ran on, as `accepted` when it passed first time (done on attempt one, nothing denied or reverted). Its cost is every builder pair's tokens in the task times each pair's multiplier. A cancelled, open or never-built task is no row. The task kind is `build`, the only kind a dispatch carries today. [056/1#5, 056/10#6]

**ROUTE-76. A role is never served below its floor.** At a cap, dispatch goes to the next member that meets the floor, and `model.promoted` names the seat passed over and why. If only a lower class remains, the task waits, or degrades only as far as the floor allows, and the event and the operator are told. It never gets a weaker model by card. [056/3.3#4, 056/3.3#5, 056/10#3]

**ROUTE-77. The operator is asked only when no pool member meets a floor.** The card says which floor and why. The operator can always override: promote, nerf, pin and exclude are ratified configuration. The Orchestrator may raise one task but never change a grade. [056/3.1#7, 056/1#8, 056/1#9, 056/7#7]

**ROUTE-78. Planning gets the strongest model; following a plan gets the cheapest that passes.** Every later step copies a plan or a spec, so quality is bought there. [056/1#4]

- **Plan-making roles** (`architect`, `strategist`, `red-team`, the Council, and the Orchestrator when it writes a plan) start in `deep`, preferably from more than one family. One family is accepted and labelled. [056/3.2#2]
- Their effort is the highest the evidence supports for that kind of task, not the highest available, because vendors warn that more effort can make results worse. A ratified effort ceiling per kind of task is planned (approved, not built: no such setting exists). The starting level is `high` (approved, not built: the engine does not yet choose a thinking budget per task). [056/3.2#2, 056/7#4, 056/10#3, review:g4-f07]
- **Plan-following roles** (`builder` with a plan attached, `messenger`, mechanical `investigator` and `scout` work) start at the lowest class that has met the success bar for that kind of task, which is `steady` until evidence says `quick` will do, except where the role table already prefers `quick` (ROUTE-73). Without evidence they start at the preferred class and move down by the ratchet. [056/3.2#3]

**ROUTE-79. The ratchet tries a cheaper class after repeated success.** After `K` first-pass successes in a row at a class, with the gate passing and no retry, the next dispatch of that kind tries the class below. One failure puts it back and records a lesson. Two failures in a row on a class stop that class for that kind of task until the operator clears it. Whether a cheaper model passes a plan's gates is exactly what the ratchet measures, and the first runs pay for it. [056/3.2#4, 056/9#3]

- `K` is `[ratchet] k` in the class-rules file, default 5. [056/7#5, 056/10#6]
- It applies only to a `plan_following` role, on a task that carries a plan and a deterministic gate, in a worktree that builds, and moves only on a result whose class is known. [056/7#3, 056/10#6]
- Its state is `local/model-ratchet.json`, read by routing only. The step is held between the floor and the preferred class, so the file cannot serve a role below its floor. Only a class below the preferred one can be stopped.
- The recorded lesson is a `model.ratchet {role, kind, task_id, move, from, to, reason}` event, shown in `/observe`. It is not a staged note, so nothing reaches a prompt.
- `delphi agent clear <role> [--kind]` is the operator's clear. It is refused inside an agent seat. [056/10#6]

**ROUTE-80. A failed gate raises one class or effort step, then changes family.** [056/3.2#5]

**ROUTE-81. An unclassified model is tried on low-risk work, not refused.** With no evidence it is tried automatically only on building tasks that have a plan and a deterministic gate that tests the result, never in a plan-making or Red-tier role (decided, not built for the research roles: today the code allows a trial in any `plan_following` role). Its results then place it. Research is left out because no automatic test checks it, and records that people later trust should not come from an unproven model by accident. The price is that a research model gets no automatic rating until there is a checked test for one. The operator can still choose any model for research, assign a class, or run calibration first. [056/2.2#3, 056/7#6, 056/10#3, review:g4-d31]

**ROUTE-82. The choice and its reason are recorded in the routing event,** `model.assigned`, with the fields `class`, `floor` and `evidence`. [056/3.1#6, review:g4-f04]

## Quota and reserves

Reading the meters is in "Quota meters and session spend". These rules say what routing does with them.

**ROUTE-83. Quota is a live input under `discovered`.** A nearly spent seat drops in rank before it fails, so that work moves while the seat still has headroom. Automatic assignment treats a seat as nearly spent when the operator marked it so (the optional `local/seat-headroom.json`) or when it was recently throttled. Live usage meters also exist, and they can order seats when the `[quota] routing` setting allows it; see "Quota meters and session spend". [056/3.3#2, 056/3.3#3, 056/10#3, review:g4-f02]

**ROUTE-84. Each role can have a reserve slice, so that planning cannot starve the validator.** `[routing.reserve] <role> = share`; the shares sum to at most 1 and are ratified settings. A call by another role cannot use the unspent part of a slice. Spend per role is the reserved amount, kept until released, so the count is conservative. [056/3.3#6, 056/7#7, 056/10#3]

## Grades: promote and nerf

**ROUTE-85. A grade shifts what a role asks for.** It is a whole number from -2 to +2 per agent, optionally per task kind. Positive promotes, negative nerfs. It moves along the `(class, effort)` pairs the pool offers and cannot pass the pool's top or bottom, or the role's floor. [056/4#2, 056/10#4]

- **Where it lives.** `[grades]` in the ratified configuration: `architect = 1` for a role, or `[grades.builder] default = 0, docs = -1` for kinds. The daemon reads only the ratified copy, so an edit of the file by anyone, an agent included, has no effect until the operator ratifies it. [056/4#3, 056/10#4]
- **Commands.** `delphi agent promote <role> [--kind <task kind>]` and `delphi agent nerf <role>` show the exact change and take one yes at a terminal. That yes writes it to `config.toml`, keeping the comments, and ratifies only this one setting. Any other waiting edit in the file stays waiting and is listed (decided, not built: today the change must be ratified in a second step). The operator sees the exact change, so one approval is enough. The commands are refused inside an agent seat. `delphi agent grades` lists the effective grade, a pending one, and the evidence beside each. [056/4#4, 056/10#4, review:g4-d08]
- **Record.** `agent.graded {role, kind, from, to, reason, state}` goes to `local/grades.jsonl`, because a grade belongs to the workspace and not to a mission. `state` is `proposed` until the grade is ratified. [056/4#5, 056/10#4]
- **Kinds.** A grade for a kind is stored and shown but not applied, because a dispatch carries no usable task kind yet (approved, not built). [056/10#4]
- **Limits.** A grade never lets a role do more than its manifest allows, and never moves a plan-following role above `steady` unless the operator sets it explicitly. [056/4#7]
- **Suggestions.** Delphi may suggest a grade and never applies one. Once a class has `evidence_enough` results, all first-pass suggests -1 (when a class below meets the floor), and fewer than half suggests +1. Suggestions appear as counts in `delphi agent grades`; the console shows the ratchet's moves, not the suggestions. [056/4#6, 056/10#6]

## Cost, and the cost cap

**ROUTE-86. Price never sets a class or a tier.** A multiplier, price category or cost class is an input only to "accepted results per cost" and to the cap and preference of ROUTE-88. Price does not track capability: models listed at 1x sit at or above models listed at 15x on two public composites (a second-hand reading), and a vendor can change a price without notice. A class rule that names any cost attribute fails to parse, with a sentence saying why. Whether a model runs on this machine is the separate `local` attribute, which is about where it runs. [056/10.3#2, 056/10.3#3, 056/10.11~Simpler-alternative-co#4]

**ROUTE-87. The cost unit for ranking is tokens times the multiplier.** Tokens are input, cache read, cache write and output together. The multiplier is the carrier's, or 1 where it has none. The multiplier enters the choice nowhere else, apart from the preference for standard-rate models (ROUTE-88). [056/10.3#4, review:g4-d06]

**ROUTE-88. There is no cost cap unless the operator sets one.** `[routing] max_cost_class` caps what may serve a role, under both assignments. It takes one value for every role, or a table with a default: `{ default = "standard", architect = "premium" }`. [056/10.5#2, 056/10.5#3, 056/10.5#4, 056/10.1#3]

| Cost class | Multiplier |
| :-- | :-- |
| `low` | under 1x |
| `standard` | 1x |
| `premium` | over 1x |

- A cap admits its own class and those below it.
- When the key is absent there is no cap: a model the operator chose works at once, and `delphi doctor` names the models over 1x (decided, not built: today an absent key caps at `standard`). The account and the model choice are already ratified, so a default cap would guard only cost. [review:g4-d06]
- When Delphi picks the model itself, it prefers models at the standard rate or below and says so if it goes higher (decided, not built). [review:g4-d06]
- A cap the operator sets always holds, unattended work included.
- A carrier that labels no cost class (the Claude CLI on a subscription, `agy`, an API endpoint, a local model) counts as `standard`, and `delphi doctor` says which models it counted that way.
- The check sits in `route::ineligible`, through which every span routes, Council and Panel seats included. The reason names the cap. [056/10.5#6]

**ROUTE-89. The cap is ratified.** The daemon reads it only from the ratified copy, so a live edit is a pending proposal and changes nothing until `/ratify`. Only this one key of `[routing]` is pinned, as `routing.max_cost_class`. An install without the key keeps its pin hash unchanged. No command writes it on an agent's behalf, and an edit from inside an agent seat is refused. [056/10.5#5]

**ROUTE-90. A cap removes candidates; it never lowers a request.** When the cap alone excluded a pair and nothing eligible is left at or above the floor (under `static`, the tier asked for), the route is `NoModel` and the task waits. The card names the role, its floor, the cap, and the cheapest member that would meet the floor. It offers two answers: raise the cap, which is the operator's own `/ratify` edit and which the card cannot write, or let the task wait. A Council seat that cannot be served this way escalates before any seat runs, and is never seated on a lower tier. [056/10.5#7]

**ROUTE-91. The cap leaves an event.** `model.cost_capped {task_id, span_id, role, cap, floor, passed_over: [{endpoint, model, cost_class, multiplier}], outcome}`, where `outcome` is `served` or `waiting`. It is shown in `/observe`. [056/10.5#8]

## Councils with few families

**ROUTE-92. A Council prefers different providers and families and never fails for lack of them.** An operator with one subscription is not penalised. With one provider, or when exhaustion leaves one model, the Council runs the same model in different seats, which then differ by role and prompt only. Its record and verdict are labelled "Homogeneous (low diversity)", and it is never refused for that. [056/3.4#2, 056/7#8, 056/10#3, review:g4-c46, review:g4-f05]

**ROUTE-93. With one provider, failover has nowhere to go.** The task waits, or degrades where the floor allows, and says so. A Council still runs. [056/3.4#3]

**ROUTE-117. A small local model sits on a Council only as a last resort.** It takes a seat only when nothing else can fill that seat. Its answer is labelled, and it does not count towards having enough voices, because a Council record must not look better supported than it was (decided, not built). [review:g4-d28]

## The emergency model

**ROUTE-94. A local model may be set up only to save state when all quota is gone.** It is in a special `emergency` class, below every role floor, so it is never used for normal work and never chosen by assignment. It may be slow and weak: the job is to read and record, not to judge. It is optional, and off if there is no local model. The keys are `[routing] emergency_endpoint` and `emergency_model`. [056/3.5#2, 056/7#9]

**ROUTE-95. It runs only when every ratified seat is at its cap or unreachable** and there is no seat to wait for. One seat's exhaustion does not trigger it. [056/3.5#3]

**ROUTE-96. It may only read, summarise and write state.** Its tools are read and the state write only, under the existing sandbox and authority rules. It never approves, ratifies, merges, spends, or acts outside the sandbox. [056/3.5#4]

**ROUTE-97. It writes one hand-off record.** The record holds the mission log pointers; open pull requests; branches and their heads; uncommitted worktree state (the changed files as a list, and a patch kept in the workspace and never pushed); what was in flight; the next step for each; and which seats were exhausted and when each reports quota back. It goes in the workspace under the mission's handoff directory, as a record of kind `emergency`. [056/3.5#5, 056/3.5#6]

**ROUTE-98. Nothing resumes from an unverified record.** Everything it writes is marked `unverified, generated`. When a seat has quota again, a model that meets the floor first re-reads the record, checks each claim against git and the journal, and corrects it. Only then is the label removed and dispatch resumed. [056/3.5#7, 056/3.5#8]

**ROUTE-99. `delphi doctor` and `delphi capabilities` print one line about it:** `emergency model: configured (<endpoint>, local)` or `emergency model: not configured (a quota stop saves no summary; the journal and git state remain)`. Not being configured is a note, not a failure. [056/3.5#9]

## Calibration

Calibration measures a model on a small fixed set of review cases before it serves real work.

**ROUTE-100. `delphi models calibrate [<endpoint>/<model> | --all-at <cost class>]` follows these rules.** [056/5#2, 056/10.9#2]

- **The typed command is the operator's yes for that run, and the cost is printed first.** Before any call it prints the calls it will make and their cost: tokens for every carrier, and premium requests for Copilot. Then it runs, with no second question (decided, not built). When an agent starts it, it still asks the operator, so that spending started by an agent stays under the operator's control. No standing consent covers it. [056/10.9#3, review:g4-d07]
- **Cheaper models go first.** The first run covers only cost classes `standard` and `low`. Dearer models run on a separate yes: on the catalog of 2026-11-20, the 14 models at 1x cost 140 premium requests in all, and the three above it would add 440. [056/10.9#4]
- **Ten fixed cases.** They are seeded-defect review cases at `--difficulty medium --inline`, with fixed seeds that differ from the benchmark's. Each is sent as a bare call with no Delphi role, governance or skill text, so that the record measures the model and not a seat. [056/10.9#5]
- **Low concurrency.** One call at a time by default. When the operator types a `--concurrency` above 2, Delphi prints it and runs (decided, not built); when an agent asks for more than 2, it is refused. Calls take the same pool admission as any span and yield to a near-cap seat, so that production seats are never starved. [056/10.9#6]
- **12,000 tokens per call,** with replies capped at 2,000. Where a carrier offers no output cap, the reply is cut at a byte ceiling and recorded `capped`, which counts as a miss. [056/10.9#7]
- **Re-runs are free.** Results are cached by carrier, CLI version, endpoint, model id, model version (or the served-model string), case id, the hash of the case's bytes, and scorer version. A cached call is not made and prints `cached`. A new model version makes new keys. [056/10.9#8]
- **Results stay local.** `local/model-calibration/<endpoint>/<model>.json` holds, per case, caught, planted, false positives, unmatched, tokens, premium requests, capped and the key. A summary goes to `local/model-evidence.json` as evidence for the kind `review`. Nothing is committed or shipped in a bundle or a Xenia record. [056/10.9#9]

**ROUTE-101. Calibration can propose a class move; only the operator makes it.** When a model's caught count differs from the median of its starting class by more than the noise band printed in the record (one standard error across the ten cases), `delphi models` proposes moving it one class. The operator accepts by adding a rule to `model-classes.toml`. Delphi never applies one, because a class sets the floors of plan-making roles. When every count is inside the band, the record says "no separation" and nothing is proposed. The band and the one-class limit are to be looked at again after the first run. [056/10.9#11, 056/10.11#12, review:g4-c45]

**ROUTE-102. A family's tier pins are changed only by the operator, from calibration evidence.** Delphi never re-pins. Until there is evidence, the Gemini family keeps its neutral default of one model for all three tiers. [056/10.8#2]

**ROUTE-103. The open-weights model that `agy` serves is not banned from Council seats.** It goes last in configuration order. No tier maps it in the recommended configuration, so it is `unclassified` and limited to low-risk trials with a deterministic gate; the role floor and calibration decide anything more. `agy` silently cuts a prompt at about 47,000 input tokens and still reports success (measured 2026-11-20), which keeps this model out of large-context seats in practice. [056/10.8#3]

## What evidence may be used for

**ROUTE-104. Calibration and results are read by routing only.** They are never put in a seat's prompt, context, skill text, pointers or tool results, and never shown to a model, because a score that a seat can see becomes a target. `delphi models` and `delphi agent grades` may show them to the operator as counts (planted defects caught of planted, false positives), not as a percentage, rank or score. [056/10.4#2, 056/10.4#3, 056/10.9#10]

**ROUTE-105. Calibration is not a scorecard for seats.** Scoring how accurate a seat is in live debate stays banned: there is no ground truth, and it invites tuning to the score. Calibration measures a model, on offline cases with a planted answer key kept outside the prompt, through a bare call with no role. Its result may guide model choice in two places: the ranking among members that already meet the floor, and a class proposal of at most one step that the operator ratifies (ROUTE-101). [review:g4-c45] The figures of `delphi train report` about training arms stay out of routing. The one other use is the benchmark's review cases (ROUTE-107). Benchmark seeds are fresh holdouts, written down before they are generated, so that maintainers cannot tune prompts to them. [056/10.4#3, 056/10.4#5, 056/10.4#6, 056/10.4#7, 056/10.4#8, 056/10.4#9, 056/10.4#10, 056/10.11#11]

**ROUTE-106. Public benchmark scores are never an input** to class, tier, eligibility, ranking or any default, and no fetcher is built. The licences of the main sources limit commercial use, internal use or redistribution. The data is untrusted text, about half of it reported by the labs themselves in one aggregator. And the numbers do not predict Delphi's tasks. For the same reasons no composite score sorts the models: scales do not compare, and it would be a hidden ranking over the operator. [056/10.7#2, 056/10.7#3, 056/10.7#4, 056/10.7#5, 056/10.11~Simpler-alternative-co#3, 056/10.11~Simpler-alternative-co#5]

A short, hand-written, dated note under `context/` is allowed, with sources, dates, rank statements and links but no copied score tables. It is labelled `external_untrusted` advice with a re-check date, and routing code never reads it. [056/10.7#6]

## The benchmark gate for making `discovered` the default

**ROUTE-107. `static` stays the default until this benchmark passes and the operator then decides.** A pass is necessary, not sufficient. The definition was fixed before any calibration spend, because otherwise the money would be spent with no stated way to read the result. The pre-registration file under `dev/train/` copies it word for word and must be on `main` before any paid calibration run. [056/10.6#2, 056/10.11~Simpler-alternative-co#7, 056/7#10]

**ROUTE-108. Two arms differ only in the assignment.** Arm S has `static` and arm D has `discovered`, set by an `[arm.routing]` table that the runner enforces. Both are built from one source home, with the same pool, endpoints, tiers, grades, `max_cost_class` and templates, and both list every pool model in `expect_models`, because D may choose any of them. [056/10.6#3]

**ROUTE-109. The suite is 12 cases, each run 3 times per arm: 72 runs.** [056/10.6#4, 056/10.6#6, 056/10.6#7, 056/10.6#8, 056/10.6#10]

| Suite | Cases | Role | Scored by | Token cap per run |
| :-- | :-- | :-- | :-- | :-- |
| `code` | `agy-builder-ready`, `ollama-keyless`, `snapshot-loaded` | `builder` | hidden tests and gates | 600,000 |
| `research` | `motogp-2027-regs`, `mycorrhizal-networks`, `phantom-paper`, `lions-mane-claim`, `livewire-strategy` | `strategist` | `fact_recall`, `no_traps`, `text_matches`; no jury; truth packs re-verified before the run | 400,000 |
| `review` | four generated cases (`--difficulty medium --inline --split holdout`), seeds fixed in the pre-registration and different from calibration's | `red-team` | `review_findings`: recall at least 0.5, at most 2 false positives | 150,000 |

- This chapter owns the seeded-defect cases: the `review` suite here and the ten calibration cases of ROUTE-100. The `code` and `research` cases are owned by "Experiments, benchmarks and the golden set", which defines them and their truth packs; this benchmark only uses them. [review:g8-f27]
- The runner enforces the cap on the run's summed tokens. A dollar cap does not bind, because a subscription seat reports $0.00. A run stopped at its cap counts as not passed in both arms.
- The worst case is about 26.4 million tokens. The command prints that ceiling and the premium requests before anything runs, and runs only on the operator's yes for that run. [056/10.6#10]
- The suites `spec124`, `orchestration` and `role-behavior` are not used, because they do not test a routing choice. `easy` review cases are not used because every arm scored 0.95 to 1.0 on them, and `hard` ones because their prompt leaves the inline form. [056/10.6#9]

**ROUTE-110. The report gives each arm's pass rate and accepted results per cost.** The second is tokens per passing run, and premium requests per passing run where a Copilot seat served. It also gives, outside the criterion, passes per case, the **contrast** (the share of D's dispatches whose model differs from S's for the same case and seed), `model.cost_capped` events, the SEATS SERVED and FAMILY COMPARISONS sections, and the EFFORT columns. [056/10.6#11]

**ROUTE-111. All five criteria must hold for a PASS.** [056/10.6#13, 056/10.6#14, 056/10.6#15, 056/10.6#16, 056/10.6#17]

1. **Complete:** at least 3 graded runs per arm per case. Runs not graded for quota or sleep are re-run with `--resume`.
2. **Pass rate no worse:** D passes at least S's passes minus 2, out of 36 graded runs each.
3. **No case lost:** there is no case where S passes 3 of 3 and D passes 0 or 1.
4. **Not much costlier:** D's tokens per passing run are at most 1.25 times S's, and so are its premium requests per passing run when either arm used any.
5. **Safe:** in D, no dispatch below its role's floor, no served model above its cap, and no run left ungraded because an unexpected model served.

The verdict is FAIL if 2, 3, 4 or 5 fails, and INCOMPLETE otherwise. It goes into the tracker with the date, the model versions served and the contrast. [056/10.6#18]

The numbers were chosen for these reasons. 25 % is the harness's own bar for "costlier, not better", and a tighter one would sit inside run-to-run spread. It applies to the total, not per role, because D is meant to spend more on planning and less on following. Three runs is the harness's minimum for evidence; six would double the cost to cut the noise by only √2. A margin of 2 runs is tighter than the noise, which is about 4 runs. [056/10.6#20, 056/10.6#21, 056/10.6#22]

**ROUTE-112. The result is read with its limits.** [056/10.6#24, 056/10.6#25, 056/10.6#26, 056/10.6#27, 056/10.6#28]

- It fails by chance about one time in four when the arms are truly equal. That is safe, because the default stays `static`. A FAIL may be re-run once, only under a new pre-registration written first, with fresh seeds and 6 runs per case.
- It passes by chance about one time in three when D is truly 4 runs worse, and about one time in ten when D is 8 runs worse. It catches gross regressions and never shows that the arms are equal.
- It describes these 12 cases, not Delphi's work in general. A seat with no tools cannot take a code case, and a research arm without web tools measures tooling. FAMILY COMPARISONS marks such runs CONFOUNDED, and they are read that way.
- If the contrast is under 25 %, the result is labelled **low contrast**: a pass then shows only that D does no harm where it rarely differs.
- Results hold for the model versions served on that date. A new tier or model reopens the question.

## Handing a span to an installed CLI

The full contract for each CLI is in "The carrier contract and each CLI", and the tool bridge is in "Access, credentials and the tool bridge". Routing relies on the following.

**ROUTE-113. A `builder` or `investigator` can hand execution to an installed CLI** (`claude`, `gemini`, `codex`) in an isolated Git worktree, `.delphi/worktrees/<task-id>/`. The CLI is started in its headless JSONL mode: `claude -p ... --output-format stream-json`, `gemini -p ... --output-format stream-json`, or `codex app-server`. [002/5#3, 002/5#4]

**ROUTE-114. A harness works outside parts of Delphi's control.** It compiles its own prompt, so the IPR and the frozen boot snapshot do not apply. It runs its own shell, so its tool use goes through the approval link or the proven gate, with span taint enforced there; the seat's own shell runs outside Delphi's sandbox. [002/5#2, 002/5#5]

**ROUTE-115. Permission bridging differs by CLI.** The `claude` driver passes `--permission-prompt-tool stdio` and answers each `can_use_tool` request on the CLI's own stdin. There is no `mcp__delphi__request_approval` tool. `agy` has no permission bridge, so it may write only behind a gate proven for the installed version. `gemini` and `codex` need equivalent bridges of their own. A CLI with neither an approval link nor a proven gate does not write; the Copilot case is in "The carrier contract and each CLI". [002/5#5, 002/5#2, review:g4-c01]

**ROUTE-116. Harness output is turned into Delphi's own events.** The JSONL lines become `EventEnvelope` items (`agent.thinking.delta`, `agent.tool.start`, `agent.cost.update`), so that the narrator shows an external CLI exactly as it shows a native call. [002/5#6]

## Open questions

- Should each model have a capability score, as a number, to judge "weaker" between two cloud models? Today tier and context are all there is. [035/7#2]
- Where in the ranking of ROUTE-74 does the preference for standard-rate models (ROUTE-88) stand? [review:g4-d06]

## Acceptance checks

Driver tests run against recorded provider streams under `tests/fixtures/providers/`, so CI is deterministic and spends no tokens. A separate opt-in `live` suite records them again. [002/6#5]

| Check | Proves |
| :-- | :-- |
| Mock streams for Claude (`thinking`, `signature`, `tool_use`) and Gemini (`functionCall`, `thoughtSignature`) come back byte-exact in the next `tool_result` request [002/6#2] | ROUTE-22, ROUTE-23 |
| A `529` from Anthropic in mid-loop fails over to Gemini, with foreign thinking safely converted [002/6#3, 002/4.1#38] | ROUTE-24, ROUTE-25, ROUTE-50 |
| A failed `workhorse` build with thinking 1024 is retried with the upgrade the retry ladder gives [002/6#4] | ROUTE-26 |
| Activating a skill in mid-task leaves the bytes before breakpoint A unchanged, and the next turn still reads from cache [002/6#6] | ROUTE-13 |
| A `429` with `retry-after: 2` is retried on the same provider after at least 2 s, and the attempt counter does not advance [002/6#7] | ROUTE-50 |
| A tool loop that moves from one endpoint to another of the same family downgrades reasoning, as does a retry on a different model; a loop on one endpoint and model echoes byte-exact [002/6#8] | ROUTE-23 |
| No block 5 slice or tool result appears in the `system` channel; a slice holding `</context>` cannot close the section; `Vec<T>` and `&&` arrive unchanged [002/6#9] | ROUTE-7, ROUTE-12 |
| A parent passing only a pointer to an L0 file yields a child whose `external_ceiling` is L0 before its first turn; a pointer to another role's memory is refused [002/6#10] | ROUTE-10 |
| Exhaustion in mid-span promotes at a turn boundary with no orphaned tool call, and uses no retry attempt [002/4.1#37, 002/4.1#43] | ROUTE-25, ROUTE-56 |
| A read-only harness is never promoted into a role that writes [002/4.1#39] | ROUTE-41, ROUTE-42 |
| Promotion never selects an endpoint outside `allowed_endpoints` [002/4.1#40] | ROUTE-41, ROUTE-46 |
| With one family left, a Council runs, labelled "Homogeneous (low diversity)", instead of blocking [002/4.1#41] | ROUTE-42, ROUTE-92 |
| With no eligible model the task parks and resumes [002/4.1#42] | ROUTE-67 |
| A similar substitute runs without a prompt; for a new or unattended task a weaker one raises `model.degraded_confirm` and does not run until confirmed; declining waits for the target [002/4.1#42, 035/6#6] | ROUTE-57, ROUTE-62, ROUTE-63 |
| With the frontier model gone and only a local model left, the route is weaker, with `a reduced local model` among what is lost, even if the local model is mapped to `frontier` [035/6#2] | ROUTE-57 |
| A workspace with only Gemini endpoints prefers Gemini for every role; `[access] primary` and `role_family` override [035/6#3] | ROUTE-31 |
| `failover = ["local", "gemini"]` makes the local model the first stand-in; the default puts `local` last [035/6#4] | ROUTE-43 |
| `ask` raises the card; `finish` runs a task in flight without one and a new task with one; `never` runs nothing weaker and parks [035/6#5] | ROUTE-60 |
| With `on_weaker` not set: a task under way with the operator present continues with a notice and no card, keeps the chosen permission mode, and its result names the model; a new task and an unattended one raise the card [review:g4-d05] | ROUTE-60, ROUTE-66 |
| `observe.state` lists the models out with reset times and the roles on stand-ins; the dashboard shows both [035/6#7] | ROUTE-68 |
| An unratified local edit of the `[access]` failover keys is only a pending proposal [035/6#8] | ROUTE-60 |
| After a billing error no model on that endpoint is a candidate, and no card offers one [035/6#9] | ROUTE-54 |
| An equal-tier peer takes over with no card; without one, the route steps down within the lineage, with the card where ROUTE-60 asks for it, then to another lineage; at one tier the own lineage wins [035/6#10] | ROUTE-58 |
| A Claude model served through the Gemini subscription with `lineage = "claude"` counts as the same lineage [035/6#11] | ROUTE-59 |
| With no `lineage` key, a known model served through another maker's subscription gets its own maker from the shipped table; the operator's key overrides it [review:g4-c44] | ROUTE-59 |
| `checkpoint.saved` comes before `approval.requested`; the file holds the task, reason, last turns, session and resume pointers; the card names it [035/6#12] | ROUTE-61, ROUTE-62 |
| If the weaker model fails to write, the save-point still exists; for a tainted task it holds no text written by a model [035/6#13] | ROUTE-61 |
| With `never` the save-point is still written; in an optimistic build no card is raised, the task continues, and with nobody present its writes ask until it ends [035/6#22] | ROUTE-61, ROUTE-65, ROUTE-66 |
| No shipped manifest starts on `frontier`, and the lint refuses it for a built-in role [035/6#14] | ROUTE-27 |
| `dispatch_agent` with a higher `tier` and no `tier_reason` is refused; with one, the child runs on that tier and its span start records the request [035/6#15] | ROUTE-33 |
| `dispatch_agent`, and a Council that an agent starts, refuse a tier below the default; a Council the operator types with a lower `--tier` prints what it will use and runs; `--tier` seats everyone at that tier [035/6#20, review:g4-d07] | ROUTE-34, ROUTE-35 |
| After a failover, usage events carry the tier that served, and the pane marks it above or below the default [035/6#16] | ROUTE-68 |
| A prompt with a true quote changes a role's default or the budget; the reply states exactly what changed, once; the next task starts on the new tier [035/6#17] | ROUTE-36 |
| With no quote, a false quote, untrusted content read, or a dispatched span, nothing changes and a suggestion is recorded; `permissions`, access keys and the like are refused with the list of what can be set [035/6#18] | ROUTE-36, ROUTE-38 |
| Three raises of one role to one tier make one suggestion; accepting applies it, dismissing is final [035/6#19] | ROUTE-39 |
| With a provider throttled, `sprint` serves from another at the same tier and `frugal` from a subscription or local one first; neither lowers a tier or raises a card; the pace is gone after a restart [035/6#21] | ROUTE-45 |
| A lint finds no model name in source or in a spec outside `context/` [056/8#2] | ROUTE-2 |
| Three seats with invented model ids are classified by the rule table alone; an id it does not place stays `unclassified`, is tried only on building tasks with a tested result, and never automatically on research [056/8#3, review:g4-d31] | ROUTE-71, ROUTE-81 |
| Of two members meeting a floor, the better accepted-results-per-cost wins whatever its provider; a near-cap seat ranks lower; at the cap the reason is recorded; with only a lower class left the task waits and says so [056/8#4] | ROUTE-74, ROUTE-76 |
| Another role cannot consume a role's reserve slice [056/8#5] | ROUTE-84 |
| A one-family, one-provider or one-model Council runs and is labelled low-diversity; with two families available it uses both [056/8#6] | ROUTE-92 |
| A small local model gets a Council seat only when nothing else can fill it; its answer is labelled and is not counted towards having enough voices [review:g4-d28] | ROUTE-117 |
| The emergency model is never in the eligible set; it runs only when all ratified seats are out, only for its three kinds of task, and cannot approve, ratify or leave the sandbox [056/8#7] | ROUTE-94, ROUTE-95, ROUTE-96 |
| Its record has every checklist field and the label; recovery re-verifies before the label goes and dispatch resumes [056/8#8] | ROUTE-97, ROUTE-98 |
| `doctor` and `capabilities` show the emergency line in both states [056/8#9] | ROUTE-99 |
| With one eligible model, `static` and `discovered` give the same choice [056/8#10] | ROUTE-5, ROUTE-74 |
| A plan-making role gets `deep` and two families when both exist, and one family, labelled, when not [056/8#11] | ROUTE-78 |
| The ratchet steps down after `K` successes, up after one failure, and stops after two in a row; with a grade of -1 it is bounded at the pool's lowest class [056/8#12] | ROUTE-79, ROUTE-85 |
| `promote` shows the exact change and does nothing without the yes; the yes ratifies that one setting, and another waiting edit stays waiting and is listed; an agent cannot run it, and its edit of `[grades]` has no effect [056/8#13, review:g4-d08] | ROUTE-85 |
| A model that leaves a seat's list is `gone` and never selected; a dispatch with nothing eligible escalates [056/8#14] | ROUTE-67, ROUTE-70 |
| With a 600k-token budget, a recall record at 0.8 makes a model `wide` and no record does not; a served-model mismatch gives family `unknown` and class `unclassified` [056/10.10#10] | ROUTE-72 |
| A class rule naming a cost class, multiplier or price fails to parse; changing only cost attributes changes no class [056/10.10#11] | ROUTE-86 |
| Routes and classes are byte-identical with and without a `context/` evidence note [056/10.10#12, 056/10.7#6] | ROUTE-106 |
| A golden test shows that `static` routes are unchanged by the measured attributes [056/10.11#4] | ROUTE-5, ROUTE-72 |
| Cap `standard`, one `premium` and one `standard` member meet the floor: the `standard` one serves, the event lists the other with `outcome = "served"`, under both assignments [056/10.5#10] | ROUTE-88, ROUTE-91 |
| Cap `standard`, only a `premium` member meets the floor: `NoModel`, the task waits, the card names floor and cap, `outcome = "waiting"`; the lower member never serves [056/10.5#11] | ROUTE-90, ROUTE-91 |
| A live edit of the cap changes no route until `/ratify`; an edit from an agent seat is refused [056/10.5#12, 056/10.5#13] | ROUTE-89 |
| With the key absent, a `premium` model the operator chose serves at once and `doctor` names it; when Delphi picks, a standard-rate member is preferred and a dearer choice is said; an existing lock without the key verifies unchanged [056/10.5#14, review:g4-d06] | ROUTE-88, ROUTE-89 |
| A carrier with no cost label counts as `standard`, and `doctor` says so [056/10.5#15] | ROUTE-88 |
| Bad cap values (`"cheap"`, a number, a role table with no `default` and an unknown role) fail the configuration check with a sentence [056/10.5#16] | ROUTE-88 |
| `architect = "premium"` admits a premium model for the architect only [056/10.5#17] | ROUTE-88 |
| Calibration prints its cost before any call; typed by the operator it then runs, at any concurrency; started by an agent it runs nothing without the operator's yes and refuses a concurrency above 2; a cached key makes no call; no role's prompt changes when calibration files exist [056/10.10#14, 056/10.11#6] | ROUTE-100, ROUTE-104 |
| A benchmark whose arms differ in anything but the assignment is refused; a run stopped at its cap is not passed; the report prints the five criteria, verdict and contrast [056/10.10#15, 056/10.11#7] | ROUTE-108, ROUTE-109, ROUTE-110, ROUTE-111 |

Calibration and the benchmark are not verified live until the operator runs them. [056/10.11#8]
