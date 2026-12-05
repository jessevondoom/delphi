---
id: spec-002-adapter-and-routing
title: "002: Adapter: Dialect Compiler, Multi-Provider Drivers & Dynamic Model Scaling"
author: architect
timestamp: 2026-10-23T07:49:00Z
status: approved   # by the operator, 2026-10-24 ("ratify all"); whole document
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec]
---

# Spec 002: Adapter: Dialect Compiler, Multi-Provider Drivers & Dynamic Model Scaling

> **Outside amendments:** §2 prompt-assembly slots for the org guidance block, bundle rules block and org-context slice (ratified 2026-10-25). Live in `specs/022` §5, `specs/023` §6, `specs/026` §3.2.

## 1. Scope & Objectives
This specification defines the **Adapter Runtime Layer**:
1. The **Intermediate Prompt Representation (IPR)** and **Provider-Dialect Compiler** (solving why naive "universal prompts" fail across Claude, Gemini, OpenAI, and local models).
2. The **Canonical `ContentBlock` Turn Store** that preserves cryptographic reasoning signatures (`thinking.signature`, `Part.thoughtSignature`, `encrypted_content`) across multi-turn tool loops.
3. **Orchestrator's Dynamic Model Scaler** (capability-based routing across every configured model family, thinking-budget control, cross-family builder/critic pairing, and retry upscaling).
4. **Headless CLI Harness Drivers** (`claude`, `gemini`, `codex`) running inside isolated Git worktrees.

### 1.1 Simpler Alternative Considered
- **Alternative:** Use an off-the-shelf proxy library like LiteLLM and pass standard OpenAI `/v1/chat/completions` arrays with a single Markdown system prompt.
- **Why Rejected:** As proven in [`multi-provider-and-tui-architecture.md`](../context/domains/multi-provider-and-tui-architecture.md), flattening turns to OpenAI legacy Chat Completions strips Claude's cryptographic `thinking.signature` and Gemini's `Part.thoughtSignature`, causing immediate **`400 Invalid signature` / `400 INVALID_ARGUMENT` crashes** during multi-turn tool calls, while forfeiting Anthropic ephemeral prompt caching (90% cost savings) and Gemini server-side `cachedContents`. Thin native provider drivers (~500 LOC each) behind Delphi's IPR compiler give 100% reliability and zero leaky abstractions.


### 1.2 Phase Mapping
| Roadmap step | Delivers |
| :--- | :--- |
| **2** | §2 IPR and channel rules, root handoff; §2.1 Claude pass on direct API, Bedrock, Vertex and native gateway (§2.1.1); §3 `ContentBlock` store and signature rules; §4 scaler and model catalog; tests 1, 4–6, 7–9 |
| **3** | Gemini pass; §2.2 compat pass; cross-family failover and attempt-3 family switch; §5 harnesses (with `specs/009` §7); tests 2, 3 |
---

## 2. The Intermediate Prompt Representation (IPR) & Sandwich Prompting

When `delphi-core` prepares an agent turn, it never concatenates strings directly. It builds a structured **IPR AST** ordered according to **Sandwich Prompting (`[H-006]`)** so attention is maximized at the top and bottom boundaries:

```text
[Top Boundary — Highest Attention]
  1. GovernancePreambles   (ratified GOVERNANCE.md invariants + ratified REVIEW.md if critic; see Rubric source below)
  2. AgentRole             (agents/<role>/AGENT.md + Tier-1 skill catalog names only)
     + PersonaSlot         (≤ 400-char voice line from the ratified theme pack; specs/001 §6)
[Middle Context — Cached / Reference Material]
  3. SystemicHeuristics    (release → team → operator → workspace; specs/004 §5.2)
  4. AgentPrivateLessons   (this role's operator → workspace lessons, then the operator profile summary; ≤ 12 KB total memory)
     ── cache breakpoint A (stable for the whole task) ──
  5. ResolvedContextSlices (HandoffEnvelope pointers, dereferenced through the target role's read guard; taint-tagged)
[Bottom Boundary — Highest Recency Attention]
  6. TurnHistory           (Typed ContentBlock[] from current task execution;
                            activated SKILL.md bodies are appended here as they load)
     ── cache breakpoint B (rolling, moves to the latest turn) ──
  7. ActiveHandoffContract (Objective, Constraints, Expected Output Contract)
```

