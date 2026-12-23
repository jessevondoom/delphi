---
id: rewrite-app-actions
title: "The app's other actions and hardening"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, app]
---

# The app's other actions and hardening

The desktop app does more than answer cards and send turns. From it the operator can also answer the decisions agents raise, start and follow a Council, read their own history and notebook, export a mission, pin and save replies, resume work handed over from another tool, review rules and held research, and ask for or stop research. This chapter covers those actions and the hardening under all of them. The basic actions (answering a card, sending a turn, stopping work) are in "Driving work from the app".

Four parts work together:

- The **window** is the web page the operator sees. It is the least trusted part: it draws text from agents, hosts and web pages.
- The **bridge** is the app's Rust side. It holds the app's connection, issues nonces, receives dropped files and writes exports.
- The **daemon** does the work and keeps the records. It decides whether a call is allowed.
- The **console** is the older terminal interface. Most actions here are the app's version of something the console already did; the console's method is called the **twin**.

Terms used throughout:

- A **method** is one named call on the daemon's app socket, such as `app.export`.
- A **key** is the app's paired credential. A **grant** is a named list of methods that a key may call.
- The **gate file** is `crates/delphi/tests/app_grants.toml`, which lists every grant and its methods.
- The **content hash** is a hash the daemon computes over an item and sends with it.
- A **bound act** is an act that must send back the hash of what was drawn.
- A **nonce** is a one-time value the bridge issues for one drawn item or form.
- The **driver seat** is the claim that one console holds on a workspace. No app method needs it.

## What every action obeys

