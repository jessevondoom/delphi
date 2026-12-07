---
id: s6-card-shape-098-a1-2026-12-07
title: "098-A1-S6: the fetch_request card as the daemon serves and checks it (for 138b K2)"
author: orchestrator
timestamp: 2026-12-07T07:30:00Z
source_type: internal_generated
confidence: medium
status: active
source_mission: 2026-12-05-098-a1-build
tags: [design, research, sources, spec-098, spec-138b]
---

# 098-A1-S6: the `fetch_request` card, as the daemon will serve and check it

Written 2026-12-07, before the build, for 138b K2 (the app's answer). It follows spec 098 §20.10 D1b and the second-family
read's P1s. Where the spec leaves a detail open, the choice is marked **(build choice)**, for the operator to see in the PR.

## Raised

- **Event.** `decision.raised` with `kind: "fetch_request"`, raised by the daemon only. An agent's `raise_decision` refuses
  this kind, as it does `source`.
- **When.** At the end of a research run that had URLs it could not fetch. There is at most one open card per topic, and a
  later run on the topic updates it in place, which changes its hash. An answer to the old snapshot is then refused.

```json
{
  "kind": "fetch_request",
  "title": "Fetch pages the scout could not reach?",
  "summary": "<fixed words: N pages the research asked for were not found by any search. The list was influenced by the model and the pages it read. Tick only what you want fetched, once.>",
  "choices": [{"id": "approve", "label": "Fetch the ticked pages once"}, {"id": "decline", "label": "Fetch none"}],
  "related": "<topic_id>",
  "evidence": {
    "topic_id": "<topic_id>",
    "run_id": "<run that produced the list>",
    "influenced_by": "model_and_pages",
    "items": [
      {
        "index": 0,
        "type": "url",
        "url": "https://www.example.org/a/b",
        "host": "www.example.org",
        "host_unicode": "www.example.org",
        "registrable": "example.org",
        "marks": ["query_string" | "fragment" | "long_path"]
      }
    ]
  }
}
```

- **Items.** 1 to 10 of them, in an order that never changes for the card. `index` is the position, from 0.
- **URLs.**
  - `url` is ASCII: the host in punycode, the path percent-encoded, https only (no explicit port).
  - A URL that cannot be shown unambiguously is left off the card. That covers credentials, a host that fails the shape rules, an IP address, or an internal host.
  - `host` is the punycode form and `host_unicode` the readable one. Show both when they differ. `registrable` is the
    registrable domain, for the prominent label.
  - `marks` flags a query string, a fragment, or a path over 120 characters. No item is pre-ticked, marked or not.
- **Recall-query items** come with S6b, with the same `index` numbering:
  `{"index": n, "type": "query", "query": "\"<title>\" site:<host>", "provider": "<provider name>"}`. K2 can
  draw them already. S6a never raises one.
- **No page text.** The card carries none.

## Listed

`sources.cards` (the read the app already holds) gains a second array, and `cards` is unchanged **(build choice)**:

`{"cards": [...source cards as today...], "fetch_requests": [{"id": "raised:rd_N", "mission_id", "topic_id", "payload_blake3", "items": [...as above...], "raised_at"}]}`

## Answered

There is one method, `app.approval_resolve`, through the `answer` grant it already has:

- **Approve:** `{"approval_id": "raised:rd_N", "mission_id": "...", "workspace": "...", "payload_blake3": "<from the listing>", "decision": "approve", "selected": [0, 3]}`
- **Decline:** `{"approval_id": "raised:rd_N", "mission_id": "...", "workspace": "...", "payload_blake3": "...", "decision": "decline"}`

The daemon refuses the whole answer if any of these holds:
- the kind does not match;
- the hash does not match the snapshot;
- `selected` is missing or empty with `approve`, or present with `decline`;
- an index is out of range, repeats, is not ascending, or is not an integer;
- the card was already answered;
- the card is older than 7 days **(build choice)**;
- another console research run is going. In that case the card stays open, so the operator can try again.

**Busy and race texts.** Code -32000 in both cases:
- **A run is already going** when the answer arrives: "a research run is going; answer this card again when it ends". The card stays open.
- **The continuation cannot start after the answer was recorded** (a run began in between, or the topic is gone): "the answer was recorded but nothing was fetched: the continuation could not start; ask for these sources again". The card is spent and nothing was fetched. That keeps approval single-use, as the red-team read requires.

`selected` is the one non-string parameter `app.approval_resolve` accepts, and only on `fetch_request` cards.

**Hash coverage.** `payload_blake3` covers kind, title, summary, choices, related and the whole `evidence`, including the
items in order. It uses the same `record_hash` as a source card, with `evidence_of` extended to `fetch_request`.

**The console** (`decision.resolve`, `delphi chat`) can answer only `decline` **(build choice, as R7's chat erratum does
for source cards)**. Approving is an app act.

## What approval does

- **The continuation.** An approve starts a continuation of the topic (`research.continue`, with a fixed note). Its observed
  set gains exactly the ticked URLs, labelled `operator:<card id>`.
- **Fetching.** Each ticked URL may be fetched once: one checked snapshot, with **no redirect followed**, not even to the same host.
- **Grants.** They are never saved into the run's `research.observed` event. A restore drops any label that is not
  `search:…` rather than relabelling it, so neither a restart nor a later run can reuse a grant.
- **Not ticked.** An unticked URL gets zero requests.
- **The answer.** It is recorded as `decision.resolved` with `{choice_id, selected, by, surface: "app"}`.
