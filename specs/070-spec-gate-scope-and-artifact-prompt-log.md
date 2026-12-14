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
Revised again after the confirming read t_0007 (2026-12-14): scope cut to five file types, a session-end sweep and no prompt-log entries.

**Amends:** §3 item 7 (§9.5 item 2); `specs/142` §2.2 items 1 and 7 and §2.4 (§9.2 item 3, §9.3 item 5, §9.8); `specs/138b` §19.7 item 2 and §19.8 items 1 and 3 (§9.4 item 5, §9.6); `specs/121` §3 item 5 and `specs/141` §2.1 item 3, for host artifacts only (§9.4). It reads `specs/105` §5's session-end marker and does not change spec 105.

### 9.1 Decision

When a host session (Claude Code, Copilot, agy or Codex, working with Delphi's plugin) ends, the daemon sweeps the folders that session wrote in and keeps a local copy of each new or changed file of the five types of §9.2 item 6. Nobody is asked and no card is raised. Capture is always on (OD-3). Each capture is logged in the daemon audit log. Each copy carries a privacy label: Private when the daemon cannot show everything the session read, which for a host session it never can (§9.4 item 2).

### 9.2 Scope

1. **In scope:** the files of the five types in the session's project folder (the registered project, `specs/058`, whose root holds the marker's `cwd`) and its handover folder (142 §2.2 item 1).
2. **When.** The trigger is the marker 105 §5 writes at session end, `local/host-sessions/<tool>-<id>.json`. The daemon reads only markers whose name matches 105 A3's id pattern (`[A-Za-z0-9_-]{1,64}`), at start and once a minute, and sweeps once for each new `ended_ms`. Nothing in the marker is taken as a path: `cwd` only selects a registered project, and the handover folder is the one the daemon named for the session. A `cwd` under no registered project sweeps the handover folder only.
3. **The sweep.**
   - The handover folder goes first, then the project folder.
   - Each folder has a watermark, the start of its last sweep. Files whose `ctime` is at or after the watermark minus 2 s are taken, so a file unpacked with an old `mtime` is seen, and a coarse clock misses nothing; a file seen twice is skipped by §9.3 item 3.
   - Files are filtered by type (§9.2 item 6) and by exclusion (§9.2 item 4) before they are counted. At most 500 are taken a folder a sweep; the rest are counted, shown by `delphi doctor`, and the watermark is not moved past them.
   - Before opening, the daemon checks the entry with `fstatat` and no follow, and skips a placeholder whose data is not on this machine (macOS `SF_DATALESS`), so no download is started.
4. **Exclusions apply to every component** of the path below its folder: a component that starts with `.`, or is `target`, `node_modules`, `local`, `venv`, `vendor` or `__pycache__`.
5. **The daemon reads the file itself**, with `pathguard::resolve_nofollow` (`crates/delphi-core/src/pathguard.rs`), shared and not copied. The folder root is opened with `O_DIRECTORY | O_NOFOLLOW`; a root that is a link is not swept. Each component is opened with `O_NOFOLLOW`, and the file with `O_NONBLOCK`; `fstat` requires a regular file with one link. It reads from that descriptor only, at most `max_file_mib` + 1 bytes (`Resolved::read`). If size or `mtime` differ between `fstat` before and after the read, the version is recorded `body: unstable` with no copy, and the folder's watermark is not moved past it, so the next sweep tries again.
6. **The five types.** `classify(path, Some(bytes))` (`artifact.rs:69`) must give `Artifact`, and the bytes must pass the check of the type's row. Any other type is not captured by this amendment (OD-8).

