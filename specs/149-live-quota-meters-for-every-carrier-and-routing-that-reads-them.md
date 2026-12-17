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

**Status: approved** by the operator on 2026-12-16 (PR #1276, at `a9ac6feb`), in their words: "approve specs … 149 §10 (#1276), …" (one line that approved eleven amendments at once; the rest of it names the others). Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) of this head cleared it.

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
  read_at,      // when this answer was made (one clock, taken before the snapshot)
  as_of,        // = evidence.rows.as_of; kept for compatibility with the CLI line
  lag_secs,     // read_at - as_of; null if no row
  freshness: "live" | "lagging" | "stale" | "missing" | "unreadable",   // of the rows only
  evidence: {
    rows:       { as_of, lag_secs, freshness },            // newest valid created_at read
    checkpoint: { as_of, lag_secs, freshness } | null      // the host's own total, with its own timestamp
  },
  cutoff,       // = evidence.checkpoint.as_of; both units are reconciled at it; null without a checkpoint
  units:  Unit | null,   // premium-request units (initiator = 'user' rows; the host's totalPremiumRequests)
  aic:    Unit | null,   // AI credits (rows' total_nano_aiu / 1e9; the host's totalNanoAiu / 1e9)
  tokens: { input, output, cache_read, cache_write, reasoning } | null,
  by_worker: [ { worker, units, aic, tokens, calls } ],
  by_model:  [ { model, units, aic, tokens, calls } ],
  limits: [ Limit ]?, headroom?, breached?   // §10.5
  note?: text
}

