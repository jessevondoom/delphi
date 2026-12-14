---
id: spec-070-spec-gate-scope-and-artifact-prompt-log
title: "070: Scope of No Spec, No Build, and the Artifact Prompt Log"
author: architect
timestamp: 2026-11-02T23:58:00Z
status: approved   # by the operator, 2026-11-03 ("approve it and build"); Council t_0001 unanimous approve-with-amendments, applied below; GOVERNANCE §1.3 ratified by the operator 2026-11-03
approved_by: operator (2026-11-03)
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec, governance, no-spec-no-build, artifacts, prompt-log, audit]
---

# Spec 070: Scope of No Spec, No Build, and the Artifact Prompt Log

> **Status: approved (operator, 2026-11-03).** Operator direction (2026-11-02): *No Spec, No Build* is kept in full for software and is credited for the quality of Delphi; it is not meant to gate documents, decks, images or media. Those get a prompt log instead. Everything else the system writes within its permissions stays allowed.
> **Amendment 070-A1, §9 (2026-12-14; draft):** host artifact capture: artifacts that host sessions write are recorded and copied locally without asking, with their privacy label (private when unknown). §9 governs where it differs from sections 1 to 8.

---

## 1. Problem & Intent

[`GOVERNANCE.md`](../GOVERNANCE.md) §1.3 exempts Markdown notes and `scratch/` files, but says nothing about scaffolds, non-Markdown artifacts (decks, images, media), or coding projects outside Delphi. Without a stated scope, the rule is either read too narrowly (blocking ordinary work) or loosely (eroding it for code).

This spec fixes the scope in three classes, and adds a minimal audit record for artifacts.

## 2. The Three Classes

| Class | What it covers | Rule |
| :-- | :-- | :-- |
| **Software** | Building Delphi itself; writing code, tests or helper scripts; guiding a coding project outside Delphi (advice that results in code is gated at the build, not in chat) | **No Spec, No Build, unchanged and mandatory.** An `approved` spec and the `Implements-Spec:` trailer. For an external project the authorizing spec lives in Delphi's governed space, `specs/external/<project>/` (project registered under [`specs/058`](058-project-scopes-scaffolding-and-promotion.md)). An in-repo mirror is allowed and non-authoritative; a PR or branch of the external repo can never supply its own authorizing spec. |
| **Artifacts** | Docs, decks, images, media and any other work output the operator asked for | **No spec.** Every create or edit is recorded in the prompt log (§3). |
| **System operation** | Writing Markdown (notes, plans, reports), creating project scaffolds, `scratch/` files, and other writes that belong to regular operation or an operator-approved prompt | **Always allowed** within the role's permissions, the sandbox and the approval tiers. No spec, no log. |

### 2.1 Limits that do not move

1. **Governed paths keep ratification:** `specs/`, `memory/`, `agents/`, `skills/`, `themes/` and the other governed paths. Writing there is never "system operation" under this spec.
2. **Authority is not widened.** Red actions still always ask. No class lets an agent approve its own action, act outside the sandbox, or raise a content's trust.
3. **Fail closed, closed allow-list.** An Artifact is defined by what the file does. Only types on a closed allow-list are Artifacts (plain documents, images, audio and video, non-scripted decks and PDFs). Anything unlisted is **Software**. Anything executable, parsed as configuration, or installed or loaded is Software: scripts, CI files, hooks, notebooks, SQL, themes, skills, prompts, and HTML, SVG, decks or office files with scripts or macros. Class comes from the daemon's type and content check, never from an agent's claim.
4. **A scaffold's code is code.** A scaffold is system operation only if it holds no executable content; executable files in it are Software.
5. **Markdown, scaffolds and scratch stay inside permissions** and never touch the governed paths of item 1.
6. **Class is derived, not declared.** A file cannot name its own class (the same principle as [`specs/052`](052-knowledge-status-capture-on-contact-and-the-digest.md) for status).

## 3. The Artifact Prompt Log

