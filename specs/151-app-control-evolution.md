---
id: spec-151
title: "151: Desktop App Control Evolution (Option B Chrome & 10-Panel UX)"
author: architect
timestamp: "2026-12-10T18:55:00Z"
status: approved
approved_by: "operator (2026-12-10); amendment 151-A1 (§9): operator (2026-12-11); amendment 151-A2 (§10): operator (2026-12-11); amendment 151-A3 (§11): operator (2026-12-11); amendment 151-A4 (§12): operator (2026-12-12, PR #1147, \"approve 1147, OD-9 yes, the strategist-seat read counts\"); amendment 151-A5 (§13): operator (2026-12-15, PR #1238, \"yes approve 151-A5 and waive review\"); amendment 151-A6 (§14): operator (2026-12-23, PR #1429, at 791febf80, \"Approve all three, merge 1429, 1437, 1436 and 1435\"); erratum 151-A6-E1 (§15), OD-13 (a): operator (2026-12-24, PR #1444, at 903cf0c4d, \"approve and merge 1440, 1441, 1442, 1443 and 1444, colours and fonts\"); erratum 151-A6-E2 (§16), OD-14 (a), OD-15 (a): operator (2026-12-24, PR #1454, at a994be002, \"approve both, merge 1453 and 1454 once checks pass\"); erratum 151-A6-E3 (§17), OD-16 (a): operator (2026-12-24, PR #1468, at bcbd9cdac, \"yes it's approved, follow your recommendation on connect. merge 1468\"); erratum 151-A6-E4 (§18), OD-17 (a): operator (2026-12-24, PR #1474, at 0be3ec465, \"approve with the status column in 0.7.6, merge 1474\")"
reviewed_by: []   # §1-§8: no review cited (approved 2026-12-10). §9 (151-A1): cross-family read by ask_family, gemini-4-carbon-medium via agy, strategist seat asked red-team questions, two passes 2026-12-11 (no committed record: specs/153 R1); plus strategist and red-team host subagents (homogeneous). Findings on PR #1116.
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

**Status: approved by the operator, 2026-12-11.** Their words, verbatim, answering whether the cross-family read counts: "Counts; approve A1 (Recommended)". Reviewed on 2026-12-11 by a cross-family read (`ask_family`, gemini-4-carbon-medium through agy; the seat was `strategist`, as `ask_family` seats always are, and was asked the `red-team` questions; two passes, the second reading §9 itself) and by `strategist` and `red-team` host subagents of the author's family. The read is accepted by the operator as meeting their review rule for this amendment, with that caveat; it leaves no committed record (`specs/153` slice R1). Asked for by the operator on 2026-12-11 in a host session, after they found the built app far from this spec's prototype. Written by the orchestrator's host session from an `architect` audit and a `strategist` plan. It adds no method, grant, gate or permission. With this approval, the parts marked *proposed* below bind as well.

### 9.1 Why

The operator, 2026-12-11, verbatim: "the 151 spec and implementation are far off".

S1-S5 were recorded built on 2026-12-10, but no slice record shows the manual visual comparison that §6 requires. A side-by-side capture of the prototype and the built app (fixture data, all ten panels) shows the app kept the spec 111 page shapes and took only the names.
- Every screen lacks the prototype's three shared pieces: the bordered view header, the centred reading column and the split inbox.
- The sidebar has no icons, and Chat carries a right rail that the prototype does not have.
- Two screens open on the wrong view: Councils opens a council's detail, and Settings opens on its third tab.
- Settings prints a fixed `config.toml` and labels it the source of truth.
- §4 names files that do not exist (`app/src/views/*`).

### 9.2 Resolutions of text against prototype

**Decided by the operator on 2026-12-11.** These are their verbatim answers to four questions:
- Work Output: "ARCHIVE".
- The Chat rail: "Move it". The option read: drop the rail from Chat, the agent list moves to Agents & Skills, the waiting count becomes the Decisions badge, an inline 'Open the card' link stays in the chat stream.
- Unwired panels: "Show, marked 'not live'".
- This amendment: "Yes, draft 151-A1".

That covers item 1, the parts of item 2 named in the rail answer, and §9.3. The answers were given in the orchestrator's host session and copied here by that session; nothing machine-checks that they are the operator's (the gap `specs/153` addresses), so the operator's approval of this amendment is also their confirmation of these quotes. **Proposed by this amendment**, binding only through OD-2: the composer and Stop placement in item 2, item 3 and item 4.

1. **Work Output sits under ARCHIVE**, as in the prototype and the locked dark mockup. §2.1 item 2 reads: **KNOWLEDGE:** `Research`, `Missions`; **ARCHIVE:** `Work Output`, `History`, `Handoffs`. AC-1 follows.
2. **Chat has no right rail.**
   - The roster's live status moves to `Agents & Skills`; where `observe.state` gives no per-role state, that screen says so.
   - Every card kind that `waiting(state)`, `state.approvals`, the fetch list and the source-card list can hold has a row in Decisions, with `Open the card` and an answer control in the detail.
   - The `Decisions` badge counts every waiting card of every one of those kinds. A count the daemon cannot give is shown as `?`, never `0`. `Decisions` is the only count badge in the sidebar; `Councils` shows only the live indicator of §9.6 (OD-3).
   - While the sidebar is collapsed, the sidebar toggle in the title row carries the same `Decisions` count, so a waiting card is never out of sight.
   - In the Decisions list, a "N new: show" holder names how many of the new cards are Red ("2 new, 1 Red: show"). A Red card's row and detail show when it expires. `Defer` only moves a card down the operator's own list; it never extends the daemon's expiry, and a card that times out is denied (GOVERNANCE.md §5.4).
   - A waiting entry in the Chat stream keeps its inline `Open the card`.
   - The steady-list rules of `specs/138b` AC-18 apply unchanged to the Decisions list: cards never move under the pointer, new ones wait behind "N new: show", and an answered one stays marked.
   - Parity (`specs/146`): row 44 stays closed by the roster in Agents & Skills and `usage.get`, and row 18 by Decisions and the inline `Open the card`.
   - The rail is removed only after an app test shows a waiting card of each kind opened from Decisions, and one opened from its stream entry.
   - *Proposed:* the composer and a running-tasks strip with Stop (`specs/138a` §2.3, §2.5) sit in Chat under the stream. The Work view of 138a §2.4 item 1 keeps every field and stays one click from the strip, and Stop all keeps its confirmation (138a OD-7). This is layout only.
3. *Proposed:* **the sidebar holds only the four groups and Settings.** The per-Council list under the groups is removed; the Councils front page lists them (§2.2 item 3).
4. **The titlebar keeps its required words.** Keeping them is required by specs 120 and 138a, not proposed; only their restyling is *proposed*.
   - The connection words stay in the title row as small text beside the live dot, at the same contrast as body text and never truncated (the grants wrap or shorten to their names, never to an ellipsis) (`paired · <grants>` / `read-only` / `not attached`), with the grants also in `aria-label`, as `specs/120` §6 item 2 requires. The prototype's lack of a slot does not override another approved spec.
   - The cross-workspace waiting total (`specs/138a` §2.4 item 3) becomes a badge on the workspace switcher, which is in the title row. It keeps the `not checked` state (never `0`).

### 9.3 Panels and controls the daemon cannot serve yet

The operator's answer is to draw the prototype's layout and say in place where no daemon read supplies the data. Each panel or section is in exactly one state:

| State | Meaning |
| :-- | :-- |
| `live` | A daemon read serves it. |
| `not wired` | No daemon read exists; the item is named in §7. |
| `unavailable` | The read failed, or the daemon is older than the app. |
| `reference` | Static text about Delphi itself (what a setting means, what a host can do), never styled as data, never carrying a count or a status chip, and never standing in for the operator's own data: a panel about the operator's missions, sessions, config or quotas is `live`, `not wired` or `unavailable`, never `reference`. |

Rules for every panel and control:
- **Numbers, chips and rows come only from a daemon read.** The fixture supplies data only in a browser or dev build, under a persistent `FIXTURE DATA` banner. The Tauri app never selects the fixture bridge, and an app test asserts that path.
- **A control with no daemon method is drawn disabled with `Not live yet`**, never as an enabled button that does nothing. That covers Teach Lesson, `+ Expand this section` routing, `Approve Direction`, Bookmark, scratchpad sync, the routing and theme controls, `Run delphi doctor`, `Propose Ratified Changes` and `Resume in Chat`, where no method exists for them.
- **Fix slices add no app method, no grant (`crates/delphi/tests/app_grants.toml`) and no daemon read.** A missing read or write is built under its own spec (149, 138a and the others).
- **Removing the fixed `config.toml` text and labelling the fixed capability table as reference do not wait for approval:** §2.5 item 4 already requires a live-synced preview. Settings still only narrows; ratification stays at `/ratify` or the terminal (§3).
- **The `Agents & Skills` filters follow §2.4 item 2.** `Markdown + Tools` and `Markdown-only` show `Not live yet` until the hardening field is served.

§7 gains these as not wired:
- per-role skill, lesson and authorization counts, and tier
- a skill's hardening
- quota meters (`specs/149`)
- the `[connectors.*]` read
- a mission's intent, guardrails and workstreams
- a "featured" flag for articles
- the capability matrix's live status column
- the Council dissent count, where `OState.councils` lacks it
- per-role live state, where `observe.state` lacks it
- the write paths in the second rule above

### 9.4 Fix slices and errata

- **§4 errata.** The screens are `app/src/screens/{Activity,Work,Council,Missions,Encyclopedia,Output,Team,Settings}.tsx`, not `app/src/views/*`; the shared chrome is `app/src/components/Chrome.tsx` and `app/src/App.tsx`.
- **Fix slices `S1-fix` … `S5-fix`** close the same criteria as S1-S5 against §2 as approved, in which the prototype is normative for layout, grouping, hierarchy and flow.
  - Each is claimed (`forge claim 151 S<n>-fix`) and recorded in `tracker/151/S<n>-fix.md`, with the trailer `Implements-Spec: specs/151-app-control-evolution.md`.
  - Bundles follow AGENTS.md: the same spec, at most 5 slices and about 1,200 lines, each slice its own commit passing the gates.
  - A fix slice built before OD-2 builds none of the *proposed* parts of §9.2 and says so in its record.
  - S1-S5's records each gain one prose line naming their fix slice; their state does not change.
- **Missions, History and Handoffs** are compared against a real daemon in a scratch `--home <tmpdir>` with invented sessions, not against the browser fixture: the fixture keeps holding no private records (`specs/111`). Operator, 2026-12-11, verbatim: "Real scratch daemon (Recommended)".
- **One unified title bar** needs the window to be draggable from the app's own bar, which needs the `core:window:allow-start-dragging` capability; `specs/138a` AC-5 allows the app only the event capability. Until a `specs/138a` amendment grants exactly that one capability, the system title bar stays (title hidden) above the 52px bar. The operator chose the grant on 2026-12-11.
- The browser-dev fixture import bug in `app/src/bridge.ts` belongs to spec 111 and is fixed in its own pull request.

### 9.5 New criterion

**AC-11:** `app/dev/visual-check.mjs` builds the app with fixture data, captures the prototype and the app panel by panel in dark and light, and writes the pairs side by side to an ignored directory outside `app/src`.

It checks this structure:
- the 52px titlebar
- four sidebar groups, each item with an icon
- Work Output under ARCHIVE
- Settings opens on `Connectors & CLIs`
- Councils opens on its front page
- Chat has no right rail, and operator bubbles sit on the right
- inputs use the recessed tokens
- the connection words are present in the title row in the read-only and paired states, and the `FIXTURE DATA` banner is present
- with the sidebar collapsed, the waiting count is visible in the title row
- in each fixture state, every waiting card is reachable from Decisions

It runs these fixture states: zero cards, one card of each kind, 50 cards, a 120-character summary, disconnected, and read-only.

What it does not do:
- It compares no pixels, adds no npm dependency, makes no network call beyond its local server, and writes nothing else.
- It is not a CI check; wiring it into CI is its own pull request, since `.github/` is gate-changing.
- Without Chrome it exits non-zero and names the reason.

It is necessary, not sufficient. A spec 151 slice is recorded built only when its record lists the structural results, the pull request carries the image pairs, and the record also carries one capture against a real daemon (a scratch `--home <tmpdir>`) and the operator's own comparison note. No PNG is committed.

§6 gains the row `AC-11 | node app/dev/visual-check.mjs; results in the slice record, pairs on the pull request, one real-daemon capture`.

### 9.6 Decisions for the operator

| OD | Question | Recommendation | Blocks |
| :-- | :-- | :-- | :-- |
| OD-2 (answered: approved 2026-12-11, above) | Approve 151-A1: the *proposed* parts of §9.2, §9.3 and AC-11. Spec 151 has `reviewed_by: []`, so approval cites a cross-family `red-team` read or quotes the operator's waiver | Yes, with a cross-family read | §9.2 item 1 (the Work Output move), the *proposed* items, AC-11 |
| OD-3 | Badge `Councils` with its live count, as the app does today, or badge only `Decisions`, as the prototype does | Only `Decisions` | none |

