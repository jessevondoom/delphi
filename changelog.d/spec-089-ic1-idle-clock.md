---
section: Changed
---
- **Each harness CLI has its own idle clock, and agy's default is 900 s** (spec 089 §19, slice IC1): `[harness.<cli>] idle_secs` sets how long a CLI may send nothing before it is killed (60 to 1800; values outside are clamped with a notice, invalid ones give the default). With no key agy gets 900 s and the others 300 s, and a seat now waits long enough for its run's own clock, so a Claude, Codex or Copilot harness seat waits 630 s instead of 600 s. In an `ask_family` diff read, a batch killed by the idle clock with no tokens metered stops the later batches, listed in `cut` as `not_started`; a new `harness.idle_killed` event records the kill. Restart the daemon to apply. Whether 900 s is enough for large agy batches was not verified live.