| Extension | `media_type` | The bytes must |
| :-- | :-- | :-- |
| `png` | `image/png` | begin with the 8-byte PNG signature, then `IHDR` at offset 12 |
| `jpg`, `jpeg` | `image/jpeg` | begin with `FF D8 FF` |
| `gif` | `image/gif` | begin with `GIF87a` or `GIF89a` |
| `webp` | `image/webp` | have `RIFF` at offset 0 and `WEBP` at offset 8 |
| `pdf` | `application/pdf` | begin with `%PDF-1.` or `%PDF-2.`, and hold none of: `/ObjStm`, `/Encrypt`, a name with `#` in it, `/JavaScript`, `/JS`, `/Launch`, `/EmbeddedFile`, `/EmbeddedFiles`, `/XFA`, `/RichMedia`, `/OpenAction`, `/AA`, `/GoToR`, `/GoToE`, `/SubmitForm`, `/ImportData` |

   With no object streams and no escaped names, every dictionary of a PDF is plain bytes, so this check is a byte scan, not a parser. A file that fails it is recorded with `body: refused` and the row it failed, with no copy. `media_type` comes from the row, never from the host.
7. **Files a daemon task writes are out of scope.** `app.outputs_list` already lists them (138b §19.8 item 1).

### 9.3 Where it is kept

1. `<workspace>/local/artifacts/<artifact-id>/`, in the daemon-only `local/` area of §3 item 3: outside git and agent worktrees, folders 0700 and files 0600, left out of exports by default. `<artifact-id>` is random, given at the first capture. The store keeps its own map from project and relative path to id. The id says nothing of the path.
2. Each version, `v<n>/`, holds:
   - `body`: the bytes as read;
   - `artifact.json`: `sha256`, `bytes`, `media_type`, `path`, `op` (`create` for the first version, else `edit`), `captured_by` (`host:<tool>`), `session`, `label` and `label_reason` (§9.4), `captured_at`.
3. **Written once, each with its own copy.** A version's files are never edited (142 §2.1 item 2). Bytes equal to the newest version write no version. Any other bytes make a new version with its own full copy; no version refers to another's.
4. **Bounds.**
   - `[artifacts] max_versions` (default 100) a artifact: past it, the oldest version's folder is removed.
   - `[artifacts] max_artifacts` (default 20,000): past it, the unpinned artifact with the oldest last capture is removed whole.
   - `[artifacts] max_pinned` (default 200, below `max_artifacts`): a pin past it is refused.
   - Each removal writes `artifact.removed` (id, versions, reason; no path) to the daemon audit log.
5. **Size.**
   - A file over `[artifacts] max_file_mib` (default 64) is recorded with `body: too_large` and no copy.
   - The store is capped at `[artifacts] store_max_mib` (default 2048). Past the cap, the oldest unpinned copies that are not the newest version go first, then the oldest unpinned newest versions. Their records stay, marked `evicted` with the date.
   - Pinned copies are capped at `[artifacts] pinned_max_mib` (default 1024). The daemon refuses a config where `pinned_max_mib + max_file_mib` exceeds `store_max_mib`, so eviction can always make room.
   - Captures do not count against 142's handover limits (§2.2 item 7) or its text cache (§2.4).

### 9.4 The privacy label

