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
| **S1 to S3** | session spend (§10.8) | see §10.8 |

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
  source: { kind, path_label, mode: "ro" | "immutable" | "files" },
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

1. **Freshness.** `live` is a `lag_secs` of at most `[spend] live_secs` (default 120). `lagging` is above that and up to `[spend] stale_secs` (default 900). `stale` is above that. `missing` means no store or no row for the session. `unreadable` means the store exists and could not be opened or parsed. **A stale, missing or unreadable source is never reported as zero.** Its numbers are `null`, `freshness` says why, and `note` names what was tried. An open session with no new calls looks old by `as_of`, so the note says "no call since as_of" and does not call the source broken.
2. **Units are separate and never converted.** `units` and `aic` sit side by side, because the ratio moves with the model mix. A host that reports one unit leaves the other `null`, never `0`. A single row with a null cost makes that field `null` for its group, and a count of such rows is in `note`.
3. **No money.** The tool never reports a currency amount, matching the `dynamic-model-scaling` skill.
4. **Workers.** `by_worker` keys are the host's own ids: Copilot `agent_id`, with NULL labelled `main`; Claude `agentId`, with null labelled `main`. The tool never renames a worker. Mapping a worker to a role such as `@orchestrator` is the caller's job.

### 10.3 Readers, one per host (the `SpendReader` trait: `identify`, `read`, `lag`)

| | **GitHub Copilot CLI** | **Claude Code** |
| :-- | :-- | :-- |
| Source | `$COPILOT_HOME` or `~/.copilot/session-store.db`, table `assistant_usage_events` joined to `sessions` for `cwd` | `~/.claude/projects/<dir>/<sessionId>.jsonl`, plus sub-agent files in the same tree |
| Open | SQLite URI `file:<path>?mode=ro` (§10.6) | read-only file read; no lock taken |
| Units | `units` = `sum(request_multiplier)`; `aic` = `sum(total_nano_aiu) / 1e9` | `units` and `aic` are `null`: Claude Code records neither; a `totalCostUSD` field exists on some lines and is **ignored** (no money) |
| Tokens | `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens` | per line `message.usage`: `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`, `output_tokens` |
| Worker | `agent_id` (NULL = main) | `agentId` (null = main); `isSidechain` marks a sub-agent line |
| Model | `model` | `message.model` |
| As-of | `max(created_at)` for the session (UTC text, `YYYY-MM-DD HH:MM:SS` or ISO `Z`; the parser accepts both) | newest `timestamp` (ISO `Z`) among the counted lines |
| Dedupe | one row is one call | **one `message.id` is counted once**: the last line for that id wins, because streamed chunks repeat it (up to 7 times measured) |
| Lag | seconds of the WAL write | seconds of the file append |

A host with no reader returns `freshness: "missing"`, `host: "unknown"`, and a note naming the hosts that have a reader. It never falls back to the cloud view silently. A future host is one more `SpendReader` with its own fixture test. The tool's description names this extension rule, so the contract is stated in code.

### 10.4 Identifying the host session

1. **Explicit.** `session_id` given: used as is. The caller's `host` may be given too; otherwise the id is looked up in each reader and must match **exactly one** host's store. A match in two is refused as `ambiguous_session`.
2. **By cwd and recency** (the default, no argument; this adds no friction for the common case). The caller's canonical working directory (the same value `host_recall` uses, spec 108 A5) is matched to `sessions.cwd` (Copilot) or the event `cwd` (Claude). Among sessions with the same canonical cwd, the pick is the one with the newest event, and only when:
   a. its newest event is within `[spend] resolve_secs` (default 3600), and
   b. no other session with the same cwd has an event within `[spend] tie_secs` (default 120) of it.
