---
id: spec-151
title: "151: Desktop App Control Evolution (Option B Chrome & 10-Panel UX)"
author: architect
timestamp: "2026-12-10T18:55:00Z"
status: approved
approved_by: "operator (2026-12-10)"
reviewed_by: []
source_type: internal_generated
confidence: high
source_mission: 2026-10-23-foundational-design
tags: [app, ux, tauri, chrome, research, settings]
---

# Spec 151: Desktop App Control Evolution (Option B Chrome & 10-Panel UX)

## 1. Scope & Objectives

Define the target information architecture, window chrome, and 10-panel operator experience for the Tauri + React desktop application (`app/`), advancing the transition begun in `specs/146` where `delphi` opens the desktop app and the legacy `ui/` console is retired once parity closes.

Visual and interactive reference assets committed alongside this spec (non-normative for backend wire formats; normative for layout, grouping, visual hierarchy, and interaction flow):
- Interactive prototype: `specs/assets/151-app-control-evolution/app-evolution-prototype.html`
- Locked Option B dark chrome: `specs/assets/151-app-control-evolution/final_option_b_dark_ui_1796869723893.jpg`
- Option B light chrome study: `specs/assets/151-app-control-evolution/delphi_option_b_light_mockup_1796868983384.jpg`

Builds on `specs/146` (app parity & `ui/` retirement), `specs/149` (live quota meters & quota-aware routing), `specs/056` (model assignment & grades), `specs/143` (single-turn harness bridge), `specs/023` (org bundles), and `specs/001` §6 (theme-only presentation).

### 1.1 Non-Goals
- Does not add new features or layouts to the frozen full-screen console (`ui/`).
- Does not widen daemon or app authority; `◆` ratified config sections and Red actions still require `/ratify` or terminal `delphi chat`.
- Does not implement the future "promote local customization to system defaults" backend workflow (only ensures the UI layer model does not block it).

### 1.2 Simpler Alternative Considered
- **Alternative:** Keep the existing 14 flat tabs in `app/` and only restyle colors and spacing.
- **Why Rejected:** Flat 14-item navigation, dense header controls, and card-boxed text inputs leave the operator unable to scan what needs action (`NOW`) vs. what is reference (`KNOWLEDGE`), audit (`ARCHIVE`), or configuration (`TEAM`/`Settings`).

### 1.3 Options Considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional | Keep 14 flat tabs with a left-side workspace switcher and global jump bar | Usability walkthrough on navigation depth and header density |
| B | constraint removed (remove 1:1 CLI-to-UI screen mapping) | Group the 14 views into 4 collapsible sidebar groups (`NOW`, `KNOWLEDGE`, `ARCHIVE`, `TEAM`) + `Settings`, move workspace switcher top-right, and unify research/settings sub-views | Walkthrough across all 10 panels + WCAG AA contrast check in dark/light themes |
| C | floating dock (unconventional) | Replace sidebar with a floating bottom command dock and modal overlays | Tested in local mockup round; rejected for hiding persistent navigation state |