**OD-3 answered by the operator, 2026-12-11.** First answer (verbatim: "approve all recommendations"): only `Decisions` carries a count badge, provided a Council verdict waiting on the operator's `Choose & Follow` shows as a Decisions row. Refined the same day (verbatim): "show only live councils in the council badge, and maybe let it fade in/out to show it's a live action not a static count... more of a working indicator. i'm happy if @[architect] wants to think and pose an alternative suggestion". So: `Decisions` keeps the needs-you count badge. `Councils` carries no count badge: while at least one Council is in round 1 or round 2 it shows a 7px `--live` dot that fades slowly between full and 35% opacity (2.4 s, ease-in-out, alternating); with none live it shows nothing, never `0`. Under reduce motion (the bridge's flag, the workspace's `/reduce-motion` or the system setting) the dot is solid and still. The number of live Councils is in the item's accessible name ("2 councils in session") and tooltip, never announced. An escalated Council or a verdict waiting on `Choose & Follow` is a Decisions row, never the dot. The operator chose this form on 2026-12-11 ("Plain fading dot") over a dot with a dim count and a breathing ring on the icon. The fix slice that changes the sidebar badges first confirms a Council verdict waiting on `Choose & Follow` is a Decisions row, or adds it, and says which in its record.

## 10. Amendment 151-A2: what the build of 151-A1 found (2026-12-11)

**Status: approved** by the operator on 2026-12-11 (verbatim: "approve 151-A2 and merge 1127"), after the reads recorded in §10.6; OD-4 as recommended. Written by the orchestrator's session from the reports of the builders of S2-fix to S5-fix (#1125, #1126) and one operator decision. Under spec 153's rule as applied by hand, it needed a cross-family `red-team` read and a strategist read before approval; both are recorded in §10.6.

### 10.1 Operator decision: badge-only avatars

The operator, 2026-12-11 (verbatim): "i don't think we need to larger sizes of avatars now — they don't appear in any of the mockups for the app so can we remove those tests and go badge-only moving forward?" and then "the chat window does introduce new squares with faces — would we lose that in a badge-only rule? please make sure we do not".

1. The app draws a role only as its chip: three face cells on a plate of the role's colour (`Plate` and `Agent` in `app/src/Badge.tsx`), wherever an agent appears, Chat included. The seven-cell mascot is gone from the app (#1125).
2. The mascot fields (`mascot`, `mascot_face`, `crown`) stay in `avatar.rs`'s `ui_spec()` and in `app/src/avatar-spec.json` until `ui/` is deleted, because the frozen console still draws them and `avatar.test.tsx` pins the app's table to the console's. Dropping them and loosening that pin is proposed for spec 146 R1, through spec 146; this amendment does not bind spec 146.

### 10.2 Corrections to the text

1. **Agents & Skills lists 13 roles, not 14.** `info.roles` holds 14 because it includes `operator`, which is the human, not an agent. §2.4's "all 13 roles" means `info.roles` without `operator`.
2. **Decisions is the only count badge** (§9.2 item 2). The Research `pending_proposals` badge is removed.
3. **The skill layer is read from the served path.** Agents & Skills shows Local Instance for a skill under `skills/custom/`, Org Bundle under `bundles/`, and System otherwise: the path is daemon data and the folders are the fixed layout of a Delphi home, so nothing is invented. §7 gains: "a per-skill layer field: not served; the app reads it from the indexed path."

### 10.3 Amends §9.5: conformance is recorded apart from `built`

