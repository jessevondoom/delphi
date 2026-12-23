---
id: rewrite-driving-from-the-app
title: "Driving work from the app"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, app]
---

# Driving work from the app

The desktop app is meant to be the operator's main way to run Delphi. This chapter covers the part that acts: answering approval cards, sending turns to agents, stopping and starting work, seeing what is happening, showing the last known state at once on opening, and closing a mission that is finished.

How the parts fit together:

- The **daemon** is Delphi's background process, one per workspace. It holds the state and does the work.
- The **app socket** is a Unix socket on this machine. The app connects to it with a **key** that the operator paired.
- A **grant** is a named list of daemon methods. A key can call only the methods of the grants it holds. Two grants matter here: `answer` (answer cards) and `control` (stop, start and send work).
- The **bridge** is the app's own native code. It holds the connection to the daemon and passes data to the **webview**, the window where the screens are drawn.
- A **card** is a request for the operator's approval. A **turn** is one message the operator sends to an agent. A **mission** is a thread of work with its own log. A **task** is one piece of work inside a mission.
- The **driver seat** is a console-only arrangement that stops two consoles from driving one workspace at once. The app does not use it.

Pairing, the key itself and how grants widen are in "The app's boundary, key and grants". Later actions (Councils, research, reviews, exports and more) are in "The app's other actions and hardening". How the screens look is in "Screens: chat, decisions, councils and work output". Card tiers and other ways to answer are in "Approval tiers, cards and answers".

## 1. What the app is for, and where it stops

**DRIVE-1. Purpose.** The app is Delphi's primary human interface. It answers approval cards, Red ones included; it starts and stops work; and it shows what agents are doing. It gets the minimum that makes it a control plane. Sending the operator to a terminal for each act was rejected because it keeps the friction the operator named, and a card can time out (and so be denied) while the operator changes windows. `[138a/1#2, 138a/1#5, 138a/1#6, 138a/1#7, 138a/1#8, 138a/1#9, 138a/1#10, 138a/1#11, 138a/1.2#3]`

**DRIVE-2. No local defence beyond the host agent's.** Nothing here arms a session, shows a daemon dialog, or asks for a typed code before an answer. A local check stricter than the operator's own reach adds friction without security. For the same reason these are dropped, not deferred: an action-class table, arming and its 8-hour rule, daemon dialogs, dialog pairing, Touch ID arming, per-key caps on accepts, and a separate panic button (`delphi app revoke` already ends a key everywhere). `[138a/1#4, 138a/1.1#2, 138a/10#14]`

**DRIVE-3. No new remote channel.** The app talks to a daemon on this machine, as the operator's own OS user, over the app socket. The socket is checked by peer user id. Nothing here adds a listener or forwarding. Answers from off the machine stay relay answers. `[138a/1.1#3, 138a/3#17]`

**DRIVE-4. No console token for the app.** The app acts only through methods its key's grants list. A console token was rejected because it is a bearer secret held in the webview's process, because every future console method would reach the app unreviewed, and because revocation would no longer be per key. Treating the app as a relay was rejected too: a relay answer is narrower by design (no Red without the authenticator code, no merge, no withheld card). `[138a/1.1#4, 138a/1.3#3, 138a/1.3#4, 138a/1.3#5, 138a/1.3#6]`

**DRIVE-5. No Apple signing.** There is no Apple code signing or notarization, and none is proposed. The app is never a signed Mac app. `[138a/1#2, 138a/1.1#6]`

**DRIVE-6. The operator's answer on this machine's screen is local.** The operator's own answer on this machine's screen counts as local, even when they reach the screen through screen sharing (decided, waits for the charter change). Delphi cannot see who moves the mouse. An agent that controls the screen must still never answer for the operator. Until the operator ratifies the new wording in GOVERNANCE.md, today's rule holds: an answer that arrives from off the machine is a relay answer, whatever carries it, screen sharing included, although Delphi cannot detect it. An answer typed at a console over SSH is an off-machine answer in either case. Email and chat relays keep their stricter rule, because their input may not be the operator's. `[138a/3#17, 138a/8#6, 138a/9#6, review:g7-d17]`

### What each check protects against

| Check | Faces | What it is |
| :-- | :-- | :-- |
| the key's grants on the app socket | a process with the operator's reach, which can read `<home>/app/key.json` | a confirmation: it stops an unpaired or under-granted copy of the app acting by mistake, not a process of the operator's |
| the same grants, `delphi app grant`, pairing and the key file | an agent with only Delphi's tools, or a seat inside Delphi's sandbox | a boundary, enforced by the broker (DRIVE-8) |
| the answer's binding (workspace, card, action hash, expiry, one commit) | every client | one check, shared with the console (DRIVE-15) |
| text drawn in the webview | text the operator did not type | a boundary (DRIVE-26) |
| the app socket's file mode and peer user id | other OS users | a boundary |
| the driver seat | consoles | coordination, not a boundary |
| the place that starts a daemon | the list of process-start sites (`spawn_sites.toml`) | a review rule on the code: only the listed clause may start a process |

**DRIVE-7.** Each check has the class the table gives it. `[138a/3#5, 138a/3#6, 138a/3#7, 138a/3#8, 138a/3#9, 138a/3#10, 138a/3#11, 138a/3#12, 138a/3#13]`

**DRIVE-8. No agent reaches the acting methods.** No Delphi tool, bridge method or token lets an agent call an acting `app.*` method, give itself a grant, issue a pairing ticket, complete a pairing, connect to the app socket, or read the key file. This holds under Delphi's sandbox profile and under the carrier sandbox profile. The **carrier sandbox** is the profile that confines unattended seats; it must deny reads of `<home>/app/**` and `connect()` to the app socket. The reason: an unattended seat that could read `key.json` could answer its own cards in one call. `[138a/0#2, 138a/3#8, 138a/2.1#7]`

**DRIVE-9. A stolen key file.** A stolen key file with both grants can do what the operator's terminal can do with the console's answers: approve pending cards, start work and stop it. Any process running as the operator already has that reach. `delphi app revoke` ends it at the next call, on every daemon of the home. So that the key does not travel by accident, `<home>/app/key.json` is left out of `delphi debug bundle`, `/export all` and bundle export. `[138a/3#19]`

## 2. The `answer` and `control` grants

**DRIVE-10. The methods.** The two grants hold these methods. Each takes the same engine path as its console twin. Later methods under the same grants are in "The app's other actions and hardening". `[138a/2.1#3, 138a/2.1#4, 138a/2.1#5, 138a/2.1#6, 138a/3#3, 138a/3#4, 138a/13.2#2, 138a/13.2#3]`

| Grant | Method | Engine path |
| :-- | :-- | :-- |
| `answer` | `app.approval_resolve` | `Broker::resolve_bound` |
| `control` | `app.task_cancel` | `EngineService::task_cancel` |
| `control` | `app.daemon_stop` | the server's `daemon.shutdown` |
| `control` | `app.task_submit` | the console's `task.submit` path |
| `control` | `app.mission_close`, `app.mission_reopen` (approved, not built) | `close_mission`, `reopen_mission` (section 9) |

There is one `control` grant for cancelling, stopping and sending. A separate `drive` grant was rejected: these are one power (running work), and a second grant would be a second command for no gain. `[138a/9#5, 138a/15.8#9]`

**DRIVE-11. Who gets the grants.** `[138a/2.1#7, 138a/2.1#13, 138a/9#3, 138a/3#4, review:g7-d04, review:g7-f04]`

| How the key was paired | Grants it holds |
| :-- | :-- |
| from a terminal with `delphi app` | the terminal pairing list of "The app's boundary, key and grants" (APPB-41). It includes `answer` and `control` only where the carrier sandbox denies unattended seats the key file and the app socket |
| by a code approved at a terminal | the same list, shown at the terminal before the operator accepts (decided, not built; today `read`, and `request` with a flag) |
| before these grants existed | what it held; an upgrade gives nothing |

