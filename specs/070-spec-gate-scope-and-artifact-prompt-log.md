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
Revised after the cross-family red-team read t_0005 (2026-12-14).

**Amends:** §3 item 7 (§9.5 item 5); `specs/105` §2 and §6 (a fourth hook event, §9.2 item 2) and, only if OD-5 is answered yes, §4 item 4 (§9.5 item 3); `specs/142` §2.2 items 1 and 7 and §2.4 (§9.2 item 3, §9.3 item 5, §9.8); `specs/138b` §19.8 items 1 and 2 (§9.4 item 5, §9.6); `specs/121` §3 item 5 and `specs/141` §2.1 item 3, for host artifacts only (§9.4).

### 9.1 Decision

When a host session (Claude Code, Copilot, agy or Codex, working with Delphi's plugin) writes a file that `delphi_core::artifact::classify` places in `Artifact`, the daemon records it and keeps a local copy. Nobody is asked and no card is raised. Capture is always on (OD-3). Each copy carries a privacy label. If the daemon cannot show everything the session read, the label is Private, and for a host session it never can (§9.4 item 2).

### 9.2 Scope

1. **In scope:** every create and edit of an Artifact-class file that a host session writes inside its project folder or its handover folder (`<home>/handover/<session>/`, 142 §2.2 item 1).
2. **How the daemon learns of it.** Two reports, neither a command:
   - **The after-write hook**, a fourth event of `specs/105`: `delphi mcp --hook after-write [--host <id>]`. 105 has three events today and none reports a write. For Claude Code it is `PostToolUse` on the tools that write files (Write, Edit, MultiEdit, NotebookEdit). It takes from the hook input the file path, the session id (105 A3's rule) and the host's turn id where the input carries one (`prompt_id`; 105 §11 saw it on other events, not yet on `PostToolUse`), and nothing else. It appends one line `{path, turn?, ts}` to `local/host-sessions/<tool>-<id>.writes` (0600; at most 10,000 lines or 1 MiB, past which it writes nothing and counts the drop). It keeps 105 §2's rules: a 150 ms budget, exit 0 always, prints nothing, silent when `[mcp] session_hooks` is off. The daemon drains the file. The plugin's hooks file gains the event (105 §6).
   - **The sweep**, when the session ends: at 105's `session-end` where the host has it, otherwise when the session's `delphi mcp` server process exits. Its baseline is the session's start (the `session-start` hook, or the server's start). It takes the files in the two folders whose `ctime` is at or after the baseline (`ctime`, so a file unpacked from an archive with an old `mtime` is seen), at most 2,000 a session. It skips a file that is an unmodified tracked file of a git repository, read from the index in process; no process is started.
3. **The daemon reads the file itself**, with `pathguard::resolve_nofollow` (`crates/delphi-core/src/pathguard.rs`), the descriptor walk 142 §2.2 item 1 describes, shared and not copied. It opens the folder, then each component with `O_NOFOLLOW`, and the file with `O_NONBLOCK` so a FIFO cannot hang it. It checks the open descriptor with `fstat`: a regular file with one link. It reads only from that descriptor, in one bounded pass that hashes the bytes as it writes them to a temp file in the store, then moves the file into place. If size or `mtime` differ between the `fstat` before and after the read, the file was being written: nothing is kept, and the next report or sweep tries again. A reported path outside the two folders is ignored and logged.
4. **Exclusions apply to every component** of the path below its folder: a component that starts with `.`, or is `target`, `node_modules` or `local`, excludes the file.
5. **The class is the daemon's:** `classify(path, Some(bytes))` (`artifact.rs:69`), over the path relative to its folder and the bytes the daemon read (§2.1 item 6). A host cannot declare a file an artifact.
6. **The type check.** `classify` decides the plain types by extension alone (`ARTIFACT_PLAIN`, `artifact.rs:29`) and the types that can carry script by a marker scan of the bytes (`artifact.rs:53-64`); it sniffs no type (§8). Capture therefore also refuses, as a refusal and not a class:
   - bytes that do not begin with the signature of their extension (a fixed table in the store, one row for each type of `ARTIFACT_PLAIN` and `ARTIFACT_CHECKED`; a type with no row is not captured);
   - a PDF that holds `/JavaScript`, `/JS`, `/Launch` or `/EmbeddedFile`.
   `media_type` is set from the signature, never from the host.
7. **Files a daemon task writes are out of scope.** `app.outputs_list` already lists them (138b §19.8 item 1).

### 9.3 Where it is kept

1. `<workspace>/local/artifacts/<artifact-id>/`, in the daemon-only `local/` area of §3 item 3: outside git and agent worktrees, folders 0700 and files 0600, and left out of exports by default. `<artifact-id>` is random, given at the first capture. The store keeps its own map from project and relative path to id. The id says nothing of the path.
2. Each version, `v<n>/`, holds:
   - `body`: the bytes as read;
   - `artifact.json`: `sha256`, `bytes`, `media_type`, `class`, `path`, `op` (§9.5 item 2), `source` (`after_write` or `sweep`), `turn` when known, `captured_by` (`host:<tool>/<model>`), `session`, `label` and `label_reason` (§9.4), `prompt_log` (§9.5), `captured_at`.
3. **Written once.** A version's files are never edited (the rule of 142 §2.1 item 2).
   - Bytes equal to the newest version write no version (the hook and the sweep report the same write).
   - Bytes equal to an older version make a new version that names the older body, with no second copy.
   - Other bytes make a new version.
4. **Records are bounded.**
   - An artifact keeps at most `[artifacts] max_versions` (default 100) versions. Past it, the oldest version's folder is removed and one line in the artifact's `history.jsonl` says so.
   - The store keeps at most `[artifacts] max_artifacts` (default 20,000). Past it, the oldest artifact with no pin and no capture in 30 days is removed the same way.
   - Each capture is in the daemon audit log whatever is removed later (§9.5 item 4).
5. **Size.**
   - A file over `[artifacts] max_file_mib` (default 64) is recorded with `body: too_large` and no copy.
   - The store is capped at `[artifacts] store_max_mib` (default 2048). Past the cap, bodies go in this order until the store is under it:
     - first, the oldest unpinned bodies that are not the newest version of their artifact;
     - then, the oldest unpinned newest-version bodies.
     Their records stay, marked `evicted` with the date.
   - Pinned bodies are capped at `[artifacts] pinned_max_mib` (default 1024, below `store_max_mib`; the daemon refuses a config where it is not). A pin past it is refused.
   - When only pinned bodies are left and the store is still full, a new capture is recorded with `body: store_full` and no copy, and `delphi doctor` says so.
   - Artifact captures do not count against 142's handover limits (§2.2 item 7) or its text cache (§2.4).

### 9.4 The privacy label

1. The label is a `specs/141` label, the set of 141 §2.1 item 1's marks. The app shows the strictest label as **Private**. In code it is no new mark and no flag, so the word does not collide with 121's `personal` trait (121 §2 item 5) or 138b's `private` grant.
2. **Private when unknown, and a host session's reads are never fully known.** Delphi records only what a session read through Delphi's tools. A host also reads through its own shell, editor and other servers, with the operator's reach (`specs/137` §2, GOVERNANCE §5.13), and Delphi sees none of it. So every host artifact starts with the label 141 §2.1 item 4 gives material that is not known: every mark (OD-7). For host artifacts this replaces 121 §3 item 5.
3. **What the daemon did see** is kept as `label_reason`: `inputs_unknown`; the traits of the inputs the session read through Delphi's tools (141's max-label inheritance); the private-read mark (`specs/103`) when set; traits the host added (121 §3 item 4). `delphi artifacts show` prints it.
4. **Only the operator lowers it.** `delphi handling clear <artifact-id> <mark>` (121 §3 item 3), at a terminal or the console, writes `handling.cleared`. For a host artifact it also clears `library_private` and `text_held` (141 §2.1 item 3, for host artifacts only). It prints `label_reason` before it clears. A host or an agent can add a trait and never remove one. Clearing does not lift the held-source check: `body_may_leave` finds held text by its block index, whatever an output's records say (142 §2.5 item 4).
5. **The app.**
   - "On this machine" means the app socket, which takes only local processes of the operator's own user id (138a §3). No relay, remote or other-scope path reaches `app.outputs_list` or returns any part of a host artifact.
   - The body, title, path, file name and preview of a host artifact whose label holds any mark but `internal` go only to a key that holds the `private` grant (138b §3). Any other key sees its id, type, date and session tag, marked "Private".
   - Previews are 138b §19.8 item 2's: images and PDFs as images; HTML in the sandboxed frame with scripts, forms, navigation and network off; an SVG only as an image, never as inline markup. The body is served with the daemon's `media_type`.
   - Export, copy and print go through 141's sinks (`may_leave` with the label) and through `body_may_leave` over the text the daemon can extract (142 §2.5 item 4 (f) and (h)). Under the strictest label, export is refused until the operator clears it.