`forge finish` accepts only `built` for a finished slice, and S1-fix to S5-fix merged (#1119, #1125, #1126) before their real-daemon captures and the operator's comparison notes existed. So §9.5's "recorded built only when …" is replaced, for fix slices, by: a fix slice's record says `state: built` and carries a second line, `conformance: owed: real-daemon capture, operator comparison note`. AC-11 is not met, and S1 to S5 are not conformant, until that line reads `conformance: met`. A pull request of a fix slice repeats the owed line in its body.

### 10.4 Open: a verdict waiting on Choose & Follow

The operator's OD-3 answer (§9.6) took the count badge off `Councils` "provided a Council verdict waiting on `Choose & Follow` shows as a Decisions row". That row cannot be built yet: `observe.state` does not say whether a verdict was followed, and a fix slice may add no daemon read (§9.3). Until a "verdict followed" read is built under its own spec, it is `not wired`, and §7 gains: "a 'verdict followed' field on a Council: not served." OD-4 asks the operator how to hold the condition meanwhile.

### 10.5 Follow-up slice S6-fix

#1126 kept the roster under Chat's Work view while #1125 was open; Agents & Skills now carries it. Removing the Chat copy is slice S6-fix, recorded in `tracker/151/S6-fix.md`, built after spec 146's P6 merges because P6 edits the same files. 151-A1 is not complete until S6-fix lands.

### 10.6 Decisions and reviews

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-4 | Until a "verdict followed" read exists, does `Councils` stay without a count badge (the OD-3 condition waived for now), or does it get its live count back? | Stay without: the live dot already says a Council is running, an escalated Council is a Decisions row, and a verdict the operator has not followed is visible on the Council's own page. Revisit when the read is built. |

Reviews of this draft, 2026-12-11: a cross-family read (gemini-4-argon via `ask_family`, strategist seat asked red-team questions) returned `changes`; a strategist scope read in the host returned `changes`. Both found the OD-3 condition dropped (now §10.4 and OD-4) and §9.5 weakened (now §10.3, with the owed line); the strategist found two wording overreaches (fixed in 10.1 item 2, and a correction removed); the cross-family read asked for S6-fix to be tracked (§10.5) and for the skill layer to be `not wired` (not adopted: the path is served data, §10.2 item 3).

A second cross-family read of the revised text (gemini-4-argon) returned `accept`.

**OD-4 answered by the operator, 2026-12-11** (verbatim: "approve 151-A2 and merge 1127"): as recommended.

## 11. Amendment 151-A3: leftover prototype elements (2026-12-11)

**Status: approved** by the operator on 2026-12-11 (verbatim: "yes to your recommendations. go"), after the reads in §11.8 and a second cross-family read that accepts; OD-5, OD-7 and OD-8 as recommended. Written by an `architect` host subagent for the orchestrator's session, from a gap audit of the prototype against §2, §9, §10, specs 138a, 138b, 146 and `app/src`. Revised once after two reads (§11.8). It adds no app method, no grant and no daemon read.

The operator, 2026-12-11, verbatim: "drop the pin notebook and approve direction button for now. you can also remove the @-pills (though i'd love to see @ autocomplete), record the builder choices, go with the newer spec for any conflicts and build the "teach lesson" as it appears in the prototype, and finally are there any of the data-dependent iteams we could build?"

### 11.1 Dropped, for now

1. **`Pin Notebook`** (Missions notebook) and **`Approve Direction`** (Work Output's picture view) are removed, not drawn as `Not live yet`. §2.3 items 2-3 and §9.3's list lose them.
2. **The `@`-handle pills** under the Chat composer are not built. The app has none today, and the composer keeps its `To` role picker (`Work.tsx`, 138a D2).
3. *Proposed* (OD-5; the operator "would love to see" it): **`@` autocomplete** in the composer. Pure app work.
   - **When it opens.** Only when `@` is the first character of the composer's input. It lists the interactive roles (`interactive_agents` of `session.snapshot`, `work.ts` `interactiveRoles`), each by the active theme's display name from `info.roles` and its role ID, filtered by what follows the `@`.
   - **Keys.** Arrow keys move, Enter or Tab picks, and Esc closes.
   - **Picking** sets `To` exactly as the picker does. It removes the leading `@word` and one following space, so the prompt stays the operator's own text.
   - **`@` anywhere else** in the text stays literal and never changes `To`.
   - **Limits.** Nothing is sent on a pick, a role not listed cannot be picked, and the list does not animate.

### 11.2 Builder choices, recorded

Each was made while building S1-fix to S5-fix (tracker `151/S*-fix.md`), and this amendment records it as the spec's text:
- Research: no head search and no `All / Topics / Lessons / Sources` pills; the front page's own search does that work (S4-fix). **Featured** is **Recently built**: the four pages built last, since no "featured" flag is served (§9.3). The infobox has no `Vouched by` row, because the page reply has no such field.
- Work Output opens on the grid (`?view=list` keeps the list). A tile shows the kind icon, not the picture (§11.5).
- Agents & Skills: one sentence names what is not served. The hardening filters stay disabled with `Not live yet` (§9.3).
- The mascot fields stay in `avatar.rs` until `ui/` is deleted (§10.1 item 2). Handoffs got breadcrumbs only; its split view is in §11.5.
- The system title bar above the 52px bar (S1-fix, §9.4) was resolved by 138a T1 (#1128).

### 11.3 Conflicts: the newer spec wins

1. **No Quarantine in the app** (146 §13.1 item 2, 2026-12-07). The agent page's `Quarantine` and the subtitle "Quarantine narrows only" are removed. Quarantine stays at chat `/quarantine`.
2. **Settings shows and never changes** (146 §14.2, 2026-12-11: rows 10, 41, 43 at a terminal; 138b C1 not built).
   - The `Change` and `Narrow` controls on `[routing]`, `[budget]`, `[theme] name`, `[privacy] default_mode`, reduce motion and the guardrails are removed.
   - Each row shows its value once a config read serves it. Until then it reads "set at a terminal", naming the command where one exists (`delphi chat`, `/settings`, `/pace`, `/budget`; `◆` through `/ratify`).
   - Reduce motion shows the bridge's `reduce_motion` flag, read-only.
   - Wording that sends the operator to "the console" names `delphi chat`, because the console is frozen (146).
3. **Money: open, depends on OD-7.** Settings draws the daemon's budget as dollars (`team.ts:83-85`, from `session.snapshot`'s `budget.cap_usd`), and §2.5 item 2 names `mission_budget_usd`. The operator's standing rule is that limits are tokens, never money. Nothing changes here until OD-7 is answered.
4. **Teach Lesson**: the operator chose the prototype's form (§11.4) over 138b C2 item 2's direct typed form for this one item. §2.4 item 2 already describes the prototype's form.

### 11.4 Teach Lesson, as in the prototype

**The prototype's flow**:
1. The agent page's head has a primary `Teach Lesson` button that toggles a box under the breadcrumbs.
2. The box shows the orchestrator's chip with "orchestrator · lesson promotion" and a blue `Routes via <orchestrator's display name>` tag.
3. Under them, the line: "Teaching prompts go to <orchestrator> first, who applies the Rule of 25, checks for contradictions, and offers to expand the lesson to sibling agents."
4. Then a textarea ("Write the lesson or guardrail to teach…") and the row "Also prompt <orchestrator> to apply to:". It has a checkbox for this agent, checked, and two sibling roles, unchecked.
5. Pressing `Send to <orchestrator>` turns the tag green ("Sent to <orchestrator> for review") and disables the button ("Sent to <orchestrator> ✓"). Opening another agent resets the box.

**Built with existing methods** (slice S9, which depends on nothing else here):
- **Siblings.** Exactly the prototype's two checkboxes, both unchecked: the first two other interactive roles in roster order (138a D2). There is no "More roles".
- **The prompt.** `Send` calls `app.task_submit {target: "orchestrator", prompt}` (138a §2.1 item 5; the `control` grant and the driver seat, with the composer's seat flow and refusals). The prompt is a header written by code, a delimiter line, then the operator's text verbatim:
  ```
  Teach request for roles: <role-id>[, <role-id>…]. Check the lesson below against the Rule of 25 and the roles' current lessons for contradictions; do not write any lesson yourself.
  ----- lesson as typed by the operator -----
  <the operator's text>
  ```
  - The roles are the ticked ones, by role ID, in checkbox order.
  - The box shows the assembled prompt before `Send`.
  - This one call site is an exception to `work.ts`'s "exactly as typed" rule: the header is code text, and the lesson is typed.
  - Without `control`, or when `orchestrator` is not interactive, the button is disabled and the box says why.
- **The tag.** It turns green ("Sent to <orchestrator> for review", with the task id and `Open in Chat`) only when `app.task_submit` returns a task id. A refusal keeps it blue and shows the refusal. It never says the lesson was learned.
- **The orchestrator never writes a lesson.**
  - For a rule across roles it calls `suggest_rule` (`tools.rs:554`: orchestrator only, `add`/`merge`/`demote`, workspace or operator scope), so the change is a `/retro` proposal.
  - For one role's lesson it replies with the exact `delphi teach <role> '<T: … D: …>'` for the operator to type. The lesson is single-quoted, with each `'` written as `'\''` (146 §14.2 row 30).
  - No agent tool proposes a lesson for a named role: `suggest_rule` has no `role` field, and `note` stages only for the writer.
- **Finishing stays at a terminal.** Proposed rules appear read-only in Decisions (138b P1) and are accepted with `delphi retro accept` (146 §14.2 row 29). Rows 29 and 30 stay `terminal`; S9 closes neither. **Finishing in the app is out of scope for 151; it belongs to spec 138b C2.**

**Proposed amendment to 138b C2** (another session's spec; this binds nothing there):
- (a) The agent page's Teach Lesson is this routed form. A C2 typed form, if one is ever built, stays never pre-filled, and above all is never filled from the orchestrator's reply: that would turn agent text into an operator lesson accepted at once.
- (b) C2's `app.retro_accept` would let the operator finish in the app. It needs the `review` grant and a change to `app_grants.toml`, which is a gate file.
- (c) A per-role proposal needs a `role` on `suggest_rule`. That is an engine change under the learning specs (031, 050), not 138b.

### 11.5 Data check: what existing reads already serve

**This table answers the operator's question; it schedules nothing.** Building its `now` rows is OD-8.

| # | Item | Read and evidence | Class |
| --: | :-- | :-- | :-- |
| 1 | Relayed cross-session messages | `messenger.delivered` events; drawn already (`relay.ts:33`, `Activity.tsx:119-127`) | built; a fixture entry is missing |
| 2 | Council per-seat stance line | `council.critique` `recommendation` (`observe.rs:1042-1046`); the detail already shows it (`Council.tsx:276`) | now (layout) |
| 3 | Council record path | `council.verdict` `path` (`observe.rs:1060`); shown (`Council.tsx:303`) | now (layout: beside the crumbs) |
| 4 | Council "Lint-verified vs Round 2" | `council::lint_artifact` exists (`council.rs:1189`), and no read serves its result | needs a read; skip |
| 5 | Mission status line | `app.missions_list` `last_active`, `open`, `current` for every row (`app_work.rs:355-357`). The count of tasks waiting for a model (`observe.rs:899-903`) is for the current mission only; other rows show only `missions_list` fields | now |
| 6 | Mission `PAUSED`, steward, slices blocked, workstream status | not served (`held` is a held folder, not a pause: `scope.rs:153`) | needs a read |
| 7 | History grouped by session | a history record has no session id (`history_record.rs:241-261`); grouping by time would be a guess | needs a read |
| 8 | History per-session title or summary | not on any app read | needs a read |
| 9 | Agent detail from `AGENT.md` | `kb.get /v1/doc` serves the file's whole text, YAML header included (`kbserve.rs:384`, `393`). All 13 `agents/*/AGENT.md` carry `role`, `default_tier`, `authorized_skills`, `max_turn_budget`, `default_access_scope` | now |
| 10 | Agent lessons and open notes | `memory.role`: lessons with `from`, provisional notes (`encyclopedia.rs:242-256`); counts in `memory.roles` (`:223-239`) | now |
| 11 | Work Output thumbnails | `/v1/image` serves only a picture inside an indexed document's folder (`kbserve.rs:398-450`); an agent-recorded file is not one | needs a read |
| 12 | Research "Inspect in Work Output" | a document's figure is not a Work Output entry (`output.ts` lists documents and recorded changes) | needs a read |
| 13 | Research Spec Brief; lessons-to-topic link | no page kind and no link are served | skip |
| 14 | Handoffs split view | `app.handoff_list`, `app.handoff_get` (`app_grants.toml`, `read` and `private`) | now (layout) |

**If OD-8 is yes**, this corrects §9.3: the manifest's default tier and authorized skills (row 9), and the lesson counts (row 10), are served. The *configured* tier and a skill's hardening are not. The front matter is read by a small fixed-key reader with no new dependency and drawn inert; a key it cannot read is not drawn.

§7 gains, as not served:
- a Council's lint result (a field on `council.verdict`, under spec 003 or 123)
- a mission's pause state, steward and workstream status (138b)
- a session id on history records, and a session's title or summary (138b)
- a picture of a project file outside an indexed document, and a document figure as a Work Output entry (spec 118's picture rules)
- a "spec brief" page kind (specs 097 and 117)

### 11.6 Slices

| Slice | What | Lines (est.) | Depends on |
| :-- | :-- | --: | :-- |
| S6-fix | Unchanged (§10.5): remove the Chat roster | 40-80 | 146 P6 |
| S7-fix | §11.1 item 1, §11.3 items 1-2, wording; §11.3 item 3 only as OD-7 decides. It touches no P6 file, so it does not wait | 150-250 | OD-7 for item 3 only |
| S8 | `@` autocomplete (§11.1 item 3) | 200-300 | OD-5 yes |
| S9 | Teach Lesson (§11.4), with its prompt-header test, seat refusals, the tag rule and inert drawing | 250-350 | none |
| S10a | Agent detail from the manifest and `memory.role` (§11.5 rows 9-10) | 220-320 | OD-8 yes |
| S10b | The mission status line (§11.5 row 5) | 60-120 | OD-8 yes |
| S10c | The Handoffs split, Council head placement, the relay fixture entry (§11.5 rows 14, 2-3, 1) | 200-300 | OD-8 yes |

Each slice is claimed, tracked in `tracker/151/<slice>.md`, and owes §10.3's `conformance:` line.

### 11.7 Decisions for the operator

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-5 | Is `@` autocomplete (§11.1 item 3, S8) in scope? | Yes: pure app work and no new method. |
| OD-7 | Settings' dollar budget rows: keep them, or replace them with the token use that `usage.get` already serves? | Replace them with tokens, and show the cap only as "set at a terminal". |
| OD-8 | Build the `now` rows of §11.5 (S10a, S10b, S10c)? | Yes, S10a first. |

OD-6 is not used: finishing Teach Lesson in the app was taken out of 151 (§11.4). That leaves it at a terminal for now, and it belongs to 138b C2.

**OD-5 to OD-8 answered by the operator, 2026-12-11** (verbatim: "yes to your recommendations. go"): as recommended.

### 11.8 Reviews

Two reads of the first draft (#1131, 2026-12-11) both returned `changes`. One was cross-family: gemini-4-argon through `ask_family`, a `strategist` seat asked the `red-team` questions. The other was a host `strategist` read. Where they conflicted, the orchestrator's session decided. Dispositions:

| Finding | From | Disposition |
| :-- | :-- | :-- |
| The data table read as a build plan | both | Adopted: §11.5 schedules nothing; OD-8 decides; S10a-c depend on it |
| OD-6 (in-app finishing) is not 151's to decide | strategist | Adopted: out of scope for 151; OD-6 removed; the 138b C2 note kept |
| Sibling checkboxes were wider than the prototype, with a manifest dependency | both | Adopted: two unchecked interactive roles in roster order; S9 depends on nothing |
| The prompt header was unspecified; the `delphi teach` reply was not shell-safe | gemini | Adopted: exact header and delimiter, preview before `Send`; single quotes with `'\''` |
| The tag could claim success on a refusal | strategist | Adopted: green only on a returned task id; never "learned" |
| A gendered pronoun in the prompt line | strategist | Adopted: "who applies" |
| Data rows overclaimed | gemini | Checked in code: History-by-session and "Inspect in Work Output" reclassed to needs a read; the waiting count limited to the current mission; `AGENT.md` front matter confirmed served |
| OD-7 was written as settled | strategist | Adopted: §11.3 item 3 and S7-fix's part depend on OD-7 |
| `@` could trigger anywhere in the text | gemini | Adopted: only at the input's start; a later `@` stays literal |
| S10b was too wide | strategist | Adopted: split into S10b and S10c, with the §11.5 rows named |

A second cross-family read of the revised text (gemini-4-argon, strategist seat asked red-team questions) returned `accept`.

## 12. Amendment 151-A4: errata from the build of 151-A3 (2026-12-12)

**Status: approved** by the operator on 2026-12-12 (PR #1147), in their words: "approve 1147, OD-9 yes, the strategist-seat read counts". OD-9 is answered yes (§12.9). The operator ruled that the cross-family read recorded in §12.8 (openai gpt-6.2-sol via Copilot, a strategist seat asked red-team questions, NO-P0) counts as the spec 153 read for this amendment. Written by the orchestrator's host session from the builders' reports and the `red-team` reviews of #1133, #1135 and #1142, all merged on 2026-12-12. It is retrospective errata plus one proposed exception:
- **Errata.** It corrects text to match what was built and reviewed.
- **The exception (OD-9, §12.9).** It names, and asks the operator to ratify, one thing already built: S7-fix's read-only window command `usage`. That command grew the window's command surface by one; it adds no daemon method, grant or read.
- **The breadcrumbs.** Approving this amendment also approves removing the Handoffs breadcrumbs (§12.2).

It adds no slice, daemon method, grant, read or gate, and changes no behaviour beyond what is already built.

### 12.1 `@` autocomplete (amends §11.1 item 3; S8, #1133)

- **The query** is the text between the leading `@` and the caret, not the whole first word.
- **Picking** removes the `@` through the caret, plus one following space when the caret is at the word's end. With the caret mid-word, the text after it stays (red-team P2-1: a pick must never delete text the operator typed after the caret). In the normal case, typing at the end, this is the same as "removes the leading `@word`". With the caret mid-word, the rest of the handle stays in the box ("@arch|itect hi" becomes "itect hi"), where the operator sees it before sending.
- **The list stays closed** while the caret is past the leading word, while an input method is composing (`isComposing` or key code 229), and while this window does not hold the seat (another client holds it, or it is lost).
- **Accessibility.** The text box keeps its own role. `aria-autocomplete`, `aria-controls` and `aria-activedescendant` are set only while the list is open, and a polite status line gives the match count.
- Display names come from the `info` the window already reads; the composer makes no read of its own.

### 12.2 Handoffs (amends §11.2)

§11.2's "Handoffs got breadcrumbs only" is superseded by §11.5 row 14 as built in S10c (#1142). Handoffs is a split view: the list on the left with the opened row marked, and the handoff beside it. The split replaces the breadcrumbs. That removal was the builder's choice, recorded here for the operator's approval with this amendment. A list row only opens a handoff; `Resume` stays in the opened handoff, armed as before. A stale handoff says "Choose it in the list again."

### 12.3 What is not served (amends §9.3)

§9.3's rule "a control with no daemon method is drawn disabled with `Not live yet`" now lists, of its original items, only:
- `+ Expand this section` routing
- Bookmark
- scratchpad sync
- `Run delphi doctor`
- `Propose Ratified Changes`
- `Resume in Chat`

Each is drawn so only where no method exists. Each of §9.3's other items:
- Teach Lesson is built (§11.4).
- `Approve Direction` is removed (§11.1 item 1).
- The routing and theme controls are removed (§11.3 item 2). Their rows say "set at a terminal" and show no value, because no config read serves the workspace's values yet (138b C1).

§9.3's rule on the `Agents & Skills` hardening filters is unchanged: `Markdown + Tools` and `Markdown-only` stay disabled with `Not live yet`.

§9.3's not-wired list replaces only its first entry, "per-role skill, lesson and authorization counts, and tier", with the following, as §11.5 rows 9-10 and S10a found. Every other entry of that list stands: quota meters, the `[connectors.*]` read, a mission's intent, guardrails and workstreams, the "featured" flag, the capability matrix's live status, the Council dissent count, per-role live state, and the write paths.
- **Served now:**
  - each role's manifest `default_tier`, `max_turn_budget`, `authorized_skills`, and the `read`, `write` and `execute` lists of `default_access_scope` (drawn as the write scope and the deterministic tools), all from `AGENT.md` through `kb.get /v1/doc`. These are the manifest's **defaults**, not the role's effective permissions;
  - its lessons and open notes (`memory.role`);
  - the per-role counts of lesson files and open notes (`memory.roles`).
- **Not served:**
  - the configured tier;
  - a skill's hardening;
  - a role's skills not allowed, and the skills loaded by default;
  - local customizations;
  - per-role skill counts beyond the manifest's `authorized_skills`, and authorization counts (no read counts grants or skills used per role).

### 12.4 Settings (amends §11.3 items 2-3)

- **Reduce motion** shows the window's real state: still when `DELPHI_REDUCE_MOTION`, `NO_COLOR`, the workspace's `/reduce-motion` or the system setting says so. It is not the bridge's environment flag alone, which could read "off" while the window was still (red-team P2-a on #1135). The row names `DELPHI_REDUCE_MOTION`, `/reduce-motion` and the system setting (not `NO_COLOR`), and reads "not read" when the window has no state to pass.
- **Token use** (OD-7, answered by the operator on 2026-12-11 as recommended, §11.7) reaches the window through one new read-only **window command**, `usage`: a Tauri command in `app/src-tauri/src/lib.rs`, listed in `APP_COMMANDS` (`crates/delphi-engine/src/egress.rs`). It sends only `usage.get`, a daemon method the app key already holds (`Method::NARRATOR`, the `read` grant in `app_grants.toml`). No daemon method, grant or read is added. It is still a deviation from §9.3's rule "Fix slices add no app method, no grant … and no daemon read": the window's command surface grows by one command. It was recorded as a deviation on #1135 and reviewed by `red-team` there. Merging #1135 did not ratify a reading of §9.3, so this amendment asks for it as **OD-9** (§12.9). If OD-9 is yes, §9.3's rule gains exactly one exception, the read-only window command `usage` sending only `usage.get`. The rule otherwise stands for every later fix slice, and no other window command may cite this one. OD-7's "the token use that `usage.get` already serves" meant served to the app key: the window had no command for it until S7-fix.

### 12.5 Teach Lesson (amends §11.4; S9, #1135)

- **The seat.** `Send` never claims the driver seat. Without the seat, `Send` is disabled and the box points to `Drive here` in Chat's composer. "With the composer's seat flow" in §11.4 means the composer's refusals, not its claim.
- **Roles in the header.** This narrows §11.4 and widens nothing. The siblings are still the first two other interactive roles (`interactive_agents`) in roster order. A role then enters the header only if the daemon names it: in `info.roles` except `operator`, or in `interactive_agents`. That covers the page's own role and each sibling. A role known only from a manifest path gets no checkbox, and the box says why (red-team P2-c).
- **Length.** The text box's limit is the prompt limit minus the header and delimiter for the ticked roles. A lesson pushed over by ticking more roles keeps `Send` disabled with "Over the length limit by N characters: shorten the lesson or tick fewer roles."

### 12.6 Agent page and Councils (amends §11.5 rows 2 and 10; S10a and S10c, #1142)

- **Lessons.** A lessons file is tagged "Ratified · <scope>" only when `memory.role` labels its source "<scope> ratified". The plain `workspace` source is the workspace's working copy (`local/memory/agents/<role>/lessons.md`), not a ratified copy, so it is tagged "Workspace lessons file · not ratified" (red-team P1 on #1142). Any other source that is not "<scope> ratified" is tagged "Lessons file (<source>) · not ratified".
- **Labels.** Only Default Tier is labelled "the manifest's default" on the page. Turn Budget, Write Scope and Deterministic Tools carry no such label, although they are also defaults (§12.3). The page should say so; that is a one-line fix owed to a later slice, not made by this amendment.
- **Layout.** The manifest facts, lessons and authorized skills sit above the manifest's full text, so a long `AGENT.md` does not push them out of view.
- **Front matter.** It closes only at a line of exactly `---` (trailing spaces allowed). A value that is only `>`, `|`, `>-` or `|-` is unreadable and not drawn.
- **Councils.** A seat's `recommendation` is drawn with hidden characters escaped and cut at 80 characters with an ellipsis, in the stance line and in the seat's chip.

### 12.7 Conformance

The built slices are S1-fix to S5-fix, S6-fix (#1134, after 146 P6 merged), S7-fix and S9 (#1135), S8 (#1133), and S10a, S10b and S10c (#1142). `built` is not conformant. A slice turns to `conformance: met` only when its record holds all of these:
- the AC-11 structural results;
- the image pairs on its pull request;
- one real-daemon capture;
- the operator's own comparison note.

A note alone does not close it. Each still carries §10.3's `conformance: owed: real-daemon capture, operator comparison note`. AC-11 stays unmet until the operator's notes turn them to `met`.

### 12.8 Reviews

A cross-family read (`ask_family`, gemini-4-argon through copilot; a `strategist` seat asked the `red-team` questions; 2026-12-12) returned `changes`. Its findings were checked against `app/src` on `main`:

| Finding | Disposition |
| :-- | :-- |
| P1: the `usage` command breaks §9.3's "no app method" and misquotes §11.3 | Adopted in part. §12.4 now names it a new window command and says what §9.3's rule covers, and cites OD-7 (§11.7), not §11.3. |
| P1: "while the seat is held or lost" reads as always closed | Adopted: "while this window does not hold the seat". |
| P1: "deterministic tools" is not a manifest key, and the counts are dropped | Checked: it is `default_access_scope.execute`, which is now named. The skill and authorization counts are added to Not served. |
| P2: the role filter widens the siblings beyond interactive roles | Checked in `teachChoices`: the siblings remain interactive only, and the filter only narrows. The text now says so. |
| P2: the intro could read as self-executing | Adopted: the status line says it binds nothing until approval plus the read or a waiver. |

A second read of the revised text (gemini-4-argon, the same seat and model, 2026-12-12) returned `accept`, with no findings left. It is not independent of the first. On the first P1, "adopted in part" means the window command was named as such, but the reading of §9.3 was kept; the reads below reversed that.

Two further reads were run on the revised text on 2026-12-12, both under the operator's words "run all the red teams you need":
- A `red-team` host subagent, same family (Claude): `NO-P0`. Its claims were checked against `main`.
- An `ask_family` read that requested gemini but was **served by claude** (claude-sonnet-5-5 per its receipt), in a `strategist` seat asked red-team questions: `NO-P0`. Because a Claude model served it, it is **not** a cross-family read.

| Finding | From | Disposition |
| :-- | :-- | :-- |
| P1: the `usage` command redefines §9.3 for every later fix slice | both | Adopted: it is now a deviation, with one named exception put to the operator as OD-9 |
| P1: "their values are shown read-only" is false (Settings shows "set at a terminal" and no value) | red-team | Adopted, checked in `Settings.tsx` |
| P2: write scope and tools are manifest defaults, not effective permissions | red-team | Adopted in §12.3; the missing page label is recorded in §12.6 as owed |
| P2: a third lesson tag exists | red-team | Adopted, checked in `Team.tsx` |
| P2: the reduce-motion row omits `NO_COLOR` | red-team | Adopted: the claim now names what the row shows |
| P2: name the built slices | both | Adopted (§12.7); S6-fix merged in #1134 |
| P2: account for each §9.3 item, including the hardening filters; the rest of the not-wired list stands | strategist seat | Adopted (§12.3) |
| P2: removing the breadcrumbs is a choice | strategist seat | Adopted: recorded as the builder's choice, for the operator |
| P2: a mid-word pick leaves the rest of the handle | red-team | Adopted: a sentence in §12.1 |

**Found outside this amendment, not fixed here:** Settings always shows "Access: read-only (narrator scope)", even for a paired key with grants (`Settings.tsx`). That contradicts §9.2 item 4. It needs its own pull request.

None of these reads leaves a committed record (`specs/153` slice R1). The two gemini-4-argon passes read earlier text, before OD-9 existed, so they do not cover this revision.

**The cross-family read of this revision.** An `ask_family` read served by **openai** (`gpt-6.2-sol` through copilot, per its receipt) read revision 34987a9ee2 on 2026-12-12. Its verdict was `NO-P0`. Its seat was a `strategist`, as every `ask_family` seat is, and it was asked the `red-team` questions. Whether a seat like that meets spec 153's cross-family `red-team` read is the operator's call, as it was for 151-A1. The operator's "run all the red teams you need" is not a waiver. The fold that followed changes wording only:

| Finding | Disposition |
| :-- | :-- |
| P1: "changes no behaviour" hides the window command | Adopted: the status line calls 151-A4 retrospective errata plus one proposed exception (OD-9) |
| P1: the earlier reads do not cover the final OD-9 text | Adopted: this read covers it, and the earlier passes are said not to |
| P2: put the breadcrumb removal in the approval summary | Adopted (status line) |
| P2: manifest defaults on every row; lesson counts are file counts | Already so in §12.3 ("counts of lesson files"); the page label is owed (§12.6) |
| P2: `built` is not conformant; a note alone must not close AC-11 | Adopted (§12.7) |

### 12.9 Decision for the operator

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-9 | Ratify the read-only window command `usage` (S7-fix, #1135) as the one exception to §9.3's "no app method" rule for fix slices? | Yes. **Answered yes by the operator, 2026-12-12.** It sends only `usage.get`, which the app key already holds, and it replaced dollar figures with token use (OD-7). The rule otherwise stands. If no, S7-fix's token rows go back to "set at a terminal" in a follow-up slice. |

## 13. Amendment 151-A5: Enter sends, Shift+Enter starts a new line (approved 2026-12-15)

**The operator's words (2026-12-15, verbatim):** "can we send the message on return/enter and require shift+enter for new line (same behavior as slack text input)"

**Today.** In Chat's composer (`app/src/screens/Work.tsx`), Enter inserts a new line and only the `Send` button sends. Neither prototype v2 nor any section of this spec says which key sends.

**Rule.** In Chat's composer:
1. **Enter** with no modifier does what `Send` does, and only when `Send` is enabled (the same seat, busy and empty-prompt checks). When `Send` is disabled, Enter does nothing; it does not insert a new line.
2. **Shift+Enter** inserts a new line. Option+Enter, as in Slack on macOS, does the same.
3. While the `@` autocomplete list is open, Enter picks the highlighted role, as §11 item 3 says, and does not send.
4. While an input method is composing (Japanese, Chinese, Korean and others), Enter confirms the composition and never sends.
5. The composer shows a quiet hint under the box: "Enter to send · Shift+Enter for a new line".

**What it changes in a test.** `app/test/at_complete.test.tsx` asserts that Enter with the `@` list closed is the text box's own. No spec states that; the test is changed to rules 1 and 2. Tab, the arrow keys and Escape keep passing through.

Other text boxes in the app (notes, card answers, the Council question) keep their current behaviour. This is app layout and input only: it changes no grant, refusal or protocol.

**Acceptance.** A test in `app/test/` covers each of rules 1 to 4: Enter sends once; Enter with `Send` disabled neither sends nor adds a line; Shift+Enter and Option+Enter add a line; Enter with the `@` list open picks; Enter during composition does neither.

**Review.** Waived by the operator in the approval, verbatim: "yes approve 151-A5 and waive review" (2026-12-15). One slice of about 1 hour with no authority change.

## 14. Amendment 151-A6 (approved 2026-12-23): the app follows the prototype, and the title bar and switcher first

**Status: approved** by the operator on 2026-12-23, at `791febf80`: "Approve all three, merge 1429, 1437, 1436 and 1435". An earlier approval the same day (PR #1429, at `f75ab5b53`: "yes, approve 151-A6 and [the amendment of specs/137 in PR #1432] as written") covered an earlier text, in which the switcher had one line for each workspace. The operator then corrected it, verbatim: "the switcher should let you switch between projects — and if those projects are under multiple workspaces who cares? the user should see a list of projects, pick one, and that's the context. no chat shenanigans needed". What changed since: §14.6, exceptions 5, 8 and 9 of §14.3, one phrase of §14.2 rule 2, S13, AC-A6-4, AC-A6-5 and the release. `reviewed_by`: none; the reads are in §14.14.

**Release: 0.7.6.** The operator, 2026-12-23, verbatim: "i think we should target 0.7.6 for the app fixes to get them into the app sooner, then 0.7.7 can potentially carry the /ui removal". And why it matters: "i wanted to make sure we got the switcher and project context right because it's been a confusing part of the app ever since it's existed". Getting it right comes before fast.

**The operator's words (2026-12-23, verbatim):** "we're still not using the local prototype as source of truth, or if we are we're not following it closely"; "i also want to register my preference for getting it right rather than moving faster"; and, to the four rules of §14.2, "yes those four rules and at a minimum we need to fix the chat scrolling and banner cutoff issues as well". On the switcher and permissions: "i don't think an operator will think about app permissions as tied to a specific project or thread, so the simple switcher is far better. if we're spawning multiple daemons (and i question that) then it should be invisible to the operator in the app or in the host".

**Amends:** §1 (the reference), `specs/138b` §19.2 (which text governs) and §19.3 item 2 (the title bar), `specs/136` §3.4 item 1 (the app also reads each workspace's project registry) and §3.6 items 1, 2 and 5 (what the switcher's list draws), `specs/130` §3.2 (what the app opens at start), `specs/138a` §2.6 items 1 and 4 (where a workspace is started from), and `specs/120` §4's `delphi app grant` (its name may be left out). It adds no grant, method or card, and gives no key anything it does not hold.

### 14.1 What went wrong

An investigation on 2026-12-23 counted 18 prompts typed by the operator since 2026-11-19 about the switcher or the app not matching the prototype, 8 of them complaints, and 16 separate mismatches.

- No slice was ever compared as a running app: 13 slice records of this spec still say `conformance: owed`.
- `app/dev/visual-check.mjs` calls a screen "conformant" when its title, subtitle, tabs and section labels match, on sample data. It does not look at a logo, colour, font, button, menu or scroll position.
- Five mismatches began in spec text. `specs/136` §3.6 draws the switcher as cards; `specs/138b` §19.3 item 2 describes the simple menu and never withdraws the cards, and it keeps "the six branding dots".
- The operator's first request (2026-11-20) was a dropdown of all projects that "finds the running daemon or spawns a new one". The part that starts one by itself became Start and Stop buttons, commands to copy, and "started by launchd" on every card.
- The prototype's brand update (pull request #1390) merged 92 minutes after `v0.7.5` was tagged, and nothing recorded what the app then owed.

### 14.2 The four rules

1. **Compared before done.** A screen is done only when someone other than its builder has compared the installed app with the prototype.
   - The comparer is the operator, or an agent that wrote none of the slice.
   - It is the bundled app on a real daemon, with real data, in light and dark, with every menu, popover and sheet of the screen opened, and a thread or list longer than the window.
   - Every difference on that screen, in the ledger already or new, is fixed, or accepted in the operator's own words. An agent accepts none. A difference that a later row already owns (fonts, colours) stays `owed` and does not hold the slice.
   - An agent's comparison keeps its pictures of the installed app, light and dark, for the operator to look at, and writes each one's SHA-256 in the ledger. The pictures hold real work and are never committed. That agent is of another model family than the builder. An agent that cannot open the app cannot compare it; the operator then does.
   - Until then the slice's record says `built`, never `done` or `conformant`.
2. **The prototype wins.** For how a screen looks and is arranged, the prototype governs over the text of `specs/111`, `specs/130`, `specs/136`, `specs/138a`, `specs/138b` and §1 to §12 of this spec, unless §14.3 lists the exception. This reverses `specs/138b` §19.2's "Where v2 and this text differ, this text governs".
   - `GOVERNANCE.md`, and every safety and accessibility rule of a spec, win over the prototype even where it draws them differently. This includes grants, guards, nonces, what is drawn inert, how text from outside is shown, the whole diff and contents of a card, refusals, keyboard and input-method behaviour, contrast, focus rings, reduce motion, the project (with none, the workspace) and expiry on a card, marks for what is not validated or provisional, screen-reader names and announcements, and states told by more than a colour.
   - §13 and §14 of this spec win over it too.
   - The prototype's names, counts and other sample data are illustration.
   - Where they disagree on what something does, and nothing above settles it, the builder stops and asks. It does not choose.
3. **A prototype change says what the app now owes.** The reference is `specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html` at one version, named by its hash here and in the conformance ledger (§14.4). A pull request that changes the prototype updates the hash in both places and adds a row for each visible change, and is approved by the operator as an amendment of this spec is: changing the picture changes what must be built. The version this section adopts is the file with SHA-256 `784129bce1cc6d6398ed77b2e6c98cdc5c3da06b67542da67c5db226a515341b`.
4. **One screen at a time.** In order: the title bar with its logo, the switcher, Chat. The next starts when the one before is done by rule 1. Other screens keep their open rows until the operator picks one. Two things do not wait their turn: fixing a fault (a wrong or missing behaviour, with no new layout), and S13b's list of permissions, which the operator asked for by itself.

### 14.3 The exceptions

Only these. A new one needs the operator's words and a row here.

| # | The prototype shows | The app does | Why |
| :-- | :-- | :-- | :-- |
| 1 | a mission budget in dollars | tokens | the operator, limits are tokens |
| 2 | Quarantine | nothing | the operator, 2026-12-14 |
| 3 | an Allow card for merges, gate paths included | gate-path merges stay at a terminal | `GOVERNANCE.md` §5.7 |
| 4 | a tab set that is the prototype's own demo navigation | not drawn | the operator, 2026-12-15 |
| 5 | an amber dot alone for a project that needs you | the dot and the number waiting | a state is never told by a colour alone |
| 6 | "Daemon connection", a daemon version and a pairing id in the connection's popover | "Connection": the status, Delphi's version and the project (§14.6) | the operator, 2026-12-23: daemons are invisible |
| 7 | a role's sample tasks, costs and dates | the daemon's own values, or "not known" | sample data |
| 8 | a project's name alone | the name, and the folder names that tell it apart when two lines share a name | accepted 2026-12-23: two equal lines could not be told apart |
| 9 | a dot alone on the closed switcher button | the number of approvals waiting in all projects, as the app has today (`specs/138a` §2.4) | accepted 2026-12-23: an approval in another project ends as a denial when nobody notices it |

### 14.4 The conformance ledger

`specs/assets/151-app-control-evolution/conformance.md` holds the prototype's file name and SHA-256, and one row for each open or closed difference: screen, what differs, since which prototype version, state (`owed`, `built`, `done` or `accepted`), and for the last two who compared, the date, the app's version, or the operator's words.

- It starts with every difference the investigation found, the open deviations in the slice records of `specs/138b`, and the 13 owed comparisons. Colours, fonts, agent badge colours and flat cards of the brand update are rows, `owed`.
- A test fails unless the file's hash, the ledger's and the one in §14.2 rule 3 are the same. The failure says to add the rows, then both hashes.
- `visual-check.mjs` prints "headings match" where it printed "conformant", and ends by saying that only the ledger tells whether a screen is done. It gains the checks of §14.5 and §14.6.

### 14.5 The title bar

1. The logo and the wordmark are the prototype's lockup, drawn from the same shapes: three overlapping circles and a spaced "DELPHI", with the light and the dark variant. It is one inline image named "DELPHI", with nothing fetched. The wordmark uses the machine's monospaced font until the fonts row is built.
2. The six branding dots and the lower-case wordmark go. `app/test/chrome.test.tsx`'s assertions on `.mark span` and `.wordmark` are replaced by assertions on the lockup.
3. (Replaced by erratum 151-A6-E1, §15.1.) The whole bar matches the prototype, apart from §14.3's exceptions and what rule 2 lets win.

### 14.6 The switcher: projects, not processes

An operator picks a project, and that is the context. Which workspace holds it and which process serves it are not theirs to know or manage: hiding that is Delphi's own job, "not unlike a browser manages tabs" (the operator, 2026-12-23). The draft amendment of `specs/137` in pull request #1432 holds the principle.

1. **The menu** is the prototype's: one flat list with a line for each registered project of the home, whatever workspace holds it, running or not. A line has its dot, its name and its shortcut (⌘1 to ⌘9; Ctrl elsewhere). There is no workspace name, group or heading. The picked one is named "current" to a screen reader. Beside the name there may be the folder names of the third bullet below, the number waiting, and one of these: "stopped unexpectedly", "not paired", "folder not found", "on hold" or "can't be read". There is nothing else: no button, command, whole path or "paired as". A line with one of the last four words starts nothing when it is picked, and says why.
   - **Where it comes from.** The app's own process reads each workspace's registry, `local/projects.json`, under `<home>/workspaces/`: id, name and folder. "On hold" is not in that file: it is the held state of the project's folder (`specs/058` §23.2 R4), judged by the same code that Delphi uses, from the folder's marker. No daemon has to run, and no grant is needed. It reads only a regular file of the operator's own (checked without following a link), at most 1 MiB, and draws names inert, at most 80 characters. No such file means that the workspace has no project. One that is there and cannot be read gives one line, the workspace's name with "can't be read".
   - **A workspace with no project** is one line, under its own name (`specs/138b` OD-A10-2, answered yes by the operator on 2026-12-23). A workspace that has projects gets such a line only while an approval that belongs to no project waits in it. The line shows that number. Picking it opens Decisions, and new work there is refused as in `specs/138b` §21.2 item 7.
   - **Two with one name** also show the parent folder's name; when that is the same too, the folder above it as well, and so on until they differ. The same folder registered in two workspaces, or a workspace's own line with a project's name, shows the workspace folder's name. The title bar and a card's project use the same text.
   - **The number** on a line is the project's own. The one on the closed button is the total of every running workspace, whichever project is open, and "?" stands for one that could not be checked (`specs/138b` §21.2 item 5, `specs/138a` §2.4). It is part of the button's name for a screen reader.
2. **Picking one opens it, and nothing else chooses a project.** When the daemon of its workspace runs, the window attaches and opens the project (`specs/138b` §21.2 item 2). A project of the same workspace opens with no new start. One that is on hold, or whose folder is not found, starts nothing, and says so. When none runs, the app starts it and then attaches, by the same start, in the same process-start site, as `specs/138a` §2.6 items 2, 3 and 5 allow today. Only picking that project's line (a click, Enter, Space or its shortcut), or pressing Try again or Open for it, starts it. Opening the app, restoring its window, reconnecting, a timer, a summary, a link, or listing and hovering never do.
   - While it starts, the title bar says "Opening <name>…". The view of the last project is not drawn under the new name.
   - A start that fails, or a project that Delphi refuses once it runs, says "<name> couldn't be opened", with Try again, and the starter's or Delphi's own message behind Details. The window goes back to the project it was on, or stays on the start screen when there was none.
   - Picking another project while one opens drops the first: its start may finish or fail, and neither changes the window nor moves the focus.
   - A home with no paired key for this app keeps `specs/138a` §2.6 item 5's limit: the line says "not paired", and picking it says how to pair and starts nothing.
3. **Order** is by name, then by the text that tells equal names apart, then by id, and does not change when a summary arrives. A project that needs you keeps its place and shows exception 5. This amends `specs/136` §3.6 item 1's "sorts first".
4. **The dot:** green for the attached one, amber for one that needs you (the attached one included, which stays named "current"), hollow for the rest. One that is not running looks like one that is idle, because the operator does the same thing with either.
   - **A crash is not hidden.** One whose process ended without being stopped (its presence file is still there and nobody answers, `specs/130` §3.1 item 3) has an amber dot and the words "stopped unexpectedly". Picking it opens it again.
5. **Stop workspace, Stop on another workspace, Start, its command and Copy leave the app.** `delphi daemon stop` and `delphi daemon start` stay at a terminal. Stop and Stop all for tasks stay in Chat: they stop work, not a process.
6. **Words.** The title bar, the menu, the popover, the start screen, Settings and every failure message say "Delphi" or the project's name, never "daemon", "launchd", "socket" or a key's name. The title bar, the menu, the popover and the start screen do not say "workspace" either. Lost contact reads "Reconnecting to Delphi…"; the technical message is behind Details. When the attached project was stopped at a terminal it reads "<name> was stopped", and when it crashed "<name> stopped unexpectedly", each with Open, and the window does not go on reconnecting. The restart banner says "Delphi restarted". The one place a key's name shows outside Details is inside the command of §14.7 item 3.
7. **The start screen** (`specs/130` §4), drawn when no project is open, is the same list in the page.
   - The app remembers the last pick in its own folder of the Delphi home, as the project's id and its workspace. When the app opens and that project's daemon runs, the project opens. When it does not run, the start screen has the focus on that line, so Enter opens it.
   - If the picked project was removed, is on hold or its folder is not found, the start screen says so. No other project is opened in its place, also when only one is left. When this happens while it is open, the next act is refused with the same words, and the list is offered.
   - If the last pick was a workspace with no project and it has projects now, the start screen has the focus on the first of them, so Enter opens it. A reconnect does the same.
   - `DELPHI_WORKSPACE` only narrows the list to that workspace.
8. **Keyboard:** the button is focusable, Enter or Space opens, the arrows move, Enter or Space picks, Escape closes and gives the focus back. Lines past the ninth show no shortcut. "Opening…" is announced as a status, a failure as an alert with the focus on Try again.

### 14.7 One set of permissions

One key already covers every workspace of a home (`specs/136` §3.5). What the operator met hid it: grants named one at a time, on a key named `app-01f5a5`, shown under one workspace.

1. Settings shows one list, "What this app may do", the same whichever project is open. Each line says on or off. It names no project. The key's name and when it was paired are behind Details.

   | The words | The grant |
   | :-- | :-- |
   | See your work | `read` |
   | Ask for research and correct pages | `request` |
   | Answer cards | `answer` |
   | Send, pause and stop work | `control` |
   | Read private records | `private` |
   | Decide what agents learned and researched | `review` |
   | Ratify rule and access changes | `ratify` |
   | Install updates | `update` |
   | Run upkeep jobs | `jobs` |

   The nine grants are all of those in `crates/delphi-core/src/app_keys.rs` on 2026-12-23. A test fails when that list and this table differ, and the builder then stops and asks.
2. `delphi app grant <grant>` without a name applies to the home's one key that is not revoked, and names that key in what it prints. With none it says how to pair. With several it changes nothing and lists them, by when each was paired and last used, with the full command for each. The form with a name stays, and is the only form for `ratify` (`GOVERNANCE.md` §5.7).
3. A permission that is off says so where the act would be, with the one command to copy. For `ratify`, or when the home has several keys, that command holds this app's own name.
4. Nothing is given by itself. A key keeps what was written at pairing or given at a terminal (`specs/120` §5 item 2), and the app cannot raise its own.

### 14.8 Chat, the least that is owed

The operator named these as the minimum. They are faults and need no new layout, so they go ahead under rule 4 (the branch `fix/app-connection-and-chat`).

1. The thread opens at its newest message and follows it, as the prototype's does. Someone who scrolled up is not moved, except by a message of their own.
2. The "daemon restarted" banner takes no space when nothing waits, and shows all of its text when something does. No row of the thread moves when it comes or goes (`specs/138b` AC-18 and §17.1 item 4 stand).

The rest of Chat (the composer's single box, the dark Send, where Stop all sits) is the third screen of rule 4.

### 14.9 Slices

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| S11 | the ledger, its hash test, the check's wording | `specs/assets/151-app-control-evolution/conformance.md`, `app/test/conformance.test.ts`, `app/dev/visual-check.mjs` | approval |
| S10d | §14.8's two faults | `app/src/stick.ts`, `app/src/screens/Activity.tsx`, `Restart.tsx`, `app/dev/chat-check.mjs`, their tests | nothing here: they are faults against approved text, the banner against `specs/138b` AC-18 and §17.1 item 4, the thread against its §19.2 reference, which opens at the newest message |
| S12 | the title bar, and its checks | `app/dev/visual-check.mjs`, `app/src/components/Chrome.tsx` or where the mark is drawn, `app/src/theme.css`, `app/test/chrome.test.tsx`, `app/test/drag-region.test.ts` | S11 |
| S13 | the switcher's list of projects, the remembered pick, the popover's and banner's words, the start screen, and its checks | `app/src-tauri/src/locate.rs`, `lib.rs`, `bridge.rs`, `app/dev/visual-check.mjs`, `app/src/screens/Restart.tsx`, `app/src/screens/Workspaces.tsx`, `Start.tsx`, `App.tsx`, `components/Conn.tsx`, `app/src/workspaces.ts`, `theme.css`, their tests | S12 done by rule 1; `specs/138b` A10-S1 to A10-S3. No release is tagged between S13 and `specs/138b` A10-S4 |
| S13b | one set of permissions | `crates/delphi/src/app_cmd.rs`, generated `docs/reference/`, `app/src/screens/Settings.tsx`, their tests | S11 |
| S14 | Chat's remaining rows | set by the ledger's rows after S13 | S13 done by rule 1 |

**0.7.6 needs, in this order:** S10d, S11, S12, `specs/138b` A10-S1 to A10-S3, S13, and `specs/138b` A10-S4. S13b and S14 may follow in a later release: without them the switcher is still whole. So may the start at login of OD-12, because a pick starts Delphi (item 2 of §14.6).

Each slice also updates its rows in `conformance.md`. AC-A6-6's reading of Settings is S13b's to pass; the rest of it is S13's. AC-A6-2's checks pass once S13 has merged.

### 14.10 Acceptance criteria

- **AC-A6-1 (rule 3).** Changing one byte of the prototype fails `conformance.test.ts` with a message that names the ledger and this spec; so does updating only one of the two hashes.
- **AC-A6-2 (the check).** `visual-check.mjs` prints no "conformant", and its new checks of §14.5 and §14.6, read from the drawn page in a real browser, pass.
- **AC-A6-3 (title bar).** The bar draws the lockup in light and dark with the shapes and colours of the prototype's two images, has the accessible name "DELPHI", and holds none of the six dots.
- **AC-A6-4 (menu).** With a running workspace that holds two projects, one of them needing you, a workspace with one project and no daemon, and a workspace with no project: the menu has exactly four lines, in name order before and after the summary. Only the waiting project shows a number. No line holds a control other than itself, or a command, a whole path or the words "daemon" or "workspace". Two projects with one name can be told apart, also when their parent folders have one name, and their order is the same each time. A workspace whose registry file does not exist is a line that can be picked; one whose file is a link or is damaged says "can't be read"; a project whose folder's marker is damaged says "on hold". An approval with no project adds a line with its number and changes no project's number. With the menu closed, and another workspace's project open, the button shows the total. A project registered while the app is open is there the next time the menu opens.
- **AC-A6-5 (opening).** Picking a project with no daemon calls the present start once with its workspace's selector, then attaches and opens that project. Picking another project of the attached workspace starts nothing and opens it. The last pick opens again when its daemon runs; one that was removed gives the start screen, and nothing else opens. A remembered workspace that has since gained its first project gives the start screen with the focus on it. A project on hold starts nothing. A failed start, and a project refused after a good start, each show item 2's words and leave the window on the project it was on. Opening the app, a lost connection, a summary, opening the menu and hovering start nothing. With no paired key nothing is started. Picking B while A opens leaves the window on B when A is ready. If A then fails, B keeps the window and the focus. A stale presence file shows "stopped unexpectedly". An attached project that is stopped, and one that crashes, each stop the reconnecting and offer Open.
- **AC-A6-6 (words).** A test reads the text the title bar, the menu, the popover, the start screen, the restart banner, Settings and their failure messages can draw, outside Details and that one command, and finds none of item 6's words.
- **AC-A6-7 (keys).** §14.6 item 8, mounted.
- **AC-A6-8 (permissions).** With one key, `delphi app grant review` changes that key and names it; `delphi app grant ratify` is refused and prints the form with the name; with two, it changes neither and lists both; an unknown grant is refused as today. Settings draws the same list on two workspaces of one home. No request from the app socket changes a grant.
- **AC-A6-9 (Chat).** `app/dev/chat-check.mjs` passes in a real browser, on a thread longer than the window, and its checks for §14.8 fail on `v0.7.5`'s code.
- **AC-A6-10 (rule 1).** The ledger rows of S10d, S12, S13 and S13b, and later S14, are `done` or `accepted`, each naming who compared, when, and the app's version.

### 14.11 Decisions for the operator

**Answered by the operator, 2026-12-23, verbatim:** "1. yes i'm okay with this approach. 2. yes hide it in the host by default. don't ask. no one expects it to work like a daemon per project though i know why we built it that way. 3. yes." Point 1 is OD-11 (a), point 2 is OD-12 (a) without its question, point 3 is OD-10 (a). These words answer the decisions, not the approval of this section (its Status line). Where OD-11 and OD-12 say one process for each project, the code has one for each workspace, and a workspace may hold several projects. The answers stand: the operator sees neither.

- **OD-10: may an app release ship with `owed` rows?** (a) Yes, with the rows listed in the release's notes (recommended, or the brand rows would block every release). (b) No, unless the operator accepts each by name.
- **OD-11: one process for each project, or one for all?** (a) Keep one for each, hidden (recommended for now). It is what keeps a fault, a lock and an open card inside one project, and the operator chose it on 2026-11-21 (Q1, Q2). (b) One process for the whole home. It would be a rewrite of the daemon's core, and it changes nothing the operator sees once §14.6 is built. Look again with a measured reason, such as memory use with many projects.

- **OD-12: how a coding tool's session never meets a stopped daemon.** Today every host tool answers `daemon_not_running` with a command to run, and `specs/154` OD-2 says no host may start one: a tool call must not bring the operator's accounts and approvals to life by itself.
  - (a) **Kept running by default (chosen).** The operating system starts each project's process at login and again after a crash. Nothing asks. No agent and no host tool starts one, so OD-2 stands.
  - (b) A host tool starts it when needed. It is the least waiting, and it reverses OD-2.
  - (c) As today, with "Delphi isn't running" in place of the daemon's name.
  - It is not built from this amendment: the draft amendment of `specs/137` in pull request #1432 holds the design, with its own red-team read and approval.

### 14.12 Simpler Alternative Considered

- **Fix the switcher and the logo, and write no rules.** It is less text. The same two were asked for on 2026-11-20 and 2026-12-14 and came back, so the cause would stay. Rejected.
- **Compare pictures automatically, pixel by pixel.** It would need no person. The prototype holds sample data and its own frame, so nearly every pixel differs, and a tolerance wide enough to pass would hide what the operator sees. Rejected; the hash test and the checks of named things stay.
- **Make every screen match at once.** One large change, compared once at the end, is how the first build missed all ten. Rejected.

### 14.13 What is not verified

- The 16 mismatches and the prompt count are one investigator's reading of transcripts. Prompts typed in Delphi's own app and in other tools were not seen.
- How long a start takes on a busy machine, and so how long "Opening…" stands, was not measured.
- §14.11 OD-12's start at login was not tried, on macOS or Linux.
- Whether today's total on the closed button misses approvals of missions that are not open. The code suggests it; `specs/138b` A10-S3 starts with the test.

### 14.14 Red-team read (2026-12-23)

One cross-family read (`gemini-4-carbon-medium`, `red-team` seat, t_0002) of commit `1856c2101`: two P0, four P1, one P2, verdict "changes". The daemon's receipt says it is not eligible as a required review, because the rubric in the project differs by five lines of `REVIEW.md` from the ratified one. A second read followed.

| Finding | Answer |
| :-- | :-- |
| P0: a nameless grant breaks `GOVERNANCE.md` §5.7 for `ratify` and hides the key | §14.7 item 2 keeps the name for `ratify`; items 1 and 3 show this app's name behind Details and in the command |
| P0: the prototype could override safety text, and an HTML edit could change six specs | Rule 2 lists what always wins and no longer contradicts itself; rule 3 names the hash here and asks the operator's approval for a change |
| P1: a start with no pick; a hidden crash; a stop that reads as reconnecting; a late start that takes the window | §14.6 items 2, 4 and 6 |
| P1: owed brand rows deadlock rule 1; an agent could sign without looking | Rule 1 |
| P1: the slices missed §14.8, S13b broke rule 4, the grants were not mapped | Rule 4, §14.7 item 1, §14.9 |
| P1: every criterion could pass with the complaint still there | AC-A6-2, -9 and -10. OD-10 stays the operator's: other screens may still ship with differences listed |
| P2: shortcuts past nine, announcements, Space | §14.6 item 8 |
| Its unsure point: many idle projects may each hold memory | not measured (OD-11) |

**The second read** (same model and seat, t_0003, commit `d303e0308`): four P0, three P1, verdict "changes", with the same note on eligibility. The text was revised after it. The list of projects (§14.6) came later still, and is what the third read covered.

| Finding | Answer |
| :-- | :-- |
| P0: pictures of real work would be committed; new differences escape rule 1 | Rule 1: pictures stay out of the repository, their hashes in the ledger; every difference on the screen counts |
| P0: the prototype's hash was checked against the ledger only | Rule 3, §14.4 and AC-A6-1 check both places; the commit is dropped |
| P0: rule 2's list read as closed | It now says "includes" and names the four kinds that were missing |
| P0: a builder could reword the permissions; S10d ran before approval | The table was checked against the code and a test holds it. S10d stays unbound: it repairs faults against text already approved |
| P1: the key's name was banned and required at once; revoked keys were counted | §14.6 item 6, §14.7 item 2 |
| P1: a crash of the open project reconnected for ever; Space, Open and Try again could not start; a dropped start's failure took the focus | §14.6 items 1, 2, 4 and 6; AC-A6-5 |
| P1: the slices could not meet their criteria in order | §14.9 |

**The third read** (cross-family, `red-team` seat, t_0011, 2026-12-23, commits `b725ba6f2` and `b772e1b0a`): verdict "changes". It saw an extract of this section (§14.6 with its criteria) beside `specs/138b` §21, and no code. The text was revised after it and has not been read again. Its findings on missions are answered in `specs/138b` §21.8.

| Finding | Answer |
| :-- | :-- |
| P1: an approval in another workspace is not noticed with the menu closed | The app already shows the total on the button; it stays, as exception 9, and will count every mission (`specs/138b` §21.2 item 5) |
| P1: items with no project light up another project's line | §14.6 item 1: a line of their own, only while one waits |
| P1: a missing registry reads as damaged; "on hold" has no word; the list of words contradicts itself | §14.6 items 1 and 2, AC-A6-4 |
| P1: equal names under equal parent folders; no fixed order between them | §14.6 items 1 and 3 |
| P1: a remembered workspace that gained a project; a refusal after a good start | §14.6 items 2 and 7, AC-A6-5 |
| P1: a project with running tasks looks idle | Not taken: the prototype has no such mark, nothing there waits for the operator, and picking the project shows the tasks |

## 15. Erratum 151-A6-E1 (approved 2026-12-24): the whole title bar, and what S12 found

**Status: approved** by the operator on 2026-12-24, at `903cf0c4d`: "approve and merge 1440, 1441, 1442, 1443 and 1444, colours and fonts". OD-13 is answered (a): both the colours and the fonts are part of 0.7.6.

### 15.1 The whole bar matches the prototype

**Replaces §14.5 item 3,** which said that the bar's buttons do not change. That sentence was a mistake: they differ from the prototype, and rule 2 of §14.2 says the prototype wins.

3. The whole bar matches the prototype, light and dark: the height, place, size, shape and type size of each part, and how each part stands against the bar.
   - This covers the sidebar button and its count, the lockup's place, the switcher button, the dots, the connection button and its popover. These are the ledger's rows TB-3 to TB-9. S12 closes them.
   - The popover gains the prototype's Refresh. It reads the mission on the screen again, not the one the daemon has open, and never starts or restarts anything.
   - §14.3's exceptions 5, 6, 8 and 9 stand, and so does everything rule 2 lets win: focus rings, screen-reader names, a state told by more than a colour.
   - The drag region, the keyboard behaviour and the room for the system's window buttons on macOS stay.
   - The shades (AL-1) and the font families (AL-2) are the app's own, not the bar's. They stay `owed` and do not hold S12 (rule 1).

**AC-A6-3 gains:** the sizes and places above are read from the prototype by the test, not copied into it, and hold in the drawn page. Refresh reads the shown mission again and starts nothing. Assertions in `app/test/chrome.test.tsx` that hold the old sizes are replaced. The files of S12 gain `app/src/components/Conn.tsx`.

### 15.2 Colours and fonts across the app (a separate choice, OD-13)

**OD-13 (answered 2026-12-24: (a), both): are the prototype's colours and fonts part of 0.7.6?** They are ledger rows AL-1 (with the accent blue, AL-5) and AL-2, on every screen.

- (a) Both (recommended). Every later screen is compared with the prototype, and is easier to judge when the shades and letters are already right.
- (b) Colours only.
- (c) Neither: both stay `owed` and are listed in the release's notes (OD-10).

If chosen, S12b comes right after S12 is done and before S13, and S12c after S12b. They are not screens, so rule 4's order does not hold them back. Agent badge colours (AL-3) and flat cards (AL-4) stay `owed`. Choosing (a) or (b) replaces the warm greys of `specs/111` §4 and approves the table below.

1. **Colours (S12b).** Every token of `app/src/theme.css` that the prototype also names takes the prototype's value, light and dark, but for the shades below.

   **Contrast wins.** Small text needs 4.5 to 1. These prototype colours fall short on the least favourable ground the app puts them on. The app keeps the hue and uses the shade given. Where the prototype's colour is also a dot, a border or a tint, that stays the prototype's, and only the words take the shade, through an `-ink` token as today.

   | Token | Mode | Prototype | Its ratio | Used | Ratio | Least favourable ground |
   | :-- | :-- | :-- | :-- | :-- | :-- | :-- |
   | `--dim` | dark | `#6B7280` | 3.10 | `#868E9C` | 4.54 | `--hover` |
   | `--dim` | light | `#6E7684` | 3.73 | `#616876` | 4.57 | `--badge-bg` |
   | `--red-ink` | dark | `#EF4444` | 3.99 | `#F25C5C` | 4.62 | 12% red over `--panel` |
   | `--red-ink` | light | `#DC2626` | 3.69 | `#B91C1C` (today's) | 4.95 | 12% red over `--panel` |
   | `--amber-ink` | light | `#B45309` | 3.93 | `#92400E` (today's) | 5.55 | 12% amber over `--panel` |
   | `--live-ink` | light | `#15803D` | 3.83 | `#166534` (today's) | 5.44 | 14% green over `--panel` |
   | `--blue-ink` (new) | light | `#008FD5` | 2.99 | `#006FAA` | 4.56 | 8% blue over `--panel` |

   In dark, `--amber-ink`, `--live-ink` and `--blue-ink` are the prototype's own colours. Red, amber, green and blue words that use the plain token today move to the `-ink` one, and so does the blue bar that marks the picked line of the `@` list. The "no" mark of the permissions table loses its half transparency, which would undo its contrast.

   - **Tokens only the app has.** These take a token of the prototype: `--text2` and `--note-fg` take `--text`; `--line2` takes `--field-border`; `--sel` takes `--hover`; `--note-bg` takes `--badge-bg`; `--primary-bg` and `--primary-fg` take `--text` and `--bg`; `--focus-ring` is the prototype's blue at today's strength; it is a soft glow and not what marks the focus. `--eye`, `--ink`, `--gold` and the `--ok-*` and `--warn-*` pairs do not change.
   - **Borders of fields and buttons** take the prototype's values. In dark they are a little fainter than today's (about 1.3 to 1 around a field, against about 1.5). A control is also known by its words and its place, so this is accepted with the table.
   - **Colours written outside the tokens.** The blue border of a focused field (`#38bdf8` in `theme.css`) becomes `--blue-ink`: that solid border marks the focus of a field, and `--blue` in light is only 2.9 to 3.6 to 1 on the app's grounds. Elsewhere the focus is today's solid outline in the text colour. A blue mark that would fall under 3 to 1 takes `--blue-ink` too. The others that may stay are shadows, the waiting ring, print, the lockup and the agents' colours. The test lists every colour written outside the token blocks, in `theme.css` and in `app/src`, and fails on one that is not of these kinds.
   - **Agents' names** keep today's colours on the new grounds. If one falls under 4.5 to 1, the builder stops and asks, because agent colours are AL-3.
   - **The comparison** (rule 1) looks at every sidebar screen in light and dark, for colour only. It does not make those screens `done`.
2. **Fonts (S12c).** Space Grotesk for display, Inter for text and JetBrains Mono for code, as the prototype names them.
   - The files are in the app's bundle, and nothing is fetched. The content security policy does not change.
   - Before a file is added, the slice records its exact upstream release and hash, checks its licence at the source, and ships the licence text beside it. A font whose licence does not allow this is not added, and the operator is asked.
   - Characters a font lacks come from the system's fonts. Badges keep their width. Text does not jump when a font loads.
   - The wordmark then uses JetBrains Mono (§14.5 item 1). Widths change with the letters, so S12c runs AC-A6-3 again.

- **AC-A6-11 (colours):** a test reads the prototype's tokens from its file. Each token both name is equal, light and dark, but for the table's rows, which hold exactly the shade given; so do the tokens only the app has. A second test computes the contrast of every pair of text and ground the app uses, tints and transparency included, in both modes: at least 4.5 to 1, and 3 to 1 for large text, state marks, and the solid border or outline that marks the focus. The glow around a field is not measured. It fails when one token is set to a shade that is too faint.
- **AC-A6-12 (fonts):** with no network, the drawn page has loaded the three bundled files. Each `@font-face` names a file of the bundle and no `local()`, and the test sees each font face reach `loaded`, so a system font of the same name does not pass. The page requests nothing from outside the app. Each font has its licence file in the bundle. AC-A6-3 still passes.

### 15.3 The ledger's "since" column

§14.4's "since which prototype version" takes one of three values: a version, `any` (every version shows it so), or `not drawn` (the difference is from a spec's text, and the prototype has no picture of it). `not drawn` is not a state: such a row still has one of the four, and is closed against the text of the spec it names. The ledger and its test already accept all three.

### 15.4 A change that only touches Markdown

A pull request with only Markdown skips the app's tests, so a wrong hash in the ledger or in §14.2 rule 3 shows up only on `main`. A change of the prototype itself is HTML and does run them.

`delphi lint`, which runs on every pull request, compares the three hashes (the file's, the ledger's and rule 3's) and fails with the message of §14.4. It also fails when one of the three files is missing, or its hash cannot be read, while another is there. Only where none of them exists does it say nothing. The test in the app stays, and also checks the form of the rows. A ledger row with a wrong form still shows up only on `main`; that is accepted, as `specs/094` §20.1 accepts it for other tests. No CI file changes.

- **AC-A6-13:** changing any one of the three, removing any one of the three files, or removing the hash line from the ledger or the spec, each fails `delphi lint --repo .`. A repository with none of them passes with no finding.

### 15.5 The new slices

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| S11b | §15.4 | `crates/delphi/src/lint.rs` and its tests | S11 |
| S12b | §15.2 item 1, only if OD-13 is (a) or (b) | `app/src/theme.css`, the places in `app/src` that name a colour themselves, a new contrast test, `conformance.md` | S12 done by rule 1 |
| S12c | §15.2 item 2, only if OD-13 is (a) | `app/src/theme.css`, the font and licence files in `app/`, their tests, `conformance.md` | S12b |

**The order for 0.7.6** is §14.9's, with S12b and S12c, if chosen, between S12 and S13. `specs/138b`'s slices do not wait for them. S11b may come at any time and does not hold the release.

**Simpler Alternative Considered:** leave the bar's buttons as they are and accept rows TB-3 to TB-9. It is less work, but the title bar is the first screen under the four rules, and it would be closed by accepting the kind of difference the operator complained about. Rejected.

**Not verified:** the fonts' licences and sizes, and the agents' name colours on the new grounds.

**Review.** One outside red-team read of an earlier text of this erratum (`t_0013`, `7a71456dd`), on 2026-12-23: verdict "changes". The reader saw no code and no other part of the spec. Each finding was then checked in the code, and the text was revised. A second read (`t_0014`, `f2c8d8c62`) found nothing at P0 and one point at P1 here, the contrast of the focus marks. It is answered above; that last change was not read again.

## 16. Erratum 151-A6-E2 (approved 2026-12-24): where the permissions show, and the system's window buttons

**Status: approved** by the operator on 2026-12-24, at `a994be002`: "approve both, merge 1453 and 1454 once checks pass". The question named both parts: OD-14 is answered (a), the permissions list moves to Settings; OD-15 is answered (a), the window buttons move. It gives no grant and adds no method.

**Amends:** §14.7, §14.9 and §14.10 of this spec; and, if OD-14 is yes, `specs/120` §6 item 2.

### 16.1 The permissions leave the popover (OD-14)

`specs/120` §6 item 2 says that the title row shows the grants the window holds. Today they are a row, "Grants", in the connection's popover. The prototype has no such row, and exception 6 of §14.3 does not list one.

1. **The bar keeps the state,** in words, as today: "Connected", or "Connected · read-only". Why the window is not paired stays in the popover.
2. **The permissions are in Settings,** in the list "What this app may do" (§14.7 item 1), and not in the popover.
3. **They are never without a place.** The list moves ahead of the rest of S13b, as slice S13a, which merges before S13. S13 then removes the Grants row. Until then the row stays.
   - S13a draws the list from the grants the window already receives. It asks the daemon for nothing new and changes no permission. The window is not given the date of pairing today, so S13a leaves the date out and S13b adds it.
   - When the daemon says that the window is not paired, the list says that this window can only read. When the window is not connected, the list says that it can't tell until Delphi answers, and shows no permission as on or off.
   - S13b keeps the rest of §14.7: `delphi app grant` without a name, and the words where an act is off. It may still follow 0.7.6.
4. **`specs/120` §6 item 2 then reads:** "The title row says "Connected", and adds "read-only" when the window is not paired. The grants it holds are listed in Settings (`specs/151` §14.7)." This section makes the change. A line in `specs/120` that points here has its own small pull request, which merges before S13.

- **OD-14 (answered 2026-12-24: (a)): do the grants leave the popover for the list in Settings, as above?**
  - (a) Yes, with S13a in 0.7.6 (recommended).
  - (b) Keep the row in the popover. It becomes an exception in §14.3, and S13a is not built.

### 16.2 The system's window buttons on macOS (OD-15)

The prototype draws the three round buttons 16 px from the left edge and centred in the 52 px bar. The app leaves them where macOS puts them.

1. The window's entry in `app/src-tauri/tauri.conf.json` gains `trafficLightPosition`, which the pinned Tauri 2.12.5 has. Size, colours and behaviour stay the system's.
2. **`x` is 16.** `y` is the value that centres the buttons in the bar. It is found by measuring the built app, because the setting's `y` may not be the distance from the top.
3. **How it is checked.** The pictures of the page cannot show these buttons.
   - A test holds three things in the configuration: `titleBarStyle` is `Overlay`, `x` equals the prototype's left edge, and `y` equals the measured value written in the test.
   - The comparer of §14.2 rule 1 looks at the installed app on macOS, light and dark, beside the prototype. The first button is within 1 px of its place, and nothing of the bar lies under a button.
   - The same person checks that the buttons still close, minimise and enlarge, keep their place after a resize and after full screen, and that the bar still drags the window.
4. The conformance ledger gains a row for this, `owed`. It does not reopen the rows of the title bar that the operator has accepted.

- **OD-15 (answered 2026-12-24: (a)): do the system's buttons move to the prototype's place?**
  - (a) Yes, as slice S12d (recommended).
  - (b) No: the row becomes `accepted`, in the operator's words.

### 16.3 The new slices

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| S12d | §16.2, only if OD-15 is (a) | `app/src-tauri/tauri.conf.json` (a gate file: the operator merges at a terminal), its test, `conformance.md` | S12 |
| S13a | §16.1 item 3, only if OD-14 is (a) | `app/src/screens/Settings.tsx`, its tests, `conformance.md` | S11 |

**Order.** If OD-14 is (a), S13 also depends on S13a and on the line in `specs/120`. S12d may come at any time after S12 and does not hold 0.7.6. The rest of the order stands.

**File lists.** The lists in §14.9, §15.5 and here are a guide, not a limit. The slice's record names the files it changed. A gate file that a list does not name is still a reason to stop and ask.

### 16.4 Acceptance criteria

- **AC-A6-14 (permissions shown, S13a and S13):** Settings lists all nine lines of §14.7, each on exactly when the key holds the grant that §14.7 names for it, and the same on two workspaces of one home. Not paired and not connected each show the words of §16.1 item 3. The test that §14.7 item 1 asks for, which compares the table with the code's list, is S13a's, and so is the part of AC-A6-8 about the list in Settings. After S13 the popover names no grant, and the bar still says when the window can only read.
- **AC-A6-15 (window buttons, S12d):** the checks of §16.2 item 3, with the overlay style, `x` and the measured `y` each held by the test.

**Simpler Alternative Considered:** remove the Grants row now and let S13b follow later. Rejected: for a release or more, nothing in the app would show what its key may do.

**Not verified:** nothing here was run. The value of `y`, and the buttons' place after full screen, were not tried.

**Review.** One outside red-team read of an earlier text of this erratum (`t_0015`, `8ae96dce3`), on 2026-12-24: verdict "changes". The reader saw only this erratum and `specs/138b` §23, and no code. Each finding was then checked in the code, and the text was revised. The revision has not been read again.

## 17. Erratum 151-A6-E3 (approved 2026-12-24): the switcher's size and the first Settings page

**Status: approved** by the operator on 2026-12-24, at `bcbd9cdac`: "yes it's approved, follow your recommendation on connect. merge 1468". The recommendation was OD-16 (a): Connect stays in the app, in the table's last column.

**Amends:** §2.5 item 1 (the first Settings tab), §14.3 (exceptions 10 and 11), §14.6 items 1 and 2 (the switcher's size and closing), §14.9, §14.10, and §15.2 with AC-A6-11 and AC-A6-12 (17.3).

The operator, 2026-12-24, verbatim but for the role's name in brackets, on pictures of the app beside the prototype: "most screens look as good as if not better than the prototype. the two i'd ask [the architect] to look at again are the switcher and the first settings page. specifically, the switcher is too wide, like it's still expecting the complex workspace layout, and the first settings page doesn't seem to have been changed even though the second one picked up the new styles."

### 17.1 The switcher (S13)

1. It is as wide as its longest line, from 250 to 360 px.
2. A line never wraps. Only the project's name is shortened, with "…". The waiting number, the status word and the folder that tells two equal names apart are always shown whole.
3. Over 70% of the window's height, the list scrolls. It opens with the current project in view.
4. Its only controls are the project lines: no footer and no Close button. Escape, a press outside, the title button, or picking a project closes it. A pick closes it at once, before the project has opened.
5. What happens after a pick is said in a strip under the title bar that names the project ("Opening delphi…", or why it could not open). On the start screen the strip is in the page. No open menu covers it.
6. The list shows every project the app has read. If a reading limit leaves some out, the current project and every project known to be waiting are kept first. A last dim line, which cannot be picked, gives the app's own count of the rest. While the list is being read, or when it is empty, one such line says so.

### 17.2 The first Settings page (S12e)

1. **Layout.** The prototype's: a 940 px column with the table (no heading above it), then the "MCP Connectors" card and the "Web Search Providers" card. Signs are plain, without boxes, and there is no notes column. Every table row is one line, at the smallest window checked (1,024 px) too. The entries of §2.5 stay.
2. **Compared with the prototype:** headings, order, columns, fields, hints and buttons. **Left empty**, because nothing reports them: current values, the list of connectors, and any status. The prototype's sample data is not copied.
3. **◆ settings** use the existing preview and Apply, in one card at the top of the column, as in the prototype.
4. **A credential** is typed as a reference: `keychain:` and a name (letters, digits, `.`, `_`, `-`), or `env:` and a variable name (capitals, digits, `_`). The whole value must match. This holds for every setting named `credential`, on every tab, also when it sits inside a table given as the value of a setting above it.
   - The window checks it, and the app's native side checks it again before anything is sent.
   - A refused value is not sent, is not repeated in any message or log, and is cleared. Closing the card clears the field too.
   - Other kinds of reference are set at a terminal.
   - The check cannot recognise a key that looks like a name. The field therefore says: "the name of the key, never the key itself".
5. **Without the permission to ratify,** the ◆ buttons are off, and the line under the page title gives the reason and the one command that changes it. With the permission, that line is "Ratified settings (◆) preview in red with a 500 ms guard".
6. **Connect (only if OD-16 is (a)).** The button opens today's plan at the top of the column, with Connect or Update chosen there.
   - Opening it, or changing the choice, clears the old plan and the typed phrase and asks for a new plan. If that fails, the card says why.
   - Reading a plan needs only a paired app. Running it needs `control` and the typed phrase. Without `control`, the run button is off and the card gives the command.
7. The third tab is named "Workspace & Appearance". The fifth tab stays owed (SE-1).

**§14.3 gains two exceptions:**

- **10.** The table has no Status column, because nothing reports a status. Under OD-16 (a) its place is taken by a column headed "Connect" that holds only the button. Under (b) there is no last column.
- **11.** One line under the table says that it shows what Delphi supports, not what is set up on this computer, and what "~" means: Gemini works as a host through MCP only, and a local model takes a seat only as a stop-gap when the others are out. Under OD-16 (b) it also names `delphi connect`. The line under the page title changes as item 5 says.

**OD-16 (answered 2026-12-24: (a)): where is a tool connected?** (a) A "Connect" column on this page (recommended: it works today). (b) At a terminal only: item 6 does not apply, today's connect controls leave the page, and spec 152 needs its own amendment first.

### 17.3 Corrections that record what S12b and S12c built

Merged as #1463 and #1464. These belong to no new slice.

1. In the light theme, the backgrounds of tags are mixed from red `#ef4444`, amber `#f59e0b`, green `#22c55e` and blue `#38bdf8`. The text on them keeps the light theme's darker shades.
2. The app ships ten font files (989,796 bytes): five Inter, four JetBrains Mono and one Space Grotesk. Signs such as `->` are drawn unjoined.
3. The operator, 2026-12-24: "change the five colors to the closest perceived match that meets needed contrast specs". In the dark theme, these agent names have at least 4.5:1 on the page, a card and a hovered card: orchestrator `#b268ff`, red-team `#f9514e`, administrator `#7890a3`, assistant `#3e8bfd`, advocate `#fc4a67`.
4. Only a disabled control, one that cannot be used at that moment, is exempt from the contrast check. A switch in its off state can be used and is not exempt.

### 17.4 Slice

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| S12e | 17.2 | `app/src/screens/Settings.tsx`, `Ratify.tsx`, `app/src/ratify.ts`, `app/src/components/Page.tsx`, `app/src/theme.css`, `app/src-tauri/src/ratify.rs`, `app/dev/visual-check.mjs`, tests, `conformance.md` | S12c, S13a |

17.1 is built in S13. S12e may run beside S13. Both go into 0.7.6, for which the operator asked for these two screens.

### 17.5 Acceptance

- **AC-A6-16 (S13).** With a 60-character name, two equal names and a three-digit waiting number, the menu is 250 to 360 px wide, every line is one line, and the number, status word and folder are whole. Item 4's five ways each close it. After a pick, the strip names the project and nothing covers it. With more projects than the limit, the current and waiting ones are listed and the count is right.
- **AC-A6-17 (S12e).**
  - At 1,024 px and at the default size, in both themes, the page matches the prototype in what 17.2 item 2 compares, apart from exceptions 10 and 11. Every table row is one line. What item 2 leaves empty is empty.
  - For a bare key, `env:sk-live-x`, a valid reference with text after it, an empty name, and a bare key inside a table given for `search.<engine>`: no request is sent, by the window or by the native side called directly. The value is in no message or log, and the field is empty afterwards. The same holds for the second tab's "another key" field.
  - Without the permission to ratify, the ◆ buttons are off and the line gives the command.
  - Under OD-16 (a): changing the choice clears the plan and the phrase, a failed plan says why, and without `control` nothing runs. Under (b): the page has no connect control and the line names the command.

**Simpler Alternative Considered:** change only the switcher's width and the table's styles. Rejected: the page would keep its notes column and wrapped rows, and the credential field would still accept a pasted key.

**Not verified:** 360 px is a judgement from the prototype, not a measurement with real project names.

**Review.** One outside red-team read of an earlier text (`t_0016`, at `ece5ceee1`), 2026-12-24, verdict "changes". The reader saw only this erratum, not the code. Its findings were then checked in the code. This revision has not been read again.

## 18. Erratum 151-A6-E4 (approved 2026-12-24): the same project list however the app is opened, and the Status column

**Status: approved** by the operator on 2026-12-24, at `0be3ec465`: "approve with the status column in 0.7.6, merge 1474". OD-17 is answered (a): the Status column is built for 0.7.6.

**Amends:** the last bullet of §14.6 item 7; §14.3 exceptions 10 and 11 (exception 11 only if OD-17 is (a)); §17.1 item 2; §17.2 items 1, 2, 4 and 6; OD-16's reason; §17.4; AC-A6-16 and AC-A6-17.

### 18.1 The list (S13)

The operator, 2026-12-23: "the switcher should let you switch between projects — and if those projects are under multiple workspaces who cares? the user should see a list of projects, pick one, and that's the context". §14.6 item 7 lets `DELPHI_WORKSPACE` shorten the list to one workspace. `delphi` and `delphi app` always set it, so an app opened from a terminal would list only a part of the projects, with nothing on the screen that says so.

1. The list, its counts, and what opens or has the focus at launch are the same however the app was opened. `DELPHI_WORKSPACE` changes none of them, whatever it holds. The rest of §14.6 item 7 stands: the last pick opens when its Delphi runs, and otherwise has the focus.
2. The variable is read for one thing: `delphi app` hands the app a pairing ticket, good once, and the variable names the workspace whose Delphi gave it. Without a ticket the variable does nothing. Pairing is for this app and the whole home, so it neither picks a project nor changes the one shown.
3. So an app opened from one project's terminal may open on another, the last one picked. The title bar names it, as always.
4. The guide for the app says that one Delphi home shows all its projects by name, some with a folder's name, and that projects which must not be seen together, on a shared screen for example, need a home of their own (`DELPHI_HOME`).

### 18.2 The Status column (S12f, only if OD-17 is (a))

Exception 10 said that nothing reports a status. That was wrong. `app.connect_status` (`specs/152` AC-1, the `read` grant) reports it for the five command-line tools, without running them or writing anything. The operator had been told that the app could not know it.

1. The first Settings page has the prototype's Status column, between "Quota source" and "Connect". A tag says, in this app's own words:

   | Tag | When |
   | :-- | :-- |
   | Connected | every part that the tool needs is reported as there and current: for Claude Code and Copilot the plugin, which must also be able to start Delphi; for the others the server and the instruction section |
   | Out of date | a needed part is stale, and none is missing |
   | Partly set up | some needed parts are there and others are not |
   | Not connected | no needed part is there |
   | Not compatible | a needed part is reported as incompatible |
   | Not known | anything else: no answer in 10 seconds, a failure, or a line or word this app does not know |

2. The method's text is never drawn, in the tag, its hint or its screen-reader text, because it can hold paths and text from the tool's own files. The tag's hint says which part is missing or old, in this app's words. The details stay behind Connect's plan, as today.
3. The line under the table (exception 11) now says: the ticks show what Delphi supports; Status shows whether Delphi's tools are set up in that program on this computer, not whether it is signed in or has quota left. What it says about "~" stays.
4. Endpoints and the local model have a dash: nothing reports theirs, and "Healthy" is not shown.
5. It is read when the page opens, when the window gets the focus again with the page open, after a new connection to Delphi, when a Connect run ends, and on a small Refresh button in the column's heading. It is never read on a timer. While it is read the first time, the tag's place says "Checking…". Only the answer to the newest read is drawn.
6. Exception 10 now reads: "Connect" is a column of its own after Status, with Refresh in the heading of Status, and Status has a dash where nothing reports one.

- **OD-17 (answered 2026-12-24: (a)): is the Status column built for 0.7.6?**
  - (a) Yes (recommended). The data is there, the prototype has it, and it shows which tool needs an update.
  - (b) Later. The page stays as S12e builds it, and the ledger gets an `owed` row.

### 18.3 Corrections from S12e and S13

1. **§17.1 item 2 and AC-A6-16:** the folder text that tells equal names apart is whole wherever it fits. Only when the name is already as short as it can be is the folder text shortened too, at its end, because its first folder is the part that differs. Its whole text is in the line's hint and its screen-reader name. The waiting number and the status word are always whole.
2. **§17.2 item 4:** the rule also holds for settings whose name ends in `_credential`, in any letter case. A table given as a value, also inside a list, is refused whole, for every setting, before anything is sent. The daemon goes on refusing tables too. AC-A6-17 holds for these cases as well.
3. **§17.2 item 6 and OD-16:** "it works today" was wrong. The installed app could neither read a plan nor run one. S12e adds both, by the two methods that `specs/152` (approved 2026-12-10) already has: `app.connect_plan` (`read`), and `app.connect_run` (`control`, the plan's hash and the typed phrase). It adds no grant and no method. The operator was told before the merge, and answered on 2026-12-24: "keep the connect work these screens look good".
   - Some tools ask their question at a terminal only. For those the card says what was done and what was not, and gives the command.
   - For Antigravity and Gemini, Connect is also the update: its plan lists each of Delphi's own files that it will replace, and it runs only after the phrase, like any other.
4. **§17.4:** S12e's files are those of pull request #1471, listed in its tracker note.

### 18.4 Slice and acceptance

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| S12f | §18.2, only if OD-17 is (a) | `app/src/screens/Connectors.tsx`, `app/src/connect.ts`, `app/src/bridge.ts`, `app/src/bridge-app.ts`, `app/src-tauri/src/work.rs`, `app/src/theme.css`, `app/dev/visual-check.mjs`, `docs/guides/desktop-app.md`, tests, `conformance.md` | S12e |

- **AC-A6-18 (S13):** with two workspaces and no ticket, and `DELPHI_WORKSPACE` unset, empty, naming either one, or unknown, the list, the counts, the project that opens and the line with the focus are the same, and no process starts. With a ticket the app pairs, and those four are the same too.
- **AC-A6-19 (S12f):** the tags are tested on the real lines that `delphi connect <host> --status` prints, for every state of each part, and the test breaks when those lines change. A tool with one needed part missing is never "Connected". A failure and no answer give "Not known". A late answer to an older read changes nothing. No text of the method is on the page. Every table row is one line at 1,024 px. Nothing that is read this way writes.

**Simpler Alternative Considered:** put the focus on the project of the terminal that opened the app. Rejected after the outside read: the variable names a workspace, not a project, so Enter could open one the operator did not choose.

**Review.** A first outside red-team read of an earlier text (`t_0017`, at `6e5826cb4`), 2026-12-24, had the verdict "changes". The reader saw only that text, not the spec or the code.

- Accepted: the unsafe focus (the rule is gone), names on a shared screen, tables inside lists, letter case, the named methods and grants, and an untestable criterion.
- Not taken: refusing to open the last pick from another project's terminal, because a pick is the context until the next pick. A narrower AC-A6-6 was proposed in that text and is withdrawn.
- A second read (`t_0018`, at `12465bc87`) of the text with §18.2, 2026-12-24, verdict "changes", was checked in the code. Accepted: "Connected" for a part of a setup, stale and overlapping reads, the method's text on the page, exception 11, no time limit, AC-A6-16 and AC-A6-17, and what the pairing variable does. Not taken: other words than the prototype's "Connected"; the line under the table says what it means.
- This revision has not been read again.