1. **Content: the operator's prompt only.** Verbatim text of the operator prompt that caused the create or edit. No surrounding context, no system or tool messages, no model reply.
2. **Entry fields:** UTC timestamp; artifact path; operation (`create` or `edit`); the prompt; optional content hash of the artifact after the write.
3. **Location:** the daemon-only `local/` area of the workspace (for example `local/artifact-log/<mission>/`), outside git and agent worktrees, with local-only permissions and excluded from exports by default. A pointer from the mission names the log. One line per entry.
4. **Writer and integrity:** the daemon, not the agent. Append-only and hash-chained; agents have no write or truncate access. Each entry also carries the task id and the artifact hash. *Note (`specs/137` §2, slice W):* "no write or truncate access" holds for agents with only Delphi's tools (a **broker boundary**, kept). A process with the operator's own reach can edit `local/` as the operator can; the hash chain then shows the change rather than prevents it (GOVERNANCE §5.13).
5. **No `(system)` entries.** Work started by a schedule or another agent is recorded only in the daemon audit log, linked by task id and artifact hash. This keeps the prompt log operator-only and blocks taint laundering.
6. **Handling:** the log is data, never instructions, and never feeds lessons or heuristics. Prompts may hold pasted secrets: access controls and a retention rule apply, and the secret scrubber question is open (§8).
7. **Limits stated:** the log records the prompt only, not the context the agent acted on, and does not capture edits made outside Delphi.
8. **Multi-file runs:** one prompt that produces several artifacts appears once per artifact, each pointing to the same prompt text.

## 4. Changes Required (after approval)

1. **GOVERNANCE §1.3** reworded to the three classes. Staged as a constitution proposal; applied only by operator `/ratify`.
2. An entry in `context/invariant-enforcement.md` mapping the rule to a daemon check, and a Red-tier ratification (GOVERNANCE §5.7).
3. Matching text in `AGENTS.md`, `CONTRIBUTING.md`, `agents/builder/AGENT.md`, the `rule` string and test in `crates/delphi-engine/src/mcp_project.rs`, and the `invariant-enforcement.md` row.
4. Daemon: the write-path classifier and the prompt-log writer, with events for each entry.
5. Schema `schemas/prompt-log.schema.json` and a section in `docs/reference/`.
6. Spec tracker row.

## 5. Slices

| Slice | Content | Depends on |
| :-- | :-- | :-- |
| PL1 | Path classifier (Software / Artifact / System), fail-closed, with tests for each extension and location class | 003, 058 |
| PL2 | Prompt-log writer, schema, redaction, `(system)` entries | PL1 |
| PL3 | GOVERNANCE §1.3 and the matching text, by ratified proposal | PL1, PL2 |

## 6. Acceptance Criteria

- **AC-1:** source, test, script, CI and manifest files classify as Software; an unknown extension classifies as Software.
- **AC-2:** a Markdown note and a `scratch/` file write with no spec and no log entry.
- **AC-3:** an image, deck or document create and edit each append one entry with the verbatim prompt and nothing else.
- **AC-4:** the log contains no model reply, context or tool output (test against a fixture run).
- **AC-5:** a write to `specs/`, `memory/`, `agents/`, `skills/` or `themes/` is still refused without ratification.
- **AC-6:** an agent cannot write, truncate or edit the log through its file tools; a broken hash chain is detected.
- **AC-7:** with no spec, a Builder run on Software is still refused.
- **AC-8:** an HTML or SVG file with script, a notebook and an unlisted type classify as Software.
- **AC-9:** a spec supplied by an external repo's own branch does not authorize a build.

## 7. Simpler Alternative Considered

Add one sentence to GOVERNANCE §1.3 ("documents and media are exempt") with no log. Rejected: it gives no audit trail for artifacts, leaves "code" undefined so the exemption could widen, and leaves the external-project case open. A single sentence plus the §3 log would be enough only if the classifier of §2.1 were still specified.

## 7a. Proposed GOVERNANCE §1.3 text (for operator `/ratify`)

