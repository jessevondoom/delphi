---
id: rewrite-access-and-tools
title: "Access, credentials and the tool bridge"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, models]
---

# Access, credentials and the tool bridge

This chapter says how Delphi reaches a model, how it proves it is allowed to, and how the model then gets tools. It is for an operator who sets up access and for a builder who works on the daemon.

There are four parts.

1. **Access.** A model family is reached through one or more named endpoints, each with its own credential source. Policy decides which endpoint serves a call.
2. **The subscription CLI.** Many operators have no API key, only a sign-in to a vendor's command-line tool. Delphi then starts that tool and lets it run the work.
3. **Tools.** A model gets Delphi's own tools directly on an API endpoint, or through a bridge when a CLI runs the work. Connectors add outside services such as Slack or Gmail.
4. **The shell.** Roles that may run code get a real shell line, with rules for when it asks.

Terms used throughout:

| Term | Meaning |
| :-- | :-- |
| Model family | A vendor's line of models, such as Claude or Gemini. |
| Endpoint | One named, ratified way to reach a family, with its own credential source and probed capabilities. |
| Credential source | Where a key or token comes from. It is named in config; the secret itself is not. |
| Harness | A vendor's CLI that Delphi starts as a subprocess and that runs its own agent loop. |
| Span | One role's run of work on a model. |
| Seat | A place where a model serves a role, in a task or a Council. |
| Bridge | The per-span server that offers Delphi's tools to a harness. |
| Connector | An outside service that Delphi reaches as an MCP client. |
| Ratified | Approved by the operator and pinned by hash. A local edit changes nothing until it is ratified. |
| L0 to L4 | Provenance tiers, from untrusted (L0) upwards. See "Taint, provenance and launching a turn". |
| Ceiling | The highest tier a span's output may claim. |
| Green, Amber, Red | Approval tiers. See "Approval tiers, cards and answers". |

## 1. Access paths

