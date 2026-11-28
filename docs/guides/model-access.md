# Model access

Roles ask for a capability and a tier (`fast`, `workhorse`, `frontier`), never for a named model. Which models answer is decided by your **endpoints**, in the order you set, with automatic failover when one runs out.

## The quick way

```sh
delphi setup            # finds claude and agy, asks only for what it cannot find, ratifies the config
delphi setup --check    # report only, change nothing
delphi endpoints test   # does each endpoint answer?
delphi models           # which models are usable, out of quota, or cooling down
```

`delphi setup --yes` accepts the defaults. The first `delphi` in a new workspace runs the same setup when there is no model access.

## The five paths

Each `[[endpoints]]` entry in `config.toml` has a `path`:

| `path` | What it reaches | Credential |
| :-- | :-- | :-- |
| `api` | the Anthropic or Gemini API directly | macOS Keychain or Linux Secret Service, an `*_env` variable, or a command |
| `cloud` | AWS Bedrock or Google Vertex | `aws:<profile>`, `gcloud-adc` |
| `gateway-native`, `gateway-compat` | a corporate gateway or any OpenAI-compatible endpoint | OAuth2 device code or PKCE, or none for a loopback address |
| `harness` | your own `claude` (Claude Code), `agy` (Antigravity), `codex` (Codex CLI) or `copilot` (GitHub Copilot CLI) program, as a subscription seat | the program's own login; Delphi never reads it |

API keys never go in `config.toml`. The `credential` field names where the key is kept.

```toml
[[endpoints]]
id = "bedrock-us"
family = "claude"
path = "cloud"
platform = "bedrock"
region = "us-east-1"
credential = "aws:work-sso"

[access]
order = { claude = ["bedrock-us"] }
allowed_endpoints = ["bedrock-us"]
```

`[[endpoints]]`, `[access]`, `[auth.*]`, `[connectors.*]`, `[harness.*]` and `[exec]` are **ratified**: Delphi will not act on an edited copy until you approve the change in the console with `/ratify` (it is a Red-tier proposal). The schema is [`schemas/config.schema.json`](../../schemas/config.schema.json); every key is in the [configuration reference](../reference/config.md).

## Signing in

```sh
delphi auth login <name>         # OAuth flows you declared under [auth.<name>]; --manual for a copy-paste flow
delphi auth status
delphi auth logout <name>
```

Subscription seats (`claude`, `agy`, `codex`, `copilot`) sign in through their own programs.

## Subscription seats

A harness seat gives Delphi's tools (timers, dispatch, scoped file access, connectors) to the program over a per-span MCP bridge. By default the Claude seat delegates approvals to the CLI and your organization's policy, and uses the account's own connectors and web tools. To narrow that, add a `[harness.claude]` block (`bridge`, `approvals`, `native_tools`, `claudeai_connectors`, `connector_reads`, `env_allow`); the template in `config.example.toml` explains each. The `agy` seat starts untrusted and may act as a Builder only after:

```sh
delphi endpoints test --probe
```

has watched its gate deny every kind of tool on the installed version. `delphi doctor` and the probe also tell you when your organization's MCP policy stops the bridge from loading.

### Copilot and Codex: read-only seats on other families

`copilot` and `codex` sit as **readers only** (reviewers, Council and Panel seats, `ask_family`), never as a Builder, and what they return starts untrusted (`specs/132`). Today both are tool-less seats (level L0): neither launch carries Delphi's tool bridge, so the prompt names no Delphi tool and the seat record lists none.

- **Copilot** serves several vendors' models behind one GitHub login. The family of an answer is the model that answered, so declare **one endpoint per family**, each naming only that vendor's models; `delphi setup` offers exactly that (`copilot-claude`, `copilot-openai`, `copilot-gemini`, and `copilot-kimi` and `copilot-mai` for Moonshot's Kimi and Microsoft's MAI models, which the family table counts as families of their own). An endpoint whose `models` mix vendors is refused by the config check. `delphi doctor` reads the account's model list (`copilot --acp`, no prompt sent; cached in `local/copilot-catalog.json` for a day and per CLI version) and says, per endpoint, which models it lists and which it lacks, with each model's multiplier and cost class (`low` under 1x, `standard` at 1x, `premium` over 1x), shown for information only: it never picks or lowers a model. A tier whose model a fresh catalog lacks is refused at run time, never swapped. A Copilot seat whose stream reports a model other than the one asked for is refused. Its cost is counted in the vendor's own units: premium requests (fractions kept exactly, for example 0.33) and nano-AIU, in each span's `harness.cost` event. `[harness.copilot] quota_source = "gh"` lets `delphi doctor` read the account's quota through your `gh` login (off by default).
- **Codex** (`codex exec`) is an `openai` endpoint on your ChatGPT login. It reports no served model, so its seat's family is `unknown` and does not count toward family diversity yet. When the plan's usage limit is reached ("You've hit your usage limit ... try again at <date>") the whole endpoint is marked out of quota until that time, which is read as this machine's local time because the text names no zone, and the pool fails over.