1. The label is a `specs/141` label, the set of 141 §2.1 item 1's marks. The app shows the strictest label as **Private**. In code it is no new mark and no flag, so the word does not collide with 121's `personal` trait (121 §2 item 5) or 138b's `private` grant.
2. **Private when unknown, and a host session's reads are never fully known.** Delphi records only what a session read through Delphi's tools. A host also reads through its own shell, editor and other servers, with the operator's reach (`specs/137` §2, GOVERNANCE §5.13). So every host artifact starts with the label 141 §2.1 item 4 gives material that is not known: every mark (OD-7). For host artifacts this replaces 121 §3 item 5.
3. **What the daemon did see** is kept as `label_reason`, mark by mark: `inputs_unknown`, and for each mark also any input the session read through Delphi's tools that carries it (141's max-label inheritance), the private-read mark (`specs/103`), and traits the host added (121 §3 item 4). `delphi artifacts show` prints it.
4. **Only the operator lowers it.** `delphi handling clear <artifact-id> <mark>` (121 §3 item 3), at a terminal or the console, clears the one mark named and writes `handling.cleared`. It prints `label_reason` first. On a host artifact, `library_private` and `text_held` are cleared only when `label_reason` gives `inputs_unknown` alone for them; otherwise the command refuses and names the source, where the operator clears it (141 §2.1 item 3). A host or an agent can add a trait and never remove one. Clearing does not lift the held-source check: `body_may_leave` finds held text by its block index whatever an output's records say (142 §2.5 item 4).
5. **The app.**
   - "On this machine" means the app socket, which takes only local processes of the operator's own user id (138a §3). No relay, remote or other-scope path reaches `app.outputs_list` or returns any part of a host artifact. An unattended seat cannot reach the socket (138a §3, 137 §4.3); a host agent can, within 137 §2's parity.
   - The body, title, path, file name and preview of a host artifact whose label holds any mark but `internal` go only to a key that holds the `private` grant (138b §3). Any other key sees its id, type, date and session tag, marked "Private".
   - In History (138b §19.7 item 2), such an artifact's milestone under `read` carries its kind and time only, never its title or file name.
   - Previews are drawn as images (138b §19.8 item 2), a PDF as a picture of its first page. The body carries the daemon's `media_type`.
   - Export, copy and print go through 141's sinks (`may_leave` with the label) and through `body_may_leave` over the text the daemon can extract (142 §2.5 item 4 (f) and (h)). Under the strictest label, export is refused until the operator clears it.
6. A copy is put into no index and no prompt by this amendment, and never feeds lessons, heuristics or skills (§3 item 6, `[H-004]`).

### 9.5 The audit log, and no prompt-log entry

1. **The class is `classify`'s.** §9.2 item 6 only narrows what is captured.
2. **No prompt-log entry.** The daemon has no reliable tie from a host's file to the operator prompt that caused it (105 §4 item 4 stores no prompt; a sweep sees files, not turns). So a host capture never writes a `PromptLog` entry, and no prompt is made up or reconstructed. §3 item 7 now reads: "does not capture edits made outside Delphi; files a host session with Delphi's plugin writes are kept by §9, with no prompt-log entry".
3. **Logged, always.** Every capture, refusal and skip writes `artifact.captured` to the daemon audit log: the session, the artifact id, the version, the hash and the outcome (`kept`, `same_as_newest`, `too_large`, `refused`, `unstable`). The path is not in the line.
4. **"Made for"** (138b §19.8 item 3) links a host artifact to the session's moment in History, and shows no prompt. Prompts in that moment stay under `private` (138b §19.7 item 3).

### 9.6 What Work Output reads

1. `app.outputs_list` (138b §19.8 item 1, under `read`) also returns the kept host artifacts: the newest version of each, newest first, with the session tag (§19.8 item 5) and the label, under §9.4 item 5. No new app method is added.
2. Previews follow §9.4 item 5. The daemon makes none.
3. `delphi artifacts list | show <id> | pin <id> | unpin <id>` at the terminal; `purge <id>` only if OD-6 is answered yes.

### 9.7 Never captured

- Any type but the five of §9.2 item 6, including HTML, SVG, office documents and decks, audio, video and text (OD-8).
- A file that fails its row's check, such as a PDF with object streams.
- Governed paths (§2.1 item 1) and paths with an excluded component (§9.2 item 4).
- A link, a file with more than one link, anything not a regular file, a placeholder whose data is not on this machine, a path outside the two folders.
- Anything not written to disk. The daemon fetches nothing to capture an artifact.

### 9.8 Authority and limits

- **Widens what is kept, and nothing else.** The marker only says a session ended. The daemon chooses the folders, reads the files under its own rules, decides the class and the label, and writes the store, and no agent with only Delphi's tools can read or write it (`local/` is never readable, `pathguard.rs:116`). The sweep follows no link and refuses hard links. Nothing lowers a label but the operator. As §3 item 4 notes (`specs/137` §2 slice W), a process with the operator's own reach can edit `local/`.
- **Known limits.**
  - Only five types are kept. Decks and documents are not, until a later amendment (OD-8). Many generated PDFs use object streams and are refused, with a record.
  - A host whose plugin has no 105 session-end hook writes no marker, and its handover folder is never swept; its project folder is swept only when another session there ends (OD-4).
  - A file is tagged with the session whose end swept it. Two sessions in one project folder at once, or the operator's own edits, may be tagged to the wrong session.
  - Unmodified tracked files rewritten by a git checkout are kept like any changed file, inside the caps.
  - No host artifact has a prompt beside it (OD-5).
  - Every host artifact starts Private until the operator clears it.
  - `body_may_leave` checks only text the daemon can extract: held text inside an image is not found.

