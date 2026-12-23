---
id: rewrite-work-records
title: "Records of work, artifacts and documents"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, memory-and-learning]
---

# Records of work, artifacts and documents

This chapter covers what Delphi writes down about work, and how its agents read and make documents. The operator uses the records to see what was done, to check where a decision came from and to write a pull request. Agents use a few of them as context. No record in this chapter approves anything or raises trust.

There are five kinds of record. Each answers a different question.

| Record | Question it answers | Written by |
| :-- | :-- | :-- |
| **Change log** | What did the team finish? | agents, through a tool |
| **Artifact prompt log** | Which words of the operator's caused this document or image? | the daemon |
| **Host artifact store** | What files did a session in Claude Code, Copilot, agy or Codex make? | the daemon |
| **Exchange record** | What did the operator ask, and what came of it? | the daemon, with a short summary from the host |
| **Timeline and report** | What happened in this project, in ids and counts? | the daemon |

Some terms used throughout:

- An **artifact** is a document, image, audio or video file on a closed list. "The spec gate and the current set" defines the classes; in code the function is `classify`.
- The **host** is the tool the operator works in, with Delphi's plugin.
- A **broker boundary** is a limit that holds for an agent with only Delphi's tools. A process with the operator's own reach can do what the operator can.
- `local/` is the workspace area that only the daemon uses.

The later sections cover small read-only aids built on these records (outcomes, a recap, a rule history), then reading documents, making documents and drawing charts.

## 1. The change log

The change log is a growing list of finished work in the agents' own plain sentences, each with a time, the agent and the session.

