---
state: built
date: 2026-12-01
title: "a harness CLI that exits before reading its prompt reports its own result, exit code and stderr tail, not a bare \"Broken pipe\""
---

Found 2026-12-01: five daemon Councils in a row (t_0001 to t_0005, mission host-0d4e33d74b032f73) had the strategist's agy seat abstain with "Broken pipe (os error 32)", and no `harness_failed` record. agy 1.5.21 no longer offers the configured model (`gemini-3.8-flash-*`, `gemini-4-argon-medium`); it printed its error and exited at once, and `Session::start` returned the EPIPE from writing the prompt before any of that was read.

`Session::start` (`crates/delphi-engine/src/harness.rs`) now treats a broken pipe on the first turn as "the CLI took no input": the session goes on with its input closed, so the run sees the CLI's own `result` error, its exit code and (when kept) its stderr tail, and logs `harness_failed` as §3 says. Any other write error still fails the start. Test: `harness::tests::a_cli_that_exits_before_reading_its_prompt_reports_its_own_error_not_a_broken_pipe`.
