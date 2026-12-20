---
id: spec-070-spec-gate-scope-and-artifact-prompt-log
title: "070: Scope of No Spec, No Build, and the Artifact Prompt Log"
author: architect
timestamp: 2026-11-02T23:58:00Z
status: approved   # by the operator, 2026-11-03 ("approve it and build"); Council t_0001 unanimous approve-with-amendments, applied below; GOVERNANCE §1.3 ratified by the operator 2026-11-03
approved_by: "operator (2026-11-03); amendment 070-A1 (§9): operator (2026-12-14, PR #1220); amendment 070-A3 (§10): operator (2026-12-18, PR #1307, at 93abe57f6f2a, \"Approve now, residual stated (Recommended)\")"
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec, governance, no-spec-no-build, artifacts, prompt-log, audit]
---

# Spec 070: Scope of No Spec, No Build, and the Artifact Prompt Log

> **Amendment 070-A3 (approved 2026-12-18 by the operator, §10):** No Spec, No Build stays for Delphi's repository and Delphi-dispatched builds, and becomes opt-in for outside projects in a host session; proposes the GOVERNANCE §1.3 text.

> **Status: approved (operator, 2026-11-03).** Operator direction (2026-11-02): *No Spec, No Build* is kept in full for software and is credited for the quality of Delphi; it is not meant to gate documents, decks, images or media. Those get a prompt log instead. Everything else the system writes within its permissions stays allowed.
> **Amendment 070-A1, §9 (approved 2026-12-14, PR #1220):** host artifact capture: artifacts that host sessions write are recorded and copied locally without asking, with their privacy label (private when unknown). §9 governs where it differs from sections 1 to 8.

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

**Status: approved** by the operator on 2026-12-14 (PR #1220), in their words: "approve 1225, 1222, and 1220. merge 1225, 1222, and 1220." Recorded by the orchestrator in the host session that holds the operator's turn (135 §20.3). Open decisions stand at their recommendations; the operator gave no other answer. Its cross-family read was attempted and did not run (a socket error, then the agy idle clock; fix in PR #1234), so the approval stands on the operator's words. Spec 070 itself stays approved. Source: `missions/2026-12-03-app-control-plane-138a/next-app-work.md` §3 item 3: "Artifacts that host sessions make are always logged and stored locally without asking, keeping their privacy label (private when unknown). V4 needs it." V4 is the Work Output screen, `specs/138b` §19.8. Under `specs/153` it needs a cross-family `red-team` read before approval.
Revised after the cross-family red-team read t_0005 (2026-12-14).
Revised again after the confirming read t_0007 (2026-12-14): scope cut to five file types, a session-end sweep and no prompt-log entries.
Split into two parts on the operator's decision of 2026-12-14, as relayed by the orchestrator: "i'd like to keep the full scope in this workstream though we can split it to allow a faster build landing the descoped items and a later build finishing". **Part A** (§9.1 to §9.11) is the faster build. **Part B** (§9.12 to §9.19) completes the full scope.

**One approval for both parts.** `specs/153` §3.1 binds a review to the hash of the whole file, so the cross-family read that approval needs reads both parts. HA slices start on approval. HB slices start only once that read, or a delta read after it, has no open P0 against Part B; HB5's prompt link also waits for its live probe (§9.16 item 1). If the read finds a P0 in Part B only, OD-9 applies.

**Amends (Part A):** §3 item 7 (§9.5 item 2); `specs/142` §2.2 items 1 and 7 and §2.4 (§9.2 item 3, §9.3 item 5, §9.8); `specs/138b` §19.7 item 2 and §19.8 items 1 and 3 (§9.4 item 5, §9.6); `specs/121` §3 item 5 and `specs/141` §2.1 item 3, for host artifacts only (§9.4). Part A reads `specs/105` §5's session-end marker and does not change spec 105.
**Amends (Part B):** `specs/105` §2 and §6 (a fourth hook event, §9.13), §4 item 4 for hosts whose probe passed (§9.16), and §5 (a marker written at the MCP server's exit, §9.13 item 5); `specs/138b` §19.8 item 2 (previews of the further types, §9.17); §3 item 7 as §9.16 item 6 reads it.

### Part A: five types, a session-end sweep, no prompt-log entry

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
6. **The five types.** `classify(path, Some(bytes))` (`artifact.rs:69`) must give `Artifact`, and the bytes must pass the check of the type's row. Part A captures no other type; Part B adds them (§9.15).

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
   - `[artifacts] max_versions` (default 100) an artifact: past it, the oldest version's folder is removed.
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
   - Previews are drawn as images (138b §19.8 item 2), a PDF as a picture of its first page. The body carries the daemon's `media_type`. Part B's types are previewed by §9.17.
   - Export, copy and print go through 141's sinks (`may_leave` with the label) and through `body_may_leave` over the text the daemon can extract (142 §2.5 item 4 (f) and (h)). Under the strictest label, export is refused until the operator clears it.
6. A copy is put into no index and no prompt by this amendment, and never feeds lessons, heuristics or skills (§3 item 6, `[H-004]`).

### 9.5 The audit log, and no prompt-log entry in Part A

1. **The class is `classify`'s.** §9.2 item 6 and §9.15 only narrow what is captured.
2. **No prompt-log entry in Part A.** A sweep sees files, not turns, and 105 §4 item 4 stores no prompt. So a Part A capture never writes a `PromptLog` entry, and no prompt is made up or reconstructed. §3 item 7 now reads: "does not capture edits made outside Delphi; files a host session with Delphi's plugin writes are kept by §9, with no prompt-log entry". Part B changes this only as §9.16 item 6 says.
3. **Logged, always.** Every capture, refusal and skip writes `artifact.captured` to the daemon audit log: the session, the artifact id, the version, the hash, the source (`sweep`, or `after_write` in Part B) and the outcome (`kept`, `same_as_newest`, `too_large`, `refused`, `unstable`). The path is not in the line.
4. **"Made for"** (138b §19.8 item 3) links a host artifact to the session's moment in History, and shows no prompt. Prompts in that moment stay under `private` (138b §19.7 item 3). Part B links to the prompt's moment where §9.16 ties one.

### 9.6 What Work Output reads

1. `app.outputs_list` (138b §19.8 item 1, under `read`) also returns the kept host artifacts: the newest version of each, newest first, with the session tag (§19.8 item 5) and the label, under §9.4 item 5. No new app method is added.
2. Previews follow §9.4 item 5 and, for Part B's types, §9.17. The daemon makes none.
3. `delphi artifacts list | show <id> | pin <id> | unpin <id>` at the terminal; `purge <id>` only if OD-6 is answered yes.

### 9.7 Never captured

- Until HB3 and HB4 merge: any type but the five of §9.2 item 6, and a file that fails its row's check, such as a PDF with object streams. After them: any type outside §9.15's table, and a file that fails its row.
- Governed paths (§2.1 item 1) and paths with an excluded component (§9.2 item 4).
- A link, a file with more than one link, anything not a regular file, a placeholder whose data is not on this machine, a path outside the two folders.
- Anything not written to disk. The daemon fetches nothing to capture an artifact.

### 9.8 Authority and limits

- **Widens what is kept, and nothing else.** The marker only says a session ended; Part B's write report only names a path and a turn. The daemon chooses the folders, reads the files under its own rules, decides the class and the label, and writes the store, and no agent with only Delphi's tools can read or write it (`local/` is never readable, `pathguard.rs:116`). Capture follows no link and refuses hard links. Nothing lowers a label but the operator. As §3 item 4 notes (`specs/137` §2 slice W), a process with the operator's own reach can edit `local/`.
- **Known limits of Part A, until Part B.**
  - Only five types are kept, and many generated PDFs use object streams and are refused, with a record (HB3, HB4).
  - A host whose plugin has no 105 session-end hook writes no marker, and its handover folder is never swept; its project folder is swept only when another session there ends (HB2).
  - No host artifact has a prompt beside it (HB5).
- **Limits that stay.**
  - A file is tagged with the session whose end, or whose write report, brought it in. Two sessions in one project folder at once, or the operator's own edits, may be tagged to the wrong session.
  - Unmodified tracked files rewritten by a git checkout are kept like any changed file, inside the caps.
  - Every host artifact starts Private until the operator clears it.
  - `body_may_leave` checks only text the daemon can extract: held text inside an image is not found.
  - A plugin server killed without exiting writes no marker (§9.13 item 5).

### 9.9 Acceptance criteria (Part A)

- **AC-10:** a host session writes `deck.pdf` (no object streams, no action names) in its project folder and ends. One version is kept, whose `body` hashes to `artifact.json`'s `sha256`. No card is raised.
- **AC-11:** the same bytes swept twice keep one version, and the second sweep writes `artifact.captured` with `same_as_newest`. Changed bytes make `v2`, and `v1`'s files are byte for byte unchanged. Bytes equal to `v1` after `v2` make `v3` with its own copy; evicting `v1`'s copy leaves `v3` whole, and removing `v1` under `max_versions` leaves `v3` whole.
- **AC-12:** until HB3 and HB4 merge, none of the following is captured:
  - a `.md`, a `.rs`, a `.sh`, an `.html`, an `.svg`, a `.docx`, a `.pptx`, an `.mp4`;
  - an HTML file named `.pdf`, a ZIP named `.png`, a WAV named `.webp`;
  - a PDF holding `/JavaScript`, one holding `/J#61vaScript`, one with `/ObjStm`, one with `/Encrypt`;
  - a file under `specs/`, a `.env`, a file under `node_modules/`, `.cache/` or `venv/` at any depth;
  - a link, a hard link to a file outside the folders, a FIFO (the daemon is not blocked), a project root that is a link.
  A refused PDF has a record saying which rule it failed. A path swapped for a link before the open is refused; one swapped after it is kept as the bytes first opened. After HB3 and HB4, the third-to-fifth bullets hold for ever, and AC-24 replaces the first three.
- **AC-13:** labels:
  - every host capture has the strictest label, whether or not the session read anything through Delphi's tools; `label_reason` lists `inputs_unknown`, and also `internal` after one `internal` input;
  - under the private-read mark, `label_reason` lists it;
  - a host report that removes a trait changes nothing;
  - `delphi handling clear` clears exactly the mark named, writes `handling.cleared` and prints `label_reason` first;
  - clearing `library_private` is refused when `label_reason` names a Delphi-recorded source for it, and allowed when it gives `inputs_unknown` alone;
  - after every mark is cleared, exporting an artifact that quotes 400 characters of a held source is still refused;
  - an item that is not a host artifact and has no rule is still readable and unlabelled (121 §3 item 5 still governs it).
- **AC-14:** a sweep capture, and any capture until HB5 merges, leaves the prompt log byte for byte unchanged and `PromptLog::verify` still passes; the audit log holds `artifact.captured` with no path.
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
| OD-4 | Part B's reports: the after-write hook where a host has a per-write event, the sweep always, and a marker at the MCP server's exit for hosts with no session-end hook (§9.13)? | Yes. The sweep alone misses nothing written to disk but tags late and ties no turn; the hook gives the turn (§9.16) and the exit marker covers hosts without hooks. |
| OD-5 | For hosts whose live probe passed, may the `prompt` hook keep the session's operator prompts, redacted, until the session's sweep (amends 105 §4 item 4, §9.16)? | Yes. A host whose probe fails gets no prompt file and no link, and nothing is ever matched by time; its artifacts show the session only, as in Part A. |
| OD-6 | `delphi artifacts purge <id>`: the operator at a terminal removes every copy and record of one artifact and leaves an `artifact.purged` tombstone (id, date, count of versions, no path) in the audit log? | Yes. It removes a copy after the fact and does not stop capture, but it undoes "stored", so it is the operator's call (t_0005 P2-9). |
| OD-7 | Does every host artifact start Private (t_0005 P0-1)? | Yes. A label from Delphi-recorded reads alone is unsound. A key without the `private` grant sees Private cards until the operator clears labels; terminal pairing offers that grant with yes as the default (138b §3). |
| OD-8 | Part B's type rows (§9.15): every `classify` Artifact type with a structure check, Keynote checked by structure only, CSV and RTF never rendered? | Yes. A file that fails its row is refused with a record, never kept unchecked. Active-content stripping (§8) stays deferred: the rows refuse rather than strip. |
| OD-9 | If the read of the combined text finds a P0 in Part B only, move Part B to its own amendment (070-A2) so Part A can be approved at its own hash? | Yes. `specs/153` §3.1 binds a read to the whole file, so any fix in Part B would otherwise hold up Part A. |

### 9.11 Slices (Part A)

| Slice | Content | Criteria | Hours | Depends on |
| :-- | :-- | :-- | --: | :-- |
| HA0 | this amendment, the cross-family `red-team` read, the operator's answers | (the text) | 1 | none |
| HA1 | the store (`artifact_store.rs`, new, in `delphi-core`): random ids, versions with their own copies, caps and eviction, pins, the label and `label_reason`, `handling clear` on host artifacts, the projection for keys without `private`, `artifact.captured` and `artifact.removed` | AC-11, AC-13, AC-14, AC-16, AC-17 | 3-4 | HA0 |
| HA2 | the sweep: marker trigger, watermarks, order, type filter and the five rows, exclusions, the placeholder skip, the root opened with no follow, the read through `pathguard::resolve_nofollow` | AC-10, AC-12, AC-18, AC-19 | 3-4 | HA1 |
| HA3 | the read side: host artifacts in `app.outputs_list` and the History milestone under §9.4 item 5; `delphi artifacts` | AC-15 | 1-2 | HA1; 138b V4 for the screen |
| | **Part A total** | | **7-10 + 1** | |

No HA slice adds an app method, changes `app_grants.toml`, or changes spec 105 or its hooks file. HA3 needs `app.outputs_list` to exist: if V4 has not merged, HA3 waits for it or lands inside V4's pull request.

### Part B: the full scope

### 9.12 Decision

1. Part B completes the operator's decision that artifacts host sessions make are always logged and stored. It adds three things and changes nothing Part A built:
   - a report at each write, besides the sweep (§9.13, §9.14);
   - every type `classify` places in `Artifact`, each with a structure check (§9.15);
   - the operator's prompt beside an artifact, where the host's report ties the write to its turn (§9.16).
2. **Part A's store stays as it is.** Each version keeps its own copy and no version refers to another's (§9.3 item 3). Part A's read rule (§9.2 item 5), label (§9.4), caps (§9.3), audit log (§9.5 item 3) and app rules apply to every Part B capture unchanged.
3. **How it binds.** As the status line says: HB slices start only after the cross-family read has no open P0 against Part B, and each depends on the HA slices its table names. HB5's code starts only after its probe (§9.16 item 1).

### 9.13 The per-write report (HB1, HB2)

1. **A fourth event of `specs/105`:** `delphi mcp --hook after-write --host <id>`. For Claude Code it is `PostToolUse` on Write, Edit, MultiEdit and NotebookEdit. Another host has it only where its adapter names a per-write event (`specs/110`).
2. **What it takes from the hook input** (at most 256 KiB, 105 §2):
   - the session id, by 105 A3's pattern, or it writes nothing;
   - `cwd` and the written file's path. A relative path is joined to `cwd` as text, with no filesystem call; a path that is not then absolute, or holds `..` or NUL, is dropped;
   - the turn id, where the input carries one (§9.16).
   It writes nothing for an extension outside §9.2 item 6 and §9.15, so an edit to source code costs one string compare (t_0007 P1-3).
3. It appends one line `{path, turn?, ts}` to `<tool>-<id>.writes` by §9.14. It keeps 105 §2's rules: 150 ms, exit 0 always, prints nothing, silent when `[mcp] session_hooks` is off. The plugin's hooks file gains the event (105 §6).
4. **The daemon drains** each `.writes` file once a minute and at the session's sweep. It captures each path by §9.2 items 4 and 5 and §9.15, only inside the folders of §9.2 item 1; a path outside them is ignored and logged. The source is `after_write`. The sweep still runs at session end and keeps what the hook never saw, such as files a shell command made (t_0007 P1-4).
5. **Hosts with no session-end hook.** When the plugin's `delphi mcp` server exits, it writes a marker of 105 §5's shape with `reason: mcp_exit` and the session id the daemon named for it, unless a session-end marker for that session exists. This amends 105 §5. Part A's sweep then runs on it as on any marker. A server killed without exiting writes none (§9.8).

### 9.14 The spool files (HB1, HB5)

1. **Names.** `local/host-sessions/<tool>-<id>.writes` and `.prompts`. `<tool>` is validated to the host-ID charset (105 §3 item 5) and `<id>` by 105 A3. Nothing else from hook input names a file.
2. **Append.**
   - Open with `O_WRONLY | O_APPEND | O_CREAT | O_NOFOLLOW`, mode 0600, and take `flock(LOCK_EX)`.
   - Compare the descriptor's inode with the name's (`fstatat`, no follow). If they differ, the daemon has renamed the file: close and reopen once.
   - Check the cap, write one line, unlock.
   - Caps: `.writes` 256 KiB, a line at most 4 KiB; `.prompts` 64 entries and 512 KiB, a prompt at most 16 KiB. Past a cap the hook writes nothing, and `delphi doctor` reports the full spool.
3. **Drain.** The daemon takes the lock, renames the file to `<name>.drain-<n>`, unlocks, reads it and deletes it. A writer that opened the old name reopens by item 2. So no line is lost, and none lands in a file already read.
4. **Orphans.** Once an hour the daemon drains any `.writes` or `.drain-*` file whose `mtime` is over 24 hours old, and deletes any `.prompts` file over 24 hours old. A `.prompts` file is deleted at its session's sweep.

### 9.15 The further types (HB3, HB4)

1. **One row a type.** `classify` must give `Artifact`, the bytes must pass the row, and `media_type` comes from the row. A file that fails is recorded `body: refused` with the rule, and no copy.

| Extensions | The bytes must |
| :-- | :-- |
| `bmp` | begin with `BM` |
| `tiff` | begin with `II*\0` or `MM\0*` |
| `mp4`, `mov`, `m4a`, `heic`, `avif` | hold a first box of type `ftyp` at offset 4, of size 8 to 4,096, whose major brand at offset 8 is in the row's set: `mp4` {`isom`, `iso2`, `iso4`, `iso5`, `iso6`, `mp41`, `mp42`, `avc1`, `dash`}; `mov` {`qt  `}; `m4a` {`M4A `, `M4B `}; `heic` {`heic`, `heix`, `mif1`}; `avif` {`avif`, `avis`} |
| `wav` | have `RIFF` at offset 0 and `WAVE` at offset 8 |
| `mp3` | begin with `ID3` or an MPEG frame sync (`FF`, then a byte with its top three bits set) |
| `flac`, `ogg` | begin with `fLaC`, or `OggS` |
| `webm`, `mkv` | begin with `1A 45 DF A3` and hold a DocType element of `webm` or `matroska`, matching the extension, in the first 4 KiB |
| `csv`, `tsv` | be UTF-8 (a UTF-8 byte-order mark allowed) with no NUL |
| `rtf` | begin with `{\rtf1`, be ASCII, and hold none of `\object`, `\objdata`, `\objclass` or `\*\template`, and no `\fldinst` naming `INCLUDE` or `DDE` |
| `html`, `htm`, `svg` | be UTF-8 (a UTF-8 byte-order mark allowed; UTF-16 or UTF-32 marks, or NUL, refused) and pass `classify`'s scan with HB3's fix: `has_event_handler` (`artifact.rs:58-64`) matches `on<letters>=` after whitespace, `/` or a quote, which 070 AC-8 already requires |
| `docx`, `xlsx`, `pptx` | pass the ZIP rule (item 2) and hold `[Content_Types].xml`, whose main part has the macro-free content type of the extension. No part named `vbaProject.bin` and none under `activeX/`, `embeddings/`, `customUI/` or `externalLinks/`. No relationship in any `*.rels` part with `TargetMode="External"` of type `attachedTemplate`, `oleObject`, `frame`, `subDocument` or `externalLink`; external hyperlinks are allowed |
| `odt`, `ods`, `odp` | pass the ZIP rule, with a first entry `mimetype`, stored, whose value is exact for the extension, and no part under `Basic/`, `Scripts/` or `Object ` |
| `epub` | pass the ZIP rule, with a first entry `mimetype` of `application/epub+zip`, and every XHTML and SVG part passing the HTML and SVG row |
| `key` | pass the ZIP rule and hold `Index/Document.iwa` (a Keynote file holds no script) |
| `pdf` | pass Part A's row, or the lexer of item 3 |

2. **The ZIP rule.** It is bounded and written for this, without the `zip` crate; inflation uses a deflate crate that passes `cargo deny`. The daemon finds the end-of-central-directory record in the last 64 KiB + 22 bytes and refuses:
   - ZIP64, or more than 2,000 entries;
   - any byte before the first local header at offset 0, or after the end record's comment;
   - a name that is not UTF-8, or holds `..`, a leading `/`, `\` or NUL;
   - two names equal when case-folded;
   - a local header whose name or offset differs from its central entry.
   It inflates only the parts its row reads: each at most 1 MiB inflated, at a ratio of at most 100, and at most 64 MiB in all.
3. **The PDF lexer (HB4).** A PDF that fails Part A's row only for `/ObjStm` or a `#` name is read by a bounded lexer of tokens. It builds no object model.
   - Names are decoded (`#xx` to its byte) before they are compared with Part A's list.
   - Strings are skipped with balanced parentheses and escapes; hex strings and comments are skipped. A stream is skipped by its `/Length`, or else by `endstream`.
   - An object stream whose only filter is `FlateDecode` is inflated, at most 16 MiB each and at most four times the file's size and 256 MiB in all, and lexed the same way. Any other filter on an object stream is refused.
   - `/Encrypt` stays refused. Past 2 s, the file is refused.

### 9.16 The prompt link (HB5)

1. **The probe comes first.** Before HB5's code, a live run on each host records whether its per-write input and its prompt-hook input carry the same turn id (for Claude Code, `prompt_id` on `PostToolUse` and on `UserPromptSubmit`). The run is recorded in HB5's tracker entry and in a dated "Observed" line in this section. A host whose probe fails gets no `.prompts` file and no link: its after-write captures say `prompt_log: none`. Nothing is ever matched by time or by "the session's last prompt".
2. **105 §4 item 4, for hosts whose probe passed (OD-5).** The `prompt` hook appends `{prompt_id, ts, prompt}` to `.prompts` by §9.14, the prompt redacted by the existing scrubber before it is written. `prompt_id` must match `[A-Za-z0-9_-]{1,128}`. A prompt over 16 KiB is not stored, because the log holds prompts verbatim (§3 item 1). Nothing else of the prompt is stored or sent, and the hook still prints only what 105 §4 says.
3. **The match.** An after-write capture whose turn equals a stored `prompt_id` gets one `PromptLog` entry by §3:
   - the prompt (redacted again by `PromptLog::append`, `artifact.rs:171`);
   - `artifact` = the artifact id, never the path (t_0007 P1-2);
   - the op, and the version's `sha256` as `artifact_hash`;
   - `task_id` = `host:<tool>:<session>:<prompt_id>`.
   `artifact.json`'s `prompt_log` holds the entry's hash. A sweep capture, a report with no turn, a turn with no stored prompt, and bytes equal to the newest version get no entry.
4. **The app and History.** "Made for" links to the prompt's History moment. The prompt's text shows only under the `private` grant (138b §19.8 item 3). Under `read`, a Private artifact's "Made for" carries kind and time only. 102 §3.5's by-reference rule is unchanged.
5. **No other use.** The prompt file is read only for this match. It is put into no index, no prompt and no lesson.
6. With Part B, §3 item 7 reads: "does not capture edits made outside Delphi; files a host session with Delphi's plugin writes are kept by §9, with a prompt-log entry only where §9.16 ties the write to the operator's turn".

### 9.17 Previews of the further types (HB6)

The daemon makes no preview. Under §9.4 item 5's grant rule, the app draws:
- an SVG only as an image element, never as inline markup;
- HTML only in 138b §19.8 item 2's frame, with scripts, forms, navigation and network off (`default-src 'none'; img-src data:; style-src 'unsafe-inline'`). `classify`'s scan is a deny list; this frame is the boundary;
- documents, sheets, decks, books, RTF and CSV as their type and title, or, where the file holds a ready thumbnail (`docProps/thumbnail.jpeg`, `Thumbnails/thumbnail.png`, Keynote's `preview.jpg`), that image once it passes its own PNG or JPEG row;
- audio and video only on the operator's click, in the app's own player, from the daemon's bytes, never playing on their own.

### 9.18 Acceptance criteria (Part B)

- **AC-20:** the after-write report.
  - A Write of `deck.pdf` is captured within a minute, with source `after_write`.
  - A Write of `main.rs` writes no spool line.
  - A session id that fails 105 A3's pattern writes nothing.
  - A relative path is joined to `cwd`; a path with `..` is dropped.
  - The hook exits 0 within 150 ms and is silent when `session_hooks` is off.
- **AC-21:** the spool files.
  - 1,000 appends during a drain lose none, and none lands in a file already read.
  - Both caps hold, and `delphi doctor` reports a full spool.
  - A `.writes` file over 24 hours old is drained, and a `.prompts` file over 24 hours old is deleted, in the hourly pass.
  - An id with `/` or `..` never creates a file.
- **AC-22:** for a host with no session-end hook, the server's exit writes an `mcp_exit` marker and the sweep runs. A session with both markers is swept once.
- **AC-23:** one clean file of each row of §9.15 is captured with the row's `media_type`.
- **AC-24:** each of these is refused with its rule named:
  - a `.docm` renamed `.docx`;
  - a `.docx` with an external `attachedTemplate`;
  - an `.xlsx` with `externalLinks/`;
  - a ZIP with HTML before its first header;
  - a ZIP with two names equal when case-folded;
  - a ZIP64 file;
  - an entry inflating past ratio 100;
  - an `.odt` with `Basic/`;
  - an `.epub` with a scripted XHTML part;
  - a WAV named `.webm`;
  - UTF-16 HTML;
  - an SVG with `<svg/onclick=…>`;
  - an RTF with `\objdata`;
  - a PDF with `/J#61vaScript` inside an object stream;
  - a PDF whose object streams inflate past the cap;
  - a PDF with `/Encrypt`;
  - a PDF the lexer cannot finish in 2 s.
- **AC-25:** the prompt link.
  - The probe is recorded before HB5's code.
  - A matched capture writes one entry naming the artifact id and no path, and `PromptLog::verify` passes.
  - A `ghp_` token is redacted in the prompt file and in the log.
  - A sweep capture, and a turn with no stored prompt, write no entry.
  - A host whose probe failed never gets a `.prompts` file.
  - A prompt over 16 KiB is not stored.
- **AC-26:** AC-15's canary check holds for "Made for" and History with Part B's prompt links, for keys without `private`.
- **AC-27:** previews and carry-over.
  - An HTML fixture with a script and a remote image sets no marker and makes no request.
  - An SVG with script, drawn as an image, runs none.
  - A video does not start on its own.
  - AC-11, AC-13 and AC-16 pass again with a `.docx` and an `.mp4`.

### 9.19 Slices (Part B)

| Slice | Content | Criteria | Hours | Depends on |
| :-- | :-- | :-- | --: | :-- |
| HB0 | Part B's cross-family read (inside HA0's read of the whole text, or a delta read), and the operator's answers to OD-4, OD-5, OD-8 and OD-9 | (the text) | 1-2 | HA0 |
| HB1 | the `after-write` event and the plugin's hooks file; the spool rules for `.writes`; the drain into capture | AC-20, AC-21 | 4-5 | HA2, HB0 |
| HB2 | the marker at the MCP server's exit | AC-22 | 1-2 | HA2, HB0 |
| HB3 | the ZIP rule and every row of §9.15 but the lexer; the `has_event_handler` fix | AC-23, AC-24 (all but the PDF items) | 6-8 | HA2, HB0 |
| HB4 | the bounded PDF lexer | AC-24 (the PDF items) | 4-6 | HB3 |
| HB5 | the probe first; then the prompt file, the match, the `PromptLog` entry and "Made for" | AC-25, AC-26 | 3-5 | HA1, HB1 |
| HB6 | the previews of §9.17 | AC-27 | 2-3 | HA3, HB3 |
| | **Part B total** | | **21-30 + 1-2** | |

No HB slice adds an app method or changes `app_grants.toml`. HB1 and HB5 change the generated hooks file of 105 §6, which is not a gate path. HB5 ships for a host only if its probe passed.

## 10. Amendment 070-A3 (approved 2026-12-18): No Spec, No Build is opt-in for outside projects in a host session

**Status: approved.** `approved_by: operator (2026-12-18, PR #1307, at 93abe57f6f2a)  # on the operator's words, choosing "Approve now, residual stated (Recommended)"`, recorded by the orchestrator session that holds the operator's turn. The operator was asked whether to approve revision 5 with the residual below stated, or revise again, after red-team read t_0038 found a P0 in an unusual clone. Cross-family red-team reads (OpenAI family, via Copilot): t_0015, t_0029, t_0033, t_0035, t_0038, and the Copilot session's reads posted on PR #1307. Approval is not the activation of item 6: the section is in force only once item 4's text is ratified. It proposes a change to `GOVERNANCE.md` §1.3, a gate path: the operator ratifies that text and merges it at a terminal (as §7a did).

Revision 2 (2026-12-18) answers red-team read t_0015: the claim about Delphi-dispatched builds is corrected, the opt-in is read from the ratified `[access]` copy, and governed paths and review rules are kept explicitly.

Revision 3 (2026-12-18) answers red-team reads t_0029 and the Copilot session's read posted on PR #1307: Delphi's repository is gated by its identity, not its layout or content; project content only adds a note; resolution follows `specs/058` §3.2 and an unresolved scope keeps the rule; when the amendment takes effect, and what it supersedes, are stated; and host guidance is told apart from seats Delphi runs.

Revision 4 (2026-12-18) answers red-team read t_0033: Delphi's identity is checked on the work target's git repository before any ungated guidance, whatever the registry says, and a check that cannot run shows the rule; the activation boundary is read from the merge and the ratified `GOVERNANCE.md`, with the old rule kept when either is missing; a lost ratified copy is told apart from first use; and AC-7 is tested at the dispatch boundary or recorded as unmet.

Revision 5 (2026-12-18) answers red-team read t_0035: Delphi's identity is read from the root commits of every ref in the repository, not only the checked-out branch, so a Delphi worktree on an orphan branch is still gated.

**Authority.** The operator, 2026-12-18, verbatim: "in general, if delphi security is more rigid than the CLI tooling we're running in it risks losing the operator entirely and defeating the point of the system since the tools they work in can simply work around us. there's no point in lowering our capabilities if the security is theater only" / "and only ask if the tool would have been blocked i do not want additional operator hassle" / "apply all the findings so far".

**The parity test, applied.** No Spec, No Build has three settings, and they differ:
- **Delphi's own repository: real.** It is enforced by the repo's lint, the `Implements-Spec` trailer and the merge flow, and it is a process guarantee the operator relies on. Unchanged.
- **Builds Delphi dispatches or runs on its own seats and tokens: Delphi's to set, and unchanged by this amendment.** Today the rule reaches them through the builder's pack and the charter. The daemon's own check, "`status: approved` before `IsolatedBuild`", is not built: `context/invariant-enforcement.md` marks the DAG transition guard ❌. That guard belongs to `specs/003` §3.1 and is not part of this amendment. This amendment changes only the two host-facing strings below, which no dispatch path reads.
- **A host session on an outside project: theater with a cost.** There it is advice text and nothing enforces it: the brief's `RULE_LINE` (`crates/delphi-engine/src/host_hooks.rs:39`) and the `rule` string in `specs_status` (`crates/delphi-engine/src/mcp_project.rs:390`). Its only effect is that a Delphi-equipped agent refuses or detours where the plain CLI would not. §2 of this spec already says advice that leads to code "is gated at the build, not in chat".

**Change.**
1. **Spec-gated work.** Before any guidance that specs are optional, the work target (the session's `cwd` for the brief; the root `specs_status` is given) is checked for Delphi's identity, apart from the registry (the first bullet below). Then the project is resolved by `specs/058` §3.2 from that target: the most specific registered root that contains it. The work is spec-gated when any of these holds:
   - **Delphi's own repository, by the target's git repository, whatever the registry says.** From the target, Delphi finds its git repository root with `git rev-parse --show-toplevel` semantics. A linked worktree resolves through its common git directory to the same history. Delphi then reads the root commits (`git rev-list --max-parents=0 --all`: the roots of every branch, tag and remote ref, not only `HEAD`, so an orphan branch checked out in a linked worktree does not hide the repository). If any equals `DELPHI_REPO_ROOT_COMMIT`, the work is gated: whether the target is unregistered, registered under another id, or inside a registered project nested in that checkout. The walk then continues from the parent of that root, so a repository nested inside a Delphi checkout (its own `.git`, or a submodule) does not mask the enclosing one: any match on the way up gates. At most 8 repositories are checked.
     - **If the check cannot run, the rule is shown** and the reason is logged once. The check cannot run when: `git` is missing; it times out (2 s, or the caller's budget when shorter); it errors; git refuses the repository (`safe.directory`); the clone is shallow (its root commit is not the real one); there are more than 8 repositories; or the target cannot be read. A target in no git repository is a check that ran and did not match.
     - git runs read-only, with `-c core.fsmonitor=false -c core.hooksPath=/dev/null` and no pager, so a repository's own config runs no command. The result is cached per git directory and `HEAD` for the daemon's run.
     - A fork keeps the root commit and stays gated, which only tightens.
   - **Delphi's own repository, by the registry record.** The registry record carries `repo_root_commit`, computed by the daemon through `delphi-core` at registration and at each daemon start (`GOVERNANCE.md` §5.5), and it equals the constant `DELPHI_REPO_ROOT_COMMIT` in `delphi-core`. No file in the project, its layout or a sparse checkout changes this. A linked worktree inside the registered root resolves to the same project. A fork keeps the root commit and stays gated, which only tightens.
   - **The operator's opt-in:** its id is in `[access] spec_gated_projects` (a list of registered project ids), read only through the lock-verified reader `boot::effective_config` uses, as every `[access]` key is. An unratified edit that adds or removes an id changes nothing. A valid ratified copy without the key is an empty list. A workspace that was never configured has no opt-ins: `local/ratified.lock` has no `config.toml#access` entry and `local/ratified/config.access.toml` does not exist. State that should exist and is missing is a failed read, not first use, and shows the rule (next bullet). That covers a lock that names `config.toml#access` while the copy is missing, a copy with no lock entry, and a lock that exists but cannot be read. Deleting both the lock entry and the copy looks like first use. Only a process with the operator's own reach can do that, since `local/` is outside every agent's write scope (`GOVERNANCE.md` §5.13).
   - **Delphi-held specs for it:** the workspace has `specs/external/<project>/`, a governed path that changes only by ratification (§2.1 item 1).
   - **An unresolved scope:** a 058 §3.2 item 6 failure (duplicate registrations, a corrupt entry, an inaccessible path), a registry record with no `repo_root_commit` yet, a ratified copy that exists but is unreadable or fails its lock hash, or one the lock says should exist and does not. The rule is shown and the reason logged once. A failure is never read as an opt-out.
   - **Project content never turns the gate on or off.** A project that is not gated and whose root holds Delphi-style specs (a `specs/` folder with a `status:` line) gets one line in `specs_status`'s answer, `note: "this project has Delphi specs; the operator can gate it with [access] spec_gated_projects"`. Nothing is asked.
   - A `cwd` under no registered root (058 §3.2 item 4, the `default` project) is a resolved outside place and is not gated by the registry. The identity check of the first bullet still applies to it.
   - These are advice strings. A process with the operator's own reach can edit the registry, the lock and the ratified copy (`GOVERNANCE.md` §5.13). Delphi's repository is enforced by its CI, its merge flow and the `Implements-Spec` trailer, none of which reads this gate.
   - **Accepted residual (operator, 2026-12-18).** In an unusual clone of Delphi, the identity check can run, match nothing, and the "specs optional" advice appear. Two examples: a clone that holds only a branch not descended from Delphi's root commit, and a partial clone with missing history. The operator accepted this residual and approved the amendment rather than revise again. In Delphi's repository the rule is still enforced by CI, the merge flow and the `Implements-Spec` trailer, none of which reads this gate. The build takes read t_0038's P1s: no cached negative match, no lazy fetch during the walk, and an exact ratified §1.3 rule rather than a phrase match.
2. **The advice follows the gate.** The brief's `RULE_LINE` and today's `specs_status` `rule` string appear only for a spec-gated project. For any other project, `specs_status` gives `rule: "this project is not spec-gated: specs are optional here (specs/070 §10); Delphi's own repository, spec-gated projects, governed paths, and any spec you do follow, keep their rules"`, and the brief carries that sentence in place of `RULE_LINE`, so a session that writes into Delphi's repository from another `cwd` still reads that the rule holds there. `specs_status` judges the project of the root it is given, which is the work's target; with no project root it answers as today. `buildable` is unchanged: true only for `status: approved`.
   - **Host guidance and seats Delphi runs are told apart.** A seat Delphi runs always carries the builder pack with the rule. The pack `get_agent` serves to a host carries the ratified `GOVERNANCE.md` §1.3, which after item 4 states the scope itself. If `agents/builder/AGENT.md` states the rule without that scope, it is changed to cite §1.3 in the same ratification as item 4.
3. **What is not relaxed, anywhere.** An ungated project waives only the spec prerequisite for otherwise permitted host-side software work. Unchanged:
   - the governed paths and their ratification (§2.1 item 1);
   - the location of an external project's specs (`specs/external/<project>/`);
   - the cited-review or quoted-waiver rule wherever a spec is required (`GOVERNANCE.md` §1.3, `specs/153`);
   - the review rubric's source (`GOVERNANCE.md` §5.2);
   - the drift halt where a spec governs (§1.4);
   - the builder pack Delphi serves for any seat it runs.
4. **Proposed `GOVERNANCE.md` §1.3, first sentence** (for the operator's ratification), replacing "Builder may not implement non-trivial software (building Delphi, writing code, tests or scripts, or guiding a coding project outside Delphi) without an `approved` spec authored by Architect, reviewed by Strategist and Red-Team, and linked to the task (`Implements-Spec: specs/NNN-*.md`).":
   > Builder may not implement non-trivial software without an `approved` spec authored by Architect, reviewed by Strategist and Red-Team, and linked to the task (`Implements-Spec: specs/NNN-*.md`), in three places: Delphi's own repository; any build Delphi dispatches or runs on its own seats and tokens; and an outside project that is spec-gated (`specs/070` §10). In a host session on any other project this prerequisite does not apply: the host's own rules decide, and Delphi may offer a spec but never refuses or delays otherwise permitted work for want of one. Nothing else in this section is relaxed there.

   The rest of §1.3 is unchanged, so governed paths, the external spec location and the cited review stay as written.
5. **`AGENTS.md`, first rule,** is updated to match in the build of this amendment. AGENTS.md merges on the operator's words in chat.
6. **When it takes effect, and what it supersedes.** Nothing in this section is in force until both the operator's approval of this amendment and the ratification of item 4's text are in force. Each is read from one record:
   - **Approval:** the slice merges only after this section's status line says approved on `main`, and its pull request's merge record quotes that approval (`specs/094`). Before then the code is on no surface, so no surface reads a spec file's status to decide.
   - **Ratification:** at run time, the brief, `specs_status` and the pack each read the ratified `GOVERNANCE.md` that the pack loader serves, verified against `ratified.lock`. The ungated sentence and the `note` appear only when that copy holds item 4's text, recognised by its phrase "an outside project that is spec-gated (`specs/070` §10)". If the copy lacks it, is missing, is unreadable or fails its lock hash, every project gets today's `RULE_LINE` and `rule` string, and the reason is logged once.

   Until then §2 and §7a govern as written. Once in force it supersedes exactly two things: §2's Software row, "unchanged and mandatory", for guiding a coding project outside Delphi in a host session on a project that is not spec-gated; and the matching clause of §7a. AC-9 is unchanged. AC-7 (a Builder run Delphi makes with no spec is refused) is unchanged in text, and this amendment changes no dispatch path. But AC-7 is not shown to hold: `context/invariant-enforcement.md` marks its guard (`status: approved` before `IsolatedBuild`, `specs/003` §3.1) ❌. The slice reads the dispatch path first. If a guard exists, the slice adds `a_no_spec_builder_dispatch_is_refused` at the dispatch boundary: a Builder dispatch with no approved spec starts no task. If none exists, AC-7 is recorded as an unmet invariant. The map's row stays ❌, the slice's tracker entry says so, and 070-A3-6 counts only as prompt coverage, never as proof of AC-7. The file's `status: approved` describes sections 1 to 9; a reader that judges one status per file cannot tell this draft apart from them, which is what the amendment ledger of `specs/153` §1.2 is for.

**Acceptance criteria**

| AC | Criterion | Test |
| :-- | :-- | :-- |
| 070-A3-1 | The brief has no No Spec, No Build line for a registered outside project with another root commit, no opt-in and no `specs/external/<project>/`; it carries item 2's ungated sentence instead. | `brief_omits_the_rule_for_an_ungated_project` |
| 070-A3-2 | Delphi's root commit with no opt-in shows the line, also in a sparse checkout with no `specs/` folder and in a linked worktree. A project with Delphi-style specs, another root commit and no opt-in does not, and its `specs_status` carries the note. The ratified list alone shows it; `specs/external/<project>/` alone shows it. | `brief_rule_follows_identity_not_layout`, `brief_rule_follows_each_gate_source` |
| 070-A3-3 | An unratified edit adding or removing the project in `[access] spec_gated_projects` changes nothing; a ratified one does. | `only_the_ratified_list_opts_a_project_in` |
| 070-A3-4 | Through the real loader: a valid ratified copy without the key is an empty list; a ratified copy that is unreadable or fails its lock hash shows the rule; a 058 §3.2 item 6 failure and a record without `repo_root_commit` show the rule; nested roots resolve to the most specific one; a `cwd` under no root, in no Delphi repository, is not gated. | `a_lookup_failure_shows_the_rule`, `an_absent_key_is_not_a_failed_read`, `nested_roots_resolve_to_the_most_specific` |
| 070-A3-5 | `specs_status` gives the exact `rule` string of each case, and `buildable` is `status == approved` in every case. | `specs_status_rule_follows_the_gate_and_buildable_is_unchanged` |
| 070-A3-6 | A seat Delphi runs carries No Spec, No Build whatever the project's gate. Tested separately: the pack `get_agent builder` serves to a host carries the ratified §1.3 with its scope and no unconditional rule line of its own. | `a_delphi_run_seat_keeps_the_rule_in_an_ungated_project`, `host_builder_pack_states_the_scope` |
| 070-A3-7 | In an ungated project a Delphi write to `specs/`, `memory/`, `agents/`, `skills/` or `themes/` is still refused without ratification (AC-5, rerun). A file in the project that claims the project is ungated, or an edit of the live `[access]` table, changes no gate. | `an_ungated_project_does_not_relax_governed_paths`, `project_content_cannot_ungate` |
| 070-A3-8 | These all show the rule, whatever the registry says: an unregistered Delphi clone; a Delphi checkout registered under another id; a registered project nested in a Delphi checkout (as a plain folder, and as its own nested repository); and a linked worktree of Delphi outside every registered root. A shallow clone, a missing `git`, a timeout and a repository git refuses also show the rule. A non-Delphi repository and a folder in no repository, with no other gate, do not. A repository whose config sets `core.fsmonitor` runs no command. A linked worktree of Delphi on a committed orphan branch, outside every registered root, also shows the rule. | `identity_check_gates_whatever_the_registry_says`, `identity_check_walks_past_a_nested_repository`, `identity_check_that_cannot_run_shows_the_rule`, `identity_check_runs_no_repository_command`, `identity_check_sees_past_an_orphan_branch` |
| 070-A3-9 | Activation: when the ratified `GOVERNANCE.md` lacks item 4's text, is missing, is unreadable or fails its lock hash, every project (registered outside, unregistered, opted out) gets today's `RULE_LINE` and `rule` and no note. With the text ratified, item 2 applies. | `the_old_rule_holds_until_ratification_is_in_force` |
| 070-A3-10 | Through the real loader: no `config.toml#access` lock entry and no copy gives no opt-ins. For an opted-in project, each of these shows the rule: a lock that names it with the copy deleted, a copy with no lock entry, and an unreadable lock. | `a_lost_ratified_copy_is_not_first_use` |
| 070-A3-11 | AC-7 at the dispatch boundary: a Builder dispatch with no approved spec starts no task. If no guard exists, the slice's tracker records AC-7 as unmet and the map row stays ❌. | `a_no_spec_builder_dispatch_is_refused` (only if the guard exists) |

**Hours:** 9-12 (the root-commit identity in the registry adds 2-3; the target's git check, the activation check, the lost-copy rule and the AC-7 read add 3-4), plus the operator's ratification of `GOVERNANCE.md` at a terminal.

**Not verified.**
- I did not read the dispatch code. The finding that the daemon gate is missing comes from `context/invariant-enforcement.md` (row "No Spec, No Build", ❌, read 2026-12-18), which may be stale; item 6 makes the slice read the dispatch path first.
- Whether the root-commit walk fits the brief hook's time budget on a long history. A timeout shows the rule, so the cost of a slow walk is an extra rule line, never a wrong ungated one.
- Where the pack loader keeps the ratified `GOVERNANCE.md` for a workspace (`lock.rs` pins `governance.md` through `is_protected`; the copy's path was not read).
- Whether `request_help` can seat the `builder` role from a host session. `specs/098` §1 and `specs/104` §1.1 say no host-to-Delphi build path exists; AC 070-A3-6 covers the pack either way.
- Whether the `[access]` parser accepts a new key, or refuses unknown keys.
- Whether the `specs/058` registry record can carry `repo_root_commit`, and what computing it costs on a long history.
- Whether `agents/builder/AGENT.md`, or a host surface other than `RULE_LINE` and the `specs_status` `rule`, states the rule without its scope.