6. A copy is put into no index and no prompt by this amendment, and it never feeds lessons, heuristics or skills (§3 item 6, `[H-004]`).

### 9.5 The prompt log and `delphi_core::artifact`

1. **One rule decides the class:** capture calls `classify`. §9.2 item 6 only refuses.
2. **Create or edit is the daemon's:** `create` when the artifact has no earlier version, otherwise `edit`.
3. **An entry only with the operator's words, matched by turn.** Today 105 §4 item 4 stores and sends nothing of the operator's prompt, so the daemon has none for a host write. If the operator answers OD-5 yes:
   - the `prompt` hook appends `{prompt_id, ts, prompt}` to `local/host-sessions/<tool>-<id>.prompts` (0600, at most 64 entries), the prompt redacted by the existing scrubber before it is written;
   - the daemon deletes the file once the session's sweep has drained it, and at start for any session that ended more than 24 hours ago;
   - a capture from the after-write hook whose turn equals a stored `prompt_id` gets one `PromptLog` entry by §3: that prompt (redacted again by `PromptLog::append`, `artifact.rs:171`), the path, the op, the version's `sha256` as `artifact_hash`, and `task_id` = `host:<tool>:<session>:<prompt_id>`. `artifact.json`'s `prompt_log` holds the entry's hash.
   Matching is exact. Nothing is matched by time or by "the session's last prompt".