3. **A wrong match is refused, not guessed.** If (a) or (b) fails, or there are two live sessions in one cwd (for example two workers in one worktree), the tool returns `error: "session_not_identified"` with `candidates: [{host, session_id, cwd_label, last_event_at}]` (ids and times only, at most 5), and no figures. The caller then passes `session_id`. A session whose cwd is not the caller's is never resolved by recency; it must be named. The answer always repeats the `session_id` it used and how it chose (`resolved_by: "argument" | "cwd+recency"`), so a wrong pick is visible.
4. **A child worktree is a different cwd** and is not rolled up automatically. `include_children: true` (default off) sums the sessions whose cwd is under the caller's, each listed in `by_worker`'s source. This is for the orchestrator that dispatched them, and it is still limited to that cwd tree.

### 10.5 Limits in both units

1. **Shape.** `Limit { unit: "aic" | "units", value: number, words: text, set_at, set_by }`. `[spend]` holds `limit_aic` and `limit_units`, either or both, plus `limit_words`: **the operator's words, verbatim**, for each. The tool never rewrites, rounds or infers a limit. A limit given in one unit is never converted to the other. The tool's input may also carry `limit_aic` and/or `limit_units` as a one-call override, with `words`, and it is not stored.
2. **Output.** For each limit that is set, the tool returns `{unit, value, spent, headroom, breached, words}`. `headroom` is `value - spent`; `breached` is `spent >= value`. With `freshness` not `live`, `headroom` and `breached` are `null` and `breached_unknown: true`, because a limit is never reported as met or unmet on a stale figure. A limit in a unit the host does not report (Claude) is `unavailable_for_host`, never `0`.
3. **Information only.** The tool does not pause, refuse, throttle, grant or change any worker, seat, tool level or budget cap. §5's "never a gate" applies in full. What to do with `breached` is the orchestrator's `dynamic-model-scaling` skill ("Managing a spend balance": pause only at the limit, name the tier on every dispatch, check on a fixed timer). The skill's host note changes to name `session_spend` as the live source, and the line "find the live source" becomes "call `session_spend`".
4. **Remembering both units.** `limit_aic` and `limit_units` are kept in the workspace's `[spend]` block with their words, so a later session reads both without being told again. The change is made by the operator or by the orchestrator at the operator's stated words (the same rule as any config the operator speaks). A new limit replaces its unit's value and records the old one in the change log.

### 10.6 Authority and privacy

1. **Read-only, and never blocks the host's writer.** The Copilot store is opened with `file:<path>?mode=ro`, with a busy timeout of 250 ms and `PRAGMA query_only=1`; **only `SELECT` is issued**. It is never opened read-write, never checkpointed, never vacuumed, and no file is created beside it. The Claude files are read, never written or locked.
2. **Why `mode=ro`, not `immutable=1`.** `immutable=1` tells SQLite the file cannot change and ignores the `-wal` file. Measured 2026-12-16 on the live store: `immutable=1` was 9 minutes and 85 rows behind `mode=ro`. A WAL reader holds a shared lock that does not block the single writer. `immutable=1` is used only as a fallback when `mode=ro` fails because the sandbox forbids the `-shm` file (below); the answer is then labelled `mode: "immutable"` and `freshness` is capped at `lagging` with the note "WAL not read".
3. **Sandbox limits, named.**
   a. `mode=ro` on a WAL database needs to open `-shm`; where the sandbox allows reads but not writes to `~/.copilot`, SQLite may fail with `SQLITE_CANTOPEN` or `SQLITE_READONLY`. That is the immutable fallback of rule 2.
   b. Where the sandbox forbids reading `~/.copilot` or `~/.claude` at all (a read-confined seat, a container), the reader returns `unreadable` with the path label and the denial, and **never retries by another route** (no `sudo`, no copy of the file, no host shell).
   c. The tool runs inside the daemon or CLI process of the operator, so it reads under the operator's own user. It does not reach another user's home.
   d. `COPILOT_HOME` is honoured, since §6.4(h) shows it moves the store.