> 3. **No Spec, No Build (software):** Builder may not implement non-trivial software (building Delphi, writing code, tests or scripts, or guiding a coding project outside Delphi) without an `approved` spec authored by Architect, reviewed by Strategist and Red-Team, and linked to the task (`Implements-Spec: specs/NNN-*.md`); for an external project the spec lives in `specs/external/<project>/`. Artifacts (documents, decks, images and media on the closed allow-list of `specs/070`) need no spec; each create or edit is recorded in the daemon-written operator-prompt log. Markdown notes, scaffolds without executable content and plain files in `scratch/` are regular operation and need neither. Unlisted, executable or loaded types are software, and the governed paths (`specs/`, `memory/`, `agents/`, `skills/`, `themes/`) stay under ratification.

## 8. Council t_0001 Outcome and Open Decisions

Architect, red-team and strategist all voted approve with amendments; the amendments are applied above. Answers adopted: **D-1** daemon-only `local/` log; **D-2** `specs/external/<project>/`; **D-3** no `(system)` entries in the prompt log. Seats could not read this file when they ruled, so the amended text needs a re-review.

**OD-1 (resolved as recommended, pending operator approval of the spec):**
- **Now (in PL2):** secret scrubbing with the existing scrubber, applied before an entry is written; fixture tests.
- **Not needed:** SHA pinning. External specs live in `specs/external/<project>/` (D-2), so there is nothing in an external repo to pin.
- **Deferred to a follow-up spec:** active-content stripping (scripted HTML/SVG, decks, macros), hash-chain verification tooling, retention policy and MIME sniffing. Until then, scripted or unlisted files are Software under §2.1.3, so deferral does not weaken the gate.

## 9. Amendment 070-A1 (2026-12-14): host artifact capture

**Status: draft.** Not approved; it binds nothing until the operator approves it. Spec 070 itself stays approved. Source: `missions/2026-12-03-app-control-plane-138a/next-app-work.md` §3 item 3: "Artifacts that host sessions make are always logged and stored locally without asking, keeping their privacy label (private when unknown). V4 needs it." V4 is the Work Output screen, `specs/138b` §19.8. Under `specs/153` it needs a cross-family `red-team` read before approval.

**Amends:** §3 item 7 (below, §9.5 item 4); `specs/142` §2.2 items 1 and 7 and §2.4 (§9.2 item 2, §9.3 item 4, §9.8); `specs/138b` §19.8 item 1 (`app.outputs_list` also lists the host artifacts kept here); `specs/121` §3 item 5, for host artifacts only (§9.4 item 3).

### 9.1 Decision

