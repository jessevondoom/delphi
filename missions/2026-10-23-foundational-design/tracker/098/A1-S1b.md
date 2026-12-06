---
state: built
date: 2026-12-05
title: "A1-S1b R1 after S1's measure: a host and its `www.` form are one host; a redirect or a dropped connection stops the host on the second failure; a finished run's status keeps `fetch_failed` and `skipped_hosts`"
---

Amendment 098-A1, slice S1b (§20.3 R1 as amended; §20.7 item 1).

**Why.** S1's measure (2026-12-05, a copy of the test home on a build of `main`) spent 10 of 13 fetches on failures. Two gaps let McKinsey cost a step per page:
- `www.mckinsey.com` resets a bot's connection with no HTTP status. The fetcher reports that as `network`, which R1 ignored.
- `mckinsey.com` redirects to `www.mckinsey.com`. That stopped only the bare host.

**What changes.**
- **One host.** The run's host key drops a leading `www.`, unless what is left has no dot (`www.com` stays `www.com`).
- **Second-strike words.** `redirect` and `network` now count on the second failure from a host, as 401 and 403 do. 429 and a bot challenge still stop the host at once.
- **A finished run keeps both fields.** The result carries `skipped_hosts`, and the record keeps them on the run entry (host names and fixed words only, checked). `research_status` read from the record now lists `fetch_failed` and `skipped_hosts`, as the live status does. Before this, both vanished when the run ended.
- **Schemas.** `research-result` and the record's run entry take `skipped_hosts`.

**Tests.**
- The stop rules, including:
  - a redirect then a dropped connection stopping the host;
  - one dropped connection stopping nothing;
  - host keys for `www.`.
- A finished run's status lists its failed fetches and stopped hosts, and drops a host or word that is not a fixed word.

NOT run live yet. The next measure follows the release that carries it.
