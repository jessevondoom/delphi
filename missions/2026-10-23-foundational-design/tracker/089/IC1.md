---
state: built
date: 2026-12-15
title: "IC1: the idle clock is a per-CLI key; agy's default is 900 s; the seat's floor, a wedged diff batch stops the read, `quiet_lines` (§19, AC-1 to AC-4; AC-5 operator-run)"
---

Built 2026-12-15 against `specs/089-panel-hardening-from-e2.md` §19 (erratum 2026-12-14, approved in PR #1234):

- **The key (item 1):** `[harness.<cli>] idle_secs` for `claude`, `agy`, `codex` and `copilot`, declared in `delphi-adapter`'s `HarnessProfile` as a raw `toml::Value` (as `effort` is), so any value loads. `harness_opts::idle_secs_value` reads it into `Opts.idle_secs`: 60 to 1800 as given; outside, clamped (30 → 60, 5000 → 1800) with a notice; 0, a negative number, a float, a string or a boolean gives a notice and the default. The notices join the attach notices through `harness_opts::problems`. Read from the effective (ratified) config only, as the rest of `[harness.*]` is.
- **Default and precedence (item 2):** `boot::settings_from` fills `harness_agy.idle_secs` with 900 when the block sets none; `Settings::default()` leaves every `idle_secs` empty. `Settings::idle_for(cli)` is `opts.idle_secs.unwrap_or(harness_idle)`; `run_harness` uses the run's own value (`launch.opts.idle_secs`) for `Session::next`.
- **First-event clock (item 3):** `engine::first_event_clock(first_event, idle)` (zero leaves only the idle clock), with the run's own idle.
- **The seat's floor (item 4):** `engine::seat_floor` = `max(council_seat_timeout, I + 3·F + 60 s)`; `Engine::seat_wait` takes I as the largest `idle_for` among the harness endpoints of `endpoints_for(family)`. `run_seat` applies it, so the seat deadline that §14 and §17 retries read is the floored one. A family with no harness endpoint, or no family, keeps the clock.
- **A wedged batch (item 5):** in `host_ask_family`'s diff loop, after a batch whose seat gave no answer and whose task's last run wrote `harness.idle_killed` with `metered: 0` (and no run after it), the batches not started are not started; each gets "not started: batch N ended on the idle clock with 0 tokens metered…" as its reason, and `diff.cut` (and the top-level `cut`) lists their files, that reason, and `not_started` (the batch numbers). The cap's own cut keeps its shape and reason.
- **print_timeout_secs (item 6):** on agy, a value below `idle_secs + first_event_secs` (defaults 900 + 90) gives a notice; the value is kept.
- **Message (item 7):** the kill message is unchanged. `harness.started` gains `idle_secs`. A run killed by its idle or first-event clock writes a new event, `harness.idle_killed` (`idle_secs` of the clock that fired, `first_event`, `metered`, `quiet_lines`); the error-log record of a failed run also carries `quiet_lines`. `Session` counts complete stdout lines that parsed to no event since the last one that did, in all three reader paths.
- **Docs:** `config.example.toml`, `schemas/config.schema.json`, `docs/reference/config.md`.

Tests (each named for its criterion): `boot.rs` `spec_089_ac1_the_idle_resolver_gives_agy_900_and_the_others_300_with_no_key`, `spec_089_ac3_the_first_event_clock_is_never_longer_than_the_clis_idle_clock`, `spec_089_ac4_the_seat_floor_is_1230_s_for_agy_with_the_defaults`; `harness_run.rs` `spec_089_ac1_agys_own_idle_clock_lets_a_silent_think_finish_and_kills_past_it`, `spec_089_ac4_a_seat_waits_past_its_short_clock_for_the_runs_own_idle_clock`; `harness_opts.rs` `spec_089_ac2_idle_secs_is_clamped_or_defaulted_with_a_notice_and_the_config_still_loads`, `spec_089_a_print_timeout_below_the_idle_clocks_is_kept_with_a_notice`; `service.rs` `spec_089_a_wedged_batch_stops_the_diff_read_and_the_rest_is_listed_in_cut`, `spec_089_idle_wedged_reads_the_tasks_last_run`. Real time with seconds-long clocks; no paused time with a real child.

Changed tests: `harness_run.rs` `an_empty_finish_is_not_retried_with_less_than_the_minimum_time_left` now moves the seat's deadline (as the CLI-error case does) instead of setting a 5 s seat clock, which the floor now raises; the "timeout" part of the no-retry test (a 60 s seat clock shorter than the first-event clock) is removed, because the floor makes that clock unreachable for a silent harness run. `agy_keys_are_its_own…` expects the item 6 notice for `print_timeout_secs = 90`.

Read in code for §19's "Not verified": a plain `ask_family` seat runs through `panel_foreign_run_seat` → `run_seat`, so the floor applies to it; the diff batches run one after another (a `for` loop awaiting each seat), so item 5 applies.

Not run: AC-5, the operator's live `ask_family` read with a batch over 60 KB on agy after a daemon restart.