- Pairing at a terminal is the operator, so a separate grant step would be friction without security. The condition is there because, without the sandbox, an unattended seat could use the key.
- The default is set in code. Nothing at pairing time probes whether the sandbox is on.
- In the other cases the operator runs `delphi app grant <name> answer` and `delphi app grant <name> control`, once per home. `--remove` takes a grant away.
- One home's key works at every daemon of the home, so one grant covers every workspace.

**DRIVE-12. Setting a host session's project.** `app.pin_set` and `app.pin_clear` are under the `request` grant, which pairing gives with or without the carrier sandbox. There is no `pin` grant (decided, not built; see "The app's boundary, key and grants", APPB-151). A proposed amendment also adds a read method `app.projects` and a read-only `carrier_profile` field on `app.hello` (draft, not approved). `[138a/2.1#2, 138a/2.1#7, review:g4-d22]`

**DRIVE-13. How each call is handled.**

- Each method takes ids and the operator's typed text only. The daemon looks up what an id refers to. The app never turns a host's or a seat's text into an answer or a turn. `[138a/2.1#8, 138a/3#18]`
- **No rate limit** applies to `answer` or `control`. The console has none, and a limit on the operator's own answers is friction without security. `[138a/2.1#11]`
- The key's grants are read again from the key record on every call. So a revoke, or a grant taken away, applies at the next call, even on a connection already open. `[138a/2.1#10, 138a/2.1#12]`
- These methods have their own dispatch, which skips only the rate tally of the `request` grant. It keeps the grant re-read and the record. `app.daemon_stop` is routed in `server.rs`, but it passes the same grant re-read and writes the same record before it calls `daemon.shutdown`. `[138a/2.1#12]`

**DRIVE-14. The record.** Each call writes the engine's own event for the act (`approval.resolved`, `task.cancelled`, `task.created`) with `by: "app:<key name>"`. It also writes `app.request` with the key name, the method, the ids and the outcome, and never any text. `delphi app log` prints both. `[138a/2.1#9, 138a/2.2#7]`

## 3. Answering a card

### In the daemon

**DRIVE-15. One bound check.** The app calls `app.approval_resolve {approval_id, workspace, payload_blake3, decision, reason?}`. It goes through `Broker::resolve_bound`, the same check as the console. An answer is refused when the card has expired, belongs to another workspace, has already been answered by any client, or when its action has changed. Exactly one answer commits. `[138a/2.2#2, 138a/2.2#3]`

**DRIVE-16. The same answers as the console.** The answers are `allow`, `allow_similar`, `allow_session` and `deny`, with an optional reason of at most 500 characters. `[138a/2.2#4, 138a/9#4]`

- `allow_similar` and `allow_session` are accepted only where the console offers them, which today is Amber cards. On any other card they are refused as the console refuses them.
- `allow_session` from the app lasts for the daemon's current run and ends at `daemon.shutdown`.
- The daemon builds the `allow_similar` pattern, carries it on the card, and shows it before the click. The app never sends a pattern.

**DRIVE-17. The same cards as the console.** The app may answer a Red card, a merge card, an outbound card from a tainted span, and a card whose details were withheld from the relay. The app is not a relay: it runs on this machine and is shown the card's full details. `[138a/2.2#5]`

**DRIVE-18. No seat is needed to answer.** The seat is about who drives. The card's own binding is about who may answer. `[138a/2.2#6]`

**DRIVE-19. Answering raises no trust.** Answering a card never raises the taint of the inputs behind it. `[138a/3#15]`

### In the app

**DRIVE-20. The card view.** It is reached from the needs-you row, the Work view, or the activity line of a waiting task. It is built from daemon fields: role, task, tier, tool, target, the exact arguments the hash covers, the deadline, the reason the card was raised, and for Allow similar the daemon-built pattern. `[138a/2.2#8, 138a/2.2#9]`

**DRIVE-21. What is drawn is what the hash covers.**

- An argument field the hash covers is never shortened silently. `[138a/2.2#10]`
- Runs of whitespace and newlines are drawn visibly, as `␠×N` and `⏎`. `[138a/2.2#11]`
- A field cut for length shows its head, its tail and "N characters hidden", with "show all". `[138a/2.2#12]`
- An agent-written summary sits under the daemon-built action and is labelled "agent's description". Agent-written text is shown as quoted plain text, never as markup. `[138a/2.2#13, 138a/2.2#9]`

**DRIVE-22. One click per answer.** Allow, Allow similar, Allow for this session, and Deny (with its optional reason) are each one click, wherever the console offers them. There is no second dialog for any tier: the card itself is the confirmation. `[138a/2.2#14]`

**DRIVE-23. No answer by surprise.** `[138a/2.2#15, 138a/12.2#7]`

- The answer buttons ignore input for 500 ms after the card is first drawn and after its layout changes.
- They re-arm (the wait starts again, with a new nonce) on resize, on focus and on a visibility change. They also re-arm when the title bar is pressed (`pointerdown` on the drag region) and when the window moves (`tauri://move`). The reason: a window dragged against a screen edge stops while the pointer goes on, so Allow can end up under the pointer.
- A card never opens or reorders on its own. The operator opens it.
- Allow never has keyboard focus by default.
- Every answer needs a one-time nonce that the bridge issued for the card as drawn. The bridge refuses an answer without one ("The app's other actions and hardening", ACT-18 to ACT-20). `[review:g7-f44]`

**DRIVE-24. Deadline.** The deadline is shown as a time ("expires 09:14"). A countdown appears only when motion is allowed; `prefers-reduced-motion` and `DELPHI_REDUCE_MOTION=1` show the time alone. `[138a/2.2#17]`

**DRIVE-25. Outcome, and an older daemon.** The outcome is shown from the reply: committed; refused, with the reason in words (expired, answered elsewhere and by whom, the action changed); or not connected. If the daemon does not offer `app.approval_resolve`, the card says the daemon must be updated to answer from the app, and shows no answer buttons. `[138a/2.2#18, 138a/2.2#16]`

**DRIVE-105. A typed "yes" brings the card forward and does not answer it.** When the operator types yes in the composer while a card is waiting, the app brings that card's button forward and says that the button answers it. Typed words never answer a card. The half-second wait of DRIVE-23 applies to the button. The reason: without this the operator would be left stuck, with an answer that did nothing. (decided, not built) `[review:g1-c09]`

## 4. Text the operator did not type

**DRIVE-26. Such text is data, in every view.** Text not typed by the operator never becomes markup or script, and never reaches an answer or control command. Such text comes from agents, pages, or the daemon's records of them, and the webview can call the app's commands, so this is a real boundary. It covers the card, the Work view, the workspace list, the composer's history, and the Encyclopedia, DocView and Memory views with their Mermaid diagrams. `[138a/2.2#19, 138a/3#10]`

- Bidirectional and control characters are shown escaped.
- A link in the Encyclopedia, DocView or Memory view opens a page or a document and calls nothing else.
- The content security policy keeps `default-src 'self'`, with no inline script and no remote source.
- The answer and control commands are exposed to the `main` window only.
- The answer command is called only from the card component. The control commands are called only from the named Stop, Stop all, Stop workspace and composer controls, never from a text renderer.
- Mermaid runs with `securityLevel: 'strict'`, so a diagram's click handlers cannot call JavaScript.
- The composer is never pre-filled from agent or page text.

`[138a/2.2#19, 138a/5#6]`

### The title bar and moving the window

The app draws one title bar of its own, so the page must be able to ask the system to move the window.

**DRIVE-27. Exactly two framework permissions.** `app/src-tauri/capabilities/default.json` grants the `main` window `["core:event:default", "core:window:allow-start-dragging"]`, in that order. It is the only file in that folder, it has no `webviews`, `remote` or `platforms` key, and `tauri.conf.json` declares no inline capability. The reason for both conditions: the framework loads every file in the folder and every inline entry, so a second one would bypass the list. The file's `description` names the one window command it grants and why. `[138a/12.2#2, 138a/12.4#2, 138a/12.5#7]`

