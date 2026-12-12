---
state: built
date: 2026-12-12
title: "§12.2 (U3b): `delphi connect codex --update`"
---

| Slice | Content | State |
| :-- | :-- | :-- |
| U3b | §12.2: a Codex update row (`codex plugin marketplace upgrade delphi`, template `codex-v1`) under §10.2's consent rules; `CODEX_HOME` passed through and printed in the hashed plan; plain `delphi connect codex` unchanged | built (2026-12-12): fake-CLI tests `spec_074_u3b_*` in `connect_run.rs`, readers in `mcp_check.rs`. Proofs (§12.6) on Codex CLI 0.166.0 in throwaway `CODEX_HOME`s: a branch moved under `ref = "stable"` is followed; with a second locally served marketplace whose branch also moved, `upgrade delphi` moved only Delphi's plugin (0.7.0 → 0.7.1; the other stayed at 1.1.0 though its branch held 1.2.0). Not run: a person at a terminal typing the phrase |
