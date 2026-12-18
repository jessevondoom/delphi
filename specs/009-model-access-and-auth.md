---
id: spec-009-model-access-and-auth
title: "009: Model Access Paths, Endpoints & Authentication"
author: architect
timestamp: 2026-10-23T21:15:00Z
status: approved   # by the operator, 2026-10-23, after Council 003
approved_by: operator (2026-10-23, after Council 003; 009-A4 approved 2026-12-18, PR #1306, at e7dc44ba1c7c, "approve them once they're cleared by @[red-team]")   # line added on the operator's words, 2026-12-18
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: user_ratified
confidence: high
source_mission: 2026-10-23-foundational-design
tags: [spec, auth, providers]
---

# Spec 009: Model Access Paths, Endpoints & Authentication

> **Amendment 009-A4 (approved 2026-12-18 by the operator, §10):** an unratified edit to a pinned key is named in the host brief and the error log, with `/ratify` to review it; no card is raised.

## 1. Scope & Objectives
How Delphi reaches a model and proves it is allowed to. Decision **D-19**: every setup below is required in v1, and direct API keys are treated as the *least* common configuration, not the default.

1. **Access paths:** direct API, cloud platform (AWS Bedrock, Google Vertex AI), enterprise gateway, and subscription CLI (harness).
2. **Endpoints:** named, ratified ways of reaching a model family, each with its own credential source and probed capabilities.
3. **Credential sources:** delegated wherever possible, so Delphi rarely holds a secret.
4. **Policy:** endpoint selection, failover and the residency pin, applied to **all** model traffic.
5. **Harness mode** for subscription users, and the containment it runs under (§7).

### 1.1 Non-Goals
- Dialect compilation and signature handling (`specs/002`). This spec decides *where* a request goes and *how it authenticates*. 002 decides *what* is sent, including the compat dialect (`specs/002` §2.2).
- Running a local model server.

### 1.2 Phase Mapping
| Roadmap step | Delivers |
| :--- | :--- |
| **2** | §5 endpoint config, selection, failover and pinning; credential sources `keychain`, `env`, `command`, `aws`, `gcloud-adc`; Claude through **direct API, Bedrock, Vertex and native gateways**; §4 redaction; §8 ledger columns; tests 1–4, 6, 10 |
| **3** | Gemini (direct API, Vertex); `gateway-compat` (`specs/002` §2.2); `oauth2` device-code and client credentials (`delphi auth login`); §6 active probing; then, once the Step 3 sandbox exists, §7 harness mode for `claude`, `gemini`, `codex` with the egress proxy and approval bridge; tests 5, 7–9, 11–14 |
| **Later** | Direct OpenAI API driver; more platforms (for example Azure) as endpoint types |

All four access paths ship within v1 (Steps 2–3). Step 2 already serves cloud-platform and gateway operators, because the `command:` helper and the cloud credential chains cover corporate SSO.

### 1.3 Simpler Alternative Considered
- **Alternative A: API keys only.** Rejected by the operator. Most real setups are cloud platforms, corporate gateways with SSO, or subscriptions.
- **Alternative B: route everything through one proxy** (for example LiteLLM in OpenAI format). Rejected as the *only* path: it drops reasoning signatures and explicit caching (`[H-003]`) and adds a server. Kept as one supported option (`gateway-compat`).

---

## 2. Model: Family → Endpoint → Credential
- A **model family** is reached through one or more **endpoints**. Diversity rules (`[H-001]`) count families, never endpoints: Claude through Bedrock and through Anthropic's API is one family.
- Routing (`specs/002` §4) chooses a *model* by fit. This spec chooses the *endpoint* for that model by policy (§5).
- **Model IDs:** an endpoint's own `models` map takes precedence. The global `[models]` tier map in `config.toml` is the fallback for endpoints that omit one.

---

## 3. Access Paths

| Path | Examples | Transport & dialect | Fidelity | Credential sources (§4) |
| :--- | :--- | :--- | :--- | :--- |
| **Direct API** | Anthropic API, Google AI (Gemini API) | Native HTTPS, native dialect | Full | keychain, env |
| **Cloud platform** | AWS Bedrock, Google Vertex AI | Platform SDK/HTTPS; native model dialect inside the platform envelope | Full, as probed (§6) | AWS SDK default chain (SSO profiles, assumed roles, instance roles); Google ADC (user login, service account, workload identity) |
| **Gateway, native passthrough** | Corporate LLM gateways forwarding Anthropic- or Gemini-format requests unchanged | HTTPS to `base_url`; native dialect | Full, if the probe confirms passthrough | keychain header, `oauth2`, `command` |
| **Gateway, compat** | Gateways exposing only `/v1/chat/completions` | OpenAI chat-completions dialect (`specs/002` §2.2) | **Degraded:** tools work; reasoning signatures don't carry across turns; cache breakpoints may be ignored. The agents pane shows a badge. | same as above |
| **Subscription CLI (harness)** | `claude`, `gemini`, `codex`, signed in to the operator's subscription | Subprocess, stream-JSON | **Delegated:** the CLI runs its own loop under §7 containment | owned by the CLI; Delphi never reads it |

### 3.1 v1 Support Matrix
| Family | Direct API | Bedrock | Vertex | Gateway (native) | Gateway (compat) | Harness |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| Claude | ✅ (2) | ✅ (2) | ✅ (2) | ✅ (2) | ✅ (3) | ✅ `claude` (3) |
| Gemini | ✅ (3) | — | ✅ (3) | ✅ (3) | ✅ (3) | ✅ `gemini` (3) |
| OpenAI (GPT/Codex) | — (later) | — | — | — | ✅ (3) | ✅ `codex` (3) |

The number in parentheses is the roadmap step.

---

## 4. Credential Sources

| `credential` | What Delphi stores | Notes |
| :--- | :--- | :--- |
| `keychain:<name>` | A static key or header value in macOS Keychain / Linux Secret Service | API keys and gateway tokens |
| `env:<VAR>` | Nothing | Read at call time |
| `aws:<profile>` | Nothing | AWS SDK default chain (`aws sso login`, assumed roles, instance roles) |
| `gcloud-adc` / `gcloud-sa:<keychain-ref>` | Nothing, or a keychain reference | Google Application Default Credentials |
| `oauth2:<auth-name>` | Refresh token (and any client secret), in the keychain only | Configured by an `[auth.<name>]` block (§4.1). Access tokens stay in memory and are refreshed before expiry. |
| `command:<argv>` | Nothing | Exec credential helper that prints `{"token": "...", "expires_at": "..."}`. It plugs in corporate SSO tooling without Delphi implementing each identity provider. Its stderr is never logged raw. |
| `harness-login` | Nothing | The official CLI authenticates itself (`claude login`, and so on) |
| `none` | Nothing | A local server with no login (Ollama). Valid only on a `gateway-compat` endpoint whose `base_url` is `http://localhost`, `127.0.0.1` or `[::1]`; validation refuses it anywhere else, and no `authorization` header is sent. |

### 4.1 `[auth.<name>]` Schema (OAuth2)
```toml
[auth.corp-okta]
flow = "device_code"                  # device_code | client_credentials | loopback_pkce
issuer = "https://idp.example.com"    # OIDC discovery; or token_url + device_authorization_url
client_id = "<per-organization client id>"   # supplied by the operator's IdP admin; Delphi ships none
scopes = ["llm.invoke"]
audience = "llm-gateway"              # optional
client_secret = "keychain:corp-okta-secret"  # client_credentials (or a confidential PKCE client); keychain reference, never inline
# token_url / device_authorization_url / authorization_url   # override OIDC discovery; https only
# redirect_port = 8765                  # loopback_pkce: the fixed port registered with the provider
```

`delphi auth login <name> [--manual]`, `delphi auth status` and `delphi auth logout <name>` read the **ratified** blocks (a local edit cannot redirect a login). Login stores one thing: the refresh token, in Delphi's own keychain entry `oauth2.<name>` (`service=delphi`), written through the system tool's standard input so it never appears on a command line. `loopback_pkce` binds `127.0.0.1`, checks `Host` and fetch metadata, requires a 256-bit `state`, and falls back to pasting the redirect URL with `--manual`. A revoked token (`invalid_grant`) removes the entry and pauses the call with `re-authenticate <endpoint>`; an unreachable provider does not.

### 4.2 Credential Invariants
1. **Never on disk.** Delphi never writes a credential to any file: not config, logs or `events.jsonl`. The only exception is keychain entries it created.
2. **Never another tool's.** Delphi never reads, copies or reuses another tool's stored credentials (CLI session files, browser cookies, SDK caches).
3. **Never in agent context.** Credentials are resolved by the daemon at call time and never enter an agent's context, tool results or `HandoffEnvelope`.
4. **Literal redaction:** every *runtime-resolved* credential value (keychain, env, AWS/STS, Google tokens, OAuth access tokens, helper output, secret `headers`) is registered with the event redactor (`specs/005` §2.3) as a literal, for its lifetime. Error bodies and helper stderr are therefore masked even when the token has no recognizable format.
5. **Expiry mid-task:** the call pauses and the console shows `re-authenticate <endpoint>`. It never fails over to an endpoint outside the policy (§5).

---

## 5. Endpoint Configuration, Selection & Policy

```toml
[[endpoints]]
id = "bedrock-us"
family = "claude"
path = "cloud"                    # api | cloud | gateway-native | gateway-compat | harness
platform = "bedrock"
region = "us-east-1"
credential = "aws:work-sso"
models = { workhorse = "<bedrock model id>", frontier = "<bedrock model id>" }   # overrides global [models]

[[endpoints]]
id = "corp-gateway"
family = "claude"
path = "gateway-native"
base_url = "https://llm-gateway.example.internal/anthropic"
credential = "oauth2:corp-okta"
headers = { "X-Cost-Center" = "eng-123" }

[[endpoints]]
id = "claude-sub"
family = "claude"
path = "harness"
harness = "claude"
credential = "harness-login"
cost_model = "subscription"

[access]
order = { claude = ["corp-gateway", "bedrock-us", "claude-sub"] }
allowed_endpoints = ["corp-gateway", "bedrock-us", "claude-sub"]   # compliance pin
```

- **The pin applies to all model traffic:** primary selection, failover, per-role overrides, capability probes (§6) and `doctor`. A request is sent only to an endpoint in `allowed_endpoints`. When every allowed endpoint is down, the task waits or escalates; it never leaves the allowed set.
- **Gemini endpoints:** `family = "gemini"` with `path = "api"` (Developer API, `x-goog-api-key` header), `"gateway-native"` (Bearer) or `"cloud"` with `platform = "vertex"` (publisher `google`, Bearer). Bedrock does not serve Gemini. A role is served by Claude unless `[access] role_family = { <role> = "gemini" }` says otherwise (or a handoff's `routing_directive.model_family` does); failover never crosses families, because reasoning signatures and tool formats are not portable. `role_family` is part of the ratified `[access]` block.
- **Local fallback (Ollama):** `family = "local"`, `path = "gateway-compat"`, `base_url = "http://localhost:11434"`, `credential = "none"`, `cost_model = "local"` (exempt from the no-prices warning; the model still needs a `[models.catalog]` entry). It runs over the degraded chat-completions pass (`specs/002` §2.2), so it is slow and has no reasoning continuity, but it costs nothing and cannot be exhausted. A family declared last is reached last, so declaring `ollama` after the paid endpoints makes it the fallback when they are spent; `[access] role_family = { <role> = "local" }` pins a role to it. `delphi setup` offers it when Ollama answers on `localhost:11434`. Like every endpoint it is in the ratified blocks.
- **No cross-origin redirects:** HTTP redirects to a different scheme, host or port than the endpoint's `base_url` are refused, never followed with credentials attached.
- **Configuration is ratified:** the `[[endpoints]]`, `[access]`, `[auth.*]` and `[harness.*]` blocks of `config.toml` are hashed in `local/ratified.lock` (`specs/006` §3.1). Any change to a `command:` credential, `base_url`, `headers`, `allowed_endpoints`, `order` or `[auth.*]` is staged as a **Red-tier** proposal and doesn't take effect until ratified. A local process that edits the config therefore can't inject a helper command or move traffic.
- **Signatures across endpoints:** reasoning blocks are treated as foreign when a turn moves between endpoints (`specs/002` §3.1), unless an explicit `E1 → E2` replay probe (§6) passed for that ordered pair.

---

## 6. Capability Probing
`delphi endpoints test [id] [--probe]` sends a **minimal, capped** probe suite to allowed endpoints only. Each probe has a token cap, for example ≤ 2K tokens per endpoint. For each endpoint × model it records:
- authentication OK and expiry;
- tool calling;
- reasoning, and whether signatures round-trip within the endpoint and, for configured pairs, from `E1` to `E2`;
- explicit caching (whether cache-read tokens are reported);
- effective context and output limits;
- whether usage is reported;
- for gateways: native passthrough vs compat, detected rather than assumed.

Probes run in order (plain reply and usage; forced tool call with the model's minimum thinking budget; the tool result sent back with signed reasoning replayed) and stop at the first failure that makes the rest meaningless. Prompt caching, context limits and `E1 → E2` replay are not probed in v1 and are recorded as such. Results are stored in Zone 3 (`local/endpoint-capabilities.json`; the `state.db` mirror is deferred) with a 24-hour TTL. They are **never** written to the team-tracked `context/model-capabilities.md`, which holds only static per-family defaults. `doctor` reads cached results and probes only with `--probe`, which keeps it offline and free by default. Routing uses probed features, not vendor assumptions.

---

## 7. Harness Mode (Subscription CLIs)

The harness runs its own agent loop, so Delphi can't see its internal reads or tool calls. **D-24 (2026-10-24) made the OS sandbox optional.** Two profiles exist. The **default profile (§7B)** runs the operator's own CLI as their process, with the CLI's approval requests routed to Delphi's broker, as Claude Code is normally used. The **strict profile** (`[harness.<name>] profile = "strict"`) keeps conditions 2, 3, 4 and 8 below and needs the sandbox. Conditions 1, 5, 6, 7, 9 and 10 apply to both.

1. **Official binary, operator-owned.** Delphi launches the operator's installed `claude`, `gemini` or `codex` binary as the operator's own process. It never extracts tokens or calls subscription backends directly. `doctor` shows a one-time notice that each provider's terms govern automated use of a subscription.
2. **Strict profile only: sandboxed, for every task type** (code, discovery, Council). No sandbox means no strict harness.
3. **Strict profile only. Filesystem (deny-by-default for reads *and* writes):**
   - **Read and write:** only the task worktree, minus any `.git` path segment (`specs/001` §2.2), plus a fresh **ephemeral per-task state dir** used as the CLI's session and cache home.
   - **Read-only:** the CLI's credential file(s), exposed at the path that CLI expects. Delphi itself still never reads them.
   - **Not visible:** the operator's real `~/.claude`, `~/.gemini` or `~/.codex` directories. A harness can't plant persistent hooks, plugins or MCP servers on the host. `$DELPHI_HOME` (including `run/`, `state.db`, `operator/`) and everything else under `$HOME` (`~/.ssh`, `~/.aws`, and so on) are also hidden.
4. **Strict profile only. Network:** no direct egress. All traffic goes through a **daemon-run local CONNECT proxy** (`HTTPS_PROXY`). It allows only the endpoint's configured provider hosts (by CONNECT target and SNI) and logs every denied attempt. Hostname filtering is done by the proxy because the OS sandboxes can't filter by hostname.
5. **Environment:** the process gets an explicit allowlisted environment (no inherited `AWS_*`, `GITHUB_TOKEN`, and so on). It is launched with flags that disable user-global hooks, plugins and non-Delphi MCP servers.
6. **Approvals:** where the CLI supports a permission-prompt tool, it connects to a **per-span MCP socket** inside its ephemeral state dir. The socket carries a single-use token bound to `(span_id, role, external_ceiling)` and exposes only `request_approval`, so one span can't speak for another. Requests go through the normal approval broker and tier rules.
7. **No bridge, or a non-builder role:**
   - Where a CLI has no permission bridge, it runs with tools in their most restrictive mode, and its file changes come back only as a worktree diff.
   - Council seats and non-builder roles always run with a **read-only worktree and CLI tools disabled**, and return structured output only.
   - Every returned diff goes through the merge-gate classifier: any `.git` or `host_exec_paths` match is **Red**, the rest is Amber.
8. **Taint clamp** (strict profile; §7B has the default-profile rule): before launch, the span's `external_ceiling` is clamped to the **minimum provenance tier of every file the sandbox exposes** (`specs/001` §5.1). Launch is refused if that is $\le L_1$. Harness output is stamped `min(L3, ceiling)`. Delphi can't see what the harness read internally, so the clamp assumes it read everything it could.
9. **Prompt injection, per harness:** a table in config (`[harness.<name>]`) records how governance, the role manifest, the persona slot and the `HandoffEnvelope` are passed: an append-system-prompt flag where available, otherwise a context file. Context files are written only to the ephemeral state dir, or are listed in the worktree's `info/exclude` and stripped from every merge diff. A test verifies that no merge diff contains them. The CLI's own built-in instructions stay outside Delphi's control; this is an accepted, documented deviation from `[REV-ARCH-02]`.
10. **Budget, enforced live:**
    - Harness usage comes from the CLI's reported usage when present (`usage_source = reported`); otherwise it is estimated as `ceil(utf8_bytes / 4)` of stream input and output (`estimated`).
    - `cost_model = "subscription"` endpoints are capped by `subscription_budget_tokens` (default 500,000 per mission, 2,000,000 per Council) and by `max_turn_budget`.
    - The daemon reserves worst-case tokens before launch, meters the stream as it runs, and **kills the subprocess** on any breach, then escalates.

### 7B. Default Profile: the Operator's CLI with an Approval Bridge (D-24)
The sandbox is optional, and by default the harness is the operator's own `claude` or `gemini` process, launched the way Claude Code is normally used.
- **Why this is acceptable:** the controls that matter were never the sandbox alone. They are the taint-gated action table (`specs/001` §5.2), the approval cards, the merge gates and the host-execution badge, and none of them depend on it. What the sandbox added was confinement of a command that the operator had already approved; without it, the approval card is the boundary (the accepted residual risk in D-24).
- **Credentials:** the CLI reads its own login (Keychain or credential file) as usual. Delphi still never reads, copies or stores it (§4.2). This removes the macOS Keychain obstacle found in the sandboxed experiment (`missions/2026-10-23-foundational-design/step-3-plan.md`, M3 findings).
- **Claude launch (verified by the 2026-10-24 spike, CLI 2.1.310):** `claude -p --input-format stream-json --output-format stream-json --verbose --permission-prompt-tool stdio --permission-mode manual --no-session-persistence --setting-sources "" --strict-mcp-config --model <resolved> --append-system-prompt <governance and role>`, working directory the task worktree. **`--permission-prompt-tool stdio` is the flag that turns the bridge on:** `--permission-prompts host` alone leaves every prompt auto-denied with a `permission_denied` system message. `--setting-sources ""` and `--strict-mcp-config` keep the operator's user hooks, plugins and MCP servers out (condition 5; the earlier unsandboxed run with these flags worked). Do not use `--bare`: it skips the keychain read the login needs.
- **Approval bridge:** with `--permission-prompts host` every tool permission request reaches Delphi on the stream instead of a terminal. Delphi answers through the broker with the same rules as its own tools: reads inside the worktree Green; edits and writes per the permission mode; `Bash` by the `[exec]` policy (`deny`, `allow`, the read-only list, otherwise a card); anything outside the worktree, on a `.git` segment, or outbound (`WebFetch`, `WebSearch`) is a card or a denial. **Wire format (verified):** Delphi writes one JSON line per message to stdin. The user turn is `{"type":"user","message":{"role":"user","content":"..."}}`. When a tool needs permission the CLI emits `{"type":"control_request","request_id":ID,"request":{"subtype":"can_use_tool","tool_name":"Bash","input":{...},"tool_use_id":...,"description":...,"blocked_path":...,"permission_suggestions":[...]}}` on stdout. Delphi answers on stdin with `{"type":"control_response","response":{"subtype":"success","request_id":ID,"response":{"behavior":"allow","updatedInput":<input>}}}` or `{"behavior":"deny","message":"..."}`; the deny message becomes the tool result the model sees, and a denied command does not run (both tested). **Delphi must ignore `permission_suggestions`** (they would add rules to the operator's settings or switch the permission mode) and never send `updatedPermissions`. The final `result` message carries `total_cost_usd` and `usage`, and a `rate_limit_event` shows the subscription window (`utilization` of the seven-day limit), which is the metering source for `usage_source = reported`. Observations: the CLI's own read-only commands (`ls`) run without a request, so Delphi's bridge sees only what the CLI would ask about; edits under `~/.claude/` are refused as "sensitive" without a request (a worktree must not live there); the init message shows no user MCP servers and only built-in plugins with the isolation flags. A call costs about two cents. The fallback of condition 6 (a per-span MCP `request_approval` tool) is not needed.
- **Non-builder roles and Council seats:** `--tools ""`, structured output only. After the run, `git status` in the worktree must be clean; any change discards the run and escalates. This replaces "read-only worktree", which cannot be enforced without a sandbox.
- **Builder:** tools on, through the bridge; file changes land in the worktree and come back as a worktree diff through the merge gates like any other build.
- **Environment:** an allowlist (`PATH`, `HOME`, locale, toolchain homes) so the CLI finds its login while `AWS_*`, tokens and the like are not passed.
- **Taint clamp (replaces condition 8 here):** the ceiling is clamped to the minimum tier of the files in the worktree and the handoff's pointers. A read outside the worktree that the operator approves lowers the ceiling by that file's tier. Launch is refused if the clamp is L1 or lower, as before.
- **Gemini: the harness is `agy`, not the Gemini CLI.** The Gemini CLI now refuses personal Google sign-in ("migrate to the Antigravity suite"; `gemini --acp` fails at `authenticate`, 2026-10-24), so the Gemini subscription's CLI is `agy` (Antigravity). Spike findings (agy 1.4.6): `agy --input-format stream-json --output-format stream-json --print=` reads `{"event":"user","message":{"content":"..."}}` lines on stdin and emits `init`, `step_update` (user input, agent response deltas with `usage`, tool steps) and `result` (status, response, usage, `denied_actions`). **It has no approval bridge:** headless mode auto-denies or hangs on any action that needs permission (an allow-rule in its own `settings.json` would be the only way to grant one, and Delphi does not edit the operator's CLI settings). **Its tools cannot be turned off** (60 tools including browser tools), and it reads any file the operator can (`read_file /etc/hosts`, `ls ~` both ran), writing a plan artifact into its own state directory even in plan mode. So the agy harness is limited to **read-only roles and Council seats**, in an empty working directory; a Builder on it is refused (and falls back to an API endpoint if there is one). Because it can have read anything, **the span is tainted L0 from the start**: its output is advice and can never satisfy a gate or drive an action. `git status` of every registered project must be unchanged after the run, otherwise the output is discarded. `gemini --acp` (ACP, with a real permission request) would be the better bridge if Google restores personal sign-in for it. A `harness = "gemini"` endpoint is accepted by the config but reports that it is unsupported.
- **Failover (as built):** the ratified order decides the first method. If a harness cannot finish a span **and has not acted yet** (it could not start, exited without a result, was not signed in, hit a rate limit, stopped responding, or is a role it cannot serve) the same span is tried by the family's API endpoints, with a `harness.fallback` event. If the CLI had already used a tool, it is not retried by another method, because that could repeat a side effect: the task escalates. In the other direction, when every API endpoint of the family is throttled or unavailable and the family has a harness endpoint, the harness takes the span (`harness.fallback`, from `api`). A token-cap breach never falls back. Resuming a harness's own session after a daemon restart is deliberately not built (Delphi resumes the task; the CLI starts again); it is a possible later feature.
- **Doctor and probes:** `delphi doctor` check 10 runs `claude --version` and `claude auth status --json` (installed, signed in, plan; the email is never printed) and `agy --version`; missing or signed-out CLIs warn, or fail under `--require-providers`. `delphi endpoints test --probe` makes one capped, tool-less call per harness endpoint and records sign-in, reported usage and the subscription window utilization.
- **Connectors stay off** (D-22): the same flags disable the CLI's own MCP servers and connectors.
- **As built (Step 3):** a family whose first allowed endpoint has `path = "harness"` and `harness = "claude"` runs the whole span in the CLI (`harness.rs`, `harness_run.rs`). A role without a worktree gets an empty directory and no tools, so it sees only its prompt; this is stricter than the clean-worktree check and needs none. A Builder runs in its task worktree with every permission request decided by the rules above (`Bash` by the `[exec]` policy, judged as a shell string: any syntax beyond plain words and quotes always asks and never matches an allow rule; deny rules see every segment). Git hooks and config are checked and restored after every tool result. Files the run changes take the span's tier. The span is capped at `[harness] subscription_budget_tokens` (default 500,000, counting input, cache writes and output but **not cache reads**, which repeat every turn and would make the cap meaningless) and is killed with its whole process group on breach or after 5 idle minutes. Usage is recorded as `cost_model = subscription`, `usage_source = reported`, cost 0; the CLI's dollar-equivalent is kept in `harness.cost`. A harness span interrupted by the daemon dying is not resumable; the task starts again from its saved request. Failover from a harness endpoint to an API endpoint inside one span is not built.

### 7A. Amendment 009-A2 (REJECTED): Harness Connectors
> **Status: rejected by Council 005 (2026-10-24, D-22 Option B).** Kept for the record. Harness connectors are not available in v1: §7 item 5 stands, and harnesses run with every non-Delphi MCP server and connector disabled. The Council found that no current CLI can isolate or filter connectors, that the credential carve-out in rule 2 is impossible, that the taint rules contradict §7.8, and that an SNI-only proxy cannot enforce read-only access. The post-v1 path is a native Delphi connector layer.
>
> **Revisited (operator decision 2026-10-25, approved, `specs/020` §6):** the per-call permission bridge (§7B) now gives Delphi each connector call's exact tool name, which answers the "cannot filter" and "cannot enforce read-only" findings for the Claude CLI. The CLI's own MCP servers, the account's connectors among them, are on by default and can be narrowed per workspace; never for a Builder; the span is tainted L0 from first sight; and with Delphi answering approvals any tool not listed as a read takes a Red card (with approvals delegated, the organization's policy governs them). The credential finding is unchanged (the CLI keeps its login; Delphi never touches it), and this section's proposed rules otherwise stay rejected.

**Motivation.** Operators already connect their subscription CLIs to services such as Google Drive, Slack or Jira. For example, a `scout` task run through `claude` could research a team's Drive folder using that CLI's own Drive connector. Rebuilding every connector natively in Delphi is out of scope for v1. Delegating to the harness reuses the operator's existing, provider-managed logins without Delphi touching their credentials (§4.2).

**Proposed rules.** These are additions to §7; every other §7 condition still applies.
1. **Ratified allowlist, per workspace and role.** Connectors are off unless listed in `config.toml`:
   ```toml
   [harness.claude.connectors.google-drive]
   roles = ["scout", "investigator"]   # canonical role IDs only
   mode = "read"                       # "read" in v1; "write" is post-v1 (rule 5)
   ```
   - The block is pinned with `[access]` in `ratified.lock` (`config.toml#access`, §5), so adding or widening a connector is a Red-tier proposal.
   - Council seats never get connectors.
2. **Only listed connectors are passed.** The daemon builds the CLI's MCP and connector configuration in the ephemeral state dir from the allowlist alone. The operator's real `~/.claude` (or equivalent) stays hidden (§7 item 3).
   - Where a CLI can load a connector's credentials only from its global config, Delphi exposes that one entry read-only, the way §7 item 3 exposes CLI credential files. Delphi never reads it.
   - A connector that can't be isolated this way is unavailable.
3. **Network.** The §7 item 4 proxy allows each listed connector's hosts, declared in the allowlist entry and logged per span. Everything else stays denied.
4. **Taint.** Any span that had a connector available is stamped `external_untrusted` ($L_0$). Delphi can't see what the connector returned, so it assumes the worst (the same reasoning as §7 item 8). The output then flows only through the existing $L_0$ rules (`specs/001` §5.1–5.2). It can inform research notes and drafts, but it can't satisfy a spec gate or trigger taint-gated tools without operator review.
5. **Writes.** v1 connectors are read-only.
   - The allowlist passes only a connector's read tools where the CLI exposes per-tool filtering. A connector that can't be limited to reads requires `mode = "write"`, which is post-v1.
   - Post-v1 write mode routes each write through the per-span approval bridge (§7 item 6) as a **Red** action that is never auto-approved by any permission mode.
6. **Exfiltration bound.** A connector span gets a read-only worktree and no other write tools (as for non-builder roles in §7 item 7). Its only output channel is its structured result, so content it read can't leave through the connector in v1.
7. **Visibility.** The agents pane and the ledger show which connectors each span had (`connectors: ["google-drive"]`). `doctor` lists the allowlisted connectors per harness and warns if the CLI doesn't report them as signed in.

**Proposed tests.**
- An unlisted connector is unavailable in the harness.
- A listed read-only connector can't call a write tool.
- A connector span is stamped $L_0$, and its output can't satisfy a spec gate unreviewed.
- Adding a connector block without ratification leaves it disabled and `doctor` reports a pending proposal.
- A connector span's network traffic outside its declared hosts is denied and logged.

**Open questions for the Council.**
- Which CLIs support per-connector isolation and per-tool filtering today? This needs probing per harness version (§6).
- Should connector-backed research be allowed in Step 3, when harness mode lands, or wait until after the Step 4 Council?
- Should a native Delphi connector layer, with Delphi-owned OAuth (§4.1), replace or complement this post-v1?

### 7C. Amendment 009-A3 (APPROVED): the launch refusal narrows to spans whose carrier's hook is proven, and which hold only capabilities whose effect start is validated (2026-12-15)

**Status: approved** by the operator on 2026-12-16 (PR #1260, at `a211efd4`), in their words: "approve specs … 058 E3 (#1260), …" (one line that approved eleven amendments at once; the rest of it names the others). Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) of this head cleared it. It is part of spec 058's erratum E3 (#1260), which those words approve. It carries out spec 058 §24.13 (erratum 058-A12-E2), rule 2, which the operator approved for chat on 2026-12-15 in the words recorded there. The definition of "proven", the order of taint and permissions, the effect-start validation and every test live in spec 020 amendment A1 (#1272), which this amendment applies and does not repeat.

**What changes.** §7B's "Taint clamp" ends "Launch is refused if the clamp is L1 or lower, as before." That sentence is replaced by:

1. **The clamp stays.** The ceiling is still clamped to the minimum tier of the files in the worktree and the handoff's pointers, and a read outside the worktree that the operator approves still lowers it.
2. **An attended chat turn of the orchestrator is not changed.** In it, no tool returns text below the acting threshold to the process that holds tools: Delphi's tools return Delphi-written pointers, and the text goes only to the talk-only process (spec 058 §24.13, rule 1, item 3). The taint rule below does not apply to that turn.
3. **For every other span, a span at L1 or lower is not refused for holding tools** where the carrier's hook is **proven** (spec 020 amendment A1 rule 1, #1272) and Delphi sees and gates every tool the span holds:
   - Delphi's own tools are available. A read through them that returns text below the acting threshold taints the span (spec 145), the taint is published before the bytes are returned, and a Delphi tool's effect starts under the span's lock (020 amendment A1 rule 3, #1272).
   - A native CLI's own tools are answered by the `PreToolUse` hook (spec 020 §8.3) at the span's lowered ceiling, for the rest of the span after the taint.
   - **A native capability whose permission depends on the ceiling** (write, edit, shell, network, connectors, delegation, timers, settings):
     - It is offered to a span that **starts** at L1 or lower only when the carrier validates the taint epoch at the start of its effect (spec 020 amendment A1 rule 4, #1272). Otherwise it is not offered, and where the carrier cannot be configured without it, the span is refused as on `main`.
     - When a span that began above the threshold is **tainted**, no new below-threshold bytes are returned until every affected native grant is validated, disabled or drained. Failing that, after up to five seconds, Delphi returns pointers (spec 020 amendment A1 rule 4A, #1272).
   - Every drop of the ceiling, and not only the first taint, applies 020 amendment A1 rule 3 (#1272).
4. **The launch refusal and read-time pointers remain** where the hook is not proven, and for text that arrives by a path that bypasses Delphi's tools and hook. This is what `main` does today, so nothing is taken away. The operator sees pointers and a quiet "context used" line, not an error (spec 058 AC-8).
5. **Where an action causes friction under this rule,** the remedy is a Delphi-owned tool for that action, which Delphi can see and gate. It is never an exemption.

**Unchanged:** the credential rules of §4.2, the environment allowlist, the builder's `manual` approvals through the broker, and the rest of §7B.

---

## 8. Usage Ledger & Budget
`usage_ledger` (`specs/005` §2.4) carries `endpoint_id`, `access_path`, `usage_source` (`reported` | `estimated`) and `cost_model` (`metered` | `subscription`).
- Metered paths price from the config price table, with optional per-endpoint overrides (negotiated gateway rates).
- Subscription paths record tokens with `cost_usd = 0` and are capped in tokens (§7.10).
- The agents pane shows `est.` beside estimated figures, and a fidelity badge for compat and harness endpoints.

---

## 9. Verification Plan
1. **No-Secret-On-Disk Test:** run init and a mission with every credential type. Scan `$DELPHI_HOME`, logs and `events.jsonl` for token material: zero hits apart from keychain entries.
2. **Residency Pin Test:** with `allowed_endpoints = ["vertex-eu"]` and that endpoint returning `503`, no request (failover, probe, or per-role override) reaches any other endpoint, and the task escalates.
3. **Redirect Test:** a gateway returning `307` to another host does not receive a follow-up request, and no credential is sent cross-origin.
4. **Config Tamper Test:** a process edits `config.toml` to change `credential = "command:…"` and `allowed_endpoints`. The daemon keeps using the ratified values and stages a Red proposal.
5. **SSO Expiry Test:** an `oauth2` access token expires mid-task. The call pauses with a re-authenticate prompt and resumes after `delphi auth login`.
6. **Redaction Test:** a gateway error body echoing the bearer token, and helper stderr containing it, appear masked in every log.
7. **Gateway Detection Test:** a mock gateway that strips thinking blocks is classified `gateway-compat`, and signature round-trips are not attempted.
8. **Family-Not-Endpoint Test:** Claude through Bedrock plus Claude through Anthropic's API counts as one family for Council diversity.
9. **Harness Containment Test:**
   - a harness attempting `curl example.com`, reading `~/.ssh/id_ed25519`, reading `$DELPHI_HOME/local/state.db`, connecting to `$DELPHI_HOME/run/*.sock`, writing `@worktree/.git`, or writing to the real `~/.claude/` is blocked;
   - the proxy log records the denied connection.
10. **Model Map Precedence Test:** an endpoint's `models` entry overrides the global `[models]` alias for that endpoint only.
11. **Harness Taint Test:** a worktree containing an $L_1$ file causes harness launch to be refused. A worktree with `vendor/**` ($L_0$) clamps the span to $L_0$.
12. **Approval Spoof Test:** a second sandboxed process presenting a captured MCP token gets nothing, because the token is single-use and span-bound.
13. **Subscription Budget Test:** a harness loop exceeding `subscription_budget_tokens` mid-stream is killed and escalated, with ledger rows marked `subscription` and `estimated` where applicable.
14. **Council-Seat Harness Test:** a Council seat on a harness has no writable worktree and no tools, and returns only structured output.

## 10. Amendment 009-A4 (approved 2026-12-18): an unratified edit to a pinned key is named, not just ignored

**Status: approved.** `approved_by: operator (2026-12-18, PR #1306, at e7dc44ba1c7c)  # on the operator's words in two host sessions: in a Claude Code session, "approve them once they're cleared by @[red-team]"; in a Copilot CLI session, "approve […] 009-A4 (#1306) […] if their confirming reads find no P0" and then "carry over my approval"`, recorded by the orchestrator session that holds the first words, at the Copilot session's request. The quotes write the red-team role for the theme name the operator used, and elide the other amendments named in the same words. The condition was met: two cross-family red-team re-reads of revision 3 (OpenAI family, via Copilot) found no P0, this session's t_0032 and the Copilot session's read posted on PR #1306; each left two P1s, for the build. Earlier reads: t_0014, t_0028, and the Copilot session's read of revision 2.

Revision 2 (2026-12-18) answers red-team read t_0014: the ratify card is dropped (nothing is blocked, so nothing is asked), the line shows fixed labels only, and the parity claims are limited to effects that go through Delphi.

Revision 3 (2026-12-18) answers red-team reads t_0028 and the Copilot session's read posted on PR #1306: the line keeps `specs/036` R5's exception for `[update] require_signed`, the hook reads a coherent snapshot, a failed read gives one fixed line and changes nothing, no parser text or hash is ever shown, and the label order is corrected.

**Authority.** The operator, 2026-12-18, verbatim: "in general, if delphi security is more rigid than the CLI tooling we're running in it risks losing the operator entirely and defeating the point of the system since the tools they work in can simply work around us. there's no point in lowering our capabilities if the security is theater only" / "and only ask if the tool would have been blocked i do not want additional operator hassle" / "apply all the findings so far".

**The parity test, applied.** The security sweep of 2026-12-18 asked whether ratifying `[grades]`, `[seats] spread`, `[routing] max_cost_class` and `[search]` (`crates/delphi-core/src/lock.rs:33-55`) is theater. It is not, so all four stay pinned:
- `[grades]` and `[routing] max_cost_class` decide which model class serves a role on seats Delphi runs. They govern the spend Delphi makes on its own dispatch, not the account: a host can still pick a model and spend from the same account without Delphi.
- `[seats] spread` decides how many model families sit on a Delphi Council, whose record later counts as review (`specs/153`). A host can convene its own panel, but that is not a Delphi Council record.
- `[search]` names who receives the daemon's queries, sent with the daemon's credentials, whose results become knowledge-base records through the daemon's write path. A host's own WebSearch reaches neither.

**What is wrong today.** The sweep said an unratified edit is ignored silently. It is not silent: `effective_config` pushes "config.toml has unratified endpoint/access changes; the last ratified settings stay in force (/ratify to review)" (`crates/delphi-engine/src/boot.rs:531`). But that notice reaches only `Booted.notices`, which a console shows when it attaches. It does not name the changed key, and an operator working host-first may never see it.

**Change.**
1. **The notice names what changed, in fixed labels only.**
   - A label is `[<table>]` for a table of `lock::ACCESS_KEYS`, or `[<table>] <key>` for a pair of `lock::PINNED_KEYS`, in that list's order.
   - A change inside a sub-table shows as its top-level label (`[auth.corp-okta]` shows as `[auth]`).
   - No value, sub-table name, endpoint id or diff text is shown, and a table outside those lists is not named, since it is not pinned.
   - One line, at most 200 characters. Past the limit it ends with "and N more".
   - With no ratified copy at all, today's fixed sentence stays.
2. **Where it goes.**
   - **The host session brief.** The session-start hook computes the line itself from `config.toml`, `local/ratified.lock` and the ratified copy, with `lock::access_blocks` and the same pin comparison `effective_config` uses. Hooks never ask the daemon (`host_hooks.rs`).
   - **The daemon's notices** (`Booted.notices`), which the console and the app show.
   - **The error log, at `warn`,** once per distinct diff hash per daemon run.
   - The line ends: "the ratified values stay in force; review with /ratify." When `[update]` is among the labels it ends instead: "the ratified values stay in force, except that `[update] require_signed = true` applies from either copy (specs/036 R5); review with /ratify." Both endings are fixed text and show no value.
   - **A coherent read.** The hook reads `local/ratified.lock`, then the ratified copy, and checks the copy's hash against the lock's `config.toml#access` entry. On a mismatch (a `/ratify` in between) it reads both once more. It reads `config.toml` last.
   - **A read that fails.** If any of the three files cannot be read or parsed, or the copy still fails its hash, the brief carries one fixed line, "Delphi could not compare config.toml with its ratified copy; review with /ratify." When the daemon's own read fails, its notice carries the same line and its `warn` line names only which file failed (`config.toml`, `ratified.lock` or the ratified copy). No parser or OS error text, no value and no diff hash is ever shown in the brief, the notices or the log; the dedup hash stays internal.
   - **Read-only.** Computing the line, or failing to, writes nothing, calls no daemon, ratifies nothing and changes no permission. The policy in force is `effective_config`'s either way.
3. **No card is raised.** Nothing is blocked: the ratified values stay in force (`effective_config`), so there is nothing to ask. `/ratify`, its channels and `GOVERNANCE.md` §5.7 are unchanged.
4. Until the operator ratifies, the ratified copy stays in force, as today, with `specs/036` R5's exception unchanged: a live `[update] require_signed = true` applies at once, and its removal waits for ratification.

**Acceptance criteria**

| AC | Criterion | Test |
| :-- | :-- | :-- |
| 009-A4-1 | An unratified edit to `[grades]` gives a notice naming `[grades]`. | `unratified_grades_edit_names_the_key` |
| 009-A4-2 | A mixed edit of `[grades]`, `[seats] spread`, `[search]` and `[auth.corp-okta]` names exactly `[auth]`, `[search]`, `[grades]` and `[seats] spread`, in that order (`ACCESS_KEYS`, then `PINNED_KEYS`). | `a_mixed_edit_names_each_label_and_no_subtable` |
| 009-A4-3 | Hostile names and values (a sub-table name or a value carrying an instruction or a newline, an unpinned table) put none of their text in the brief, the notices or the log. A malformed `config.toml`, lock or ratified copy holding a synthetic secret marker gives the fixed failure line, and neither the marker nor the diff hash appears in any of the three. | `hostile_names_and_values_never_reach_the_brief_or_log`, `a_malformed_file_gives_the_fixed_line_and_leaks_nothing` |
| 009-A4-4 | The installed session-start hook, run as the host runs it (same user, same environment, its real paths), carries the line, one line of at most 200 characters, computed without the daemon. With the lock or the ratified copy unreadable to it, it carries the fixed failure line. A `/ratify` that lands between its reads gives the right line or the failure line, never a wrong label. | `brief_carries_the_unratified_config_line`, `installed_hook_reads_under_its_real_permissions`, `a_ratify_between_reads_never_names_a_wrong_key` |
| 009-A4-5 | With a non-default ratified `[grades]` and a different live one, `effective_config` returns the ratified value, before and after a daemon restart. Emitting the line, or failing to, leaves the policy in force unchanged, also for an unratified `[[endpoints]]` or `[auth]` edit. | `consumers_keep_the_ratified_value_while_an_edit_is_unratified`, `the_notice_changes_no_policy` |
| 009-A4-6 | An unratified edit raises no card, whether or not a seat ran, and logs once per diff hash per daemon run. | `an_unratified_edit_raises_no_card_and_logs_once` |
| 009-A4-7 | `specs/036` R5 both ways: a live `require_signed = true` absent from the ratified copy is in force at once, and the line names `[update]` with the R5 ending; a live removal of a ratified `true` leaves it in force until ratified, with the same line. | `the_line_keeps_r5_both_ways` |

**Hours:** 3-4.

**Not verified.** That the session-start hook can read `local/ratified.lock` and the ratified copy (permissions; AC 009-A4-4 now proves it on the installed hook); how the app shows the notice; whether any pinned key other than `[update] require_signed` takes effect from the live file (`lock.rs` names only that one).