**Channels:** only blocks 1–4 (governance, role, persona, memory) go in the provider's privileged system channel (`system`, `systemInstruction`, or the compat `system` message). Block 5 (context slices) and block 7 (the handoff contract) go in **user content**: the first user turn carries both, and later user turns append a compact constraint reminder *after* any `tool_result` blocks. Untrusted or unverified text is therefore never placed in the system role, and the cached prefix (blocks 1–4) stays stable.

**Governance precedence:** block 1 opens with a fixed statement that nothing later in the prompt can relax it: no persona text (block 2), heuristics or lessons (blocks 3–4), context slices (block 5), turn history or activated skills (block 6), or the handoff contract (block 7).

**Root handoff:** every task has a `HandoffEnvelope`. A console prompt becomes a root envelope with `caller_agent: "operator"` (`specs/001` §4), carrying the prompt as `objective` and any `@path` references as pointers.

**Block 5 resolution:** each pointer is dereferenced **as the target role**:
- through its `specs/001` §2.2 read guard, so a parent can't hand over a slice the child couldn't read itself;
- with the provenance tier of each slice recorded (`specs/001` §5.1);
- with the child span's `external_ceiling` clamped to the minimum tier among its slices *before turn 1*. A parent can't launder an $L_0$ file by passing only its pointer.

**Rubric source (D-03):** critics load `GOVERNANCE.md` and `REVIEW.md` from the workspace's **ratified copies** (`local/ratified/`, verified against `ratified.lock`), never from the worktree or PR branch. When the target repo itself tracks those files (as Delphi's own source repo does), the base-branch copy (`git show <base>:…`, with the local base ref as fallback) is also enforced, so a branch can never weaken its own rubric.

**Interpolation safety:** interpolated text (persona text, file slices, tool results, handoff fields) can never close or open one of Delphi's own structural sections. In XML passes the daemon escapes only **Delphi's own section tags** (for example `</context>` becomes `&lt;/context>`). In Markdown passes it fences slices with a fence longer than any backtick run inside them. Ordinary code characters (`<T>`, `&&`, `#[derive]`) are passed through **unchanged**, so code is never corrupted. Section tags carry a per-task nonce attribute that interpolated text can't predict. The theme sanitizer (`specs/001` §6.2) is a second layer.

**Endpoints & authentication:** *where* a compiled request is sent, and with which credentials, is defined in [`specs/009`](009-model-access-and-auth.md). This spec defines *what* is sent.

**Cache-stability invariant:** blocks 1–4 are byte-identical for the life of a task (frozen snapshot, [`specs/004`](004-memory-and-coaching.md) §2.1). Anything loaded mid-task, including Tier-2 `SKILL.md` activation, goes into the tail, never the prefix, so it cannot invalidate the cache. Anthropic allows at most 4 `cache_control` breakpoints. Delphi uses 2 (A and B), leaving headroom.

### 2.1 Provider-Optimal Dialect Compilation Passes

> **v1 scope (D-06, amended by D-19):** the Claude and Gemini passes ship in v1, plus the chat-completions **compat pass** (§2.2). The OpenAI Responses and Local/DeepSeek columns remain the design of record for later.