4. **No match, no entry:** a sweep capture, a report with no turn, a turn with no stored prompt, and every host capture while OD-5 is not answered yes. The record says `prompt_log: none` (`PromptLog::append` refuses an empty prompt; §3 item 5 allows no `(system)` entries). Every report writes `artifact.captured` to the daemon audit log with the session, the artifact id, the version, the hash, `source` and `deduplicated` (true when it stored nothing new). No prompt is ever made up or reconstructed.
5. §3 item 7 now reads: "does not capture edits made outside Delphi, except artifacts written by a host session with Delphi's plugin (§9)".
6. **"Made for"** (138b §19.8 item 3) links to the History moment of the prompt-log entry. With no entry, it links to the session's moment and shows no prompt. `specs/102` §3.5 refers to these entries by reference, as today.

### 9.6 What Work Output reads

1. `app.outputs_list` (138b §19.8 item 1, under `read`) also returns the kept host artifacts: the newest version of each, newest first, with the session tag (§19.8 item 5) and the label, under §9.4 item 5. No new app method is added.
2. Previews follow §9.4 item 5. The daemon makes none.
3. `delphi artifacts list | show <id> | pin <id> | unpin <id>` at the terminal; `purge <id>` only if OD-6 is answered yes.

### 9.7 Never captured

- Software-class files: scripted HTML or SVG, macro office files, unlisted types (§2.1 item 3).
- System-class files: Markdown, text, `scratch/` (§2). Work Output does not list Markdown either (138b §19.8 item 1).
- Governed paths (§2.1 item 1).
- A path with any component that starts with `.`, or is `target`, `node_modules` or `local` (§9.2 item 4).
- A link, a file with more than one link, anything not a regular file, or a path that resolves outside the project and handover folders.
- A file that fails the type check (§9.2 item 6).
- Anything not written to disk: artifacts published to a remote service, transcripts, tool output, model replies. The daemon fetches nothing to capture an artifact.

### 9.8 Authority and limits

