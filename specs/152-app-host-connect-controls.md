---
id: spec-152
title: "152: Host Connect Controls in Desktop App Settings"
author: architect
timestamp: "2026-12-10T21:22:00Z"
status: approved
approved_by: "operator (2026-12-10)"
reviewed_by: []
source_type: internal_generated
confidence: high
source_mission: 2026-10-23-foundational-design
tags: [app, settings, connect, hosts, ux]
---

# Spec 152: Host Connect Controls in Desktop App Settings

## 1. Scope & Objectives

Expose `delphi connect <host>` (`claude-code`, `agy`, `copilot`, `codex`, `gemini`) inside the desktop app's `Settings -> Connectors & CLIs` Capability Matrix (`specs/151` §2.5), using the same dry-run plan and explicit confirmation-phrase consent model as `delphi connect` (`specs/074`, `specs/110`, `specs/147`).

### 1.1 Non-Goals
- Does not weaken `delphi connect` path/owner checks, binary sha256 verification, or refusal inside agent seats.
- Does not auto-run `connect`, `update`, or `remove` without a fresh `--dry-run` plan and explicit operator confirmation.

### 1.2 Simpler Alternative Considered
- **Alternative:** Show a static "copy command" string only.
- **Why Rejected:** Forces the operator to leave the app for routine host setup/updates when the daemon already computes `--status` and `--dry-run` plans without a TTY.

## 2. Design

1. **Daemon RPCs (`crates/delphi-engine`, `crates/delphi/src/connect_*.rs`):**
   - `app.connect_status` (`read` grant): runs the read-only `--status` check for `claude-code`, `agy`, `copilot`, `codex`, `gemini`, returning status (`configured | missing | stale | incompatible | unknown`), channel, and next action.
   - `app.connect_plan` (`read` grant): runs `--dry-run` for `<host>` + `<connect | update | remove>`, returning the exact `argv`, target paths, binary `sha256`, `plan_blake3`, and required confirmation phrase.
   - `app.connect_run` (`control` grant + `500 ms` click-guard + nonce): executes the exact planned operation only when `plan_blake3` and the operator-typed confirmation phrase match the latest `--dry-run` plan; otherwise refuses and falls back to displaying the CLI command.
2. **UI (`app/src/screens/Settings.tsx`):**
   - Add a `Host Connect` action column (`Connect…`, `Update…`, `Remove…`) on host-capable rows in the Capability Matrix.
   - Clicking an action calls `app.connect_plan` and opens an inline **Dry-Run Plan & Consent** card displaying the exact command, binary digest, target paths, confirmation-phrase input, and `Confirm & Run` (or `Copy CLI Command` when the window lacks `control`).

## 3. Authority

- `app.connect_status` and `app.connect_plan` are read-only (`--status` / `--dry-run`, zero writes).
- `app.connect_run` requires `control`, a matching `plan_blake3`, and the exact confirmation phrase typed by the operator; it re-verifies the host binary digest before exec and refuses inside any agent seat.

## 4. Slices

| Slice | Criteria closed | Files (est.) | Lines (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| S0 | (this spec) | `specs/152-app-host-connect-controls.md` | (docs) | none | none |
| S1 | AC-1, AC-2 | `crates/delphi-engine/src/service.rs`, `crates/delphi/src/connect_cmd.rs` | 150-220 | S0 | none |
| S2 | AC-3 | `app/src/screens/Settings.tsx`, `app/src/bridge*.ts`, `app/test/` | 120-180 | S1 | none |

## 5. Acceptance Criteria

1. **AC-1:** `app.connect_status` and `app.connect_plan` return read-only `--status` and `--dry-run` plans without writing files or spawning host CLIs.
2. **AC-2:** `app.connect_run` refuses without `control`, refuses mismatched `plan_blake3` or confirmation phrase, and executes only the verified fixed `argv`.
3. **AC-3:** `Settings -> Connectors & CLIs` displays `Host Connect` actions in the Capability Matrix and gates `Confirm & Run` on the typed confirmation phrase.

## 6. Verification Plan

| Criterion | How it is verified |
| :-- | :-- |
| AC-1, AC-2 | Rust unit tests in `connect_cmd` / `service` tagged `specs/152 AC-1..AC-2` |
| AC-3 | `app/test/` component test + `npm --prefix app run check` |

## Options considered

1. **Conventional (chosen): Daemon `app.connect_*` RPCs with `--dry-run` plan hash binding.** `app.connect_status` and `app.connect_plan` (`read` grant) inspect host status and compute a `--dry-run` plan + confirmation phrase; `app.connect_run` (`control` grant) executes only when `plan_blake3` and the typed `phrase` match the freshly computed plan. Tested via `delphi-core::app_keys`, `delphi-engine::app_connect`, `delphi::app_grants`, and `app/test/s5_team_settings.test.tsx`.
2. **Remove constraint (skip `plan_blake3` and phrase binding):** Allow `app.connect_run` to run `connect` or `disconnect` directly without a prior `--dry-run` plan hash or typed confirmation. Rejected because mutating host CLI configuration without showing and binding the exact target paths weakens operator review. Tested by asserting `app.connect_run` refuses a missing or stale `plan_blake3` or wrong phrase.
3. **Named method (spawn `delphi connect` directly from the Tauri bridge):** Bypass the daemon socket and spawn `delphi connect` from `app/src-tauri`. Rejected because the app bridge must stay behind `delphi_core::app_keys` grants and `spawn_sites.toml` boundaries. Tested via `spawn_sites` and `app/src-tauri` allowlist tests (`every_method_the_app_can_send_is_on_the_daemons_narrator_allowlist`).
