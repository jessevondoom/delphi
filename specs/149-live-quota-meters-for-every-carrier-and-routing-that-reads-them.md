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
tags: [spec, quota, routing, carriers, copilot, codex, claude, agy]
---

# Spec 149: Live Quota Meters for Every Carrier, and Routing That Reads Them

Extends [`051`](051-copilot-cli-harness.md) §6 (Codex and Copilot meters, information only), [`132`](132-carriers-as-seats-one-contract-one-probe-copilot-first-and-codex-when-its-account-opens.md) row C7 and F1 (availability and quota; meters), [`035`](035-failover-without-a-driver.md) (failover on exhaustion) and [`086`](086-outside-council-panel-and-host-subagents.md) §6.4 (`carrier_plan`). Nothing here changes a spec's authority rule: a meter is a reading, never a permission.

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