- **Widens what is kept, and nothing else.** The hooks report a path, a turn and, under OD-5, the operator's own prompt. The daemon reads the file under its own rules, decides the class and the label, and writes the store, and no agent with only Delphi's tools can read or write it (`local/` is never readable, `pathguard.rs:116`). A report cannot make the daemon read outside the two folders: no link is followed and a hard link is refused. It cannot lower a label. As §3 item 4 notes (`specs/137` §2 slice W), a process with the operator's own reach can edit `local/` just as the operator can.
- **Known limits.**
  - A report a host writes as `.md` is not captured and not listed (§9.7).
  - A host with no after-write hook is covered by the sweep only, and its captures have no prompt-log entry. A host with neither session hooks nor the plugin's MCP server is not covered.
  - Every host artifact starts Private until the operator clears it.
  - `classify`'s scan is a deny list (active-content stripping is deferred, §8). HA2 fixes the event-handler gap; others, such as an entity-encoded `javascript:`, remain, and the preview sandbox of 138b §19.8 item 2 is what holds against them.
  - `body_may_leave` checks only text the daemon can extract: held text inside an image is not found.
  - A file changed during the read is tried again, never kept torn; a file changed and changed back between two reports is kept only as its last state.

### 9.9 Acceptance criteria

- **AC-10:** a host session writes `deck.pdf` in its project folder. One version is kept, whose `body` hashes to `artifact.json`'s `sha256`. No card is raised.
- **AC-11:** the same bytes reported by the hook and by the sweep keep one version and write two `artifact.captured` lines, the second with `deduplicated: true`. Changed bytes make `v2`, and `v1`'s files are byte for byte unchanged. Bytes equal to `v1` after `v2` make `v3`, which names `v1`'s body, with no second copy.
- **AC-12:** none of the following is captured:
  - a `.md`, a `.rs`, a `.sh`, a scripted `.html`;
  - an SVG with `<svg/onclick=…>`, a `.docm` renamed `.docx`, an HTML file named `.pdf`, a PDF holding `/JavaScript`;
  - a file under `specs/`, a `.env`, a file under `node_modules/` or `.cache/` at any depth;
  - a link, a hard link to a file outside the folders, a FIFO (the daemon returns within its budget and is not blocked), a path outside the two folders.
  A path swapped for a link before the daemon opens it is refused. One swapped after the open is kept as the bytes of the file first opened.
- **AC-13:** labels:
  - every host capture has the strictest label, with no Delphi-recorded input and with one `internal` input read through Delphi's tools; `label_reason` lists `inputs_unknown`, and `internal` in the second case;
  - under the private-read mark, `label_reason` lists it;
  - a host report that removes a trait changes nothing;
  - `delphi handling clear` lowers one mark, writes `handling.cleared` and prints `label_reason` first;
  - after every mark is cleared, exporting an artifact that quotes 400 characters of a held source is still refused;
  - an item that is not a host artifact and has no rule is still readable and unlabelled (121 §3 item 5 still governs it).
- **AC-14:** with OD-5 answered yes:
  - an after-write capture whose turn matches a stored prompt writes one `PromptLog` entry, whose `artifact_hash` is the version's `sha256` and whose `task_id` names the session and the turn, and `PromptLog::verify` passes;
  - a prompt that carries a `ghp_` token is redacted in the spool and in the log;
  - a sweep capture in the same session, and a report whose turn matches no prompt, write no entry;
  - the spool is gone after the session ends.
  In every case, with no prompt the prompt log is unchanged and the audit log holds `artifact.captured`.