**ACCESS-1. Every access path is supported.** Delphi supports direct API, cloud platform, enterprise gateway and subscription CLI. Direct API keys are treated as the least common setup, not the default, because most real setups are cloud platforms, corporate gateways with single sign-on, or subscriptions. [009/1#2, 009/1#3, 009/1.3#2]

| Path | Examples | Transport and dialect | Fidelity | Credential sources |
| :-- | :-- | :-- | :-- | :-- |
| Direct API | Anthropic API, Google AI (Gemini API) | Native HTTPS, native dialect | Full | `keychain`, `env` |
| Cloud platform | AWS Bedrock, Google Vertex AI | Platform SDK or HTTPS; the model's native dialect inside the platform envelope | Full, as probed | AWS SDK default chain (SSO profiles, assumed roles, instance roles); Google ADC (user login, service account, workload identity) |
| Gateway, native passthrough | Corporate gateways that forward Anthropic-format or Gemini-format requests unchanged | HTTPS to `base_url`, native dialect | Full, if the probe confirms passthrough | keychain header, `oauth2`, `command` |
| Gateway, compat | Gateways that expose only `/v1/chat/completions` | OpenAI chat-completions dialect | Degraded: tools work, reasoning signatures do not carry across turns, and cache breakpoints may be ignored. The agents pane shows a badge. | as for the native gateway |
| Subscription CLI (harness) | a vendor CLI signed in to the operator's subscription | Subprocess, stream-JSON | Delegated: the CLI runs its own loop under the containment in section 6 | owned by the CLI; Delphi never reads it |

[009/3#2, 009/3#3, 009/3#4, 009/3#5, 009/3#6, 009/3#7]

**ACCESS-2. What serves each family.**

| Family | Direct API | Bedrock | Vertex | Gateway (native) | Gateway (compat) | Harness |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| Claude | yes | yes | yes | yes | yes | `claude` |
| Gemini | yes | no | yes | yes | yes | `agy` (Antigravity) |
| OpenAI (GPT, Codex) | later | no | no | no | yes | `codex` |

More platforms, for example Azure, may come later as endpoint types. The harness contract and the coverage of each CLI, Copilot included, are in "The carrier contract and each CLI". [009/3.1#2, 009/3.1#3, 009/3.1#4, 009/3.1#5, 009/1.2#5, 009/7B#11]

**ACCESS-3. One proxy is never the only path.** Routing everything through one OpenAI-format proxy (for example LiteLLM) drops reasoning signatures and explicit caching, and adds a server. It is kept as one supported option, `gateway-compat`. [009/1.3#3]

**ACCESS-4. What this layer decides.** Routing chooses a model by fit; see "Choosing a model, and failing over". This layer chooses the endpoint for that model by policy, and how the request authenticates. It does not decide what is sent, and Delphi does not run a local model server. [009/2#3, 009/1.1#2, 009/1.1#3]

**ACCESS-5. Diversity counts families, never endpoints.** Claude through Bedrock and Claude through Anthropic's API is one family. [009/2#2]

**ACCESS-6. Model ids.** An endpoint's own `models` map takes precedence, for that endpoint only. The global `[models]` tier map in `config.toml` is the fallback for endpoints that have none. [009/2#4, 009/9#13]

## 2. Credentials

Credentials are delegated wherever possible, so that Delphi rarely holds a secret.

**ACCESS-7. Credential sources.** [009/1#5, 009/4#2, 009/4#3, 009/4#4, 009/4#5, 009/4#6, 009/4#7, 009/4#8, 009/4#9]

| `credential` | What Delphi stores | Notes |
| :-- | :-- | :-- |
| `keychain:<name>` | A static key or header value, in macOS Keychain or Linux Secret Service | API keys and gateway tokens |
| `env:<VAR>` | Nothing | Read at call time |
| `aws:<profile>` | Nothing | AWS SDK default chain (`aws sso login`, assumed roles, instance roles) |
| `gcloud-adc`, `gcloud-sa:<keychain-ref>` | Nothing, or a keychain reference | Google Application Default Credentials |
| `oauth2:<auth-name>` | The refresh token (and any client secret), in the keychain only | Set up by an `[auth.<name>]` block. Access tokens stay in memory and are refreshed before expiry. |
| `command:<argv>` | Nothing | A helper that prints `{"token": "...", "expires_at": "..."}`. It plugs in corporate SSO tools without Delphi implementing each identity provider. Its stderr is never logged raw. |
| `harness-login` | Nothing | The official CLI authenticates itself (`claude login`, and so on). |
| `none` | Nothing | A local server with no login; see ACCESS-8. |

**ACCESS-8. `none` is for loopback only.** It is valid only on a `gateway-compat` endpoint whose `base_url` is `http://localhost`, `127.0.0.1` or `[::1]`. Validation refuses it anywhere else. No `authorization` header is sent. [009/4#10]

**ACCESS-9. Never on disk.** Delphi never writes a credential to any file: not config, logs or `events.jsonl`. The only exception is keychain entries it created. [009/4.2#2]

**ACCESS-10. Never another tool's.** Delphi never reads, copies or reuses another tool's stored credentials: CLI session files, browser cookies, SDK caches. [009/4.2#3]

**ACCESS-11. Never in an agent's context.** The daemon resolves credentials at call time. They never enter an agent's context, tool results or a `HandoffEnvelope`. [009/4.2#4]

**ACCESS-12. Redaction by literal value.** Every credential value resolved at run time (keychain, env, AWS/STS, Google tokens, OAuth access tokens, helper output, secret `headers`) is registered with the event redactor as a literal, for its lifetime. Error bodies and helper stderr are therefore masked even when the token has no recognizable format. [009/4.2#5]

**ACCESS-13. Expiry in the middle of a task.** The call pauses and the console shows `re-authenticate <endpoint>`. It never fails over to an endpoint outside the policy. [009/4.2#6]

### OAuth2 logins

**ACCESS-14. The `[auth.<name>]` block.** Delphi ships no client id; the operator's identity-provider admin supplies it. [009/4.1#2]

```toml
[auth.corp-okta]
flow = "device_code"                  # device_code | client_credentials | loopback_pkce
issuer = "https://idp.example.com"    # OIDC discovery; or token_url + device_authorization_url
client_id = "<per-organization client id>"
scopes = ["llm.invoke"]
audience = "llm-gateway"              # optional
client_secret = "keychain:corp-okta-secret"  # client_credentials, or a confidential PKCE client; a keychain reference, never inline
# token_url / device_authorization_url / authorization_url   # override OIDC discovery; https only
# redirect_port = 8765                # loopback_pkce: the fixed port registered with the provider
```

**ACCESS-15. Login commands.** `delphi auth login <name> [--manual]`, `delphi auth status` and `delphi auth logout <name>` read the ratified blocks, so that a local edit cannot redirect a login. Login stores one thing: the refresh token, in Delphi's own keychain entry `oauth2.<name>` (`service=delphi`). It is written through the system tool's standard input, so it never appears on a command line. [009/4.1#3]

**ACCESS-16. The loopback flow.** `loopback_pkce` binds `127.0.0.1`, checks `Host` and fetch metadata, and requires a 256-bit `state`. With `--manual` it falls back to pasting the redirect URL. [009/4.1#3]

**ACCESS-17. A revoked token.** `invalid_grant` removes the keychain entry and pauses the call with `re-authenticate <endpoint>`. An unreachable provider does not. [009/4.1#3]

## 3. Endpoints and policy

**ACCESS-18. The configuration.** Endpoints are named entries; `[access]` holds the order and the pin. [009/1#4, 009/5#2]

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

**ACCESS-19. The pin covers all model traffic.** A request is sent only to an endpoint in `allowed_endpoints`. This holds for primary selection, failover, per-role overrides, capability probes and `doctor`. When every allowed endpoint is down, the task waits or escalates; it never leaves the allowed set. [009/1#6, 009/5#3]

**ACCESS-20. Gemini endpoints.** Use `family = "gemini"` with `path = "api"` (Developer API, `x-goog-api-key` header), `"gateway-native"` (Bearer), or `"cloud"` with `platform = "vertex"` (publisher `google`, Bearer). Bedrock does not serve Gemini. [009/5#4]

**ACCESS-21. Which family serves a role.** Claude serves a role unless `[access] role_family = { <role> = "gemini" }`, or a handoff's `routing_directive.model_family`, says otherwise. `role_family` is part of the ratified `[access]` block. A call in progress never changes maker, because reasoning signatures and tool formats are not portable. A new assignment may: when a model runs out, the replacement follows the ladder in "Choosing a model, and failing over" (the same model elsewhere, then the closest capable model, its own maker first), across the allowed accounts. [review:g4-c02] [009/5#4]

**ACCESS-22. Local fallback (Ollama).** Declare it with `family = "local"`, `path = "gateway-compat"`, `base_url = "http://localhost:11434"`, `credential = "none"` and `cost_model = "local"`. [009/5#5]

- `cost_model = "local"` exempts it from the no-prices warning. The model still needs a `[models.catalog]` entry.
- It uses the degraded chat-completions dialect, so it is slow and has no reasoning continuity. It costs nothing and cannot be exhausted.
- A family declared last is reached last. Declaring `ollama` after the paid endpoints makes it the fallback when they are spent.
- `[access] role_family = { <role> = "local" }` pins a role to it.
- `delphi setup` offers it when Ollama answers on `localhost:11434`.
- Like every endpoint, it is in the ratified blocks.

**ACCESS-23. No cross-origin redirects.** A redirect to a different scheme, host or port than the endpoint's `base_url` is refused. It is never followed with credentials attached. [009/5#6]

**ACCESS-24. Signatures across endpoints.** When a turn moves between endpoints, its reasoning blocks are treated as foreign, unless an explicit `E1 → E2` replay probe passed for that ordered pair. [009/5#8]

## 4. Ratified configuration, and edits that are not ratified

**ACCESS-25. Access configuration is ratified.** The `[[endpoints]]`, `[access]`, `[auth.*]`, `[harness.*]` and `[connectors.*]` blocks of `config.toml` are hashed in `local/ratified.lock`, under `config.toml#access`. A change to them, such as a `command:` credential, `base_url`, `headers`, `allowed_endpoints`, `order` or `[auth.*]`, has no effect and raises no card; it waits for the operator to ratify it, and the ratified values stay in force meanwhile. A local process that edits the config therefore cannot inject a helper command or move traffic. [009/5#7, 010/3#2]

**ACCESS-26. Four more settings stay pinned, and why.** [009/10#6, 009/10#7, 009/10#8, 009/10#9]

| Setting | Why it is pinned |
| :-- | :-- |
| `[grades]`, `[routing] max_cost_class` | They decide which model class serves a role on seats Delphi runs. They govern what Delphi spends on its own dispatch, not the account: a host can still pick a model and spend from the same account without Delphi. |
| `[seats] spread` | It decides how many model families sit on a Delphi Council, whose record later counts as review. A host can convene its own panel, but that is not a Delphi Council record. |
| `[search]` | It names who receives the daemon's queries. They are sent with the daemon's credentials, and the results become knowledge-base records through the daemon's write path. A host's own web search reaches neither. |

**ACCESS-27. An unratified edit is named, not just ignored.** One line says which pinned settings changed. The reason: an operator who works from a host may never see a notice that appears only when a console attaches, and a notice that does not name the key does not help. [009/0#2, 009/10#10, 009/10#12]

- A label is `[<table>]` for a table in `lock::ACCESS_KEYS`, or `[<table>] <key>` for a pair in `lock::PINNED_KEYS`. Labels appear in the order of those lists, `ACCESS_KEYS` first. [009/10#13, 009/10#31]
- A change inside a sub-table shows as its top-level label: `[auth.corp-okta]` shows as `[auth]`. [009/10#14]
- No value, sub-table name, endpoint id or diff text is shown. A table outside those lists is not named, since it is not pinned. [009/10#15]
- The line is at most 200 characters. Past the limit it ends with "and N more". [009/10#16]
- With no ratified copy at all, the line is the fixed sentence "config.toml has unratified endpoint/access changes; the last ratified settings stay in force (/ratify to review)". [009/10#17, 009/10#10]

**ACCESS-28. Where the line goes.**

- The host session brief. The session-start hook computes the line itself from `config.toml`, `local/ratified.lock` and the ratified copy, using `lock::access_blocks` and the same pin comparison as `effective_config`. Hooks never ask the daemon. [009/10#19]
- The daemon's notices (`Booted.notices`), which the console and the app show. [009/10#20]
- The error log at `warn`, once per distinct diff hash per daemon run. [009/10#21]
- The next `delphi` command, the app and `delphi doctor`. Each says "this change is waiting for you to ratify it" and shows how, so that a waiting edit is never silent (decided, not built). [review:g4-c13]

**ACCESS-29. How the line ends.** Both endings are fixed text and show no value. [009/10#22]

- Normally: "the ratified values stay in force; review with /ratify."
- When `[update]` is among the labels: "the ratified values stay in force, except that `[update] require_signed = true` applies from either copy (specs/036 R5); review with /ratify."

**ACCESS-30. A coherent read.** The hook reads `local/ratified.lock`, then the ratified copy, and checks the copy's hash against the lock's `config.toml#access` entry. On a mismatch, such as a `/ratify` in between, it reads both once more. It reads `config.toml` last. [009/10#23]

**ACCESS-31. A read that fails.** If any of the three files cannot be read or parsed, or the copy still fails its hash, the brief carries one fixed line: "Delphi could not compare config.toml with its ratified copy; review with /ratify." When the daemon's own read fails, its notice carries the same line, and its `warn` line names only which file failed (`config.toml`, `ratified.lock` or the ratified copy). No parser or OS error text, no value and no diff hash is ever shown in the brief, the notices or the log. [009/10#24]

**ACCESS-32. The line changes nothing.** Computing it, or failing to, writes nothing, calls no daemon, ratifies nothing and changes no permission. The policy in force is `effective_config`'s either way. [009/10#25]

**ACCESS-33. No card is raised for an unratified edit.** Nothing is blocked, since the ratified values stay in force, so there is nothing to ask. `/ratify` and its channels are the way to review it. [009/10#26, review:g4-c13]

**ACCESS-34. The one exception to "ratified values stay in force".** A live `[update] require_signed = true` applies at once. Its removal waits for ratification. [009/10#27]

## 5. Probing an endpoint

**ACCESS-35. The probe.** `delphi endpoints test [id] [--probe]` sends a minimal, capped set of requests, to allowed endpoints only. Each endpoint has a token cap, for example at most 2K tokens. For each endpoint and model it records: [009/6#2, 009/6#3, 009/6#4, 009/6#5, 009/6#6, 009/6#7, 009/6#8, 009/6#9]

- whether authentication works, and when it expires;
- tool calling;
- reasoning, and whether signatures round-trip within the endpoint and, for configured pairs, from `E1` to `E2`;
- explicit caching (whether cache-read tokens are reported);
- effective context and output limits;
- whether usage is reported;
- for a gateway, native passthrough or compat, detected rather than assumed.

**ACCESS-36. Order, and what is not probed.** The probes run in this order: a plain reply with usage; a forced tool call with the model's minimum thinking budget; the tool result sent back with signed reasoning replayed. They stop at the first failure that makes the rest meaningless. Prompt caching, context limits and `E1 → E2` replay are not probed in v1 and are recorded as such. [009/6#10]

**ACCESS-37. Where results live.** Results are stored in `local/endpoint-capabilities.json` with a 24-hour lifetime. A mirror in `state.db` is deferred. They are never written to the team-tracked `context/model-capabilities.md`, which holds only static per-family defaults. [009/6#10]

**ACCESS-38. Who uses them.** Routing uses probed features, not vendor assumptions. `doctor` reads the cached results and probes only with `--probe`, which keeps it offline and free by default. [009/6#10]

## 6. Driving a subscription CLI

A harness runs its own agent loop, so Delphi cannot see all its internal reads or tool calls. Delphi runs the operator's own CLI as the operator's process, with its approval requests routed to Delphi. [009/7#2, 009/7B#2]

### Rules for every harness

**ACCESS-39. The official program, owned by the operator.** Delphi starts the operator's installed CLI as the operator's own process. It never extracts tokens or calls subscription backends directly. `doctor` shows a one-time notice that each provider's terms govern automated use of a subscription. [009/7#3]

**ACCESS-40. The CLI's settings are not Delphi's to edit.** Delphi does not edit the operator's own CLI settings. [020/1.1#3]

**ACCESS-41. User-level extensions stay out.** The CLI is started with flags that disable user-global hooks, plugins, skills and subagents. Hooks run arbitrary commands, and skills and subagents duplicate Delphi's own. MCP servers and connectors follow their own rule (ACCESS-79). [009/7#10, 020/1.1#4]

**ACCESS-42. An allowlisted environment.** The process gets `PATH`, `HOME`, locale and toolchain homes, so that it finds its login. `AWS_*`, `GITHUB_TOKEN` and other tokens are not passed. `env_allow` adds names (ACCESS-66). [009/7#10, 009/7B#9]

**ACCESS-43. How instructions are passed.** `[harness.<name>]` records how governance, the role manifest, the persona slot and the `HandoffEnvelope` reach the CLI: by an append-system-prompt flag where there is one, otherwise by a context file. Context files are written only to the per-task state directory, or are listed in the worktree's `info/exclude` and stripped from every merge diff. The CLI's own built-in instructions stay outside Delphi's control. That is an accepted, documented deviation. [009/7#17]

**ACCESS-44. File changes come back as a diff.** Every returned diff goes through the merge-gate classifier. A match on any `.git` path or on `host_exec_paths` is Red; the rest is Amber. [009/7#15]

**ACCESS-45. A CLI with no permission bridge** runs with its tools in their most restrictive mode, and its file changes come back only as a worktree diff. [009/7#13]

**ACCESS-46. A Council seat can only read.** A Council seat may be given only Delphi's eight reading tools, and never tools that write or start work. On a harness it has the CLI's own tools disabled and no writable worktree, and it returns structured output only. [009/7#14, 009/7B#7, 020/6#3, review:g4-c03]

**ACCESS-47. A budget that is enforced while the CLI runs.** The daemon reserves the worst case in tokens before launch and meters the stream. What happens at the limit depends on who is there: [009/7#18, 009/7#21, review:g4-d14, review:g4-c15]

- **When the operator is present,** Delphi warns at the built-in limit and the run continues, with a stop button in reach, because a kill loses work in progress (decided, not built: today every run is killed).
- **In an unattended run,** Delphi kills the subprocess at the limit and escalates.
- **A limit the operator set** is always obeyed, in both cases.

Built-in limits are stated in tokens, not dollars.

- The built-in limit is `[harness] subscription_budget_tokens`, default 500,000, for one CLI run. The count includes input, cache writes and output, but not cache reads: those repeat every turn and would make the cap meaningless. `max_turn_budget` also applies. A Council follows only its own ceiling of 400,000 tokens: with the operator present it pauses there, shows the tokens used and lets them continue in one step; see "The Council". [009/7#20, 009/7B#15, review:g4-c15]
- A stop kills the whole process group. So does the idle stop: 300 seconds without an event by default and 900 for the Gemini CLI (`agy`), adjustable from 60 to 1,800. [009/7B#15, review:g4-f19]
- Usage comes from the CLI's own report when there is one (`usage_source = reported`). Otherwise it is estimated as `ceil(utf8_bytes / 4)` of stream input and output (`estimated`). [009/7#19]

### How the CLI runs

**ACCESS-48. The OS sandbox is optional.** The controls that matter are the taint-gated action table, the approval cards, the merge gates and the host-execution badge, and none of them depends on the sandbox. What the sandbox added was confinement of a command the operator had already approved. Without it, the approval card is the boundary; this residual risk is accepted. Where more confinement is wanted, the CLI's own sandbox setting gives it, and that is already built for unattended work. There is no separate strict profile, and the unused `[harness.<cli>] profile` key is dropped (decided, not built: today the key is read and ignored). [009/7#2, 009/7B#3, 020/3#10, review:g4-c14]

**ACCESS-49. The CLI reads its own login.** It uses its Keychain entry or credential file as usual. Delphi never reads, copies or stores it. [009/7B#4]

**ACCESS-50. How `claude` is launched.** The working directory is the task worktree. The base command is: [009/7B#5]

```
claude -p --input-format stream-json --output-format stream-json --verbose
  --permission-prompt-tool stdio --permission-mode manual --no-session-persistence
  --setting-sources "" --strict-mcp-config --model <resolved>
  --append-system-prompt <governance and role>
```

- `--permission-prompt-tool stdio` is the flag that turns the approval bridge on. `--permission-prompts host` alone leaves every prompt auto-denied, with a `permission_denied` system message.
- `--setting-sources ""` and `--strict-mcp-config` keep the operator's user hooks, plugins and MCP servers out. A profile that lets the CLI's own MCP servers load (ACCESS-79) runs without `--strict-mcp-config`. [009/7B#5, 020/9#4]
- With delegated approvals the mode is `auto` instead of `manual` (ACCESS-76). [020/5#2]
- `--bare` must not be used. It skips the keychain read that the login needs, so it cannot serve a seat. [009/7B#5, 021/6#4]

**ACCESS-51. How Delphi answers a permission request.** Requests that reach Delphi go through the same broker and rules as its own tools: [009/7B#6, 009/7B#15]

| Request | Answer |
| :-- | :-- |
| Read inside the worktree | Green |
| Edit or write | by the permission mode |
| `Bash` | by the `[exec]` policy: `deny`, `allow`, the read-only list, otherwise a card. It is judged as a shell string: any syntax beyond plain words and quotes always asks and never matches an allow rule, and deny rules see every segment. |
| Anything outside the worktree, on a `.git` segment, or outbound (`WebFetch`, `WebSearch`) | a card or a denial |

**ACCESS-52. The wire format.** Delphi writes one JSON line per message to the CLI's stdin. [009/7B#6]

- The user turn: `{"type":"user","message":{"role":"user","content":"..."}}`
- A request from the CLI on stdout: `{"type":"control_request","request_id":ID,"request":{"subtype":"can_use_tool","tool_name":"Bash","input":{...},"tool_use_id":...,"description":...,"blocked_path":...,"permission_suggestions":[...]}}`
- The answer on stdin: `{"type":"control_response","response":{"subtype":"success","request_id":ID,"response":{"behavior":"allow","updatedInput":<input>}}}`, or `{"behavior":"deny","message":"..."}` as the inner response. The deny message becomes the tool result the model sees, and a denied command does not run.
- Delphi must ignore `permission_suggestions`, because they would add rules to the operator's settings or switch the permission mode. It never sends `updatedPermissions`.
- The final `result` message carries `total_cost_usd` and `usage`. A `rate_limit_event` shows the subscription window (`utilization` of the seven-day limit). They are the metering source for `usage_source = reported`.

**ACCESS-53. What the CLI does not ask about.** The CLI's own read-only commands, such as `ls`, run without a request, so Delphi sees only what the CLI would ask about. The CLI refuses edits under `~/.claude/` as "sensitive" without a request, so a worktree must not live there. [009/7B#6]

**ACCESS-54. A role without a worktree** gets an empty directory, so it sees only its prompt and the tools it is given (ACCESS-66). [009/7B#15, 020/3#6]

**ACCESS-55. A Builder** has the CLI's tools on. It runs in its task worktree with every permission request decided by ACCESS-51. Its file changes come back as a worktree diff through the merge gates, like any other build. Git hooks and config are checked and restored after every tool result. Files the run changes take the span's tier. [009/7B#8, 009/7B#15]

**ACCESS-56. Trust falls when an untrusted file is read.** The CLI starts as a trusted builder, also when the project contains third-party files such as a vendor folder. When it opens or searches a file marked untrusted, the span's ceiling drops to that file's tier, and Delphi says which file caused it (decided, not built: today only the files named in the task are checked). [009/7B#10, review:g4-d01]

- This keeps the trust labels on saved work honest. The price is friction: after such a read, commands outside the sandbox are refused and web requests ask. Ordinary project files must therefore never trigger it.
- Reads made through the CLI's own shell are not seen, so they do not lower the ceiling.
- A read outside the worktree that the operator approves lowers the ceiling by that file's tier.
- Before launch the ceiling is clamped to the lowest tier of the handoff's pointers. Launch is refused if that is L1 or lower. The rest of the launch rules are in "Taint, provenance and launching a turn".

**ACCESS-57. Moving between a harness and an API endpoint.** The ratified order decides the first method. [009/7B#12]

- If a harness cannot finish a span and has not acted yet, the family's API endpoints try the same span, with a `harness.fallback` event. "Cannot finish" means it could not start, exited without a result, was not signed in, hit a rate limit, stopped responding, or is a role it cannot serve.
- If the CLI had already used a tool, no other method retries the span, because that could repeat a side effect. The task escalates.
- When every API endpoint of the family is throttled or unavailable and the family has a harness endpoint, the harness takes the span (`harness.fallback`, from `api`).
- A token-cap breach never falls back.

**ACCESS-58. A harness session is not resumed after the daemon dies.** Delphi starts the task again from its saved request, and the CLI starts again. This is deliberately not built and may come later. [009/7B#12, 009/7B#15, 021/6#2]

**ACCESS-59. Checking a CLI.** `delphi doctor` runs `claude --version`, `claude auth status --json` and `agy --version`. It shows whether the CLI is installed and signed in, `authMethod` and `subscriptionType`. It never prints the email or the organization name, because a personal organization is named after its email. A missing or signed-out CLI warns, or fails under `--require-providers`. `delphi endpoints test --probe` makes one capped, tool-less call per harness endpoint and records sign-in, reported usage and the use of the subscription window. [009/7B#13, 020/7#2]


## 7. The tool bridge

A CLI runs its own loop, so without help a role on it would be text-only: it could not set a timer, dispatch an agent or read a scoped file. That matters because a CLI sign-in is the only access for an operator with no API, including one whose organization signs in to Claude Enterprise through SSO. The bridge gives such a span Delphi's tools. [020/1#2]

**ACCESS-64. What comes from where.** What the CLI and the organization's account already provide (tools, connectors, approval policy) is the primary route. Delphi's tools fill the gaps and do what only Delphi does: timers, dispatch, scoped and provenance-stamped file tools, and native connectors. [020/1#4]

**ACCESS-65. Full capability by default.** Everything in this section is on out of the box, and an operator does not ratify it. A `[harness.<cli>]` block exists only to change what it names, and the rest keeps its defaults. The block is pinned by hash with `[access]`, so a local edit does nothing until ratified. [020/1#5, 020/3#2]

**ACCESS-66. Profile keys, `[harness.<cli>]`.** [020/3#3, 020/3#4, 020/3#5, 020/3#6, 020/3#7, 020/3#8, 020/3#9]

| Key | Default | Meaning |
| :-- | :-- | :-- |
| `bridge` | `true` | Offer Delphi's tools over the bridge. `false` gives a text-only seat. |
| `approvals` | `"delegate"` | `"delegate"` or `"delphi"`; see ACCESS-76. |
| `native_tools` | `["WebSearch", "WebFetch"]` | The CLI's own built-ins given to roles without a worktree. File access is not in the default, because Delphi's file tools carry the role's scope and provenance stamps and the CLI's cannot. Builders always get the CLI's standard set. |
| `claudeai_connectors` | `true` | Let the CLI load the MCP servers its sign-in provides. Never for a Builder. |
| `connector_reads` | `[]` | Exact `mcp__<server>__<tool>` names of connector tools that only read. They skip the Red card when approvals are `delphi`. |
| `env_allow` | `[]` | Extra environment variable names passed to the CLI. Values come from the daemon's environment. For setups configured by environment, such as `ANTHROPIC_BASE_URL`, `AWS_PROFILE` and `CLAUDE_CODE_USE_BEDROCK` (a Claude Code backed by Bedrock or Vertex). |

[020/7#6]

`[harness]` also carries its own scalar settings, `subscription_budget_tokens` and `connector_settle_secs`. Only its sub-tables are profiles. [020/3#2]

**ACCESS-67. Unknown profile keys are an error.** A typo in a pinned block must not be silently ignored. A known key with a bad value is a different mistake: it is skipped with a notice (ACCESS-99). [020/3#11, review:g4-c11]

**ACCESS-68. One server per span.** The path is: CLI, over stdio, to `delphi __mcp-bridge` (a relay), over a unix socket, to the daemon, to the span's own loop, to `exec_tool`. The bridge offers exactly the tools the role would get on an API seat: the built-ins its scope allows, `dispatch_agent` and `timer` if its manifest says so, and connector tools. The CLI is launched with `--mcp-config <file>`, and the tools appear as `mcp__delphi__<tool>`. [020/2#2, 020/2#3]

**ACCESS-69. The relay holds no policy and its command never varies.** The CLI runs `delphi __mcp-bridge` with no arguments. The socket path and a 256-bit token for the span reach it in its environment (`DELPHI_BRIDGE_SOCKET`, `DELPHI_BRIDGE_TOKEN`), never on a command line. Because the command is the same for every span, an administrator can allow it once, by name or by exact command. [020/2#4]

**ACCESS-70. The daemon side.** It listens on a unix socket in a mode-0700 directory in the temp directory, removed with the bridge. The first line of a connection must carry the token, which is compared by hash; a wrong token gets silence. It answers `initialize` (with the tool usage notes as the server's `instructions`), `ping`, `tools/list` and `tools/call`. An unknown method gets JSON-RPC `-32601`, because the CLI probes with methods of newer protocol revisions (`server/discover`). A call to a tool that was not offered is refused here and again in `exec_tool`. [020/2#5]

**ACCESS-71. A bridged call takes the same path as any other.** The call runs when it arrives, in the span's loop, through the same `exec_tool` that an API span uses: classification, taint gate, approval card, provenance stamps and events. It must not wait for a permission request, because in the CLI's `auto` mode a tool call raises none. In `manual` mode the CLI asks first, and Delphi answers `allow` for `mcp__delphi__*`, since the real gate is inside `exec_tool`. [020/2#6]

**ACCESS-72. Long calls are safe.** A dispatch or an approval can take minutes. The CLI's events buffer meanwhile, and the idle clock runs only while the loop waits for the CLI. A dispatched child that halts ends its parent after the parent has been told, as on the API path. [020/2#7]

**ACCESS-73. No two ways to touch one file.** A Builder keeps the CLI's own file and shell tools, each request answered by Delphi. The Delphi tools that do the same job (`read_file`, `list_dir`, `search`, `write_file`, `run_command`, `shell`) are not offered beside them, because one of the two ways would be outside the worktree guard. Antigravity Builders differ; see ACCESS-93. [020/2#9, review:g4-c12]

**ACCESS-74. A missing bridge fails loudly.** If the CLI's `init` says the `delphi` server is absent, or has any status but `connected` or `pending`, the span fails with `harness.bridge_unavailable`. The message names the likely cause (an organization policy that allows only managed MCP servers) and the remedy. The failure is retryable, because nothing has run, so an API endpoint may serve the span. The span never runs on without the tools it was told it had. [020/2#10]

**ACCESS-75. What is recorded.** [020/2#8]

- `harness.started` lists the bridge tools, the built-ins, the approvals mode and whether account connectors are on.
- `harness.bridge_call` records each call: name, CLI call id, arguments, result and `duration_ms`, from the call arriving to its answer, so waiting for a card counts. A connector result is a pointer to the payload store.
- `harness.bridge_refused {not_offered, tools, bad_connections}` is logged once when the span ends. It counts what the bridge turned away by itself, with the first ten distinct names at 60 characters each, and never arguments.
- A bridge tool counts as acting, so the span cannot be retried by another method, unless it is `read_file`, `list_dir`, `search` or `check`.

### Who answers approvals

**ACCESS-76. `approvals = "delegate"` or `"delphi"`.** [020/1#6, 020/5#2, 020/5#3]

- `delegate`, the default, applies to roles that do not edit files or run commands. The CLI starts with `--permission-mode auto`. The organization's managed settings and the CLI's own classifier answer first, as the stronger authority. Only requests nobody else can settle reach Delphi, and the operator is asked once. An outbound request is then Amber instead of Red.
- `delphi`: Delphi's tiers, taint gates and cards answer every request, as in ACCESS-51.

**ACCESS-77. What delegation does not change.** [020/5#4]

- Delphi's own tools: their approvals are inside `exec_tool` in both modes.
- Builders: always `manual`, always Delphi's rules. The path guard, `.git` protection, the exec policy and the merge gates depend on seeing each request.
- The refusal to launch a span tainted at L1 or lower.
- Provenance stamps and the log.

**ACCESS-78. The accepted cost of delegation.** A request that the CLI's policy or classifier approves never reaches Delphi. Delphi's extra tiers, such as Red for outbound, do not apply to it, and the log shows the tool use (`harness.tool`) but no approval. The operator accepted this because the organization's policy is the stronger authority. [020/5#5]

### The account's own connectors

These are MCP servers the CLI loads from its sign-in, or that the operator configured for the CLI. Both are treated alike. They are separate from Delphi's native connectors in section 10, which reach the CLI through the bridge like any Delphi tool. [020/6#4, 020/6#8, 010/2#6]

**ACCESS-79. On by default, with two exceptions.** `claudeai_connectors = true` is the default. They are never on for a Builder or a Council seat. A workspace turns them off with `claudeai_connectors = false`. [020/6#3, 010/2#6]

**ACCESS-80. Their credentials stay the CLI's.** Delphi never reads, copies or stores them. The organization decides which connectors an account has. [020/6#4]

**ACCESS-81. Tainted from first sight.** A tool use named `mcp__<server>__…`, other than `mcp__delphi__…`, sets the span to L0 (`external_untrusted`) when it is seen, whether or not the CLI asked. In `auto` mode it does not ask. [020/6#5]

**ACCESS-82. Reads and writes.** Delphi cannot tell them apart by name. With `approvals = "delphi"`, the tools listed in `connector_reads` are allowed without a card, and any other connector tool is a Red card that no permission mode waives. With `delegate`, calls the CLI's policy or classifier approves never reach this check, so the organization's policy governs connector writes. Anything that still reaches Delphi is a Red card unless listed. [020/6#6]

**ACCESS-83. Waiting for them to load.** The CLI loads these connectors in the background, so a model asked at once may not be offered them. Before the first turn Delphi asks the CLI for its MCP status (`control_request` `mcp_status`). It stops when nothing is pending, every server a previous session had is connected, and three answers in a row agree; or after `[harness] connector_settle_secs`, default 10. A CLI that does not answer is not waited on. `CLAUDE_CODE_MCP_CONNECTOR_PREWAIT_MS` does not help. [020/6#7]

### Enterprise sign-in and organization policy

**ACCESS-84. An SSO seat is an ordinary harness endpoint.** A seat signed in with `claude auth login --sso` uses `harness = "claude"` and `credential = "harness-login"`. Delphi never touches the login. An Enterprise seat has its own rate windows; the usual exhaustion handling (`harness.fallback`, the pool) and metering apply unchanged. [020/7#2, 020/7#7]

**ACCESS-85. Organization policy can keep the bridge out.** Managed settings still apply to a CLI started with `--setting-sources ""`, and can keep out the bridge and the account's connectors. `delphi doctor` reads the policy files the CLI itself reads: [020/7#3]

- `/Library/Application Support/ClaudeCode/managed-settings.json` on macOS, `/etc/claude-code/managed-settings.json` elsewhere;
- a `managed-settings.d/` directory;
- or the file named by `CLAUDE_CODE_MANAGED_SETTINGS_PATH`.

It reports one of: no local policy; a policy that does not keep the bridge out; denied; or an allowlist (`allowedMcpServers`) that does not list it. The last two print the entry an administrator should add. A policy delivered from the organization's admin console is not a file and cannot be read. Doctor says so and points to `delphi endpoints test --probe`, which starts the CLI and shows what loaded.

**ACCESS-86. The administrator's entry.** Either form works. The command form pins the executable. Until the entry is added the span fails loudly (ACCESS-74), and `bridge = false` runs the seat text-only. [020/7#4]

```json
{"allowedMcpServers": [{"serverName": "delphi"}, {"serverCommand": ["/path/to/delphi", "__mcp-bridge"]}]}
```

**ACCESS-87. First run on an SSO machine.** Run `claude auth login --sso`, then `delphi doctor` (profile, sign-in, policy), then `delphi endpoints test --probe` (did the bridge load, which connectors). If the probe says `NOT loaded`, send the doctor snippet to the administrator. [020/7#5]

## 8. The bridge and gate for Antigravity (`agy`)

The Gemini subscription's CLI is `agy`. The Gemini CLI refuses personal Google sign-in, so a `harness = "gemini"` endpoint is accepted by the config but reports that it is unsupported. `agy` has no approval bridge, and its own tools cannot be turned off, so Delphi puts a gate in front of them. [009/7B#11, 020/8.1#5]

**ACCESS-88. Everything lives in the span's own directory.** Delphi writes a `.agents/` directory in the span's working directory and touches nothing in `~/.gemini`. The global route is closed for three reasons: `agy mcp add` writes a user-global file; a per-machine setting cannot carry a per-span token; and an isolated `HOME` fails authentication on macOS, where working around it would expose the login keychain. [020/8.1#2, 020/8.1#3, 020/8.1#4, 020/8.2#2]

**ACCESS-89. What Delphi writes.** With `[harness.agy] bridge` on, which is the default: [020/8.3#2, 020/8.3#3, 020/8.2#6]

- `plugins/delphi/` carries the same relay config the Claude CLI gets. The tools appear as `mcp_delphi_delphi_<tool>`. The bridge marks them `_meta: {"antigravity/alwaysLoad": true}`, or `agy` would reach them only through its generic `call_mcp_tool`.
- `hooks.json` holds one `PreToolUse` hook, matcher `.*`, whose command is `DELPHI_BRIDGE_SOCKET=… DELPHI_BRIDGE_TOKEN=… delphi __agy-hook`, with the values single-quoted.
- Files are mode 0600 in directories of mode 0700. An earlier span's `.agents/` is replaced, and nothing else in the directory is touched.

**ACCESS-90. The gate.** The hook runs before every tool step. It holds no policy: it asks the bridge on the span's socket (`delphi/hook`), so a stranger without the token gets nothing. Delphi's tools and the profile's web tools are allowed, and everything else is denied. [020/8.2#3, 020/8.3#4]

- **It fails closed.** The hook prints a denial for anything it cannot read, reach or understand, and exits 0. `agy` itself denies when a hook exits non-zero, prints garbage or nothing, is missing, or times out. [020/8.2#4, 020/8.3#7]
- **A denial gives a reason the model can use.** It names the Delphi tools and the allowed web tools. `call_mcp_tool` is denied with a pointer to the direct names. This also steers a model that prefers a built-in, such as `schedule` over `timer`. [020/8.3#6, 020/8.5#5]
- **The model is told.** The harness note names the tools as `agy` shows them and says that its own shell, file, browser, scheduling and subagent tools are switched off. [020/8.3#5]
- **It is logged.** Every denial and every allowed CLI tool is a `harness.gate` event (tool, decision, a short summary of the arguments). Delphi's own tools are logged once, as `harness.bridge_call`. `harness.started` says `gated: true`. [020/8.3#8]

**ACCESS-91. Profile keys that `agy` reads.** It reads `bridge`, `native_tools` and `env_allow`. In `native_tools`, `WebSearch` and `WebFetch` become `search_web` and `read_url_content`, a name that is already an `agy` tool is kept, and a name only the Claude CLI knows is dropped. `approvals`, `claudeai_connectors` and `connector_reads` mean nothing to it. With `bridge = false` the seat gives advice only. [020/3#11, 020/8.3#11]

**ACCESS-92. Trust follows evidence.** An `agy` span starts at L0, because the CLI can read any file the operator can. It starts trusted only if a conformance record is verified, is under 14 days old, and has the version that `agy --version` reports now (asked at most every five minutes). [009/7B#11, 020/8.3#9, 020/8.6#5]

- While a span is untrusted, the actions that need a trusted span (`dispatch_agent`, writing specs) ask the operator on a Red card. [020/8.3#9]
- A trusted span drops to L0 the moment the gate lets a web tool through. The gate raises the flag before the CLI runs the tool, and the span's loop checks it before each Delphi call, so no call runs on the old footing. [020/8.6#5]

The probe, `delphi endpoints test --probe`, starts the real `agy` behind a gate that allows only a Delphi stub tool. It asks for one call each of: Delphi's tool, a shell command, a file create, a file edit, a file read, a directory listing, web search, web read, the browser, a subagent and a schedule. Results: [020/8.6#2, 020/8.6#3, 020/8.6#4, 020/8.6#5]

| Result | Meaning |
| :-- | :-- |
| verified | Delphi's tool was served; the gate met and denied a shell and at least five kinds of tool; no file was created, changed or added. The record is `local/agy-gate.json`: endpoint, `agy --version`, time, and the tools and kinds met. |
| FAILED | A file was created, changed or appeared although the gate should have denied the call. The seat is marked degraded and the note says so. |
| unproven | Nothing got through, but the model reached for too few kinds. Run it again. |
| not served | The plugin did not load, or this `agy` no longer honors `.agents/`. [020/8.3#11] |

`delphi doctor` and the tool inventory report the same result. Coverage by the hook can only be sampled, not proven, and `agy`'s hook semantics and tool names can change. That is why the probe is repeated per version and the project check (ACCESS-95) always runs. [020/8.3#11, 020/8.5#2, 020/8.5#4]

**ACCESS-93. `agy` as a Builder.** A Gemini seat may build only when the bridge is on, the conformance record is verified for the installed version, and the record says `builder_ready`: the probe saw `read_file`, `write_file` and `edit_file` fire under exactly those names. A CLI that names its edit tool differently would have every edit denied, so such a seat keeps its trust but is not sent Builders, and the probe says which names it saw. A record without the field needs a new probe. Without the evidence a Builder goes to another seat, and `run_harness` refuses it with the reason if it is routed there anyway. [020/8.7#2, 020/8.7#7]

- **File edits** use `agy`'s own `read_file`, `write_file` and `edit_file` under `--mode accept-edits`. A hook's `allow` is not enough by itself, because `agy`'s own permission layer cannot ask anyone when it runs headless. The gate hands these three calls to the span's loop, which judges them as it judges a Claude Builder's: inside the worktree, never `.git`, under the taint ceiling, and by the operator's approval mode, so that `accept-edits` raises no card. A read outside the tree is a card and a taint. [020/8.7#3, 020/8.7#4, review:g4-f17]
- **The hook stays open while a card is up.** `DELPHI_HOOK_WAIT` is the card timeout plus a minute, and the `timeout` in `hooks.json` is five seconds more. [020/8.7#4]
- **Commands** go through Delphi's own command tool, which an `agy` Builder keeps, and through Delphi's command rules. The native shell is denied with a reason that names it. [020/8.7#4]
- `--dangerously-skip-permissions` is never passed. It would make a hook that failed to load an open door. [020/8.7#3, 021/3#11]

**ACCESS-94. The gate's directory is off limits.** For a Builder, the gate's files sit in the checkout, because `agy` loads `.agents/` from its workspace. [020/8.7#5]

- A project with its own `.agents` folder cannot be built with `agy`: the folder is never overwritten, and the task must use another account. [review:g4-f20]
- The files are removed however the span ends, so `git add` never sees them.
- A file path or Delphi command that names the directory is denied with a reason.
- They are compared byte for byte at the end. A changed `.agents` discards the run.

**ACCESS-95. Checks after an `agy` run.**

- The run is discarded when `git status` of a registered project differs before and after. Two kinds of path are left out of the comparison: paths under `.claude/worktrees/`, which other sessions make and remove; and a path that Delphi's own research writer wrote at or after the seat's start and whose file still has exactly those bytes, counted in `own_writes_count`. Any other path, or a Delphi-written file edited afterwards, still discards the run. [020/8.7#6]
- Every changed path name, never contents, is stored redacted in the event `harness.checkout_guard`, with `ignored_count`. The seat's note shows the first five and `+N more`. [020/8.7#6]
- If the worktree changed but the gate allowed no write or Delphi command, the gate was not in force, and the run is discarded. [020/8.7#8]

**ACCESS-96. The operator's own global hooks and plugins** for `agy` load in addition. They are the operator's. [020/8.5#3]

**ACCESS-97. Every array in a tool's schema has an `items` key.** Gemini rejects the whole request, and so the whole span, if one is missing. A test checks every tool Delphi defines. The bridge adds `items: {}` where it is missing in the schemas it gives a gated server, because a connector's schema comes from a remote server and is not Delphi's to correct. [020/8.3#10]

**ACCESS-98. What a gated seat can do.** An `agy` span gets the same Delphi tools as a Claude span: `timer`, `dispatch_agent`, scoped file reads and native connectors. The orchestrator can therefore run on Gemini when Claude's quota is out, and the other way round, by `[access] role_family` or a handoff's `model_family`. [020/8.4#2]

## 9. CLI options, keys and structured answers

**ACCESS-99. Options are ratified keys.** Every option below is a key in the ratified `[harness.claude]` or `[harness.agy]` block, so a local edit cannot widen what a span reaches. Nothing is read from a role manifest or from model output. An absent key changes nothing. A bad value is skipped and shown as an attach notice. [021/1#2, 021/1#3]

**ACCESS-100. Options for `[harness.claude]`.** [021/2#2, 021/2#3, 021/2#4, 021/2#5, 021/2#6, 021/2#7, 021/2#8, 021/2#9, 021/2#10, 021/2#11, 021/2#12, 021/2#13]

| Key | Flag | What it does |
| :-- | :-- | :-- |
| `effort` | `--effort` | `low`, `medium`, `high`, `xhigh` or `max`. The cheapest lever on a seat with a usage window. |
| `max_turns` | `--max-turns` | Ends a runaway span with `error_max_turns` instead of waiting for the token cap. |
| `max_budget_usd` | `--max-budget-usd` | The CLI stops at this estimated spend. It is real money only on an API key; on a login it caps tokens by proxy. |
| `fallback_models` | `--fallback-model` | Models tried in order when the primary is overloaded or retired. |
| `partial_messages` | `--include-partial-messages` | Token-level streaming to the console. The finished text is not shown twice, and a subagent's partial lines are ignored. |
| `session` | `--no-session-persistence`, or none | `"ephemeral"` (default) saves nothing. `"persist"` keeps the transcript under the CLI's config directory and logs `harness.session {session_id}`. |
| `add_dirs` | `--add-dir` | Absolute paths the span may read and edit. Only a span with tools gets them. |
| `[harness.claude.agents.<name>]` | `--agents` | The CLI's own subagents (`description`, `prompt`, `tools`, `model`). Only a span with tools gets them. |
| `[harness.claude.settings]` | `--settings` | Inline settings JSON over the blank setting sources, for example observational `hooks`. See ACCESS-101. |
| `json_schema` | `--json-schema` | A JSON Schema as text, not a path. The CLI validates its final answer, and the span's text becomes that answer as compact JSON. The CLI's own `StructuredOutput` tool is allowed without asking. |

**ACCESS-101. Hooks that can allow are refused.** A `PreToolUse` or `PermissionRequest` hook in `[harness.claude.settings]`, or in the `hooks` table of a `[harness.claude.agents.<name>]`, is refused when the config is parsed, with a notice on attach that names the key. Its decision exists only at run time, so Delphi removes the ability to configure it rather than try to prove outcomes. The rest of `[harness.claude]` still applies, and other hook kinds are unchanged. For guards, use `[[hooks.deny]]`. [021/2#11, 021/2#14]

**ACCESS-102. Options for `[harness.agy]`.** [021/3#2, 021/3#3, 021/3#4, 021/3#5, 021/3#6, 021/3#7, 021/3#8, 021/3#9]

| Key | Flag | What it does |
| :-- | :-- | :-- |
| `mode` | `--mode` | `plan`, `accept-edits` or `auto`. Off by default: `plan` is not purely read-only. It writes a plan file under `~/.gemini/antigravity-cli/brain/` and takes extra turns. The check after the run still applies. |
| `effort` | `--effort` | As for Claude. |
| `json_schema` | `--json-schema` | JSON text or a path. |
| `sandbox` | `--sandbox` | Terminal commands run with restrictions. |
| `print_timeout_secs` | `--print-timeout` | A time limit inside the CLI, next to Delphi's idle kill. |
| `session` | `--conversation` | A resume names the conversation. The `conversation_id` of the init event is logged as the session id. `agy` cannot fork a session. |
| `add_dirs` | `--add-dir` | As for Claude; only a span with tools. |

**ACCESS-103. Always and never, for `agy`.** `--disable-slash-commands` is always passed, so that a prompt beginning with `/` is not expanded into a skill or command. `--agent`, `agy mcp` and `agy plugin` are not used, because they change global CLI state outside the workspace. [021/1#2, 021/3#10, 021/3#11]

**ACCESS-104. A harness on an API key.** An endpoint with `path = "harness"` and `credential = "keychain:…"`, `env:…` or `command:[…]` runs the CLI on that key. This is built and tested with stand-in CLIs, not against a real key. [021/4#2, 021/4#3, 021/4#10]

- The daemon resolves the key, registers it with the redactor, and puts it only in the child's environment as `ANTHROPIC_API_KEY`: never an argument, never `Launch.env`, never `Debug` output, never the log. [021/4#4]
- The span is billed to the key, since the key wins over the subscription login in headless mode. [021/4#5]
- A keyed span follows ACCESS-47: the built-in limit is in tokens; Delphi warns and continues when the operator is present, and stops an unattended run there (decided, not built: today every keyed span stops at $2.00). A `max_budget_usd` that the operator set is always obeyed. The price is that a run the operator does not stop can cost more than $2. [021/4#6, review:g4-d14]
- A key that cannot be resolved fails the span. It never falls back to the operator's login. [021/4#8]
- A keyed `agy` endpoint is refused with a message, because `agy` has no confirmed API-key mode. A Gemini key goes through `family = "gemini"`, `path = "api"`. [021/4#9]

**ACCESS-105. Structured answers per handoff.** `Engine::schemas` maps a handoff id to a JSON Schema, and a span built from that handoff passes it to its CLI. A `json_schema` in the profile wins if both exist. Any role with a fixed answer shape can use this. [021/5#2, 021/5#3]

Council Round 2 uses it. `critique_schema()` describes `recommendation`, `alternative`, `findings[{severity, title}]` and `concur`. `parse_critique` reads either that object or the line format, so API endpoints and CLIs both work. In both, no readable recommendation is no critique, an alternative needs a label, and a finding with an unreadable severity still blocks as a P1. [021/5#2]

**ACCESS-106. Vendor features Delphi does not use.** Channels, `/goal`, Remote Control, cloud sessions and agent teams overlap Delphi's daemon, relay and Council, or route work through the vendor's infrastructure. [021/6#3]

## 10. What a model is told it can do

**ACCESS-107. The orchestrator knows what every model path can do.** Any role whose manifest has `agent-dispatch` gets a context slice, `@runtime/tool-inventory` (tier L3, made by the daemon). For every allowed endpoint it says what a task served there can do. [020/1#7, 020/4#4]

- An API seat is FULL.
- A Claude seat states whether the bridge is on, the built-ins, whether the CLI's own MCP servers load, who answers approvals, and the tools and servers the CLI last reported.
- An `agy` seat reports its probe result (ACCESS-92). With no bridge it is ADVICE-ONLY, with why and what it is good for. [020/4#4, 020/8.3#11]
- A tool the organization's policy removed shows as missing from the last report, not as assumed.

**ACCESS-108. The record behind it.** Every session's `init` (tool names, MCP servers and their states) is stored per endpoint in `local/harness-tools.json`. `delphi endpoints test --probe` writes the same record, so the picture exists before the first span. The file is read again on use, so the daemon and the probe share it. [020/4#3]

**ACCESS-109. A refused path says what a path looks like.** Without this, models guessed paths again and again, because the project's name is part of the path and was never given. The refusal begins `denied:` and gives the forms: `@project/<name>/…` (a project is named by its folder, and `@project/` alone is not a path), `@worktree/…`, `missions/…` and `specs/…`. Where the task's context is at hand, it also names the projects the task can read, with an example. Names are the operator's own folder names reduced to letters, digits, `-`, `_` and `.`, at most eight. Nothing becomes readable and no path is listed. Letting `list_dir @project/` return project names is not done; it would be a new listing and needs its own decision. [020/4#5]

## 11. Native connectors

Delphi gives agents access to outside services by running the connectors itself, as an MCP client inside the daemon. The v1 services are Slack, Google Drive, Google Calendar, Gmail and Zoom. The roles meant for them are `orchestrator` and `strategist`. Google is the pilot. Slack and Zoom each depend on an administrative step with the provider and follow when the operator is ready. Connector sources used in research are in "Reaching sources: connectors, triage and failed fetches". [010/1#2, 010/1#3, 010/3#3, 010/10#3]

### How a connector call runs

**ACCESS-110. The host is in the daemon.** `ConnectorHost`, in `delphi-engine`, owns the token store and one MCP client session per connected connector. It never runs in a sandbox or an agent's process. [010/2#3]

**ACCESS-111. One pipeline.** Every connector call passes the same steps as `read_file` and `write_file`: classify, taint gate, approval if needed, execute, persist. There is no second code path. [010/2#2, 010/2#5]

**ACCESS-112. Names and roles.** Tools are named `<connector>.<tool>`, for example `slack.search_messages`. They are offered to a span only if its role is on the connector's ratified `roles` list. `Registry::register_external` refuses a name that is already registered, so a server can never shadow `read_file` or another connector's tool. [010/2#4]

**ACCESS-113. Any model that can call tools can use them.** Connector tools are ordinary Delphi tools, so they work on every access path that supports tool calls. Claude and Gemini are the v1 families. [010/1#4, 010/11#2]

**ACCESS-114. Transport and client.** Remote servers use Streamable HTTP; all five v1 connectors do. Local servers over stdio come later. The client is the official Rust SDK, `rmcp`, behind a small `McpSession` trait (`list_tools`, `call_tool`). It negotiates the protocol version with a floor of 2025-11-25. Policy code (taint, approvals, path guard, pinning) stays in Delphi's tree. [010/2#7, 010/2#8]

**ACCESS-115. The network allowlist.** `hosts` lists exact names, with no wildcards. The daemon refuses any other host, including through a redirect, and logs the refusal. The URL is checked before anything is sent: https only, loopback excepted. Only 307 and 308 redirects are followed, only to a listed host, at most 3 hops. Tokens never appear in errors. [010/3#3, 010/3#7, 010/2#8]

### The ratified catalog

**ACCESS-116. The configuration.** Nothing is read from an unratified edit. [010/3#2, 010/3#3]

```toml
[auth.google]                        # the login; see ACCESS-14
flow = "loopback_pkce"
issuer = "https://accounts.google.com"
client_id = "<from the operator's Google Cloud project>"
client_secret = "keychain:google-client-secret"  # only if the provider requires one
scopes = ["openid", "email", "https://www.googleapis.com/auth/drive.readonly"]
# redirect_port = 8765               # a fixed port for providers that register exact redirect URIs

[connectors.drive]
url = "https://drivemcp.googleapis.com/mcp"
hosts = ["drivemcp.googleapis.com", "openidconnect.googleapis.com"]   # exact names; no wildcards
login = "google"                     # the name of the [auth.<name>] block it signs in with
identity = "google"                  # the name of the identity check that says who signed in
account = "you@example.com"          # required: team id (Slack) or email (Google, Zoom); checked after login
roles = ["orchestrator", "strategist"]   # canonical role ids; never a Council seat
tools = { search_files = "read", read_file = "read", list_folder = "read" }   # each read, draft or write
max_arg_chars = 128                  # cap on any single string argument of a call
calls_per_minute = 30                # the default
max_result_chars = 20000             # the default
first_use = "allow"                  # read tools: "allow" (Green) or "ask" (Amber once per task)
```

`first_use` defaults to `"allow"` (decided, not built: today the default is `"ask"`). [review:g4-f13, review:g4-d15]

**ACCESS-117. `tools` is Delphi's own allowlist and classification.** A server's tool annotations and descriptions are untrusted. A tool that is not listed is invisible to agents. A listed tool has the class the operator ratified: `read`, `draft` or `write`. [010/3#4, review:g4-f13]

**ACCESS-118. Definitions are pinned.** At ratification Delphi records a hash of each allowed tool's name, input schema and description. A description is an instruction to the model, so a poisoned one is a way to inject instructions. If the server later changes any of the three, that tool alone is disabled, and the console shows a diff card to ratify it again in one step. [010/3#5]

**ACCESS-119. Descriptions are data.** They never enter the system channel. The model sees them as tool metadata only after the daemon has escaped delimiter strings. [010/3#6]

### Login

**ACCESS-120. The operator signs in, in a browser.** Connectors use OAuth 2.1 with PKCE, protected-resource discovery and resource indicators. `delphi auth login <connector>` starts it. Delphi never reuses another tool's login. [010/4#2, 010/4#3]

**ACCESS-121. The loopback listener.** The default is an authorization code with PKCE and a loopback redirect. The daemon prints and opens the authorization URL. The listener: [010/4#4, 010/4#13]

- binds `127.0.0.1` only, on an ephemeral port, with the redirect URI `http://127.0.0.1:<port>/callback` where the provider allows any loopback port;
- requires the `Host` header to be `127.0.0.1:<port>`;
- checks a fresh 256-bit `state` per login and PKCE `S256`;
- rejects any request with a cross-site `Sec-Fetch-Site` or an `Origin` header, so that a web page cannot drive it;
- accepts one callback, and closes after success or 120 seconds.

**ACCESS-122. A fixed port.** Providers that register exact redirect URIs use the ratified `redirect_port`. If it is in use, login stops with a clear error instead of picking another port. [010/4#13]

**ACCESS-123. Without a local browser.** Device code is used where the provider supports it. Otherwise `delphi auth login --manual` prints the URL and accepts the pasted callback URL. This also covers a fixed port that fails. [010/4#5, 010/4#13]

**ACCESS-124. Client registration.** Dynamic registration or a client-ID metadata document is preferred where the server supports it. Where it does not, the operator registers an app with the provider and puts `client_id` in the ratified `[auth.<name>]` block that the connector's `login` names. Delphi ships no client ids or secrets. [010/4#6]

**ACCESS-125. Token storage.** Only the refresh token, and a client secret if there is one, is stored, in the OS keychain under a name Delphi owns. Access tokens live in daemon memory, are refreshed before expiry, and are registered with the redactor for their lifetime. [010/4#7]

**ACCESS-126. Authority of a token.** It acts as the signed-in user, with the provider's own permissions. Delphi requests the smallest read-only scope set that supports the ratified tools. A write tool needs its write scope listed and ratified. [010/4#8]

**ACCESS-127. Expiry or revocation mid-task** pauses the call with `re-authenticate <connector>`. It is never retried with another account. [010/4#9]

**ACCESS-128. Admin approval.** Some providers need a workspace admin to approve the app. `delphi auth login` explains this when the provider returns that error. [010/4#10]

**ACCESS-129. A host session may start a sign-in when the operator asks; Delphi's own agents may not.** The operator's coding tool runs `delphi auth login` when they ask for it (decided, not built: today it demands a terminal). It works only for a connector the operator has already ratified, and the operator finishes it in their browser. The account check (ACCESS-130) still applies. Delphi cannot prove that the words were the operator's, but a terminal never proved that either. [010/4#11, review:g4-d10]

None of Delphi's own agents can start, finish or switch a login. For an agent that has only Delphi's tools this is a real boundary, since no Delphi tool does it. Logout still runs only from the console, with a terminal challenge.

**ACCESS-130. Account pinning.** After the token exchange the daemon asks the provider who signed in (`auth.test`, `userinfo`, the Zoom user endpoint) and compares it with the ratified `account`. A mismatch discards the token and fails closed, so that personal mail never lands in a work mission because the wrong browser profile was signed in. [010/4#12]

### Trust and approval

**ACCESS-131. Everything a connector returns is L0.** Results are stamped `external_untrusted` and lower the calling span's ceiling. v1 never stamps connector content higher, even from the operator's own mailbox, because other people wrote most of it. A child span inherits its parent's ceiling, and a parent inherits what its child read. [010/5#2, 010/5#5]

**ACCESS-132. A connector write is Red at every taint level and never denied.** It has its own gate, `Action::ConnectorWrite`. Ordinary outbound actions are denied when a span is tainted, so without this gate, reading a thread would make replying to it impossible. The control is the operator's approval of the exact payload. Worktree writes, code execution and ordinary outbound actions stay denied at L1 and below. [010/5#3]

**ACCESS-133. Promoting a note.** Notes written by a tainted span are L0. To use one in later work, the operator reviews and approves it in the console. The card shows the rendered text with any section delimiter or instruction-shaped line highlighted ("ignore previous…", tool-call syntax). Delphi then stamps that file's hash at L4 through the path ratification uses (`provenance.stamp`). Promoted content is still wrapped as quoted data when a later span reads it. This keeps research usable without letting a tainted span launder content into a trusted artifact. [010/5#4]

**ACCESS-134. Tiers by tool class.** [010/6#2, 010/6#3, 010/6#4, 010/6#5, 010/6#6, review:g4-d15, review:g4-c16]

| Tool class | Tier | Rules |
| :-- | :-- | :-- |
| `read` | Green: a read tool the operator ratified runs without a card (decided, not built). Delphi asks again if a model provider that the ratify screen did not name would see the data. With `first_use = "ask"`: Amber on first use per task per connector, then Green for that task. | What leaves the machine is decided once, at ratification, with the providers named (ACCESS-143). A card names the connector, the account and the scopes. `[a]` allow-similar is scoped to the task. |
| `read` with a non-empty query or search argument, from a span at L1 or below | Amber every time, showing the query text | A tainted span could otherwise leak data through search strings. `first_use` never applies here. A read with a query from a task that has read private text also asks, whatever the span's level (LABEL-116). |
| `draft` that stays private and unsent, from a span above L1 (a Gmail draft, a meeting or calendar hold with no invitees) | Amber | Its own card for every call, with the full payload. No mode and no `[a]` covers it. The one exception is a meeting or hold with no invitees: it reaches nobody else, so the operator may allow such drafts for the session (decided, not built). |
| `draft` from a span at L1 or below, or one that names recipients or invitees | Red | As `write`. |
| `write` that leaves the account: sends, posts, shares, invites or deletes | Red | No mode ever approves it. The card shows the full payload, bound to its hash. `[a]` is refused. |

**ACCESS-135. The write card.** It shows the destination (account, channel or recipients), the full payload and its hash. This is the defense against quiet leaks: the agent cannot post what it read without the operator seeing it. [010/6#7]

**ACCESS-136. Why drafts get their own card.** A tainted span could otherwise create unlimited drafts, holds or meeting titles that carry data it read, all covered by one earlier approval. A draft card refuses `[a]`, records no grant and hides the option in the console, except that a meeting or hold with no invitees may be allowed for the session (ACCESS-134). Adding invitees makes it a full outside action with a Red card. A draft from a span at L1 or below has `Action::ConnectorWrite` semantics. [010/6#10, 010/6#11, 010/6#12, 010/6#14, review:g4-c16]

**ACCESS-137. Detecting recipients.** Detection is conservative. [010/6#13]

- Keys are normalized (case, `_`, `-`) and matched by stem: `to`/`cc`/`bcc`, recipient, attendee, invitee, guest, participant, email, address, collaborator, share-with.
- String values that hold an email address or a `To:`/`Cc:`/`Bcc:` header count.
- An opaque body (`raw`, `mime`, `rfc822`, or a long base64-looking string) counts, because it can hide recipients.
- A tool that sends should be classed `write` regardless.

**ACCESS-138. Arguments are bounded and checked.** A read can also leak, by carrying data in a search query. Every string argument is capped at `max_arg_chars` (default 128). The daemon refuses a call whose arguments contain a registered secret or a credential-shaped string. What remains possible is that short, non-secret fragments of workspace content reach the provider's search endpoint. That host is the user's own service, the ratify screen says so, and the stored arguments make it visible afterwards. [010/6#8]

**ACCESS-139. Rate and size caps** (calls per minute, results per call) are set per connector in the ratified catalog. The defaults are 30 calls a minute and 20,000 characters a result. [review:g4-f13] Exceeding one pauses the span and escalates. Nothing is dropped silently. [010/6#9]

### Results and privacy

**ACCESS-140. Large results are stored, not stuffed into the context.** A result over the per-call cap goes to the payload store. The model gets a bounded excerpt and a pointer (payload hash and line range) that `read_file` can read in slices. [010/8#2]

**ACCESS-141. The payload store.** Raw results hold private mail and chat, so `events.jsonl` records only the call's metadata, size, truncation and blake3 hash. [010/8#3]

- The redacted payload goes to `$DELPHI_HOME/workspaces/<name>/payloads/<blake3>`, mode 0600, and is fsynced before the event that references it.
- Agents reach it only as `@payload/<blake3>`. The name must match `^[0-9a-f]{64}$` exactly and resolve to a regular file under the store. No other path reads the directory.
- `gc` deletes payloads after the ratified `connector_result_retention_days`, default 7 for closed missions. The hash and metadata remain. A replayed call whose payload expired reports `payload expired` instead of failing.
- A quota per workspace, default 500 MB, refuses new payloads past the limit and escalates instead of filling the disk.

**ACCESS-142. Events.** `connector.call` (connector, tool, class, arguments, account), `connector.result` (size, truncation, hash), `connector.denied` and `connector.reauth_required`. The usage ledger records calls per connector. [010/8#4]

**ACCESS-143. The model provider sees what the agent reads.** Connector content goes to whichever model endpoint runs the span. The screen on which the operator ratifies a connector names the model providers that will see its data, and Delphi asks again if a different provider would see it (decided, not built). The price is that no card at the start of each task repeats the reminder. `[workspace] isolated` and `allowed_endpoints` bound where it can go. [010/8#5, review:g4-d15]

**ACCESS-144. An unresolved write is never retried.** Remote tools have no idempotency keys. If a crash falls between a write's approval and its result, recovery asks the operator whether it happened. A connector may supply a query that proposes an answer, such as searching sent messages by subject and time. [010/10#11]

### The five services

**ACCESS-145. Endpoints, scopes and registration needs below are assumptions until the probes pass.** They come from secondary sources and must be confirmed before a connector ships. Connector support is built but has never been run against the real services: Google, Slack and Zoom are unproven. [review:g4-f18] Each connector has a recorded-fixture contract test and a separate opt-in live probe, and can ship alone. [010/7#2, 010/9#2, 010/10#3, 010/10#13]

| Service | Server | `read` | Amber | Red |
| :-- | :-- | :-- | :-- | :-- |
| Slack | `https://mcp.slack.com/mcp` | search messages, read a channel or thread, list channels, read a user profile | none | post a message, add a reaction |
| Google Drive | `drivemcp.googleapis.com` (reported) | search files, read a document or spreadsheet as text, list a folder | none | none: no write tools in v1 |
| Google Calendar | `calendarmcp.googleapis.com` (reported) | list calendars and events, read an event, free/busy | create a private hold with no invitees | create or change an event with attendees, delete an event |
| Gmail | `gmailmcp.googleapis.com` (reported) | search, read a message or thread | create a draft | send |
| Zoom | `mcp.zoom.us` (reported) | list meetings, read meeting details, read recordings and transcripts the user can access | create a meeting with no invitees | create a meeting with invitees, update or delete a meeting |

[010/7.1#2, 010/7.1#3, 010/7.2#2, 010/7.2#3, 010/7.3#2, 010/7.3#3, 010/7.4#2, 010/7.4#3, 010/7.5#2, 010/7.5#3]

**ACCESS-146. Setup needs.** Slack acts as the signed-in user, and a workspace admin must approve the app. Drive, Calendar and Gmail share one OAuth client that the operator creates in their own Google Cloud project. Zoom needs an app the operator creates in the Zoom Marketplace, with manual registration and PKCE. [010/7.1#2, 010/7.2#2, 010/7.3#2, 010/7.4#2, 010/7.5#2]

**ACCESS-147. Service-specific handling.**

- **Slack:** messages are written by other people and can carry injected instructions. Private channels and direct messages must be opt-in by a ratified channel list where the server supports it; otherwise the connector is limited to scopes that exclude them. Results keep threads (author, time, permalink), resolve user and channel names, and page into context pointers. [010/7.1#4, 010/7.1#5]
- **Drive:** Docs and Sheets are exported to Markdown and CSV, size-capped with a pointer to the rest. File id and revision are kept in the stamp, so that a second read shows whether the document changed. [010/7.2#4]
- **Calendar:** time zones and recurring events are correct (expanded instances with the rule shown), all-day and timed events are told apart, and attendee lists are in the Red card. [010/7.3#4]
- **Gmail:** email is the largest injection surface in the catalog and carries other people's personal data. Message bodies are always L0. Quoted history and long threads are cut to the new text with a pointer to the rest. Plain text is preferred and HTML converted. Attachments are listed but not fetched in v1. Headers are shown (from, to, date, message id). [010/7.4#4, 010/7.4#5]
- **Zoom:** transcripts are chunked with timestamps and speaker names. Long ones are stored as context pointers, never put into one tool result. [010/7.5#4]

**ACCESS-148. Checking a connector.** `delphi connectors test <name>` and `doctor` check: that the server is reachable; that the token refreshes; that each ratified tool exists with the pinned definition; that no unlisted tool is exposed; rate-limit headers; and that read tools return without write scopes granted. Probes use read-only calls on the operator's own account. A new connector is checked against the real server with the ignored `live_server_smoke` test before it is ratified. [010/9#2, 010/2#8]

### Connectors on the to-do list (not built, not scheduled)

**ACCESS-149. What each needs first.** Atlassian and BigQuery start on a recorded need (`delphi needs`). Each needs the probes with a real login, a formatter, tiers from the operator and its own exit criteria before it ships. Microsoft 365, GitHub, Notion and Linear would be catalog entries plus a formatter each. Several accounts per connector, a shared catalog run by an admin, and MCP resources and prompts come after v1. [010/11.1#2, 010/11#2]

| Connector | Server | Login |
| :-- | :-- | :-- |
| Atlassian: Jira and Confluence, one login | `https://mcp.atlassian.com/v2/mcp` | OAuth 2.1 with protected-resource metadata and dynamic registration |
| Google BigQuery | `https://bigquery.googleapis.com/mcp` | The same Google OAuth client, plus scope `https://www.googleapis.com/auth/bigquery`. An added scope means a new consent, and the account pin applies. |

[010/11.1#3, 010/11.1#4, 010/11.1#5, 010/11.1.2#6]

**ACCESS-150. Atlassian.** Build against `v2`, because `v1` is to be moved to it on 2027-03-01. By default v2 exposes two meta-tools, `discovery` and `execute`, that front the real ones. Pinning them would approve everything behind them and defeat ACCESS-118. Use `?tools=all`, and refuse the connector if the server returns only the meta-tools. Text is always L0 and large pages become context pointers. A project and space allowlist is wanted, because a site-wide token reaches everything the user can. Jira Service Management, Bitbucket, Projects, Goals and Loom are out of scope until asked for. The likely tools, to confirm from the live listing, are: [010/11.1.1#2, 010/11.1.1#3, 010/11.1.1#4, 010/11.1.1#5]

- `read`: search and read Jira issues, read a Confluence page, search Confluence;
- `draft`: create or comment on a Jira issue;
- `write`: transition, assign, edit or delete an issue, and create or edit a Confluence page.

**ACCESS-151. BigQuery.** `list_dataset_ids`, `list_table_ids`, `get_dataset_info`, `get_table_info` and `execute_sql_readonly` are `read`. `execute_sql` is `write` and off by default. Tiers come from the operator, never from the server's `readOnlyHint`. A read-only query still runs a billed job, so Delphi checks its size first and runs a small one at once. It asks above a limit stated in data scanned, which has a starting value the operator can change. If the size cannot be checked, it shows the query and asks; an unattended run refuses it, so that unattended work cannot cause a large bill (decided, not built). The Delphi budget should count the query. [review:g4-d30] Results are L0. Model-written SQL can leak data through result size, so a project or dataset allowlist is wanted. The signed-in user needs the roles MCP Tool User, BigQuery Job User and BigQuery Data Viewer. [010/11.1.2#2, 010/11.1.2#3, 010/11.1.2#4, 010/11.1.2#5]

## 12. The shell tool

`run_command` runs a program with its arguments and no shell. `shell` is a second tool beside it, for pipes, redirects, `&&` and loops. Nothing here widens authority: Red actions always ask (ACCESS-168 is the one planned exception), a command line never raises its own trust, and the OS sandbox, deny rules and bundle policy still apply. [061/1#2, 061/2#2]

**ACCESS-152. Shape.** `shell {command: string, timeout_secs?: integer}` runs `bash -c <command>` in the task worktree, or `sh -c` when bash is absent. It uses the existing runner: timeout (never above `[exec] timeout`), output cap, process-group kill, scratch quota, the environment allowlist, and the git-internals guard when unsandboxed. [061/3#2]

**ACCESS-153. Limits of the tool.** One call is one line that ends or is killed on its timeout. There are no interactive programs, no pty, no job control and no long-lived session. Output returns when the call ends; streaming is not built. The observer scope cannot run commands. [061/2#3, 061/2#4, 061/2#5]

**ACCESS-154. Who gets it.** The roles that get `run_command`: the manifest grants `shell-worktree-scoped` and the task has a worktree. `[exec] shell = false` removes it. [061/3#3]

**ACCESS-155. Gates, in order.** Bundle deny policy; `can_run` (sandbox `required`); the taint gate, where a tainted span asks as Red; hooks; then the verdict below. [061/3#4]

**ACCESS-156. In the sandbox there is no card.** When the OS sandbox is active the call runs inside it and, after deny rules, needs no card. Without it, the classification below applies. [061/3#5]

**ACCESS-157. Provenance.** Files a command creates or changes take the span's tier. The write-ahead `action.intent` and `action.result` events carry the command line. [061/3#6]

**ACCESS-158. Three classes for an unsandboxed line.** A pure function, `shellsafe.rs`, reads the line. It errs toward caution: anything it cannot fully understand is Caution. Deny rules and bundle policy are checked first, on every segment, and the classifier never overrides them. [061/4#2, 061/4#3, 061/4#4, 061/4#5, 061/4#6]

| Class | What it covers | What happens |
| :-- | :-- | :-- |
| Hard | Privilege (`sudo`, `su`, `doas`). Destructive or irreversible commands: `rm` with `-r`/`-f` or any path outside the worktree, `dd`, `mkfs*`, `shred`, `chmod`/`chown` with `-R`, `truncate`. `git push`, `git reset --hard`, `git clean`, `git checkout --`/`restore` on the worktree, and force flags on git. Piping a download to a shell or interpreter (`curl … \| sh`). `eval`. `kill`, `pkill`, `shutdown`, `reboot`. Redirects or writes outside the worktree. `[exec] hard` patterns. | Red. Asks every time: no mode, no grant, no "allow similar". ACCESS-168 will be the one exception. |
| Safe | Every segment is a read-only command: the `is_safe_read_only` list, plus `which`, `uniq`, `cut`, `tr`, `tree`, `date`, `env`-free `printenv` of nothing, `cargo check\|test\|clippy\|fmt --check\|build`, `go test\|vet\|build`, `npm test`, `npm run test\|lint\|build`, `make test\|check\|lint`, `pytest`, `git status\|diff\|log\|show`. Segments are joined only by `\|`, `&&`, `\|\|` or `;`. There is no command or process substitution, no backticks, no here-document, and no redirect except to `/dev/null` and `2>&1`. | Runs without a card in `shell-auto` and `mission-auto`. |
| Caution | Everything else. | Amber card. |

**ACCESS-159. Permission modes.** They are set with `/permissions` or `delphi run --permissions`: `default`, `accept-edits`, `shell-auto` and `mission-auto`. `shell-auto` is `accept-edits` plus Safe unsandboxed `shell` lines without a card. `mission-auto` is `shell-auto` plus pinned installs. While the operator is present, `mission-auto` will also run Caution lines without a card, except in a task that has read untrusted text (decided, waits for the charter change); until the operator ratifies that change, a Caution line asks in every mode. [review:g1-d05] No mode approves Hard or Red. A mode lasts until the daemon stops or the operator changes it. [061/5#2]

**ACCESS-160. Answers on a Caution card.** `[y]` once; `[a]` allow similar for the task (the command's first word, and its subcommand for tools that have them); `[s]` allow similar for the session. [061/5#3]

**ACCESS-161. Session grants.** `[s]` records `(tool, pattern)` in memory until the daemon stops. It never applies to Red (ACCESS-168 will be the one exception) or to a `draft` other than a meeting or hold with no invitees (ACCESS-134), and does not survive a restart. `/permissions` lists the grants and `permissions.revoke` clears them. A task that runs on a degraded model with nobody present gets no automatic approval from a mode or a session grant; with the operator present the chosen mode stays (decided, not built; see "Choosing a model, and failing over"). Every approval, grant and revoke is an event. [061/5#4, 061/5#5, review:g4-d05]

**ACCESS-168. Destructive commands inside the task's own folder may be allowed for the session.** The card for a destructive command that clearly stays inside the task's own work folder, such as `git reset --hard`, `git clean` or `rm -rf`, gets the answer "allow for this session" (decided, waits for the charter change). Until the operator ratifies that change, every Hard line asks every time. [review:g4-d03]

- Delphi still asks every time in an unattended run, for work that has read untrusted text, for a command it cannot fully read, and for anything outside the folder.
- Pushes, admin rights, killing processes, writes elsewhere and downloads run as scripts also ask every time.
- The strict card therefore still guards unattended work and everything outside the folder. The price is that a session grant can lose uncommitted work in that one task.

**ACCESS-162. The `!` shortcut goes away with the old console.** Neither the app nor `delphi chat` has it. The operator runs their own commands in a normal terminal, where rules written for agents do not refuse them. The release notes say so (decided, not built). The price is the convenience of one window. [review:g4-d09]

Until the old console is deleted, a console line that starts with `!` sends `shell.run {command, cwd}` on the console's own socket and shows a block with the command, exit status, output and elapsed time. `!` alone shows a one-line usage note, and `!!` is not special. [061/6#2, 061/6#6]

- **No card,** because the operator typed it. It is not the model's action and runs under no role's manifest. It runs in the console's directory, never sandboxed. [061/6#3]
- **It still obeys** `[exec] deny` rules and the bundle deny policy (refused outright, with the rule shown), the timeout, the output cap and a minimal environment allowlist. [061/6#3]
- **The model does not see it.** The output is recorded as an `operator.shell` event and shown to the operator only. Nothing enters a prompt unless the operator pastes it. This keeps untrusted output out of a span's trust path. [061/6#4]
- **Who can call it.** `shell.run` is a console-scope method. The observer scope cannot call it, and a daemon with no console connection does not accept it. For an agent that has only Delphi's tools this is a real boundary. Against a process with the operator's own reach it is only a confirmation, since that process has a shell of its own. [061/6#5]

**ACCESS-163. The shell through the bridge.** `shell` is offered to the same seats as `run_command`. For a Builder that means the Gemini CLI (`agy`), as `mcp_delphi_delphi_shell`; a Claude Builder is not offered it. It is classified `shell` in the capability map, and the engine's verdict decides; the bridge adds no extra allow. A Claude Builder keeps its own `Bash`, gated through the permission bridge: it needs a worktree, the span's taint and the `[exec]` rules decide, and an unlisted command asks. That `Bash` runs on the operator's machine, outside Delphi's sandbox, and is confined only where the carrier's own sandbox is on. [061/7#2, review:g4-c12]

**ACCESS-164. Config.** `[exec] shell` (bool, default `true`) offers the tool. `[exec] hard` is an array of glob patterns for lines that are always Hard. `permissions` accepts `shell-auto`. [061/8#2, 061/8#3, 061/8#4]

## 13. What each call costs, on the record

**ACCESS-165. Ledger fields.** `usage_ledger` carries `endpoint_id`, `access_path`, `usage_source` (`reported` or `estimated`) and `cost_model` (`metered` or `subscription`). A local endpoint declares `cost_model = "local"`. [009/8#2, 009/5#5]

**ACCESS-166. How calls are priced.** [009/8#3, 009/8#4, 009/7B#15, 021/4#7]

| Path | Recorded as |
| :-- | :-- |
| Metered | Priced from the config price table, with optional overrides per endpoint for negotiated gateway rates |
| Subscription login | Tokens, with `cost_usd = 0`. Capped in tokens. The CLI's dollar equivalent is kept in `harness.cost`. |
| Harness on an API key | `cost_model = "metered"`, `cost_usd` as the CLI's `total_cost_usd`, `usage_source = "reported"` |

**ACCESS-167. What the operator sees.** The agents pane shows `est.` beside estimated figures, and a fidelity badge for compat and harness endpoints. Quota readings are in "Quota meters and session spend". [009/8#5]

## Acceptance checks

| Check | Rules |
| :-- | :-- |
| Run init and a mission with every credential type, then scan `$DELPHI_HOME`, logs and `events.jsonl`: no token material outside keychain entries. [009/9#2] | ACCESS-9 |
| With `allowed_endpoints = ["vertex-eu"]` returning `503`, no failover, probe or per-role override reaches another endpoint, and the task escalates. [009/9#3] | ACCESS-19 |
| A gateway that returns `307` to another host gets no follow-up request, and no credential goes cross-origin. [009/9#4] | ACCESS-23 |
| A process edits `credential = "command:…"` and `allowed_endpoints`: the daemon keeps the ratified values, raises no card, and the next command, the app and `delphi doctor` say that the change is waiting to be ratified and how. [009/9#5, review:g4-c13] | ACCESS-25, ACCESS-28 |
| An `oauth2` token expires mid-task: the call pauses with a re-authenticate prompt and resumes after `delphi auth login`. [009/9#6] | ACCESS-13 |
| A gateway error body and helper stderr that echo the token are masked in every log. [009/9#7] | ACCESS-12 |
| A mock gateway that strips thinking blocks is classed `gateway-compat`, and signature round-trips are not attempted. [009/9#8] | ACCESS-1, ACCESS-35 |
| Claude through Bedrock and through Anthropic's API counts as one family for Council diversity. [009/9#9] | ACCESS-5 |
| An endpoint's `models` entry overrides the global alias for that endpoint only. [009/9#13] | ACCESS-6 |
| An unratified edit to `[grades]` gives a notice naming `[grades]`: `unratified_grades_edit_names_the_key`. [009/10#30] | ACCESS-27 |
| A mixed edit names exactly `[auth]`, `[search]`, `[grades]`, `[seats] spread`, in that order: `a_mixed_edit_names_each_label_and_no_subtable`. [009/10#31] | ACCESS-27 |
| Hostile names and values, and a malformed file holding a secret marker, put none of their text and no diff hash in the brief, notices or log: `hostile_names_and_values_never_reach_the_brief_or_log`, `a_malformed_file_gives_the_fixed_line_and_leaks_nothing`. [009/10#32] | ACCESS-27, ACCESS-31 |
| The installed session-start hook, run as the host runs it, carries the line without the daemon, or the fixed failure line. A `/ratify` between its reads never gives a wrong label: `brief_carries_the_unratified_config_line`, `installed_hook_reads_under_its_real_permissions`, `a_ratify_between_reads_never_names_a_wrong_key`. [009/10#33] | ACCESS-28, ACCESS-30, ACCESS-31 |
| `effective_config` returns the ratified value before and after a daemon restart, and the line changes no policy: `consumers_keep_the_ratified_value_while_an_edit_is_unratified`, `the_notice_changes_no_policy`. [009/10#34] | ACCESS-25, ACCESS-32 |
| An unratified edit raises no card and logs once per diff hash per daemon run: `an_unratified_edit_raises_no_card_and_logs_once`. [009/10#35] | ACCESS-28, ACCESS-33 |
| `require_signed` applies at once when added and stays until ratified when removed, with the `[update]` ending: `the_line_keeps_r5_both_ways`. [009/10#36] | ACCESS-29, ACCESS-34 |
| No merge diff contains a context file. [009/7#17] | ACCESS-43 |
| A worktree that contains an untrusted file does not stop the launch. The span keeps its trust until it opens or searches that file; then its ceiling drops and the notice names the file. An ordinary project file never lowers it. [review:g4-d01] | ACCESS-56 |
| An unattended harness loop over `subscription_budget_tokens` is killed mid-stream and escalated, with ledger rows marked `subscription`, and `estimated` where that applies. With the operator present and only the built-in limit, it warns and continues. A limit the operator set stops both. A keyed run behaves the same way. [009/9#16, review:g4-d14] | ACCESS-47, ACCESS-104 |
| A Council seat on a harness has no writable worktree and at most Delphi's eight reading tools, is never offered a tool that writes or starts work, and returns only structured output. [009/9#17, review:g4-c03] | ACCESS-46 |
| A bridged call reaches the span and returns; an unoffered tool never reaches it; a wrong token gets silence; the directory is private; the token is not on the command line; a call after the span ended is an error, not a hang. [020/9#3] | ACCESS-68, ACCESS-69, ACCESS-70 |
| A notification or a line that is not JSON gets no reply and keeps the connection open. A slow call does not hold up a `ping`. Eight clients at once each get their own answer. A reply over the limit is cut on a character with a note. A call with no arguments reaches the span as `{}`. A line over 4 MB closes only that connection. Refusals are counted without arguments. [020/9#5] | ACCESS-70, ACCESS-72, ACCESS-75 |
| The orchestrator sets a timer and dispatches a child through the bridge. A role without `timers` is not offered the tool and a forged call is refused. A CLI that did not load the bridge fails loudly. `bridge = false` tells the model it is text-only. [020/9#4] | ACCESS-66, ACCESS-68, ACCESS-74 |
| The default profile launches in `auto` with web tools and account connectors. A narrowed profile restores `manual`, no built-ins and `--strict-mcp-config`. An outbound request is Amber when delegated and Red otherwise. A Builder keeps the CLI's tools and `manual`. [020/9#4] | ACCESS-50, ACCESS-73, ACCESS-76, ACCESS-77 |
| Connectors are denied when closed. A listed read skips the card and taints. Any other connector tool is a Red card. The first turn waits for loading connectors and does not wait when there are none. [020/9#4, 020/9#6] | ACCESS-79, ACCESS-81, ACCESS-82, ACCESS-83 |
| The orchestrator is shown the inventory and roles without dispatch are not. [020/9#4] | ACCESS-107 |
| Profile parsing covers defaults, partial blocks, every rejection and the mixed `[harness]` namespace. Policy reading covers allowlist, denial and drop-ins. [020/9#6] | ACCESS-66, ACCESS-67, ACCESS-85 |
| On `agy`, the span's `.agents/` is private and replaces an earlier one. The orchestrator sets a timer while the gate denies the shell, files and `call_mcp_tool`, and every decision is logged. `bridge = false` writes nothing. The real `delphi __agy-hook` turns every failure into a denial. The probe gives its four verdicts. [020/9#7] | ACCESS-88, ACCESS-89, ACCESS-90, ACCESS-92 |
| Every tool schema Delphi defines has `items` on every array. [020/8.3#10] | ACCESS-97 |
| Live, ignored by default: the real `agy` calls a Delphi tool while the hook denies its shell, and the real `claude` calls one in `manual`, `auto` and the shipped default. [020/9#9, 020/9#10] | ACCESS-68, ACCESS-71, ACCESS-90 |
| Open: a check on an organization-managed account, covering managed settings and one connector call end to end. [020/9#11, 020/10#11] | ACCESS-79, ACCESS-85 |
| An unratified `[connectors.*]` edit leaves the connector off, and `doctor` reports a pending proposal. [010/10#5] | ACCESS-116 |
| A tool absent from `tools` is unavailable, and a changed tool is disabled until ratified again. [010/10#6] | ACCESS-117, ACCESS-118 |
| A `write` after a connector read raises a Red card showing the content, and `[a]` is refused. [010/10#7] | ACCESS-132, ACCESS-134, ACCESS-135 |
| A ratified read runs without a card. It asks when a provider that was not named at ratification would see the data, when an untrusted task sends a search, and when a task that has read private text sends a query. [review:g4-d15] | ACCESS-134, ACCESS-143 |
| A meeting with no invitees can be allowed for the session; the same call with an invitee is a Red card. [review:g4-c16] | ACCESS-134, ACCESS-136 |
| Connector results stamp L0, and a note written afterwards stamps L0 until promoted. [010/10#8] | ACCESS-131, ACCESS-133 |
| A callback with a wrong `state`, a second callback or a late one is rejected, and tokens never appear in events, logs or errors. [010/10#9] | ACCESS-121, ACCESS-125 |
| A request to a host outside `hosts`, including through a redirect, is refused and logged. [010/10#10] | ACCESS-115 |
| A crash between a write's approval and its result does not repeat the write. [010/10#11] | ACCESS-144 |
| Revocation mid-task pauses with `re-authenticate`, with no move to another account. [010/10#12] | ACCESS-127 |
| Each connector passes a recorded-fixture contract test and a separate opt-in live probe. [010/10#13] | ACCESS-145 |
| A colliding tool name is refused at registration. Arguments over `max_arg_chars` or holding a registered secret are refused. [010/10#14] | ACCESS-112, ACCESS-138 |
| A login whose identity differs from `account` is discarded. A wrong `Host` header is refused. A fixed `redirect_port` in use stops the login. [010/10#15] | ACCESS-121, ACCESS-122, ACCESS-130 |
| A host session can start a sign-in for a ratified connector and is refused for one that is not ratified; one of Delphi's own agents is always refused. [review:g4-d10] | ACCESS-129 |
| A shell line with a pipe and a redirect runs and returns its output, and a timeout kills the whole process group. [061/9#2] | ACCESS-152 |
| Deny rules refuse a line that hides a denied command in any segment. [061/9#3] | ACCESS-155, ACCESS-158 |
| A Hard line asks as Red in every mode and offers neither `[a]` nor `[s]`. [061/9#4] | ACCESS-158 |
| Once the charter change is ratified: a session grant for a destructive command covers only lines that clearly stay in the task's own folder, and never an unattended run, a task that read untrusted text, a line Delphi cannot fully read, or a push. [review:g4-d03] | ACCESS-168 |
| In `shell-auto` and `mission-auto` a Safe line runs without a card and a Caution line asks (in `mission-auto`, until the charter change of ACCESS-159 is ratified). [061/9#5] | ACCESS-158, ACCESS-159 |
| `[s]` covers the next call of the same shape in a later task, and `permissions.revoke` ends it. [061/9#6] | ACCESS-161 |
| Sandboxed shell lines need no card and still obey deny rules. [061/9#7] | ACCESS-156 |
| Until the old console is deleted: `!ls` from a console shows output. A denied line is refused. The observer cannot call `shell.run`. The output is in the log and in no prompt. [061/9#8] | ACCESS-162 |
