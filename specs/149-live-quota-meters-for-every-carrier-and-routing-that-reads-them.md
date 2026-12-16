---
id: spec-149-live-quota-meters-for-every-carrier-and-routing-that-reads-them
title: "149: Live Quota Meters for Every Carrier, and Routing That Reads Them"
author: architect
timestamp: "2026-12-09T15:30:00Z"
status: approved
approved_by: operator (2026-12-09)   # "approve and merge 1098"
reviewed_by: []
source_type: internal_generated
confidence: medium   # §2 is measured on this machine on 2026-12-09 (claude 2.1.339, codex 0.166.0, agy 1.5.27, gh); §4 is design
source_mission: 2026-10-23-foundational-design
amendments: "2026-12-16, operator: 'make sure [@orchestrator] has known methods to see spend in the future, defined as code tools' and 'remember both units for potential limits'; adds §10 and slices S1 to S3"
tags: [spec, quota, routing, carriers, copilot, codex, claude, agy, spend, host-session]
---

# Spec 149: Live Quota Meters for Every Carrier, and Routing That Reads Them

Extends [`051`](051-copilot-cli-harness.md) §6 (Codex and Copilot meters, information only), [`132`](132-carriers-as-seats-one-contract-one-probe-copilot-first-and-codex-when-its-account-opens.md) row C7 and F1 (availability and quota; meters), [`035`](035-failover-without-a-driver.md) (failover on exhaustion) and [`086`](086-outside-council-panel-and-host-subagents.md) §6.4 (`carrier_plan`), [`108`](108-closing-the-learning-loop-for-host-sessions.md) (host sessions) and `skills/dynamic-model-scaling`. Nothing here changes a spec's authority rule: a meter is a reading, never a permission.

> The operator's request, 2026-12-09: "the ultimate goal is to understand live quota so we can factor it in to model routing."

## 1. Summary

Delphi can read the Codex and Copilot meters today, and shows them in `delphi doctor` as information. Claude and agy have no reader, and no meter decides anything. This spec adds the two missing readers, one shape for all four, a short cache, and an opt-in routing input.

1. **One reading shape** (§3): a carrier reports one or more *windows*, each with a used fraction and a reset time, scoped to the models it covers.
2. **Two new readers** (§2): agy over `agy usage` (no credential, no model call) and Claude over Anthropic's OAuth usage endpoint (opt-in, because it reads Claude's own login token).
3. **A cache** (§4): `local/quota.json`, refreshed by the daemon and by `delphi quota --refresh`, never once per call.
4. **Routing input** (§5): headroom orders and, past an operator-set line, skips seats. It never changes family or tier on its own, and with the setting off nothing changes.

## 1.1 Options considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional | read each vendor's meter on demand through its own command or endpoint (§2), one shape, cached, shown, and used as a routing input behind an opt-in | captured vendor outputs per reader (AC-1 to AC-3); routing tests with fake meters (AC-7 to AC-10) |
| B | constraint removed: "a meter must be read from the vendor" | Delphi counts its own spend per seat (`harness.cost` events) and infers headroom from a ceiling the operator types | compare the inferred count with the vendor's meter on a week of runs; it cannot see usage outside Delphi (the operator's own Claude and Codex sessions), which is where the weekly Claude window went on this machine |
| C | named method, inversion: learn from the failures | no meter; read the exhaustion text after the fact (spec 035) and learn each seat's usual limit from when it fails | the share of failovers that came with warning; it spends the failing call, and for Codex the text is not even classified yet (spec 132 O12) |