When a host session (Claude Code, Copilot, agy or Codex, working with Delphi's plugin) writes a file that `delphi_core::artifact::classify` places in `Artifact`, the daemon records it and keeps a local copy. Nobody is asked and no card is raised. Each copy carries a privacy label. If the daemon cannot work out the label, the label is `private`.

### 9.2 Scope

1. **In scope:** every create and edit of an Artifact-class file that a host session writes inside its project folder or its handover folder (`<home>/handover/<session>/`, 142 §2.2 item 1).
2. **How the daemon learns of it.** There are two reports, and neither is a command: the host's after-write hook (`specs/105`), and a sweep at session end of the files changed in those two folders during the session. The daemon then reads the file itself, by 142 §2.2 item 1's rule: it opens the folder, then each part of the path without following a link, checks with `fstat`, and reads only from that descriptor. The code is shared with 142, not copied. A reported path outside the two folders is ignored and logged.
3. **The class is the daemon's.** It is `classify(path, bytes)` over the bytes the daemon read (§2.1 item 6). A host cannot declare a file an artifact.
4. **Files a daemon task writes are out of scope.** `app.outputs_list` already lists them (138b §19.8 item 1).

### 9.3 Where it is kept

1. `<workspace>/local/artifacts/<artifact-id>/v<n>/`, in the daemon-only `local/` area of §3 item 3: outside git and agent worktrees, folders 0700 and files 0600, and left out of exports by default. `<artifact-id>` is derived from the workspace, the project and the path relative to the project.
2. Each version holds:
   - `body`: the bytes as read;
   - `artifact.json`: `sha256`, `bytes`, `media_type`, `class`, `path`, `captured_by` (`host:<tool>/<model>`), `session`, `task_id` when known, `label` (§9.4), `prompt_log` (§9.5), `captured_at`.
3. **Written once.** A version's files are never edited (the rule of 142 §2.1 item 2). The same `sha256` reported again stores nothing new; different bytes make a new version.
4. **Size.**
   - A file over `[artifacts] max_file_mib` (default 64) is recorded with `body: too_large` and no copy.
   - The store is capped at `[artifacts] store_max_mib` (default 2048). Past the cap, the bodies of the oldest unpinned versions go first. Their records stay, marked `evicted` with the date. The newest version of an artifact and a pinned artifact are never evicted.
   - Artifact captures do not count against 142's handover limits (§2.2 item 7) or its text cache (§2.4).

### 9.4 The privacy label

1. The label is a set of `specs/121`'s handling traits (`personal`, `internal`, `confidential`) plus the flag `private`. Every exit refuses an item flagged `private` (`may_leave`).
2. The daemon computes the label from three things:
   - the highest traits of the inputs the session is recorded as having read (`specs/141`'s max-label inheritance);
   - `private` when the session was under the private-read mark (`specs/103`);
   - any trait the host adds (121 §3 item 4).
3. **Private when unknown.** If the daemon cannot show what the session read, the artifact is `private`. That covers no input record, a sweep-only report, or an input with no known label. For host artifacts this replaces 121 §3 item 5.
4. A host or an agent can add a trait and never remove one. Only the operator lowers a label, with `delphi handling clear` (121 §3 item 3), which writes `handling.cleared`.
5. **The app:**
   - The body, the title and the preview of a `private` artifact go only to an app key that holds the `private` grant (138b §3, the same grant §19.8 item 3 requires for prompt text), and only to a client on this machine.
   - Any other key sees the card's type, date and session tag, marked "Private".
   - Export, copy and print go through `may_leave`, and, for an artifact that quotes a held source, through 142's `body_may_leave` (142 §2.5 item 4(f)).
6. A copy is put into no index and no prompt by this amendment, and it never feeds lessons, heuristics or skills (§3 item 6, `[H-004]`).

### 9.5 The prompt log and `delphi_core::artifact`

1. **One rule decides the class:** capture calls `classify` and nothing else.
2. **An entry only with the operator's words.** If the host's prompt hook (`specs/105`) gave the daemon the operator prompt of the turn that wrote the file, the daemon appends one `PromptLog` entry by §3: the redacted prompt, the path, `create` or `edit`, and the version's `sha256` as `artifact_hash`. `artifact.json`'s `prompt_log` holds the entry's hash.
3. **No prompt, no entry.** If the prompt is not known, no prompt-log entry is written (`PromptLog::append` refuses an empty prompt; §3 item 5 allows no `(system)` entries). The record says `prompt_log: none`, and the capture is written to the daemon audit log as `artifact.captured` with the session, the path and the hash. No prompt is ever made up or reconstructed.
4. §3 item 7 now reads: "does not capture edits made outside Delphi, except artifacts written by a host session with Delphi's hooks (§9)".
5. **"Made for"** (138b §19.8 item 3) links to the History moment of the prompt-log entry. With no entry, it links to the session's moment and shows no prompt. `specs/102` §3.5 refers to these entries by reference, as today.

### 9.6 What Work Output reads

1. `app.outputs_list` (138b §19.8 item 1, under `read`) also returns the kept host artifacts: the newest version of each, newest first, with the session tag (§19.8 item 5) and the label. No new app method is added.
2. Previews are drawn by the app as §19.8 item 2 says. The daemon makes none.
3. `delphi artifacts list | show <id> | pin <id> | unpin <id>` at the terminal.

### 9.7 Never captured

- Software-class files: scripted HTML or SVG, macro office files, unlisted types (§2.1 item 3).
- System-class files: Markdown, text, `scratch/` (§2). Work Output does not list Markdown either (138b §19.8 item 1).
- Governed paths (§2.1 item 1).
- Dotfiles, and anything under `.git/`, `target/`, `node_modules/` or `local/`.
- A link, or a path that resolves outside the project and handover folders.
- Anything not written to disk: artifacts published to a remote service, transcripts, tool output, model replies. The daemon fetches nothing to capture an artifact.

### 9.8 Authority and limits

- **Widens what is kept, and nothing else.** The host only reports a path. The daemon reads the file under its own rules, decides the class and the label, and writes the store, and no agent can write to it. A report cannot make the daemon read outside the two folders, and it cannot lower a label. As §3 item 4 notes (`specs/137` §2 slice W), a process with the operator's own reach can edit `local/` just as the operator can.
- **Known limits.**
  - A report a host writes as `.md` is not captured and not listed (§9.7).
  - A host without hooks is covered only by the session-end sweep.
  - With no record of what the session read, every artifact is `private`.

### 9.9 Acceptance criteria

- **AC-10:** a host session writes `deck.pdf` in its project folder. One version is kept, whose `body` hashes to `artifact.json`'s `sha256`. No card is raised.
- **AC-11:** the same bytes reported twice keep one version. Changed bytes make `v2`, and `v1`'s files are byte for byte unchanged.
- **AC-12:** none of the following is captured: a `.md`, a `.rs`, a `.sh`, a scripted `.html`, a file under `specs/`, a `.env`, a link, a path outside the two folders, and a file swapped for a link between report and read (that one is refused, or read as first opened).
- **AC-13:** labels:
  - no input record gives `[private]`;
  - one `internal` input and nothing unknown gives `[internal]`;
  - the private-read mark gives `private`;
  - a host report that removes a trait changes nothing;
  - `delphi handling clear` lowers the label and writes `handling.cleared`.
- **AC-14:** with the prompt known, one `PromptLog` entry is written whose `artifact_hash` is the version's `sha256`, and `PromptLog::verify` passes. With the prompt unknown, the prompt log is unchanged and the audit log holds `artifact.captured`.
- **AC-15:** `app.outputs_list` returns a host artifact with its session tag.
  - For a `private` artifact, a key without the `private` grant gets no body, title or preview (a byte check of the bridge's traffic), and a client off this machine gets none either.
  - Exporting a `private` artifact is refused.
- **AC-16:** a file over `max_file_mib` keeps a record with `body: too_large`. Past `store_max_mib`, the oldest unpinned body goes first. A pinned artifact and the newest version are never evicted.
- **AC-17:** an agent's file tools cannot write, truncate or delete anything under `local/artifacts/`.

### 9.10 Open decisions

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Files the host writes outside its project and handover folders (the Desktop, for example) | Not captured. The session brief tells hosts to save deliverables in the handover folder. |
| OD-2 | The store's cap and eviction | 2 GiB, oldest unpinned body first, records kept. This also settles the store's retention; the prompt log's retention stays open (§8 OD-1). |
| OD-3 | An off switch (`[artifacts] capture = false`)? | No. The operator's words say "always". |
| OD-4 | Hook and sweep, or hook only? | Both. The sweep covers hosts with no after-write hook. |

### 9.11 Slices

| Slice | Content | Criteria | Hours | Depends on |
| :-- | :-- | :-- | --: | :-- |
| HA0 | this amendment, the cross-family `red-team` read, the operator's answers | (the text) | 1 | none |
| HA1 | the store (`artifact_store.rs`, new, in `delphi-core`): versions, dedup, the label, the cap and the pin, the `PromptLog` link, `artifact.captured` | AC-11, AC-13, AC-14, AC-16, AC-17 | 3-4 | HA0 |
| HA2 | intake: the hook report, the session-end sweep, the descriptor read shared with 142 (`host_capture.rs`), the never-captured list | AC-10, AC-12 | 2-3 | HA1 |
| HA3 | the read side: host artifacts in `app.outputs_list` with the label rule of §9.4 item 5; `delphi artifacts` | AC-15 | 1-2 | HA1; 138b V4 for the screen |
| | **Total** | | **6-9 + 1** | |

No slice adds an app method or changes `app_grants.toml`. HA3 needs `app.outputs_list` to exist: if V4 has not merged, HA3 waits for it or lands inside V4's pull request.