- **AC-15:** `app.outputs_list` returns a host artifact with its session tag.
  - For an artifact whose label holds more than `internal`, a key without the `private` grant gets no body, title, path, file name or preview: a byte check of the bridge's traffic for canaries placed in the body, the title and the file name. The same projection is tested as a function in `delphi-core` (HA1).
  - Exporting an artifact with the strictest label is refused.
  - An SVG fixture whose script would set a marker sets none in the preview.
  - The app socket refuses a peer of another user id (138a's test, reused).
- **AC-16:** a file over `max_file_mib` keeps a record with `body: too_large`.
  - Past `store_max_mib`, older unpinned bodies go first, then the oldest unpinned newest versions.
  - 100 distinct files, each over a fiftieth of the cap, leave the store under the cap.
  - A pin past `pinned_max_mib` is refused.
  - With only pinned bodies left and the store full, a new capture is recorded as `store_full`.
  - `max_versions` and `max_artifacts` hold.
- **AC-17:** Delphi's own agent file tools cannot read, write, truncate or delete anything under `local/artifacts/`. A process with the operator's reach can (§9.8); that is not tested as a boundary.
- **AC-18:** the sweep:
  - a `deck.pdf` written with no after-write hook is captured at session end;
  - a file unpacked with an `mtime` before the session start and a `ctime` after it is captured;
  - an unmodified tracked file rewritten by a checkout is not;
  - past 2,000 files the sweep stops and counts what it skipped.
- **AC-19:** the after-write hook exits 0 within its budget, prints nothing, writes only path, turn and time, and is silent when `[mcp] session_hooks` is off. A reported path outside the two folders is ignored and logged.

### 9.10 Open decisions

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Files the host writes outside its project and handover folders (the Desktop, for example) | Not captured. The session brief tells hosts to save deliverables in the handover folder. |
| OD-2 | The store's caps and eviction | 2 GiB store, 1 GiB pinned, older versions first, then the newest unpinned, records kept; `store_full` when only pins are left. "Always stored" then holds for the record, not always for the body, as with `too_large`. The prompt log's retention stays open (§8 OD-1). |
| OD-3 | An off switch? | No: the operator's words say "always". If wanted, it is a ratified Red-tier `[artifacts] host_capture` key that no agent can set (t_0005 P2-9). |
| OD-4 | Hook and sweep, or hook only? | Both (§9.2 item 2). The sweep covers hosts with no after-write hook. |
| OD-5 | May the `prompt` hook keep the session's operator prompts, redacted, until the session ends (amends 105 §4 item 4)? | Yes. Without it no host artifact gets a prompt-log entry, "Made for" shows the session only, and AC-14's first part cannot be met; a no strikes it. |
| OD-6 | `delphi artifacts purge <id>`: the operator at a terminal removes every body and record of one artifact and leaves an `artifact.purged` tombstone (id, date, count of versions, no path) in the audit log? | Yes. It removes a copy after the fact and does not stop capture, but it undoes "stored", so it is the operator's call (t_0005 P2-9). |
| OD-7 | Does every host artifact start Private (t_0005 P0-1)? | Yes. A label from Delphi-recorded reads alone is unsound, since Delphi does not see a host's own reads. A key without the `private` grant then sees Private cards until the operator clears labels; terminal pairing offers that grant with yes as the default (138b §3). |

### 9.11 Slices

| Slice | Content | Criteria | Hours | Depends on |
| :-- | :-- | :-- | --: | :-- |
| HA0 | this amendment, the cross-family `red-team` read, the operator's answers | (the text) | 1 | none |
| HA1 | the store (`artifact_store.rs`, new, in `delphi-core`): random ids, versions and dedup, the caps and eviction, the pin, the label and `label_reason`, the projection for keys without `private`, the `PromptLog` link, `artifact.captured` | AC-11, AC-13, AC-14 (log side), AC-16, AC-17 | 4-5 | HA0 |
| HA2 | intake: the `after-write` hook event and the plugin's hooks file; the prompt spool (only with OD-5 yes); the sweep's triggers and filters; the read through `pathguard::resolve_nofollow`; the type check; `has_event_handler` matching after `/`, a quote or any whitespace (070 AC-8); the never-captured list | AC-10, AC-12, AC-14 (matching), AC-18, AC-19 | 5-7 | HA1 |
| HA3 | the read side: host artifacts in `app.outputs_list` under §9.4 item 5; `delphi artifacts` | AC-15 | 1-2 | HA1; 138b V4 for the screen |
| | **Total** | | **10-14 + 1** | |

No slice adds an app method or changes `app_grants.toml`. HA2 changes the generated hooks file of 105 §6, which is not a gate path. HA3 needs `app.outputs_list` to exist: if V4 has not merged, HA3 waits for it or lands inside V4's pull request.