**DRIVE-28. What the drag permission allows.** It asks the system to start moving the window while the mouse button is held. It creates, closes, resizes, focuses or hides no window, reads nothing, and sends nothing to the bridge or the daemon. A command of the app's own was rejected: it would be the same power under a new name, with more code to keep. Making the whole window background movable was rejected: it is unproven over the webview, and any empty area would move the window. `[138a/12.2#3, 138a/12.7#4, 138a/12.7#5]`

**DRIVE-29. Double click does nothing.** `core:window:allow-internal-toggle-maximize` is not granted, because the operator chose exactly the drag permission. The framework's script would still send that call on a double click, and the refusal would surface as an unhandled rejection. So the title bar stops `mousedown` and `mouseup` events with `detail >= 2`. `[138a/12.2#4, 138a/12.9#2, 138a/12.9#4]`

**DRIVE-30. The window.** `main` has `"titleBarStyle": "Overlay"` and `"hiddenTitle": true`. These work on macOS only. Linux and Windows keep the system bar as well, so two bars there are accepted. The window keeps its navigation guard. `[138a/12.2#5]`

**DRIVE-31. Only the title bar drags.** Only the title bar header carries `data-tauri-drag-region="deep"`. Its buttons, switcher and toggle stay clickable, including a click on an icon or label inside them. On macOS its left padding is about 78px, so that the traffic lights do not cover the role dots; the page tells macOS by `navigator.userAgent`. `[138a/12.2#6]`

**DRIVE-32. The drag attribute comes only from the app's own code.** The drag script listens on the whole document, so any element with the attribute would start a drag. Injected markup could do no more than move the window, but the attribute is still kept out. `[138a/12.3#2, 138a/12.3#3, 138a/12.3#4, 138a/12.3#5]`

- Markdown cannot carry it: raw HTML is shown as text.
- `cleanSvg` drops every attribute whose name starts with `data-tauri-`, in any letter case.
- A static, case-insensitive test fails if `data-tauri-drag-region`, `tauriDragRegion` or `start_dragging` appears in `app/src` anywhere but the title bar.

## 5. Sending a turn

### No driver seat

**DRIVE-33. The app never drives.** An `app.hello` that carries `driver` or `take` is refused `driver_not_allowed` for every key, `control` included. `app.seat_release` does not exist and is refused as an unknown method. The app never holds, claims, takes or frees a console's seat, and never makes a console use `--take`. A console holding the seat never refuses the app. Consoles keep the seat against other consoles until the old console is deleted, and the rule goes with it (decided, not built) `[review:g4-d18]`. The reason: the seat is coordination and not security, host sessions already run side by side without one, and exclusivity in the app was friction with no protection. Claiming the seat silently, or giving each kind of client its own seat, was rejected for the same reason. `[138a/13#4, 138a/13.1#2, 138a/13.2#2, 138a/13.2#7, 138a/13.6#4, 138a/13.10#3, 138a/13.10#4]`

**DRIVE-34. No other app method needs the seat either.** `app.council_start`, `app.council_follow`, `app.digest_review`, `app.handoff_resume`, `app.session_new`, `app.mission_open`, `app.recovery_resume`, `app.research_ask` and `app.research_continue` keep all their other checks (hash binding, grants, the token confirmation). `app.session_new` and `app.mission_open` change what the app works in, never what a console works in. `[138a/13.2#9]`

### The call

**DRIVE-35. `app.task_submit`.** It takes `{mission, prompt, expected_seq, turn_id, target?}` and nothing else, and needs the `control` grant. `[138a/13.2#3, 138a/13.7#4]`

| Field | Meaning |
| :-- | :-- |
| `mission` | an open mission of the attached workspace; the daemon makes missions, and the app never names a new one |
| `prompt` | the operator's typed text only, from 1 character to what the chosen model can take (DRIVE-104; decided, not built: today at most 20,000 characters) |
| `expected_seq` | the mission's app turn sequence, as the app last saw it |
| `turn_id` | 16 random bytes the app makes for each send |
| `target` | optional: the role to send to |

`[138a/13.2#3, 138a/13.2#6, 138a/13.2#8]`

**DRIVE-36. The same checks as the console.** The target must be an interactive role and not quarantined. The prompt has console-prompt provenance. `[138a/2.5#8, 138a/13.2#8]`

**DRIVE-37. Which missions are open.** A mission id is 1 to 64 characters of lowercase letters, digits and `-`, and does not start with `-`, so it holds no path separator and no `..`. A mission is open when its folder exists under the workspace's `local/sessions/` (or the older `local/missions/`), or when it is the daemon's default mission. An id that begins `host-` is refused `NOT_FOUND`. A held mission is refused `FORBIDDEN` with the hold's own line. A closed mission is refused `MISSION_CLOSED` (approved, not built; section 9). `[138a/14.8#6, 138a/14.8#19, 138a/15#3]`

**DRIVE-38. Each mission keeps its own order.** `[138a/13.2#4, 138a/13.2#5, 138a/14.8#8]`

- The daemon keeps an app turn sequence, `app_seq`, for each mission. It starts at 0 and survives a restart. The daemon also keeps the `turn_id`s it has committed.
- A submit commits under an exclusive lock for that mission.
- A `turn_id` already committed returns the earlier answer unchanged and starts nothing, so a retry after a lost reply is safe.
- Otherwise the turn commits only when `expected_seq` equals `app_seq`, which then rises by one.
- A mismatch is refused `thread_seq_mismatch {current_seq}`.
- `turn.accepted.seq` is the value after the commit, which is the next turn's `expected_seq`.

**DRIVE-39. Work runs side by side.** Missions, consoles and host sessions run at the same time. Each turn is its own task, with its own `task_id` and transcript. For the builder it also has its own worktree under `.delphi/worktrees/<task-id>/`. A follow-up turn takes the lowest taint of the thread history it is given, never a fresh one. `[138a/13.2#7, 138a/13.2#8]`

**DRIVE-40. Events.** `[138a/13.2#10, 138a/14.8#5, 138a/14.8#7, 138a/13.6#3]`

| Event | Fields | When |
| :-- | :-- | :-- |
| `turn.accepted` | `mission, task_id, turn_id, seq, by` | the submit commits |
| `turn.routed` | `mission, task_id, role, how` | the target is known |

- `how` is `mention`, `inferred` or `default`. `default` means that nothing was named and no reply was inferred.
- Neither event carries prompt text. Both go to the console and app sockets only, never to the relay or the narrator. Prompt text never appears in `app.request` either.
- An attached console prints `app sent a turn to <role>` once both events have arrived, so a turn sent from the app is never invisible to a driving console.

