---
state: built
date: 2026-12-02
title: "spec 085's fixed reminder says which boundary holds for which seat, not 'the sandbox' for a harness seat's own shell"
---

Built (AC-4). `STANDING_LIMITS` (`crates/delphi-adapter/src/ipr.rs`) no longer says "work only inside this task's contract and sandbox": it names Delphi's sandbox for Delphi's own shell tool only, a carrier's own shell and file tools in that carrier's sandbox where it is on, and otherwise unsandboxed under Delphi's approval cards. 598 characters, inside spec 085's 600 limit. `specs/085` §3.2, the draft and §6 item 7 amended to match. Test: `ac4_the_reminder_names_which_boundary_holds_for_which_seat_and_never_claims_the_sandbox_for_a_carriers_own_shell` fails on any clause that mentions a sandbox without saying whose and for which tool (the old text fails it). No golden or pack fixture held the text.