| IPR Component | **Anthropic Claude Pass** (`Opus` / `Sonnet` / `Haiku`) | **Google Gemini Pass** (`Pro` / `Flash` / `Flash-Lite`) | **OpenAI Responses Pass** (`o3` / `o4-mini` / `GPT-5`) | **Local / DeepSeek Pass** (`R1` / `Qwen` / `Llama`) |
| :--- | :--- | :--- | :--- | :--- |
| **System Structure** | Wraps sections in semantic XML tags (`<governance>`, `<persona>`, `<heuristics>`, `<context>`). | Maps to top-level `systemInstruction` parts; converts negative rules to affirmative directives where flagged. | Maps to `role: "developer"` with structured Markdown headers (`#`, `##`). | **Inlines** preamble into the first `user` turn (prevents DeepSeek R1 system-prompt degradation). |
| **Prompt Caching** | Injects `cache_control: {"type": "ephemeral"}` at breakpoints A (end of block 4) and B (latest turn). | Implicit prefix caching by default. Explicit `cachedContents` (billed per hour of storage) only when reference context $>32\text{K}$ tokens; the daemon owns its TTL and deletes it at task end. *(Deferred from v1, D-06 ratified 2026-10-23.)* | Automatic prefix caching (ensures blocks 1–4 remain byte-identical across turns). | KV-cache prefix reuse via `llama.cpp` / `vLLM` slot pinning. |
| **Thinking / CoT Control** | `thinking: { type: "enabled", budget_tokens: N }` (forces `temperature: 1.0` when $N > 0$; enables interleaved thinking). $N = 0$ **omits** `thinking` entirely, and $0 < N < 1024$ is clamped to $1024$ (the provider minimum). `max_tokens` must exceed $N$. | `thinkingConfig: { thinkingBudget: N, includeThoughts: true }` (supports $N=0$ on Flash). | `reasoning: { effort: "low"\|"medium"\|"high", summary: "auto" }`, `include: ["reasoning.encrypted_content"]`. | Native `<think>...</think>` generation; **strips** prior `<think>` blocks from history on subsequent turns. |
| **Tool Schema Sanitizer** | Full JSON Schema Draft 2020-12; coalesces parallel `tool_result` blocks into a single contiguous `user` turn. | Strips `additionalProperties`, `$ref` recursion, and unsupported union types; maps to `functionDeclarations`. | Enforces `strict: true` (`additionalProperties: false` on all objects; all fields in `required[]`, optional fields nullable). | Caps active bound tools at $\le 5$ per turn or enables GBNF grammar constraints. |


#### 2.1.1 Claude Platform Envelopes (Step 2; `specs/009` §3)
| Endpoint path | Request form | Notes |
| :--- | :--- | :--- |
| Direct API | Messages API | Reference behavior |
| AWS Bedrock | `InvokeModel` / `InvokeModelWithResponseStream` with an **Anthropic Messages body** (`anthropic_version`, platform beta flags) | **Never the Converse API,** which drops thinking signatures and cache control. Caching and thinking support are confirmed by the `specs/009` §6 probe. |
| Google Vertex AI | `rawPredict` / `streamRawPredict` with an Anthropic Messages body | Model and region come from the endpoint; caching and thinking support are probed |
| Native gateway | Messages API at `base_url` | Passthrough detected by probe; otherwise the endpoint is `gateway-compat` |

### 2.2 Compat Pass: OpenAI Chat Completions (v1, for `gateway-compat` and `codex`; D-19)
For gateways that expose only `/v1/chat/completions` (`specs/009` §3):

| IPR element | Mapping |
| :--- | :--- |
| Blocks 1–5 | A single `system` message, sections separated by Markdown headings, with interpolation escaping as in §2 |
| Turn history | `user` / `assistant` / `tool` messages; tool calls as `tool_calls[]` with string `arguments`; tool results as `role: "tool"` with `tool_call_id` |
| Reasoning blocks | **Dropped** when replaying. The reasoning text of the current turn may be kept as a read-only note in the next `user` message (as §3.1 does for foreign blocks); signatures are never sent |
| Tool schemas | `strict: true` rules as in the Responses pass; unsupported keywords stripped |
| Caching | None assumed. Cache-read tokens are recorded only if the gateway reports them |
| Usage | Taken from `usage` when present; otherwise estimated (`specs/005` §2.4) |

Compat endpoints are labeled **degraded** in the agents pane. The router prefers a native endpoint of the same family whenever one is allowed and healthy.

---

## 3. Canonical `ContentBlock` State & Cryptographic Signature Preservation

To satisfy `[H-003]` and `[REV-ARCH-02]`, every turn in an agent's execution trace is stored as an array of `ContentBlock` items:

