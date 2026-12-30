# What we tried, and what we learned

Delphi's current shape (a plugin, plain commands and a library in git) came out of about two months of building other shapes first. This page records them briefly, each with the one lesson we kept. It is documentation, not specification: nothing here is a rule.

Figures are from the old repository's own records and were not re-measured for this page.

## An early Claude mod

Before the repository below there was a version of Delphi built as a mod for Claude.

> **To fill in (operator):** its name and dates. No record of it was found in the old repository's history, which opens on 2026-10-23 already at "v0.4", or in the session notes.

**Lesson:** the first version lived inside the host, and that is where the work ended up again.

## The daemon

From October 2026 Delphi was a long-lived Rust process with its own agent loop, a terminal console and later a desktop app. The engine grew to about 311,000 lines and 165 specs.

**Lesson:** every recorded win was a role running in the host's own session. The process that owned state, approvals and the loop was most of the cost and none of the wins.

## Councils

Three to five seats, spread over model families, debating in rounds and returning one ruling.

**Lesson:** the useful part was one reader from another model family. Two of the five recorded wins used a single such read. We never showed a full Council doing better than that read, and it cost several times the tokens.

## Routing

A registry of agents and code that chose which role should answer.

**Lesson:** we never measured the router beating the host model reading the task and picking a role. An audit once found it returning the same role for every task; the cause was a bug in how the command read its arguments.

## The context pack

Each role was sent an assembled pack: charter, heuristics, lessons and retrieved passages.

**Lesson:** more pushed context showed no effect where we tested it. One narrow thing did: a skill loaded by rule took the architect role from 0 of 3 to 3 of 3 on one task. Small and specific beat large and general.

## The benchmarks

We built a harness, cases and judges, late.

**Lesson:** when we finally measured, only the deterministic checkers beat the bare host (3.0 points more supported claims). A capture tool the model had to choose was called 0.03 times per answer. We had built for two months on things we had not measured, so the current spec adds nothing without a measured result, or says plainly that it is carried on a decision.