4. **No cross-session data.** Only rows for the one resolved `session_id` (or, with `include_children`, the cwd tree) are selected, in the `WHERE`, not filtered afterwards. The answer holds ids, model names, counts and totals, plus `cwd_label` (the last two path parts, never the full path) in a refusal's candidates. It holds **no prompt, no message text, no tool argument, no summary, no branch, no file path beyond the label**. `candidates` shows ids and times only. The tool does not write the other app's data into any Delphi store; the only record is the caller's own `host.spend_read` event: ids, host, freshness and a hash-free count, never figures of another session.
5. **Private reads.** A session that carries a live private-read mark (spec 103), or whose mark cannot be read, is refused as `private_session`, as in `host_recall`.
6. **No credential.** None is read or needed. The tool never touches the OAuth token of §4.2.
7. **Untrusted data.** Every field read from a store is data. Model names and worker ids are length-capped (64) and fenced like `search_kb` text; none of it can become an instruction.

### 10.7 Surfaces (code tools)

- **MCP tool `session_spend`** (read-only; no write scope): input `{ session_id?, host?, include_children?, limit_aic?, limit_units?, words?, window_secs? }`; output as §10.2. `window_secs` narrows `by_worker` and `by_model` to the recent window as well as the session total, so a burn rate is a read, not a guess. It is listed in the tool catalog with the read-only annotation and the orchestrator's skill index (spec 098).
- **CLI `delphi spend [--session <id>] [--host copilot|claude] [--children] [--limit-aic N] [--limit-units N] [--words "<text>"] [--json]`**: the same reading in a table (units, aic and tokens side by side, `as_of` and lag in the first line, worker and model tables below).
- **`delphi doctor`** gains one line per host: store found, readable, mode, newest event age.
- Both surfaces share one function in `crates/delphi-engine` (`spend.rs`), so they cannot differ.

### 10.8 Slices

| Slice | What | Hours | Depends on |
| :-- | :-- | :-- | :-- |
| **S1** | `spend.rs`: `SessionSpend`, `SpendReader`, the Copilot reader (`mode=ro`, immutable fallback, UTC parse, null handling), freshness, `by_worker`, `by_model`; fixtures | 5 | none |
| **S2** | Claude reader (dedupe by `message.id`, sub-agent files, tokens only); session identification (§10.4) for both hosts; refusal shapes | 5 | S1 |
| **S3** | MCP tool `session_spend`, CLI `delphi spend`, doctor lines, `[spend]` config block with schema, example and reference docs; limits, headroom and `breached` (§10.5); `host.spend_read` event; skill text update | 6 | S2 |

Total about 16 hours. S1 alone already answers the operator's case (Copilot, explicit or cwd-resolved). Each slice ships by itself.

### 10.9 Acceptance criteria

1. **AC-S1 (Copilot sums).** A fixture store with main and sub-agent rows gives `units`, `aic` (= nano / 1e9) and tokens per `agent_id` and per `model`, a NULL `agent_id` as `main`, and totals that equal the sum of the groups.
2. **AC-S2 (null is not zero).** A row with a NULL `total_nano_aiu` makes that group's `aic` `null` with a count in `note`; a session with no rows is `missing`; neither reports `0`.
3. **AC-S3 (Claude dedupe).** A fixture where one `message.id` appears 7 times counts once (the last line); sub-agent lines are grouped under their `agentId`; `units` and `aic` are `null`; the money field is absent from the output.
4. **AC-S4 (freshness).** With a fixture clock, an event 30 s old is `live`, 400 s `lagging`, 2,000 s `stale`; a stale source has `null` figures and a note, and its limit fields are `breached_unknown`.
5. **AC-S5 (identification).** By id: exact match. By cwd: the newest session wins when alone; two sessions within `tie_secs` give `session_not_identified` with at most 5 id-and-time candidates; a session older than `resolve_secs` is refused; a session in another cwd is never picked; an id present in two hosts' stores gives `ambiguous_session`.
6. **AC-S6 (live, not lagging).** Against a WAL-mode store with an uncheckpointed row written after the reader's first open, the `mode=ro` reader sees the new row at the next read, and `mode: "immutable"` does not; the immutable result is labelled `lagging` and "WAL not read".
7. **AC-S7 (never blocks the writer).** While a writer holds the store in a transaction loop, 100 reads give no writer error and no read longer than the busy timeout; a read-only directory forces the immutable fallback and the answer says so.
8. **AC-S8 (read-only).** The store and its `-wal` and `-shm` files have the same bytes and modification times before and after a read. An attempt to issue a write statement through the reader's connection fails. A test greps the module for any statement that is not `SELECT`.
9. **AC-S9 (limits).** With `limit_aic = 100` and `limit_units = 50`, both appear side by side with the operator's words verbatim; `breached` is per unit; no conversion between them; a Claude session reports `unavailable_for_host`; a `lagging` source gives `breached: null`.
10. **AC-S10 (information only).** No code path of `session_spend` or `delphi spend` writes to any worker, tool level, budget or session state; the only event written is `host.spend_read`. A test asserts the tool's annotations are read-only.
11. **AC-S11 (no leaks).** The output for a fixture whose rows hold prompts and file paths contains none of them. It holds no row of a second session, in either the normal or the refusal path, and no full path. A private-read session is refused.
12. **AC-S12 (sandbox).** With the store unreadable, the answer is `unreadable` with the label and the denial, not `0` and not an error that stops the caller; there is no retry through another route.
13. **AC-S13 (cloud view not used).** `session_spend` makes no network call and no model call; the test runs with the network disabled.