Chosen: **Option B**, because it reduces top-bar clutter (removing the redundant global jump bar in favor of Research's front-page search and widening the top-right workspace switcher) while keeping every destination one click away. Flagged by guard: none.

## 2. Design

### 2.1 Window Chrome, Palette & Input Language (`app/src/theme.css`, Chrome)
1. **Unified `52px` titlebar:** Left side holds the 6 canonical role dots, compact `delphi` wordmark, and sidebar collapse toggle; right side holds the wide `[ <workspace> ▾ ]` project switcher and a single daemon health indicator dot.
2. **Collapsible 4-group sidebar:**
   - **NOW:** `Chat`, `Decisions` (with badge count), `Councils`
   - **KNOWLEDGE:** `Research`, `Missions`, `Work Output`
   - **ARCHIVE:** `History`, `Handoffs`
   - **TEAM:** `Agents & Skills`
   - **Footer:** `Settings`
3. **Theme & Contrast:** Support Dark (`#1a1816`) and Light (`#f7f5f2`) modes. Light-mode role labels MUST use WCAG AA darkened hues rather than raw dark-mode hexes.
4. **Recessed Input Visual Language:** Text inputs, search bars (`.search-wrap` with leading icon), and scratchpad textareas MUST use recessed surfaces (`--field-bg`, `--field-border`, inset shadow, blue focus ring) so interactive inputs are visually distinct from content cards and filter chips.

### 2.2 NOW Panels (`Chat`, `Decisions`, `Councils`)
1. **`Chat`:** SMS/group-text layout — operator messages right-aligned, agent replies left-aligned under their active theme header + role/host subtitle, and compact expandable tool-check pills (`Ran N checks · Show details ▸`). No raw thinking output or "external/untrusted" noise labels on normal inbound turns.
2. **`Decisions`:** Split inbox filtering Approvals (`CANNOT BE UNDONE`), reversible Lessons, and Source approvals with daemon-verified command preview and `Deny / Defer / Approve & Execute`.
3. **`Councils`:**
   - **Front page:** Search + `All / Active / Decided` pills separating **Ongoing Council (Live Ephemeral State)** from **Saved Council Records** (showing dissent/Minority Report badges).
   - **Live Ongoing Council (ephemeral):** Shows Round 2 cross-examination in progress, per-seat live status, seat-to-seat debate feed, and unsealed Round 1 blind stances.
   - **Saved Council Summary:** Shows Question & Criteria, Seated Roles, **Ruling Card (Verdict)**, dedicated **Verbatim Minority Report & Objections** card (unresolved dissent verbatim + resolved Round 2 objections), and expandable **Round 1 & 2 Log**.

### 2.3 KNOWLEDGE Panels (`Research`, `Missions`, `Work Output`)
1. **`Research` (Personal Wikipedia):**
   - **Front page:** Prominent recessed search bar, **Bookmarked Pages** (live-synced with article `☆ Bookmark` / `★ Bookmarked` toggles), **Featured Encyclopedia Articles**, and **Topics & Knowledge Sources** including mounted **Org Bundles** (`specs/023`) as first-class knowledge sources.
   - **Topic & Article Navigation:** No assumed-hierarchy back button; top breadcrumb trail (`Research › <Topic> › <Page>`) is clickable at every level to browse pages at that topic level.
   - **Encyclopedia Pages:** Support inline `<figure>` image assets, sticky right-hand provenance sidebar (`wiki-infobox` with `Vetted` status, metadata, `Vouched by`, and `Contents`), clickable internal Markdown/spec links opening in an **in-app Markdown Reader**, and external URLs (`↗`) opening in the system browser.
   - **Subtle Section Expansion:** Each `<h2>` header carries a low-contrast `+` icon that reveals `"Expand this section"` on hover and opens a Delphi dispatch card routing broad synthesis/source sweeps to `scout` or targeted code/runtime deep-dives to `investigator`.
2. **`Missions`:** Mission list opening into a **Mission Notebook** focused on human continuity: **Human Intent & Why**, **Guardrails & Non-Goals**, **Where We Left Off**, linked **Workstreams**, an editable **Operator Scratchpad**, and `Continue in Chat`.
3. **`Work Output`:** Deliverable cards with inline screenshot thumbnails for image mockups, clicking through to an inline image review view (`Open Original`, `Approve Direction`), while interactive HTML deliverables open in the system browser and Markdown briefs open in `Research`.

### 2.4 ARCHIVE & TEAM (`History`, `Handoffs`, `Agents & Skills`)
1. **`History` & `Handoffs`:** Preserve read-only audit log (`History`, excluded from export) and pointer-based `Handoffs` split view with `Resume in Chat`.
2. **`Agents & Skills`:**
   - **Overview:** Lists all 13 canonical roles (showing default skills, authorized count, restricted count, and lessons) plus the full skills catalog split into **Local Instance & Org Bundle Skills** above **System Skills**, with `All / Local Instance / Org Bundle / Markdown + Tools / Markdown-only` filters and recessed search.
   - **Agent Detail:** Unboxed inline prose overview (`15px`, `72ch`) describing purpose, skillset, and how the role differs from sibling roles; **LOCAL CUSTOMIZATIONS, LESSONS, AND SKILLS** section (showing Local Instance and Org Bundle layers, with a non-blocking `Candidate for system` tag on local items); **Open & System Lessons**; skills matrix split into **Loaded by Default**, **Authorized Skills** (with layer badges), and **Not Allowed**; plus agent-level **`Teach Lesson`** routing through `orchestrator` so it can check the Rule of 25 and prompt to apply across sibling roles.
   - **Skill Detail:** Shows layer (`Local Instance`, `Org Bundle`, or `System`), hardening badge (`Markdown + Tools` vs. `Markdown-only`), deterministic tools/templates backing it, and rendered `SKILL.md` instructions.

### 2.5 `Settings` (Central Interface to `config.toml`)
Four sub-tabs providing a central interface to `$DELPHI_HOME/workspaces/<name>/config.toml`:
1. **`Connectors & CLIs`:** Side-by-side **Model & Host Capability Matrix** comparing every CLI and endpoint (`claude`, `agy`, `copilot`, `codex`, `gemini` CLI, `anthropic-api`, `gemini-api`, `local-ollama`) across **Host**, **Seat**, and **Bridged** (`✓` / `~` / `—`), plus Keychain credential references and `[connectors.*]` MCP connectors.
2. **`Routing & Quotas`:** Live consumption and remaining allowance meters (`oauth` / `gh` `quota_source`, `[bridge.limits]` ledger, API spend) alongside `[routing]` and `[budget]` controls (`assignment`: `static` | `discovered`, `enable_dynamic_scaling`, `cross_provider_builder_critic`, `max_cost_class ◆`, `single_call_harness`, `mission_budget_usd`, and `emergency_endpoint`).
3. **`Workspace & Theme`:** Window appearance (`Dark` / `Light`), `[theme] name` (`greek`, `ponies`, `adventure`), reduce motion, `[privacy] default_mode`, and narrowing-only daemon guardrails.
4. **`config.toml`:** Live-synced TOML preview marking `◆` ratified sections, with `Run delphi doctor` and `Propose Ratified Changes (◆)` actions.

## 3. Authority

1. Window appearance and reduce-motion settings apply locally to the app window only (`specs/146`).
2. Daemon guardrails in `Settings` are narrowing-only; widening authority, unquarantining roles, or ratifying `◆` config sections MUST continue to route through `/ratify` or terminal `delphi chat`.
3. External URLs (`↗`) open in the system browser only on explicit operator click; internal Markdown/spec links render in-app without executing code.

## 4. Slices

| Slice | Criteria closed | Files (est.) | Lines (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| S0 | (this spec + reference assets) | `specs/151-app-control-evolution.md`, `specs/assets/151-app-control-evolution/*` | (docs/assets) | none | none |
| S1 | AC-1, AC-2 | `app/src/theme.css`, `app/src/App.tsx`, `app/src/components/Chrome.tsx` | 250-350 | S0 | none |
| S2 | AC-3, AC-4 | `app/src/views/Chat.tsx`, `app/src/views/Decisions.tsx` | 250-350 | S1 | none |
| S3 | AC-5, AC-6 | `app/src/views/Councils.tsx`, `app/src/views/Missions.tsx` | 250-350 | S1 | none |
| S4 | AC-7, AC-8 | `app/src/views/Research.tsx`, `app/src/views/WorkOutput.tsx` | 300-400 | S1 | none |
| S5 | AC-9, AC-10 | `app/src/views/AgentsSkills.tsx`, `app/src/views/Settings.tsx` | 300-400 | S1 | none |

## 5. Acceptance Criteria

1. **AC-1:** `app/` implements the `52px` unified titlebar, top-right workspace switcher, single live indicator, and collapsible 4-group sidebar (`NOW`, `KNOWLEDGE`, `ARCHIVE`, `TEAM` + `Settings`) in both Dark and Light modes with WCAG AA light-mode role contrast.
2. **AC-2:** All text inputs, search bars, and scratchpad textareas use the recessed input tokens (`--field-bg`, `--field-border`, inset shadow, focus ring) distinct from cards and filter chips.
3. **AC-3:** `Chat` renders right-aligned operator bubbles, left-aligned role bubbles under active theme headers, and expandable tool-check pills without thinking noise.
4. **AC-4:** `Decisions` provides the split inbox for Approvals, reversible Lessons, and Sources with daemon-verified command preview.
5. **AC-5:** `Councils` provides the front page (`All / Active / Decided`), live ephemeral Round 2 debate view, and saved Council summary with Verdict, Verbatim Minority Report & Objections, and expandable Round 1 & 2 log.
6. **AC-6:** `Missions` opens into a Mission Notebook containing Human Intent, Guardrails, Continuity, Workstreams, and an editable Operator Scratchpad.
7. **AC-7:** `Research` opens to a searchable front page with Bookmarked Pages and Org Bundle sources, clickable level-based breadcrumbs, Personal Wikipedia articles with floating provenance sidebar and inline figures, in-app Markdown rendering vs. external browser links, and hover `+ Expand this section` dispatch to `scout` or `investigator`.
8. **AC-8:** `Work Output` renders inline image thumbnails and an inline image review sub-view while opening HTML deliverables in the browser.
9. **AC-9:** `Agents & Skills` lists all 13 roles and all skills (`Markdown + Tools` vs. `Markdown-only`; `Local Instance` / `Org Bundle` / `System`), unboxed agent prose overviews, `LOCAL CUSTOMIZATIONS, LESSONS, AND SKILLS`, and agent-level `Teach Lesson` via `orchestrator`.
10. **AC-10:** `Settings` renders the 4-tab central `config.toml` interface including the Host/Seat/Bridged Capability Matrix, live consumption meters (`specs/149`), routing controls, and live `config.toml` preview with `◆` ratification boundary.

## 6. Verification Plan

| Criterion | How it is verified |
| :-- | :-- |
| AC-1..AC-10 | `app/` TypeScript + Vite build (`npm run build`), Vitest component/state tests tagged `specs/151 AC-n`, and manual visual comparison against `specs/assets/151-app-control-evolution/app-evolution-prototype.html` |
| Spec & repo gates | `delphi check spec specs/151-app-control-evolution.md`, `delphi specs compile`, `delphi lint --repo .` |

## 7. What Is Not Verified
- Live Tauri IPC wiring for the ephemeral Round 2 Council debate stream and `Settings` `config.toml` diff/ratification bridge are not yet implemented in `app/`; S1–S5 will verify them against the daemon.

## 8. Decisions for the Operator

| OD | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | Should `ui/` deletion happen in a follow-up PR after S1–S5 close `specs/146` parity? | Yes — keep `ui/` untouched in S1–S5 and delete in one dedicated PR once parity closes | proposed: yes | none |

## 9. Amendment 151-A1: conformance to the prototype (2026-12-11)

**Status: draft.** Asked for by the operator on 2026-12-11 in a host session, after they found the built app "far off" from this spec's prototype. A draft is a proposal: the parts below that change §2 or §5 bind only once the operator approves this amendment. Fix slices that bring the app to §2 *as already approved* (§9.4) do not wait for it. Written by the orchestrator's host session from an `architect` audit and a `strategist` plan (2026-12-11); no Council has read it. It changes no authority, gate or permission.

### 9.1 Why

S1-S5 were recorded built on 2026-12-10, but no slice record shows the manual visual comparison §6 requires. A side-by-side capture of the prototype and the built app (fixture data, all ten panels) shows the app kept the spec 111 page shapes and took only the names. Every screen lacks the prototype's three shared pieces (the bordered view header, the centred reading column, the split inbox). The sidebar has no icons, and Chat carries a right rail the prototype does not have. Several screens open on the wrong view (Councils opens a council's detail, Settings opens on its third tab). Settings prints a fixed `config.toml` labelled as the source of truth. The spec's §4 also names files that do not exist (`app/src/views/*`).

### 9.2 Resolutions of text against prototype (operator, 2026-12-11)

1. **Work Output sits under ARCHIVE**, as in the prototype and the locked dark mockup. §2.1 item 2 now reads: **KNOWLEDGE:** `Research`, `Missions`; **ARCHIVE:** `Work Output`, `History`, `Handoffs`. AC-1 follows.
2. **Chat has no right rail.** The agent roster's live status moves to `Agents & Skills`. The count of decisions waiting moves to the `Decisions` badge. A waiting entry in the Chat stream keeps its inline `Open the card`. The composer and the running-tasks strip with Stop (`specs/138a` §2.3, §2.5) move to Chat, under the stream. No answering path for a Red card is removed: Decisions answers every card in its split detail.
3. **The sidebar holds only the four groups and Settings.** The per-Council list under the groups is removed; the Councils front page lists them (§2.2 item 3).
4. **Titlebar words the prototype has no slot for stay, but move.** The cross-workspace waiting total (`specs/138a` §2.4 item 3) becomes a badge on the workspace switcher. The connection words (`specs/120` §6 item 2) show beside the live dot only when the window is not attached, not paired, or read-only; otherwise they are the dot's tooltip.

### 9.3 Panels the daemon cannot fill yet

The operator's answer: draw the prototype's layout, and where no daemon read supplies the data, say so in place ("Not live yet" or "Not recorded for this mission"). **No panel shows invented or hard-coded values as if they were the operator's**: the fixed `config.toml` text and the fixed capability table are removed or labelled as reference. §7 gains, as not wired: per-role skill, lesson and authorization counts and tier; a skill's hardening (`Markdown + Tools` / `Markdown-only`); quota meters (`specs/149`); the `[connectors.*]` read; a mission's intent, guardrails and workstreams; a "featured" flag for articles; the capability matrix's live status column; the Council dissent count if `OState.councils` lacks it.

### 9.4 Fix slices and errata

- **§4 errata.** The screens are `app/src/screens/{Activity,Work,Council,Missions,Encyclopedia,Output,Team,Settings}.tsx`, not `app/src/views/*`.
- **Fix slices `S1-fix` … `S5-fix`** close the same criteria as S1-S5 against §2 as approved (prototype normative for layout, grouping, hierarchy and flow), plus §9.2 and §9.3 once this amendment is approved. Each fix slice's record carries its screenshot comparison. S1-S5's records stay as they are.
- **Fixture data** for missions, history and handoffs is added, so those panels can be compared at all.

### 9.5 New criterion

**AC-11:** `app/dev/visual-check.mjs` builds the app with fixture data, captures the prototype and the app panel by panel in dark and light, writes the pairs side by side, and checks the structure that must hold: the 52px titlebar; four sidebar groups with icons; Settings opens on `Connectors & CLIs`; Councils opens on its front page; operator chat bubbles on the right; inputs using the recessed tokens. It uses no new npm dependency and compares no pixels. A spec 151 slice is recorded built only with its output attached. §6 gains a row: `AC-11 | node app/dev/visual-check.mjs, its pairs attached to the slice record`.

### 9.6 Decisions for the operator

| OD | Question | Recommendation | Blocks |
| :-- | :-- | :-- | :-- |
| OD-2 | Approve 151-A1 (§9.2, §9.3, AC-11) | Yes | §9.2 item 1 (Work Output move) and AC-11 |
| OD-3 | Badge `Councils` with its live count, as the app does today, or badge only `Decisions`, as the prototype does | Only `Decisions` | none |
