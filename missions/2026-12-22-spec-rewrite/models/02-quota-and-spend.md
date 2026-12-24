---
id: rewrite-quota-and-spend
title: "Quota meters and session spend"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, models]
---

# Quota meters and session spend

This chapter covers three kinds of measurement:

- **Quota meters** say how much of a vendor plan is left, for each *carrier* (a vendor service Delphi reaches models through: Claude, agy, Codex, Copilot). They help the operator, and when switched on they help Delphi choose between seats.
- **Session spend** says what one *host session* (a session of a coding tool such as Copilot CLI) has used so far. The orchestrator compares it with a limit the operator has set.
- **Usage monitoring** says how many tokens running agents have used, and which tools they call.

The operator sees these readings in `delphi quota`, `delphi spend`, `delphi tools` and `delphi doctor`. A host's orchestrator reads spend with the `session_spend` tool. All three are readings. None grants permission or stops work by itself.

The session spend design is approved for Copilot CLI only. Only the first part of the spending reader is built, no command or tool is connected to it yet, and the check on a live Copilot session has not been run. "v1" below means that first version.

How models are ranked and how failover works is in "Choosing a model, and failing over". The standing consent for seats from other families, and its cap, is in "Panels and seats from other families".

## 1. A reading is never a permission

**QUOTA-1.** A meter can lower a seat's preference. It cannot raise anything: no authority, trust, taint, tool level or budget cap changes because of a meter. [149/0#2, 149/5#6]