Chosen: **A**. B stays as the fallback for a carrier with no reader (and for Copilot's lagging count, spec 051 §6.1). C is the existing failover and stays the authority when it fires first (§5). Flagged by the guard (a new layer of abstraction with no test of its own): none; `Meter` is tested through AC-1 to AC-3.

## 2. What each carrier tells us without a model call (measured 2026-12-09)

| | Read how | Shape | Credential |
| :-- | :-- | :-- | :-- |
| **Codex** (0.166.0) | `codex app-server`, JSON-RPC `initialize`, `initialized`, `account/rateLimits/read` | `rateLimits.primary {usedPercent, windowDurationMins, resetsAt}`, `secondary`, `planType`, `rateLimitReachedType`, `credits` | none held by Delphi (built, spec 051 §6) |
| **Copilot** | `gh api /copilot_internal/user` | `quota_snapshots.{chat, completions, premium_interactions}` (`entitlement`, `remaining`, `percent_remaining`, `unlimited`, `overage_permitted`), `quota_reset_date_utc` | the operator's `gh` login; opt-in `quota_source = "gh"` (built) |
| **agy** (1.5.27) | `agy usage`, tab-separated text: `<group>\t<window>\t<pct>\t<reset>` | groups `Gemini Models` and `Claude and GPT models`, each with `Weekly Limit Remaining` and `Five Hour Limit Remaining` (percent remaining, reset as UTC ISO time, empty when the window is full) | none |
| **Claude** (2.1.339) | `GET https://api.anthropic.com/api/oauth/usage` with `Authorization: Bearer <claude.ai access token>` and `anthropic-beta: oauth-2025-04-20` | `five_hour`, `seven_day` (and `seven_day_opus`, `seven_day_sonnet` when set): `utilization` 0 to 100, `utilization_precise`, `resets_at` ISO-8601 UTC; `limits[]` (`kind`, `percent`, `severity`, `resets_at`); `extra_usage {is_enabled, monthly_limit, used_credits, disabled_reason}` | Claude's own token, in the macOS Keychain item `Claude Code-credentials` (Linux: `~/.claude/.credentials.json`) |

Other facts measured:

- **Claude, the stream.** `claude -p --output-format stream-json --verbose` emits one `rate_limit_event` per run (`utilization` 0 to 1, `resetsAt` epoch seconds, `unifiedWindows.five_hour` and `seven_day`). It costs a model call (about 0.003 USD on haiku, mostly the cached system prompt) and is the **free by-product** of a run Delphi already makes. The statusline's `rate_limits` is not available headless (the command never ran under `-p`).
- **The OAuth endpoint is undocumented.** Its scale differs from the stream's (0 to 100 against 0 to 1), and a few percent of the stream's reset time. Third-party sources report 429s when polled hard.
- **Codex's percent is of an undisclosed total** and the plan label is vendor text (spec 051 §6.1). Copilot's count lags the server (051 §6.1).
- **Observed on this machine:** Claude Max 5x at 98 % of the weekly window (extra usage disabled, `out_of_credits`); agy Gemini at 68 % used on both windows; Codex free plan at 2 % of a 30-day window.

## 3. One reading shape

`Reading` (in `crates/delphi-engine/src/quota.rs`) is today one window. It becomes a meter of windows, without breaking the Codex and Copilot readers:

```text
Meter   { carrier, plan?, read_at, windows: [Window], overage: Overage? }
Window  { name (session|five_hour|weekly|monthly|pool), scope (a model group or "all"), used_fraction 0..1?, resets_at?, reached?: text }
Overage { enabled, ok_to_spend }
```

- A window with no fraction is **unknown**, never empty and never full. A meter that could not be read is `None`: the seat stays eligible (spec 051 §6.2).
- `scope` is the vendor's grouping, not a model list: agy's two groups; Claude's `all` (and `opus`/`sonnet` when the vendor names them); Codex and Copilot `all`. A model maps to a group through `model_families.toml`'s family; a model with no mapped group takes the carrier's `all` windows only.
- The tightest window for a model is the one with the highest used fraction. `headroom` is `1 - that fraction`, and `resets_at` is that window's.
- Vendor plan labels are shown and never branched on (spec 051).

## 4. Readers, opt-ins and the cache

1. **agy: always on.** `agy usage` needs no credential and no model call, so `delphi doctor` and the cache read it whenever an `agy` endpoint is configured. A line that does not parse is skipped; no parse failure raises an error, and the unparsed text is never stored.
2. **Claude: opt-in, `[harness.claude] quota_source = "oauth"`.** Off by default, as Copilot's `gh` read is. The reader:
   - reads the access token from the OS credential store (macOS Keychain item `Claude Code-credentials`; Linux `~/.claude/.credentials.json`) **in memory, for one request**, sends it only to `api.anthropic.com` over TLS, and never logs, stores, caches, puts it in an event, a handoff, a prompt, an argument or an environment variable, or passes it to any other process;
   - never refreshes or rewrites the token and never writes the credential store (a 401 or an expired token reads as unknown, and the doctor line says to open Claude once);
   - makes one request per refresh, none when the cache is fresh, and backs off for the `Retry-After` (or 10 minutes) after a 429;
   - treats the endpoint as undocumented: an unknown field is ignored, a changed shape reads as unknown, and the line says "unofficial endpoint".
   Spec 051 §2.3 forbids Delphi from holding another tool's credential; this opt-in is the same operator-granted exception as `quota_source = "gh"`, scoped to this one read.
3. **Claude without the opt-in: the stream event.** Every Claude span Delphi already runs emits `rate_limit_event`; the parser records it into the cache (scaled to 0..1), so Claude has a meter that costs nothing extra, at the age of the last run. A Claude meter from the stream is labelled `from last run`.
4. **Codex and Copilot** are unchanged in how they are read; they are converted to `Meter`.
5. **The cache** `local/quota.json` holds, per endpoint, the last `Meter` and its `read_at`. It is derived data, never config and never ratified. It holds no credential, no account id and no email. A meter older than `[quota] max_age_secs` (default 600) is *stale*: shown with its age, and not used by routing (§5).
6. **Refresh.** The daemon refreshes a due meter (older than `max_age_secs`) at most once per `max_age_secs` per carrier, and only for carriers with an endpoint configured. `delphi quota --refresh` refreshes on demand.
7. **Surfaces.** `delphi quota` prints each carrier's windows (used, reset, age, source); `delphi doctor` keeps its seat-quota lines, now for all four and from the cache when fresh; `council_frame` and `capabilities` show the headroom beside each seat. All are read-only.

## 5. Routing input

Off until the operator sets `[quota] routing = "advise"` or `"avoid"` (default `"off"`).

- **`advise`.** Headroom is shown beside each seat in `council_frame`, `delphi quota` and the doctor, and orders otherwise-equal candidates: among endpoints that already satisfy the family, tier and caps, the one with more headroom (and a fresh meter) goes first. A stale or unknown meter sorts as neutral.
- **`avoid`.** As `advise`, and a seat whose tightest window is over `[quota] avoid_above` (default 0.90) or whose meter says `reached` is not proposed while another allowed endpoint of the same family and tier has headroom; when none has, the seat is proposed anyway and the note says its window is nearly spent and when it resets. It never swaps family or tier, never starts a seat on its own, and never overrides `[seats] max_foreign_seats`, the token caps or the operator's confirmation.
- **Exhaustion.** A meter that says `reached` (and not billable overage, §3) is treated like an exhaustion report for the pool (spec 035): the pair rests until the window's `resets_at`. The text-based classifier stays the authority when it fires first.
- **Never a gate.** A meter can lower a seat's preference. It cannot raise anything: no authority, trust, taint, tool level or budget cap changes with a meter. An approximate or stale reading is never presented as exact; display says `about`, and the age.
- **Cost class unchanged.** Copilot's multiplier display (spec 132 §5.3) stays a cost input; headroom is a separate column.

## 6. Slices

| Slice | What | Depends on |
| :-- | :-- | :-- |
| **Q1** | `Meter`/`Window` shape; agy `agy usage` reader; Claude OAuth reader (opt-in) and stream-event recorder; Codex and Copilot converted; `delphi doctor` lines for all four; config key `[harness.claude] quota_source` with schema, example and reference updates | none |
| **Q2** | the cache, daemon refresh, `delphi quota` command, `council_frame` and `capabilities` headroom display | Q1 |
| **Q3** | `[quota] routing` (`advise`, `avoid`) in carrier choice and failover order; meter-`reached` into the pool | Q2 |
| **S1 to S3** | session spend, v1 (§10.8) | see §10.8 |

## 7. Acceptance criteria

1. **AC-1 (agy parse).** A captured `agy usage` text yields two groups with a weekly and a five-hour window each; an empty reset time is "full window, no reset"; a malformed line is skipped; remaining percent is stored as used = 1 - remaining/100.
2. **AC-2 (Claude parse).** A captured OAuth usage body yields `five_hour` and `seven_day` windows scaled from 0..100 to 0..1, with reset times in Unix seconds; unknown fields are ignored; a body with a changed shape yields `None`.
3. **AC-3 (Claude stream).** A captured `rate_limit_event` updates the Claude meter (0..1, `resetsAt` seconds) labelled `from last run`, with no extra call.
4. **AC-4 (token handling).** A test with a stand-in credential store and a stand-in server shows the bearer token only in the request header; it appears in no log, event, cache file, handoff, argument, environment or error text, including on 401, 429 and a malformed body. With `quota_source` unset, no credential store is read.
5. **AC-5 (unknown is not empty).** A meter that cannot be read leaves the seat eligible and is shown as unknown; a stale one is shown with its age and ignored by routing.
6. **AC-6 (cache).** The cache file holds no token, account id or email; a fresh meter prevents a second read; a 429 backs off.
7. **AC-7 (routing off).** With `[quota] routing = "off"` (the default), carrier choice and failover order are identical to today for every existing test.
8. **AC-8 (advise).** With two otherwise-equal endpoints, the one with more headroom is first; a stale or unknown meter does not move a seat; family, tier and caps are unchanged.
9. **AC-9 (avoid).** A seat over the line is not proposed while an allowed same-family, same-tier endpoint has headroom; with none, it is proposed and the note names the reset; `max_foreign_seats` and the operator confirmation are untouched.
10. **AC-10 (reached).** A `reached` meter without billable overage marks the pair out until `resets_at`; with billable overage it does not.
11. **AC-11 (no live spend).** None of Q1 to Q3 makes a model call to read a meter; the stream recorder reads an event a span already produced.

## 8. Open decisions (provisional answers, change on request)

| # | Question | Provisional answer |
| :-- | :-- | :-- |
| OD-1 | Poll interval | `max_age_secs = 600`; the endpoints are unofficial and some rate-limit hard polling |
| OD-2 | Default avoid line | 0.90 of the tightest window |
| OD-3 | Whether `avoid` should ever default on | No: `off` until the readers have run on the operator's machines for a release |
| OD-4 | Whether the Claude OAuth read may ever default on | No: it reads another tool's login token, so it stays an explicit opt-in |
| OD-5 | Windows other than the tightest (a weekly at 98 % with a five-hour at 0 %) | The tightest wins; the display shows all |

## 9. Not covered

- A forecast of when a window will run out. Only the vendors' own numbers and reset times are used.
- Billing, spend control or buying credits. `extra_usage` is shown, never acted on.
- Quotas for API-key endpoints (they have their own headers and spec 035 handling).

## 10. Session spend: what this host session has spent, read live, in both units (amended 2026-12-16)

> The operator's words, 2026-12-16: "make sure [@orchestrator] has known methods to see spend in the future, defined as code tools", and "remember both units for potential limits". Standing words: "choose the lower friction / higher capability options for any outstanding choices".

### 10.1 Why

The orchestrator, in a host CLI, quoted a spend figure from the cloud session-usage view, which lags an hour or more. It paused eight workers for a limit that had not been reached. The live data was local and no tool named it. §1 to §9 read the plan's windows. This section reads **one host session's own spend**, which is the number a limit set by the operator's words is compared with. It is a reading, never a permission (§5 stands unchanged).

### 10.1.1 Options considered

| Option | Method | What it is | How tested |
| :-- | :-- | :-- | :-- |
| A | conventional | a `SpendReader` per host that reads the host's own local store read-only; one MCP tool and one CLI over it | captured store fixtures per host (AC-S1 to S4); the live-lag test (AC-S6) |
| B | constraint removed: "Delphi must not open another app's database" | the host reports its spend itself through a hook or statusline | needs a hook in every host and a turn to run it; it misses calls between hooks. It costs the operator a setup step |
| C | inversion: learn from the failure | keep reading the cloud view and add a warning that it lags | the stale figure is still the one quoted; it is the failure that happened |

Chosen: **A**, the lower-friction and higher-capability option: no setup, no new credential, live to the second. B is declined because it adds friction and loses calls. C is kept only as the `freshness` label on a source that has nothing better.

### 10.2 The reading

```text
SessionSpend {
  host: "copilot" | "claude" | "unknown",
  source: { kind, path_label, mode: "ro" },
  session_id,
  as_of,        // newest event time actually read, UTC; null if no event
  read_at,      // when this answer was made
  lag_secs,     // read_at - as_of; null if no event
  freshness: "live" | "lagging" | "stale" | "missing" | "unreadable",
  units: number | null,        // premium-request units (Copilot request_multiplier)
  aic: number | null,          // AI credits (Copilot total_nano_aiu / 1e9)
  tokens: { input, output, cache_read, cache_write, reasoning } | null,
  by_worker: [ { worker, units, aic, tokens, calls } ],
  by_model:  [ { model, units, aic, tokens, calls } ],
  limits: [ Limit ]?, headroom?, breached?   // §10.5
  note?: text
}
```

1. **Freshness.** `live` is a `lag_secs` of at most `[spend] live_secs` (default 120). `lagging` is above that and up to `[spend] stale_secs` (default 900). `stale` is above that. `missing` means no store or no row for the session. `unreadable` means the store exists and could not be opened or parsed. **A stale, missing or unreadable source is never reported as zero.** Its numbers are `null`, `freshness` says why, and `note` names what was tried. An open session with no new calls looks old by `as_of`, so the note says "no call since as_of" and does not call the source broken. **One clock.** `read_at` is taken once, before the snapshot. `as_of` is the newest `created_at` of the bound session's rows, parsed as UTC from either form the store holds (`YYYY-MM-DD HH:MM:SS` and ISO-8601 with `T`, fraction and `Z`). A value that does not parse, or is later than `read_at` plus 5 s, makes the answer `invalid_time` with null figures. It is never clamped.
2. **Each unit is reconciled alone.** `units` is the sum of `request_multiplier` only if every row of the group has one, and `aic` is the sum of `total_nano_aiu` / 1e9 only if every row has one. A group with any NULL in a unit has that unit `null` (not a partial sum), and `incomplete_rows.units` / `incomplete_rows.aic` hold the counts. Totals equal the sum of the groups only where both are non-null. A complete unit and an incomplete one are shown side by side and are never converted into each other. A host may report one unit as `null` without affecting the other.
3. **Label.** Every figure is presented as `recorded spend as of <as_of> (UTC), read <read_at>`. That is what the host has written to its store, not a meter, a bill or a total of what the account owes. Calls still in flight are not in it.
4. **No money.** The tool never reports a currency amount, matching the `dynamic-model-scaling` skill.
5. **Workers.** `by_worker` keys are the host's own ids: Copilot `agent_id`, with NULL labelled `main`; Claude `agentId`, with null labelled `main`. The tool never renames a worker. Mapping a worker to a role such as `@orchestrator` is the caller's job.
6. **Fixed projection.** The reader selects only: `agent_id`, `model`, `request_multiplier`, `total_nano_aiu`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `created_at`, filtered by the bound `session_id`. No `SELECT *`; never `token_details_json`, `parent_tool_call_id`, `api_endpoint`, `event_id`, `finish_reason`, or any `sessions` column. Before reading, `PRAGMA table_info` must contain exactly these columns with their expected affinities, otherwise `unsupported_schema` with no figures. The supported schema is recorded as one version string in code, with the Copilot version it was verified on.
7. **Typed errors, one allowlist.** Failures are one of `caller_unbound`, `private_session`, `session_missing`, `store_missing`, `store_untrusted`, `unsupported_schema`, `unreadable`, `deadline`, `invalid_time`, `unsupported_host`. Each has a fixed message. No error carries a path, an SQLite message, a row value or an OS error text. **One struct, `SpendView`, with a field allowlist, is the only thing the CLI, the MCP tool, the doctor line, the `host.spend_read` event and the logs serialise.** A test fails if any other string reaches them.

### 10.3 Readers, one per host (the `SpendReader` trait: `identify`, `read`, `lag`)

| | **GitHub Copilot CLI** | **Claude Code** |
| :-- | :-- | :-- |
| Source | the store path resolved by the daemon from its own host context (the stamped `COPILOT_HOME`, else `~/.copilot`); table `assistant_usage_events` only, no join | `~/.claude/projects/<dir>/<sessionId>.jsonl`, plus sub-agent files in the same tree |
| Open | SQLite URI `file:<path>?mode=ro` (§10.6) | read-only file read; no lock taken |
| Units | `units` = `sum(request_multiplier)`; `aic` = `sum(total_nano_aiu) / 1e9` | `units` and `aic` are `null`: Claude Code records neither; a `totalCostUSD` field exists on some lines and is **ignored** (no money) |
| Tokens | `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens` | per line `message.usage`: `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`, `output_tokens` |
| Worker | `agent_id` (NULL = main) | `agentId` (null = main); `isSidechain` marks a sub-agent line |
| Model | `model` | `message.model` |
| As-of | `max(created_at)` for the session (UTC text, `YYYY-MM-DD HH:MM:SS` or ISO `Z`; the parser accepts both) | newest `timestamp` (ISO `Z`) among the counted lines |
| Dedupe | one row is one call | **one `message.id` is counted once**: the last line for that id wins, because streamed chunks repeat it (up to 7 times measured) |
| Lag | seconds of the WAL write | seconds of the file append |

**Deferred (not v1):** the Claude Code column is the intended later reader (with `window_secs` and cwd resolution); v1 ships the Copilot reader only, and a Claude host gets `unsupported_host` with null figures. The rest of this paragraph applies once more readers exist.

A host with no reader returns `freshness: "missing"`, `host: "unknown"`, and a note naming the hosts that have a reader. It never falls back to the cloud view silently. A future host is one more `SpendReader` with its own fixture test. The tool's description names this extension rule, so the contract is stated in code.

### 10.4 Binding: the caller's own session only

1. **A session id is a selector, never a permission.** The MCP tool takes **no session argument**. It reads the one session the daemon has stamped for the verified caller (the host session stamp of §10.4.1; the cwd that spec 108 A5 uses for `host_recall` is not a session id and is not used). The caller cannot name another session, host or path.
2. **No stamp, no read.** A caller with no verified session stamp gets `caller_unbound` and no figures. There is no fallback to cwd, recency or a guess. What a stamp is, and how it is made, is §10.4.1.
3. **The breakdown is inside the caller's session.** Copilot writes sub-agent calls under the parent's `session_id` with an `agent_id`. `by_worker` is therefore a grouping of the bound session's own rows by `agent_id` (NULL labelled `main`). Membership of a directory is not used.
4. **Private mark, per session, fail closed.** Before any read, the mark (spec 103) of the bound session is checked. A live mark, or a mark that cannot be read, returns `private_session` and no figures.
5. **Operator-run CLI path.** `delphi spend --session <id> --host copilot` is run by the operator in a terminal. It reads exactly that one id, applies rule 4 of this section (the per-session private mark, fail closed) and rule 7 of §10.2 (typed errors, one output allowlist), and requires both flags. It never lists candidates or other sessions, and the id is never resolved by recency or cwd. An unknown id returns `session_missing`.
6. **Not in v1:** cwd-and-recency resolution, `ambiguous_session`, `candidates`, `include_children`, any cross-session or history listing.

### 10.4.1 The host session stamp (slice S3)

1. **What it is.** The host's own session id for the process that is calling the tool, set on the MCP link by the MCP process and carried to the daemon as `Caller.host_session`, beside `session`, `tool` and `cwd`. It is **not** the 16-hex `session` the MCP process makes up (`new_session`); the two stay separate, and `session` is never used to read a store. The model cannot supply it: the MCP tool takes no argument (§10.7), and the value is never read from a prompt, a tool argument, a tool result or a file the model is asked to write.
2. **Where the id comes from.** The host's own hook, not the model's output: Copilot's `sessionStart` and `userPromptSubmitted` events (`COPILOT_EVENTS`), which already run `delphi mcp --hook … --host copilot` and receive the host's `session_id` on stdin. The id is accepted only by `host_hooks::session_id` (`[A-Za-z0-9_-]{1,64}`).
3. **The record.** On each of those two events, the hook writes (atomically, mode 0600, in the 0700 `local/host-sessions` folder, through `write_private`, never through a symlink) `stamp-copilot-<session_id>.json`: `{ host, session_id, written_ms, cwd (canonical), chain: [{pid, start}] }`, where `chain` is the hook's own ancestors, nearest first, to at most 8 levels and not including pid 1. A hook that cannot read its ancestry writes no record (and the hook still prints what it printed before; a stamp failure never changes a hook's output or its 2 s deadline). The folder keeps at most 64 stamp files, newest by `written_ms` (the existing `prune`). A record holds ids, times and a path already known to the workspace: no prompt, no text.
4. **The match.** At each `session_spend` call (lazily, never only at start: the hook may fire after the MCP process starts, and a resume changes the id), the MCP process reads its own ancestry in the same form and goes through the records:
   a. A record qualifies only if it has an ancestor `(pid, start)` in common with the MCP process, **and that common ancestor is within 3 levels of both**, and `start` matches (so a reused pid never matches).
   b. Qualifying records whose common ancestor is the same process are one host process's history: **the newest by `written_ms` is the current session** (a resume or a new session in the same host process).
   c. If qualifying records name **more than one** distinct common ancestor, the answer is `caller_unbound` (ambiguous). It is never "the newest of all".
   d. No qualifying record is `caller_unbound`. A record older than `[spend] stamp_ttl_secs` (default 86,400) is ignored.