### 9.9 Acceptance criteria

- **AC-10:** a host session writes `deck.pdf` (no object streams, no action names) in its project folder and ends. One version is kept, whose `body` hashes to `artifact.json`'s `sha256`. No card is raised.
- **AC-11:** the same bytes swept twice keep one version, and the second sweep writes `artifact.captured` with `same_as_newest`. Changed bytes make `v2`, and `v1`'s files are byte for byte unchanged. Bytes equal to `v1` after `v2` make `v3` with its own copy; evicting `v1`'s copy leaves `v3` whole, and removing `v1` under `max_versions` leaves `v3` whole.
- **AC-12:** none of the following is captured:
  - a `.md`, a `.rs`, a `.sh`, an `.html`, an `.svg`, a `.docx`, a `.pptx`, an `.mp4`;
  - an HTML file named `.pdf`, a ZIP named `.png`, a WAV named `.webp`;
  - a PDF holding `/JavaScript`, one holding `/J#61vaScript`, one with `/ObjStm`, one with `/Encrypt`;
  - a file under `specs/`, a `.env`, a file under `node_modules/`, `.cache/` or `venv/` at any depth;
  - a link, a hard link to a file outside the folders, a FIFO (the daemon is not blocked), a project root that is a link.
  A refused PDF has a record saying which rule it failed. A path swapped for a link before the open is refused; one swapped after it is kept as the bytes first opened.
- **AC-13:** labels:
  - every host capture has the strictest label, whether or not the session read anything through Delphi's tools; `label_reason` lists `inputs_unknown`, and also `internal` after one `internal` input;
  - under the private-read mark, `label_reason` lists it;
  - a host report that removes a trait changes nothing;
  - `delphi handling clear` clears exactly the mark named, writes `handling.cleared` and prints `label_reason` first;
  - clearing `library_private` is refused when `label_reason` names a Delphi-recorded source for it, and allowed when it gives `inputs_unknown` alone;
  - after every mark is cleared, exporting an artifact that quotes 400 characters of a held source is still refused;
  - an item that is not a host artifact and has no rule is still readable and unlabelled (121 §3 item 5 still governs it).