**QUOTA-2.** An approximate or stale reading is never shown as exact. The display says `about`, and gives the age. [149/5#6]

**QUOTA-3.** Session spend follows the same rule. It is information only: the tool does not pause, refuse, throttle, grant or change any worker, seat, tool level or budget cap. [149/10.1#2, 149/10.5#15, 149/10.10#8]

## 2. Quota meters

### 2.1 Where each meter comes from

**QUOTA-4.** Delphi reads each vendor's own meter. It does not infer headroom from its own spend when a reader exists, because its own count cannot see usage outside Delphi, such as the operator's own Claude and Codex sessions. Counting Delphi's own spend (`harness.cost` events) against a ceiling the operator types is the fallback for a carrier with no reader, and for Copilot's lagging count. [149/1.1#3, 149/1.1#4, 149/1.1#6]

**QUOTA-5.** The sources are below. None of them starts a model call to read a meter. [149/2#2, 149/2#3, 149/2#4, 149/2#5, 149/2#6, 149/7#12]

| Carrier | How it is read | What it returns | Credential |
| :-- | :-- | :-- | :-- |
| Codex | `codex app-server`, JSON-RPC `initialize`, `initialized`, `account/rateLimits/read` | `rateLimits.primary {usedPercent, windowDurationMins, resetsAt}`, `secondary`, `planType`, `rateLimitReachedType`, `credits` | none held by Delphi |
| Copilot | `gh api /copilot_internal/user`, only with `quota_source = "gh"` | `quota_snapshots.{chat, completions, premium_interactions}` (`entitlement`, `remaining`, `percent_remaining`, `unlimited`, `overage_permitted`), `quota_reset_date_utc` | the operator's `gh` login |
| agy | `agy usage`, tab-separated `<group>\t<window>\t<pct>\t<reset>` | groups `Gemini Models` and `Claude and GPT models`, each with `Weekly Limit Remaining` and `Five Hour Limit Remaining`: percent remaining, and the reset as UTC ISO time (empty when the window is full) | none |
| Claude, opt-in | `GET https://api.anthropic.com/api/oauth/usage` with `Authorization: Bearer <claude.ai access token>` and `anthropic-beta: oauth-2025-04-20` | `five_hour`, `seven_day` (and `seven_day_opus`, `seven_day_sonnet` when set): `utilization` 0 to 100, `utilization_precise`, `resets_at` ISO-8601 UTC; `limits[]` (`kind`, `percent`, `severity`, `resets_at`); `extra_usage {is_enabled, monthly_limit, used_credits, disabled_reason}` | Claude's own login token |
| Claude, without the opt-in | the `rate_limit_event` in the output of a run Delphi already makes | `utilization` 0 to 1, `resetsAt` in epoch seconds, `unifiedWindows.five_hour` and `seven_day` | none |

**QUOTA-6.** Codex and Copilot keep their existing readers. Their results are converted to the common shape in QUOTA-14. Codex's percentage is of a total the vendor does not disclose, and Copilot's count lags the server. [149/4#9, 149/2#10]

**QUOTA-7.** agy is always read when an `agy` endpoint is configured, by `delphi doctor` and by the cache, because reading it needs no credential and no model call. A line that does not parse is skipped. A parse failure raises no error, and the unparsed text is never stored. [149/4#2]

**QUOTA-8.** The Claude OAuth reader is off unless the operator sets `[harness.claude] quota_source = "oauth"`. It may never default to on, because it reads another tool's login token. It is an exception the operator grants, scoped to this one read, to the rule that Delphi holds no other tool's credential; `quota_source = "gh"` is the same kind of exception. That rule is in "Access, credentials and the tool bridge". [149/4#3, 149/4#7, 149/8#6]

**QUOTA-9.** The Claude OAuth reader takes the token from the operating system's credential store: the macOS Keychain item `Claude Code-credentials`, or `~/.claude/.credentials.json` on Linux. It holds the token in memory for one request and sends it only to `api.anthropic.com` over TLS. The token is never logged, stored or cached. It is never put in an event, handoff, prompt, argument or environment variable, and never passed to another process. [149/4#4]

**QUOTA-10.** The reader never refreshes or rewrites the token and never writes the credential store. A 401 or an expired token reads as unknown, and the doctor line tells the operator to open Claude once. [149/4#5]

**QUOTA-11.** The reader makes one request per refresh, and none while the cache is fresh. After a 429 it waits for the `Retry-After` time, or 10 minutes. The reason: third parties report 429s when this endpoint is polled hard. [149/4#6, 149/2#9]

**QUOTA-12.** The Claude OAuth endpoint is undocumented and is treated so. An unknown field is ignored, a changed shape reads as unknown, and the line says "unofficial endpoint". [149/4#7, 149/2#9]

**QUOTA-13.** Without the opt-in, Claude still has a meter that costs nothing extra. Every Claude run Delphi makes emits `rate_limit_event`. The parser records it in the cache, scaled 0 to 1, and it is labelled `from last run`, since it is as old as that run. Like every other reading, it stops guiding model choice after 10 minutes (QUOTA-20): one age limit for every reading is simple, and the operator can opt in to a direct reading (decided, not built). Delphi does not start a run to get one, because that would cost a model call. Claude's statusline `rate_limits` cannot be used instead: it is not available headless. [149/4#8, 149/2#8, review:g4-c06]

### 2.2 One shape for all carriers

**QUOTA-14.** A reading is a *meter* with one or more *windows*. A window is a period or pool with a limit. [149/3#2, 149/3#3, 149/1#3]

```text
Meter   { carrier, plan?, read_at, windows: [Window], overage: Overage? }
Window  { name (session|five_hour|weekly|monthly|pool), scope (a model group or "all"), used_fraction 0..1?, resets_at?, reached?: text }
Overage { enabled, ok_to_spend }
```

**QUOTA-15.** A window with no fraction is **unknown**: never empty and never full. A meter that could not be read is `None`, and the seat stays eligible. [149/3#4]

**QUOTA-16.** `scope` is the vendor's own grouping, not a list of models. agy has its two groups. Claude has `all`, plus `opus` and `sonnet` when the vendor names them. Codex and Copilot have `all`. A model maps to a group through its family in `model_families.toml`. A model with no mapped group takes only the carrier's `all` windows. [149/3#5]

**QUOTA-17.** The *tightest* window for a model is the one with the highest used fraction. *Headroom* is 1 minus that fraction, and `resets_at` is that window's. The tightest window decides; the display shows all windows. [149/3#6, 149/8#7]

**QUOTA-18.** Vendor plan labels are shown and never branched on. They are vendor text. [149/3#7, 149/2#10]

### 2.3 The cache and its refresh

**QUOTA-19.** `local/quota.json` holds the last meter and its `read_at` for each endpoint. It is derived data: never config, and never ratified. It holds no credential, account id or email. [149/4#10, 149/1#5]

**QUOTA-20.** A meter older than `[quota] max_age_secs` (default 600) is *stale*. It is shown with its age and is not used by routing. [149/4#10]

**QUOTA-21.** The daemon refreshes a due meter at most once per `max_age_secs` per carrier, and only for carriers with a configured endpoint. A meter is never read once per call. `delphi quota --refresh` refreshes on demand. The default interval is 600 seconds because the endpoints are unofficial and some limit hard polling. [149/4#11, 149/1#5, 149/8#3]

### 2.4 Where the operator sees it

**QUOTA-22.** These surfaces are all read-only. [149/4#12]

| Surface | Shows |
| :-- | :-- |
| `delphi quota` | each carrier's windows: used, reset, age, source |
| `delphi doctor` | seat-quota lines for all four carriers, from the cache when it is fresh |
| `council_frame` and `capabilities` | the headroom beside each seat |

**QUOTA-23.** Headroom has its own column. Copilot's multiplier stays a cost input and is not mixed with it. [149/5#7]

**QUOTA-24.** Meters do not forecast when a window will run out; only the vendors' numbers and reset times are used. They do not control billing or spend, or buy credits: Claude's `extra_usage` is shown, never acted on. Quotas for API-key endpoints are not covered here, because those have their own headers and are handled in "Choosing a model, and failing over". [149/9#2, 149/9#3, 149/9#4]

## 3. Quota as a routing input

**QUOTA-25.** `[quota] routing` is `"off"`, `"advise"` or `"avoid"`. The remaining quota is always shown beside each seat; the setting changes only the order. The default is `"off"`, and with it carrier choice and failover order do not change. [review:g4-f10] `avoid` does not default to on until the readers have run on the operator's machines for a release. [149/5#2, 149/1#6, 149/8#5]

**QUOTA-26.** `advise` uses headroom to break ties. Among endpoints that already satisfy the family, tier and caps, the one with more headroom and a fresh meter goes first. A stale or unknown meter sorts as neutral. [149/5#3]

**QUOTA-27.** `avoid` does what `advise` does, and also holds back a nearly spent seat. A seat is held back when its tightest window is over `[quota] avoid_above` (default 0.90) or its meter says `reached`. It is then not proposed while another allowed endpoint of the same family and tier has headroom. When none has, the seat is proposed anyway, and the note says its window is nearly spent and when it resets. [149/5#4, 149/8#4]

**QUOTA-28.** `avoid` never swaps family or tier and never starts a seat on its own. It never overrides `[seats] max_foreign_seats`, the token caps or the operator's confirmation. [149/5#4, 149/1#6]

**QUOTA-29.** Only under `avoid`, a fresh meter that says `reached` rests that account until the window's `resets_at`. A stale reading is ignored. Paid overage that the operator has already allowed prevents the rest, but Delphi never buys or switches it on. A seat with no alternative is still offered, with a note. The classifier that reads a vendor's exhaustion text stays the authority when it fires first. [149/5#5, 149/1.1#6, review:g4-c05]

## 4. Session spend: the reading

*Session spend* is what one host session has used, read from the host's own local store. It is the number a limit in the operator's words is compared with. [149/10.1#2]

**QUOTA-30.** Spend is read from the host's local store, not from the cloud session-usage view. The cloud view lags by an hour or more, and a figure from it once paused eight workers for a limit that had not been reached. The reader never falls back to the cloud view silently. [149/10.1#2, 149/10.1.1#5, 149/10.3#13]

**QUOTA-31.** The host is not asked to report its spend through a hook or statusline. That would need a setup step and a turn to run it, and it would miss the calls between hooks. [149/10.1.1#3, 149/10.1.1#4, 149/10.1.1#6]

### 4.1 Surfaces

**QUOTA-32.** The MCP tool `session_spend` returns the reading of QUOTA-37. Its one input is optional: a session id, used only as QUOTA-135 says. It is read-only, needs no write scope, and is listed with the read-only annotation in the tool catalog and in the orchestrator's skill index. It is on only once the session binding of section 5 is merged; until then the CLI is the only surface. (approved) [149/10.7#2, 149/10.8#8, 149/10.10#13]

**QUOTA-33.** The command is `delphi spend --session <id> --host copilot [--simulate-limit-aic N] [--simulate-limit-units N] [--json]`. `--session` and `--host copilot` are required. It prints a table with units, AI credits and tokens side by side, `as_of` and the lag in the first line, and the worker and model tables below. (approved) [149/10.7#3]

**QUOTA-34.** `delphi doctor` gains one line per host: whether the spending store can be read, and when its file last changed. It does not show the newest event of any session, because the doctor belongs to no session and only one bound session may be read. (decided, not built) [149/10.7#4, review:g4-c07]

**QUOTA-35.** The tool and the command share one function, in `crates/delphi-engine` (`spend.rs`), so that they cannot differ. [149/10.7#5]

**QUOTA-36.** v1 reads GitHub Copilot CLI only. Every host without a reader, Claude included, gets `unsupported_host` with null figures, its name when known (`host: "unknown"` otherwise), and a note naming the hosts that have a reader. No figure is an accepted trade-off. `missing` is not used here, because it means that a supported store was not found. (decided, not built) A new host is one more `SpendReader` (`identify`, `read`, `lag`) with its own fixture test, and the tool's description states this rule. [149/10.3#1, 149/10.3#12, 149/10.3#13, 149/10.10#10, review:g4-c08]

### 4.2 The shape of the answer

**QUOTA-37.** The answer has this shape. [149/10.2#2, review:g4-f09, review:g4-c04]

```text
SessionSpend {
  host: "copilot" | the name of a host without a reader, when known | "unknown",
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
  units:  Unit | null,   // premium-request units
  aic:    Unit | null,   // AI credits
  tokens: { input, output, cache_read, cache_write, reasoning } | null,
  by_worker: [ { worker, units, aic, tokens, calls, incomplete_rows: { units, aic }, initiators } ],
  by_model:  [ { model, units, aic, tokens, calls, incomplete_rows: { units, aic }, initiators } ],
  limits: [ Limit ]?, headroom?, breached?   // section 6
  note?: text
}

Unit {
  rows_total,           // all valid rows at the snapshot; null if a needed value is NULL
  rows_readable,        // the sum of the rows that can be read; a separate figure, never called the total
  rows_at_cutoff,       // rows whose created_at <= cutoff (compared as parsed instants)
  rows_after_cutoff,    // rows_total - rows_at_cutoff: calls the checkpoint may not cover
  host_total,           // the checkpoint's figure at cutoff; null without a valid checkpoint
  reconciled,           // rows_at_cutoff against host_total
  unattributed,         // max(0, host_total - rows_at_cutoff), shown, never hidden
  lower_bound: { value, as_of, source: "host_total" } | null,
  estimate:    { value, as_of, covers_rows_to } | null,
  incomplete_rows,      // one count, of this unit's own incomplete rows
  invalid_time_rows
}
```

Two kinds of evidence feed it. *Rows* are the host's per-call records. The *checkpoint* is the host's own running total, written to its log from time to time. The *cutoff* is the checkpoint's time.

**QUOTA-38.** No currency amount is ever reported. [149/10.2#9]

**QUOTA-39.** `by_worker` uses the host's own ids: Copilot's `agent_id`, with NULL labelled `main`. The tool never renames a worker. Mapping a worker to a role is the caller's job. [149/10.2#10]

**QUOTA-40.** The breakdown covers workers inside the caller's session. Copilot writes a sub-agent's calls under the parent's `session_id` with an `agent_id`, so `by_worker` groups the bound session's own rows and does not use directory membership. A worker that runs as its own host session is not visible to the MCP tool; the operator reads it with `delphi spend --session`. [149/10.4#4, 149/10.10#6, 149/10.10#9]

### 4.3 The Copilot source

**QUOTA-41.** The rows are in the table `assistant_usage_events` of `session-store.db`, in the `COPILOT_HOME` folder stamped in the daemon's host context, or `~/.copilot` when there is none. The checkpoint is in the session's `events.jsonl`. One row is one call. The lag is the seconds until the host writes the row. [149/10.3#2, 149/10.3#3, 149/10.3#10, 149/10.3#11, 149/10.9#21]

**QUOTA-42.** The reader selects only these columns, by name, filtered by the bound `session_id`: `agent_id`, `initiator`, `model`, `request_multiplier`, `total_nano_aiu`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `created_at`. There is no `SELECT *`. `token_details_json`, `parent_tool_call_id`, `api_endpoint`, `event_id` and every other column stay unread. [149/10.2#11, 149/10.3#6, 149/10.3#7, 149/10.3#8]

**QUOTA-43.** Before the read, `PRAGMA table_info` must show every required column with the expected affinity. A missing column or a different affinity gives `unsupported_schema` and no figures. Extra columns are allowed and never selected, so that a new Copilot version does not break the read. [149/10.2#11]

| Table | Required columns |
| :-- | :-- |
| `assistant_usage_events` | `session_id`, `agent_id`, `initiator`, `model`, `created_at` (TEXT); `request_multiplier` (REAL or NUMERIC); `total_nano_aiu` and the five token columns (INTEGER) |
| `sessions` | `id`, `cwd` (TEXT) |

**QUOTA-44.** The supported schema is recorded in code as one version string, with the Copilot version it was verified on. [149/10.2#11]

**QUOTA-45.** One other statement is allowed: `SELECT 1 FROM sessions WHERE id = ?1 AND cwd = ?2`, with both values bound, in the same read transaction and snapshot as the usage query. It confirms the binding (QUOTA-67). No other column of `sessions` is selected, and no other statement reads that table. [149/10.2#11]

### 4.4 Freshness and time

**QUOTA-46.** The freshness of the rows is one of these values. [149/10.2#3]

| Value | Meaning |
| :-- | :-- |
| `live` | `lag_secs` is at most `[spend] live_secs` (default 120) |
| `lagging` | above that, up to `[spend] stale_secs` (default 900) |
| `stale` | above `stale_secs` |
| `missing` | no store, or no row for the session |
| `unreadable` | the store exists but could not be opened or parsed |

**QUOTA-47.** Old figures are shown with their age and marked `stale`; they are not blanked, because the limit rules need them. A missing or unreadable source is never reported as zero: its numbers are `null`, `freshness` says why, and `note` names what was tried. One bad or empty row never blanks the other figures. An open session with no new calls looks old, so its note says "no call since as_of" and does not call the source broken. (decided, not built) [149/10.2#3, review:g4-c04]

**QUOTA-48.** `read_at` is taken once, before the snapshot. `as_of` is the newest valid `created_at` of the bound session's rows, parsed as UTC from either stored form: `YYYY-MM-DD HH:MM:SS`, or ISO-8601 with `T`, fraction and `Z`. A value that does not parse, or is later than `read_at` plus 5 s, is not valid. It is never clamped. Its row is counted in `invalid_time_rows`, and the other rows keep their figures. When no row has a valid time, the answer is `invalid_time` with null figures. (decided, not built) [149/10.2#3, 149/10.3#9, review:g4-c04]

**QUOTA-49.** Each kind of evidence has its own `as_of` and its own freshness. The checkpoint is `live` when its lag is at most `[spend] checkpoint_fresh_secs` (default 300) and `stale` above that. A fresh row never makes an old checkpoint fresh, and no figure is labelled with the other evidence's time. [149/10.2#7]

**QUOTA-50.** Every figure is shown with the time of the evidence it comes from: rows as of `<evidence.rows.as_of>` (UTC), the host's total as of `<cutoff>`, read at `<read_at>`. A figure built from both never gets one single "as of". [149/10.2#8]

**QUOTA-51.** The answer is labelled `recorded spend`, never `authoritative`. It is what the host has written to its store and log. It is not a meter, a bill or a total of what the account owes. Calls in flight, and calls after the evidence, are not in it. File permissions limit who can read the store; they do not show that its content is the host's real meter. [149/10.2#8, 149/10.6#4]

### 4.5 Two units, reconciled apart

**QUOTA-52.** The two units are *premium-request units* (`units`) and *AI credits* (`aic`). Each is reconciled alone against the host's own total and never converted into the other. A complete unit is shown beside an incomplete one, and one may be `null` without affecting the other. [149/10.2#4, 149/10.2#7]

| Unit | From the rows | From the checkpoint |
| :-- | :-- | :-- |
| `units` | sum of `request_multiplier` over rows with `initiator = 'user'` only | `totalPremiumRequests` |
| `aic` | sum of `total_nano_aiu` / 1e9 over every row | `totalNanoAiu` / 1e9 |

[149/10.2#2, 149/10.2#4, 149/10.3#5]

**QUOTA-53.** Rows from `agent`, `sub-agent` and `compaction` carry a multiplier but are not premium requests. They are listed in the `initiators` field of each group of `by_worker` and `by_model`, and never added to `units`. Summing the multiplier over all rows is wrong: in one live session it gave 29,411 against the host's 718. [149/10.2#4, 149/10.5#14, 149/10.11#6, 149/10.10#19]

**QUOTA-54.** A NULL is not a zero, and it blanks only the total it belongs to. A user row with a NULL multiplier makes the total of `units` `null`. A NULL cost in any row makes the total of `aic` `null` for that group. The sum of the readable rows is given beside it as a separate, labelled figure (`rows_readable`), and the limit rules of section 6 use it where `rows_total` is `null`. Each unit has one count of its incomplete rows; each group has separate counts for units and for credits. (decided, not built) [149/10.2#4, review:g4-c04, review:g4-f09]

**QUOTA-55.** From `events.jsonl` the reader takes the **last** `session.usage_checkpoint` and keeps only its top-level `timestamp`, `totalNanoAiu` and `totalPremiumRequests`. Every other field and line is discarded in memory and never returned, logged or stored, because the file holds conversation. Reading this file is a cost and a privacy exposure that the operator has accepted. [149/10.2#4, 149/10.10#18]

**QUOTA-56.** The file is read from its end, in blocks, up to `[spend] checkpoint_scan_bytes` (default 8 MiB). Lines are matched by their `type` only. The same trust checks and deadline apply as for the store (section 7). [149/10.2#4]

**QUOTA-57.** `host_total` is `null`, never `0`, when there is no checkpoint within the scan cap, when the file is unreadable or oversize, or when it is not in the bound session's own folder. A checkpoint time that does not parse, or is later than `read_at` plus 5 s, drops the checkpoint but not the rows, with the reason `checkpoint_invalid_time`. [149/10.2#4]

**QUOTA-58.** Both units are reconciled at one cutoff. Rows are split at it as parsed instants, never as strings, because the two stored time forms do not sort together as text. The query compares `julianday(created_at)` with `julianday(<cutoff>)` inside the same snapshot. A row whose `created_at` does not parse is counted in `invalid_time_rows` and is on neither side. [149/10.2#4]

**QUOTA-59.** A unit is `reconciled` when all its conditions hold at the cutoff. [149/10.2#5, 149/10.2#6]

| Unit | Match with the host's total | Also required |
| :-- | :-- | :-- |
| `units` | equal to `totalPremiumRequests` within 0.01 | `invalid_time_rows = 0`, and no NULL multiplier among the user rows |
| `aic` | equal to `totalNanoAiu / 1e9`, or at most 0.5% below it | `invalid_time_rows = 0`, and no NULL cost among the rows |

An `aic` row sum above the host's own total is an anomaly and is not reconciled.

**QUOTA-60.** The gap between rows and the host's total is shown as `unattributed`, and as its own labelled line in `by_worker` and `by_model`. Those tables otherwise keep the rows' own figures. [149/10.2#7]

**QUOTA-61.** Two figures are given for each unit, never one. Neither is a bill, and neither is converted into the other unit. [149/10.2#7]

- **`lower_bound`** is what the spend is *at least*. It is the verified checkpoint total only, with `as_of = cutoff` and `source: "host_total"`, or `null` without a valid checkpoint. Rows are never added to it. Rows after the cutoff are not verified until a later checkpoint covers them, and a row sum with no checkpoint is not verified at all.
- **`estimate`** is what the spend is *about*. It is `host_total + rows_after_cutoff`, with `as_of = cutoff` and `covers_rows_to` the newest valid row. It exists only when the unit is reconciled and the checkpoint is `live`. It may count a row twice and so overstate, which is the safe direction when it is used to say a limit is not breached.

### 4.6 Errors

**QUOTA-62.** A failure is one of these typed errors, each with a fixed message: `caller_unbound`, `private_session`, `session_missing`, `store_missing`, `store_untrusted`, `unsupported_schema`, `unreadable`, `deadline`, `invalid_time`, `unsupported_host`. No error carries a path, an SQLite message, a row value or operating system error text. [149/10.2#12]

**QUOTA-63.** One struct, `SpendView`, with a field allowlist, is the only thing the CLI, the MCP tool, the doctor line, the `host.spend_read` event and the logs serialise. The bound session's own `session_id` is in it on a successful answer only, so that the caller can see which session it is reading. The id appears in no error, refusal or list, and another session's id is never emitted. [149/10.2#12, 149/10.4.1#9]

## 5. Session spend: whose session is read

**QUOTA-64.** The MCP tool reads the caller's own session. It reads the one session the daemon has stamped for the verified caller. The matching picks the right session and keeps an agent from choosing another one while a match exists. No argument names a host or a path. A caller with no verified stamp gets `caller_unbound` and no figures, unless it names its session as QUOTA-135 allows. Nothing falls back to the working directory, to recency or to a guess. [149/10.4#2, 149/10.4#3, 149/10.10#3]

**QUOTA-65.** The *host session stamp* is the host's own session id for the process that is calling the tool. The MCP process sets it on its link, and it reaches the daemon as `Caller.host_session`, beside `session`, `tool` and `cwd`. It is not the 16-hex `session` the MCP process makes up (`new_session`), which is never used to read a store. The model cannot supply it: it is never read from a prompt, a tool argument, a tool result or a file the model is asked to write. [149/10.4.1#2, 149/10.11#12]

**QUOTA-66.** Binding first identifies the host process. The MCP process takes the nearest ancestor, within 6 levels, whose executable is positively identified as Copilot CLI: the basename of the executable path from the operating system is `copilot`. The name a process gives itself in its arguments does not count. The ancestor is recorded as `(pid, start)`. If none is identified, or `(pid, start)` cannot be read, the answer is `caller_unbound`, and only a declared session can be read (QUOTA-135). A shared launcher, shell or terminal is never an identity, because two sessions under one launcher share it. [149/10.4.1#5, 149/10.10#14]

**QUOTA-67.** The session id then comes from the host's own lock file, and the store must confirm it. [149/10.4.1#3, 149/10.4.1#6, 149/10.4.1#7, 149/10.10#17]

- The id is the name of the folder `<COPILOT_HOME or ~/.copilot>/session-state/<id>/` that contains `inuse.<pid>.lock` for the host process's pid.
- The lock must be a regular file, not a symlink, owned by the user. Its content must parse as exactly that pid, and its mtime must not be earlier than the process start. An older lock is ignored, because the pid was reused.
- The id must be accepted by `host_hooks::session_id` (`[A-Za-z0-9_-]{1,64}`).
- The `sessions` row with that exact `id` must exist, and its `cwd` must equal the MCP process's canonical working directory (QUOTA-45). A failure is `caller_unbound`. So a stamp can select only a session that Copilot itself recorded for this folder.

**QUOTA-68.** Exactly one folder may qualify. None, or more than one (for example after a resume that left two locks), is `caller_unbound`. The newest is never guessed. [149/10.4.1#6, 149/10.4.1#8]

**QUOTA-69.** The operator has nothing to install or set up. When binding fails, the fixed message is `no host session binding: this process is not a recognised Copilot CLI session`, and `delphi spend --session` works without a binding. [149/10.4.1#11]

**QUOTA-70.** These are not used to bind: an environment variable (a child process can set it, and not every host passes one), a pid file keyed by the immediate parent, the working directory with recency, and a common ancestor. [149/10.10#14]

**QUOTA-71.** Binding does not stop forgery, and Delphi does not claim it does. A process of the same user inside the host's process tree, such as a model's shell tool, can plant a lock or a record with another id. The checks limit what that can select: a session Copilot recorded for this same folder, metadata-only figures, and a session not marked private. A mismatched binding gives `caller_unbound`, and never another session's figures. [149/10.4.1#10, 149/10.10#15]

**QUOTA-72.** Before any read by the tool or by an agent, the private-read mark of the session is checked, whether the session is bound or declared. A live mark, or a mark that cannot be read, returns `private_session` and no figures, so that private sessions stay out of what a model is told. The mark is defined in "Private, internal and confidential". [149/10.4#5, 149/10.6#6, 149/10.4.1#9]

**QUOTA-73.** The operator runs `delphi spend --session <id> --host copilot` in a terminal. It reads exactly that id. The command the operator types works on every session, private ones too, because it prints only counts and model names; an agent that runs it is refused a private session (QUOTA-72). (decided, not built) The error and output rules (QUOTA-62, QUOTA-63) apply. It never lists candidates or other sessions, and never resolves the id by recency or working directory. An unknown id returns `session_missing`. [149/10.4#6, review:g4-d13]

**QUOTA-135.** When Delphi cannot match the coding tool's session, the tool may name it. The figure is then labelled `declared`. A declared session is never a stamp, a private one is refused, and a declared figure never counts as a confirmed reading for section 6. The label keeps the record honest. The price is that an agent could name the wrong session, but it would see only counts. (decided, not built) [review:g4-d13]

**QUOTA-74.** v1 has none of these: resolution by working directory and recency, `ambiguous_session`, `candidates`, `include_children`, or any listing across sessions or of history. [149/10.4#7, 149/10.10#6]

### 5.1 Fallback: a record written by a hook

**QUOTA-75.** A hook record is built only if a probe on a live Copilot shows that the lock is unreliable. Its result is recorded before the rest of the binding is built. The probe covers the ancestor of the MCP server and of a hook, how the lock behaves on start, resume and exit, and whether a sibling process ever shares a lock. (approved, conditional) [149/10.4.1#6, 149/10.8#5, 149/10.8#7]

**QUOTA-76.** In the fallback, Copilot's `sessionStart` and `userPromptSubmitted` events, which already run `delphi mcp --hook … --host copilot` and receive the host's `session_id` on stdin, write `stamp-copilot-<session_id>.json`: `{ host, session_id, written_ms, cwd (canonical), host_ancestor: {pid, start} }`. The hook finds `host_ancestor` by the rule of QUOTA-66. A record qualifies only if its `host_ancestor` equals the MCP process's `(pid, start)` exactly, however recent it is. [149/10.4.1#3, 149/10.4.1#4, 149/10.4.1#6]

**QUOTA-77.** The record is written atomically through `write_private`, mode 0600, in the 0700 folder `local/host-sessions`, never through a symlink. The folder keeps at most 64 stamp files, the newest by `written_ms`. A record older than `[spend] stamp_ttl_secs` (default 86,400) is ignored. It holds ids, times and a path the workspace already knows: no prompt and no text. A hook that cannot identify a host process writes nothing. A stamp failure never changes the hook's output or its 2 s deadline. [149/10.4.1#4]

**QUOTA-78.** The fallback adds no operator step. If Copilot loads the enabled plugin's `hooks/hooks.json`, the two entries are added there with `--host copilot`. If not, `delphi connect` or `connect --update` for Copilot writes the hook export. [149/10.4.1#11]

## 6. Limits on spend

### 6.1 Setting a limit

**QUOTA-79.** The `[spend]` table holds `limit_aic` and `limit_units`, either or both, and `limit_words` with the operator's words, verbatim, for each. A limit has the shape `Limit { unit: "aic" | "units", value: number, words: text, set_at, set_by }`. The tool never rewrites, rounds or infers a limit, and never converts one unit into the other. (approved) [149/10.5#2, 149/10.10#5]

**QUOTA-80.** A limit is an ordinary live setting: the operator, or the orchestrator quoting the operator's words, may write it without a ratify step, because a limit only informs. Both limits stay in the workspace, so a later session reads them without being told again. A new limit replaces its unit's value, and the old one is recorded in the change log. [149/10.5#22, review:g4-c09]

**QUOTA-136.** A limit applies to each session by itself, and every place that shows it says `this session only`. It is also shown in tokens or as a share of the plan where those figures exist. The spending figure covers one session, and a limit must not promise more than it checks: several sessions together can pass it, so it is not a monthly budget. (decided, not built) [review:g4-d12]

**QUOTA-81.** Only a limit in `[spend]`, set through the authorised config path, counts. The MCP tool takes no limit argument. The CLI may take `--simulate-limit-aic` and `--simulate-limit-units`. Those answers carry `simulated: true`, appear in a separate `simulated[]` list, and are never in `limits[]`, `headroom` or `breached`. That setting a real limit takes one more step than a one-call argument is an accepted trade-off. [149/10.5#2, 149/10.5#15, 149/10.10#12]

### 6.2 Is the limit breached

**QUOTA-82.** Each configured limit returns `{unit, value, spent_lower, spent_estimate, headroom, breached, breached_as_of, breached_unknown_reason, rows_reach_limit, words}`. [149/10.5#3]

**QUOTA-83.** `breached` has three values. `breached_as_of` is the cutoff. [149/10.5#4, 149/10.5#5, 149/10.5#6, 149/10.10#16]

| Value | When |
| :-- | :-- |
| `true` | only when `lower_bound.value ≥ value`. A `stale` checkpoint is enough, since a lower bound cannot fall. Unverified rows never make it `true`. |
| `false` | only when `estimate` exists and `estimate.value < value`. That needs a reconciled unit, a checkpoint `live` at `read_at`, `invalid_time_rows = 0` and `incomplete_rows = 0`. `covers_rows_to` is shown. With a stale checkpoint `false` is impossible, however fresh the rows are. |
| `null` | otherwise, with `breached_unknown_reason` one of `unavailable_for_host` (not available on this tool, QUOTA-86), `no_host_total`, `checkpoint_stale`, `checkpoint_invalid_time`, `not_reconciled`, `incomplete_rows`, `invalid_time_rows`, `unreadable` |

**QUOTA-84.** `rows_reach_limit` is `true` when either unverified total, `host_total + rows_after_cutoff` or `rows_total`, reaches the limit, whether or not the unit reconciles. Each total is used where it is available. It is shown beside a `null`, so that a likely breach is visible without being called verified. It is information, not a breach and not a gate; the operator's policy in section 6.3 acts on it. [149/10.5#7, 149/10.2#7]

**QUOTA-85.** `headroom` is `value − spent_estimate` when `estimate` exists, else `null`. It is never computed from a lower bound. [149/10.5#8]

**QUOTA-86.** A limit in a unit the host does not report is `unavailable_for_host`, never `0`. [149/10.5#10, review:g4-c10]

**QUOTA-87.** Neither `false` nor `null` is a licence from the tool. `false` is a recorded figure under the limit. `null` says the balance is unknown, and is never "under the limit". `true` is information for the orchestrator's skill, not a pause by the tool. [149/10.5#9, 149/10.5#15]

### 6.3 What the orchestrator does with it

**QUOTA-88.** The orchestrator follows the skill `dynamic-model-scaling`, "Managing a spend balance": pause only at the limit, name the tier on every dispatch, and check on a fixed timer. The skill names `session_spend` as the live source, and says that a `null` is never "under the limit" and follows the policy below. (approved, prompt-only) [149/10.5#15]

**QUOTA-89.** The policy for an unknown balance is the operator's own, held in `[spend] on_unknown = "continue_below" | "ask"` with `continue_below_pct` (default 90). It instructs the orchestrator's skill. It is not a property of the tool, which gates nothing. A new workspace starts with `continue_below` at 90, and the operator can change it. [149/10.5#15, 149/10.5#21, 149/10.10#21]

**QUOTA-90.** When `breached` is `null`: [149/10.5#16, 149/10.5#17, 149/10.5#18, 149/10.5#20]

- **`ask`:** every `null` stops new dispatch and asks the operator.
- **`continue_below`:** below `continue_below_pct` of the limit, the orchestrator carries on and reports the figure with its `breached_unknown_reason`. It rechecks the figure before each new dispatch.
- **Either setting:** at `continue_below_pct` or more, or when `rows_reach_limit` is `true`, new dispatch stops and the operator is asked. If no figure can be read (no policy estimate, no `spent_lower`, no rows), the orchestrator asks.

An unknown balance may already be over the limit. Carrying on is the operator's own trade-off, and a `null` is not evidence of headroom.

**QUOTA-91.** The figure compared is the *policy estimate* plus an estimate of the work in flight, in the same unit. Running work is estimated from this session's average, and the figure is labelled an estimate (decided, not built). The policy estimate is `max(spent_lower, host_total + rows_after_cutoff, rows_total)` over the values available, whether or not the unit reconciles or the checkpoint is live. So it is never below the checkpoint, the whole row sum, or the checkpoint plus later rows. It is a prudence figure and verifies nothing. It is not the `estimate` of QUOTA-61. [149/10.5#18, 149/10.10#21, review:g4-d11]

**QUOTA-92.** While `breached` stays `null`, there is no cap on the number of new workers between two confirmed readings; the line of `continue_below_pct` decides. Unattended runs are held by their own token limits, which Delphi can enforce. The price is that, with an estimate, use can pass 90% before the next confirmed reading. [review:g4-d11]

## 7. Session spend: reading another app's store safely

The store belongs to a running app. The reader must not change it, block it or carry its private content away.

### 7.1 Nothing is written

**QUOTA-93.** The store is read only and the host's writer is never blocked. Only `SELECT` is issued. The store is never opened read-write, checkpointed or vacuumed. No file is created or removed beside it, and no byte of the store, its `-wal` or its `-shm` is written by the reader. The one residual is in QUOTA-101. [149/10.6#2, 149/10.12#29]

**QUOTA-94.** The open uses the URI `file:<canonical path>?mode=ro&readonly_shm=1` (path percent-encoded) with `vfs=delphi_ro`, the flags `SQLITE_OPEN_READONLY | SQLITE_OPEN_NOFOLLOW`, a busy timeout equal to the time left on the deadline, and `PRAGMA query_only=1`. Before the query it sets `PRAGMA temp_store=MEMORY` and `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE` and reads both back. `readonly_shm=1` makes SQLite open the `-shm` read-only and never create it; plain `mode=ro` creates a missing one. [149/10.3#4, 149/10.6#2, 149/10.10#4, 149/10.11#14, 149/10.12#29, 149/10.12#32]

**QUOTA-95.** `delphi_ro` is a reader-only SQLite file layer (VFS). It is registered once per process and never made SQLite's default. It is needed because, without it, the open creates an empty `-wal` when neither sidecar exists, and then fails. It passes everything to the platform's `unix` VFS, except: [149/10.12#32, 149/10.12#43, 149/10.12#5, 149/10.12#11, 149/10.12#13, 149/10.12#14, 149/10.12#16]

- `xOpen` passes on only named `SQLITE_OPEN_MAIN_DB` and `SQLITE_OPEN_WAL` requests, with `SQLITE_OPEN_CREATE` and `SQLITE_OPEN_READWRITE` cleared and `SQLITE_OPEN_READONLY` set.
- `xOpen` refuses, with `SQLITE_CANTOPEN` and before passing anything on, every other file kind (the main journal included), null names, and the `EXCLUSIVE` and `DELETEONCLOSE` flags.
- `xDelete` always refuses.

**QUOTA-96.** `immutable=1` is never used. It ignores the `-wal`, and was measured 9 minutes and 85 rows behind, so it would show committed spend as older than it is. The reader has one route: it never retries in another mode, never opens without `readonly_shm=1`, and never copies the store. An `unreadable` answer is preferred to a stale one. [149/10.6#3, 149/10.10#11, 149/10.12#32, 149/10.11#7]

### 7.2 The order of a verified open

**QUOTA-97.** The checks run in this order, inside one deadline. [149/10.6#3, 149/10.12#31, 149/10.12#33, 149/10.12#38, 149/10.12#39, 149/10.12#40]

1. Resolve the store path from the daemon's host context, make it canonical, and require that no component is a symlink.
2. Open the database file with `O_RDONLY | O_NOFOLLOW` and `fstat` it. It must be a regular file, owned by the effective user, not group- or world-writable, in a folder owned by that user. Keep its `(dev, ino)`, size, permission bits, owner and group.
3. *Preflight.* Both the `-wal` and the `-shm` must be regular files, not symlinks, with the same owner. Record the same facts for each from a no-follow stat. Refuse the states in QUOTA-98. This is an early refusal, not the guard: the host can remove a file after it.
4. Open through SQLite as in QUOTA-94. This step is what prevents a creation. All queries run in one read transaction, so every figure comes from the same snapshot.
5. Recheck identity, file type, owner, group and permission bits of the database and both sidecars. A mismatch discards the result. A change of size alone does not. The recheck detects a swap; it does not undo a creation.

**QUOTA-98.** The preflight answers `unreadable`, and SQLite opens nothing, in these states: [149/10.6#3, 149/10.12#31, 149/10.12#12, 149/10.12#15, 149/10.12#23, 149/10.12#24, 149/10.12#25]

- Either sidecar is missing.
- Either sidecar has size 0 and permission bits (`mode & 0o777`) that differ from the database's. SQLite would change the sidecar's mode to match, whatever flags are used, and the reader must not change the host's file metadata.
- A `-journal` file exists beside the store. SQLite can change the mode of an empty one. If one appears later, any attempt by SQLite to open it is also refused; SQLite treats an empty journal as absent and never opens it.

The operator has approved these limits on availability, and that of QUOTA-99.

**QUOTA-99.** The reader is off when the effective user id is 0, because SQLite may change a file's owner on a privileged open. [149/10.12#30, 149/10.12#17, 149/10.12#26]

**QUOTA-100.** Failures map to answers as follows, through the query and the recheck. All figures are `null`, and no other open is attempted. [149/10.12#32, 149/10.12#39, 149/10.12#42, 149/10.6#3]

| Failure | Answer |
| :-- | :-- |
| a required sidecar is absent, or lost after the preflight; a permission-case refusal; the SQLite open fails for any reason | `unreadable` |
| an observed mismatch in identity, type, owner, group or mode | `store_untrusted` |

**QUOTA-101.** One residual is accepted. The size and mode check is made at one moment. If a sidecar is empty and its mode differs when SQLite opens it, SQLite may change that sidecar's permission bits. The recheck discards the figures when it sees a difference. It does not prevent or undo the change, and it can miss one that restores the recorded mode. The exception does not cover journals or ownership changes, which QUOTA-98 and QUOTA-99 prevent. [149/10.12#32, 149/10.12#12]

**QUOTA-102.** A self-test turns the reader off where the no-create promise cannot be kept. It runs once per process and in `delphi doctor`, on a small WAL database in Delphi's own private 0700 temporary folder, and never touches the host's store. It uses `delphi_ro` with the production options and query, and covers the cases of the bundled-build check in the table below that can run without a host. If any case differs, the VFS cannot be registered, or a setting does not read back, every `session_spend` answer is `unreadable`. The doctor line then says `spend reader off: no-create not enforced by this SQLite build`. [149/10.6#3, 149/10.12#32, 149/10.12#35, 149/10.12#36]

**QUOTA-103.** One deadline, `[spend] deadline_ms` (default 1500), covers the checks, the open, every lock wait and the query. The read runs on a worker thread, and a progress handler interrupts the query. On expiry the caller gets `deadline` and no partial figure. [149/10.6#3]

### 7.3 Sandbox, path and privacy

**QUOTA-104.** The reader needs read access to the store, `-wal` and `-shm`, and shared read locks on the `-shm`. It needs no write access to `~/.copilot`, and where write access exists it still cannot use it: `delphi_ro` creates and deletes no file and opens none for writing. Where a sandbox forbids the read or the locks, or forbids reading `~/.copilot` or `~/.claude` at all, the answer is `unreadable`, with no path and no denial text. It never retries by another route: no `sudo`, no copy of the file, no host shell. [149/10.6#4, 149/10.12#41]

**QUOTA-105.** The tool runs in the operator's own daemon or CLI process and reads as that user. It does not reach another user's home. The path comes only from the daemon's host context, never from a tool argument, a prompt or a file the session wrote. [149/10.6#4]

**QUOTA-106.** Only rows of the one bound session are selected, in the `WHERE`, with the id as a bound parameter. They are not filtered afterwards. The answer holds ids, model names, counts and totals. It holds no prompt, message text, tool argument, summary, branch or file path. [149/10.6#5]

**QUOTA-107.** The other app's data is not written into any Delphi store. The only record is the caller's own `host.spend_read` event: ids, host, freshness and a hash-free count, never figures of another session. The only session id in it is the caller's own. [149/10.6#5, 149/10.4.1#9]

**QUOTA-108.** No credential is read or needed. The tool never touches the OAuth token of QUOTA-9. [149/10.6#7]

**QUOTA-109.** Every field read from a store is data. Model names and worker ids are cut at 64 characters and fenced like `search_kb` text, so that none of it can become an instruction. [149/10.6#8]

## 8. Deferred: a Claude Code spend reader

(approved as a later direction; not in v1, and it needs a new review) [149/10.3#12, 149/10.8#6]

**QUOTA-110.** The intended Claude reader reads `~/.claude/projects/<dir>/<sessionId>.jsonl` and the sub-agent files in the same tree. It only reads, and never writes or locks them. It works as follows. [149/10.3#3, 149/10.3#4, 149/10.3#6, 149/10.3#7, 149/10.3#8, 149/10.3#9, 149/10.3#10, 149/10.3#11, 149/10.6#2, 149/10.2#10]

| Item | Rule |
| :-- | :-- |
| Tokens | per line `message.usage`: `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`, `output_tokens` |
| Worker | `agentId` (null is `main`); `isSidechain` marks a sub-agent line |
| Model | `message.model` |
| As-of | the newest `timestamp` (ISO `Z`) among the counted lines |
| Counting | one `message.id` counts once and the last line for it wins, because streamed chunks repeat it |
| Lag | seconds until the host appends to the file |

**QUOTA-111.** For Claude, `units` and `aic` are `null`, because Claude Code records neither. Only tokens are given. `totalCostUSD` is ignored, since no money is reported. A future vendor figure becomes a new field, not a conversion. [149/10.3#5, 149/10.10#7]

**QUOTA-112.** Claude binding uses the same host-process identity rule. Its `SessionStart` and `UserPromptSubmit` hooks, which already receive `session_id` and `transcript_path`, write the same record with `host: "claude-code"`. The transcript folder (`accepted_transcript`) confirms the id in place of the `sessions` row. Only the executable name, the lock file and the confirming source are specific to Copilot. [149/10.4.1#12]

**QUOTA-113.** Three facts must be checked before this reader is built: that no premium-unit or credit figure exists in Claude's files, that sub-agent lines carry `agentId` and where they are kept, and whether `cwd` changes after a `cd` in a session. [149/10.11#2, 149/10.11#3, 149/10.11#4]

## 9. Watching running agents

These figures come from Delphi's own mission logs. The agents pane named below belongs to the console, which is frozen; its other rules are in "Frozen: the console and narrator windows". What the app must show before the console is deleted is in QUOTA-134.

### 9.1 Live tokens

**QUOTA-114.** The logged `agent.usage` event is the only billed record. An API seat logs it after each completed model turn. A subscription CLI seat logs it once, when its *span* (one agent run) ends. [033/2#2, 033/1#2, 033/3#2]

**QUOTA-115.** While a subscription seat works, `harness_run.rs` pushes a running total on every CLI usage record through `Hub::push_usage(span, total)`. The total rides the next `delta.frame` as `spans[<id>].tokens`. The last value wins, and it is never persisted. A relay never receives frames. [033/3#2, 033/2#3]

**QUOTA-116.** The live total is an estimate and is marked `~`. The narrator keeps it in memory (`liveTokens`) and adds it to the role's logged tokens for running spans. It drops the estimate when the span's real `agent.usage` arrives or the node ends, so nothing is counted twice. The log is not changed. [033/3#2, 033/4#3]

**QUOTA-117.** API seats also have a live estimate. [033/6#2]

### 9.2 Tool counters

**QUOTA-118.** Tool calls are logged under three event kinds. [033/2#4]

| Event | Written for | Fields |
| :-- | :-- | :-- |
| `tool.result` | an API seat | `name`, `is_error` |
| `harness.bridge_call` | a Delphi tool called from a CLI | `name`, `is_error` |
| `harness.tool` | a tool as the CLI saw it, including a Delphi tool | `tool`; no outcome |

**QUOTA-119.** `observe::tool_stats` counts each call once, per role: totals, failures, the tool used last, and the count for each of the ten most used tools, always including `record_change`. `observe.state` returns this as `tools`. [033/3#3]

**QUOTA-120.** This is a separate pass over the whole log. `observe.state` folds at most the newest 4,000 events of its kinds, and calls are the most frequent events, so they must not join that window. [033/2#5, 033/3#3]

**QUOTA-121.** Monitoring shows names and counts only. Tool arguments, results and text are never folded or shown. [033/4#4, 033/3#3]

**QUOTA-122.** The counters also split failures by kind, beside `calls` and `errors`: `invalid_args` (the call could not be attempted: a missing or malformed argument, or an unknown tool) and `denied` (policy refused it). They come from the `failure` field that the engine writes on an error's `tool.result` or `harness.bridge_call` event. An error in a log with no kind counts in `errors` only: the columns say what the log recorded, no more. [033/6#3]

**QUOTA-123.** A stated blind spot: `harness.tool` carries no outcome, so a failed call to a CLI's own tool (Edit, Bash, Read) is invisible here and in every number built on this. A failure rate that leaves those out is a rate over Delphi's tools only. [033/6#3]

**QUOTA-124.** Repeated calls are not counted by hashing their arguments. The loop nudge is the signal for a repeat; see "The turn loop, context and single-turn calls". [033/6#3]

**QUOTA-125.** The agents pane shows, on each row: [033/3#3, 033/3#5]

| Sign | Meaning |
| :-- | :-- |
| `· 15 calls · ✎ 3 · ✗ 2 · → run_command` | calls, changes recorded, failures, and the tool in use (while running) |
| `✎ 0` in the warning colour | a running agent has called a work tool (write, edit, command) and recorded no change |
| `▓▓▓▓░░░░ 62%` | a running subscription span's share of `harness_token_cap`; amber at 80 %, red at 95 % |
| `quiet 3m` | no frame or event for two minutes or more; the clock starts when the window opens |
| `⟳ run_command ×7` | the same tool six times in a row in one span, or three failures in a row |

`observe.state` carries `token_cap`, and each role's `streak` in `tools`.

**QUOTA-134.** Before the old console is deleted, the app must show live tokens, `quiet for 3 minutes` and `repeating itself` for a working agent, with a stop button beside them. The console's meter for the share of the token cap is not carried over. These signs must be ready before the automatic stops become warnings, because the operator can take over from those stops only by seeing trouble. (decided, not built) [review:g4-d29]

**QUOTA-126.** A `monitor.alert` event is written for a loop, and for the token cap at 80 % and at 95 %. [033/6#2]

### 9.3 The report

**QUOTA-127.** `delphi tools [--mission <id> | --all] [--json]` reports, per model, the runs that did work and the share of them that recorded at least one change, plus calls and failures per model and per tool. `--prom` prints Prometheus text. A run is one span. It did work if it called a write, edit or command tool (`toolreport::WORK_TOOLS`). [033/3#4, 033/6#2]

**QUOTA-128.** Whether models record their changes is measured per run and per model, from the log, with no new data. [033/4#5]

**QUOTA-129.** Three ideas are open, and neither decided nor built: [033/5#2, 033/5#3, 033/5#4]

- a prompt for a missing report: log `change.missing` when a span that worked ends without `record_change`, then nudge, or record its final summary, if adoption stays low. This waits for `delphi tools --all` on real missions.
- `delphi tools --watch`; the narrator already updates live.
- counters grouped by task and thread.

## 10. What the spend figures rest on

**QUOTA-130.** The unit rules were checked on one machine and one Copilot version. `units` matched the host's total in 20 of 20 sessions. `aic` matched in 19 of 20 and fell 2.7% short in one, with an unknown cause, so an `unattributed` gap is expected. Other versions, plans, models and token-based billing are untested, and the vendor's own meter was not compared. The check of the finished tool on a live Copilot session has not been run, and only the first part of the reader is built. [review:g4-f12] The same holds for sub-agent rows sharing the parent's `session_id`, which was seen in one store. [149/10.5#11, 149/10.5#12, 149/10.5#13, 149/10.5#14, 149/10.11#5, 149/10.11#6, 149/10.11#13, 149/10.11#19]

**QUOTA-131.** The checkpoints seen were 30 to 40 s apart. If a long call or an idle session leaves one older than `checkpoint_fresh_secs`, `false` becomes `null` (`checkpoint_stale`) until the next one. A small offset between the checkpoint's clock and the rows' clock is absorbed by the 5 s and 0.5% tolerances. A larger one fails reconciliation and gives `null`, not a wrong `false`. [149/10.11#14, 149/10.2#7]

**QUOTA-132.** The binding depends on how Copilot names its lock files, which is undocumented. If an update changes that, or an install runs under another executable name such as `node`, the MCP tool gives no matched figure (`caller_unbound`), only a declared one (QUOTA-135), and the CLI still works. [149/10.10#19, 149/10.11#18, 149/10.11#17]

**QUOTA-133.** The file-safety behaviour was measured on macOS with the bundled SQLite. Other platforms, a live writer and `NOFOLLOW` at run time were not. The self-test and the checks below decide those cases, and the reader is off where they fail. [149/10.11#14, 149/10.12#45]

## Acceptance checks

| Check | Proves | Source |
| :-- | :-- | :-- |
| A captured `agy usage` text gives two groups, each with a weekly and a five-hour window. An empty reset means "full window, no reset". A malformed line is skipped. Used is stored as 1 − remaining/100. | QUOTA-5, 7, 14 | [149/7#2] |
| A captured Claude OAuth body gives `five_hour` and `seven_day` windows scaled to 0..1, with resets in Unix seconds. Unknown fields are ignored; a changed shape gives `None`. | QUOTA-12, 14 | [149/7#3] |
| A captured `rate_limit_event` updates the Claude meter, labelled `from last run`, with no extra call. | QUOTA-13 | [149/7#4] |
| With a stand-in credential store and server, the bearer token appears only in the request header: in no log, event, cache file, handoff, argument, environment or error text, including on 401, 429 and a malformed body. With `quota_source` unset, no credential store is read. | QUOTA-8, 9 | [149/7#5] |
| An unreadable meter leaves the seat eligible and shows as unknown. A stale one shows its age and routing ignores it. | QUOTA-15, 20 | [149/7#6] |
| The cache file holds no token, account id or email. A fresh meter prevents a second read. A 429 backs off. | QUOTA-11, 19 | [149/7#7] |
| With routing `"off"`, carrier choice and failover order are unchanged for every existing test. | QUOTA-25 | [149/7#8] |
| `advise`: of two otherwise-equal endpoints the one with more headroom is first. A stale or unknown meter does not move a seat. Family, tier and caps are unchanged. | QUOTA-26 | [149/7#9] |
| `avoid`: a seat over the line is not proposed while an allowed same-family, same-tier endpoint has headroom. With none it is proposed and the note names the reset. `max_foreign_seats` and the confirmation are untouched. | QUOTA-27, 28 | [149/7#10] |
| Under `avoid`, a fresh `reached` meter without allowed overage rests the account until `resets_at`; with allowed overage, with a stale meter, or under `off` or `advise`, it does not. A seat with no alternative is still offered with a note. | QUOTA-29 | [149/7#11, review:g4-c05] |
| Reading a meter makes no model call. | QUOTA-5, 13 | [149/7#12] |
| A Copilot fixture with main and sub-agent rows gives `units` (user rows only), `aic` and tokens per `agent_id` and per `model`, a NULL `agent_id` as `main`, and totals equal to the sum of the groups. | QUOTA-39, 40, 52, 53 | [149/10.9#2] |
| A NULL `total_nano_aiu` makes that group's `aic` `null` and counts the row; the same for `request_multiplier` and `units`. `units`, if complete, is still reported. A session with no rows is `missing`. Nothing reports `0`. The sum of the readable rows is still shown as its own labelled figure, and one bad row leaves the other groups' figures in place. | QUOTA-47, 52, 54 | [149/10.9#3, 149/10.9#15] |
| Rows 30 s, 400 s and 2,000 s old read `live`, `lagging` and `stale`. A checkpoint 100 s old is `live` and one 400 s old is `stale`. A fresh row beside the old checkpoint leaves it `stale`, and `breached` is not `false` for either unit. A stale source shows its figures with their age, marked `stale`; a missing one has `null` figures with a `note`. Each figure carries its own evidence time. | QUOTA-46, 47, 49, 50, 83 | [149/10.9#5] |
| The MCP schema has no property naming a path or host, and its one session property is ignored for a stamped caller. An unstamped caller that names no session gets `caller_unbound`; one that names a session gets a figure marked `declared`. A stamped caller never sees a second session's rows. A private or unreadable mark gives an agent `private_session`; the command the operator types reads that session. The CLI refuses a missing `--session` and never lists. | QUOTA-64, 72, 73, 106, 135 | [149/10.9#6, review:g4-d13] |
| A row committed to the WAL after the last open is visible in the next read. A missing or denied sidecar gives `unreadable` with null figures. No code path contains `immutable` or opens the store without `readonly_shm=1`. | QUOTA-94, 96, 98 | [149/10.9#7] |
| 100 reads beside a looping writer give no writer error. A slow query and a hung lock each return `deadline`, no later than `deadline_ms` plus 100 ms, with no partial figure and no lock held. | QUOTA-93, 103 | [149/10.9#8] |
| On a quiescent fixture, the bytes, sizes and mtimes of the three files, and the folder listing with inodes, are identical before and after a read, and a write statement fails. This holds with a missing sidecar, a read-only folder, a sidecar that is a symlink to a planted file (refused, file untouched), and a denied sidecar. | QUOTA-93, 97, 98 | [149/10.9#9] |
| Every place that shows a limit says `this session only`, and a new session starts its figure at zero. | QUOTA-136 | [review:g4-d12] |
| Both limits show side by side with verbatim words, `breached`, `breached_as_of`, `spent_lower` and `spent_estimate`. A simulated limit appears only in `simulated[]`. An unreconciled row sum above the limit gives `null` with `rows_reach_limit: true`. Nothing reads `null` as permission. `headroom` never comes from a lower bound. | QUOTA-79, 81, 82, 83, 84, 85, 87 | [149/10.9#10] |
| No code path of `session_spend` or `delphi spend` writes to a worker, tool level, budget or session state. The only event is `host.spend_read`. The tool's annotations are read-only. | QUOTA-3, 32, 107 | [149/10.9#11] |
| For a fixture with prompts, paths and error-bait, the output, logs and event contain only `SpendView` fields, and `session_id` appears only on success. A symlinked store, one owned by another user, a group-writable one and one with an unsupported column set return `store_untrusted` or `unsupported_schema`. | QUOTA-43, 62, 63, 97, 100 | [149/10.9#12, 149/10.2#12, 149/10.4.1#9] |
| Both time forms parse as UTC. A row whose time is more than 5 s in the future, or does not parse, is counted and leaves the other rows' figures; when no row has a valid time the answer is `invalid_time`. With a writer inserting between two queries, all figures come from one snapshot. | QUOTA-48, 97 | [149/10.9#13] |
| With the network disabled, `session_spend` works: it makes no network call and no model call. | QUOTA-30 | [149/10.9#14] |
| Hook fallback: the record holds the validated id, canonical `cwd`, `written_ms` and `(pid, start)`, mode 0600 in a 0700 folder. An invalid id writes nothing. A symlinked folder or file is refused. A hook that finds no host process writes nothing and prints what it printed before. | QUOTA-76, 77 | [149/10.9#16] |
| A process whose nearest Copilot ancestor is `(P, s)` binds to the one folder holding `inuse.P.lock` with mtime at or after `s`. It does not bind with no such ancestor, a reused pid, a lock that is a symlink, another user's or holds another pid, or two folders with the lock. | QUOTA-66, 67, 68 | [149/10.9#17] |
| An id with no `sessions` row, or whose `cwd` differs, gives `caller_unbound` and reveals nothing of another session. A hook record that is a symlink, unreadable, not valid JSON or over 4 KB is skipped, and no error names it. | QUOTA-67, 71, 76 | [149/10.9#18] |
| Two instances share a folder and a launcher. With only A locked, B gets `caller_unbound`, never A's session. With both locked, each binds to its own, and swapped pids never make B read A's. A hook record with A's `(pid, start)` never matches B. | QUOTA-66, 71, 76 | [149/10.9#18] |
| A valid-looking session id in a tool argument, a prompt or a tool result never changes which session is matched; in the tool's own argument it gives at most a `declared` figure. Only `Caller.host_session` is read for the match, and `new_session`'s value never reads a store. | QUOTA-65 | [149/10.9#19] |
| A lock or record that appears after the MCP process starts is found at the next call. A resume that moves the lock changes the bound id at the next call. Two folders give `caller_unbound`. No failure or stale id is cached. | QUOTA-67, 68 | [149/10.9#20] |
| On a live Copilot session, run by the operator or with the operator's approval and not in CI, the tool returns the caller's own session with `by_worker` and `by_model`, and its id equals the one in `~/.copilot/session-store.db`. When the host is not identified it returns the fixed message. | QUOTA-64, 67, 69 | [149/10.9#21] |
| Replacing the database or a sidecar between the open and the recheck returns `store_untrusted` and no figure. | QUOTA-97, 100 | [149/10.9#22] |
| `units` within 0.01, and `aic` at or within 0.5% below, are reconciled; a sum above the host's `aic` total is not. The gap shows as `unattributed` and as a labelled line. | QUOTA-59, 60 | [149/10.9#23] |
| Mixed time forms on both sides of the cutoff are split by instant. A row time that does not parse counts in `invalid_time_rows` and blocks `reconciled` and `false`. A future checkpoint is dropped while the rows remain. | QUOTA-57, 58, 83 | [149/10.9#23] |
| `breached: true` comes from `host_total` alone, even when stale. With a limit of 100, a checkpoint at 89 plus 12 later rows gives `null` with `rows_reach_limit: true`, and so does a row sum with no checkpoint that reaches the limit. An old checkpoint plus a new row gives `null` (`checkpoint_stale`). | QUOTA-61, 83, 84 | [149/10.9#23] |
| A missing, oversize or foreign `events.jsonl` gives `host_total: null`, and `breached` is not `false`. No line content other than the three checkpoint fields reaches the output, a log, an error or the event. | QUOTA-55, 57 | [149/10.9#23] |
| A hook between the preflight and the open removes `-shm`, `-wal`, or both. Each run gives `unreadable`, and nothing is recreated or changed. A `-shm` swapped for a symlink gives `store_untrusted` or `unreadable`, with the planted file unchanged. With the self-test forced to fail, every call is `unreadable` and nothing is opened. | QUOTA-94, 97, 100, 102 | [149/10.9#24] |
| Policy table (limit 100, `continue_below`, 90): 89 with nothing in flight carries on and reports its reason; 90 and 95 ask; 80 with 15 in flight asks; rows of 85 with 7 in flight ask. A checkpoint at 60 with rows of 80 before and 15 after the cutoff compares as 95 and asks, with `rows_reach_limit: false`. | QUOTA-90, 91 | [149/10.9#25] |
| Policy table: a stale checkpoint at 60 with an incomplete row sum of 70 carries on under `continue_below`, reporting `checkpoint_stale` and showing the 70 as unverified. With 20 or more in flight it asks, and under `ask` it asks. With no figure at all it asks. The setting is read from `[spend]`, not from a tool argument, and the tool gates nothing. | QUOTA-3, 89, 90, 91 | [149/10.9#25] |
| Below the 90% line a third new worker between two live checkpoints starts. The figure for running work comes from the session's average and is labelled an estimate. | QUOTA-91, 92 | [review:g4-d11] |
| The app shows live tokens, `quiet for 3 minutes` and `repeating itself` for a working agent, with a stop button beside them. | QUOTA-134 | [review:g4-d29] |
| Bundled build, sidecars: with the hook after the preflight, the three removal cases give `unreadable`, null figures, and no create, delete or change by the reader through connection close. With both present, a row committed only in the WAL is read. An empty `-wal` or `-shm` with a mismatched mode, each on its own, causes no SQLite open and no change to inode, size, bytes, mode, mtime or ctime. | QUOTA-94, 95, 98 | [149/10.12#44] |
| Bundled build, journal and temporary files: an empty `-journal` present at the preflight is refused. An empty one with a mismatched mode added later is never opened and is unchanged, though the read may return figures. A non-empty one added later gives no figures and is unchanged. A query forced to need temporary storage stays in memory. | QUOTA-94, 95, 98 | [149/10.12#44] |
| Bundled build, live: a separate process appends to the WAL during the read and the reader still returns its snapshot. File operations are observed as well as the final state, since a listing cannot catch an unnamed or quickly removed temporary file. | QUOTA-93, 95, 97 | [149/10.12#44] |
| A scripted model that calls `record_change` gets the event logged with its role, task and span, and is told to use the tool. | QUOTA-119, 128 | [033/6#2] |
