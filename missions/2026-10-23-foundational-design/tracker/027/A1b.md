---
state: approved
date: 2026-12-22
title: "A1b (§12 item 2): a pointer source is shown as an inert locator in search_kb and kb_retrieve (AC-A1-2)"
---

The second pull request of amendment A1 (`specs/027` §12). Part 1 (slice A1) built AC-A1-1, AC-A1-3 and AC-A1-4 and the `access` key. Left: a search matching a pointer source's title, summary or keywords lists it as a locator (title, `canonical_url`, licence, rights holder, access or URL host, "not read by Delphi"), fenced as bundle data with the bundle's provenance, at the bundle's label and visibility, with no text, no network request and no fetch instruction written by Delphi; identical on installs with and without the declared connector. It changes the retrieval paths, so it needs `eval_before`/`eval_after` or `eval_waived` (`specs/140` §2.4).
