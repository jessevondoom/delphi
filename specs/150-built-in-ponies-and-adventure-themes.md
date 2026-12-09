---
id: spec-150
title: "Built-in Optional Themes: `ponies` and `adventure`"
author: architect
timestamp: 2026-12-09T15:20:00Z
source_type: user_ratified
confidence: high
status: approved
approved_by: "operator (2026-12-09)"
source_mission: 2026-10-23-foundational-design
tags: [themes, ux, onboarding]
---

# Spec 150: Built-in Optional Themes (`ponies` and `adventure`)

## 1. Purpose

Add two optional built-in theme packs under `themes/` while keeping `greek` as the default theme (`crates/delphi-core/src/theme_names.rs`, `themes/greek/theme.md`):

1. `themes/ponies/theme.md` — themed around *My Little Pony: Friendship is Magic*.
2. `themes/adventure/theme.md` — themed around *Adventure Time*.

Both packs are pure presentation metadata (`specs/001` §6): they supply display names, epithets, voice-only persona lines, and window/team labels for all 13 canonical roles (`orchestrator`, `builder`, `architect`, `investigator`, `scout`, `strategist`, `red-team`, `writer`, `validator`, `messenger`, `administrator`, `assistant`, `advocate`). They never alter role scopes, blind spots, counterweights, or authority.

## 2. Requirements

1. **Default preserved:** `themes/greek/theme.md` and `DEFAULT_THEME_TEXT` remain unchanged; `greek` stays the default theme when no `[theme]` override is configured.
2. **Built-in discovery:** `themes/ponies/theme.md` and `themes/adventure/theme.md` are automatically embedded by `seed::builtin_themes()` (`crates/delphi/src/seed.rs`) with `theme_schema: 1`, `status: active`, and `source_type: user_ratified`.
3. **Schema & voice-only compliance (`crates/delphi/src/theme.rs`):**
   - Each pack declares `labels` (`console`, `narrator`, `agent_team`) and all 13 canonical `roles` (`name`, `epithet`, `persona`).
   - Every `name` and `epithet` is `<= 64` characters; every `persona` is `<= 400` characters and contains zero directive/authority terms (`theme::DIRECTIVE_PATTERNS`).
   - Every `display_name` is distinct and passes `delphi lint` (`REV-ARCH-05` canonical-names check) with zero collisions outside `themes/` and `missions/*/councils/`.
   - Each pack includes a human-facing `Why this figure` rationale table mapping character backstory to the canonical role and its blind spot (never loaded into prompts).
4. **Short `@handle` aliases (`crates/delphi-core/src/theme_names.rs`):**
   - `ThemeResolver` parses optional `aliases: [a, b]` on each role entry in `theme.md` so multi-word character names keep their full display name while short `@handles` (e.g. `@finn`, `@billy`, `@bubblegum`, `@derpy`, `@spike`) resolve case-insensitively to the canonical role ID.
   - `theme::check` validates that every alias is non-empty, `<= 64` characters, and unique across roles in the same theme; `Theme::display_names()` remains unchanged so `REV-ARCH-05` continues checking display names without false-positiving on common prose words.

## 3. Slices

| Slice | Criteria | Files |
| :-- | :-- | :-- |
| S1 | `ThemeResolver` + `theme::parse` support `aliases`; `ponies` and `adventure` packs parse cleanly, are discovered by `seed::builtin_themes()`, `greek` keeps its default names/personas (with optional short `aliases` like `heph`), and gates pass | `crates/delphi-core/src/theme_names.rs`, `crates/delphi/src/theme.rs`, `themes/greek/theme.md`, `themes/ponies/theme.md`, `themes/adventure/theme.md`, `missions/2026-10-23-foundational-design/tracker/149/S1.md` |

## 4. Acceptance Criteria

1. **AC-1:** `seed::builtin_themes()` returns `"greek"`, `"ponies"`, and `"adventure"`.
2. **AC-2:** `theme::parse` accepts both `themes/ponies/theme.md` and `themes/adventure/theme.md` with zero errors, covering all 13 canonical roles and `labels` (`console`, `narrator`, `agent_team`).
3. **AC-3:** `ThemeResolver::from_theme_text` resolves both full display names and short `aliases` (e.g. `@finn`, `@billy`, `@bubblegum`, `@derpy`, `@spike`, `@heph`) case-insensitively to their canonical role IDs.
4. **AC-4:** `themes/greek/theme.md` keeps its default display names, epithets, personas, and pool unchanged, and `greek` remains the default theme (`DEFAULT_THEME_TEXT`).
5. **AC-5:** `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `delphi lint --repo .` pass with zero theme or canonical-name errors.

## 5. Options considered

1. **Conventional (single-word display names only):** Store short handles (`Finn`, `Billy`, `Spike`) directly as `name:` in `theme.md`. *Rejected:* single English words like `Spike` and `Luna` collide with existing prose in `specs/` and `dev/` under `delphi lint` (`REV-ARCH-05`), and lose full character titles (`Finn the Human`, `Princess Bubblegum`). *Test:* `delphi lint --repo .` would fail on existing spec prose.
2. **Constraint-removing (remove `REV-ARCH-05` word check for `themes/`):** Exempt common nouns from `check_names` in `lint.rs`. *Rejected:* weakens `REV-ARCH-05` protection against theme names leaking into governed specifications and code. *Test:* `lint::tests::source_repo_lints_clean` with injected theme-name leaks.
3. **By method — `aliases:` in `ThemeResolver` (chosen):** Keep full, unambiguous character display names (`Finn the Human`, `Spike the Dragon`, `Princess Luna`) in `name:` so `REV-ARCH-05` stays strict, and add optional `aliases: [...]` parsed by `ThemeResolver::from_theme_text` for short `@handle` resolution (`@finn`, `@spike`, `@heph`). *Test:* unit tests in `theme_names.rs` and `theme.rs` verifying both full-name and alias resolution plus `delphi lint --repo .` passing cleanly.
