---
state: built
date: 2026-12-01
title: "the spawn-site gate scans app/src-tauri/ and lists its four existing sites; specs 111 and 130 corrected in words (AC-12)"
---

Built on 2026-12-01. `crates/delphi/tests/spawn_sites.rs` scans `app/src-tauri/` as well as `crates/`, and `spawn_sites.toml` lists the app's four existing sites: `delphi daemon where` in `locate.rs` (class `probe`) and three hand-offs to the system opener in `lib.rs` (`/usr/bin/open -R` twice, `open` or `xdg-open` once; class `opener`). No site is added. The test `specs_136_ac_12_the_gate_scans_the_app_and_lists_exactly_its_four_sites` holds AC-12, including that a fifth site fails. Spec 111 §2 item 6 and spec 130 §1.1 and AC-9 now say what the app starts.

Not gate-changing since spec 094 §20.4 (2026-12-03): `spawn_sites.toml` merges on the operator's words in chat. Rebuilt on `main` on 2026-12-03 after spec 136 and S1-S5 merged; the app's sites are unchanged. Spec 137 S2b also edits `spawn_sites.toml`; whichever lands second merges `main` in and keeps both entries.
