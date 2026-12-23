---
id: rewrite-follow-ups
title: "Agreed fixes that belong outside the chapters"
author: orchestrator
timestamp: 2026-12-23T06:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite]
---

# Agreed fixes that belong outside the chapters

The operator's review agreed to these too. Each is in code, a guide or an old spec, so this draft does not make them. None is done.

| Review id | What to change |
| :-- | :-- |
| g2-f07 | crates/delphi/config.example.toml lines 61-62: delete the `enabled = [...]` line and its "Legacy fallback" comment |
| g2-f14 | the Greek theme's notes under themes/: record the librarian's chosen display name there until the role is built |
| g2-f01 | the chapter has no such banner; remove it from the amendment on who writes what in specs/107 |
| g7-f09 | docs/guides/desktop-app.md, "Revoking" bullet: a revoke cancels the key's running requests; only work past its last check, or an update being applied, runs on. APPB-71 to 74 already say this |
| g7-f12 | comment above app.notes_pin in crates/delphi/tests/app_grants.toml (a gate path): a pin takes a finished reply or a whole document; the daemon refuses passages and typed text. ACT-48 already says this |
| g3-f19 | code comments must change (decline is said never to be read by a decision, for example above `seat_diagnostics` in crates/delphi-engine/src/council.rs); COUN-41 and COUN-42 already state it rightly |
| g3-f05 | the chapter has no such banner; remove both from specs/074-stable-launch-path-and-delphi-connect.md |
| g6-f39 | docs/reference/config.md, row [research.limits] pictures_per_source, pictures_per_run: remove "(a host's run keeps none)". The chapter already says a host run keeps pictures |
| g8-f02 | the diagram is in the source spec 065; the chapter has none and MEM-103 already states the right rule |
| g8-f03 | the `delphi mcp` help text in the code must change; MEM-124 already covers the investigator |
| g8-f45 | docs/xenia/README.md, section "How a message names its tier": remove "(not built yet: spec 001's slice A6-S1)"; the chapter has no such words |
| g1-f10 | code, not the chapter: the header comment and the `read_untrusted` tool description must stop describing the old approval and trust on yes; I did not look up the file |