```json
{
  "turn_index": 2,
  "role": "assistant",
  "provider": "anthropic",
  "endpoint_id": "bedrock-us",
  "model_id": "<resolved model id>",
  "blocks": [
    {
      "type": "thinking",
      "thought": "Checking if the socket buffer can overflow when 5 Council agents stream...",
      "replayable": true,
      "provider_meta": { "provider": "anthropic", "signature": "EqQBCgIYAhIM..." }
    },
    {
      "type": "redacted_thinking",
      "replayable": true,
      "provider_meta": { "provider": "anthropic", "data": "<opaque base64, echoed byte-for-byte>" }
    },
    {
      "type": "tool_call",
      "id": "toolu_01A09q90qw90lq917835lq9",
      "name": "ast_code_search",
      "arguments": { "symbol_or_pattern": "UnixStream", "scope_paths": ["src/"] }
    }
  ]
}
```
- `replayable: false` (with `signature_dropped_reason`) marks a persisted block whose text was redacted or compacted (`specs/005` §2.3). It is never sent with a signature.

### 3.1 Multi-Turn & Cross-Provider Failover Invariants
0. **Provider metadata on every block:** every `ContentBlock` variant (thinking, text, tool call) can carry `provider_meta` (for example a Gemini `thoughtSignature` on a thought part, not only on a function call). Blocks keep their exact intra-turn order, because some providers validate `parts[]` sequence on replay. The driver re-emits a turn's blocks byte-for-byte in their original order.
1. **Same-Model, Same-Endpoint Tool Loop:** signed reasoning is echoed **only** when the next request goes to the same `(provider, endpoint_id, model_id)` within the current unbroken tool loop, or when a `specs/009` §6 replay probe passed for that exact endpoint pair and model. In that case the driver **must** echo the exact `thinking` block with its `signature`, any `redacted_thinking` data byte-for-byte (Claude), the `thought_signature` on its part (Gemini), or the `encrypted_content` item (OpenAI). In every other case (a different endpoint, a **different model including a retry upscale**, or a non-replayable block) the block is downgraded as in rule 2.
2. **Mid-Task Cross-Provider Failover (or Retry Upscale Across Providers):** If Turn 1–2 ran on `Gemini Flash` and failed verification (or hit a `429`/`503`), and **Orchestrator** upscales Turn 3 to `Claude Opus`, the compiler **cannot** send Gemini's cryptographic `thought_signature` to Anthropic. Instead, the compiler converts foreign `thinking` blocks into read-only `<prior_reasoning_note>` text blocks **in the assistant turn**, with that tag escaped inside the text, or omits them, while preserving all `tool_call` and `tool_result` history cleanly. If a provider requires a signed reasoning block to continue an open tool loop and none is replayable, that single continuation call is sent with thinking disabled.
3. **Per-Provider History Rebuild:** Each request is compiled fresh from the canonical `ContentBlock[]` for its target provider. Signed reasoning blocks are echoed only for the provider that produced them and only within the current unbroken tool loop. Older same-provider reasoning that precedes a foreign turn is downgraded like any foreign block. A failover can only happen at a turn boundary, after every pending `tool_call` has its `tool_result`.
4. **Rate Limits Before Failover:** `429` and `529` responses are retried on the same provider with exponential backoff and jitter, honoring `retry-after`, up to a configured wall-clock limit. Only then does the Adapter fail over, and only to the next endpoint in the ratified `[access] order` within `allowed_endpoints` (`specs/009` §5). Agent-authored routing hints such as `routing_directive.fallback_provider` are advisory and can never select an endpoint outside that policy. Failover and backoff never count as a verification attempt in the retry ladder.
5. **Exhaustion Is Not a Rate Limit (002-A1, D-26):** a quota, subscription-window or budget exhaustion is not retried with backoff. The model is marked `exhausted` and the pool promotes the next eligible model (§4.1).

---

## 4. Orchestrator's Dynamic Model Scaler (`resolve_model_route`)