```toml
[[endpoints]]
id = "copilot-openai"
family = "openai"
path = "harness"
harness = "copilot"
credential = "harness-login"
cost_model = "subscription"
models = { fast = "gpt-6-luna", workhorse = "gpt-6.2-sol", frontier = "gpt-6.2-astra" }
```

`delphi capabilities` lists both programs with their versions; for Copilot it says whether a login config exists, without opening it.

## Background jobs on your Claude subscription

Some of Delphi's work sends one prompt and reads one answer: topic and search pages, their validator, summaries, and the scout's own calls. An API endpoint serves these. On an install whose only endpoints are subscription CLIs, the single-turn bridge can serve them through your own `claude` CLI instead. It runs one prompt with every tool off, in a home built empty for each call, and never reads your own CLI login ([`specs/143`](../../specs/143-a-single-turn-harness-bridge-one-prompt-one-answer-through-an-allowed-harness.md)).

**The bridge spends your own subscription quota**, the same quota your own use of Claude draws on, and it is for you alone on this machine. For heavy or unattended use, add an API-key endpoint (`path = "api"`) instead. The vendor asks products to use API keys, and an API key does not share your plan's limits. `[bridge.limits]` caps what the bridge may spend, and `[bridge.jobs]` can keep each job manual.

To give the bridge its token, run this at a terminal:

```sh
delphi bridge setup claude
```

It asks you to run `claude setup-token` yourself, takes the token with hidden input, and makes one test call. Only then does it keep the token in your keychain and write the reference `keychain:bridge-claude`, never the token, to `[bridge.claude] credential`. It shows the change for you to ratify. A token whose test fails is not stored. The command is refused inside an agent seat. `delphi doctor` says whether the bridge serves single calls, and names this command when no token is set.

The GitHub Copilot CLI can serve single calls the same way, which gives them a model family other than Claude. It spends your own Copilot plan's requests:

```sh
delphi bridge setup copilot --model <model id>
```

Make a fine-grained personal access token yourself first. It must be owned by your account and have the account permission "Copilot Requests" and nothing else. Classic `ghp_` tokens do not work. In place of a test call, the command runs **the probe** of copilot's one-prompt mode, which makes three calls through the bridge:

- a fixed prompt, answered with every tool off;
- a canary file asked for by an absolute path and by a relative one, which the answer must not hold;
- a check that records which model served the calls.

copilot becomes eligible only when every check passes. When copilot is updated, run the probe again. `delphi bridge setup codex` explains why the Codex CLI cannot serve single calls: it cannot be run with its tools off by construction, nor signed in by a token in its environment alone. `delphi doctor` says for each CLI whether it is eligible and why not.

## When a model runs out

The pool keeps your models in preference order. When one is out of quota or cooling down the next takes over and work continues. When none is usable a task waits, and says so, instead of failing; a weaker model substitutes only after you confirm it for that task. To set the order explicitly:

```toml
[routing.pool]
order = ["<claude frontier model id>", "<gemini frontier model id>", "<claude workhorse model id>"]
```

`delphi models --probe` re-checks every model now.

## A local fallback

A slow, free, private fallback for when paid quota is gone: declare an Ollama endpoint after your paid ones.

```toml
[[endpoints]]
id = "ollama"
family = "local"
path = "gateway-compat"
base_url = "http://localhost:11434"
credential = "none"        # accepted only for a loopback base_url
cost_model = "local"
models = { fast = "qwen3:8b", workhorse = "qwen3:8b", frontier = "qwen3:8b" }

[models.catalog."qwen3:8b"]
max_output_tokens = 8192
```

Small local models are noticeably weaker; the README's [Status and limitations](../../README.md#status-and-limitations) says what has been proven.

## Spending

Each model call reserves its cost before it runs against `[budget] mission_budget_usd` (default 5.0) and `council_budget_usd` (default 20.0). Per-model prices live in `[models.catalog."<id>"]`; subscription seats are metered by the subscription, not in dollars. `/usage` shows spend by mission, role, task or model, and `/budget <dollars>` changes the mission ceiling.