5. **Corroboration from the store.** A stamped id is used only if the Copilot store has a `sessions` row with that exact `id` whose `cwd` equals the MCP process's canonical cwd. Otherwise `caller_unbound`. This means a stamp can only ever select a session that Copilot itself recorded for this folder.
6. **Still the same fence as everything else.** The id then passes the per-session private-mark check (§10.4.4) and the metadata-only projection (§10.2.6). `Caller.host_session` is internal: it is never in the tool's output, an error text or a log line (the `SpendView` allowlist, §10.2.7). The `host.spend_read` event carries the id only as the caller's own session in the existing event shape.
7. **What this does not stop.** A process running as the same user and inside the host's process tree (a model's shell tool, for example) can write a stamp record or run the hook with another id. Rules 4a to 4c and 5 reduce what such a forgery can select to a session that Copilot recorded for this same folder, metadata-only figures, and a session that is not marked private. They do not stop it, and this section does not say they do. A forged or mismatched stamp (wrong ancestry, a stale record, a different cwd, a missing store row, an ambiguous match) gives `caller_unbound`, and **never another session's figures**.
8. **No new operator step.** Step (0) of S3 also determines whether Copilot CLI loads the enabled plugin's `hooks/hooks.json`. If it does, S3 adds the `sessionStart` and `userPromptSubmitted` entries with `--host copilot` to the plugin's hook file, so the existing plugin install is the whole setup. If it does not, the existing `delphi connect` / `connect --update` for Copilot writes the spec 148 export. Either way the operator takes no new step. The hook switch (`[mcp] session_hooks`) is on by default. With hooks off, not exported, or ancestry unreadable, the tool answers `caller_unbound` with the fixed message `no host session stamp: the session hook has not recorded this session`. The operator-run CLI (`--session`) is the fallback and needs no stamp.
9. **Other hosts, later.** Claude Code needs, once its reader exists (§10.8 deferred): its `SessionStart` and `UserPromptSubmit` hooks writing the same record with `host: "claude-code"` (the hook already receives `session_id` and `transcript_path`, `host_hooks::Input`), the same ancestry match, and corroboration from the transcript folder (`accepted_transcript`) in place of the Copilot `sessions` row. Nothing in this section is Copilot-only except the event names and the corroboration source.