**Orchestrator** selects a model for each task by **fit, not by vendor**. It matches the task's required capabilities against every configured model in [`context/model-capabilities.md`](../context/model-capabilities.md), then picks the cheapest model that meets them at the needed tier. Providers are just how a model is reached; no rule here names one.

| Task signal | Capabilities required | Tier | Thinking budget (tokens) | Rationale |
| :--- | :--- | :--- | :--- | :--- |
| **Deterministic script wrapper, link check, Git sync** (`messenger`, `investigator`) | Reliable tool calling, low latency | `fast` | Model minimum (often `0`) | No reasoning ambiguity; minimize latency and tokens. |
| **Broad repo or literature cartography, >120K tokens** (`scout`) | Long effective context with strong needle recall; cheap cached input | `fast` by default (raised to `workhorse` when recall across a very long input matters) | `2,048 – 4,096` | Recall across very long inputs matters more than depth. |
| **Standard TDD implementation and refactoring** (`builder`) | Top tool-use reliability and code generation | `workhorse` | `2,048 – 4,096` | Many short tool loops; reliability dominates. |
| **Spec authoring, Council debate, threat modeling** (`architect`, `red-team`, `strategist`) | Deep reasoning; **seats drawn from ≥2 model families** | `workhorse` by default; `frontier` when the Orchestrator raises it for a task that needs it | `8,192 – 24,576` | Different families break shared training biases. |
| **Attempt 2 after a failed verification check (`[H-007]`)** | Same as the original task | One tier up; already at `frontier` → a **different family** | ≥2× prior budget (up to `32,000`) | Avoids repeating the same local minimum (`FM-1.3`). Full ladder: [`specs/003`](003-collaboration-and-council.md) §3.2. |

**Amended 2026-10-26 (`specs/035` D-14, D-15):** no role starts on the top tier. Every role starts on `workhorse` (Sonnet-class) or lower (`default_tier` in its `AGENT.md`; the scout, messenger and investigator on `fast`), and the Orchestrator raises a role for a task that needs it with `dispatch_agent`'s `tier`, naming `tier_reason`. It is never lowered below the default to save cost: that is what the default is for, and a model steps down only when the one it needs is unavailable. The operator can change a default (`/settings`, or by asking), and Delphi suggests it when the orchestrator keeps raising the same role (`specs/035` D-17..D-19). The retry ladder's upscale (`specs/003` §3.2) is the same idea after a failed attempt. The Tier column above is the default, not a ceiling.

*Example only (v1 config, which configures Claude and Gemini drivers):* the cartography row might resolve to a long-context Gemini model, the builder row to a Claude workhorse, and a Council to one frontier seat from each family. Adding a third family's driver changes only the capability matrix and config, never this table.

**Model configuration (`config.toml`):** tiers resolve per family, and every concrete model has catalog entries for limits and prices:
```toml
[models.claude]
fast = "<model id>"
workhorse = "<model id>"
frontier = "<model id>"

[models.catalog."<model id>"]
max_output_tokens = 64000
min_thinking_budget = 1024
max_thinking_budget = 32000
thinking_in_max_tokens = true         # Claude: budget counts inside max_tokens; Gemini: additive
input_usd_per_mtok = 0.0              # operator-maintained; negotiated rates per endpoint may override (specs/009 §8)
cache_read_usd_per_mtok = 0.0
cache_write_usd_per_mtok = 0.0
output_usd_per_mtok = 0.0             # thinking tokens are billed at the output rate
```
An endpoint's own `models` map overrides `[models.<family>]` for that endpoint (`specs/009` §2). Missing catalog prices make budget reservation impossible, so `doctor` reports a model without prices as `fail` once it is routable.

**Single-family setups:** when the ladder or a Council needs "a different family" and only one family is configured or allowed, a **different model of the same family** (another tier or version) is used instead, and the result is marked `homogeneous_retry: true` (`[H-008]`).

Tiers resolve to concrete model IDs only through this configuration. Thinking budgets are clamped to each model's `min_thinking_budget` and `max_thinking_budget` from the catalog. Some frontier models reject a budget of `0` (thinking cannot be disabled), so a `0` request is raised to the model's minimum rather than sent and rejected. Specs and envelopes never name model versions, so a model release doesn't make the specs stale.