**DRIVE-41. Nothing else becomes reachable.** With both grants, the app socket refuses `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, `approval.resolve`, `task.submit`, every `APP_ADMIN_METHODS` entry and `auth.issue`. The separate ratification grant is in "Settings and ratification in the app". `[138a/2.5#10, 138a/3#16, 138a/13.7#5]`

### Who a turn goes to

**DRIVE-42. The order of the rules.** `[138a/14.8#5, 138a/13.3#2, 138a/13.3#3, 138a/13.3#9]`

1. An explicit `target` wins over any `@` in the text. It is reported `how: "mention"`.
2. One distinct role mentioned: that role, `how: "mention"`.
3. Two or more distinct roles mentioned: the `orchestrator`, also `how: "mention"`.
4. No mention: a short reply goes to the latest agent (DRIVE-44).
5. Otherwise: the `orchestrator`, which may re-route as usual.

**DRIVE-43. What counts as a mention.** `@<display name>` or `@<role>` names one interactive role when it stands at the start of the text or after whitespace, is not inside inline or fenced code, and is not followed by `/`, `.`, `@` or a word character. So a path, an email address or a package scope is not a mention. `[138a/13.3#2]`

**DRIVE-44. Reply inference.** `[138a/13.3#4, 138a/13.3#5, 138a/13.3#6, 138a/13.3#8, 138a/13.11#4, 138a/13.11#8, 138a/13.6#2]`

- **Candidates** are the authors of the last eight messages of the mission's chat. A role is kept only when it is interactive and not quarantined at the moment of the submit.
- A role that changes things (`REACH_ROLES`, today `builder` only) is a candidate only when it wrote the message immediately before the operator's turn. Any role whose manifest gains a write scope outside `missions/**` joins that list in the same pull request.
- A **short reply** goes to the author of the latest candidate message. A reply is short when it has five words or fewer, or opens with a reply word from a fixed list in code (`yes`, `no`, `ok`, `go`, `do it`, `option`, a number, and their kin).
- With no candidate, on a timeout, or for any other text, the target is the `orchestrator`. Inference has a budget of 300 ms and runs outside the mission's lock.
- Its only output is a candidate or the `orchestrator`. It never changes text, grants, taint or tier, and never infers a target from agent text other than the candidate messages.

Sending every turn without a mention to whoever replied last was rejected, because it misroutes a new topic meant for the orchestrator. `[138a/13.10#5]`

**DRIVE-45. No model breaks ties.** The knowledge base's reranker is not used to choose a target. A test on 46 labelled turns showed no gain: the short-reply rule alone got 36, the rule with the reranker at best 37, and always choosing the orchestrator 38. The reranker scores topic overlap and not reply structure, and its training data is licensed for research use only. Its use is not widened without a clear gain, and a different small model needs its own amendment. The measurement is repeated once the app has 100 to 200 labelled real chat turns. Before any later reranker call, the operator's turn must be trimmed as well as the candidate messages, because the tokenizer refuses an over-long turn. `[138a/13.3#7, 138a/13.11#4, 138a/13.11#5, 138a/13.11#6, 138a/13.11#7, 138a/13.11#9]`

**DRIVE-46. The app does not show where a turn went.** The reply's badge says who answered. An attached console prints one line (DRIVE-40). This holds for every turn: a host handoff, a timer turn or a delegation shows its sender only, as the operator's own turn shows "You". `turn.routed` keeps `how` in the event log for audits. `[138a/13.3#10, 138a/14.8#9, review:g7-f46]`

### The composer

**DRIVE-47. Writing a turn.** The composer has no "To" field. Typing `@` opens an autocomplete of the interactive roles, with badge, display name and role, filtered as the operator types. No screen offers or mentions a seat, and no refusal sends the operator to one. The turn's output streams into the view from events the app already reads. `[138a/13.5#2, 138a/2.5#12]`

**DRIVE-48. When the thread has moved on.** The app reads `app_seq` from `observe.state` when it draws a thread, and after that from the last `turn.accepted` it drew. On `thread_seq_mismatch` it redraws the thread and keeps the operator's text in the composer, unsent. Each app process makes its own `turn_id`s. Two windows or processes on one key are two senders, ordered by the mission's lock. `[138a/13.5#3, 138a/13.5#4, 138a/14.8#8]`

**DRIVE-104. Long prompts** (decided, not built). The operator can paste a prompt as long as the chosen model can take, and the app shows its size in tokens. When it is too long, the app offers to attach it as a file and keeps the text in the composer. The daemon uses the same limit as the app. The text is the operator's own, and token budgets still limit spending. `[review:g7-d15]`

### Showing that the turn was taken

The aim is to show engagement without lying and without making the agent seem more human than it is. `[138a/13#5]`

**DRIVE-49. What the operator sees.**

1. "Delivered" appears under the operator's bubble when `turn.accepted` arrives. `[138a/13.4#2]`
2. On `turn.routed` the app waits a random 300 to 1,800 ms, then opens a small reply bubble under the target's badge with three dots that pulse in turn. Its accessible label is "<name> is working" (working, not typing). `[138a/13.4#3]`
3. After 30 seconds without an answer, that bubble is completed with one line, and a second bubble with dots opens to hold the answer. Code builds the line from the task's own step events (for example "Reading specs/138a and Work.tsx; 4 tool calls so far"). It never comes from a model or from agent-written prose, and it is inert text. The line updates in place every 30 seconds. Past five minutes it adds "see Work view". `[138a/13.4#4]`
4. The answer replaces the dots. An approval card raised by the task shows at once, whatever delay is pending. `[138a/13.4#5]`
5. When the task fails, is cancelled, is blocked or ends with no answer, one built-in line that says so replaces the dots, in the words the Work view uses (decided, not built). `[review:g7-c13]`

Under `prefers-reduced-motion`, `DELPHI_REDUCE_MOTION=1` or `NO_COLOR`, the dots are a static "•••" and there is no delay. `[138a/13.4#3]`

**DRIVE-50. Timers never schedule work.** The app never uses a timer to schedule a model call, a task or agent activity. Presentation and utility timers are allowed. `[138a/13.4#6]`

## 6. Stopping work

**DRIVE-51. Cancel tasks.** `app.task_cancel` takes `{task_id}` for one task, `{mission}` for that mission's running tasks, or `{all: true}` for every running task in the attached workspace. It is the console's `task.cancel`. A task id unknown to this daemon is refused. Stop on a running turn is this call. A cancelled task that is resumed later keeps its inputs' lowest taint. `[138a/2.3#2, 138a/2.3#5, 138a/2.5#15, 138a/13.2#11, 138a/3#15, 138a/5#8]`

**DRIVE-52. Stop the daemon.** `app.daemon_stop {}` shuts the daemon down exactly as `delphi daemon stop` does. It does not deny open cards: they expire at the next start, and the action is asked again. `[138a/2.3#3, review:g7-f47]`

**DRIVE-53. Stopping never needs a seat,** so an operator can always stop a runaway task. `[138a/2.3#2]`

**DRIVE-54. The buttons.** Stop is on a running task's row and Stop all is in the Work view. Stop workspace is on a running workspace's card in the list. Stop on a task, and stopping the workspace the app is attached to, are one click and never confirm. Two acts ask once and say how many tasks will stop, and only when any are running: Stop all, and stopping another workspace. The reason is lost work, not trust. `[138a/2.3#4, 138a/9#9, review:g7-d12]`

## 7. Live status

**DRIVE-55. The Work view.** It lists every task of the attached workspace's open mission with role, state, elapsed time and tokens, and links a waiting task to its card. The states are queued, running, waiting on a card, blocked, done, failed and cancelled. It is built from `observe.state` and the event stream. A field it lacks is added to `observe.state` as a read, never as an acting method. `[138a/2.4#2]`

**DRIVE-56. It is rebuilt, not patched.** On every reconnect, on `delphi://resync` and on window focus, the view is rebuilt from `observe.state` and `approval.list`, never from the old events alone. A task the daemon reports ended is never shown as running. `[138a/2.4#3]`

**DRIVE-57. Needs-you across workspaces.** The title row shows the total of waiting cards in every running workspace of the home. It refreshes every 30 s while the window is open, and on focus. A workspace past the summary limit, or one that did not answer, is shown as `not checked`, never as 0. `[138a/2.4#4]`

**DRIVE-58. Needs-you with the window hidden.** The same total shows as a Dock badge and in the window title (`Delphi (3)`), through core Tauri with no plugin and no notification. Both show numbers only, never a role, a task, a tool or agent text, because a title and a badge are visible in screen sharing and Mission Control. A `not checked` workspace adds nothing to the number. With no waiting card, the badge is cleared and the title has no count. `[138a/2.4#5]`

**DRIVE-59. Reduce motion.** Under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1` the view has no spinner, no pulsing state and no animated counters. `[138a/2.4#6]`

**DRIVE-60. A hidden window stays current.** While the window is not visible, the bridge refreshes `approval.list` every 30 s. While it is attached to a daemon, the app also opts out of macOS's App Nap, through core API (an `NSProcessInfo` activity), and gives this back when it is not attached. The reason: with App Nap on, a hidden app handled none of 30 events in 29 minutes, because App Nap starves the whole process, the bridge and its timers included. With App Nap off, every event arrived within 85 ms and none was lost. The energy cost is not measured. The delay was measured on macOS only, with the screen locked. Linux, a window on another Space, sleep and wake, and the bundled app were not measured. `[138a/2.4#7, 138a/6#23, 138a/6#24, 138a/8#2]`

## 8. Starting a workspace

**DRIVE-61. The Start button.** A `not running` card in the workspace list has **Start** for any workspace of a home the app holds a paired key for. No grant is checked: no daemon is running to check one, and starting a daemon is within the operator's own reach. A workspace of a home with no paired key keeps the copy button instead. `[138a/2.6#2, 138a/2.6#7, 138a/9#7]`

**DRIVE-62. How it starts.** It runs the installed `delphi` with `daemon start --workspace=<name>`, plus `--home=<home>` when the home is not the default. These are passed as an argument vector, never as a shell line. Each is a single `--flag=value` argument, so a name that starts with `-` cannot be read as a flag. This is one process-start site, listed in `crates/delphi/tests/spawn_sites.toml`, and nothing else in the app may start a daemon. `[138a/2.6#3, 138a/2.6#4]`

**DRIVE-63. What the child gets.** The child gets what any start with no terminal gets. The app adds nothing to its environment, and in particular no app key, key path or key material. `[138a/2.6#5]`

**DRIVE-64. What the operator sees.** The card shows `starting` until the workspace is ready, then attaches as a pick in the list does. A refused or failed start shows the starter's own message, or the rollback reason and the log path. `[138a/2.6#6]`

## 9. Closing a mission

All of this section is **approved, not built**, except where a rule says it is in the code today. Until it is built, no mission is ever closed, and only unknown, host and held missions are refused. `[138a/14.8#19, 138a/15#2]`

### Who, and how

**DRIVE-65. A mission closes only on the operator's words.** The operator closes a mission, or tells a host session in explicit words to close it, and the session does. An agent never closes a mission without those words; it may suggest a close in a reply. Reopening stays the operator's own act. No timer, digest item, relay reply, raised decision or token closes or reopens a mission, even through a card the operator answers, because that would be a path to the act that an agent starts. Closing by idle time automatically was rejected, because it is an act nobody chose. `[138a/15.2#2, 138a/15.5#2, 138a/15.8#3, 138a/15.8#10, 138a/15.9#7, review:g7-d10]`

**DRIVE-66. The ways in.** `[138a/15.2#3, 138a/15.2#4, 138a/15.2#5, 138a/15.2#6, 138a/15.9#4, 138a/15.9#9, 138a/15.8#11]`

- **Terminal:** `delphi missions close <id> [--cancel-running]` and `delphi missions reopen <id>`. The command first asks the daemon (`mission.close`, `mission.reopen`). If no daemon answers, it opens the mission's log itself, under the same lock a daemon would hold, and calls the same function. If the lock is held, it writes nothing and says "this mission is open in another Delphi process: try again, or close it there." It never writes without the lock and never creates a mission folder. With `--cancel-running` it prints the running count and sends it as `cancel_running`.
- **App:** `app.mission_close {mission_id, payload_blake3, cancel_running?}` and `app.mission_reopen {mission_id, payload_blake3}`, under `control`. Both are bound to the mission's hash, and a stale hash is refused `MISSION_CHANGED`.
- **`delphi chat`** gains no command. A turn there to a closed mission is refused with the words of DRIVE-69.

Both ways call the same two engine functions: `close_mission(id, by, cancel_running)` and `reopen_mission(id, by)`.

**DRIVE-67. Checks.** The functions themselves check, so an offline command checks the same things. `[138a/15.2#7, 138a/15.9#6]`

- The id has the form of DRIVE-37, and its folder exists.
- It is not a `host-*` mission.
- The daemon's default mission may be closed while that daemon runs. The daemon then moves to the next one (DRIVE-86). `[review:g7-d10]`
- A held mission may be closed, because closing only narrows.

**DRIVE-68. Repeats.** Closing a closed mission is refused `ALREADY_CLOSED`. Reopening an open one is refused `MISSION_NOT_CLOSED`. Neither writes anything. `[138a/15.2#8]`

### What a close stops

**DRIVE-69. One gate per mission.** Starting or resuming work needs a `WorkPermit`, which `MissionState::begin_work()` returns. For a closed mission it refuses `MISSION_CLOSED`: "this mission is closed: reopen it with `delphi missions reopen <id>`". `[138a/15.3#2, 138a/15.3#3, 138a/15.3#4, 138a/15.3#5, 138a/15.3#7, 138a/15.5#4, 138a/15.8#5]`

- `Engine::start_task` and `Engine::resume_task` take the permit as a parameter, so no path can start a task without one. A caller takes it before it allocates a task id and holds it until `task.created` (or the resume event) is committed.
- `build.merge` holds a permit for the whole merge.
- `close_mission` and `reopen_mission` take the write side of the same lock.
- A check on each method was rejected, because that list would grow with every new path. The permit is one gate that the compiler and a test enforce.

**DRIVE-70. What the gate covers.** `[138a/15.3#8, 138a/15.3#9, 138a/15.3#10, 138a/15.3#11, 138a/15.3#12, 138a/15.3#13, 138a/15.3#14, 138a/15.3#15]`

- `app.task_submit`, `task.submit` and `build.start`
- handoff and recovery resumes, with their app methods
- `council.start`, `council.follow` and their app methods
- `session.new` and `app.session_new`
- `mission.rewind`
- a digest review that starts a task
- `delphi run` into the mission
- timers (DRIVE-71)

**DRIVE-71. Timers wait.** A timer that falls due in a closed mission is not started and not marked fired. It stays pending. After a reopen it fires late and is reported late. `delphi timers` shows "waiting: mission closed". Cancelling timers at the close was not chosen, because a reopen would not undo it. `[138a/15.3#16, 138a/15.9#10]`

**DRIVE-72. Research is not mission work.** A research run is a workspace job and starts no task in the mission. A run asked for while its mission is closed is bound to no mission. `[138a/15.1#7, 138a/15.3#17, 138a/15.9#11]`

**DRIVE-73. The app's turn.** The closed check comes after the lookup of committed `turn_id`s, so a retry of a turn committed before the close still gets its earlier answer and starts nothing. Reply inference runs before the permit is taken, so a close during inference refuses the turn and writes nothing to `app_turns.json`. `[138a/15.3#18]`

**DRIVE-74. Reading stays open.** `app.mission_open` may still make a closed mission the app's current one, for reading. Its composer shows the refusal line and a Reopen button. `observe.*`, history, export and the notebook read it as before. `[138a/15.3#19]`

### The close and the reopen

**DRIVE-75. The close, in order.** It runs under the write lock and waits at most 5 seconds for it. Past that it is refused `MISSION_BUSY` ("work is starting or merging in this mission"). `[138a/15.3#20]`

1. Count the live tasks: those for which this daemon holds a cancel handle. A task that the log shows unfinished after a crash is not running. Offline the count is 0.
2. If the count is above 0 and `cancel_running` is missing or different, refuse `MISSION_BUSY {running}`; the app redraws and asks again. If `cancel_running` equals the count, cancel each task, which denies its waiting cards `TASK_ENDED`, and wait up to 30 s for each to end. If one does not end, refuse `MISSION_BUSY` and write nothing.
3. Write `<mission dir>/closed.json` (`{closed_at, by}`) by a temporary file and a rename. Append `mission.closed {mission, by, cancelled}`, where `by` is `console`, `cli` or `app:<key name>`, with no other text. Set `closed` and mark the mission closed in the broker (the daemon's part that holds cards and approvals).

**DRIVE-76. The reopen.** Under the same write lock it deletes the file, appends `mission.reopened {mission, by, ended_up_to}`, clears `closed`, and lifts the broker's mark. While a mission is closed, `status.md` says "closed". `[138a/15.3#21]`

**DRIVE-77. Closed state is read under the log's lock.** Loading a mission reads `closed.json` only once it holds the mission's log lock, and `closed.json` is never written without that lock. So every process acts on a state its writer had finished, the broker cannot disagree with the disk, and nothing needs a scan at daemon start. Keeping the state in the log alone was rejected, because every start would replay the log. `[138a/15.3#22, 138a/15.5#5, 138a/15.8#4, 138a/15.8#6]`

### Approvals around ended tasks and closed missions

**DRIVE-78. Approvals are kept by (mission, task).** This rule is in the code today. The broker keeps grants, "allow similar" grants, degraded marks and pending cards by mission and task. `[138a/14.8#10, 138a/15.1#8]`

- A call with an empty mission or task id gets no automatic approval, and its card is denied at once with `NO_MISSION`, never raised.
- When a task ends, its "allow similar" grants and degraded mark are deleted and its pending cards are denied `TASK_ENDED`. Every later card for it, Red included, is denied `TASK_ENDED`.
- `build.merge` reopens its ended task to raise its merge cards, and ends it again on every way out.
- The records of ended tasks are kept for the daemon's life, one per task. For a mission that is closed, closing removes them (approved, not built).

`[138a/14.8#10, 138a/14.8#20, 138a/15.1#8, 138a/15.3#24]`

**DRIVE-79. The closed mark.** `[138a/15.3#24, 138a/15.3#25, 138a/15.3#26, 138a/15.5#3]`

- Closing denies every waiting card of the mission with `MISSION_CLOSED` (`by: daemon`). An answer that loses the race finds the card gone.
- While the mission is closed, no mode, "allow similar" or session grant applies, and every new card, Red included, is denied `MISSION_CLOSED`. So no answer from the console, the app or a relay approves a card of a closed mission.
- Reopening an ended task never lifts the mark.

**DRIVE-80. The watermark after a reopen.** Reopening sets a watermark at the highest task number allocated in the mission. A task at or below it is treated as ended, unless a merge has reopened it. New tasks are numbered above it. This also covers tasks that crashed and never logged an end, and it costs one entry per mission. `[138a/15.3#27, 138a/15.8#7]`

**DRIVE-81. Session grants are untouched.** They belong to the whole daemon, and revoking them at a close would reach other missions. None applies while the mission is closed. After a reopen a new task gets them as any task does. `[138a/15.3#28, 138a/15.8#8, 138a/15.9#12]`

**DRIVE-82. After a daemon restart** neither the mark nor the watermark is in memory. The mark comes back from `closed.json` when the mission is loaded. `[138a/15.3#29]`

### What stays

**DRIVE-83. A close deletes nothing.** It deletes no log, worktree, branch, transcript or cached row, and does not raise the forget epoch (DRIVE-93). A kept branch is merged only after a reopen. Task ids keep counting after a reopen, so none repeats. `[138a/15.3#30, 138a/15.3#35, 138a/15.5#6]`

**DRIVE-84. Daemon memory.** `[138a/15.3#31, 138a/15.3#32, 138a/15.3#33, 138a/15.3#34]`

- A closed mission leaves the daemon's mission map once no app or console has it as its current mission, and its recovery plan goes with it.
- Its turn-lock entry is removed only while nothing else holds it.
- Closing the app's current mission does not move the app, unless it is the default mission (DRIVE-67). The app keeps the mission as current, read-only, with Reopen.

**DRIVE-85. The mission list.** `app.missions_list` gains `closed`, and its `open` field is renamed `loaded`. A closed mission's cached rows are drawn as before, labelled closed. `[138a/15.3#35, 138a/15.9#8, 138a/15#3]`

**DRIVE-86. The default mission is never a closed one.** The daemon, and `delphi chat` with no `--mission`, take the newest mission that is not closed, or make a new one. The daemon does the same when its default mission is closed while it runs, and the operator is moved to that mission. `[138a/15.3#36, review:g7-d10]`

### Old missions

**DRIVE-87. Closing idle missions.** `delphi missions` gains a `closed` column and `--idle <days>`, a whole number from 1 to 3650; anything else is refused. A mission is idle since its newest event file, or since its folder's own time when it has no events. `[138a/15.4#2, 138a/15.1#9]`

`delphi missions close --idle <days>` closes each idle mission, with one `mission.closed` per mission, and prints the list of what it closed. It asks no question, because a close deletes nothing and can be undone. A preview option prints the list and closes nothing. It leaves out missions already closed, `host-*` missions, the default mission while a daemon runs, missions with a live task, and missions another process holds open; those are listed as skipped. It never runs on its own: no timer and no daemon sweep. The operator plans to run it once with `--idle 30` when it is built. `[138a/15.4#3, 138a/15.9#5, review:g7-d10]`

## 10. The app cache

The app keeps its last state on disk so that it opens with content at once, and does not make every screen wait for the daemon. Keeping the cache in memory only was rejected, because a cold start would stay blank. `[138a/14.1#2, 138a/14.7#3]`

**DRIVE-88. Where.** There is one SQLite file per workspace and per paired key, in the app's own data folder: `<app data>/cache/<workspace hash>.noindex/`. On macOS the app data folder is `~/Library/Application Support/<app id>/`. The folder has mode 0700 and carries the platform's "exclude from backup" mark. The file has `secure_delete` on, and its write-ahead log is truncated after every wipe. The webview keeps no disk cache for daemon views. `[138a/14.2#2, 138a/14.9#11]`

**DRIVE-89. What goes on disk.** Every row the app has read goes to disk in full, unless it is private. A row is private when any of these holds: `[138a/14.2#3]`

- it is labelled `private`;
- it carries the `personal`, `confidential` or `text_held` trait;
- it was written by a task or session that holds the private-read mark.

For a private row, only an opaque id (a hash of the daemon's id with a salt of this cache), its kind, its time and its author role go to disk. Its body and its title stay in memory for the life of the app process, and are not cleared on lock or idle. Encrypting the cache with a keychain key was not taken: nothing private is on disk to protect, and an unsigned app's keychain access is not settled. Writing private rows to disk encrypted was rejected too: it would be a second copy that forgetting must chase. `[138a/14.2#3, 138a/14.6#2, 138a/14.7#4]`

**DRIVE-90. Which reads are judged row by row.** `[138a/14.8#14]`

| Read | Rule |
| :-- | :-- |
| `observe.state`, `observe.snapshot`, `approval.list`, `session.snapshot`, `app.owed_list`, `usage.get` | the daemon flags private rows `cache_private`, for the app's connection only. A flagged row, or a row holding words with no flag, becomes a placeholder. The top level's word fields are dropped unless the daemon names them in `cache_private_keys` |
| the encyclopedia's reads | a row with a title or body is kept only when flagged `cache_private: false` |

"Words" are string fields other than ids, kinds, times and roles. Rows without words are kept as they are. A session holding the private-read mark makes all its rows private, task-less ones included, which by choice hides more than is strictly needed. `[138a/14.8#14]`

**DRIVE-91. Other views are kept in full,** except rows flagged `cache_private: true`. They rely on their reads serving no private text. For `kb.*` this rests on the index holding no private library source. For `memory.*`, `changes.since` and `sources.*` it is not validated. A test that walks every such read with a private fixture is owed. `[138a/14.9#11, 138a/14.9#12]`

**DRIVE-92. A row can become private late.** A row cached before its session took the private-read mark was written in cleartext. Taking the mark raises the forget epoch, so the next connected start wipes the row. `[138a/14.9#11]`

**DRIVE-93. Wipes.** The workspace's cache folder is deleted on unpair, on key rotation, and when the workspace is removed. `[138a/14.2#4]`

The daemon also serves a **forget epoch** in `observe.state`: a counter it raises on every forget, redaction, retention cut or change of a row to private. A recapture that replaces a captured source, a research record made private after capture, and `evict_pages` raise it too. The epoch is the sum of the workspace's and the install's counters (`local/forget_epoch.json` and `library/forget_epoch.json`), and it is served with the ids of the stores it counts. The app wipes the workspace's cache, before it draws anything, when: `[138a/14.2#4, 138a/14.8#13, 138a/14.8#24, 138a/14.9#10, 138a/14.9#11]`

- the epoch differs from the cached one, ahead or behind;
- a store id has changed, so that a counter deleted and counted again from zero is never taken for the old one;
- the daemon serves `null`, a counter it cannot read.

Views kept without an epoch are never drawn. `[138a/14.8#13]`

**DRIVE-94. The first draw.** The split between "no daemon" and "connecting" is approved, not built `[review:g7-f48]`. `[138a/14.9#5, 138a/14.9#6, 138a/14.9#7, 138a/14.9#8, 138a/14.9#12, 138a/15.9#3]`

| State | How the bridge tells | What the app draws |
| :-- | :-- | :-- |
| no daemon | the socket file is absent, or `connect()` fails with "not found" or "refused" | the cache, at once |
| connecting | the socket accepted the connection, and `observe.state` has not been read | nothing from the cache: "Nothing to show yet.", and "Connecting…" in the connection popover, however long this takes |
| checked | `observe.state` has passed the epoch and store-id check | the cache, then the refreshed rows |

A failed read is retried. A dropped connection goes back to the first state. So a daemon that is slow to answer never shows a forgotten row. Connecting has no time limit, because the alternative is showing forgotten rows from a live daemon.

**DRIVE-95. How cached content looks.** A private row shows as "Private: loads when connected". The app then refreshes and replaces what changed. Staleness shows only in the connection popover ("Updating…"), never as a wait across a page. `[138a/14.2#5]`

**DRIVE-96. No age limit.** With no daemon running, the app draws its cache however old it is. There is no setting, timer or date check. The operator's reason: show what can be shown, with no artificial limit. `[138a/14.9#3, 138a/14.9#4]`

**DRIVE-97. The accepted risk.** A row forgotten, redacted or made private while the app was closed is drawn, words included, at every start with no daemon running, until a daemon accepts the connection and the check wipes the cache. Until then the row also stays on disk. A forget at the terminal raises the epoch but does not touch the app's file, because the terminal would then be writing into the app's data folder. Unpairing, or deleting `<app data>/cache/<workspace hash>.noindex`, removes it. `[138a/14.9#11, 138a/15.9#2]`

**DRIVE-98. A view, never a source.** No answer, ratification, submit or other act is sent from cached content. Every act carries the daemon's current hash of what it acts on, so an act on a stale row is refused and the row is redrawn. `[138a/14.2#6]`

**DRIVE-99. The daemon's store stays the one governed copy.** Forgetting, redaction, retention and `delphi debug bundle` reach that store. The cache is read only by the app's own views and sends nothing out. `[138a/14.3#2]`

## 11. Measuring the friction

**DRIVE-100. `delphi app log --stats [--days N]`.** It prints, per day and from the workspace's event log only: `[138a/2.7#2, 138a/2.7#3]`

- cards raised, by tier;
- cards answered, by channel (`console`, `app`, `relay`, an authorization);
- cards denied on timeout;
- median and 90th-percentile time to answer, by channel;
- refused answers, by reason (expired, answered elsewhere, changed action).

It adds no storage, prints no card text and uses no network.

**DRIVE-101. Why it is measured.** The cost of asking the operator is otherwise not known. Cards that time out unanswered are the friction that matters, and the app's share of answers shows whether it is the interface in use. `[138a/2.7#4]`

**DRIVE-102. The forecast (due 2027-01-15).** The app answers at least half of all answered cards, and the count of cards denied on timeout does not rise against the two weeks before the app could answer cards. On that date the orchestrator gives the operator one line with the share of cards answered in the app. The number helps the operator choose when to delete the old console. It holds nothing back. `[138a/2.7#5, 138a/8#8, review:g7-d22]`

## 12. How changes to this part are merged

**DRIVE-103. Gate paths.** A change to `crates/delphi/tests/app_grants.toml` is merged by the operator at a terminal, and that file travels in the same change as the code of the grant. `app/src-tauri/capabilities/**` and `app/src-tauri/tauri.conf.json` are gate paths too, because they hold the window's permissions and its content security policy. `crates/delphi/tests/spawn_sites.toml` is not a gate path. "Merging to main" holds the full list. `[138a/3#20, 138a/14.8#4, 138a/15.10#2, 138a/12.9#3, 138a/12.9#4, review:g7-f45]`

## Acceptance checks

| Check | Proves | Source |
| :-- | :-- | :-- |
| `app.approval_resolve` is listed only under `answer`; pairing gives the grants of DRIVE-11; a key without `answer` is refused; a new grant works at the next call at every daemon of the home; an upgrade gives nothing | DRIVE-10, DRIVE-11 | `[138a/5#3]` |
| A key revoked between two calls on one open connection is refused at the second, for an `answer` method and for `app.daemon_stop`, which then never reaches `daemon.shutdown` | DRIVE-13 | `[138a/5#3]` |
| Expired, answered, other-workspace and changed-action answers are refused; of a console and an app answer sent at once, exactly one commits, with the right `by` | DRIVE-15, DRIVE-14 | `[138a/5#4]` |
| Red, merge, tainted outbound and relay-withheld cards can each be allowed and denied from the app, and the relay still refuses each of them; `allow_similar` and `allow_session` work only where the console offers them; `allow_session` does not outlive the daemon's run; the call carries no pattern | DRIVE-16, DRIVE-17 | `[138a/5#5]` |
| HTML, script tags, links, `javascript:` addresses, and bidirectional or control characters draw as inert text in every view; a static test finds each acting command's call sites and fails on any other; the content security policy has no `unsafe-inline` or `unsafe-eval` for scripts and no remote source; Mermaid uses `strict` | DRIVE-26 | `[138a/5#6]` |
| On a card, whitespace is visible and cuts show head, tail and count; the 500 ms wait holds after a draw and a layout change; Allow is not focused; an older daemon shows no buttons | DRIVE-21, DRIVE-23, DRIVE-25 | `[138a/5#6]` |
| An agent with only Delphi's tools reaches none of the acting methods, cannot grant or pair, and cannot connect to the app socket or read `key.json`, tested inside the real sandbox profiles; `key.json` is in no export; an app answer raises no taint | DRIVE-8, DRIVE-9, DRIVE-19 | `[138a/5#7]` |
| Cancel works for one task, a mission and all; an unknown id is refused; the daemon stops as `delphi daemon stop` does; both are refused without `control`; Stop all, and stopping another workspace with running tasks, each confirm once with the count, and no other stop confirms | DRIVE-51, DRIVE-52, DRIVE-54 | `[138a/5#8, 138a/13.2#11]` |
| After a reconnect, resync or focus the Work view is rebuilt and shows no ended task as running; the title total counts every running workspace, and an unanswered one reads `not checked` | DRIVE-55, DRIVE-56, DRIVE-57 | `[138a/5#9]` |
| Under reduced motion the deadline is static, and the Work view and title row do not animate | DRIVE-24, DRIVE-59 | `[138a/5#10]` |
| With the window hidden, badge and title show a number only, even when a card's text holds marker words; with no waiting card both are cleared | DRIVE-58 | `[138a/5#17]` |
| Start passes exactly the arguments of DRIVE-62 with no shell; names with spaces, quotes, `$` or a leading `-` arrive as single arguments; the button is absent on a running workspace and on one of an unpaired home | DRIVE-61, DRIVE-62, DRIVE-64 | `[138a/5#14]` |
| `--stats` over a fixture log prints the counts and times, reads no file but the event log, and prints no card text | DRIVE-100 | `[138a/5#15]` |
| Every `answer` and `control` call writes `app.request` with no text; `app.daemon_stop` writes it before the shutdown | DRIVE-14 | `[138a/5#16]` |
| `driver` or `take` on `app.hello` is refused for every key; `app.seat_release` is unknown; with a console holding the seat, `app.task_submit` and every method of DRIVE-34 succeed; the consoles' own race test still passes | DRIVE-33, DRIVE-34 | `[138a/13.7#3]` |
| `app.task_submit` starts the same task as the console's, with the same checks and the app's `by`, and refuses an unknown mission | DRIVE-35, DRIVE-36, DRIVE-37 | `[138a/13.7#4]` |
| With `control`, every method named in DRIVE-41 is refused | DRIVE-41 | `[138a/13.7#5]` |
| In 100 races of two connections with the same `expected_seq`, one commits and one is refused; a repeated `turn_id` starts nothing; `app_seq` survives a restart; two missions and a console turn run at once; two builder turns get two worktrees | DRIVE-38, DRIVE-39 | `[138a/13.7#6]` |
| A task that fails, is cancelled, is blocked or ends with no answer leaves one built-in line in place of the dots (decided, not built) | DRIVE-49 | `[review:g7-c13]` |
| A prompt at the chosen model's limit is accepted by the app and the daemon; one past it is refused by both, the app keeps the text and offers to attach it as a file (decided, not built) | DRIVE-104 | `[review:g7-d15]` |
| Display names in lower and title case and role ids route correctly; an email address, a path, inline code and a package scope are not mentions; two mentions go to the orchestrator | DRIVE-42, DRIVE-43 | `[138a/13.7#7]` |
| The inferred target is always a candidate or the orchestrator; a quarantined author is never chosen; `builder` only when it spoke last; scoring holds no lock; a thread with untrusted text keeps that taint | DRIVE-44, DRIVE-39 | `[138a/13.7#8]` |
| Short turns that are not replies are tested: a new four-word question, and a three-word ratify command | DRIVE-44 | `[138a/13.11#7]` |
| `turn.*` events reach no relay or narrator and carry no prompt text; the 30-second line comes only from step events and is inert; a card shows at once during a pending delay; reduced motion has no delay | DRIVE-40, DRIVE-49 | `[138a/13.7#9]` |
| The capability file holds exactly the two permissions, in order; it is the only file in its folder and there is no inline capability; `main` has the overlay title bar and a hidden title | DRIVE-27, DRIVE-30 | `[138a/12.4#2, 138a/12.5#2, 138a/12.5#3]` |
| Only the title bar is a drag region; a click on its button, icon or label starts no drag; a double click sends no toggle; `cleanSvg` drops `data-tauri-*` in any case | DRIVE-29, DRIVE-31, DRIVE-32 | `[138a/12.5#4, 138a/12.5#5]` |
| A window move or a press on the title bar re-arms the answer buttons in both card views | DRIVE-23 | `[138a/12.5#6]` |
| By hand on macOS: the window moves by its bar, the bar's buttons click, a double click does nothing, and the traffic lights are clear of the dots | DRIVE-29, DRIVE-31 | `[138a/12.6#4]` |
| After reading rows that were private when they were written (`private`, `personal`, `confidential`, `text_held` and private-read), a byte scan of the cache (the SQLite file, its `-wal` and the webview's data folder) finds no title, body or daemon id of theirs | DRIVE-88, DRIVE-89 | `[138a/14.4#2, review:g7-c14]` |
| With the daemon unreachable every screen draws from the cache, private rows as placeholders, and no page shows "Waiting for the daemon's state." | DRIVE-94, DRIVE-95 | `[138a/14.4#3]` |
| A row forgotten, redacted or made private while the app was closed is absent at the next start at which the daemon accepts the connection, before the first refresh completes, and a byte scan finds none of it; with no daemon the cache is drawn as it is | DRIVE-93, DRIVE-94, DRIVE-97 | `[138a/14.9#9]` |
| An act on a cached row whose hash has changed is refused and the row redrawn | DRIVE-98 | `[138a/14.4#5]` |
| Unpair, key rotation and workspace removal each leave no cache folder for that workspace | DRIVE-93 | `[138a/14.4#6]` |
| After a close, online or offline, every path of DRIVE-70 is refused with the reopen command | DRIVE-69, DRIVE-70 | `[138a/15.6#2, 138a/15.6#3, 138a/15.6#7]` |
| An inventory test finds every caller that starts or resumes a task, and every Council and Panel entry, holding a permit, and fails on one that does not | DRIVE-69 | `[138a/15.3#6, 138a/15.6#4]` |
| A retry of a turn committed before the close returns its earlier answer; reads still succeed | DRIVE-73, DRIVE-74 | `[138a/15.6#5]` |
| The log holds `mission.closed` with `by` and no other text, and `closed.json` exists; a CLI close while another process holds the lock writes nothing and says so | DRIVE-66, DRIVE-75 | `[138a/15.6#6, 138a/15.6#8]` |
| A timer due while the mission is closed stays pending, and fires late after a reopen | DRIVE-71 | `[138a/15.6#9]` |
| A close with live tasks is refused with the count; a wrong count is refused; the right count cancels each task and denies its cards; a close during `build.merge` is refused | DRIVE-75 | `[138a/15.6#10, 138a/15.6#11, 138a/15.6#12, 138a/15.6#13]` |
| In a closed mission nothing is approved automatically, new cards are denied, a late answer gets `Gone`, reopening a task does not lift the mark, and the broker keeps no per-task entry | DRIVE-78, DRIVE-79 | `[138a/15.6#14, 138a/15.6#15, 138a/15.6#16, 138a/15.6#17]` |
| After a reopen, tasks at or below the watermark, crashed ones included, get no approval; old "allow similar" grants do not return; session grants apply to new tasks | DRIVE-80, DRIVE-81 | `[138a/15.6#18]` |
| Reopen removes the record and logs `ended_up_to`; the next task id follows the highest; repeats are refused and write nothing | DRIVE-68, DRIVE-76, DRIVE-83 | `[138a/15.6#19]` |
| A host session told to close a mission closes it with the command; closing the default mission of a running daemon moves it to the next one | DRIVE-65, DRIVE-67, DRIVE-86 | `[review:g7-d10]` |
| `host-*` missions cannot be closed; a malformed id is refused offline too, with no folder made; no tool of a Delphi agent and no relay, narrator or bridge call reaches the four methods; the app methods need `control`, refuse a stale hash, and log ids only | DRIVE-65, DRIVE-66, DRIVE-67 | `[138a/15.6#20, 138a/15.6#21, 138a/15.6#22, 138a/15.6#23, 138a/15.6#24]` |
| A closed mission leaves the map once no client holds it; the app keeps its closed current mission read-only; a turn lock in use is never removed; a daemon start never defaults to a closed mission | DRIVE-84, DRIVE-86 | `[138a/15.6#25]` |
| A close raises no forget epoch and deletes no cached row; the mission list carries `closed` and `loaded` | DRIVE-83, DRIVE-85 | `[138a/15.6#26]` |
| `--idle N` refuses an N below 1, closes only eligible missions, prints what it closed, and writes one event per mission; the preview option closes nothing | DRIVE-87 | `[138a/15.6#27, review:g7-d10]` |
| A close racing a submit ends with the turn counted or the turn refused, never a `task.created` after `mission.closed`; an offline close racing a daemon's load leaves one of them locked out, and the daemon agrees with `closed.json` | DRIVE-69, DRIVE-77 | `[138a/15.6#28]` |
| Live: answer one real Red card from the app; cancel a running task; stop and start a workspace; each is recorded in the tracker | DRIVE-15, DRIVE-51, DRIVE-61 | `[138a/2.7#6, 138a/7#19]` |