### 10.5 Limits in both units

1. **Shape.** `Limit { unit: "aic" | "units", value: number, words: text, set_at, set_by }`. `[spend]` holds `limit_aic` and `limit_units`, either or both, plus `limit_words`: **the operator's words, verbatim**, for each. The tool never rewrites, rounds or infers a limit. A limit given in one unit is never converted to the other. The MCP tool takes no limit argument. The CLI may take `--simulate-limit-aic` and `--simulate-limit-units`; those answers carry `simulated: true`, appear in a separate `simulated[]` list, and are never in `limits[]`, `headroom` or `breached`.
2. **Output.** For each limit that is set, the tool returns `{unit, value, spent, headroom, breached, words}`. `headroom` is `value - spent`; `breached` is `spent >= value`. With `freshness` not `live`, `headroom` and `breached` are `null` and `breached_unknown: true`, because a limit is never reported as met or unmet on a stale figure. A limit in a unit the host does not report (Claude) is `unavailable_for_host`, never `0`.
3. **Information only.** The tool does not pause, refuse, throttle, grant or change any worker, seat, tool level or budget cap. §5's "never a gate" applies in full. What to do with `breached` is the orchestrator's `dynamic-model-scaling` skill ("Managing a spend balance": pause only at the limit, name the tier on every dispatch, check on a fixed timer). The skill's host note changes to name `session_spend` as the live source, and the line "find the live source" becomes "call `session_spend`". The skill text also says: an unknown or lagging figure is not "under the limit"; say so and ask the operator, do not start more work on it. (The skill file edit is part of S2.)
3a. **Only a configured limit informs a pause.** A limit counts only when it is in `[spend]`, set through the authorised config path (the operator's words, §10.5.4). Neither `breached: false` nor `breached: null` authorises more spend, or tells anyone it is safe to start a worker. They state a recorded figure and nothing else. `breached: true` is information for the orchestrator's skill, not a pause by the tool.
4. **Remembering both units.** `limit_aic` and `limit_units` are kept in the workspace's `[spend]` block with their words, so a later session reads both without being told again. The change is made by the operator or by the orchestrator at the operator's stated words (the same rule as any config the operator speaks). A new limit replaces its unit's value and records the old one in the change log.

### 10.6 Authority and privacy

1. **Read-only, and never blocks the host's writer.** The Copilot store is opened with `file:<path>?mode=ro`, with a busy timeout of 250 ms and `PRAGMA query_only=1`; **only `SELECT` is issued**. It is never opened read-write, never checkpointed, never vacuumed, and no file is created beside it. The Claude files are read, never written or locked.
2. **`mode=ro` only.** `immutable=1` is removed. It ignores the `-wal` file: measured 2026-12-16, it was 9 minutes and 85 rows behind `mode=ro`, so it would present committed spend as older than it is. If `mode=ro` cannot open the store (sidecar missing or denied, directory read-only, sandbox), the answer is `unreadable` with every figure `null`. There is no second route and no copy of the file.
2a. **One snapshot, one deadline.** The reader opens `file:<path>?mode=ro`, sets `PRAGMA query_only=1` and a 250 ms busy timeout, and runs all its queries inside one read transaction, so every figure comes from the same snapshot. A progress handler interrupts the query at `[spend] deadline_ms` (default 1500) and returns `deadline`. A partial result is never returned.
3. **Sandbox limits, named.**
   a. `mode=ro` on a WAL database needs to open `-shm`; where the sandbox allows reads but not writes to `~/.copilot`, SQLite may fail with `SQLITE_CANTOPEN` or `SQLITE_READONLY`. That is `unreadable` (rule 2).
   b. Where the sandbox forbids reading `~/.copilot` or `~/.claude` at all (a read-confined seat, a container), the reader returns `unreadable` (no path, no denial text, per rule 7 of §10.2), and **never retries by another route** (no `sudo`, no copy of the file, no host shell).
   c. The tool runs inside the daemon or CLI process of the operator, so it reads under the operator's own user. It does not reach another user's home.
   d. **Path trust.** The path comes only from the daemon's host context, never from a tool argument, a prompt or a file the session wrote. Before opening, the reader checks with `lstat` that the path is a regular file (not a symlink), owned by the effective user, and not group- or world-writable, and that its parent directory is owned by that user. Any failure is `store_untrusted`. File permissions (0600) restrict who can read the store. They do not show that its content is the host's real meter, so the answer is labelled `recorded spend` (§10.2 rule 3) and never `authoritative`.
4. **No cross-session data.** Only rows for the one bound `session_id` are selected, in the `WHERE`, with the id as a bound parameter, not filtered afterwards. The answer holds ids, model names, counts and totals. It holds **no prompt, no message text, no tool argument, no summary, no branch, no file path**. The tool does not write the other app's data into any Delphi store; the only record is the caller's own `host.spend_read` event: ids, host, freshness and a hash-free count, never figures of another session.
5. **Private reads.** A session that carries a live private-read mark (spec 103), or whose mark cannot be read, is refused as `private_session`, as in `host_recall`.
6. **No credential.** None is read or needed. The tool never touches the OAuth token of §4.2.
7. **Untrusted data.** Every field read from a store is data. Model names and worker ids are length-capped (64) and fenced like `search_kb` text; none of it can become an instruction.

### 10.7 Surfaces (code tools)

- **MCP tool `session_spend`** (read-only; no write scope): `input: {}`; output as §10.2. It is listed in the tool catalog with the read-only annotation and the orchestrator's skill index (spec 098).
- **CLI `delphi spend --session <id> --host copilot [--simulate-limit-aic N] [--simulate-limit-units N] [--json]`**: the same reading in a table (units, aic and tokens side by side, `as_of` and lag in the first line, worker and model tables below). `--session` and `--host copilot` are required.
- **`delphi doctor`** gains one line per host: store found, readable, mode, newest event age.
- Both surfaces share one function in `crates/delphi-engine` (`spend.rs`), so they cannot differ.

### 10.8 Slices

| Slice | What | Hours | Depends on |
| :-- | :-- | :-- | :-- |
| **S1** | **Copilot-only vertical slice, both surfaces.** `spend.rs` with `SpendView`; the trusted-path check; fixed projection and schema check; `mode=ro` snapshot with the deadline; time parsing; per-unit incompleteness; `by_worker` (`agent_id`) and `by_model`; verified caller binding and the per-session private mark; typed errors; MCP tool `session_spend` (no arguments); CLI `delphi spend --session --host copilot`; fixtures and the read-only tests | 11 | none for the CLI surface; the MCP tool is switched on by S3 |
| **S2** | `[spend]` block (`limit_aic`, `limit_units`, words, `deadline_ms`, schema, example, reference), `limits[]` and `headroom` / `breached` from the configured limits only, `--simulate-limit-*`, the doctor line, the skill update | 4 | S1 |
| **S3** | **The host session stamp (§10.4.1), Copilot.** (0) A probe on a live Copilot CLI: the process tree of the hook and of the MCP server (parent, depth, `comm`), and the `sessions` row timing, written into this spec before the build; it also determines whether Copilot CLI loads the enabled plugin's `hooks/hooks.json`. If it does, S3 adds the `sessionStart` and `userPromptSubmitted` entries with `--host copilot` to the plugin's hook file, so the existing plugin install is the whole setup; if it does not, the existing `delphi connect` / `connect --update` for Copilot writes the spec 148 export. Either way the operator takes no new step (1.5 h, plus 1 h for the hook-file or connect change). (1) Ancestry reader with `(pid, start)`, to a shared function, with the reused-pid case (3 h; the forge status code has a `ProcInfo` reader to reuse or lift). (2) Hook record writer on the two events, prune, deadline-safe (2 h). (3) Match, corroboration, `Caller.host_session`, daemon plumbing and the `caller_unbound` message (3 h). (4) Tests AC-S15 to AC-S20 and a live run (3.5 h) | 14 | S1 (for the reader and the typed errors) |
| **Deferred (not v1)** | Claude reader (dedupe by `message.id`, tokens only); `window_secs`; cwd resolution; cross-session CLI listing | ≈ 10, estimated, not committed | S1, a new review |

v1 total **29 hours**: S1 11, S2 4, S3 14. S1's CLI (`--session`) answers the operator's case alone, and S1 plus S3 is the orchestrator's own-session breakdown by worker and model. The S3 figure is the architect's estimate; its step (0) probe can change it, and the probe's result is written here before steps (1) to (4) start.

**Stamp dependency (found in code, 2026-12-16; §10.11 item 11).** The caller stamp that existed was not the host's session id, so S1's MCP tool returned `caller_unbound` for every caller. S3 builds the stamp (§10.4.1); the MCP tool is on only when S3 has merged, and until then the CLI is the only surface. This is the operator's decision of 2026-12-16 ("choose the lower friction / higher capability options for any outstanding choices"): build the stamp, not leave the tool unbound.

### 10.9 Acceptance criteria

1. **AC-S1 (Copilot sums).** A fixture store with main and sub-agent rows gives `units`, `aic` (= nano / 1e9) and tokens per `agent_id` and per `model`, a NULL `agent_id` as `main`, and totals that equal the sum of the groups.
2. **AC-S2 (null is not zero).** A row with a NULL `total_nano_aiu` makes that group's `aic` `null` with `incomplete_rows.aic` set to the count of such rows (and `incomplete_rows.units` likewise for `request_multiplier`); a session with no rows is `missing`; neither reports `0`.
3. **AC-S3 (Claude dedupe).** Deferred with the Claude reader (§10.8).
4. **AC-S4 (freshness).** With a fixture clock, an event 30 s old is `live`, 400 s `lagging`, 2,000 s `stale`; a stale source has `null` figures and a note, and its limit fields are `breached_unknown`.
5. **AC-S5 (binding).** The MCP schema has no property naming a session, path or host. A caller with no stamp gets `caller_unbound` and no figures. A second session's rows in the same store never appear in any output (normal, error or refusal). A private-marked or unreadable-mark session gets `private_session`. The CLI refuses a missing `--session`, and never lists.
6. **AC-S6 (WAL visibility).** A row committed to the WAL after the reader's previous open, with no checkpoint, is visible in the next read. A store whose `-shm` or `-wal` is missing or denied returns `unreadable` with null figures, and no code path contains `immutable`.
7. **AC-S7 (no writer impact, deadline).** 100 reads against a store with a writer in a loop give no writer error. A query forced over `deadline_ms` returns `deadline` and no partial figures.
8. **AC-S8 (nothing written).** Store, `-wal` and `-shm` bytes and times are identical before and after, no new file appears in the directory, and a write statement on the connection fails. Includes the case where the reader is denied the sidecars.
9. **AC-S9 (limits).** Configured `limit_aic` and `limit_units` show side by side with verbatim words and per-unit `breached`. A simulated limit appears only in `simulated[]`. A `lagging`, `unreadable` or incomplete unit gives `breached: null`, and a test asserts nothing reads `null` as permission.
10. **AC-S10 (information only).** No code path of `session_spend` or `delphi spend` writes to any worker, tool level, budget or session state; the only event written is `host.spend_read`. A test asserts the tool's annotations are read-only.
11. **AC-S11 (allowlist and trust).** The output, logs and `host.spend_read` event for a fixture with prompts, paths and error-bait contain only `SpendView` fields. No path, SQLite text or other-session id is in any error. A symlinked store, a store owned by another user, a group-writable store, and a store with an unexpected column set return `store_untrusted` or `unsupported_schema`.
12. **AC-S12 (time).** Both timestamp formats parse as UTC. A future time (past 5 s skew) and an unparseable one return `invalid_time`. All figures come from one snapshot, tested with a writer inserting between two queries.
13. **AC-S13 (cloud view not used).** `session_spend` makes no network call and no model call; the test runs with the network disabled.
14. **AC-S14 (incomplete unit).** A group with one NULL `total_nano_aiu` has `aic: null` and `incomplete_rows.aic = 1`, while `units`, if complete, is still reported.
15. **AC-S15 (stamp from the host).** With a fixture hook input, the record holds the validated session id, canonical cwd, `written_ms` and an ancestry chain of at most 8 levels without pid 1, mode 0600 in a 0700 folder; an id failing `session_id` writes nothing; a symlinked folder or file is refused; a hook that cannot read its ancestry writes nothing and prints what it printed before.
16. **AC-S16 (match).** With fixture ancestries: a record sharing an ancestor within 3 levels of both sides, with the same `start`, binds; a shared ancestor 4 levels away does not; the same `pid` with a different `start` does not; two records from the same host process give the newest one; two records from different host processes give `caller_unbound`; a record older than `stamp_ttl_secs` is ignored.
17. **AC-S17 (forged or mismatched stamp).** A record with a valid shape but an id with no `sessions` row, or with a row whose `cwd` differs from the caller's canonical cwd, gives `caller_unbound`; the output, error and logs contain no figure, id or path of any other session. A record that is a symlink, unreadable, not valid JSON, or too large (over 4 KB) is skipped and never raises an error that names it.
18. **AC-S18 (model cannot supply it).** The MCP schema has no property that can carry a session id; a tool argument, a prompt text and a tool result containing a valid-looking id (including another session's) change nothing; only `Caller.host_session` set by the MCP process is read, and `new_session`'s value is never used to read a store (a test fails if it is).
19. **AC-S19 (resume and late hook).** A hook that fires after the MCP process starts is found at the next call (no cache of a failure); a second `sessionStart` in the same host process (a resume) changes the bound id to the new one at the next call and a stale cached id is not used.
20. **AC-S20 (live Copilot).** On a live Copilot CLI session with the delphi hooks exported, `session_spend` returns the caller's own session, with `by_worker` and `by_model`, and the id equals the one in `~/.copilot/session-store.db`; with hooks switched off it returns `caller_unbound` and the fixed message. Run by the operator or by the builder with the operator's approval, not in CI.

### 10.10 Decisions (chosen under the standing words: lower friction, higher capability)

| # | Question | Answer |
| :-- | :-- | :-- |
| OD-S1 | How the session is chosen | The verified caller's own stamped session; no argument. An explicit id exists only on the operator-run CLI. |
| OD-S2 | Open mode | `mode=ro` only; no `immutable` fallback (§10.6). |
| OD-S3 | Limits stored | Yes, both units, verbatim words, in `[spend]`. A caller-supplied limit is a simulation only (§10.5). |
| OD-S4 | Child worktrees and other sessions | Out of v1. Workers inside the caller's session are covered by `agent_id` (§10.4.3). A worker running as its own host session is not visible to the MCP tool. |
| OD-S5 | Claude spend in `units` or `aic` | No. Tokens only; the money field is ignored. A future vendor figure becomes a new field, not a conversion. |
| OD-S6 | Enforce a limit | No. Information only (§10.5.3). |
| OD-S7 | Workers that run as their own host session | No capability lost for this session's workers: they are subagents inside the caller's own session (verified live: their rows share the parent's `session_id` and carry an `agent_id`), and the MCP tool's `by_worker` breakdown covers them. A separate host session is read only through the operator-run CLI with `--session`. |
| OD-S8 | Claude Code reader | Accepted trade-off: none in v1; a Claude-hosted orchestrator gets `unsupported_host` rather than a figure. Deferred (§10.8). |
| OD-S9 | `immutable=1` fallback | Accepted trade-off: dropped. Where a sandbox forbids the sidecar, the figure is `unreadable`, not nine minutes stale (§10.6.2). |
| OD-S10 | Limits typed by a caller | Accepted trade-off: not honoured on the MCP tool; the operator sets `[spend]` limits through config, one step more than a one-call argument (§10.5). |
| OD-S11 | The tool is unbound for every caller today | Build the stamp (S3), Copilot first. Chosen by the operator under the standing words. |
| OD-S12 | How the stamp is made | The host's own hook writes a record with its process ancestry; the MCP process matches by ancestry, and the store's `sessions` row and cwd must agree. No operator step beyond the existing hook install. Rejected: an environment variable (a child process can set it, and not every host passes one), a pid file keyed by the immediate parent (the hook's parent may be a fresh shell each time), cwd and recency (refused in F1). |
| OD-S13 | Forgery by a same-user process inside the host | Accepted and stated (§10.4.1.7), not claimed solved. |

### 10.11 Unverified

1. *Deferred with the Claude reader (§10.8):* **Claude has no premium-unit or AIC figure.** I found none in the files I read (`modelUsage` and `totalCostUSD` appear as top-level keys on some lines; I did not read their shape).
2. *Deferred with the Claude reader (§10.8):* **Claude `agentId` and `isSidechain` as worker identity.** Only the keys exist on lines in the one file I scanned. In that file `agentId` was null on the line I printed, so I did not confirm that sub-agent lines carry it, or that sub-agents are in the same file or a separate one.
3. *Deferred with the Claude reader (§10.8):* **The `cwd` on Claude lines** was seen on one file, where it was a worktree path. Whether it changes after a `cd` inside a session is untested.
4. **Copilot `created_at` format.** All rows I saw were UTC text; I did not check older rows or other Copilot versions. The schema is from one machine and one Copilot version, and the table may change.
5. **Copilot `request_multiplier` is per call, and the sum is the premium-request units.** I read the column, not the vendor's own definition. Spec 051 §6.4 says `premiumRequests` is multiplier times prompts. I did not compare the local sum with the vendor meter.
6. **The nine-minute immutable lag** is one observation. The mechanism (immutable ignores the WAL) is SQLite's documented behaviour, but I did not time it twice.
7. **The sandbox behaviour in §10.6.3** is from SQLite's rules, not run in a read-confined seat.
8. **Whether the daemon and the CLI share the caller's cwd** the way `host_recall` assumes (spec 108 A5) was not read.
9. **The `[spend]` key names, the MCP tool-catalog and schema files,** and `doctor.rs` are not read. The slice hours are an estimate from the size of `host_recall.rs` and are not measured.
10. **Spec 051 §6 and 132 §5.3 are consistent with this design** (the nano-AIU ledger, no cost-based lowering), but I did not check whether 149's Q1 to Q3 are built.
11. **No host-verified session stamp existed at 332e3e98 (checked in code, 2026-12-16).** `Caller.session` is a random 16-hex value minted by the MCP process (`new_session`), `cwd` is the process's own working directory, and `host_recall` uses `cwd` only. The hook path receives the host's id (`host_hooks::session_id`) and nothing joined it to the MCP link. §10.4.1 and S3 build that join. *Still unverified:* that the result works end to end on a live Copilot CLI (AC-S20), because I have not run it.
11a. **The process tree.** That the Copilot hook is spawned within 3 levels of the host process, that the stdio MCP server is a child of the same host process, and that `(pid, start)` is readable under the daemon's sandbox on macOS and Linux, are all unprobed. S3 step (0) does this. If the hook is spawned detached (reparented to pid 1), the ancestry match cannot work; the design then falls back to the `caller_unbound` message and the CLI, and I would bring a different binding to the operator.
11b. **That Copilot writes the `sessions` row before the first tool call**, so that the corroboration of §10.4.1.5 holds from the first call of a session. Seen: rows exist for finished sessions. Not seen: the timing for a new one.
11c. **That `sessionStart` and `userPromptSubmitted` carry the same session id as `assistant_usage_events.session_id`.** The hook input's `session_id` is documented in spec 148 §4; I did not compare it with the store for one live session. AC-S20 does.
11d. **That the Copilot hook export is installed on this operator's machine: it is not (checked 2026-12-16, builder, read-only).** `~/.copilot/config.json` and `~/.copilot/settings.json` have no `hooks` key. There is no `~/.copilot/hooks` folder, and no `hooks/delphi.json` in the repository checkout or under `.github/hooks`. What is installed is the Delphi plugin (`~/.copilot/installed-plugins/delphi/delphi`, enabled as `delphi@delphi`), whose `hooks/hooks.json` is the Claude Code form: events `SessionStart`, `UserPromptSubmit` and others, all with `--host claude-code`. It has no `sessionStart` or `userPromptSubmitted` event and no `--host copilot` command. The workspace's `local/host-sessions` holds markers for `claude` (160 files) and `agy` (6) and none for Copilot, so no Copilot hook has run in this workspace. Whether Copilot loads that plugin's `hooks.json` at all, and what it would send if it did, is not known. So today the tool would be `caller_unbound` here until the Copilot export is installed. Under the standing words there is no operator install step: S3 step (0) finds out whether Copilot loads the plugin's `hooks/hooks.json`. If it does, S3 adds the Copilot events to that file; if not, `delphi connect` / `connect --update` writes the spec 148 export (§10.4.1.8). Which of the two holds is unverified until step (0).
12. **Sub-agent rows under the parent's `session_id`.** Seen in one store (19 sessions). I did not confirm it for every sub-agent kind, nor that a worker started as a separate Copilot process is a separate session.
13. **The `mode=ro` read without an existing `-shm`** was not tested. I expect `unreadable` in a read-only directory; AC-S6 settles it.
14. **The progress-handler deadline** is untested in the engine's SQLite binding.
15. **Hour estimates** are the architect's own, not measured.