### 4.1 Amendment 002-A1: Model Pool & Exhaustion Promotion (D-26; ratified by the operator 2026-10-24)

Roles ask for capabilities (§4); this section says what happens when the model that would serve them runs out.

**The pool.** `[routing.pool]` lists configured models in preference order. A model ID expands to every allowed endpoint that serves it, in the ratified `[access]` order. **State is kept per `(endpoint_id, model_id)`**, not per model: the same model behind a direct API, Bedrock and a subscription harness has separate quotas. Each entry has a runtime state kept by the daemon (not in team-tracked files):

| State | Meaning | Leaves the state when |
| :--- | :--- | :--- |
| `available` | Usable now | n/a |
| `cooling_down` | Rate limited (`429`/`529`) | `retry-after` or the backoff limit passes (§3.1 rule 4) |
| `exhausted` | Quota, subscription window or budget used up | A known reset time passes, or a capped probe call succeeds (re-probe after 15 minutes, doubling to 4 hours) |

**Detecting exhaustion (classifier).** A pure function over the provider's reply, with rules applied in order:
1. **Explicit signal** → `exhausted`, with the reset time parsed from the header or message when present: a billing error (`402`), a spend-cap or spend-limit reply, a harness `rate_limit_event` with `status = rejected`, a CLI error such as `RESOURCE_EXHAUSTED` or "quota reached" with a reset duration, or the daemon's own reservation failing against a per-model cap. A harness `utilization` figure alone is not a signal: utilization is not rejection.
2. **Long `retry-after`**: a wait longer than 15 minutes → `exhausted`, with `reset_at = now + retry_after`. A CLI's own "retryable" flag is not trusted.
3. **Persistent throttling**: the same `(endpoint_id, model_id)` throttled on 3 consecutive attempts spread over at least 10 minutes → `exhausted` with no reset time. This is the backstop for providers that report a spent quota as an ordinary rate limit (Bedrock, the Gemini API).
4. **Anything else stays a throttle** (`cooling_down`, today's behavior). An unrecognised error never becomes `exhausted` by guess: a wrong early promotion costs a model switch that a re-probe undoes, while a missed exhaustion only costs the existing bounded retry.

Both thresholds are configuration constants. Exhaustion is recorded as `model.exhausted` with the reason, the reset time if known, and the redacted raw error text, so a wrong classification can be corrected from evidence.

**Primary is a runtime role.** For each request, `resolve_model_route` filters the pool to *eligible* models (tier or better, write tools and the approval bridge if the role mutates, enough context, a priced catalog entry, an endpoint inside `allowed_endpoints`) and takes the first `available` one. The rule applies at every dispatch, so when the previous primary is exhausted the next model simply becomes the primary and nothing else in the mission changes.

**How candidates are ordered (ratified 2026-10-24, with `resolve_route`).**
1. *Hard requirements* are checked first and are never traded away: the endpoint is allowed; a role that mutates needs an endpoint with an approval bridge (a harness has one only if it is `claude`); a known context window must be large enough (an unknown window never counts as too small); a call must be priceable from the catalog or metered by a subscription.
2. *Preferences* order the rest: pairs outside the author's family, then the role's usual family, then the endpoint order, then pool order. **Without an explicit `[routing.pool] order`, the ratified `[access]` endpoint order decides within a tier**, exactly as the engine walks endpoints today, because the default pool is tier-major and says nothing about which endpoint to try first. An explicit `order` overrides it.
3. *Substitutes*: **the closest tier wins**, so an equal tier on another family beats a higher tier on the usual family (cheaper, and the family was only a preference); a higher tier is used only when no equal one is usable. **Clarified 2026-10-26 by `specs/035` D-9:** at one tier the model's own lineage is preferred, and a step *down* (a lesser tier, a shorter window, a reduced local model) is preceded by a save-point and goes down within the model's lineage first (Opus, Sonnet, Haiku) before another lineage; an equal tier on another family still takes over silently. A reduced (local) model is never a peer.
4. *Tiers a model serves*: an endpoint can map one model to several tiers (a subscription with a single model). Such a pair counts as the wanted tier whenever it serves it.

**Mid-task promotion.** If the model serving an in-flight span is exhausted:
1. Finish or abandon pending tool calls so every `tool_call` has a `tool_result` (§3.1 rule 3).
2. Compile the canonical `ContentBlock[]` for the next eligible model (§3.1 rule 2). Signed reasoning is not carried across models.
3. Continue from the worktree and scratchpad state, and emit `model.promoted {from, to, reason}`.
4. Promotion is not a verification attempt, does not use the retry ladder, and goes through the same budget reservation as any dispatch.

Promotion prefers a model whose reasoning is replayable from the failed one (same endpoint family, §3.1 rule 1), then another family.

**A harness is a text-only method (ratified 2026-10-25).** A subscription harness runs the span in the CLI, which has none of Delphi's tools: the role answers in text. When a role that normally has tools (the Orchestrator dispatches, the Architect writes specs) is served by a harness, whether as its configured order or as a fallback, that is **not** treated as a capability loss needing the operator's confirmation: listing the harness in `allowed_endpoints` is the consent. It is shown, not asked about: the `harness.fallback` event says the role is text-only there. The weaker-model confirmation above is about model capability, not about the method.

**Preferences degrade, constraints do not.**
- *Preferences:* `[H-007]`/`[H-008]` family separation, the "≥2 families" Council rule, long-context routing and tier choice. If only one family or tier is left, the request degrades (a different tier of the same family, then a fresh-context pass of the same model) and the result is marked `homogeneous` or `degraded_tier`.
- *Constraints:* taint rules, approvals, `[access]` endpoint policy, budgets, and the read-only limit of harnesses without an approval bridge (spec 009 §7B). Promotion never relaxes these.
- If no model meets the hard requirements, the task becomes `blocked: no_model` (reset times in the event) and resumes when one returns. It neither fails nor runs on an ineligible model.

**Targets and confirmation.** Neither this spec nor `context/model-capabilities.md` assigns a role to a named model; examples there are defaults. Each role may have a *target model* (`[routing.targets]`, otherwise the first pool entry that is eligible). Delphi tries to satisfy the target and otherwise substitutes:
1. **Target available:** use it.
2. **Target unavailable, a *similar* model exists** (eligible, and at least the target's tier with no shorter context): substitute automatically and emit `model.promoted`.
3. **Only *weaker* eligible models exist:** do not stop. Emit `model.degraded_confirm` (an approval card naming the target, the substitute and what is lost). The span runs on the substitute only after the operator confirms; an explicit decline waits for the target's reset. **No answer is not a no (ratified 2026-10-24):** the card waits `[routing] degrade_prompt_secs` (default 5 minutes); if nobody answers, the task looks again (the target may be back, or another substitute may be) and asks again if it still must. Silence never counts as consent, so an unattended run keeps looking instead of downgrading. Confirmation covers that task, not the mission. Confirmations and declines are recorded in the mission log (`model.degraded_confirm`) and **survive a daemon restart within the same session (the same mission)**: a resumed task is not asked again. A new mission asks afresh. A bound on the total wait is `[routing] max_park_secs`, counted from when the task first had to wait, across repeated asks.
4. **No eligible model:** `blocked: no_model` as above.

**Tests (when implemented):**
1. Exhaustion of the primary mid-span promotes at a turn boundary with no orphaned tool call.
2. Cross-provider promotion downgrades foreign signatures.
3. A read-only harness is never promoted into a mutating role.
4. Promotion never selects an endpoint outside `allowed_endpoints`.
5. With one family left a Council runs `homogeneous` instead of blocking.
6. With no eligible model the task parks and resumes.
6a. A similar substitute runs without a prompt; a weaker one raises `model.degraded_confirm` and does not run until confirmed, and declining waits for the target.
7. Promotion does not consume a retry attempt.

---

## 5. Headless CLI Harness Drivers (`CLIHarnessDriver`)

> **Status: v1, roadmap Step 3 (D-19 reverses the D-06 deferral).** The operating conditions are in [`specs/009`](009-model-access-and-auth.md) §7. They close the gaps originally listed here:
> - `--permission-prompt-tool` exists only for `claude`; `gemini` and `codex` need separate, equivalent permission bridges.
> - Harnesses compile their own prompts, bypassing the IPR (`[REV-ARCH-02]`) and the frozen boot snapshot.
> - Harnesses run their own shells, so their tool use goes through the approval bridge with span taint enforced there; the OS sandbox is optional (D-24, `specs/009` §7B).

When configured, **Builder** (or **Investigator**) can delegate execution to an installed CLI harness (`claude`, `gemini`, `codex`) inside an isolated Git worktree (`.delphi/worktrees/<task-id>/`):
1. **Invocation:** Spawns subprocess in headless JSONL mode (`claude -p ... --output-format stream-json` or `gemini -p ... --output-format stream-json` or `codex app-server`).
2. **Permission Bridging to the operator:** Binds Delphi's local MCP server (`--mcp-config .delphi/run/mcp.json` and `--permission-prompt-tool mcp__delphi__request_approval`) so any destructive command attempted by the CLI harness pauses and triggers an approval modal in the **console**.
   *Corrected by `specs/137` §5.1 item 4 (slice W):* the flag named above is stale. The `claude` driver passes `--permission-prompt-tool stdio` and answers each `can_use_tool` control request on the CLI's own stdin (`crates/delphi-engine/src/harness.rs`, spec 009 §7B); there is no `mcp__delphi__request_approval` tool. `agy` has no permission bridge. A harness seat's own shell runs outside Delphi's sandbox (`specs/137` §4.4).
3. **Telemetry Normalization:** Parses stdout JSONL lines into Delphi `EventEnvelope` items (`agent.thinking.delta`, `agent.tool.start`, `agent.cost.update`) so the **Narrator** narrator window visualizes external CLI harnesses identically to native API calls.

---

## 6. Verification Plan
1. **Round-Trip Signature Replay Test:** Mock SSE streams for Claude 4 (`thinking` + `signature` + `tool_use`) and Gemini 3 (`functionCall` + `thoughtSignature`), verifying byte-exact round-trip in the subsequent `tool_result` request payload.
2. **Cross-Provider Failover Test:** Simulate a `529 Overloaded` error on Anthropic mid-tool-loop and verify seamless failover to Google Gemini with foreign thinking blocks safely sanitized.
3. **One-Strike Upscale Test:** Simulate a failed `Builder` test run on the `workhorse` tier (`thinking: 1024`) and verify `Orchestrator`'s retry dispatcher upgrades the `routing_directive` per the ladder in `specs/003` §3.2.
4. **Record/Replay Fixtures:** All driver tests run against recorded provider SSE streams (fixtures committed under `tests/fixtures/providers/`), so CI is deterministic and spends no tokens. A separate opt-in `live` suite re-records the fixtures.
5. **Cache Stability Test:** Activate a skill mid-task and verify the bytes before breakpoint A are unchanged (the cache-read token count stays non-zero on the next turn).
6. **Rate-Limit Test:** A `429` with `retry-after: 2` is retried on the same provider after at least 2 s, and the attempt counter does not advance.
7. **Endpoint-Scoped Signature Test:** a tool loop on `corp-gateway` that then fails over to `bedrock-us` (same model family) downgrades prior reasoning instead of echoing signatures. A retry upscale to a different model also downgrades. A loop staying on one endpoint and model echoes byte-exact.
8. **Channel Test:** no Block 5 slice or tool result ever appears in the `system` channel. A slice containing `</context>` can't close the section, and a Rust snippet with `Vec<T>` and `&&` reaches the model unchanged.
9. **Block 5 Taint Test:** a parent span passing only a pointer to `vendor/x.rs` ($L_0$) yields a child span whose `external_ceiling` is $L_0$ before its first turn. A pointer to another role's memory is refused by the read guard.