### 10.10 Decisions (chosen under the standing words: lower friction, higher capability)

| # | Question | Answer |
| :-- | :-- | :-- |
| OD-S1 | Resolve by cwd without an argument | Yes, with the refusal rules of §10.4. No required argument in the common case. |
| OD-S2 | Open mode | `mode=ro`, with immutable only as a labelled fallback (§10.6). |
| OD-S3 | Limits stored | Yes, both units, verbatim words, in `[spend]`. Per-call override also allowed. |
| OD-S4 | Roll up child worktrees by default | No: opt-in `include_children`. A silent roll-up could mix another operator task into the figure. |
| OD-S5 | Claude spend in `units` or `aic` | No. Tokens only; the money field is ignored. A future vendor figure becomes a new field, not a conversion. |
| OD-S6 | Enforce a limit | No. Information only (§10.5.3). |

### 10.11 Unverified

1. **Claude has no premium-unit or AIC figure.** I found none in the files I read (`modelUsage` and `totalCostUSD` appear as top-level keys on some lines; I did not read their shape).
2. **Claude `agentId` and `isSidechain` as worker identity.** Only the keys exist on lines in the one file I scanned. In that file `agentId` was null on the line I printed, so I did not confirm that sub-agent lines carry it, or that sub-agents are in the same file or a separate one.
3. **The `cwd` on Claude lines** was seen on one file, where it was a worktree path. Whether it changes after a `cd` inside a session is untested.
4. **Copilot `created_at` format.** All rows I saw were UTC text; I did not check older rows or other Copilot versions. The schema is from one machine and one Copilot version, and the table may change.
5. **Copilot `request_multiplier` is per call, and the sum is the premium-request units.** I read the column, not the vendor's own definition. Spec 051 §6.4 says `premiumRequests` is multiplier times prompts. I did not compare the local sum with the vendor meter.
6. **The nine-minute immutable lag** is one observation. The mechanism (immutable ignores the WAL) is SQLite's documented behaviour, but I did not time it twice.
7. **The sandbox behaviour in §10.6.3** is from SQLite's rules, not run in a read-confined seat.
8. **Whether the daemon and the CLI share the caller's cwd** the way `host_recall` assumes (spec 108 A5) was not read.
9. **The `[spend]` key names, the MCP tool-catalog and schema files,** and `doctor.rs` are not read. The slice hours are an estimate from the size of `host_recall.rs` and are not measured.
10. **Spec 051 §6 and 132 §5.3 are consistent with this design** (the nano-AIU ledger, no cost-based lowering), but I did not check whether 149's Q1 to Q3 are built.