- **AC-14:** a host capture leaves the prompt log byte for byte unchanged and `PromptLog::verify` still passes; the audit log holds `artifact.captured` with no path.
- **AC-15:** `app.outputs_list` returns a host artifact with its session tag.
  - For an artifact whose label holds more than `internal`, a key without the `private` grant gets no body, title, path, file name or preview, from `app.outputs_list`, `app.history_timeline` or "Made for": a byte check of the bridge's traffic for canaries placed in the body, the title and the file name. The same projection is tested as a function in `delphi-core` (HA1).
  - Exporting an artifact with the strictest label is refused.
  - The app socket refuses a peer of another user id (138a's test, reused).
- **AC-16:** a file over `max_file_mib` keeps a record with `body: too_large`. Past `store_max_mib`, older unpinned copies go first, then the oldest unpinned newest versions. 100 distinct files, each over a fiftieth of the cap, leave the store under the cap. A pin past `pinned_max_mib` or `max_pinned` is refused. A config with `pinned_max_mib + max_file_mib > store_max_mib` is refused. `max_versions` and `max_artifacts` hold, with `artifact.removed` lines.
- **AC-17:** Delphi's own agent file tools cannot read, write, truncate or delete anything under `local/artifacts/`. A process with the operator's reach can (§9.8); that is not tested as a boundary.
- **AC-18:** the sweep:
  - a `chart.png` made by a shell command is captured when the session ends;
  - a file unpacked with an `mtime` before the watermark and a `ctime` after it is captured;
  - the handover folder is swept before the project folder;
  - with 600 matching files, 500 are taken, 100 are counted in `delphi doctor`, and the next sweep takes them;
  - a file that changes during the read is recorded `unstable` and kept by the next sweep;
  - a placeholder whose data is not on this machine is skipped without starting a download.
- **AC-19:** a marker whose name fails 105 A3's pattern starts no sweep; a marker whose `cwd` is under no registered project sweeps the handover folder only; nothing in a marker is opened as a path.

### 9.10 Open decisions

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Files the host writes outside its project and handover folders (the Desktop, for example) | Not captured. The session brief tells hosts to save deliverables in the handover folder. |
| OD-2 | The store's caps and eviction | 2 GiB store, 1 GiB and 200 artifacts pinned, older versions first, then the newest unpinned, records kept. The config rule makes room always, so every capture within `max_file_mib` is stored, at least until later eviction. The prompt log's retention stays open (§8 OD-1). |
| OD-3 | An off switch? | No: the operator's words say "always". If wanted, it is a ratified Red-tier `[artifacts] host_capture` key that no agent can set (t_0005 P2-9). |
| OD-4 | How the daemon learns of host files | The session-end sweep only, triggered by 105's marker. A per-write hook and a trigger for hosts without 105's hooks are later amendments, each needing its hook's input verified live first (t_0007 P1-4). |
| OD-5 | Should host artifacts be tied to the operator's prompt? | Not in this amendment: no host capture writes a prompt-log entry, and "Made for" shows the session only. A later amendment may add it once a host's per-write input is shown to carry the turn id and 105 §4 item 4 is changed by the operator. |
| OD-6 | `delphi artifacts purge <id>`: the operator at a terminal removes every copy and record of one artifact and leaves an `artifact.purged` tombstone (id, date, count of versions, no path) in the audit log? | Yes. It removes a copy after the fact and does not stop capture, but it undoes "stored", so it is the operator's call (t_0005 P2-9). |
| OD-7 | Does every host artifact start Private (t_0005 P0-1)? | Yes. A label from Delphi-recorded reads alone is unsound. A key without the `private` grant sees Private cards until the operator clears labels; terminal pairing offers that grant with yes as the default (138b §3). |
| OD-8 | Which types come next (decks, documents, SVG, HTML, audio, video), and PDFs with object streams? | A later amendment, after §8's deferred active-content stripping and real type checks exist. Until then those files are not kept, and refused PDFs are recorded. |

### 9.11 Slices

| Slice | Content | Criteria | Hours | Depends on |
| :-- | :-- | :-- | --: | :-- |
| HA0 | this amendment, the cross-family `red-team` read, the operator's answers | (the text) | 1 | none |
| HA1 | the store (`artifact_store.rs`, new, in `delphi-core`): random ids, versions with their own copies, caps and eviction, pins, the label and `label_reason`, `handling clear` on host artifacts, the projection for keys without `private`, `artifact.captured` and `artifact.removed` | AC-11, AC-13, AC-14, AC-16, AC-17 | 3-4 | HA0 |
| HA2 | the sweep: marker trigger, watermarks, order, type filter and the five rows, exclusions, the placeholder skip, the root opened with no follow, the read through `pathguard::resolve_nofollow` | AC-10, AC-12, AC-18, AC-19 | 3-4 | HA1 |
| HA3 | the read side: host artifacts in `app.outputs_list` and the History milestone under §9.4 item 5; `delphi artifacts` | AC-15 | 1-2 | HA1; 138b V4 for the screen |
| | **Total** | | **7-10 + 1** | |

No slice adds an app method, changes `app_grants.toml`, or changes spec 105 or its hooks file. HA3 needs `app.outputs_list` to exist: if V4 has not merged, HA3 waits for it or lands inside V4's pull request.
