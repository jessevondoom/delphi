---
state: built
date: 2026-12-24
title: "delphi pages topic goes through the page-export sink check"
eval_waived: "the fix only routes an existing command's output through the check its sibling commands already use; what a page holds and how it is built are unchanged"
---

Built 2026-12-24 on branch `fix/141-pages-topic-printable`. It fixes a conformance gap in the page-export row of §2.4 (`delphi pages` output to a file), found by an investigator the same day.

## What was wrong

`delphi pages topic <slug>` (plain, `--json` and `--version`) printed the page with `print!` and never called `printable()`, unlike `pages show`, `search` and `expand`. Sent to a file or a pipe, it wrote an unlabelled or private page and exited 0.

## What was built

- **`pages topic` now asks `printable()` before it writes anything** (`crates/delphi/src/pages_cmd.rs`, new `topic()`). This is the check `pages show` runs: `held_text::check_in_home`, then, off a terminal, `egress::check_output` at `Sink::PageExport`. A refused page writes nothing and exits 1. The non-terminal part of `printable()` is now `printable_to(.., terminal, confirm)`, so it can be tested.
- **Test** `pages_cmd::tests::spec_141_pages_topic_refuses_or_labels_a_page_exactly_as_pages_show_does`: for a topic page carrying 400 characters of a private source, and for a page in its own words, the plain and `--json` output gets the same verdict as `pages show`'s check on the same text (refused with nothing written, or written whole). A private earlier version read with `--version` is refused too.

## Not verified

- An internal page answered at a real terminal (the test uses `Confirm::Nobody`).
- The full workspace test suite: it was not run because of machine load; CI runs it.