Unit {
  rows_total,           // all valid rows at the snapshot; null if a needed value is NULL
  rows_at_cutoff,       // rows whose created_at <= cutoff (compared as parsed instants)
  rows_after_cutoff,    // rows_total - rows_at_cutoff: calls the checkpoint may not cover
  host_total,           // the checkpoint's figure at cutoff; null without a valid checkpoint
  reconciled,           // rows_at_cutoff against host_total, rule 2d
  unattributed,         // max(0, host_total - rows_at_cutoff), shown, never hidden
  lower_bound: { value, as_of, source: "host_total" } | null,   // the verified checkpoint total only; rows are never added
  estimate:    { value, as_of, covers_rows_to } | null,
  incomplete_rows, invalid_time_rows
}
```

1. **Freshness.** `live` is a `lag_secs` of at most `[spend] live_secs` (default 120). `lagging` is above that and up to `[spend] stale_secs` (default 900). `stale` is above that. `missing` means no store or no row for the session. `unreadable` means the store exists and could not be opened or parsed. **A stale, missing or unreadable source is never reported as zero.** Its numbers are `null`, `freshness` says why, and `note` names what was tried. An open session with no new calls looks old by `as_of`, so the note says "no call since as_of" and does not call the source broken. **One clock.** `read_at` is taken once, before the snapshot. `as_of` is the newest `created_at` of the bound session's rows, parsed as UTC from either form the store holds (`YYYY-MM-DD HH:MM:SS` and ISO-8601 with `T`, fraction and `Z`). A value that does not parse, or is later than `read_at` plus 5 s, makes the answer `invalid_time` with null figures. It is never clamped.
2. **Each unit is reconciled alone, against the host's own total, and never converted.**
   a. **`units` (premium-request units)** = the sum of `request_multiplier` over rows with `initiator = 'user'` only. Rows from `agent`, `sub-agent` and `compaction` carry a multiplier but are not premium requests, and they are shown in `by_worker` and `by_model` under their initiator and never added to `units`. A user row with a NULL multiplier makes `units` `null`.
   b. **`aic`** = the sum of `total_nano_aiu` / 1e9 over every row. A NULL in any row makes `aic` `null` for that group. `incomplete_rows.units` / `incomplete_rows.aic` hold the counts of such rows.
   c. **The host's own totals, with their own time.** From the bound session's `events.jsonl` the reader takes the **last** `session.usage_checkpoint` and keeps only its top-level `timestamp` and its `totalNanoAiu` and `totalPremiumRequests`; every other field and line is discarded in memory and never returned, logged or stored. It reads from the end of the file in blocks up to `[spend] checkpoint_scan_bytes` (default 8 MiB), matching lines by their `type` only, under the same trust checks and deadline as the store (§10.6.2a). The checkpoint's `timestamp` is parsed as UTC by the rule of rule 1; one that does not parse, or is later than `read_at` plus 5 s, drops the **checkpoint** (not the rows): `host_total` is `null` with reason `checkpoint_invalid_time`. No checkpoint in the cap, an unreadable or oversize file, or a file that is not the bound session's own folder gives `host_total: null`, never `0`.
   d. **One cutoff, both units.** `cutoff` is the checkpoint's `timestamp`. Rows are split at it **as parsed instants, never as strings** (the store holds `YYYY-MM-DD HH:MM:SS` and ISO `T…Z` forms, which do not sort together as text): the query compares `julianday(created_at)` with `julianday(<cutoff>)` inside the same snapshot. A row whose `created_at` does not parse is counted in `invalid_time_rows` and is in neither side of the split. Each unit is reconciled **at the same cutoff**:
      - `units.reconciled` is true when the `initiator = 'user'` rows at the cutoff equal `totalPremiumRequests` within 0.01, with `invalid_time_rows = 0` and no NULL multiplier among them.
      - `aic.reconciled` is true when the rows at the cutoff are within 0.5% **below or equal** to `totalNanoAiu / 1e9` (a row sum above the host's own total is an anomaly, and is not reconciled), with `invalid_time_rows = 0` and no NULL cost among them.
      - The gap is shown as `unattributed`, and as its own labelled line in `by_worker` and `by_model`. `by_worker` and `by_model` stay the rows' own figures.
   e. **Two figures, never one.** `lower_bound` is what we can say the spend is **at least**, and it is **the verified checkpoint total only**: for either unit, `host_total` (with `as_of = cutoff`, `source: "host_total"`) when a valid checkpoint exists, else `null`. Rows are never added to it, whether they fall at or after the cutoff and whether or not the unit reconciles: rows after the cutoff are not verified until a later checkpoint covers them, and a row sum with no checkpoint is not verified at all. They are shown in `rows_total` and `rows_after_cutoff`, and they feed `estimate` and `rows_reach_limit` only. `estimate` is what we can say the spend is **about**, and exists only when the unit is reconciled and the checkpoint is `live` (rule f): `host_total + rows_after_cutoff` (a sum, which may count a row twice and so overstates, which is the safe direction for `breached: false`), with `as_of = cutoff` and `covers_rows_to` the newest valid row. `rows_reach_limit` (§10.5.2) is set when **either** unverified total, `host_total + rows_after_cutoff` or `rows_total`, reaches the limit, whatever the reconciliation. Neither figure is a bill, and neither is converted into the other unit.
   f. **Per-evidence freshness.** `evidence.checkpoint.freshness` is `live` when `lag_secs ≤ [spend] checkpoint_fresh_secs` (default 300; the checkpoints seen were 30 to 40 seconds apart), `stale` above that. `evidence.rows.freshness` follows rule 1. A fresh row never makes an old checkpoint fresh: each evidence has its own `as_of` and its own `freshness`, and no figure is labelled with the other's time.
   A complete unit and an incomplete one are shown side by side. A host may report one unit as `null` without affecting the other.
3. **Label.** Every figure is presented with the time of the evidence it comes from: rows as of `<evidence.rows.as_of>` (UTC), the host's total as of `<cutoff>`, read at `<read_at>`. There is never one "as of" for a figure built from both. This is what the host has written to its store and its own log, not a meter, a bill or a total of what the account owes. Calls still in flight, and any call after the evidence, are not in it.
4. **No money.** The tool never reports a currency amount, matching the `dynamic-model-scaling` skill.
5. **Workers.** `by_worker` keys are the host's own ids: Copilot `agent_id`, with NULL labelled `main`; Claude `agentId`, with null labelled `main`. The tool never renames a worker. Mapping a worker to a role such as `@orchestrator` is the caller's job.
6. **Fixed projection.** The reader selects only: `agent_id`, `initiator`, `model`, `request_multiplier`, `total_nano_aiu`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `created_at`, filtered by the bound `session_id`. No `SELECT *`. The supported schema is recorded as one version string in code, with the Copilot version it was verified on.
   **Validation is separate from projection.** Before the read, `PRAGMA table_info` must show every **required** column of `assistant_usage_events` with the expected affinity: `session_id` (TEXT), `agent_id` (TEXT), `initiator` (TEXT), `model` (TEXT), `request_multiplier` (REAL or NUMERIC), `total_nano_aiu` (INTEGER), the five token columns (INTEGER), `created_at` (TEXT); and for `sessions`, `id` (TEXT) and `cwd` (TEXT). **Extra columns are allowed** and are never selected (a new Copilot version does not break the read). A missing required column, or a different affinity, is `unsupported_schema` and no figures. The projection is exactly the required columns above, nothing else, by name; `token_details_json`, `parent_tool_call_id`, `api_endpoint`, `event_id` and every other column stay unread.
   **One more statement is allowed:** `SELECT 1 FROM sessions WHERE id = ?1 AND cwd = ?2` with both bound, in the **same read transaction and snapshot** as the usage query. It is the corroboration of §10.4.1.6; no other column of `sessions` is selected, and no other statement reads that table.
7. **Typed errors, one allowlist.** Failures are one of `caller_unbound`, `private_session`, `session_missing`, `store_missing`, `store_untrusted`, `unsupported_schema`, `unreadable`, `deadline`, `invalid_time`, `unsupported_host`. Each has a fixed message. No error carries a path, an SQLite message, a row value or an OS error text. **One struct, `SpendView`, with a field allowlist, is the only thing the CLI, the MCP tool, the doctor line, the `host.spend_read` event and the logs serialise.** A test fails if any other string reaches them. The bound session's own id (`session_id`) is in `SpendView` on a successful answer only, so the caller can see which session it is reading, and it appears in no error, in no refusal and in no list. A candidate or any other session's id is never emitted. The allowlist names `session_id` for the success case only, and a test fails if it appears elsewhere.

### 10.3 Readers, one per host (the `SpendReader` trait: `identify`, `read`, `lag`)

| | **GitHub Copilot CLI** | **Claude Code** |
| :-- | :-- | :-- |
| Source | the store path resolved by the daemon from its own host context (the stamped `COPILOT_HOME`, else `~/.copilot`); table `assistant_usage_events`, no join, plus the bound-session existence check of §10.2.6 and the last `session.usage_checkpoint` of the session's `events.jsonl` (§10.2.2c) | `~/.claude/projects/<dir>/<sessionId>.jsonl`, plus sub-agent files in the same tree |
| Open | SQLite URI `file:<path>?mode=ro` (§10.6) | read-only file read; no lock taken |
| Units | `units` = `sum(request_multiplier)` over `initiator = 'user'` rows only; `aic` = `sum(total_nano_aiu) / 1e9` (§10.2.2) | `units` and `aic` are `null`: Claude Code records neither; a `totalCostUSD` field exists on some lines and is **ignored** (no money) |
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
2. **Where the id comes from.** By default the host's own lock file for the positively identified Copilot process (rule 5a): no hook and no operator step. The hook is the fallback only: Copilot's `sessionStart` and `userPromptSubmitted` events (`COPILOT_EVENTS`), which already run `delphi mcp --hook … --host copilot` and receive the host's `session_id` on stdin (rule 5b). Either way the id is accepted only by `host_hooks::session_id` (`[A-Za-z0-9_-]{1,64}`).
3. **The hook record (fallback only).** On each of those two events, the hook writes (atomically, mode 0600, in the 0700 `local/host-sessions` folder, through `write_private`, never through a symlink) `stamp-copilot-<session_id>.json`: `{ host, session_id, written_ms, cwd (canonical), host_ancestor: {pid, start} }`, where `host_ancestor` is found by the rule of rule 4. A hook that cannot identify a host process writes no record (and the hook still prints what it printed before; a stamp failure never changes a hook's output or its 2 s deadline). The folder keeps at most 64 stamp files, newest by `written_ms` (the existing `prune`). A record older than `[spend] stamp_ttl_secs` (default 86,400) is ignored. A record holds ids, times and a path already known to the workspace: no prompt, no text.
4. **Host-process identity first.** The MCP process finds its **host process**: the nearest ancestor, within 6 levels, whose executable is positively identified as Copilot CLI (the basename of the executable path from the OS, `copilot`, never the name a process gives itself in its arguments). It records that ancestor as `(pid, start)`. **If no ancestor is so identified, or `(pid, start)` cannot be read, the answer is `caller_unbound`, the MCP tool stays off, and nothing falls back to a common ancestor.** A shared launcher, shell or terminal is never an identity.
5. **The id source, in this order, and both must name the same host process:**
   a. **The host's own lock (default; no hook, no operator step).** A directory `<COPILOT_HOME or ~/.copilot>/session-state/<id>/` that contains `inuse.<pid>.lock` where `<pid>` is the host process's pid, the lock is a regular file (not a symlink) owned by the user, its content parses as exactly that pid, and its mtime is not earlier than the process `start`. The id is the directory name, accepted by `host_hooks::session_id`. A lock older than the process start (a reused pid) is ignored. Exactly one directory may qualify; none, or more than one, is `caller_unbound`.
   b. **The hook record (fallback, only if step (0) shows the lock is unreliable).** The record of rule 3 additionally stores `host_ancestor: (pid, start)`, found by the hook with the **same** rule as rule 4. A record qualifies only if its `host_ancestor` equals the MCP's `(pid, start)` exactly. A record with a different or missing `host_ancestor` never matches, however recent it is.
6. **Corroboration, same snapshot.** The id must also pass the store check: the `sessions` row with that exact `id` exists and its `cwd` equals the MCP process's canonical cwd (§10.2.6, the bound existence check in the same snapshot). A failure is `caller_unbound`. A stamp can only ever select a session that Copilot itself recorded for this folder.
7. **Never "newest of all".** Two qualifying ids for one host process (for example after a resume that left two locks) is `caller_unbound` until step (0) has shown which is current; there is no recency guess.
8. **Still the same fence as everything else.** The id then passes the per-session private-mark check (§10.4.4) and the metadata-only projection (§10.2.6). The bound session's own id (`session_id`) is in `SpendView` on a successful answer only, so the caller can see which session it is reading, and it appears in no error, in no refusal and in no list. A candidate or any other session's id is never emitted. The `SpendView` allowlist (§10.2.7) names `session_id` for the success case only, and a test fails if it appears elsewhere. The `host.spend_read` event carries the id only as the caller's own session in the existing event shape.
9. **What this does not stop.** A process running as the same user and inside the host's process tree (a model's shell tool, for example) can plant a lock file or write a stamp record with another id. Rules 4 to 7 reduce what such a forgery can select to a session that Copilot recorded for this same folder, metadata-only figures, and a session that is not marked private. They do not stop it, and this section does not say they do. A forged or mismatched binding (no identified host process, a lock or record for another process, a different cwd, a missing store row, an ambiguous match) gives `caller_unbound`, and **never another session's figures**.
10. **No operator step.** With the lock path there is no hook dependency and no operator step. With the hook fallback, the existing hook export is the only prerequisite; step (0) of S3 then also determines whether Copilot CLI loads the enabled plugin's `hooks/hooks.json` (if it does, S3 adds the `sessionStart` and `userPromptSubmitted` entries with `--host copilot` to it; if not, `delphi connect` / `connect --update` for Copilot writes the spec 148 export), so the operator takes no new step either way. If the host process is not identified, the lock is missing or ambiguous, or the store check fails, the tool answers `caller_unbound` with the fixed message `no host session binding: this process is not a recognised Copilot CLI session`. The operator-run CLI (`--session`) is the fallback and needs no binding.
11. **Other hosts, later.** Claude Code needs, once its reader exists (§10.8 deferred): its `SessionStart` and `UserPromptSubmit` hooks writing the same record with `host: "claude-code"` (the hook already receives `session_id` and `transcript_path`, `host_hooks::Input`), the same host-process identity rule, and corroboration from the transcript folder (`accepted_transcript`) in place of the Copilot `sessions` row. Nothing in this section is Copilot-only except the host executable name, the lock file and the corroboration source.

### 10.5 Limits in both units

1. **Shape.** `Limit { unit: "aic" | "units", value: number, words: text, set_at, set_by }`. `[spend]` holds `limit_aic` and `limit_units`, either or both, plus `limit_words`: **the operator's words, verbatim**, for each. The tool never rewrites, rounds or infers a limit. A limit given in one unit is never converted to the other. The MCP tool takes no limit argument. The CLI may take `--simulate-limit-aic` and `--simulate-limit-units`; those answers carry `simulated: true`, appear in a separate `simulated[]` list, and are never in `limits[]`, `headroom` or `breached`.
2. **Output and when `breached` is known.** For each configured limit: `{unit, value, spent_lower, spent_estimate, headroom, breached, breached_as_of, breached_unknown_reason, rows_reach_limit, words}`.
   - `breached: true` only when `lower_bound.value ≥ value`, and `lower_bound` is **the host's verified checkpoint total only** (rule 2e of §10.2). `breached_as_of` is the cutoff. It is allowed when the checkpoint is `stale`, since a lower bound cannot fall. Rows after the cutoff, or a row sum with no checkpoint, never make it `true`: they give `null` with `rows_reach_limit: true` until a later checkpoint verifies them.
   - `breached: false` only when all of: the unit's `estimate` exists (the unit is reconciled at the cutoff; the checkpoint is `live` at `read_at`; `invalid_time_rows = 0` and `incomplete_rows = 0`) and `estimate.value < value`. `breached_as_of` is the cutoff, and `covers_rows_to` is shown. **A fresh row cannot make an old checkpoint count: with a `stale` checkpoint, `false` is impossible.**
   - Otherwise `breached` is **`null`**, with `breached_unknown_reason` one of `no_host_total`, `checkpoint_stale`, `checkpoint_invalid_time`, `not_reconciled`, `incomplete_rows`, `invalid_time_rows`, `unreadable`.
   - **`rows_reach_limit`** is shown beside a `null`: `true` when **either** unverified total, `host_total + rows_after_cutoff` or `rows_total`, reaches the limit (each taken where it is available). These rows are unverified, so it is information, not a breach and not a gate; the soft-limit policy of rule 3b stops new dispatch on it. This keeps the capability to see a likely breach without calling it verified.
   - `headroom` is `value − spent_estimate` when `estimate` exists, else `null` (never computed from a lower bound).
   - **Neither `false` nor `null` is a licence from the tool** (§10.5.3a); a `null` is handled only by the operator's policy of rule 3b.
   - A limit in a unit the host does not report (Claude) is `unavailable_for_host`, never `0`.
   - **What is verified now, and with what.**
     - **AIC (`limit_aic`)**: against the host's own `session.usage_checkpoint.totalNanoAiu`, at its timestamp. The rows matched it in 19 of 20 recent sessions and fell 2.7% short in one (408 of 15,280 AIC), so `unattributed` is expected and shown, and `false` needs the gap to be within 0.5% at the cutoff or `null`.
     - **Units (`limit_units`)**: the `initiator = 'user'` rows against `totalPremiumRequests`, which matched exactly in 20 of 20 sessions, including the live orchestrator session (718 at the time).
     - Both are verified for this machine and one Copilot version only, and the all-rows multiplier sum the first draft used (29,411 against 718) is withdrawn. The cutoff comparison itself (rows at the checkpoint's own timestamp) was not run: I reconciled the latest checkpoint with all rows, and in the busy session the earlier probe also matched the 2.7% gap with a cutoff, so the gap is not a cutoff effect.
3. **Information only.** The tool does not pause, refuse, throttle, grant or change any worker, seat, tool level or budget cap. §5's "never a gate" applies in full. What to do with `breached` is the orchestrator's `dynamic-model-scaling` skill ("Managing a spend balance": pause only at the limit, name the tier on every dispatch, check on a fixed timer). The skill's host note changes to name `session_spend` as the live source, and the line "find the live source" becomes "call `session_spend`". The skill text also says: a `null` is never "under the limit"; it follows rule 3b, the operator's soft-limit policy. (The skill file edit is part of S2.)
3a. **Only a configured limit informs a pause.** A limit counts only when it is in `[spend]`, set through the authorised config path (the operator's words, §10.5.4). `breached: false` is a recorded figure under the limit; `breached: null` says the balance is unknown. Neither is a licence from the tool: the tool grants nothing. Whether work continues while a `null` stands is the operator's own policy (rule 3b), and nothing else. `breached: true` is information for the orchestrator's skill, not a pause by the tool.
3b. **Soft-limit policy for an unknown balance (operator-set).** `[spend] on_unknown = "continue_below" | "ask"`, with `continue_below_pct` (default 90). It is the operator's policy for the orchestrator's skill, not a property of the tool, which still gates nothing (rule 3).
   - **An unknown balance may already be over the limit.** `null` means the figure could not be verified. Under `continue_below` the orchestrator carries on anyway, because the operator authorised it; this soft limit is the operator's own trade-off, and a `null` is not evidence of headroom.
   - **`ask`:** every `null` stops new dispatch and asks the operator.
   - **`continue_below`:** when `breached` is `null`, the comparison figure is the **policy estimate** plus the declared cost of the work already in flight (the sum of the budgets of dispatched workers not yet finished), **in the same unit**. The **policy estimate** is `max(spent_lower, host_total + rows_after_cutoff, rows_total)` over the values that are available, **whether or not the unit reconciles and whether or not the checkpoint is live**. It is therefore never below the verified checkpoint total, never below the whole row sum (so a row before the cutoff that the checkpoint does not yet include still counts), and never below the checkpoint plus the later rows. (It is not the `estimate` field of §10.2.2e, which exists only for a reconciled unit with a live checkpoint and is what `breached: false` rests on; the policy estimate is a prudence figure and verifies nothing.) Below `continue_below_pct` of the limit, the orchestrator carries on and reports the figure with its `breached_unknown_reason`. Each new dispatch rechecks the figure first.
   - **The cap of 2 is reserved atomically.** While `breached` stays `null`, at most **2** new dispatches start between two checkpoints that read `live`. A dispatch takes its slot, and records its declared cost as in flight, in one atomic step (one lock or compare-and-swap on the workspace's spend state) **before** it starts, so two concurrent dispatches cannot both take the last slot. A failed dispatch gives its slot back. The slots reset only when a **strictly newer** live checkpoint is read (its `timestamp` is later than the one that last reset them); a reread of the same checkpoint, or of an older one, resets nothing, and a third dispatch waits for a newer one.
   - **Either setting:** at `continue_below_pct` or more, or when `rows_reach_limit` is `true`, new dispatch stops and the operator is asked. Where no figure can be read (no policy estimate, no `spent_lower`, no rows) the orchestrator asks.
   - **Default for a new workspace:** `continue_below` at 90, the operator's decision of 2026-12-16 ("90% rule is a good default assumption"), which the operator can change (OD-S19).
4. **Remembering both units.** `limit_aic` and `limit_units` are kept in the workspace's `[spend]` block with their words, so a later session reads both without being told again. The change is made by the operator or by the orchestrator at the operator's stated words (the same rule as any config the operator speaks). A new limit replaces its unit's value and records the old one in the change log.

### 10.6 Authority and privacy

1. **Read-only, and never blocks the host's writer.** The Copilot store is opened as in rule 2a, with the URI `file:<canonical path>?mode=ro&readonly_shm=1` (the path percent-encoded), `SQLITE_OPEN_READONLY | SQLITE_OPEN_NOFOLLOW`, a busy timeout equal to the time left on the deadline and `PRAGMA query_only=1`; **only `SELECT` is issued**. It is never opened read-write, never checkpointed, never vacuumed. With `readonly_shm=1` SQLite opens the `-shm` read-only and never creates it, and SQLite opens a WAL database that has no `-wal` file only by failing; so **no file is created, written or removed beside the store, and no byte of the store, its `-wal` or its `-shm` is written by this reader** (measured, §10.11 item 13). The Claude files are read, never written or locked.
2. **`mode=ro&readonly_shm=1` only.** `immutable=1` is removed. It ignores the `-wal` file: measured 2026-12-16, it was 9 minutes and 85 rows behind `mode=ro`, so it would present committed spend as older than it is. If the open of rule 2a.d fails for any reason (a sidecar missing or denied, the directory read-only, the sandbox, a host that removed a sidecar a moment ago), the answer is `unreadable` with every figure `null`. There is no second route and no copy of the file.
2a. **A verified open, in this order, all inside one deadline.**
   a. Resolve the store path from the daemon's host context (never a tool argument), canonicalise it, and require that no component is a symlink.
   b. Open the database file itself with `O_RDONLY | O_NOFOLLOW`, `fstat` it (regular file, owned by the effective user, not group- or world-writable, parent directory owned by that user), and keep its `(dev, ino)`.
   c. **Preflight (an early refusal, not the guard).** Check that the `-wal` and `-shm` sidecars are present as regular files (not symlinks, same owner), and record their `(dev, ino)`. If either is missing the answer is `unreadable` and nothing is opened. This check can be overtaken by the host (it may remove a sidecar between the check and the open), so **it is never what prevents a creation**: rule d is.
   d. **No-create is enforced at the open itself.** Open with exactly the options of rule 1. Because `readonly_shm=1` is part of the open, a sidecar removed after the preflight makes the open **fail** (`unreadable`), and SQLite creates nothing. The reader never retries the open in another mode, never opens without `readonly_shm=1`, never uses `immutable=1`, and never copies the store. All queries run inside one read transaction, so every figure comes from the same snapshot.
   d2. **Fail closed where it cannot be enforced.** Once per process (and in `delphi doctor`), a self-test builds a small WAL database in Delphi's own private, 0700 temporary folder and opens it with the production options in three cases: with `-wal` but no `-shm` (must fail to open, and no file must appear), with both present (must read the rows, and the three files must have identical bytes before and after), and with neither (must fail, nothing created). If any case differs (a SQLite build without `readonly_shm`, a non-Unix target, an unexpected sidecar behaviour), the reader is **off**: every `session_spend` answer is `unreadable`, and the doctor line says `spend reader off: no-create not enforced by this SQLite build`. The self-test runs only in Delphi's own folder and never touches the host's store.
   e. After the read, recheck `(dev, ino)` of the database and both sidecars against rules b and c. A change discards the result: `store_untrusted`, no figures. (This detects a swap. It does not undo a creation, which rule d prevents.)
2b. **One deadline for everything.** One `Instant` deadline (`[spend] deadline_ms`, default 1500) covers the checks, the open, every lock wait (the busy timeout is the time remaining) and the query (a progress handler interrupts at the deadline). The whole read runs on a worker thread: on expiry the caller gets `deadline`, the connection is interrupted, and no partial figure is returned.
3. **Sandbox limits, named.**
   a. With `readonly_shm=1` the reader needs read access to the store, `-wal` and `-shm`, and shared (read) file locks on the `-shm`; it needs no write access to `~/.copilot`, so a sandbox that only forbids writes there is not a failure. Where the sandbox forbids reading them, or forbids the read locks, the answer is `unreadable` (rule 2). (Not tested in a confined seat: §10.11 item 7.)
   b. Where the sandbox forbids reading `~/.copilot` or `~/.claude` at all (a read-confined seat, a container), the reader returns `unreadable` (no path, no denial text, per rule 7 of §10.2), and **never retries by another route** (no `sudo`, no copy of the file, no host shell).
   c. The tool runs inside the daemon or CLI process of the operator, so it reads under the operator's own user. It does not reach another user's home.
   d. **Path trust.** The path comes only from the daemon's host context, never from a tool argument, a prompt or a file the session wrote. The checks, and the recheck after the read, are those of rule 2a (an `lstat` alone does not hold through the open). Any failure is `store_untrusted`. File permissions (0600) restrict who can read the store. They do not show that its content is the host's real meter, so the answer is labelled `recorded spend` (§10.2 rule 3) and never `authoritative`.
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
| **S1** | Copilot vertical slice, both surfaces: `spend.rs` and `SpendView` (with the success-only `session_id`); verified open (F19: `readonly_shm=1` at the open, preflight as early refusal, recheck, start-up self-test, one deadline, worker thread); required-column schema check and the `sessions` bound check (§10.2.6); the `initiator='user'` units rule; the checkpoint reader with its timestamp, cutoff split by parsed instant, the dual `lower_bound` and `estimate`, per-evidence freshness and `rows_reach_limit` (F20), with the tail reader cap (§10.2.2c); reconciliation flags and `unattributed`; time parsing; typed errors; `by_worker` and `by_model` under initiator; the private mark per session; MCP tool (on when S3 has merged) and CLI `--session --host copilot`; fixtures and tests | 26 | none for the CLI |
| **S2** | `[spend]` block (`limit_aic`, `limit_units`, words, `deadline_ms`, `checkpoint_scan_bytes`, `checkpoint_fresh_secs`, `live_secs`, `stale_secs`, `stamp_ttl_secs` for the fallback; schema, example, reference), `limits[]` and the `breached` rules of §10.5.2, `--simulate-limit-*`, the doctor line, the skill text (including the §10.5.3b `on_unknown` policy and its keys `on_unknown`, `continue_below_pct`) | 5 | S1 |
| **S3** | Host binding (§10.4.1). (0) Probe on a live Copilot: the nearest-`copilot`-ancestor of the MCP server and of a hook, `inuse.<pid>.lock` behaviour on start, resume and exit, and whether a sibling process ever shares a lock (2 h). (1) Process-identity reader: `(pid, start)` and the executable path from the OS, macOS and Linux (3 h). (2) Lock binding and corroboration (2.5 h). (3) `Caller.host_session` plumbing and `caller_unbound` message (2 h). (4) Tests AC-S15, 16, 17b, 18 to 20 (3.5 h). **Hook-record fallback only if (0) requires it: +2 h** (the hook-file or `connect` change of §10.4.1.10 is part of that fallback) | 13 (15 with fallback) | S1 |
| **Deferred (not v1)** | Claude reader (dedupe by `message.id`, tokens only); `window_secs`; cwd resolution; cross-session CLI listing | ≈ 10, estimated, not committed | S1, a new review |

v1 total **44 hours** (S1 26, S2 5, S3 13), or 46 with the hook fallback. The earlier 43 is superseded (S2 gained 1 h for the `on_unknown` policy). S1 grew by 7 h: the no-create enforcement (the `readonly_shm` URI, the self-test, the race hook and tests) 3 h, and the cutoff-based evidence model (instant comparison, the two figures, per-evidence freshness, `rows_reach_limit`) with its tests 4 h. These are estimates, not measurements; S3's step (0) probe can still move S3. S1's CLI still answers the operator's case alone. The S3 figure is the architect's estimate; its step (0) probe can change it, and the probe's result is written here before steps (1) to (4) start.

**Stamp dependency (found in code, 2026-12-16; §10.11 item 11).** The caller stamp that existed was not the host's session id, so S1's MCP tool returned `caller_unbound` for every caller. S3 builds the binding (§10.4.1); the MCP tool is on only when S3 has merged, and until then the CLI is the only surface. This is the operator's decision of 2026-12-16 ("choose the lower friction / higher capability options for any outstanding choices"): build the binding, not leave the tool unbound.

### 10.9 Acceptance criteria

1. **AC-S1 (Copilot sums).** A fixture store with main and sub-agent rows gives `units` (user-initiated rows only), `aic` (= nano / 1e9) and tokens per `agent_id` and per `model`, a NULL `agent_id` as `main`, and totals that equal the sum of the groups.
2. **AC-S2 (null is not zero).** A row with a NULL `total_nano_aiu` makes that group's `aic` `null` with `incomplete_rows.aic` set to the count of such rows (and `incomplete_rows.units` likewise for `request_multiplier`); a session with no rows is `missing`; neither reports `0`.
3. **AC-S3 (Claude dedupe).** Deferred with the Claude reader (§10.8).
4. **AC-S4 (freshness, per evidence).** With a fixture clock: a row 30 s old gives `evidence.rows.freshness = live`, 400 s `lagging`, 2,000 s `stale`; a checkpoint 100 s old is `live` and 400 s old is `stale` (`checkpoint_fresh_secs` 300). **A fresh row beside a 400 s-old checkpoint leaves `evidence.checkpoint.freshness = stale`, the rows' freshness is `live`, and `breached` is not `false` for either unit.** A stale or missing source has `null` figures with a `note`, never `0`. Each figure carries its own evidence `as_of`; no figure is labelled with the other evidence's time.
5. **AC-S5 (binding).** The MCP schema has no property naming a session, path or host. A caller with no stamp gets `caller_unbound` and no figures. A second session's rows in the same store never appear in any output (normal, error or refusal). A private-marked or unreadable-mark session gets `private_session`. The CLI refuses a missing `--session`, and never lists.
6. **AC-S6 (WAL visibility).** A row committed to the WAL after the reader's previous open, with no checkpoint, is visible in the next read. A store whose `-shm` or `-wal` is missing or denied returns `unreadable` with null figures, no code path contains `immutable`, and no code path opens the store without `readonly_shm=1`.
7. **AC-S7 (no writer impact, deadline).** 100 reads against a store with a writer in a loop give no writer error. A query forced over `deadline_ms` returns `deadline` and no partial figures. A stalled open (a hung lock) and a slow query each return `deadline` at the single deadline, never later than `deadline_ms` plus 100 ms, and leave no lock held.
8. **AC-S8 (nothing written).** On a quiescent fixture store (no writer), the bytes, sizes and mtimes of the database, `-wal` and `-shm`, and the folder's listing (names, inodes, sizes, mtimes), are identical before and after a read, and a write statement on the connection fails. This holds when `-wal` or `-shm` is missing (the read is refused and nothing is created), when the folder is read-only, when a sidecar is a symlink to a planted file (refused, the planted file untouched), and when the reader is denied a sidecar. A test fails if any production code path opens the store without `readonly_shm=1`.
9. **AC-S9 (limits).** Configured `limit_aic` and `limit_units` show side by side with verbatim words and per-unit `breached`, `breached_as_of`, `spent_lower` and `spent_estimate`. A simulated limit appears only in `simulated[]`. `breached: true` appears only for a verified lower bound; `false` only with a reconciled unit, a `live` checkpoint and no incomplete or invalid-time rows; an unreconciled row sum above the limit gives `breached: null` with `rows_reach_limit: true`. A test asserts nothing reads `null` as permission, and that `headroom` is never computed from a lower bound.
10. **AC-S10 (information only).** No code path of `session_spend` or `delphi spend` writes to any worker, tool level, budget or session state; the only event written is `host.spend_read`. A test asserts the tool's annotations are read-only.
11. **AC-S11 (allowlist and trust).** The output, logs and `host.spend_read` event for a fixture with prompts, paths and error-bait contain only `SpendView` fields. No path, SQLite text or other-session id is in any error. A symlinked store, a store owned by another user, a group-writable store, and a store with an unexpected column set return `store_untrusted` or `unsupported_schema`.
12. **AC-S12 (time).** Both timestamp formats parse as UTC. A future time (past 5 s skew) and an unparseable one return `invalid_time`. All figures come from one snapshot, tested with a writer inserting between two queries.
13. **AC-S13 (cloud view not used).** `session_spend` makes no network call and no model call; the test runs with the network disabled.
14. **AC-S14 (incomplete unit).** A group with one NULL `total_nano_aiu` has `aic: null` and `incomplete_rows.aic = 1`, while `units`, if complete, is still reported.
15. **AC-S15 (hook record, fallback).** With a fixture hook input, the record holds the validated session id, canonical cwd, `written_ms` and `host_ancestor` `(pid, start)`, mode 0600 in a 0700 folder; an id failing `session_id` writes nothing; a symlinked folder or file is refused; a hook that cannot identify a host process writes nothing and prints what it printed before.
16. **AC-S16 (positive host identity).** With a fixture process table and session-state folder: an MCP process whose nearest Copilot-identified ancestor is `(P, s)` binds to the one directory holding `inuse.P.lock` with mtime at or after `s`. It does not bind when: no ancestor is identified as `copilot` (the tool is off); the identified ancestor's `start` differs from the lock's era (a reused pid); the lock is a symlink, is owned by another user, or its content is not `P`; two directories hold `inuse.P.lock`.
17. **AC-S17 (forged or mismatched binding).** A lock or record whose id has no `sessions` row, or whose row's `cwd` differs from the caller's canonical cwd, gives `caller_unbound`; the output, error and logs contain no figure, id or path of any other session. A hook record that is a symlink, unreadable, not valid JSON, or too large (over 4 KB) is skipped and never raises an error that names it.
17b. **AC-S17b (siblings, shared launcher: negative).** Instances A and B run in the same cwd under one launcher (a shell or a terminal multiplexer), so they share ancestors. **Only A has a lock** (and, in the fallback, only A's hook record). B's MCP call returns `caller_unbound` and no figure; it never returns A's session. With both locked, each binds to its own session, and swapping the process table's pids never makes B read A's. With the hook fallback on, a record whose `host_ancestor` is A's `(pid, start)` never matches B.
18. **AC-S18 (model cannot supply it).** The MCP schema has no property that can carry a session id; a tool argument, a prompt text and a tool result containing a valid-looking id (including another session's) change nothing; only `Caller.host_session` set by the MCP process is read, and `new_session`'s value is never used to read a store (a test fails if it is).
19. **AC-S19 (resume and late hook).** A lock or hook record that appears after the MCP process starts is found at the next call (no cache of a failure); a resume that changes the lock's session directory changes the bound id at the next call, two qualifying directories give `caller_unbound` (§10.4.1.7), and a stale cached id is not used.
20. **AC-S20 (live Copilot).** On a live Copilot CLI session, `session_spend` returns the caller's own session, with `by_worker` and `by_model`, and the id equals the one in `~/.copilot/session-store.db`; when the host process is not identified it returns `caller_unbound` and the fixed message. Run by the operator or by the builder with the operator's approval, not in CI.
21. **AC-S21 (swap during read).** Replacing the database file, or a sidecar, by another file between the open and the recheck (a fixture hook) returns `store_untrusted` and no figure.
22. **AC-S22 (reconciliation and breach, at one cutoff).** With a fixture `events.jsonl` and store: (a) `units` from `initiator = 'user'` rows at the cutoff equal to `totalPremiumRequests` within 0.01 sets `units.reconciled`; `aic` rows at the cutoff within 0.5% **at or below** `totalNanoAiu / 1e9` sets `aic.reconciled`; rows above the host total are not reconciled; (b) the gap shows as `unattributed` and as a labelled line in `by_worker` and `by_model`; (c) rows with mixed `created_at` forms on both sides of the cutoff are split by instant (a `2026-12-16 16:37:08` row and a `2026-12-16T16:37:08.723Z` checkpoint compare correctly), and an unparseable `created_at` counts in `invalid_time_rows` and blocks `reconciled` and `false`; (d) a checkpoint dated after `read_at` plus 5 s is dropped (`checkpoint_invalid_time`) while the rows remain and `false` is not given; (e) `breached: true` from `host_total` alone, even with a stale checkpoint; `false` only with a live checkpoint; an old checkpoint plus a new row gives `null` (`checkpoint_stale`); **a checkpoint at 89 with matching rows plus 12 later rows, against a limit of 100, gives `breached: null` with `rows_reach_limit: true`, not `true`** (rows after the cutoff are unverified until a later checkpoint covers them), and a row sum with no checkpoint that reaches the limit gives the same; (f) a missing, oversize or foreign `events.jsonl` (not the bound session's own folder, a symlink, or owned by another user) gives `host_total: null`, never `0`, and `breached` is not `false`; (g) a fixture whose other lines hold prompts, paths and error-bait shows that no line other than the three checkpoint fields (`timestamp`, `totalNanoAiu`, `totalPremiumRequests`) reaches the output, a log, an error or the `host.spend_read` event.
23. **AC-S23 (sidecar removed after the preflight).** A test build exposes a hook between the preflight and the SQLite open. In three runs the hook removes `-shm`; removes `-wal`; and removes both. Each returns `unreadable` and no figure, **and the folder listing, inodes, sizes and mtimes of the remaining files are identical to before**: nothing is recreated. A fourth run swaps `-shm` for a symlink to a planted file: the answer is `store_untrusted` or `unreadable`, and the planted file's bytes are unchanged. A fifth run, with the self-test forced to fail, returns `unreadable` for every call and opens nothing.
24. **AC-S24 (the soft-limit policy for a `null`; operator-set, §10.5.3b).** Limit 100, `breached: null`, `[spend] on_unknown = "continue_below"`, `continue_below_pct` 90: (a) a policy estimate of 89 with nothing in flight carries on and reports the figure with its `breached_unknown_reason`; 90 and 95 stop new dispatch and ask the operator; 89 with `rows_reach_limit: true` also stops and asks; (b) 80 with 15 declared in flight is compared as 95 and stops; **rows of 85 with 7 in flight is compared as 92 and asks**; (c) the comparison is `max(spent_lower, host_total + rows_after_cutoff, rows_total)` over the values available, plus in-flight cost in the same unit, never one term alone; **a checkpoint at 60, rows before the cutoff at 80 and later rows at 15, limit 100: `host_total + rows_after_cutoff` is 75, `rows_total` is 95, the policy estimate is 95, `rows_reach_limit` is `false` (neither unverified total, 75 or 95, reaches the limit of 100), and it asks because 95 is at or above 90% of the limit**; (d) each dispatch rechecks first; **the cap of 2 is tested with concurrency**: two threads dispatching at once with one slot left start exactly one; a third dispatch between two `live` checkpoints waits; rereading the same checkpoint, or an older one, does not reset the slots, and a strictly newer live checkpoint does; a failed dispatch gives its slot back; (e) with no figure at all the orchestrator asks. **Stale checkpoint at 60 with an incomplete row sum of 70, limit 100:** the policy estimate is 70 (the rows are included), so under `continue_below` (nothing in flight) the comparison figure is 70, below 90, and it carries on, reporting `checkpoint_stale` and showing the 70 as unverified with `rows_reach_limit: false`; with 20 or more in flight it is 90 or more and asks; under `ask` it stops and asks. A test asserts that the tool itself gates nothing (AC-S10) and that the setting is read from `[spend]`, not from a tool argument. The rule is tested as a documented decision table in S2's skill fixture.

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
| OD-S11 | The tool is unbound for every caller today | Build the binding (S3), Copilot first. Chosen by the operator under the standing words. |
| OD-S12 | How the binding is made | Superseded by OD-S15: the host's own lock for the positively identified Copilot process is the default; the hook record with `host_ancestor` is a fallback only. The store's `sessions` row and cwd must agree in either case. Rejected: an environment variable (a child process can set it, and not every host passes one), a pid file keyed by the immediate parent, cwd and recency (refused in F1), a common ancestor (two siblings under one launcher share it). |
| OD-S13 | Forgery by a same-user process inside the host | Accepted and stated (§10.4.1.9), not claimed solved. |
| OD-S14 | Which source decides a limit | The host's own checkpoint plus reconciled rows; a lower bound can prove `breached: true`; `false` needs reconciliation and freshness. Chosen for capability, with no operator step. |
| OD-S15 | Binding | The host's own `inuse.<pid>.lock` for the positively identified Copilot ancestor, no hook needed; the hook record is a fallback only if the probe requires it. Lower friction than a stamp the operator must install. |
| OD-S16 | Reading `events.jsonl` | Only the last checkpoint's three fields are kept; the file holds conversation, which is never parsed or returned. A cost and a privacy exposure, accepted by the operator as a recorded trade-off under the standing words. |
| OD-S17 | Other friction of the lock binding (accepted trade-offs, 2026-12-16) | The tool depends on how Copilot names its lock files, which is undocumented: if an update changes that, the MCP tool turns off (`caller_unbound`) and the CLI still works. Missing sidecars read as `unreadable` rather than letting SQLite create them. `units` now means user-initiated premium requests and looks far smaller than the withdrawn all-rows sum (718, not 29,411). The cost was 36 h against 28 h, and is 43 h after F19–F22 (§10.8). |
| OD-S18 | How "no sidecar is created" is enforced (F19, the architect's OD-S17; renumbered because OD-S17 above already holds the friction record) | At the SQLite open (`mode=ro&readonly_shm=1`) plus a start-up self-test that turns the reader off if the build does not behave. A custom VFS and `immutable=1` were rejected: the VFS cannot intercept the `-shm` open that SQLite does through its own methods, and `immutable=1` ignores the `-wal` (9 minutes and 85 rows behind, §10.6.2). No operator step. |
| OD-S19 | What the orchestrator does with `breached: null` (the operator's own soft-limit policy, decided by the operator) | A config key, `[spend] on_unknown = "continue_below" \| "ask"`, with `continue_below_pct` (default 90), described in §10.5.3b. **This workspace's setting is `continue_below` at 90, on the operator's words of 2026-12-16: "only pause when you hit that limit and CHECK YOUR SPEND".** **For a new workspace the default is `continue_below` at 90%, the operator's decision (2026-12-16, 17:00Z): "90% rule is a good default assumption".** The operator can change it. Under it the orchestrator compares the policy estimate, `max(spent_lower, host_total + rows_after_cutoff, rows_total)` over the values available (so never below the unverified rows), plus the declared in-flight cost in the same unit, rechecks at every dispatch, and starts at most 2 dispatches, slots reserved atomically and reset only by a strictly newer live checkpoint, while `breached` is `null`; `rows_reach_limit` or 90% stops and asks. An unknown balance may already be over the limit, and this soft limit is the operator's own trade-off. The 90% line, the bound of 2 and the in-flight rule are builder wording of the red-team's bounds, not the architect's. This replaces the architect's F23 wording that every `null` means ask. |

### 10.11 Unverified

1. *Deferred with the Claude reader (§10.8):* **Claude has no premium-unit or AIC figure.** I found none in the files I read (`modelUsage` and `totalCostUSD` appear as top-level keys on some lines; I did not read their shape).
2. *Deferred with the Claude reader (§10.8):* **Claude `agentId` and `isSidechain` as worker identity.** Only the keys exist on lines in the one file I scanned. In that file `agentId` was null on the line I printed, so I did not confirm that sub-agent lines carry it, or that sub-agents are in the same file or a separate one.
3. *Deferred with the Claude reader (§10.8):* **The `cwd` on Claude lines** was seen on one file, where it was a worktree path. Whether it changes after a `cd` inside a session is untested.
4. **Copilot `created_at` format.** All rows I saw were UTC text; I did not check older rows or other Copilot versions. The schema is from one machine and one Copilot version, and the table may change.
5. **Copilot `request_multiplier` summed over all rows is not the premium-request count: withdrawn.** Over all rows the sum was 29,411 against the host's 718 in the live session. Over `initiator='user'` rows it equalled the host's `totalPremiumRequests` in 20 of 20 recent sessions on this machine (§10.2.2a, §10.5.2). Not verified: other Copilot versions, plans, models or token-based billing; and the rule was not compared with the vendor's own meter.
6. **The nine-minute immutable lag** is one observation. The mechanism (immutable ignores the WAL) is SQLite's documented behaviour, but I did not time it twice.
7. **The sandbox behaviour in §10.6.3** is from SQLite's rules, not run in a read-confined seat.
8. **Whether the daemon and the CLI share the caller's cwd** the way `host_recall` assumes (spec 108 A5) was not read.
9. **The `[spend]` key names, the MCP tool-catalog and schema files,** and `doctor.rs` are not read. The slice hours are an estimate from the size of `host_recall.rs` and are not measured.
10. **Spec 051 §6 and 132 §5.3 are consistent with this design** (the nano-AIU ledger, no cost-based lowering), but I did not check whether 149's Q1 to Q3 are built.
11. **No host-verified session stamp existed at 332e3e98 (checked in code, 2026-12-16).** `Caller.session` is a random 16-hex value minted by the MCP process (`new_session`), `cwd` is the process's own working directory, and `host_recall` uses `cwd` only. The hook path receives the host's id (`host_hooks::session_id`) and nothing joined it to the MCP link. §10.4.1 and S3 build that join. *Still unverified:* that the result works end to end on a live Copilot CLI (AC-S20), because I have not run it.
11a. **The process identity.** That the MCP server's nearest `copilot`-executable ancestor is the host process on macOS and Linux, that `(pid, start)` and the executable path are readable under the daemon's sandbox, and (for the hook fallback) that the hook is spawned within reach of the same host process, are all unprobed. S3 step (0) does this. If no ancestor is identified, the tool stays off (`caller_unbound`) and the CLI is the only surface.
11b. **That Copilot writes the `sessions` row before the first tool call**, so that the corroboration of §10.4.1.6 holds from the first call of a session. Seen: rows exist for finished sessions. Not seen: the timing for a new one.
11c. **That the hook-event session id (fallback only) is the same as `assistant_usage_events.session_id`.** The hook input's `session_id` is documented in spec 148 §4; I did not compare it with the store for one live session. AC-S20 does for the lock path.
11d. **Whether the Copilot hook export is installed on this operator's machine matters only for the fallback: it is not (checked 2026-12-16, builder, read-only).** `~/.copilot/config.json` and `~/.copilot/settings.json` have no `hooks` key; there is no `~/.copilot/hooks` folder and no `hooks/delphi.json`. The enabled Delphi plugin (`delphi@delphi`) has a `hooks/hooks.json` in the Claude Code form only (`--host claude-code`), and the workspace's `local/host-sessions` holds no Copilot markers. The default lock binding (§10.4.1.5a) needs none of this. If step (0) shows the lock unreliable and the hook fallback is built, S3 finds out whether Copilot loads the plugin's `hooks/hooks.json` and either extends it or has `delphi connect` write the export (§10.4.1.10), so the operator takes no new step either way.
12. **Sub-agent rows under the parent's `session_id`.** Seen in one store (19 sessions). I did not confirm it for every sub-agent kind, nor that a worker started as a separate Copilot process is a separate session.
13. **No sidecar is created by this reader (measured 2026-12-16, Python's SQLite 3.51, not the bundled build).** With `-wal` present and `-shm` missing, plain `mode=ro` **created `-shm`** (the preflight race of F19 would have been real). With `mode=ro&readonly_shm=1` the same case failed to open and created nothing; with both present it read correctly, changed no byte of the three files on a quiescent copy, and gave 0 errors over 40 reads against the live Copilot store while tracking its writer. Plain `mode=ro` changed the `-shm` bytes. The bundled build (`rusqlite` 0.41.1) and non-macOS platforms were not run; the start-up self-test (§10.6.2a.d2) and AC-S23 settle that, and the reader is off where they fail.
13a. **That `-wal` is never written, and that a symlink swapped in for a sidecar after the preflight is not followed for write.** I saw the `-wal` bytes unchanged on a quiescent copy. I did not read SQLite's code for whether the `-wal` of a read-only connection is opened read-write, or whether it is opened `O_NOFOLLOW`. AC-S23's symlink run checks it on the bundled build.
13b. **Checkpoint cadence and idle behaviour.** The live session's checkpoints were 30 to 40 s apart. I did not see a long model call, or an idle session, leave a checkpoint older than `checkpoint_fresh_secs`. Then `false` becomes `null` (`checkpoint_stale`) until the next checkpoint.
13c. **That the checkpoint's `timestamp` and the rows' `created_at` come from the same clock.** Both are written by the same Copilot process; I did not check that the offset is zero. The 5 s future-skew rule and the 0.5% tolerance absorb a small offset, but a larger one would fail reconciliation and give `null`, not a wrong `false`.
13d. **Rows that later gain a lower `created_at`** (a late write with an older timestamp). I saw none. If it happens, `rows_at_cutoff` can rise after a read and the next read reconciles again.
14. **The progress-handler deadline** is untested in the engine's SQLite binding.
15. **Hour estimates** are the architect's own, not measured.
16. **Lock-file behaviour** (created at start, removed at exit, reused on `/resume`) for other Copilot versions: only one version on this machine was seen, and a second lock for the same pid was never seen. Step (0) settles it.
17. **That the executable name is `copilot` in every install form.** A Node-launched or wrapper install may show `node`; then the tool stays off by §10.4.1.4.
18. **The 2.7% AIC gap's cause** (compaction, in-flight or a cost the rows omit); that `initiator='user'` is the premium-request rule for other models, plans and token-based billing; and the checkpoint cadence. Observed on 20 sessions on one machine.
19. **That bundled SQLite supports `SQLITE_OPEN_NOFOLLOW`** (3.31+), and that it creates no sidecar in `mode=ro`. Not tested on the bundled build.
20. **A second Copilot process sharing a lock**, and whether the same user's other process can plant a lock (the same-user caveat of §10.4.1.9 stands).

### 10.12 Erratum: no-create on the bundled SQLite build (APPROVED)

**Status: approved** by the operator on 2026-12-17 (PR #1283, at `e73eec9c`), in their words: "1283 and 1284 are approved." and "merge 1284, 1283, 1281, and 1280". It was proposed by the orchestrator on 2026-12-17 from the S1 builder's measurements, and recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3) after the cross-family `red-team` read (gpt-6.2-sol) cleared it in round 4. The approval covers the three availability limits named below. Where §10.6, §10.9, §10.10 or §10.11 differ from this section, this section governs.

**Measured 2026-12-17.** The S1 builder ran this on macOS, with `rusqlite` 0.41.1 and `libsqlite3-sys` 0.39.1 `bundled`, in a scratch crate outside the repository that has since been deleted. A WAL database in a private folder was opened with the production options of §10.6.1:

| Case | Production options | Plus a prototype `xOpen` shim (clears `CREATE` and `READWRITE`, sets `READONLY`) |
| :-- | :-- | :-- |
| Neither sidecar | Fails (`SQLITE_CANTOPEN`, 14), and **creates an empty `-wal`** (0644) | Fails (14); **nothing created** |
| `-wal` present, no `-shm` | Fails (14); nothing created or changed | Same |
| Both present | Reads the rows; the three files keep identical bytes, modes and mtimes | Same |
| Empty `-wal` 0600, no `-shm`, database 0644 | Fails (14); **the `-wal` mode becomes 0644** | Same: the mode still changes |
| Empty `-wal` 0600 and empty `-shm` 0600, database 0644 | Reads; **both modes become 0644** | Same: both modes still change |

**What follows from this:**
1. §10.6.1 says SQLite opens a WAL database that has no `-wal` "only by failing". On this build that is false: the open does fail, but only after it has created the `-wal`. With d2 as written, the reader is off wherever it is built.
2. SQLite changes the permission bits of a **zero-length** sidecar to the database's when they differ. It does this inside its own open path, whatever flags `xOpen` receives, and no open flag or `xOpen` shim prevents it. The `-shm` is opened by SQLite's shared-memory code, not through `xOpen`.
3. The red-team read of the bundled source (`sqlite3.c`, not run) found more paths that a flag rewrite alone does not cover:
   - a nameless temporary open (Linux `O_TMPFILE`), and `EXCLUSIVE` or `DELETEONCLOSE` requests;
   - the pager probing an existing empty `-journal`, which can re-mode it;
   - a pager `xDelete` for an empty database that has a WAL;
   - `fchown` on WAL, journal and `-shm` opens when the process is privileged.

**Options considered**
- **(a) Keep §10.6.** The reader is off and session spend is never read.
- **(b) Accept the creation** as a residual risk. This abandons the no-create promise.
- **(c) Prevent creation, deletion and temporary files at the VFS, and refuse the permission cases in the preflight.**

**(c) is chosen** under the standing words (2026-12-16): "choose the lower friction / higher capability options for any outstanding choices".

**Availability limits, approved by the operator on 2026-12-17.** Option (c) refuses three states that the approved design would have read:
- **An empty sidecar whose mode differs from the database's** (the last row of the table). Reading it means SQLite changes the host's file metadata, which §10.6 forbids. The state can arise when the database's mode is changed after its sidecars were created, as well as when another process changes a sidecar.
- **A `-journal` file beside the store.** A journal present at the preflight is refused. Any later attempt by SQLite to open one is refused too. SQLite treats an empty journal as absent and never opens it.
- **A Delphi process running as root.** The reader is off.

These are narrower than the approved design promised, and they are not parity with that design. Main has no session spend reader, so nothing is lost compared with main.

The texts below replace the ones they name.

1. **§10.6 rule 1.** The sentence that begins "With `readonly_shm=1` SQLite opens the `-shm` read-only" and ends "(measured, §10.11 item 13)." becomes:
   > With `readonly_shm=1` SQLite opens the `-shm` read-only and never creates it. The reader VFS of rule 2a.d refuses every create, delete and temporary-file open. So **no file is created or removed beside the store, and no byte of the store, its `-wal` or its `-shm` is written by this reader.** The one residual is the permission-bit change named in rule 2a.d.
2. **§10.6 rule 2a.b.** Add at the end:
   > If the effective user id is 0, the reader is off: SQLite may change a file's owner on a privileged open.
3. **§10.6 rule 2a.c.** Add after "If either is missing the answer is `unreadable` and nothing is opened.":
   > Take the database's values from rule b's `fstat`. Take each sidecar's `(dev, ino)`, size, permission bits (`mode & 0o777`), owner and group from the same no-follow stat. The answer is `unreadable`, and nothing is opened, if either sidecar has size 0 and permission bits that differ from the database's, or if a `-journal` file exists beside the store. "Nothing is opened" means no SQLite open; rule b's read-only descriptor is already open.
4. **§10.6 rule 2a.d.** Replace the rule's text up to and including "never copies the store." with:
   > **The open is enforced by a reader-only VFS, `delphi_ro`.** It is registered once per process and never made SQLite's default. It delegates to the platform's `unix` VFS, except:
   > - `xOpen` delegates only named `SQLITE_OPEN_MAIN_DB` and `SQLITE_OPEN_WAL` requests, with `SQLITE_OPEN_CREATE` and `SQLITE_OPEN_READWRITE` cleared and `SQLITE_OPEN_READONLY` set. It refuses (`SQLITE_CANTOPEN`, before delegating) every other file kind, including the main journal, as well as null names and the `EXCLUSIVE` and `DELETEONCLOSE` flags. The journal preflight of rule c remains an early refusal.
   > - `xDelete` refuses without delegating.
   >
   > The connection is opened with exactly the options of rule 1 plus `vfs=delphi_ro`. Before the query, it sets `PRAGMA temp_store=MEMORY` and `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE`, and reads both back. `readonly_shm=1` guards the `-shm`, which SQLite opens outside `xOpen`. If the VFS cannot be registered, or a setting does not read back, the reader is off (rule d2).
   >
   > **Answers:**
   > - An absent required sidecar, including one lost after the preflight, or a permission-case refusal, returns `unreadable` with all figures null.
   > - An observed identity, type, owner, group or mode trust failure returns `store_untrusted` with all figures null.
   > - These hold through the query and the recheck, even when the connection was created.
   > - No alternate open is attempted, and the reader never copies the store.
   >
   > **Residual, accepted:** The size and mode preflight is a point-in-time refusal, not a guard. At SQLite's open, a zero-length sidecar may take the database's permission bits if they differ at that moment. A change to size alone, to permissions alone, or to the file at the path can be enough. The recheck discards the figures when it observes a difference. It does not prevent or undo the change, and it can miss one that restores the recorded mode. This exception does not cover rollback journals or ownership changes: those are prevented by rule c's `-journal` refusal and rule b's root check.

   The rest of rule d stays as written, from "All queries run inside one read transaction" on.
5. **§10.6 rule 2a.d2.**
   - The self-test runs through `delphi_ro` with the production options and the production query, in every case.
   - Its cases are those of AC-S25 that can run without a host. Any case that differs turns the reader off.
6. **§10.6 rule 2a.e.**
   - Recheck identity, file type, owner, group and permission bits.
   - A missing required sidecar is `unreadable`, and an observed trust mismatch is `store_untrusted`.
   - Size is used for the preflight permission predicate only. A change of size alone does not invalidate a successful snapshot.
7. **§10.6 rule 3a.** Add:
   > Not needing write access is not the guarantee. Where write access exists, the reader still cannot use it: `delphi_ro` neither creates nor deletes files, and it opens none for writing.
8. **§10.6 rule 3d.** "Any failure is `store_untrusted`." becomes "Failures map to answers as in rule 2a.d."
9. **§10.10 OD-S18.** The answer becomes:
   > The reader-only VFS `delphi_ro` opens only the database and its WAL, read-only, and refuses creation, deletion and every other file kind. `readonly_shm=1` covers the `-shm`. A preflight refusal handles the permission case and an existing `-journal`, the reader is off as root, temporary storage is in memory, there is no checkpoint on close, and a start-up self-test turns the reader off if the build does not behave. `immutable=1` stays rejected (it ignores the `-wal`, §10.6.2). The earlier rejection of a VFS assumed the VFS had to intercept the `-shm`; it does not, because `readonly_shm=1` covers the `-shm`. No operator step.
10. **§10.9 gains AC-S25 (the bundled build):**
    > - **Removal cases.** Exercise the production SQLite open **and query** with AC-S23's post-preflight hook for each of the three removal cases. Verify `unreadable`, every figure null, and no create, delete or change attributable to the reader through connection close.
    > - **Both sidecars present.** Read a sentinel row that is committed only in the WAL.
    > - **Permission cases.** In separate preflight fixtures, keep both sidecars present and vary an empty, mismatched-mode `-wal` and `-shm` independently. Assert no SQLite open, and unchanged inode, size, bytes, mode, mtime and ctime.
    > - **Journal and temp.** Exercise an existing empty `-journal`, which must be refused, and a production query forced to need temporary storage, which must stay in memory. Then, with the post-preflight hook, add a `-journal` **after** the preflight, in two runs:
    >   - **An empty journal with a mismatched mode:** the read may return figures, but the journal is never opened and its metadata is unchanged.
    >   - **A non-empty journal:** the pager reaches the refused `SQLITE_OPEN_MAIN_JOURNAL` open, no figures are returned, and the journal's bytes and metadata are unchanged.
    > - **Live writer.** A separate process appends to the WAL during the read. The reader still returns its snapshot.
    > - **File operations.** On supported bundled targets, observe file operations as well as final state: a directory listing cannot catch an unnamed or create-then-unlink temporary file.
11. **§10.11 item 19, and the clause of item 13 that begins "The bundled build (`rusqlite` 0.41.1) and non-macOS platforms were not run",** are replaced by:
    > On bundled macOS, with the WAL present and the SHM absent, `mode=ro&readonly_shm=1` failed without creating a file. With neither present, those options created an empty WAL before failing, and the prototype shim prevented that creation. The table does not verify bundled runtime `NOFOLLOW` behaviour, non-macOS behaviour, or the result with a live writer.
12. **Slice S1** gains about 2 hours: the VFS, its registration and settings, and the AC-S25 fixtures. The v1 total becomes 46 hours, or 48 with the hook fallback.