- **ACT-1. One method for each act, and it does what the console does.** Each `app.*` method calls its console twin's engine path and records `by: "app:<key name>"` on the engine's event. The app gets no console token and there is no generic pass-through. A single `app.console_call` would show one row in the gate file for many acts, and would let a console method's parameters (paths, `cwd`, free text) reach the app unreviewed. The app does not drive a hidden `delphi chat` either: that would need a process start for each act, use text parsing as the interface, and give answers from a terminal nobody saw. [138b/2.1#2, 138b/1.1#4, 138b/1.3#3, 138b/1.3#4, 138b/1.3#5]
- **ACT-2. What a method may take.** A method takes only ids, content hashes, fixed words, and text typed into an app form. It never takes a path, a folder, Markdown or a label from the window. Where the console method takes a path, the daemon maps an id to it, uses the mission's own folder, or the bridge supplies the path from a native file drop. Every id is checked against its form (a fixed alphabet and length) before use. [138b/2.1#2, 138b/3#37]
- **ACT-3. One grant each, checked at every call.** Each method is listed under exactly one grant, in `GRANTS` in code and in the gate file. The key's grants are read again at every call, so a key revoked between two calls on one open connection is refused at the second. Each call writes `app.request` with the key's name, the method, the ids and the outcome, and never any text. [138b/2.1#3, 138b/5#2]
- **ACT-4. The app socket accepts exactly what the gate file lists.** A method in one and not in the other, either way, fails the test. This is an equality, not a deny list. A change to the gate file is merged by the operator at a terminal; see "Merging to main". [138b/1.1#5, 138b/3#30, 138b/3#43, 138b/3#45, 138b/5#4]
- **ACT-5. A body is read by its own method.** A view that shows an item's body (a handoff, a rule, a lesson, a held research entry, a setting proposal, a decision) reads it through a named method with one grant. A body that can quote the operator's words is under `private`. Lists under `read` carry only kinds, ids, ages, counts and fixed labels built by the daemon. [138b/2.1#4, 138b/3#8, 138b/3#32]
- **ACT-6. Reads start nothing.** A read added for the app never starts a model call, a job or a write. Where the console's read does (`decision.list` starts a brief for each plain card decision), the app gets its own read without that effect. [138b/2.1#6, 138b/6#5]
- **ACT-7. An act is bound to what was shown.** An act that turns agent, host or page content into a rule, an index entry, a setting, a task, a notebook entry or an answer sends the content hash back. The daemon refuses it when the item has changed. The daemon computes the hash; the window never does. [138b/2.1#7, 138b/3#34]
- **ACT-8. An item shown in part cannot be acted on.** The view draws every field the hash covers, or marks each cut. While anything is cut the act's button stays disabled until "Show all" has shown the item whole. [138b/2.1#7, 138b/5#25]
- **ACT-9. Choosing something does not make the operator its author.** A pin, a save, a resumed handoff, a dropped file, and anything later ingested from them, keep the source's most-tainted, lowest-trust level and its attribution: the role, the host, the page, or "a file dropped on the app". The operator's choice is recorded apart, as `selected_by: app:<key name>` with the time. Nothing the daemon writes for these actions carries `author: operator` for content the operator did not type. No action here raises trust or taint. [138b/2.1#8, 138b/3#35, 138b/3#41]
- **ACT-10. Text the operator did not type is drawn inert.** Every such string goes through `inertBridge` and is drawn as text nodes, in every view. It never becomes markup, a link that calls a command, or the text of an answer, a turn or a setting. The one exception for the composer is a checked citation (ACT-49). [138b/2.1#10, 138b/3#42]
- **ACT-11. Acting commands have named buttons.** Every acting command is called only from its named button, which `app/test/call-sites.test.ts` checks. [138b/2.1#11]
- **ACT-12. Motion and older daemons.** Every view obeys reduce motion. When the daemon lacks a method, the view says "this daemon must be updated for this" and shows no button. [138b/2.1#12]
- **ACT-13. No method here is reachable by an agent that has only Delphi's tools**, or by a model seat in either sandbox. No Delphi tool, bridge method or token leads to one. This is a boundary. [138b/3#31, 138b/5#2]
- **ACT-14. Local only.** Everything here is the app talking to a daemon on this machine over the app socket. There is no new remote channel, and nothing is answered from off the machine. [138b/1.1#3, 138b/3#44]
- **ACT-15. No extra local defence.** There is no arming step, no daemon dialog and no typed code before an answer: the app does not defend beyond what the host agent does. [138b/1.1#2]
- **ACT-16. No claim that a human acted.** Nothing here proves that the operator typed a string or clicked a button. The call-site test raises the cost of a scripted act in the main window. It does not authenticate one. The half-second guard is protection against misclicks only. [138b/1.1#6, 138b/3#38, review:g7-d14]
- **ACT-17. New reach.** These actions add one place where the app writes data out, the bridge's write of the daemon-built export. They add no new place that starts a process. [138b/3#12]

## The nonce and the half-second wait

An act tied to shown content (an answer, the acceptance of a rule, a ratification) needs a nonce, so that it needs a drawn item and a short wait. A reject, a discard, a dismiss and the validator's pass need none. The table in ACT-23 says which method needs one. [review:g7-c06]

- **ACT-18. Issue.** When a view draws an item that can be acted on, or opens a form that needs one, it asks the bridge for a nonce bound to the item's id and content hash, or to the form. The bridge keeps 128 random bits in memory with the id, the hash and the time, and never puts them on disk or in a log. [138b/2.5#7, 138b/2.1#9]
- **ACT-19. Refusal.** The bridge refuses the act when the nonce is unknown, already used, issued for another item or hash, past the item's deadline, or issued less than 500 ms before. A nonce is used once. For an item with no deadline, a nonce lives one hour by default. [138b/2.5#8, 138b/2.1#9, review:g7-f14]
- **ACT-20. The daemon never sees it.** The bridge checks the nonce and strips it before the call. The daemon binds by the content hash instead. [138b/2.1#9, 138b/2.5#8]
- **ACT-21. Layout changes start the wait again.** `guard_rearm {item}` voids an item's nonce and issues a new one after a change such as a tick or "Show all". [138b/2.5#8]
- **ACT-22. What it is worth.** The nonce and its wait protect against misclicks. They are not a boundary. Code running in the main window can ask for a nonce and wait. It moves the 500 ms guard out of the view's reach, but does not prove a human clicked, and the daemon cannot tell. [138b/2.5#9, 138b/3#38, review:g7-d14]
- **ACT-115. The half-second guard is on every button,** for routine acts as well as approvals: a button works only 500 ms after it is drawn. The reason: it stops a click from landing on the wrong item when the screen moves. During that time the button is shown as not ready, so that an early click is not lost without a sign (decided, not built). [review:g7-d14]

## Grants and methods

### Which method is under which grant

- **ACT-23.** The table gives each method's grant and whether it needs a nonce. [review:g7-c04, review:g7-c06, review:g7-c07, review:g7-d07]

| Method | Grant | Nonce | What it is |
| :-- | :-- | :-- | :-- |
| `app.owed_list`, `app.handoff_list`, `app.missions_list`, `org.view` | `read` | no | lists with no bodies |
| `app.settings_get` | `read` | no | the values `/settings` shows, and a count of waiting proposals |
| `app.research_running` | `read` | no | running research by id, age and state; no topic |
| `app.research_ask`, `app.research_continue` | `request` | no | start research |
| `app.research_cancel` | `request` | no | stops one run |
| `history.view`, `app.notes_get`, `app.session_context`, `app.handoff_get`, `app.decision_get`, `app.rules_list`, `app.pending_list` | `private` | no | private reads, with the daemon's hash where an act follows |
| `app.setting_proposals` (approved, not built) | `private` | no | private read |
| `app.export` | `private` | yes | the daemon-built export |
| `app.decision_resolve`, `app.digest_answer` | `answer` | yes | answers, bound by hash |
| `app.digest_review` | `review` | yes | starts a capture, moves memory or changes validation |
| `app.retro_accept`, `app.pending_ratify` | `review` | yes | write rules or the index, bound by hash |
| `app.retro_reject`, `app.pending_pass`, `app.pending_discard` | `review` | no | the other review acts |
| `app.lesson_teach` | `review` | yes | the operator's own lesson |
| `app.lesson_unteach` | `review` | no | withdraws one lesson |
| `app.decisions_review` | `review` | yes | answers a provisional decision, bound by hash |
| `app.agent_quarantine`, and lifting a quarantine (decided, not built) | `review` | no; one confirm | puts a role in quarantine, or lifts it |
| `app.council_start`, `app.council_follow` | `control` | no | start work |
| `app.build_start` (approved, not built) | `control` | no | starts a build that is not optimistic |
| `app.session_new`, `app.mission_open`, `app.recovery_resume` | `control` | yes | start or change work, bound by hash |
| `app.handoff_resume` | `control` | yes | starts work from host content |
| `app.recovery_pause` | `control` | no | leaves tasks paused |
| `app.notes_pin`, `app.kb_save` | `control` | yes, for a reply or passage | records the operator's selection |
| `app.settings_set`, `app.settings_accept` (approved, not built) | `settings` | yes | change a setting where the change does not widen; a widening change goes through `ratify` (ACT-95) |
| `app.settings_dismiss`, `app.session_solo` (approved, not built) | `settings` | no | dismiss a proposal; turn solo mode on, while turning it off goes through `ratify` (ACT-95) |

[138b/3#4, 138b/3#5, 138b/3#6, 138b/3#8, 138b/3#9, 138b/3#10, 138b/3#15, 138b/3#16, 138b/3#17, 138b/3#18, 138b/3#19, 138b/3#20, 138b/3#21, 138b/3#22, 138b/3#23, 138b/3#24, 138b/3#25, 138b/3#26, 138b/3#27, 138b/16.1#11, 138b/17.1#22, 138b/18.1#54, 138b/18.2#31, 138b/18.2#32, 138b/18.2#33, 138b/18.2#34]

### How a key gets a grant

- **ACT-24. Three added grants.** `private`, `settings` and `review` go beyond `read`, `request`, `answer` and `control`. No existing key gains any of them by an upgrade. A code approved at a terminal offers the same set as pairing from the terminal ("The app's boundary, key and grants", APPB-41 and APPB-49; decided, not built: today a code gives none of the three). `settings` is approved, not built. [138b/3#3, 138b/3#7, 138b/9#5, review:g7-d04]
- **ACT-25. `settings` and `review`** are given without a question where the carrier guards the key, when the operator pairs from a terminal or approves a code there (by code: decided, not built). Otherwise `delphi app grant <name> settings|review` gives them. [138b/3#7, 138b/9#5, 138b/15#2, review:g7-d04]
- **ACT-26. `private`** covers the operator's private records and every body that can quote the operator. Pairing at a terminal, by `delphi app` or by approving a code (by code: decided, not built), offers it with an explicit question whose default is yes, only where the carrier guards the key. It can be declined. `delphi app grant <name> private` gives it to any key. It is named `private`, not `private-read`, so that it is not confused with the existing `delphi private-read` command. [138b/3#4, 138b/3#7, 138b/9#6]
- **ACT-27. When `private` causes friction.** The operator may roll its methods back into `control` (not `read`), by an amendment, in either of these cases: they must re-pair or re-grant to read History, the notebook or a decision more than about once a week; or `delphi app log --stats` shows more than about five `private` refusals a week from views they opened. Background refreshes are not counted. [138b/9#6]

A key that already holds `read`, `request`, `answer` or `control` gains the methods listed under that grant when Delphi is upgraded. [138b/3#11, 138b/18.2#29]

### The driver seat

- **ACT-28. No app method needs the seat.** The app never drives ("Driving work from the app"), so no `app.*` method is on `seat::SEAT_ONLY` or `seat::FENCED`, and none is refused because a console holds the seat. [138b/2.1#5, 138b/18.2#18, 138b/18.2#20, review:g7-c04]

## What waits on the operator

### The list

- **ACT-29. Everything owed is listed.** Beside waiting cards, needs-you lists proposals waiting for `/ratify`, proposed rules waiting for `/retro`, staged learn notes, every open decision an agent raised, and every open digest item. Raised decisions have the kinds `spec`, `question`, `council`, `release` and `budget`. Digest items are claim reviews, staged notes, provisional memory notes, acquisitions, consolidation proposals and the accept-all card, whose ids begin `accept-all-`. [138b/2.2#24]
- **ACT-30. The list holds no text.** `app.owed_list` returns each item's kind, id, age, count and a fixed label such as "decision: release" or "proposed rule for builder". It returns no title, summary or body, since those can quote the operator or an agent. [138b/2.2#24]
- **ACT-31. Each item says where to act.** An item has an answer button, a review view, or the exact command as copyable text. Ids in a copyable command are checked against their form and shell-quoted. An id that fails the check is shown as "(unusual id: copy from `delphi chat`)" and is never put in a command. [138b/2.2#25]
- **ACT-32. The Dock badge and the window title count cards only.** [138b/2.2#26]

### Answering a decision

- **ACT-33. One generic card.** `app.decision_get {id}` returns the kind, the title, the summary, the changes, each choice with its label and `reversible`, any recommendation, and the content hash. Agent-written fields are labelled "written by <role>". The buttons carry the choice number and choice id only. A Council's request for a choice is a raised decision and uses the same card. [138b/2.2#31]
- **ACT-34. The answer.** `app.decision_resolve {id, choice_id, payload_blake3, conditions?}` is checked as `decision.resolve` is: a `raised:` id, a matching hash, still open, and exactly one answer between console and app. `conditions` is a typed note of at most 400 characters, because the daemon keeps no more than that and a longer note would be cut silently. [138b/2.2#31, 138b/15.1#2, 138b/15.1#3, 138b/15.1#4]
- **ACT-35. Opening a digest item.** `app.decision_get` takes `digest:<pick id>`, where the pick id matches `[A-Za-z0-9._-]{1,128}`. The daemon shows one digest pick at a time and refuses an id that is neither the current pick nor an open accept-all card. [138b/2.2#32]
- **ACT-36. Digest answers are split by what they do.** The console answers every digest kind with one method, but the choices have different effects, so the app has two. The daemon refuses a pick of the other method's kinds and a choice not listed for that kind. The card says which grant an answer needs, and without it shows where to act. [138b/2.2#32, 138b/2.2#34, 138b/6#14]

| Method | Items | Choices or effect |
| :-- | :-- | :-- |
| `app.digest_answer {mission_id, id, choice_id, payload_blake3}` | a claim review or a staged learn note | keep and dismiss, which only record a reading |
| `app.digest_review {mission_id, id, choice_id, payload_blake3}` | an acquisition | accepting starts the background capture of its sources; `skip` leaves it |
| same | a consolidation proposal or a provisional memory note | can move a memory note file |
| same | the accept-all card | leave it (`skip`, "leave them"), or reject one claim of the batch, which changes validation state |

[138b/2.2#33, 138b/2.2#34, 138b/15.1#5, 138b/15.1#6, 138b/15.1#7]

- **ACT-37. Accepting a whole batch of claims stays at a terminal.** [138b/2.2#34]
- **ACT-116. Two more choices, under `review`** (decided, not built). The app offers asking the validator to check a claim, and promoting a staged note. Both are under the `review` grant, which already covers the other answers that change validation or memory. [review:g7-c08]

### Councils

- **ACT-38. Start.** The Council screen has a form with a typed proposition of 1 to 4,000 characters and the console's tier choice. It calls `app.council_start {proposition, tier?}`. [138b/2.2#35]
- **ACT-39. Follow.** After a verdict with next steps, "Follow" calls `app.council_follow {option?, again?}`. Follow works without `private`; choosing between a Council's options does not, because the choice is opened through `app.decision_get`. [138b/2.2#36, 138b/12.2#18]

## The operator's private records

- **ACT-40. History** shows the records as `history.view` returns them. With history off, the view says so. It offers copy, pin and save (decided, not built; today it offers none of them), because these are the operator's records on their own machine. A pinned or saved record keeps the private label, which guards later sharing. Save is turned on only once readers without the permission skip private entries (ACT-52). Bulk exports leave history out. [138b/2.2#27, review:g7-d09]
- **ACT-41. The notebook.** `app.notes_get {mission_id}` returns the mission notebook's entries, each with its attribution, taint and `selected_by`. [138b/2.2#28]
- **ACT-42. Context.** `app.session_context {full?}` returns the context report. It is under `private` because it quotes the operator's prompts and the replies. [138b/2.2#43]
- **ACT-43. Without `private`**, the History, Notebook and decision views say what the grant is and how to give it, and show nothing else. These six workflows need it: answering raised decisions, choosing for a Council, export, History, a handoff's body, and the notebook. [138b/2.2#29, 138b/1#8, 138b/12.2#18]

## Taking content out, and keeping it

### Export

- **ACT-44. The daemon builds the export.** "Export session" and "Export mission" call `app.export {mission_id, scope: "session" | "mission", session?}`. The daemon builds the Markdown from its own records of the sessions asked for; a mission export covers every session of the mission, including those before a reconnect or a restart. No Markdown, label or file name comes from the window. [138b/2.2#38, 138b/5#10]
- **ACT-45. What it leaves out.** Each item passes the label gate as it leaves. History records, content labelled `private`, content with no label, and the app key are excluded. The document ends with what was left out, by count and reason. Each part names its author and taint, and none carries `author: operator`. The `private` content label is not the app grant of the same name. [138b/2.2#38, 138b/3#36]
- **ACT-46. Where it goes.** The bridge writes the daemon's reply unchanged into the operator's Downloads folder, with mode `0600`, under a name built only from the validated mission id and the time, and shows it with `reveal`. [138b/2.2#38, 138b/9#9]
- **ACT-47. Its grant and nonce.** Export is under `private`, not `control`, because it discloses the same prompts and replies as history. Both buttons take a form nonce named `export`. [138b/2.2#38, 138b/16.1#10]

### Pin and cite

- **ACT-48. Pin.** `app.notes_pin` adds an entry to the mission notebook in the console's `/pin` format, with control characters removed, plus the source's attribution, its most-tainted level and `selected_by`. What is pinned is a whole finished reply, bound to its `output_blake3`, or a whole document, bound to `kb.get`'s hash. For a document the notebook gets the pointer and a hash of what it said. Pins of a passage, an Encyclopedia page or typed text are approved, not built: each needs an app form and its own red-team read, because a review found a typed pin with no form behind it to be a serious fault. A pin starts and queues no work. [138b/2.2#39, 138b/16.1#12]
- **ACT-49. Cite.** "Cite in prompt" puts a pointer chip beside the composer, not text. The pointer comes from the daemon and is checked: `kb/…` or a knowledge-base path, with no whitespace, control or bidirectional characters. It is sent as `@<pointer>` and is the only non-typed string that reaches the composer. At most 8 go with a turn, and the button says when the limit refuses one. [138b/2.2#49, 138b/18.1#48]

### Save a reply to the knowledge base

- **ACT-50. The save.** The window sends `{from, task_id, content_blake3, mission, nonce}` for `app.kb_save`, and the bridge refuses any other field, a path included. The nonce is bound to `save:<mission>:<task>`, so a pin's nonce cannot be spent on a save. The daemon imports the reply through the path `delphi kb import` uses. It needs no seat: a save is the operator's selection, queues no work, and its twin runs without a console. [138b/2.2#46, 138b/2.2#48, 138b/18.1#17, 138b/18.1#46]
- **ACT-51. A save raises nothing.** It keeps `kb import`'s trust fields (`external_untrusted`, `validation: none`, `inclusion: ratified`) and its label, `summary · operator-imported · external_unvalidated`. `external_untrusted` is the stored trust value; `external_unvalidated` is only wording in the label [review:g7-f13]. In place of `operator-import` it names the role, or "a file dropped on the app", and adds `source_taint` and `selected_by: app:<key name>`. [138b/2.2#46, 138b/18.1#47]
- **ACT-52. Replies that quote the operator or are private.** Such a reply is saved, and the entry is labelled private (decided, not built). The read side is built first: every knowledge search and read, including those for host tools, bundles and exports, must skip private entries unless the reader may see them. Until that works the refusals below stay, because any key with `read` can read a saved entry: the app's `kb.search` and `kb.get` do not skip private ones. After that, a private label or a shared run no longer refuses a save; the other refusals stay, except where ACT-118 lifts one. Today the daemon refuses a reply that: [review:g7-d08, 138b/2.2#46, 138b/18.1#31, 138b/18.1#32, 138b/18.1#33, 138b/18.1#34, 138b/18.1#35, 138b/18.1#36, 138b/18.1#37, 138b/18.1#38, 138b/18.1#39, 138b/18.1#40, 138b/18.1#41]
  - has a private label, or no label, whatever grants the key holds;
  - quotes more of a held source than may be kept, as a pin is refused;
  - shares a run of 40 characters, with whitespace collapsed, with the operator's own words in the mission's log. Those words are every `task.created` prompt, timer notes, approval reasons, decision notes and conditions, setting quotes and reasons, mission notes, and `operator.shell` commands. The refusal reads "this reply quotes your prompts; save it at a terminal".
- **ACT-53. Saving the same text again** keeps the most tainted `source_taint` of every selection of it. A page first imported at a terminal counts as `external_untrusted`. The page is rewritten to name this selection, with its earlier copy archived first, and the earlier taint's author is kept as `taint_source_author` and `taint_source_selected_by`. The trust fields never change. [138b/18.1#42, 138b/18.1#43, 138b/18.1#44, 138b/18.1#45]

### Text from a source whose licence is unknown

- **ACT-118. Copying, printing and saving work, with a notice** (decided, not built). When a page's licence is unknown, the operator can still copy, print or save long passages of it on this machine. The app shows a short notice that the licence is unknown and asks nothing. What is saved keeps its mark, so Delphi still refuses to send, bundle or publish long passages from it. [review:g6-d05]

### Save a dropped file

- **ACT-54. The window never names a file.** The bridge receives the file from the native drop event (`WindowEvent::DragDrop`), keeps the path, and gives the window an opaque token with the file's name and size. The window sends only `{drop_token}`. [138b/2.2#47, 138b/18.1#17, 138b/18.1#11]
- **ACT-55. What the bridge checks at the drop.** It refuses a path that is not UTF-8, without lossy conversion. The canonical path must equal the path. It opens each folder with `openat` and `O_NOFOLLOW`, and the file with `O_NOFOLLOW | O_NONBLOCK`. The file must be a regular `.md` file with one link, owned by the user, of at most 2 MB. The token is bound to the canonical path and the BLAKE3 hash of the bytes read. [138b/2.2#47, 138b/18.1#19, 138b/18.1#20, 138b/18.1#21, 138b/18.1#22, 138b/18.1#23, 138b/18.2#42]
- **ACT-56. Token limits.** A token works once and lives 2 minutes. A drop holds at most 16 files and the bridge at most 32 tokens; past that it refuses the drop and does not evict an older one. [138b/18.1#24]
- **ACT-57. The daemon checks again.** It repeats every check, opens the file the same way, and refuses unless the bytes match `drop_blake3`. It imports exactly those bytes and never reopens by name. The `app.request` record says `{from: "drop"}` and never the path. [138b/18.1#25, 138b/18.1#12]
- **ACT-58. A dropped file is untrusted.** It is stored as `external_untrusted`, attributed to "a file dropped on the app". An exported file dropped back is saved as untrusted, whatever its text claims. [138b/2.2#47, 138b/2.1#8]
- **ACT-59. Who may hand the daemon a path.** The daemon takes `{drop_path, drop_blake3}` only on its app socket, a Unix socket that drops any peer whose uid is not the daemon's before a key is proven. No relay, remote or other-scope path reaches `app.kb_save`. So a drop path comes from a local process of the operator's own user that holds a paired key with `control`. Such a process does not prove that a native drop happened. That is accepted, because it could already read the file or import it with `delphi kb import`. [138b/18.1#4, 138b/18.1#5, 138b/18.1#6, 138b/18.1#8, 138b/18.1#9, 138b/18.1#14, 138b/18.3#8]
- **ACT-60. A known leak.** Tauri itself sends the window the full path of every dropped file, and a script could listen. The app's own code does not, which a static test enforces. The window can learn where a dropped file lives but cannot have it read. Closing this needs `dragDropEnabled: false`, which would also stop the native event, or a capability change; both are out of scope. [138b/18.1#26, 138b/18.1#27, 138b/18.1#28, 138b/18.1#29]

## Handoffs, sessions, missions and builds

- **ACT-61. See a handoff.** `app.handoff_list` gives the ids, host, time and size of the handoffs waiting for the mission's project, with no body. `app.handoff_get {handoff_id}` returns the body, host, taint, `target_agent` and a hash over all four, and the view draws them all. [138b/2.2#41]
- **ACT-62. Resume a handoff.** "Resume" appears only on an opened handoff. `app.handoff_resume {handoff_id, payload_blake3}` is refused when the id is missing or the hash does not match; there is no fallback to the latest one. The daemon uses the mission's own project folder. The task goes to the bound `target_agent`, or to the orchestrator when that role cannot work, which the card says beforehand. It carries the handoff's taint, with the host as author. [138b/2.2#41]
- **ACT-63. New session.** `app.session_new {session_blake3}` is refused when the drawn session has changed. The view clears only on `session.started`. Its nonce is bound to that session. [138b/2.2#42, 138b/16.1#4, 138b/16.1#5]
- **ACT-64. Reopen a mission.** `app.missions_list` gives each mission's id, last activity and whether it is open, and its title only when that is not operator text. "Reopen" calls `app.mission_open {mission_id, payload_blake3}` with the hash of the drawn row, and its nonce is bound to that row. A held mission is refused. [138b/2.2#44, 138b/16.1#8, 138b/16.1#9]
- **ACT-65. Build** (approved, not built). `app.build_start {prompt}` starts the console's build on the composer's role. The method takes no `target`. Starting an optimistic build stays at a terminal, and the app has no way to ask for one. [138b/2.2#50, 138b/5#11, review:g7-c07]
- **ACT-66. Quarantine** (decided, not built). The app can put a role in quarantine, with `app.agent_quarantine {role}`, and lift the quarantine. Both need the `review` grant and one confirm. The app is becoming the main interface, so it should not be less capable here than a terminal. [138b/2.2#50, 138b/2.2#18, review:g7-c07]

## After a daemon restart

- **ACT-67. The banner.** When a restart leaves tasks held, a banner offers "Resume" and "Leave paused". It never acts on its own. [138b/2.2#52, 138b/17.1#26]
- **ACT-68. Resume is bound to the banner.** `app.recovery_resume {payload_blake3, task_ids?}` carries the hash of the banner as drawn: the mission, and each held task's id, role and planned action, from one snapshot. The daemon checks the hash and the ids and reserves the tasks under the recovery lock. A changed banner is refused with `BANNER_CHANGED` and nothing is reserved. [138b/17.1#5, 138b/17.1#6, 138b/17.1#7]
- **ACT-69. The ticked tasks, named.** The operator ticks the tasks to resume, and all are ticked at first. `task_ids` names the ticked ones, which must be among the tasks drawn. The rest stay paused. (decided, not built; today only every task drawn is accepted, `ALL_DRAWN`.) Leaving the field out does not mean "all". Task ids have the form `t_` and digits. Resuming fewer tasks is the safer choice, and the check still ties the answer to the list that was shown. [138b/17.1#8, review:g7-d11]
- **ACT-70. Recorded, then launched.** After the reservation a `recovery.resumed {task_ids, by: app:<key name>}` event is written, and then the tasks start. Both steps run in one task that continues when the caller goes away, so no task starts without its record and none is left recorded and not started. [138b/17.1#9]
- **ACT-71. When that fails.** If the record fails, the reservation is released and the act is refused with `NOT_RECORDED`. If the outcome is in doubt, the answer is `IN_DOUBT`: it is logged, the tasks stay reserved and unstarted, and the banner does not offer them again, so there is no blind retry. The operator clears them after a check with chat `/resume` or a daemon restart. [138b/17.1#9]
- **ACT-72. Its guard.** Resume takes a nonce bound to the banner hash. Cut rows or shortened text disarm it until the banner has been shown whole. [138b/17.1#10]
- **ACT-73. Leave paused.** `app.recovery_pause {mission_id}` is refused with `MISSION_CHANGED` when the mission drawn is no longer the one open. It needs no seat and no nonce, and is offered to any key with `control`. [138b/17.1#11]
- **ACT-74. A steady banner.** The slot reserves its height before the first read, and the list scrolls in a bounded area. Rows hold still while the pointer is over them and for 1 s after a click. A new bridge, a connection change (the bridge's `epoch`), or a change of mission, key or workspace starts a new read, and nothing is armed until that read returns. A missing method is replaced in place by an "update the daemon" notice of the same size. [138b/17.1#13, 138b/17.1#14, 138b/17.1#15, 138b/17.1#16]
- **ACT-75. Many tasks.** Above 64 tasks the banner shows them in pages (decided, not built; today it offers no Resume and points to chat `/resume`). [138b/17.1#17, review:g7-d11]
- **ACT-76. The app has no timers.** It does not set, list, cancel or read one, and its key holds no timer method; `/timer` stays at a terminal, where timers behave as before. Bringing them into the app needs a later amendment with a decided rule for what a timer does when the seat changes hands, including the app's own reconnect. [138b/17.1#2, 138b/17.2#5]
- **ACT-77. No timer text leaks.** Events and observe views for the app drop a timer's note and the prompt of a task a timer woke, for a key without `private`. `session.snapshot` gives any caller other than the console no timer collection. [138b/17.1#18, 138b/17.1#19]

## Live text and the organisation view

- **ACT-78. Live replies.** A running task's `delta.frame` text appears under its row. Text is only appended, at most once per animation frame, or once per 100 ms with no caret animation under reduce motion. It is bounded to the last 20,000 characters, with a count of the earlier ones, and is replaced by the finished reply. [138b/2.2#55, 138b/5#5]
- **ACT-79. Org.** The Org view shows `org.view` and offers no change. Changes are made with `delphi bundle`. [138b/2.2#55]

## Review

- **ACT-80. Rules and lessons.** `app.rules_list` returns proposed rules and accepted lessons, each with its source, taint and hash. "Accept" calls `app.retro_accept {ref, content_blake3, scope?}`. The scope may be only the one the rule was proposed for, or `workspace`, never wider, and a changed rule is refused. "Reject" calls `app.retro_reject {ref}`. Accepted lessons show their history and "Unteach" (`app.lesson_unteach {role, id}`). [138b/2.3#9]
- **ACT-81. The typed lesson.** A form that is never pre-filled takes the role, T and D, and optionally F and G, and sends `app.lesson_teach {role, text}`. The lesson is accepted at once in the workspace scope, `by: app:<key name>`. The daemon cannot prove the operator typed it; the form, the nonce and the call-site test are what stand behind "typed". [138b/2.3#10]
- **ACT-82. Teach and unteach need no seat:** each writes one lesson record, starts no work, and has a twin (`delphi learn`) that runs without a console. [138b/2.3#11]
- **ACT-83. Provisional decisions** of an optimistic build are shown with their payload hash and "Keep" or "Revert", with an optional typed note. The answer is `app.decisions_review {decision_id, payload_blake3, resolution, note?}`, under `review` only. It needs no seat, since it answers a decision already made. [138b/2.3#13]
- **ACT-84. Held research, read.** `app.pending_list {project?}` returns each held entry's id, source, taint, summary and hash. It is under `private` because an entry carries the topic the operator typed. [138b/2.3#14]
- **ACT-85. Held research, answered.** "Ratify" calls `app.pending_ratify {entry_id, content_blake3, project?}`; the daemon maps the id to the file and refuses a path (`../` or any `/`). A ratified entry becomes **noted, not validated**. "Discard" calls `app.pending_discard {entry_id, project?}`. "Run the validator's pass" calls `app.pending_pass {project?}`, which runs inline and queues no work. The terminal route is chat `/validate`; `delphi validation` does not reach held research. [138b/2.3#14, 138b/6#19, 138b/12.2#8]
- **ACT-86. Attesting key facts is not in the app.** `/attest` stays at a terminal, as `delphi kb attest --list [<page-id>]` and `delphi kb attest --yes|--no <claim-id>`. It is the key-fact check, not the Xenia steward's signing card. The chat command is covered in "delphi chat and retiring the console". [138b/2.3#15, 138b/9#8, 138b/12.2#3, 138b/13.2#2]

## Cards for sources and fetches

The daemon side of both cards belongs to "Reaching sources: connectors, triage and failed fetches". This chapter covers how the app draws and answers them. Each answer goes through the card view and the bridge's `answer` command, and is bound by the payload hash and a nonce. [138b/2.4#2, 138b/1.1#7]

- **ACT-87. The `source` card shows counts, not page text:** the host in ASCII, pages kept, claims kept, quotes verified, claims contested or disproved, and runs. For an internationalised host it shows the punycode and Unicode forms side by side, with the Unicode form marked. [138b/2.4#4]
- **ACT-88. Its answers** are Trust this source, Reject and Not now, sent as `{"choice": "trust", "kind": "<kind>"}`, `{"choice": "reject"}` or `{"choice": "not_now"}`. The bridge refuses any other shape. The kinds come from a closed list with no default, and Trust is disabled until one is picked. No button is the default or answers on Enter. [138b/2.4#5, 138b/2.4#6, 138b/9#10]
- **ACT-89. "Show claims"** opens the source's claims in a separate view labelled "untrusted text", drawn inert. It reads a capped, paged daemon method. [138b/2.4#4, 138b/14.2#2]
- **ACT-90. The `fetch_request` card** holds up to 10 items, each marked in words as "web address" or "search query". A web address is shown in full and in ASCII, with its host's raw and punycode forms, and marked when it has a query string, a fragment or a path over 120 characters. A search query is shown exactly, never shortened silently, with its search provider. [138b/2.4#8]
- **ACT-91. Its answer is built from ticks.** Every item starts unticked. The answer is `{"choice": "approve", "selected": [<index>, …]}`, ascending over the one list, or `{"choice": "decline"}`. "Approve" with no tick cannot be sent. An approved item is fetched or sent once, and no redirect is followed. Each tick calls `guard_rearm`, so the next act waits 500 ms. [138b/2.4#9, 138b/2.4#10, 138b/2.4#11, 138b/9#10]
- **ACT-92. Links to rejected hosts are marked.** The daemon refuses to fetch from a rejected host or its subdomains, but the app would otherwise draw links to them like any other. Wherever the app draws an outside link whose host is listed in `sources.blocked`, or is a subdomain of a listed host, it adds a "rejected source" mark. The link opens at once in the browser, with no question (decided, not built; today `open_url` asks once). Rejecting a source controls what Delphi reads, not what the operator visits. What is given up: one pause before a planted link, which could carry data in its address; the mark still warns. The list is read once for each attach and again on a source event. If the read fails, nothing is marked, one notice says so, and no link asks; a link is never blocked silently. [138b/14.1#3, 138b/14.2#6, review:g7-d13]

- **ACT-117. The list of waiting websites** (decided, not built). The app lists the websites that wait for the operator's judgement. Each has its counts, its claims in the separate view of ACT-89, and the choices trust, reject and not now. Trust needs a kind, and none is chosen beforehand (ACT-88). Only the operator answers; no agent can, because these records are later trusted. Reading the list is under `read`, and the three choices are under `answer` ("The app's boundary, key and grants", APPB-152). When a website is offered, and what each choice does, are in "Reaching sources: connectors, triage and failed fetches". [review:g6-d10]

## Settings and research

- **ACT-93. Settings shows each role's settings.** `app.settings_get {}`, the twin of `settings.get`, returns each role's shipped tier and override, the pace, the token budget, and the number of proposals waiting. It returns no proposal's title, text or quote to any key. Role tiers, overrides, pace and budget are shown under `Routing & Quotas`; reduce motion is shown read-only under `Workspace & Theme`. Settings shows tokens and never dollars. [review:g7-f15, 138b/18.2#4, 138b/18.2#5, 138b/18.2#6, 138b/18.2#7, 138b/18.2#8, 138b/18.2#10, 138b/18.2#11, 138b/18.2#13]
- **ACT-94. Every setting can be changed in the app, except four kinds** (decided, not built). The four kinds are secrets, remote access and its second factor, untrusted folders, and the dollar budget. They are blocked by kind, so a new setting of one of those kinds is blocked from the start. How a change is previewed and applied is in "Settings and ratification in the app". Until this is built, a row that the app cannot change names the terminal command that does: `/settings`, `/pace` or `/budget`, and `/ratify` for rows marked `◆`. [138b/18.2#9, 138b/18.2#12, review:g7-d07]
- **ACT-95. Pace and solo mode work in both directions** (decided, not built), and so does a role's tier. A change that does not widen goes through `app.settings_set {key, value}` or `app.session_solo {solo}`. `app.settings_set` also takes `reduce_motion`, either value. A change that widens, such as a faster pace, solo mode off or a higher tier, is a Red change under the `ratify` grant: it shows the full diff and takes one confirm, as "Settings and ratification in the app" says. The same holds for a proposal accepted from the app (ACT-98). [138b/2.3#2, 138b/2.3#3, 138b/3#33, 138b/12.2#23, 138b/12.5#3, review:g7-d07]
- **ACT-96. Solo mode lowers review diversity** (approved, not built), because it turns off peer consultations. With it on, fewer agents act and no consultation calls are made. [138b/2.3#4]
- **ACT-97. A change moves only what it names** (approved, not built). After a change of pace, solo mode or `reduce_motion`, effective permissions, `mission_budget_usd` and the other budgets and caps, and provider restrictions read back unchanged. Council and review diversity do too, except for solo mode. [138b/2.3#5, 138b/2.3#4]
- **ACT-98. Setting proposals** (approved, not built). `app.setting_proposals` reads them under `private`, since a reason can quote the operator. `app.settings_accept {id, proposal_blake3}` and `app.settings_dismiss {id}` act on a proposal for a setting that the app may change (ACT-94). For any other, the app points to `/settings accept <id>` in `delphi chat`. [138b/2.3#6, 138b/2.3#7, review:g7-d07]
- **ACT-99. Ask a research question.** "Research this", beside the search on the Research front page, sends the typed topic as `app.research_ask {topic}`, with the same checks as `/research <topic>`. Content checks on an expansion of existing content stay as they are; a typed question does not pass through them. [138b/18.2#15, 138b/18.2#16, 138b/18.2#17, 138b/18.2#22]
- **ACT-100. Running research.** `app.research_running {}` returns each run's id, age, state and a fixed label, and not the topic, which is the operator's typed text. The front page draws the list with a `Cancel` on each row. [138b/18.2#26, 138b/18.2#27]
- **ACT-101. Cancel research.** `app.research_cancel {run_id}` stops only the named run, checked against the key's mission at the point of stopping. There is no "current run" fallback. It is refused when the run is not running or belongs to another mission. A key may stop any running research of its mission, including a run started by another key or at a terminal. A stop never asks for confirmation. [138b/18.2#23, 138b/18.2#24, 138b/18.2#25]
- **ACT-102. Older daemons.** The daemon advertises the feature `research_ask.topic` in its method list, because the method's name alone does not prove that it accepts a new question. Where the feature or either new method is missing, an "update the daemon" notice of the same size replaces the control. [138b/18.2#28]

## Hardening the window

- **ACT-103. Content policy.** `app/src-tauri/tauri.conf.json` sets `script-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'` and `frame-src 'none'`, and `frame-ancestors 'none'` where the injected policy honours it. Nothing else is loosened. [138b/2.5#3, 138b/3#39]
- **ACT-104. Navigation.** An `on_navigation` guard allows only the app's own origin. New windows are refused. External pages open only through `open_url`. [138b/2.5#4, 138b/3#39]
- **ACT-105. One hostile fixture for every view.** A shared set of hostile strings (markup, script, `javascript:` links, bidirectional and control characters, look-alikes) is tested against every view, and each new view joins it. [138b/2.5#5]
- **ACT-106. The daemon says what it serves.** `app.hello`'s reply carries `methods`: the `app.*` methods this daemon serves that the key's grants list. A card on a daemon without `app.approval_resolve` says "update this daemon" whatever the key holds. [138b/2.5#11]
- **ACT-107. Rows do not move under the pointer.** Needs-you, the owed list and the Work view never move a row while the pointer is over the list or within 1 s of a click. New rows wait behind "3 new: show". [138b/2.5#12]
- **ACT-108. Unusual names open.** Each openable item carries its raw id beside its escaped display form, and the raw id is what is sent back. [138b/2.5#13]
- **ACT-109. Stop work in a workspace the app is not attached to.** A running row has Stop for a key holding `control`. The bridge opens a short connection with the home's key, sends only `app.daemon_stop {}`, claims no seat, and closes. It asks for one confirmation, saying how many tasks will stop, only when that workspace has running tasks. Stopping one task or the attached workspace stays instant. [138b/2.5#14, 138b/9#7, review:g7-d12]
- **ACT-110. Linux is measured and fixed from source, not released.** `nap.rs` does nothing off macOS, no Dock badge call is made off macOS, and the app's tests run in Linux CI. There is no Apple code signing. [138b/2.5#15, 138b/1.1#8, 138b/9#11]

## Live checks and the rehearsal

- **ACT-111. The guide** (approved, not built). `docs/guides/app-live-checks.md` lists checks the operator runs on the bundled `Delphi.app`: [138b/2.5#16, 138b/2.5#17]
  - pairing by `delphi app` gives `answer` and `control` and offers `private`;
  - a real Red card is answered from the app;
  - cancel, Stop all, and stopping and starting a workspace work, with a real start through launchd;
  - a turn sent from the app works while a console holds the driver seat;
  - App Nap is held while attached, and the Dock badge and title are as drawn.
- **ACT-112. Six workflows have no fallback once the console is gone**, so each is rehearsed end to end in the app only, and each must pass: [138b/2.5#18]
  - a raised decision that is not a Council's, answered from the generic card;
  - a Council choice, and Follow;
  - a mission export across a reconnect;
  - History;
  - a host handoff opened and resumed;
  - the notebook read and pinned.
- **ACT-113. Recording.** Each result goes in its tracker row with the date, `delphi --version`, the app's version, and whether and how the key got `private`. All six workflows need `private`. How this evidence gates the console's deletion is in "delphi chat and retiring the console". [138b/2.5#19, 138b/12.2#18]

## Not decided yet

- **ACT-114. Left for a later spec** (not approved here): OS notifications for waiting cards that are not Red, after a check that the unsigned app can send them (the notice for a Red item is in "Screens: chat, decisions, councils and work output") [review:g7-d19]; an activity feed with undo where an act has one; batch answers of one tier and one origin, never Red; "What this will execute" on merge and run cards; and per-project trust profiles with a merge classifier. [138b/10#2, 138b/10#4, 138b/10#5, 138b/10#6, 138b/10#7, 138b/10#8, 138b/10#9]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| Each method is under its one grant and refused without it. An old key gains no added grant on upgrade. A revoke between two calls refuses the second. Accepting the default at terminal pairing gives `private`, declining does not; the same holds when a code is approved at a terminal (decided, not built). `settings` and `review` come at pairing only where the carrier guards the key. An agent with only Delphi's tools reaches none of the methods. [138b/5#2] | ACT-3, ACT-13, ACT-24, ACT-25, ACT-26 |
| Every method works while a console holds the seat, and none is on the seat lists. Research start is tested in all three forms: a new question, an expansion and a continue. [138b/18.2#21, review:g7-c04] | ACT-28 |
| The set of methods the app socket accepts equals the gate file's. [138b/5#4] | ACT-4 |
| Live text is appended only, paced, bounded with a count, inert, and replaced by the finished reply. [138b/5#5] | ACT-78 |
| The owed list holds every raised and digest kind, carries no planted marker text, and starts nothing. The badge counts cards only. A hostile id (`$(…)`, `;`, a quote, a newline) never enters a command. [138b/5#6] | ACT-29, ACT-30, ACT-31, ACT-32 |
| Every `private` method is refused to a key holding only `read`, `answer` and `control`, and the view says how to grant it. A record pinned or saved from History keeps its private label, save is off until private entries are skipped by readers without the permission, and a bulk export holds no history (decided, not built). Notebook entries show attribution, taint and `selected_by`. [138b/5#7] | ACT-40, ACT-41, ACT-43 |
| Every raised and digest kind opens and is answered, bound by hash, and is refused when expired, answered or changed. Each digest method refuses the other's kinds. Of a console and an app answer at once, exactly one commits. Notes are bounded at 400 characters. [138b/5#8, 138b/15.2#3] | ACT-33, ACT-34, ACT-35, ACT-36 |
| A handoff resume without an id, or with a changed hash or `target_agent`, is refused; it takes no folder and keeps the taint and the host as author. A new session clears the view only on `session.started`. A held mission is refused. The missions list carries no operator text. [138b/5#9, 138b/16.2#4] | ACT-61, ACT-62, ACT-63, ACT-64 |
| Export is refused to `control` without `private`, holds every session across a reconnect and a restart, excludes what it must, says what it left out, and is written `0600` under a name from the id and time. [138b/5#10, 138b/16.2#4] | ACT-44, ACT-45, ACT-46, ACT-47 |
| A saved reply that quotes the operator is labelled private, and no search or read returns it to a reader without the permission: app keys, host tools, bundles and exports are each tested. Before the read side works, the save is refused. (decided, not built) [review:g7-d08] | ACT-52 |
| A pin or save of a changed item is refused. A path from the window is refused. A drop path is taken only from a local client of the operator's own user and is bound to the dropped bytes. Only a regular, owned `.md` file under the limit, not a link, is read. Cite inserts only a checked pointer. [138b/5#10, 138b/18.3#8] | ACT-48, ACT-49, ACT-50, ACT-54, ACT-55, ACT-57, ACT-59 |
| No app method starts an optimistic build, and a build takes no `target`. Quarantine and its lifting are refused without `review` and each take one confirm. The restart banner never acts on its own. [138b/5#11, 138b/17.1#26, review:g7-c07] | ACT-65, ACT-66, ACT-67 |
| Resuming a subset of the drawn tasks starts those and leaves the rest paused. A task that was not drawn is refused. A list of more than 64 is shown in pages. (decided, not built) [review:g7-d11] | ACT-69, ACT-75 |
| The Org view is inert and offers no change. [138b/5#12] | ACT-79 |
| Pace, solo mode and a role's tier change in both directions. The widening direction is refused without `ratify` and is shown as Red. A setting of a blocked kind, a new one included, is refused from both set and accept. After a change of pace or solo mode, permissions, budgets and providers read back unchanged. (decided, not built) [138b/5#13, review:g7-d07] | ACT-94, ACT-95, ACT-97, ACT-98 |
| A changed rule or a wider scope is refused. The lesson form is never pre-filled. Held research is ratified only by id and hash. A provisional decision is bound by its hash, under `review` only. [138b/5#14] | ACT-80, ACT-81, ACT-83, ACT-85 |
| The `source` card shows no page text and preselects no kind. Trust needs a kind, no button is focused or answers on Enter, and an answer without a nonce is refused. [138b/5#15] | ACT-87, ACT-88 |
| The waiting list shows each website with its counts and claims, and takes trust, reject and not now from the operator only. Trust without a kind is refused, and so is every agent's call. (decided, not built) [review:g6-d10] | ACT-117 |
| Copying, printing and saving a long passage from a page with an unknown licence each work and show the notice. Sending, bundling or publishing it is refused. (decided, not built) [review:g6-d05] | ACT-118 |
| The `fetch_request` card marks at most 10 items by type, starts them unticked, answers with ascending indices or a decline, and waits 500 ms after each tick. [138b/5#16] | ACT-90, ACT-91 |
| The policy holds the added directives and loosens nothing. Navigation away and new windows are refused. External links open only through `open_url`. [138b/5#17] | ACT-103, ACT-104 |
| Every act that needs a nonce is refused with none, a used one, an unknown one, another item's, or one under 500 ms old. The nonce is stripped and never written to disk or a log. [138b/5#18] | ACT-18, ACT-19, ACT-20 |
| A button is drawn as not ready for its first 500 ms (decided, not built). [review:g7-d14] | ACT-115 |
| An older daemon's card says "update". No row moves under the pointer or within 1 s of a click. Items whose names hold a bidirectional mark, a control character and a look-alike open. [138b/5#19] | ACT-106, ACT-107, ACT-108 |
| Stop elsewhere sends only `app.daemon_stop`, claims no seat, and confirms once with the count only when tasks run. [138b/5#20] | ACT-109 |
| No macOS-only call fails off macOS, and the app's tests run in Linux CI. [138b/5#21] | ACT-110 |
| Each live check is recorded with date, versions and outcome, or "not run" with why. Each of the six workflows is recorded as a pass. [138b/5#22] | ACT-111, ACT-112, ACT-113 |
| The hostile fixture is inert in every view, acting commands are called only from their named buttons, and nothing moves under reduce motion. [138b/5#23] | ACT-10, ACT-11, ACT-12, ACT-105 |
| An item pinned, saved, dropped or resumed keeps its most-tainted level and author when it is retrieved later. A mission exported, dropped back and saved is stored untrusted and not as the operator's. [138b/5#24] | ACT-9, ACT-58 |
| Every bound item carries the daemon's hash. An act on a cut item is refused, then sent after "Show all" and 500 ms. [138b/5#25] | ACT-7, ACT-8, ACT-21 |
| A link to a rejected host or its subdomain is marked and opens without a question; any other link is drawn as before. When the list cannot be read, one notice shows and no link asks. (decided, not built) [138b/14.3#3, review:g7-d13] | ACT-92 |
| A marker planted in a setting proposal's text, quote and title is absent from `app.settings_get`, for `read` alone and with `review`. Settings draws each role's values from that method. [138b/18.2#8, 138b/18.2#50] | ACT-93 |
| An exact run is cancelled. A run of another mission or a finished run is refused. Topics are absent from `app.research_running` and from the `app.request` record. The new research methods are refused without their grant and after a revoke. [138b/18.2#36, 138b/18.2#37, 138b/18.2#38, 138b/18.2#39] | ACT-3, ACT-100, ACT-101 |