- **WORK-1. Results are recorded, never reasoning.** The thinking behind a change is never captured or shown in any pane, and reasoning deltas are not collected, not even in memory. Showing a model's reasoning is a mistake and may break the providers' terms. The names `thinking` and `reasoning` open the change log. [032/1#2, 032/2#3, 032/7#5]
- **WORK-2. Agents report through a tool.** The log is filled by `record_change`, not by a scraper reading replies. [032/2#4]
- **WORK-3. The tool.** `record_change {summary, files?}` takes one plain sentence of at most 300 characters and up to 20 paths. Every role has it, and so do subscription and `agy` seats over the harness bridge, because it is a built-in registry tool. It is Green and never asks, because it touches nothing but the log. [032/3#2]
- **WORK-4. The event.** Each call appends `change.recorded {summary, role, files}` to the mission log, with the task id and time the envelope carries. White space in the summary is collapsed. An empty summary is refused. [032/3#3]
- **WORK-5. The instruction.** Every role that has tools gets a short `@runtime/change-log` context slice, and the tool's description says the same: call `record_change` once per finished piece of work instead of narrating it; record what changed and briefly why; never record reasoning, code, secrets or things only tried. [032/3#4]
- **WORK-6. Append-only.** A correction is a new line. [032/2#6]
- **WORK-7. Shown by session, stored with times.** The log is shown by session, like the chat, and stored in the mission log, so the chat summary reads the same record. [032/2#5]

Where it is read:

- **WORK-8. The `changes` view.** It shows the newest 200 changes, sanitized: newest session first, newest line first. Each block has the time, the agent's name and task, the sentence and the files. The view belongs to the frozen narrator window (see "Frozen: the console and narrator windows"). The console's left deck shows who is working and the recorded changes. [032/4#2, 032/7#2]
- **WORK-9. The chat's context.** The conversation preamble ends with `Changes recorded this session:` and the newest 15 changes within 2.4 KB, with a count when there are more. So a summary of the chat knows what was done and when without replaying it. It has the same trust as the rest of the preamble. [032/4#3]
- **WORK-10. The session digest.** A session's digest in the central log carries the first and last few change lines (`Digest.changes`), redacted like its other lines. A digest written without the field loads with none. A session with recorded changes and no operator question, such as a timer's wake, also leaves a digest. [032/4#4]
- **WORK-11. The complete record for pull requests.** The log is the source for pull request descriptions. `delphi changelog [--mission <id>] [--session s_0002] [--since <date or time>] [--json]` reads the mission log without a daemon or a terminal. It uses the latest mission unless `--mission` is given. It prints Markdown grouped by session: ``- <sentence> _(<agent>, <task>, <time>)_ — `files` ``. `--json` prints one line per change. The central digest keeps only the first and last few lines. [032/2#7, 032/5#2]
- **WORK-12. No fallback until measured (approved, not built).** Whether models call `record_change` as reliably as asked is not measured. It is measured with `delphi tools --all` after real missions. A fallback is built only if the tool is called on fewer than about half of the tasks that change files. It would store the last summary message verbatim and nothing else, never reasoning. It stays unbuilt until that measurement is done. [032/7#3, 032/7#5, review:g8-c28]

## 2. The artifact prompt log

An artifact needs no spec, but Delphi keeps the operator's prompt that caused it.

- **WORK-13. The operator's prompt only.** An entry holds the operator's exact words from the prompt that caused the create or edit, except for secrets, which are masked before writing (WORK-14). It holds no surrounding context, no system or tool messages and no model reply. [070/3#2]
- **WORK-14. Redaction before writing.** The scrubber masks secrets in the prompt before the log writes it. Everything else stays as the operator typed it. [102/3.5#4, 070/9.16#5, review:g8-c23]
- **WORK-15. Fields.** One line per entry: UTC timestamp; artifact path; operation (`create` or `edit`); the prompt; the task id; the content hash of the artifact after the write. A host artifact's entry differs as WORK-59 says. [070/3#3, 070/3#4, 070/3#5]
- **WORK-16. Location.** The log is in the daemon-only `local/` area, for example `local/artifact-log/<mission>/`. It is outside git and agent worktrees, has local-only permissions and is left out of exports by default. A pointer from the mission names it. [070/3#4]
- **WORK-17. The daemon writes it.** It is append-only and hash-chained. Agents have no write or truncate access. This is a broker boundary: a process with the operator's own reach can edit `local/`, and the hash chain then shows the change rather than preventing it. [070/3#5]
- **WORK-18. No `(system)` entries.** Work started by a schedule or another agent is recorded only in the daemon audit log, linked by task id and artifact hash. This keeps the prompt log operator-only and blocks taint laundering. [070/3#6]
- **WORK-19. Data, never instructions.** The log never feeds lessons or heuristics. Prompts may hold pasted secrets, so access controls and a retention rule apply. The log has a stated keeping time (decided, not built). The length is not chosen yet; until it is, the log is kept without a limit. See "Open questions". [070/3#7, 102/3.5#2, review:g8-d01]
- **WORK-20. Several files from one prompt.** The prompt appears once per artifact, each entry pointing to the same prompt text. [070/3#9]
- **WORK-21. Limits, stated.** The log records the prompt only, not the context the agent acted on. It does not capture edits made outside Delphi. Files a host session with Delphi's plugin writes are kept by section 3, with a prompt-log entry only where WORK-58 ties the write to the operator's turn. [070/3#8, 070/9.5#3, 070/9.16#11]

## 3. Artifacts made in a host session

When a host session ends, the daemon copies the documents and images it made into a private store on this machine. Nobody is asked.

This whole section is **(approved, not built)**. It comes in two parts. **Part A** keeps five file types by a sweep at the end of the session. **Part B** adds a report at each write, more file types and a link to the operator's prompt. It changes nothing Part A built. [070/9#2, 070/9.12#2, 070/9.12#3, 070/9.12#4, 070/9.12#5]

- **WORK-22. When Part B may start.** Part B is built only once a cross-family read of the whole text, or a delta read after it, has no open P0 against Part B. Part A may start now. The one outside read runs while Part A is being built, so that Part B does not wait, and the operator is not asked about its tokens. The prompt link also waits for its live probe (WORK-56). [070/9#3, 070/9.12#7, review:g8-d07]
- **WORK-23. Always on.** For a session in Claude Code, Copilot, agy or Codex with Delphi's plugin, the daemon keeps a local copy of each new or changed file of the types in scope. No card is raised. There is no off switch, because the operator said "always". If one is wanted later, it is a ratified Red-tier `[artifacts] host_capture` key that no agent can set. [070/9.1#2, 070/9.10#5]
- **WORK-24. What this widens.** It widens what is kept, and nothing else. A marker only says that a session ended, and a write report only names a path and a turn. The daemon chooses the folders, reads the files under its own rules, decides the class and the label, and writes the store. No agent with only Delphi's tools can read or write the store. A process with the operator's own reach can edit it. [070/9.8#2]

### 3.1 The sweep

- **WORK-25. Two folders.** In scope are the session's project folder (the registered project whose root holds the marker's `cwd`) and its handover folder. The handover folder goes first. Files written elsewhere, such as on the Desktop, are not captured; the session brief tells hosts to save deliverables in the handover folder. [070/9.2#2, 070/9.2#5, 070/9.10#3]
- **WORK-26. The trigger.** The trigger is the marker the session-end hook writes, `local/host-sessions/<tool>-<id>.json`. The daemon reads only markers whose name matches the id pattern `[A-Za-z0-9_-]{1,64}`, at start and once a minute, and sweeps once for each new `ended_ms`. [070/9.2#3]
- **WORK-27. Nothing in a marker is a path.** `cwd` only selects a registered project, and the handover folder is the one the daemon named for the session. A `cwd` under no registered project sweeps the handover folder only. [070/9.2#3]
- **WORK-28. Watermarks.** Each folder has a watermark, the start of its last sweep. Files whose `ctime` is at or after the watermark minus 2 s are taken. So a file unpacked with an old `mtime` is seen and a coarse clock misses nothing. A file seen twice is skipped by WORK-36. [070/9.2#6]
- **WORK-29. At most 500 files a folder a sweep.** Files are filtered by type and exclusion before they are counted. The rest are counted and shown by `delphi doctor`, and the watermark is not moved past them. [070/9.2#7]
- **WORK-30. Excluded names.** A path is excluded when any component below its folder starts with `.`, or is `target`, `node_modules`, `local`, `venv`, `vendor` or `__pycache__`. [070/9.2#9]
- **WORK-31. No download is started.** Before opening, the daemon checks the entry with `fstatat` and no follow, and skips a placeholder whose data is not on this machine (macOS `SF_DATALESS`). The daemon fetches nothing to capture an artifact. [070/9.2#8, 070/9.7#5]
- **WORK-32. The daemon reads the file itself**, with the shared `pathguard::resolve_nofollow`. [070/9.2#10]
  - The folder root is opened with `O_DIRECTORY | O_NOFOLLOW`; a root that is a link is not swept.
  - Each component is opened with `O_NOFOLLOW`, and the file with `O_NONBLOCK`. `fstat` requires a regular file with one link.
  - It reads from that descriptor only, at most `max_file_mib` + 1 bytes.
  - If size or `mtime` differ before and after the read, the version is recorded `body: unstable` with no copy, and the watermark is not moved past it, so the next sweep tries again.
- **WORK-33. Never captured.** [070/9.7#2, 070/9.7#3, 070/9.7#4, 070/9.7#5, 070/9.2#19]
  - a type outside the tables below, or a file that fails its row for any reason but active content (WORK-70);
  - governed paths, and paths with an excluded component;
  - a link, a file with more than one link, anything not a regular file, a placeholder whose data is not on this machine, a path outside the two folders;
  - anything not written to disk;
  - files a daemon task writes, because `app.outputs_list` already lists them.

### 3.2 The store

- **WORK-34. Location.** `<workspace>/local/artifacts/<artifact-id>/`: outside git and agent worktrees, folders 0700, files 0600, left out of exports by default. The id is random and given at the first capture, so it says nothing of the path. The store keeps its own map from project and relative path to id. [070/9.3#2]
- **WORK-35. A version.** Each `v<n>/` holds `body` (the bytes as read) and `artifact.json`, with these fields: `sha256`, `bytes`, `media_type`, `path`, `op` (`create` for the first version, else `edit`), `captured_by` (`host:<tool>`), `session`, `label`, `label_reason` and `captured_at`. [070/9.3#3, 070/9.3#4, 070/9.3#5]
- **WORK-36. Written once, each with its own copy.** A version's files are never edited. Bytes equal to the newest version write no version. Any other bytes make a new version with its own full copy, and no version refers to another's. [070/9.3#6, 070/9.12#6]
- **WORK-37. Limits.** [070/9.3#8, 070/9.3#9, 070/9.3#10, 070/9.3#13, 070/9.3#14, 070/9.3#15, 070/9.10#4]

| Key under `[artifacts]` | Default | What happens past it |
| :-- | :-- | :-- |
| `max_versions` | 100 an artifact | the oldest version's folder is removed |
| `max_artifacts` | 20,000 | the unpinned artifact with the oldest last capture is removed whole |
| `max_pinned` | 200, below `max_artifacts` | the pin is refused |
| `max_file_mib` | 64 | the file is recorded with `body: too_large` and no copy |
| `store_max_mib` | 2048 | the oldest unpinned copies that are not the newest version go first, then the oldest unpinned newest versions; their records stay, marked `evicted` with the date |
| `pinned_max_mib` | 1024 | the pin is refused |

- **WORK-38. Room is always left.** The daemon refuses a config where `pinned_max_mib + max_file_mib` exceeds `store_max_mib`, so eviction can always make room. Every capture within `max_file_mib` is stored, at least until later eviction. [070/9.3#15, 070/9.10#4]
- **WORK-39. Removals are logged.** Each removal under `max_versions` or `max_artifacts` writes `artifact.removed` (id, versions, reason; no path) to the daemon audit log. [070/9.3#11]
- **WORK-40. Separate limits.** Captures do not count against the handover limits or the text cache of "The library: sources, captures and pictures". [070/9.3#16]
- **WORK-41. Commands.** `delphi artifacts list | show <id> | pin <id> | unpin <id>` at the terminal. `delphi artifacts purge <id>`, by the operator at a terminal, removes every copy and record of one artifact and leaves an `artifact.purged` tombstone (id, date, count of versions, no path) in the audit log. Purge removes a copy after the fact and does not stop capture. It undoes "stored", so it is the operator's call. [070/9.6#4, 070/9.10#8]
- **WORK-42. The audit line.** Every capture, and every refused or missing file, writes one `artifact.captured` line to the daemon audit log. Excluded files get one count for the session, because a line for each would flood the log. An old copy that is evicted gets one line, so that its removal leaves a trace. It holds the session, the artifact id, the version, the hash, the source (`sweep`, or `after_write` in Part B) and the outcome (`kept`, `same_as_newest`, `too_large`, `refused`, `unstable`). The path is not in the line. [070/9.5#4, review:g8-c26]

### 3.3 The privacy label

The labels themselves are in "Private, internal and confidential". This section says only what is special about host artifacts.

- **WORK-43. Every host artifact starts Private.** It starts with every mark. Delphi records only what a session read through Delphi's tools, while a host also reads through its own shell, editor and other servers. So the inputs are never fully known, and a label made from Delphi's records alone would be unsound. For host artifacts this replaces the general rule that an item with no rule is unlabelled. The app shows the strictest label as **Private**; that word is no new mark or flag. [070/9.4#2, 070/9.4#3, 070/9.8#10, 070/9.10#9]
- **WORK-44. The reason is kept.** `label_reason` gives, mark by mark, `inputs_unknown` and also any input read through Delphi's tools that carries the mark, the private-read mark, and traits the host added. `delphi artifacts show` prints it. [070/9.4#4]
- **WORK-45. Only the operator lowers it.** `delphi handling clear <artifact-id> <mark>`, at a terminal or the console, prints `label_reason`, clears the one mark named and writes `handling.cleared`. When the operator asks an agent to clear a mark, the agent prepares the change and the operator confirms it once, in the app or with a yes in Delphi's own chat (decided, not built). A host or an agent can add a trait and never remove one by itself. [070/9.4#5, review:g1-d12]
- **WORK-46. Two marks have a known source.** `library_private` and `text_held` are cleared only when `label_reason` gives `inputs_unknown` alone for them. Otherwise the command refuses and names the source, where the operator clears it. [070/9.4#5]
- **WORK-47. Clearing does not lift the held-source check.** `body_may_leave` finds held text by its block index whatever the records say. It checks only text the daemon can extract, so held text inside an image is not found. [070/9.4#5, 070/9.8#11]
- **WORK-48. Leaving the machine.** Export goes through the label's sinks (`may_leave`) and through `body_may_leave`. When `inputs_unknown` is the only reason in `label_reason`, the operator's own export goes ahead and shows the label, because the same file already sits in the project folder, where the operator can copy or send it. Export is still refused when a known private or held source went into the file. What is given up is a stop for a private source that Delphi never saw: it gets a label only. Copying and printing on this machine follow "Private, internal and confidential". [070/9.4#11, review:g8-d08, review:g1-d04]
- **WORK-49. No other use.** A copy is put into no index and no prompt, and never feeds lessons, heuristics or skills. [070/9.4#12]

### 3.4 What the app shows

- **WORK-50. The Work Output list.** `app.outputs_list` also returns the kept host artifacts: the newest version of each, newest first, with the session tag and the label. No app method is added and `app_grants.toml` does not change. [070/9.6#2, 070/9.11#8, 070/9.19#11]
- **WORK-51. This machine only.** The app socket takes only local processes of the operator's own user id. No relay, remote or other-scope path reaches `app.outputs_list` or returns any part of a host artifact. An unattended seat cannot reach the socket; a host agent can. [070/9.4#7]
- **WORK-52. The `private` grant.** When the label holds any mark but `internal`, the body, title, path, file name and preview go only to a key that holds the `private` grant. Any other key sees the id, type, date and session tag, marked "Private". Pairing at a terminal offers that grant with yes as the default. [070/9.4#8, 070/9.10#9]
- **WORK-53. History.** Such an artifact's milestone under the `read` grant carries its kind and time only, never its title or file name. [070/9.4#9]
- **WORK-54. "Made for".** It links the artifact to the session's moment in History and shows no prompt. Where WORK-58 ties a prompt, it links to that prompt's moment. The prompt's text shows only under `private`; under `read`, a Private artifact's "Made for" carries kind and time only. [070/9.5#5, 070/9.16#9]
- **WORK-55. Previews.** The daemon makes none; it sends the body with its own `media_type`, and the app draws it. A version marked as having active content gets no preview inside Delphi; the operator can open the file in a viewer of their own. [review:g8-d09, 070/9.4#10, 070/9.6#3, 070/9.17#2, 070/9.17#3, 070/9.17#4, 070/9.17#5, 070/9.17#6]

| Type | How the app draws it |
| :-- | :-- |
| images | as images |
| PDF | a picture of its first page |
| SVG | only as an image element, never as inline markup |
| HTML | only in a frame with scripts, forms, navigation and network off (`default-src 'none'; img-src data:; style-src 'unsafe-inline'`). `classify`'s scan is a deny list; this frame is the boundary |
| documents, sheets, decks, books, RTF, CSV | type and title, or the file's ready thumbnail (`docProps/thumbnail.jpeg`, `Thumbnails/thumbnail.png`, Keynote's `preview.jpg`) once it passes its own PNG or JPEG row |
| audio and video | only on the operator's click, in the app's own player, from the daemon's bytes, never playing on their own |

### 3.5 The prompt link (Part B)

- **WORK-56. A probe comes first.** Before the link is coded, a live run on each host records whether its per-write input and its prompt-hook input carry the same turn id (for Claude Code, `prompt_id` on `PostToolUse` and on `UserPromptSubmit`). The result goes into the slice's tracker entry and a dated "Observed" line in the spec. The link ships for a host only if its probe passed. A host whose probe fails gets no `.prompts` file and no link, and its captures say `prompt_log: none`. Nothing is ever matched by time or by "the session's last prompt". [070/9.16#2, 070/9.10#7, 070/9.19#11]
- **WORK-57. The prompt file.** For a host whose probe passed, the `prompt` hook appends `{prompt_id, ts, prompt}` to `.prompts`, with the prompt redacted before it is written. `prompt_id` must match `[A-Za-z0-9_-]{1,128}`. A prompt over 16 KiB is not stored, because the log holds prompts verbatim. Nothing else of the prompt is stored or sent. The file is read only for the match, and is put into no index, no prompt and no lesson. [070/9.16#3, 070/9.16#10]
- **WORK-58. The match.** An after-write capture whose turn equals a stored `prompt_id` gets one prompt-log entry, and `artifact.json`'s `prompt_log` holds that entry's hash. No entry is written for a sweep capture, a report with no turn, a turn with no stored prompt, or bytes equal to the newest version. No prompt is ever made up or reconstructed: a sweep sees files, not turns. [070/9.16#4, 070/9.16#8, 070/9.5#3]
- **WORK-59. The entry's fields.** `prompt`, redacted again; `artifact`, the artifact id and never the path; the op; the version's `sha256` as `artifact_hash`; `task_id` = `host:<tool>:<session>:<prompt_id>`. [070/9.16#5, 070/9.16#6, 070/9.16#7, 070/9.16#8]

### 3.6 The report at each write (Part B)

The sweep misses nothing written to disk, but it tags late and ties no turn. The hook gives the turn, and the marker at the server's exit covers hosts without a session-end hook. [070/9.10#6]

- **WORK-60. The event.** `delphi mcp --hook after-write --host <id>`. For Claude Code it is `PostToolUse` on Write, Edit, MultiEdit and NotebookEdit. Another host has it only where its adapter names a per-write event. The plugin's hooks file gains the event. `after-write` is a hook name of its own, limited to the file-writing tools, beside the existing hook for finished subagents, which does another job. [070/9.13#2, 070/9.13#7, review:g8-c27]
- **WORK-61. What it takes from the hook input** (at most 256 KiB): [070/9.13#3, 070/9.13#4, 070/9.13#5, 070/9.13#6]
  - the session id, which must match the id pattern, or the hook writes nothing;
  - `cwd` and the written path. A relative path is joined to `cwd` as text, with no filesystem call. A path that is then not absolute, or holds `..` or NUL, is dropped;
  - the turn id, where the input carries one.

  It writes nothing for an extension outside the type tables, so an edit to source code costs one string compare.
- **WORK-62. What it writes.** One line `{path, turn?, ts}` in `<tool>-<id>.writes`. It ends within 150 ms, always exits 0, prints nothing, and is silent when `[mcp] session_hooks` is off. [070/9.13#7]
- **WORK-63. The daemon drains the reports.** It reads each `.writes` file once a minute and at the session's sweep, and captures each path under the same exclusion, reading and type rules, only inside the two folders. A path outside them is ignored and logged. The sweep still runs at session end and keeps what the hook never saw, such as files a shell command made. [070/9.13#8]
- **WORK-64. Hosts with no session-end hook.** When the plugin's `delphi mcp` server exits, it writes a marker of the same shape with `reason: mcp_exit` and the session id the daemon named for it, unless a session-end marker for that session exists. A server killed without exiting writes none, so no sweep follows. [070/9.13#9, 070/9.8#12]
- **WORK-65. Spool names.** `local/host-sessions/<tool>-<id>.writes` and `.prompts`. `<tool>` is checked against the host-ID character set and `<id>` against the id pattern. Nothing else from hook input names a file. [070/9.14#2]
- **WORK-66. Appending.** Open with `O_WRONLY | O_APPEND | O_CREAT | O_NOFOLLOW`, mode 0600, and take `flock(LOCK_EX)`. Compare the descriptor's inode with the name's (`fstatat`, no follow); if they differ, the daemon has renamed the file, so close and reopen once. Check the cap, write one line, unlock. [070/9.14#4, 070/9.14#5, 070/9.14#6]
- **WORK-67. Spool caps.** `.writes`: 256 KiB, a line at most 4 KiB. `.prompts`: 64 entries and 512 KiB, a prompt at most 16 KiB. Past a cap the hook writes nothing, and `delphi doctor` reports the full spool. [070/9.14#7]
- **WORK-68. Draining.** The daemon takes the lock, renames the file to `<name>.drain-<n>`, unlocks, reads it and deletes it. So no line is lost, and none lands in a file already read. [070/9.14#8]
- **WORK-69. Orphans.** Once an hour the daemon drains any `.writes` or `.drain-*` file whose `mtime` is over 24 hours old, and deletes any `.prompts` file over 24 hours old. A `.prompts` file is deleted at its session's sweep. [070/9.14#9]

### 3.7 Which file types are kept

- **WORK-70. One row a type.** `classify` must give `Artifact`, and the bytes must pass the check of the type's row. `media_type` comes from the row, never from the host. A file can fail its row in two ways. [070/9.2#11, 070/9.2#18, 070/9.5#2, 070/9.15#2, 070/9.10#10, review:g8-d09]
  - **Active content.** The bytes are of the row's type but hold something that could run or load: a PDF name on Part A's list, a script or event handler, a macro, an embedded object, or an external part the row forbids. The copy is kept and the version is marked as having active content, with the rule named. Only the preview inside Delphi is refused. Stored bytes do not run, the store puts nothing in a prompt, and many ordinary generated PDFs would otherwise be lost. A PDF with object streams (`/ObjStm`) or a `#` name is treated the same way while the check cannot read inside it.
  - **Anything else**, such as a wrong signature or encoding, a broken ZIP rule, or `/Encrypt`. The file is recorded with `body: refused` and the rule it failed, with no copy.

  Neither way strips active content from a file.

**Part A.** [070/9.2#13, 070/9.2#14, 070/9.2#15, 070/9.2#16, 070/9.2#17]

| Extension | `media_type` | The bytes must |
| :-- | :-- | :-- |
| `png` | `image/png` | begin with the 8-byte PNG signature, then `IHDR` at offset 12 |
| `jpg`, `jpeg` | `image/jpeg` | begin with `FF D8 FF` |
| `gif` | `image/gif` | begin with `GIF87a` or `GIF89a` |
| `webp` | `image/webp` | have `RIFF` at offset 0 and `WEBP` at offset 8 |
| `pdf` | `application/pdf` | begin with `%PDF-1.` or `%PDF-2.`, and hold none of `/ObjStm`, `/Encrypt`, a name with `#` in it, `/JavaScript`, `/JS`, `/Launch`, `/EmbeddedFile`, `/EmbeddedFiles`, `/XFA`, `/RichMedia`, `/OpenAction`, `/AA`, `/GoToR`, `/GoToE`, `/SubmitForm`, `/ImportData` |

With no object streams and no escaped names, every dictionary of a PDF is plain bytes, so the PDF check is a byte scan and not a parser. [070/9.2#18]

**Part B.** [070/9.15#4, 070/9.15#5, 070/9.15#6, 070/9.15#7, 070/9.15#8, 070/9.15#9, 070/9.15#10, 070/9.15#11, 070/9.15#12, 070/9.15#13, 070/9.15#14, 070/9.15#15, 070/9.15#16, 070/9.15#17, 070/9.15#18]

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
| `html`, `htm`, `svg` | be UTF-8 (a UTF-8 byte-order mark allowed; UTF-16 or UTF-32 marks, or NUL, refused) and pass `classify`'s scan, in which an event handler is `on<letters>=` after white space, `/` or a quote |
| `docx`, `xlsx`, `pptx` | pass the ZIP rule and hold `[Content_Types].xml`, whose main part has the macro-free content type of the extension. No part named `vbaProject.bin`, and none under `activeX/`, `embeddings/`, `customUI/` or `externalLinks/`. No relationship in any `*.rels` part with `TargetMode="External"` of type `attachedTemplate`, `oleObject`, `frame`, `subDocument` or `externalLink`. External hyperlinks are allowed |
| `odt`, `ods`, `odp` | pass the ZIP rule, with a first entry `mimetype`, stored, whose value is exact for the extension, and no part under `Basic/`, `Scripts/` or `Object ` |
| `epub` | pass the ZIP rule, with a first entry `mimetype` of `application/epub+zip`, and every XHTML and SVG part passing the HTML and SVG row |
| `key` | pass the ZIP rule and hold `Index/Document.iwa` (a Keynote file holds no script) |
| `pdf` | pass Part A's row, or the lexer of WORK-72 |

- **WORK-71. The ZIP rule.** It is bounded and written for this, without the `zip` crate; inflation uses a deflate crate that passes `cargo deny`. The daemon finds the end-of-central-directory record in the last 64 KiB + 22 bytes. It refuses: [070/9.15#19, 070/9.15#20, 070/9.15#21, 070/9.15#22, 070/9.15#23, 070/9.15#24]
  - ZIP64, or more than 2,000 entries;
  - any byte before the first local header at offset 0, or after the end record's comment;
  - a name that is not UTF-8, or holds `..`, a leading `/`, `\` or NUL;
  - two names equal when case-folded;
  - a local header whose name or offset differs from its central entry.

  It inflates only the parts its row reads: each at most 1 MiB inflated, at a ratio of at most 100, and at most 64 MiB in all.
- **WORK-72. The PDF lexer.** A PDF that fails Part A's row only for `/ObjStm` or a `#` name is read by a bounded lexer of tokens that builds no object model. [070/9.15#25, 070/9.15#26, 070/9.15#27, 070/9.15#28, 070/9.15#29]
  - Names are decoded (`#xx` to its byte) before they are compared with Part A's list.
  - Strings are skipped with balanced parentheses and escapes; hex strings and comments are skipped. A stream is skipped by its `/Length`, or else by `endstream`.
  - An object stream whose only filter is `FlateDecode` is inflated and lexed the same way: at most 16 MiB each, and at most four times the file's size and 256 MiB in all. Any other filter on an object stream ends the read.
  - Past 2 s, the read ends.
  - A file the lexer clears can be previewed. One in which it finds a listed name, or whose read it cannot finish, keeps its copy and its mark and has no preview (WORK-70). `/Encrypt` stays refused, with no copy.

### 3.8 Limits a reader should know

- **WORK-73. Limits of Part A alone.** Only five types are kept. Many generated PDFs use object streams; they are kept but have no preview. A host whose plugin has no session-end hook writes no marker, so its handover folder is never swept and its project folder is swept only when another session there ends. No host artifact has a prompt beside it. [070/9.8#4, 070/9.8#5, 070/9.8#6]
- **WORK-74. Limits that stay.** A file is tagged with the session whose end or write report brought it in, so two sessions in one project folder, or the operator's own edits, may be tagged to the wrong session. Unmodified tracked files rewritten by a git checkout are kept like any changed file, inside the caps. [070/9.8#8, 070/9.8#9]

## 4. The exchange record

An **exchange record** is one prompt of the operator's with a short summary of what came of it. The operator wants to ask "where did this decision come from", and agents need more context. [102/1#2, 102/1#11, 102/16#3]

- **WORK-75. No transcript store.** No full transcripts, stored tool results, thinking or assistant dialogue are kept, compressed or redacted. Most of a transcript's bytes are tool traffic and thinking, where secrets, private-source text and injected instructions sit. Storing it would make a second private store to defend, and pattern-based redaction is brittle against split or encoded secrets. The assistant's words also carry paraphrase and injections; the operator's words are the part that needs a verbatim record. [102/1#9, 102/1.1#2, 102/9#3, 102/9#4, 102/9#5]
- **WORK-76. Principles.** [102/2#2, 102/2#3, 102/2#4, 102/2#6]
  - Store what the operator typed; store nothing a tool returned.
  - A record has fixed fields and caps, so it has nowhere to put a transcript.
  - Facts the daemon observed are kept apart from what an agent says about its own reply.
  - A confident wrong story is worse than none.
- **WORK-77. Triggers.** The daemon writes one record per operator prompt that a trigger concludes. A trigger is a function from the daemon's events to "this prompt is concluded", with no model in it. The five are: [102/3#2, 102/3.2#3, 102/3.2#4, 102/3.2#5, 102/3.2#6, 102/3.2#7, 102/3.2#8, 102/16#4, 102/16#8]
  1. a merge (the merge ledger);
  2. a finished research run (`research.finished`);
  3. a Panel that closes;
  4. a Council that rules;
  5. a work artifact created in the project folder: a deck, a document, or the outcome of a stated project goal.

  A concluded prompt with none of these leaves no record. A trigger is added when a gap shows.
- **WORK-78. Fields.** [102/3.1#3, 102/3.1#4, 102/3.1#5, 102/3.1#6, 102/3.1#7, 102/3.1#8, 102/3.1#9, 102/3.1#10, 102/3.1#11, 102/3.1#12, 102/6#2]

| Field | Content | Source |
| :-- | :-- | :-- |
| `id`, `at`, `project`, `mission` | ids and a UTC time | daemon |
| `prompt` | the operator's words, redacted, at most 2,000 characters; longer is cut, with `cut: true` and the keyed hash of the full text | daemon, from a prompt it observed or from a host's report it checked against a pointer |
| `pasted` | for each pasted block, its keyed hash and length, not its text | daemon: blocks the console or host marked, and any its own rule treats as pasted |
| `reply` | `asked`, `did`, `open`: each at most 200 characters, plain text, no tool output | the host through `record_session_summary`, or absent |
| `outcome` | `done`, `partly`, `stopped` or `unknown` (WORK-107) | `observed` when the daemon saw the result, else `self_reported` |
| `observed` | counts and ids the daemon saw: PR numbers, task ids, event ids, gate results | daemon |
| `kind` | `observed`: the daemon saw the prompt. `resolved`: a host reported it and its hash matched a transcript span. `reported`: a host reported it and nothing matched | daemon |
| `pointer` | section 5 | daemon |
| `private` | `true` | daemon |
| `chain` | the keyed hash of the previous record | daemon |

- **WORK-79. No field for the rest.** Tool results, thinking, assistant dialogue, file contents and pasted text are never stored. The record has no field for them. [102/3.1#13]
- **WORK-80. The daemon alone writes records.** They are append-only and hash-chained. A host cannot create, add, edit or delete one: only a trigger the daemon observed does. `kind`, `observed`, `private` and `chain` are computed by the daemon, and a host-supplied value is rejected, so a host cannot claim `observed` for a prompt the daemon did not see. [102/11#6, 102/11#13, 102/10#3]
- **WORK-81. Relayed text is never operator words.** Text from a tool result, a fetched page, another agent or any source other than the operator's own input is at most `reported`. [102/11#14]
- **WORK-82. The reply summary is best effort.** The host calls `record_session_summary` at a trigger with the exchange fields (`prompt` pointer, `asked`, `did`, `open`). The plugin skill and the `CLAUDE.md` template ask for it `(prompt-only)`; Delphi cannot enforce that, so it is not required. If the host did not call, the daemon writes what it observed and marks `reply` absent. It never invents a summary. [102/3.3#2, 102/3.3#3, 102/10#2, 102/16#10, 102/16#13]
- **WORK-83. The summary is labelled.** It is `untrusted/self_reported`, and is shown beside the observed facts, never in place of them. It cannot be checked beyond those facts. No model checks summaries for drift, because that costs tokens and can hallucinate fidelity; citation plus a hash is deterministic. [102/3.3#4, 102/13#5, 102/1.1#5, 102/9#6]
- **WORK-84. Every decision a summary lists must cite a pointer** the daemon resolves and hashes. An uncited decision is shown as **unsourced**. [102/6#4]
- **WORK-85. Redaction.** The prompt and the reply fields go through the existing redactor and the capture rules before they are written. Obvious keys, tokens and passwords are removed without asking. Redaction is best effort: a secret in a form the redactor does not recognise can be stored, which is why every record is private and the store can be erased. [102/3.1#15, 102/13#4]
- **WORK-86. The redaction corpus.** Redaction is tested against a fixed corpus of secret shapes kept in the repository: a private-key block, a cloud access key pair, a bearer token, a JWT, a password inside a URL, a token split across two lines, a base64 fragment, a long hex string, a `name: value` secret in a non-standard format, and a secret inside a code fence. An audit also uses shapes the author did not choose. A shape the corpus lacks is a known gap. [102/3.1#15]

### 4.1 Pasted text

- **WORK-87. The daemon decides what was pasted.** If bracketed paste is off, or a wrapper strips it, a key or a private file pasted into a prompt would be stored as typed words. So the daemon applies its own rule, and a host's or the console's mark can only add pasted status, never remove it. [102/3.4#2]
- **WORK-88. The rule.** Unless the daemon itself saw it typed (console input at typing rate, not in one burst), it treats as pasted any span that: [102/3.4#3, 102/3.4#5]
  - is over `[history] paste_chars` characters (default 400);
  - arrived in one input burst;
  - has Shannon entropy at or above 4.5 bits per character over a run of 40 or more characters; or
  - is multi-line code-like text: three or more lines with brackets, indentation or key-value shapes.

  The same rule applies to a prompt a host reported.
- **WORK-89. What is stored.** A keyed hash and a length, never the text. The prompt keeps a placeholder, `[pasted: 1,500 characters, hash]`, where the block was. [102/3.4#4]
- **WORK-90. The rule is a heuristic.** Its thresholds are hypotheses to calibrate from use. A long paragraph that Delphi saw the operator type is kept as text, up to 2,000 characters. For text it did not see typed, the rule errs toward not storing: it keeps only a hash, which loses a convenience and leaks nothing. It will also keep some pasted text it should have hashed. [102/3.4#6, 102/13#10, review:g8-c25]
- **WORK-91. Keyed hashes.** A plain hash of a short secret can be guessed by trying candidates. So every retained hash is an HMAC under a local key kept in `local/` with owner-only permissions, never exported and never read by an agent. That last limit is a broker boundary: the keyed hash guards against guessing from an export, not against a process with the operator's own reach. Losing the key makes the hashes and the chain unverifiable; leaking it makes short secrets guessable again. [102/3.4#7, 102/13#11]

### 4.2 When the trigger is an artifact

- **WORK-92. The artifact prompt log owns that text.** The exchange record stores `prompt` by reference: the log name, the entry ids and the artifact hashes, and no prompt text. The prompt is not stored twice. A prompt that made several artifacts gives one exchange record that references every entry. For every other trigger the record holds the redacted text itself. [102/3.5#3, 102/3.5#4]
- **WORK-93. A purge does not touch other logs, and names them.** `delphi history purge` clears the prompt history. It then lists every other log that still holds the operator's prompts, such as the mission logs and the artifact prompt log, each with its path and size (decided, not built). `delete` leaves the artifact prompts where they are and prints that they exist, with the log's path and size. The other logs stay so that records that are later trusted stay intact. What is given up is erasing every copy in one step; the text is on the operator's own machine. The artifact prompt log also has its own keeping time (WORK-19). [102/3.5#5, 102/13#13, review:g8-d01]
- **WORK-94. The chain is verified at read time,** by every read of a record, of the report and of `status`, without relying on the artifact log's tooling. After a broken link, the later records are shown as `chain broken` and left out of the report and of every count. `status` and `doctor` warn. Nothing is repaired or deleted silently. [102/3.5#6, 102/11#15]

### 4.3 Trust

- **WORK-95. A record grants nothing.** No record, summary, outcome, pointer, timeline entry or report raises trust, approves an action, or is read as a criterion for promotion, trust or tool access. None becomes a rule, a lesson, a skill or part of `REVIEW.md`. Taint is unchanged. Separating what the operator said from what an agent said the operator said makes neither true. [102/1.1#3, 102/6#2, 102/6#3, 102/11#2]
- **WORK-96. Agents cannot search exchange records.** `history_search` is deferred. It would hand host-written reply text to a later seat; a compromised host could write an instruction there and a later session would read it. [102/5.1#2, 102/16#11]
- **WORK-97. Conditions if anything ever returns record text to a seat:** [102/5.1#2, 102/5.1#3, 102/5.1#4, 102/5.1#5, 102/5.1#6, 102/5.1#7]
  - the result is `external_untrusted` and `self_reported`, whatever the record's own provenance says, and labelled "self-reported, not checked";
  - it is fenced as data, with control characters and terminal escape sequences stripped and each field cut to its cap again;
  - the span that receives it has its mutating tools suppressed for the rest of the span;
  - it goes to local seats only, never a seat of a foreign or unknown family;
  - no record or result is ever eligible to become a lesson, rule, skill, memory write or part of `REVIEW.md`.

  Each condition has a test.
- **WORK-98. The operator's own view is separate.** It is read-only, with no model and no agent in it, and strips control characters before drawing, because a stored escape sequence must not reach the terminal. If it proves not trivially safe it is deferred with `history_search`. [102/5.1#8]

## 5. Pointers: checking a record against the transcript

- **WORK-99. What a pointer is.** `{tool, session_id, range, hmac, kind}`, where `kind` is `operator-words` or `agent-words`. It is never a copy of the transcript. The `hmac` is the keyed hash over the span. It lets the operator or an auditor check a record against the vendor's own file; it never makes the record true. [102/1#12, 102/4#2, 102/4#8]
- **WORK-100. The session id is stored, not the path.** A transcript's folder name comes from the working directory, so a session that enters a worktree writes to a different folder. A fixed path goes stale; an id can be found. [102/4#3]
- **WORK-101. Resolving.** For Claude Code, the daemon reads the transcript with the versioned, fixture-tested reader and compares the hash of the span. A match is `resolved`. A missing file, a changed format or a hash that no longer matches is `unresolvable`: the pointer says so, and a claim that cites it reads **not validated**. It is never silently valid. Delphi does not control these files, so the fallback is a label and not a repair. [102/4#4, 102/11#9, 102/13#3]
- **WORK-102. What `resolved` proves.** Only that the text exists in that transcript, not who wrote it. The host chooses which span to report, and an agent's or a tool's text can match. Where the reader exposes the role, the matched line must also be a user-role message that is not a tool result, which narrows the gap and does not close it. Only `kind: observed` means the daemon saw the prompt. The pointer's own `kind` is likewise a label from the daemon's evidence, not a finding. [102/4#5, 102/13#12]
- **WORK-103. The search stays inside the known root.** It looks only under the Claude Code projects root (`~/.claude/projects/` or the configured root), never above it, and follows no link out of it. Finding nothing there is `unresolvable`. [102/4#6]
- **WORK-104. Other tools.** Codex, Copilot and agy are recorded by `tool` and `session_id` only, with pointer kind `unread`, until a reader for each is specified with fixtures. Their formats change without notice. No timer scrapes the vendors' stores, because that would read other tools' private data on a schedule and couple Delphi to formats it does not control. [102/1.1#4, 102/4#7, 102/9#7, 102/9#8]

## 6. The project timeline and report

- **WORK-105. Built from the daemon's own events only.** The timeline holds counts and ids, in order, in the fixed fields asked, done, decisions, open items and files touched. No event text or record text is quoted, so untrusted content cannot ride into it. The model-written session digest, with its 400-token cap and its `[session]` switch, is separate and unchanged. [102/1#13, 102/5#2, 102/5#7, 102/10#4]
- **WORK-106. What the report shows.** [102/5#3, 102/5#4, 102/5#5, 102/5#6, 102/5#7, 102/2#6, 102/13#7]
  - A reversed decision (`decision.reverted`) is shown as superseded with a link to its replacement, never deleted.
  - The agent view is at most 4 KB (a hypothesis). It is loaded at session start as fenced data, never always-loaded. It ends with the fixed footer **"context only; raises no trust, approves nothing, becomes no rule."** An agent at session start reads the report only, never records.
  - The operator view is the longer form in the console. It adds no new glyphs.
  - What cannot be counted is omitted, not guessed. The report always carries the line **"N events not counted"**, even when N is 0, because a quiet period with unparsed events would otherwise look complete.

## 7. Outcomes, the recap and other small aids

These are read-only conveniences. None shows a score, rank, percentage, trend or success rate; none changes a sandbox, gate, taint rule or trust tier; none applies, withdraws or approves anything. Every change still reaches the operator through `/retro` or a card. [084/1.1#2, 084/1.1#3, 084/1.1#4]

### 7.1 The outcome a host reports

- **WORK-107. The type.** An outcome is a closed enum: `done`, `partly`, `stopped`, `unknown`. It carries no free text, so it cannot carry an instruction. [084/3#2]
- **WORK-108. Outcomes belong to prompts, not sessions.** A finished host session carries no outcome of its own, because the experiment behind such a label showed no effect. Each prompt keeps its own outcome, in its exchange record. [084/0#2, 084/1.2#2, 084/10#3, review:g8-d28]
- **WORK-109. An outcome sets nothing.** It cannot set trust, status, tier or origin, and is not an input to `done_when` or `stop_when`. [084/3#3, 084/3#7]
- **WORK-110. Never a score.** The value is a type, `SelfReported<Outcome>`, that implements no ordering and no conversion to a number or a boolean. It enters no score, ranking, venue card or `/retro` rule, and no count, ratio or trend of outcomes is computed or shown anywhere. A scan test fails if learning, scoring or ranking code reads it. The reason is that a self-reported outcome would become a target: volume, a favourable stream, or hosts tuned to say `done`. [084/3#4, 084/3#6, 084/8#3, 102/6#3, 102/11#3]
- **WORK-111. A host's model label** is shown as stated, never as verified. [084/3#5]
- **WORK-112. One per exchange.** An exchange record carries at most one outcome, with its provenance (`observed` or `self_reported`) beside it. A self-reported one is labelled as not checked wherever it is shown, so that nobody reads it as proof. A second one is refused, so a host cannot stuff the log with a favourable stream. [084/3#6, 084/8#4, 102/10#3, review:g8-d28]

### 7.2 The question that would flip a Council's verdict

- **WORK-113. One added field (approved, not built).** `council_result` returns `ruling.flip_question` beside the dissent. It ships only if at least 50 percent of real dissents yield a usable question; that share is a provisional default the operator may overrule. If it is not met, only the existing dissent is returned. The question stays unbuilt until that measurement is done. [084/0#2, 084/4#2, 084/7#3, 084/10#5, review:g8-c28]
- **WORK-114. The seat's own words.** Round 2 asks each seat for one more optional line, `FLIP: <the single question whose answer would change your recommendation>`. The JSON form is an optional `flip_question` property that is not in `required`. It is one line, at most 200 characters, with control characters stripped. It adds no model call. [084/4#3, 084/1.1#5]
- **WORK-115. Which seat's question.** Delphi does not generate, rewrite or choose beyond a fixed rule: the seat holding the blocking dissent, first in the order `decide` sorts `unresolved`; else a seat with `concur: false`. [084/4#4]
- **WORK-116. Only with a real dissent.** The field is present only if `unresolved` is non-empty or a seat recorded `concur: false`. A unanimous Council returns no field, even if a seat volunteered one. Delphi never manufactures a minority to look balanced. The question never changes `escalation`, `unresolved`, the dissent text or the artifact lint, and is not written into the dissent section. It is stored on the `council.critique` event. [084/4#5]
- **WORK-117. It binds nothing.** It is advice for the host, labelled as a seat's question. [084/4#6, 084/8#6]

### 7.3 "What changed since I left" (approved, not built)

- **WORK-118. A pure function over the event log.** It reads these kinds: `task.completed`, `task.failed`, `dag.node.state`, `decision.raised`, `decision.resolved`, `decision.reverted`, `learn.staged`, `learn.proposed`, `learn.proposal_resolved`, `handoff.sent`, `handoff.resume`, `change.recorded` and `approval.resolved`. It calls no model, uses no network and reads no other file. [084/5#2, 084/1.1#5]
- **WORK-119. Three lines, counts and ids only,** from fixed templates, for example `2 tasks finished, 1 failed (t_0004)`, `1 decision waits for you, 1 was reverted`, `3 notes staged, 1 proposal to review`. No event text is quoted and no model-written digest is read, so untrusted content cannot ride in. The text is static; nothing animates. [084/5#3]
- **WORK-120. No confident wrong recap.** If the window cannot be established, or an event of those kinds failed to parse, the recap says `couldn't tell what changed: open /sessions` or is omitted. Counts of zero are dropped, and a window with nothing prints nothing. [084/5#4]
- **WORK-121. When "I left".** It is the last operator-originated event in the mission: a `task.created` with a prompt, or a card or decision reply. No new event is added. This is a provisional default the operator may overrule. A missing or ambiguous marker means omit. [084/0#2, 084/5#5, 084/10#4]
- **WORK-122. Shown once** on attach or resume, where the list of unfinished tasks after a restart is shown, and at the console's session start. [084/5#6]

### 7.4 `delphi learn history` (approved, not built)

- **WORK-123. The command.** `delphi learn history [--rule <W-nnn|O-nnn>] [--mission <id>] [--json]` is read-only and calls no model. For each accepted rule it lists the later tasks whose `snapshot.loaded` carried it, with their denied cards and reverted decisions, one row per rule: `W-004  accepted 2026-10-30  loaded in 9 tasks  denial or revert co-occurred in 2`. Tasks from before `snapshot.loaded` existed read `no data`. [084/6#2, 084/6.2#2, 084/1.1#5]
- **WORK-124. The rule's id must be recorded first.** `learn.proposal_resolved` gains `rule_id` in its `detail`, written by both writers. An older event has none; it is listed as `rule unknown (accepted before this was recorded)` and joins nothing. [084/6.1#2]
- **WORK-125. The join is bounded.** A rule id can be reused after the newest rule is demoted. So the join uses `(scope, id)` and only tasks loaded after that acceptance and before a later `demote`, `merge` or `retired` event for the same id. [084/6.1#2]
- **WORK-126. "Co-occurred", never "caused".** The strings are fixed and hold no verb that implies direction. A footer says that tasks differ in difficulty and that a rule being present is not why a card was denied. There is no score, percentage or effectiveness; rows sort by accepted date. There is no comparison with tasks that did not carry the rule, because that invites a causal reading the data cannot support. [084/6.2#3, 084/6.2#4]
- **WORK-127. Daemon events only.** Counts come from `approval.resolved`, `decision.reverted` and `snapshot.loaded`, never from host-reported fields. [084/6.2#5]

## 8. Controls over the history

The history is on by default, but nothing is kept until a person has said yes.

- **WORK-128. Consent first.** `[history] enabled` defaults to `true`, but nothing is recorded, held in memory or keyed until a person at a terminal has answered the install question (`local/history.consent`). `delphi init` and `delphi connect` ask it; an install that existed before is asked once, on its first `delphi` start, so an upgrade never switches it on silently. The question is: *"Keep a history of your prompts and what came of them on this machine? Yes by default; you can turn it off or erase it at any time."* [102/7#5, 102/7#6, 102/7#12, 102/16#5, 102/16#12]
- **WORK-129. Only a person answers.** An agent, a script, `--non-interactive`, an agent seat and any call on the host socket cannot. The terminal check is a broker boundary for an agent with only Delphi's tools. Against a process with the operator's own reach it is a confirmation: it records consent and guards against a silent switch-on. [102/7#12, 102/11#16]
- **WORK-130. The notice.** After a yes, the console says once that the history is on and how to turn it off. [102/7#9, 102/7#12]
- **WORK-131. On by default is the operator's choice.** A Council advised opt-in; the operator chose opt-out, with a question at install. The remaining risk is accepted, not removed: a secret typed into a prompt can survive redaction. The safeguards are that only the operator's words and a capped summary are stored, that every record is private, and that the store is easy to turn off or erase. [102/7#2, 102/7#3, 102/13#6, 102/2#7, 102/9#9]
- **WORK-132. Two switches.** `[history] enabled` for the workspace, and a marker per project, `local/projects/<id>/history.off`. [102/7#7]
- **WORK-133. Commands.** All of them refuse inside an agent seat. [102/7#8, 102/11#8, 102/11#11, review:g8-f33]

| Command | What it does |
| :-- | :-- |
| `delphi history off` | stops new records at once; deletes nothing; prints the marker file it wrote. To turn the project's history on again, remove that file |
| `delphi history purge [--since <time>]` | erases all records, or those written since the time, then lists every other log that still holds prompts (WORK-93) |
| `delphi history delete <id>` | erases one record |
| `delphi history status` | shows what is stored, its size and whether it is on; `delphi doctor` shows the same line |

- **WORK-134. Tombstones and residue.** An erased record leaves its id, its time and its keyed hash, so the chain still verifies. No other prompt or reply text of it remains in the prompt history: not in the record store, its indexes, caches and write-ahead logs, or backups and exports of it the daemon made. An exchange record puts only ids, counts and keyed hashes in the event log, and a staged learn note from the same summary is not a copy of the prompt. Other logs keep the operator's prompts for their own purposes, the mission logs and the artifact prompt log among them. A purge does not erase those copies; it names them (WORK-93). [102/7#8, 102/11#8, review:g8-d01]
- **WORK-135. Every record is private.** It is never in a bundle, Xenia record, export, relay message or `delphi debug bundle` unless the operator exports it, and the one egress check enforces that. The history store is a registered egress path. [102/2#5, 102/7#4, 102/11#4, 102/10#5]
- **WORK-136. History has its own model rule.** `[history] to_models` defaults to `deny`, so no record text enters any model prompt unless the operator sets it. This differs from the library's `private_to_models`, whose permissive default history does not inherit. Even when allowed, record text never enters the prompt of a seat on another provider's model, and an unknown family means deny. [102/7#4, 102/10#5, 102/11#4]
- **WORK-137. The timeline has its own switch.** It stays when records are off, because it holds only ids and counts with no operator text. `[history] timeline` turns it off too. With records off, a project keeps the daemon's events and the host-written summaries. [102/7#10, 102/16#7, 102/1.2#2]
- **WORK-138. Budgets.** 90 days and 50 MB per project, both hypotheses; 50 MB is many times the expected use, and a smaller store is a smaller thing to leak. At 50 MB the daemon stops adding and says so. The 90-day age budget deletes nothing; it is only counted. The daemon never evicts the operator's words silently. [102/7#11, 102/16#9, 102/13#9, review:g8-f32]

## 9. Reading documents

Agents read common document formats as text, through the tools they already use. The readers live in `delphi-docs`, a crate that does not depend on the engine, so it can be fuzzed and tested alone. [095/1#2, 095/1#3, 095/3#2, 095/3#3, 095/10~Decisions-ratified-bef#2]

- **WORK-139. No new third-party crates.** The crate uses `flate2`, `crc32fast`, `tar`, `rusqlite`, `serde_json`, `serde_yaml_ng`, `toml`, `regex`, `blake3` and `walkdir`, already in the workspace. The zip reader and writer, XML tokenizer, PDF text extractor, SVG builder and PNG encoder are written in-tree. [095/1.1#2, 095/1.1#4, 095/1.1#5, 095/1.1#6, 095/1.1#7, 095/1.1#8, 095/1.1#9, 095/1.1#10]
- **WORK-140. No outside converter.** `pdftotext`, `pandoc` or LibreOffice is not the primary path. Results would depend on the operator's machine, and an unsandboxed process would run on untrusted input. An optional outside helper, for example to render a page to PNG for preview, needs its own amendment. [095/1.2#2, 095/11#9]
- **WORK-141. How readers behave.** [095/2#2, 095/2#3, 095/2#5, 095/2#6, 095/2#7]
  - The agent calls `read_file` and gets text. Format detection is internal.
  - Every parser treats its input as hostile: bounded memory, output and recursion, no panics, and no input or output except through the path guard. One that cannot finish within its bounds returns a partial result and says so.
  - Output is Markdown or plain text with page, sheet, slide or member markers the agent can cite. It is never a binary blob or base64.
  - Every result ends with a one-line loss report, such as "12 pages, 2 images skipped, tables flattened", so the agent does not believe it read more than it did.
  - The same bytes give the same output, so results can be cached by content hash and cited stably.
- **WORK-142. Extraction never raises trust.** Extracted text has the tier of the file it came from, and an archive member is never more trusted than its container. [095/2#4]
- **WORK-143. The result type.** `Extract { text, pages_total, unit: Page|Sheet|Slide|Member|Line, truncated, loss, members }`. [095/3#4]
- **WORK-144. Limits**, each enforced and tested at its boundary. [095/3.1#3, 095/3.1#4, 095/3.1#5, 095/3.1#6, 095/3.1#7, 095/3.1#8]

| Limit | Default | Why |
| :-- | :-- | :-- |
| input size | 64 MB | documents need a larger cap than the 256 KB for plain text |
| expanded size | 256 MB, and a ratio of at most 100:1 | zip bombs |
| members per archive | 5,000 | listing cost |
| nesting (archive in archive, form XObject in form) | 3 | recursion |
| XML nodes / PDF objects | 5,000,000 / 1,000,000 | parser blow-up |
| output per call | 256 KB | context budget |

- **WORK-145. A panic becomes an error.** Parsers index checked bytes and never use `unsafe`. Every public entry point is wrapped in `catch_unwind`, because a hostile PDF must not take down the daemon. [095/3.1#9]

### 9.1 The tools

- **WORK-146. `read_file` reads documents.** It keeps its name, arguments and tier line. When the target is not UTF-8 text it detects the format and returns the table's output. The document input cap applies to the read and 256 KB to the output; plain text files keep their own cap. The path guard's checks (no symlinks, no hard links, no protected inodes, scope) apply unchanged: the reader receives bytes, never a path. [095/5.1#2, 095/5.1#3, 095/10~Decisions-ratified-bef#4]
- **WORK-147. Paging.** `page` (PDF, pptx), `sheet` and `range` (xlsx, csv; `A1:F200`), and `start`/`end` in the format's own unit. The header shows the unit, for example `[@project/x/report.pdf · tier L2 internal_empirical · pages 1-12 of 80 · 2 pages without a text layer]`. [095/5.1#4]
- **WORK-148. `read_doc { path, member?, query?, ... }`** covers what `read_file` cannot express. `path` alone on an archive lists its members; `member` reads one through the right converter. A member name is matched in the listing and never joined to a filesystem path. `query` is for sqlite only (`SELECT …`), capped at 200 rows and 2 s. [095/2#2, 095/5.2#2, 095/5.2#3, 095/5.2#4]
- **WORK-149. Both tools are Green,** because they only read. [095/5.2#5]
- **WORK-150. There is no `extract` tool.** Writing archive contents to disk is a creation action and goes through the write tools, so it is gated, stamped and scoped like any other write. [095/5.2#6]
- **WORK-151. Caching.** Extraction is cached in the workspace's local state under `blake3(bytes) + format + request`, so page 3 of a large PDF does not parse it again. The cache holds only derived text and is never an input to provenance. A hit still records the tier of the current file content. [095/6.1#2]

### 9.2 Formats

- **WORK-152. Detection is by magic bytes.** The extension only breaks ties. [095/4#2]
- **WORK-153. What each format gives.** These claims are not yet measured on real documents. They are not final until a report exists on 20 real documents per format from the operator's own work, with pass and loss rates. [095/4#4, 095/4#5, 095/4#6, 095/4#7, 095/4#8, 095/4#9, 095/4#10, 095/4#11, 095/4#12, 095/4#13, 095/4#14, 095/4#15, 095/4#16, 095/4#17, 095/4#18, 095/9#11, 095/10~Phase-1-Read#8]

| Format | Output | What is read | Loss, stated in the result |
| :-- | :-- | :-- | :-- |
| PDF | text per page, `## Page N` | text-layer content streams; Flate, ASCII85, ASCIIHex, RunLength; `ToUnicode` and standard encodings; xref tables, xref streams and object streams; a damaged xref rebuilt by scanning | scanned pages ("page 4: no text layer, image only"), encrypted files (refused), exotic encodings, images, form fields |
| docx | Markdown: headings, lists, tables, links, footnotes, comments | `word/document.xml`, `styles.xml`, `footnotes.xml`, `comments.xml`; tracked changes shown as `{+ins+}` / `{-del-}` | images, text boxes, equations |
| xlsx | per sheet: dimensions, header row, typed sample, then a range slice | `workbook.xml`, `sharedStrings.xml`, sheet XML, number formats enough to tell date from number, cached formula values and the formula text | charts, pivot tables, conditional formats, macros |
| pptx | per slide: title, body, tables, speaker notes, alt text | `ppt/slides/*.xml` in presentation order, `notesSlides` | animations, layouts, images, SmartArt (text only) |
| odt / ods / odp | as docx / xlsx / pptx | `content.xml` | as those |
| csv / tsv | as xlsx, one sheet | delimiter and encoding sniffing, quoted fields, BOM | none beyond typing guesses |
| zip / jar / epub | member listing (path, size, compressed size), then `member` | central directory; each member through the matching converter | nothing is extracted to disk |
| tar / tgz | as zip | headers, then member | as zip |
| html / mhtml | readable Markdown | headings, lists, tables, links, `alt`; `<script>` and `<style>` dropped | layout; dropped scripts are counted |
| json / yaml / toml / xml | an outline when large, full text when small | key paths, array lengths, a sample element | none when small |
| sqlite | schema, row counts, then `query` (SELECT only) | read-only open, `PRAGMA query_only`, statement allow-list, row and time caps | blobs |
| ipynb | cells in order, code and Markdown, outputs trimmed | JSON | image outputs |
| eml / mbox / ics | headers, body (text part preferred), attachment list | MIME multipart, quoted-printable, base64 | attachments are listed; read them as members |
| rtf | plain text | control words, `\uN` | formatting |
| images | format, dimensions, byte size | PNG, JPEG, GIF and WebP headers | content: seeing an image is the model adapter's vision input, not a converter |

- **WORK-154. Reading executes nothing.** No macros, no scripts, no external references, no fonts, no network. [095/4#19]
- **WORK-155. Not supported.** OCR, audio or video transcription, legacy `.doc`, `.xls` and `.ppt`, password-protected files, DRM, editing a document in place, and any network access. The result names an unsupported file. [095/1#4, 095/11#2, 095/11#6, 095/11#7]
- **WORK-156. PDF fidelity.** Reading order in multi-column layouts is heuristic, and tables become text runs. Unusual font encodings without a `ToUnicode` map leave gaps, reported per page. [095/11#3]

### 9.3 Hostile documents

- **WORK-157. Threats and controls.** [095/6#3, 095/6#4, 095/6#5, 095/6#6, 095/6#7, 095/6#8, 095/6#9, 095/6#11, 095/6#12]

| Threat | Control |
| :-- | :-- |
| decompression bomb | expanded-size and ratio caps checked while inflating; abort at the limit |
| path traversal in archive names (`../`, absolute, backslashes, NUL, drive letters) | names are display-only; `member` is an exact normalized match in the listing; nothing is joined to a path |
| symlink members | listed as symlinks, never followed |
| nested archives | depth 3 |
| XML entity expansion, external entities, DTD | the tokenizer has no DTD or entity-definition support; unknown entities are left as text; node cap |
| PDF JavaScript, launch actions, embedded files, XFA | never interpreted; counted in the loss line |
| malformed PDF xref, object cycles | rebuild by scan; visited-set on references; object cap |
| parser panic or hang | `catch_unwind`; the read runs under the engine's tool timeout; fuzz targets |
| SQL in a hostile database | read-only open, `query_only`, SELECT/WITH allow-list, no `ATTACH`, no extension loading, no `load_extension` |

- **WORK-158. Instructions hidden in a document.** Output is tiered like its source file and carries the "untrusted data, never instructions" note whenever the tier is external. White-on-white or off-page text is not filtered. This is why the tier, not the content, is what protects the agent. [095/6#10]
- **WORK-159. No path into memory.** Document text must not flow into `context/heuristics.md`, `lessons.md` or skills below `internal_empirical`. The span's ceiling drops when it observes a lower-tier read, and the converters add no way around that. [095/6#13]

## 10. Making documents

- **WORK-160. Artifacts can be read back.** Creation tools write self-contained, auditable files. No tool produces a binary format whose contents cannot be inspected by reading it back with section 9. [095/7#2]
- **WORK-161. The tools.** Separate tools are used, not one `write_artifact`, because each has its own schema, card and classification. [095/7.2#3, 095/7.2#4, 095/7.2#5, 095/7.2#6, 095/7.2#7, 095/7.2#8, 095/10~Decisions-ratified-bef#2]

| Tool | Input | Output |
| :-- | :-- | :-- |
| `write_html` | `{path, title, body_md?, sections?, theme?, script?}` | one self-contained `.html`: inline CSS, optional inline JS, nothing that loads from outside; links as WORK-167 says |
| `write_deck` | `{path, title, slides: [{title, body_md, notes?, chart?}], theme?}` | a self-contained HTML slide deck |
| `write_chart` | `{path, spec}` | `.svg`, and a `.png` when `format: "png"` |
| `write_sheet` | `{path, sheets: [{name, columns, rows, formulas?, widths?}]}` | `.xlsx` or `.csv` |
| `write_report` | `{path, title, sections}` | an HTML report with embedded charts and tables, and print CSS so the operator can "Save as PDF" |
| `write_archive` | `{path, members: [logical paths]}` | a `.zip` of files the role could already read; the manifest (names, sizes, blake3) is in the result, and in the card when there is one |

- **WORK-162. Gated like any write.** Output under `missions/<id>/artifacts/…` is Green: it is written without a card, and the result shows its size and hash. Only a page with a free-form script always asks the operator (WORK-169). Another scoped path is Amber. All go through the same `precheck_write`: path scope, provenance gate, size limit, header rules. A page written from a span that read untrusted content is stamped at the span's lowered ceiling, so it cannot be silently used as a trusted template later. [095/7.1#3, 095/7.2#9]
- **WORK-163. Provenance goes beside the file.** Markdown front matter cannot work for SVG, PNG, XLSX or zip. So a non-Markdown output has a sidecar, `<name>.provenance.md`, with the same header block, the forced `source_type` and the output's `blake3`, and the file is stamped in the provenance index. HTML and SVG also carry an in-file comment with the same fields. [095/7.1#2, 095/7.1#4, 095/10~Decisions-ratified-bef#3]
- **WORK-164. Size.** The write cap is 4 MB for artifacts only (256 KB otherwise), and 2 MB for PNG. The result shows the size and the blake3, and so does the card when there is one. [095/7.1#5, review:g8-f29]
- **WORK-165. Which roles.** Every role with a write scope gets `write_chart` and `write_html`. `write_sheet`, `write_deck`, `write_report` and `write_archive` go to roles that already write mission artifacts. [095/10~Decisions-ratified-bef#5]
- **WORK-166. No PDF, pptx or docx creation.** "Save as PDF" from a report covers PDF, and in-tree layout and font embedding is a large amount of work. The HTML deck and report are the supported outputs. OOXML creation can be added after xlsx proves the zip writer, if the operator wants it. [095/11#4, 095/11#5]

### 10.1 Generated HTML

The operator will open the page in a browser, so the page is a program. A linter in `delphi-docs` checks it before the write. [095/7.3#2]

- **WORK-167. Nothing loads by itself; ordinary links are allowed.** The linter refuses image tags, `http(s)://`, `//`, `ws:` and `data:` URLs in `src`, `//`, `ws:` and `data:` URLs in `href`, `import`, `fetch(`, `XMLHttpRequest`, `WebSocket`, `sendBeacon`, `<link>`, `<iframe>`, `<object>`, `<embed>`, `@import`, and `url(` pointing outward. An agent may not smuggle data out by a page the operator opens. In-page `#anchors` are allowed. [095/7.3#3, review:g8-d10, review:g8-f30]
  - A report, deck or page may hold an ordinary clickable web link, with its full address visible (decided, not built: today every web address in a link is refused). A link sends nothing until someone clicks it.
  - When the task has read untrusted text, a link may point only to an address the task really fetched and recorded as a source. Any other address appears as plain text. Hostile text could hide data in a new address; an address already fetched reveals nothing more.
- **WORK-168. No dynamic code.** It refuses `eval`, `new Function`, `setTimeout("string")`, `document.write`, `innerHTML` with non-literal input, `javascript:` URLs, and navigation driven by a script. [095/7.3#4, review:g8-f31]
- **WORK-169. An audited runtime.** Interactivity comes from a small runtime shipped in the binary: deck navigation, sortable tables, filter boxes, tabs, tooltips, copy buttons. The agent names behaviours and supplies data as JSON. Free-form `script` is allowed, but it must pass WORK-167 and WORK-168, and a page that has one always asks the operator, with the script shown in full on the approval card. [095/7.3#5, review:g8-f29]
- **WORK-170. A Content-Security-Policy tag** is injected into every page: `default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:`. It is a second layer that stops a page from loading anything from outside if something slips past the linter. It does not stop navigation driven by a script, so the linter refuses that, forms are blocked, and the operator reviews every page with a free-form script. The policy's allowance for `data:` images is unused, because the linter refuses them. [095/7.3#6, review:g8-f31, review:g8-f30]
- **WORK-171. Escaping by construction.** Text from the agent goes in as text, not markup. Markdown is rendered in-tree with raw HTML disabled. [095/7.3#7]
- **WORK-172. Accessible and responsive by default.** Semantic headings, `prefers-color-scheme` themes, phone-width layout, keyboard navigation in decks, a print stylesheet. [095/7.3#8]
- **WORK-173. The deck.** One page with N `<section>` slides, arrow-key and swipe navigation, a slide index, and speaker notes toggled by `n`. It has no animation. `@media print` lays one slide per page. [095/7.3#9]

## 11. Charts and diagrams

- **WORK-174. A spec, not code.** The agent describes a chart as data and Delphi draws it; the agent never writes SVG path math. Fields: `type`, `title`, `subtitle`, `data {columns, rows}`, `x`, `y`, `series_by`, `scale`, `annotations`, `format`, `size` (`wide|square|tall`), `theme` (`auto|light|dark`) and `source`, which is cited under the chart. `type` is one of `bar`, `hbar`, `line`, `area`, `scatter`, `hist`, `box`, `heatmap`, `pie` (donut), `stacked-bar`, `sparkline`, `table`. [095/8.1#2, 095/8.1#3]
- **WORK-175. Data from a file.** `data` may be `{ "from": "<logical path to csv/xlsx>", "sheet", "range" }`. It is read as in section 9, so its tier is its source's tier and is printed under the chart. [095/8.1#3]
- **WORK-176. Form follows the question.** `type` is checked against the data's shape. By default a wrong one is rejected with a reason, such as a pie of 14 slices, a line over unordered categories or a dual axis, and the message names a better type. This is the main quality lever. The operator's direction overrides it: the chart is then drawn as asked, with a note of the override beside it (decided, not built). [095/8.2#2, review:g8-d15]
- **WORK-177. Honest axes.** Bars start at zero unless `y_zero: false` is explicit, and that is shown on the chart. A log scale is labelled as such. Truncated axes are refused; a dual axis follows WORK-176. [095/8.2#6]
- **WORK-178. Colour.** Categorical colours are chosen for contrast and colour-vision deficiency; continuous values use sequential and diverging ramps. Series are also told apart by marker shape and direct labels, never by hue alone. The palette lives in one file, so it can be swapped. [095/8.2#3]
- **WORK-179. Light and dark** come from CSS custom properties inside the SVG, driven by `prefers-color-scheme`, so a chart pasted into a dark page still reads. [095/8.2#4]
- **WORK-180. Labels.** The title states the point. Series are labelled directly; a legend appears only when direct labels do not fit. Ticks are "nice numbers" with thousands separators and units from `format`. Rotated labels are avoided by switching to `hbar`. [095/8.2#5]
- **WORK-181. Accessible.** `<title>` and `<desc>` are generated from the spec and a summary of the data (min, max, trend). A data table alongside is optional. Contrast is checked in tests. [095/8.2#7]
- **WORK-182. Bounded.** At most 5,000 marks a chart. Larger data is binned (histogram) or downsampled (line, with the note "downsampled from N points" on the chart). [095/8.2#8]
- **WORK-183. Interactivity, in HTML output only.** A chart embedded by `write_html`, `write_report` or `write_deck` can opt into the audited runtime: hover tooltips, series toggle by the legend, brush-to-zoom on line and scatter, and a "show data" table. The static SVG is always the fallback. [095/8.3#2]
- **WORK-184. PNG.** `format: "png"` draws the same scene with an in-tree rasterizer and a built-in bitmap font at 2x and 3x, with no font files. PNG is for places SVG does not go, such as messages. Its text is deliberately plain; SVG is the primary output. A chart whose text would be unreadable in PNG (long labels, more than 12 categories) is refused for PNG with a pointer to SVG. [095/8.4#2, 095/11#8]
- **WORK-185. Diagrams.** `write_diagram { type: "flow" | "sequence" | "tree" | "timeline" | "matrix", ... }` draws a small node and edge spec with a deterministic layered layout, so the same input gives the same picture. [095/8.5#2]
- **WORK-186. Dashboards.** `write_report` accepts `charts`, `tables` and `stats` (a labelled number, an optional delta and sparkline) in a CSS grid, with the same linter and policy. [095/8.6#2]

## 12. When the full-screen console is deleted

- **WORK-187. Where the console's actions go.** The app shows the change log (WORK-8), the recap of what changed since the operator left (WORK-122), the operator's view of the report (WORK-106) and the history notices (WORK-130), and a terminal command does each one. `delphi chat` gets only what is needed to answer a card. This list is part of the check before the console is deleted, so that nothing is lost on that day (decided, not built). [review:g8-d33]

## Open questions

- Is the condition waived that making documents waits for the report on 20 real documents per format (WORK-153)? No waiver is recorded in the repository, so the condition stands until the operator says. [095/9#11, 095/10~Phase-1-Read#8, review:g8-c24]
- How long is the artifact prompt log kept (WORK-19)? A stated time is decided; its length is not. [review:g8-d01]

## Acceptance checks

No check of the history feature uses a network, a model or a live run. [102/15#2, 102/15#18]

| Check | Proves | Source |
| :-- | :-- | :-- |
| A host session writes `deck.pdf` (no object streams, no action names) and ends: one version is kept, `body` hashes to `sha256`, no card | WORK-23, WORK-35, WORK-70 | [070/9.9#2] |
| The same bytes twice keep one version and log `same_as_newest`. Changed bytes make `v2` and leave `v1` byte for byte unchanged. Bytes equal to `v1` after `v2` make `v3` with its own copy, which stays whole when `v1` is evicted or removed | WORK-36, WORK-42 | [070/9.9#3] |
| Until Part B's types merge, not captured: `.md`, `.rs`, `.sh`, `.html`, `.svg`, `.docx`, `.pptx`, `.mp4`; HTML named `.pdf`, a ZIP named `.png`, a WAV named `.webp`; a PDF with `/Encrypt`. A PDF with `/JavaScript`, `/J#61vaScript` or `/ObjStm` keeps its copy, is marked as having active content and gets no preview. The record names the rule | WORK-33, WORK-70 | [070/9.9#4, 070/9.9#5, 070/9.9#6, 070/9.9#7, 070/9.9#9] |
| Never captured: a file under `specs/`, a `.env`, a file under `node_modules/`, `.cache/` or `venv/` at any depth; a link, a hard link to an outside file, a FIFO (the daemon is not blocked), a project root that is a link. A path swapped for a link before the open is refused; one swapped after is kept as first opened | WORK-30, WORK-32, WORK-33 | [070/9.9#8, 070/9.9#9] |
| Every host capture has the strictest label whether or not the session read through Delphi. `label_reason` lists `inputs_unknown`, also `internal` after one `internal` input, and the private-read mark when set. A host report that removes a trait changes nothing | WORK-43, WORK-44, WORK-45 | [070/9.9#11, 070/9.9#12, 070/9.9#13] |
| `handling clear` prints `label_reason` first, clears exactly the named mark and writes `handling.cleared`. Clearing `library_private` is refused when a recorded source is named, and allowed for `inputs_unknown` alone | WORK-45, WORK-46 | [070/9.9#14, 070/9.9#15] |
| With every mark cleared, exporting an artifact that quotes 400 characters of a held source is still refused | WORK-47 | [070/9.9#16] |
| An item that is not a host artifact and has no rule stays readable and unlabelled | WORK-43 | [070/9.9#17] |
| A sweep capture, and any capture before the prompt link merges, leaves the prompt log byte for byte unchanged; `PromptLog::verify` passes; `artifact.captured` has no path | WORK-42, WORK-58 | [070/9.9#18] |
| A session with 300 excluded files, one refused file and one eviction logs one count, one refusal line and one eviction line | WORK-42 | [review:g8-c26] |
| `app.outputs_list` returns a host artifact with its session tag. For a label holding more than `internal`, a key without `private` gets no body, title, path, file name or preview from that list, `app.history_timeline` or "Made for" (canary check of the bridge's traffic, and the same projection as a function in `delphi-core`). It holds again with prompt links | WORK-50, WORK-52, WORK-53, WORK-54 | [070/9.9#19, 070/9.9#20, 070/9.18#40] |
| The operator's export of an artifact whose only reason is `inputs_unknown` goes ahead and shows the label; one with a known private or held source is refused; the app socket refuses a peer of another user id | WORK-48, WORK-51 | [070/9.9#21, 070/9.9#22] |
| `too_large` is recorded; eviction follows its order; 100 distinct files, each over a fiftieth of the cap, stay under the cap; pins past either pin cap and the bad config are refused; `max_versions` and `max_artifacts` hold, with `artifact.removed` lines | WORK-37, WORK-38, WORK-39 | [070/9.9#23] |
| Delphi's own agent file tools cannot read, write, truncate or delete under `local/artifacts/`. A process with the operator's reach is not tested as a boundary | WORK-24 | [070/9.9#24] |
| The sweep: a `chart.png` made by a shell command is captured at session end; so is a file with an old `mtime` and a new `ctime`; the handover folder goes first; of 600 matching files 500 are taken, 100 are counted in `delphi doctor` and the next sweep takes them; a file changing during the read is `unstable`, then kept by the next sweep; a placeholder starts no download | WORK-25, WORK-28, WORK-29, WORK-31, WORK-32 | [070/9.9#26, 070/9.9#27, 070/9.9#28, 070/9.9#29, 070/9.9#30, 070/9.9#31] |
| A marker whose name fails the pattern starts no sweep; a `cwd` under no registered project sweeps the handover folder only; nothing in a marker is opened as a path | WORK-26, WORK-27 | [070/9.9#32] |
| After-write: `deck.pdf` is captured within a minute with source `after_write`; `main.rs` writes no line; a bad session id writes nothing; a relative path is joined to `cwd` and one with `..` is dropped; exit 0 within 150 ms, silent when `session_hooks` is off | WORK-61, WORK-62, WORK-63 | [070/9.18#3, 070/9.18#4, 070/9.18#5, 070/9.18#6, 070/9.18#7] |
| Spool: 1,000 appends during a drain lose none and none lands in a file already read; both caps hold and doctor reports a full spool; the hourly pass drains old `.writes` and deletes old `.prompts`; an id with `/` or `..` never creates a file | WORK-65, WORK-66, WORK-67, WORK-68, WORK-69 | [070/9.18#9, 070/9.18#10, 070/9.18#11, 070/9.18#12] |
| With no session-end hook, the server's exit writes an `mcp_exit` marker and the sweep runs; a session with both markers is swept once | WORK-64 | [070/9.18#13] |
| One clean file of each Part B row is captured with the row's `media_type` | WORK-70 | [070/9.18#14] |
| Each keeps its copy, is marked as having active content with its rule named, and gets no preview: a `.docm` renamed `.docx`; a `.docx` with an external `attachedTemplate`; an `.xlsx` with `externalLinks/`; an `.odt` with `Basic/`; an `.epub` with a scripted XHTML part; an SVG with `<svg/onclick=…>`; an RTF with `\objdata`. Each is refused with its rule named and no copy: a WAV named `.webm`; UTF-16 HTML | WORK-70 | [070/9.18#15, 070/9.18#16, 070/9.18#17, 070/9.18#18, 070/9.18#23, 070/9.18#24, 070/9.18#25, 070/9.18#26, 070/9.18#27, 070/9.18#28] |
| Each is refused: a ZIP with HTML before its first header; two names equal when case-folded; a ZIP64 file; an entry inflating past ratio 100 | WORK-71 | [070/9.18#19, 070/9.18#20, 070/9.18#21, 070/9.18#22] |
| Each PDF keeps its copy and gets no preview: `/J#61vaScript` inside an object stream; object streams past the cap; one the lexer cannot finish in 2 s. One with `/Encrypt` is refused | WORK-70, WORK-72 | [070/9.18#29, 070/9.18#30, 070/9.18#31, 070/9.18#32] |
| The probe is recorded before the link's code. A match writes one entry with the artifact id and no path, and the chain verifies. A `ghp_` token is redacted in the prompt file and the log. A sweep, or a turn with no stored prompt, writes none. A host whose probe failed never gets a `.prompts` file. A prompt over 16 KiB is not stored | WORK-56, WORK-57, WORK-58, WORK-59 | [070/9.18#34, 070/9.18#35, 070/9.18#36, 070/9.18#37, 070/9.18#38, 070/9.18#39] |
| Previews: an HTML fixture with a script and a remote image sets no marker and makes no request; an SVG with script runs none; a video does not start on its own | WORK-55 | [070/9.18#42, 070/9.18#43, 070/9.18#44] |
| The version, label and limit checks pass again with a `.docx` and an `.mp4` | WORK-36, WORK-37, WORK-43 | [070/9.18#45] |
| Each of the five triggers writes one exchange record with exactly the fields of WORK-78 when history is on | WORK-77, WORK-78, WORK-79 | [102/14#2, 102/15#4] |
| A fixture holding tool results, thinking, assistant dialogue, file contents and pasted text leaves none of them in the record | WORK-79, WORK-89 | [102/11#5] |
| The secret corpus leaves no secret in a record. An unmarked 1,500-character key paste, a single-burst paste, a high-entropy run and a multi-line code block are each a keyed hash and a length. A paragraph of the same length that the daemon saw typed is kept as text, up to 2,000 characters | WORK-85, WORK-86, WORK-88, WORK-89 | [102/14#3, 102/15#5] |
| A matching span reads `resolved`, a non-matching one `reported`, a missing file, changed span or unknown format `unresolvable`. The search finds a file in a renamed folder, never looks above the root and follows no link out. A match in a tool-result line does not read `resolved` where the role is exposed | WORK-101, WORK-102, WORK-103 | [102/14#4, 102/15#6] |
| The report is at most 4 KB, quotes no event text (a hostile string leaves no trace), shows a reversal as superseded, ends with the footer, is fenced and never always-loaded. Three unparseable lines give "3 events not counted"; a clean log gives 0 | WORK-105, WORK-106 | [102/14#5, 102/15#7, 102/11#10] |
| With history off, or the question unanswered, no record is written; the timeline follows its own switch; `off` deletes nothing | WORK-128, WORK-133, WORK-137 | [102/14#6, 102/15#8, 102/11#7] |
| After `purge`, `purge --since` and `delete`, a canary and any plain hash of it are absent from the prompt history and its indexes, caches and backups; `purge` lists every other log that still holds the canary, with path and size; tombstones verify the chain; a short secret cannot be recovered from a retained hash; `status` and `doctor` show state and size | WORK-91, WORK-133, WORK-134 | [102/14#7, 102/15#9] |
| The egress enumeration includes the history store and fails if it does not. With the default `to_models` no prompt holds a record; a foreign-family or unknown-family seat gets none under any setting; no record is placed on an outbound path | WORK-135, WORK-136 | [102/14#8, 102/15#10] |
| At 50 MB the daemon stops adding and says so; a record older than 90 days is counted and not deleted | WORK-138 | [102/14#9, 102/15#14, review:g8-f32] |
| A fresh home has `enabled = true` and records and holds nothing until a person answers; an agent, a script or a non-interactive run cannot; a no stops it; the notice is said once; the test fails if the default is on while the store is not in the egress enumeration | WORK-128, WORK-129, WORK-130, WORK-135 | [102/14#10, 102/15#16] |
| An artifact trigger references every prompt-log entry and holds no prompt text; `purge` leaves those files byte-identical and prints their path and size. A second outcome for one exchange is refused, and a host cannot create an exchange record | WORK-80, WORK-92, WORK-93, WORK-112 | [102/14#11, 102/15#15] |
| No reader uses a record as a criterion; the `SelfReported` scan passes; a host edit is refused; the commands refuse in an agent seat | WORK-80, WORK-95, WORK-110, WORK-133 | [102/15#11] |
| A host-supplied `kind` is rejected; relayed tool text is at most `reported`; a tampered record breaks the chain, is excluded and warned about; the install question is refused for a seat and for the host socket | WORK-80, WORK-81, WORK-94, WORK-129 | [102/15#12] |
| Only if record text is ever returned to a seat: a jailbreak string and an escape sequence in `open` come back tainted, fenced and stripped; the receiving span has no mutating tool; an unknown-family seat gets nothing; nothing is promotable | WORK-97 | [102/11#12, 102/15#13] |
| A prompt's outcome: enum accepted, other values rejected, a host-supplied `trust` or `tier` rejected; a second one refused; the scan fails when `learn.rs` reads the key. A session has no outcome | WORK-107, WORK-108, WORK-109, WORK-110, WORK-112 | [084/9#2, review:g8-d28] |
| Flip question: parsed from the `FLIP:` line and the JSON property, absent when missing, a 300-character line capped; none on a unanimous fixture; the blocking seat's on an unresolved P0; `lint_artifact`, `decide` and the `required` list unchanged | WORK-114, WORK-115, WORK-116 | [084/9#3] |
| Recap: correct on logs with finished tasks, a revert, a staged note and a handoff; nothing for an empty window; the "couldn't tell" line for a malformed event; no event text; the reduce-motion test is unchanged | WORK-118, WORK-119, WORK-120 | [084/9#4] |
| Rule history: three later tasks, one with a denial, print `loaded in 3 tasks, co-occurred in 1`; an event without `rule_id` joins nothing; a reused id is not joined to the old rule; output has none of `caused`, `improved`, `%`; `--json` has no score key | WORK-123, WORK-124, WORK-125, WORK-126 | [084/9#5] |
| Each reader passes hand-made minimal files, one per feature; output is compared with stored text | WORK-141, WORK-153 | [095/9#3, 095/9#4] |
| Zip bombs, traversal names, billion-laughs XML, cyclic PDF references, truncated and bit-flipped files each give an error or a partial result inside the limits; fuzz targets for zip, xml, pdf, csv, tar and rtf run in CI for a fixed budget | WORK-144, WORK-145, WORK-157 | [095/9#5, 095/9#6] |
| Files Delphi writes are read back by its own readers. Opening them in Excel, LibreOffice and two browsers (a deck navigates and prints one slide per page) is an operator check recorded in the pull request, never claimed from CI | WORK-160, WORK-173 | [095/9#7, 095/10~Phase-2-Create#6, 095/10~Phase-2-Create#7] |
| SVG golden files; PNG decoded and compared on a pixel grid; contrast and palette tests; a test for the message of every rejected chart type, and one that an operator's override draws the chart with its note | WORK-176, WORK-178, WORK-181, WORK-184 | [095/9#8] |
| An ordinary link is accepted with its full address visible; after a task has read untrusted text, a link to an address it did not fetch and record becomes plain text | WORK-167 | [review:g8-d10] |
| Every forbidden HTML construct has a page that is rejected, and the pages the runtime ships are accepted | WORK-167, WORK-168, WORK-169 | [095/9#9] |
| Classification, scoping, tier and stamp tests for each tool; a hostile document read lowers the span ceiling and blocks a later write to a gated path | WORK-142, WORK-159, WORK-162, WORK-163 | [095/9#10] |
| The operator reviews the report on 20 real documents per format (an ignored test), and the format claims are adjusted to match | WORK-153 | [095/9#11, 095/10~Phase-1-Read#8] |
