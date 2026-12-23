---
id: rewrite-screens
title: "Screens: chat, decisions, councils and work output"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, app]
---

# Screens: chat, decisions, councils and work output

The desktop app (`app/`, built with Tauri and React) is where the operator decides things and sees what Delphi is doing. This chapter says what each screen shows, how it looks and how it behaves. It also describes the decision record: the stored item behind each entry in the Decisions screen.

The parts fit together like this:

- **The daemon** holds the facts. The app reads them through named methods and draws them.
- **The window chrome** is the title bar and the sidebar around every screen.
- **The screens** are Chat, Decisions, Councils, Library, Work Output, History, Agents & Skills, and Settings. Missions and Handoffs open from History.

Terms used throughout:

| Term | Meaning |
| :-- | :-- |
| Grant | A named permission held by the app's key, such as `read`, `private`, `answer`, `review`, `control` or `ratify`. See "The app's boundary, key and grants". |
| Driver seat | A console-only arrangement that stops two consoles from driving one workspace at once. The app does not use it. |
| Card | A request for approval made by the daemon. |
| Red, Amber | The tiers of a card. See "Approval tiers, cards and answers". |
| Drawn inert | Shown as plain text that can never become a control. |
| `◆` | A mark on a config section whose changes must be ratified. |
| Details | A toggle on an item that holds its ids, hashes and other metadata. |

What a method may do, and with which grant, is in "Driving work from the app" and "The app's other actions and hardening". Settings and ratification calls are in "Settings and ratification in the app".

## 1. The references and the limits of this chapter

**SCREEN-1. Two prototypes are the visual reference, and this text wins over the newer one.** [151/1#3, 151/1#4, 138b/19.2#2, 138b/19#7]

- The reference for the title bar, sidebar, Chat, Decisions, Councils, History, Work Output, Agents & Skills and Settings, as far as the rules below change them, is `specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html`.
- For every screen those rules do not change, the reference is `specs/assets/151-app-control-evolution/app-evolution-prototype.html`.
- Where v2 and the text differ, the text governs.
- v2's fixture data (names, counts, themed names) is illustration, not requirement.
- The reference assets are normative for layout, grouping, visual hierarchy and interaction flow. They are not normative for backend wire formats.

**SCREEN-2. Two pictures accompany the first prototype.** The locked dark chrome is `specs/assets/151-app-control-evolution/final_option_b_dark_ui_1796869723893.jpg`. The light chrome study is `specs/assets/151-app-control-evolution/delphi_option_b_light_mockup_1796868983384.jpg`. [151/1#5, 151/1#6]

**SCREEN-3. This design adds no feature or layout to the frozen full-screen console (`ui/`).** [151/1.1#2]

**SCREEN-4. Screens are grouped by what the operator needs, not one per CLI command.** A flat list of 14 views left the operator unable to tell what needs action from what is reference, audit or configuration. There is no global jump bar: the Library's front-page search does that work and the title bar stays clear. There is no floating dock, because it hides where you are. [151/1.2#3, 151/1.3#4, 151/1.3#5, 151/1.3#6]

**SCREEN-5. The app is where the operator decides and understands.** Only pairing, grants and gate-path merges are meant to stay at a terminal. Rules below name the few other actions that still need one. [138b/19.1#2, 138b/19#3]

**SCREEN-6. Promoting a local customization to a system default is not built here.** The screens only make sure that their layer model does not block it later. [151/1.1#4]

**SCREEN-7. The screens live in `app/src/screens/`.** The shared chrome is `app/src/components/Chrome.tsx` and `app/src/App.tsx`. [151/9.4#2]

## 2. Showing only what is true

A screen must never make invented data look real. These rules apply to every panel and control.

**SCREEN-8. Each panel or section is in exactly one state.** The prototype's layout is drawn even when no data exists, and the panel says so in place. [151/9.3#2, 151/9.3#4, 151/9.3#5, 151/9.3#6, 151/9.3#7]

| State | Meaning |
| :-- | :-- |
| `live` | A daemon read serves it. |
| `not wired` | No daemon read exists. The item is named in SCREEN-13 or SCREEN-14. |
| `unavailable` | The read failed, or the daemon is older than the app. |
| `reference` | Static text about Delphi itself, such as what a setting means or what a host can do. |

`reference` is never styled as data, never carries a count or a status chip, and never stands in for the operator's own data. A panel about the operator's missions, sessions, config or quotas is `live`, `not wired` or `unavailable`, never `reference`.

**SCREEN-9. Numbers, chips and rows come only from a daemon read.** Fixture data appears only in a browser or dev build, under a persistent `FIXTURE DATA` banner. The Tauri app never selects the fixture bridge, and an app test asserts that path. [151/9.3#9]

**SCREEN-10. A control with no daemon method is drawn disabled with `Not live yet`.** It is never an enabled button that does nothing. Where no method exists, this covers: [151/9.3#10, 151/12.3#2, 151/12.3#3, 151/12.3#4, 151/12.3#5, 151/12.3#6, 151/12.3#7, 151/12.3#8, 151/12.3#9]

- the routing of `+ Expand this section`;
- Bookmark;
- scratchpad sync;
- `Run delphi doctor`;
- `Propose Ratified Changes`;
- `Resume in Chat`.

**SCREEN-11. Two prototype buttons are removed, not drawn as `Not live yet`.** They are `Pin Notebook` in the mission notebook and `Approve Direction` in Work Output's picture view. [151/11.1#2, 151/12.3#11]

**SCREEN-12. A slice that only brings a screen into line with the prototype adds no app method, no grant and no daemon read.** A missing read or write is built under the spec that owns it. There is exactly one exception: the read-only window command `usage`. It is a Tauri command in `app/src-tauri/src/lib.rs`, listed in `APP_COMMANDS` (`crates/delphi-engine/src/egress.rs`). It sends only `usage.get`, a method the app key already holds under `read`. No other window command may cite this exception. [151/9.3#11, 151/12#4, 151/12.4#3, 151/12.9#3]

**SCREEN-13. These items are not served, so they are `not wired`:** [151/9.3#14, 151/9.3#16, 151/9.3#17, 151/9.3#18, 151/9.3#19, 151/9.3#20, 151/9.3#21, 151/9.3#22, 151/9.3#23, 151/9.3#24, 151/10.4#2, 151/12.3#14]

- quota meters;
- the `[connectors.*]` read;
- a mission's intent, guardrails and workstreams;
- a "featured" flag for articles;
- the capability matrix's live status column;
- a Council's dissent count, where `OState.councils` lacks it;
- the write paths behind the controls in SCREEN-10.

**SCREEN-14. These are also not served:** [151/11.5#7, 151/11.5#9, 151/11.5#10, 151/11.5#11, 151/11.5#15, 151/11.5#16, 151/11.5#19, 151/11.5#20, 151/11.5#21, 151/11.5#22, 151/11.5#23, 151/11.5#24]

- a Council's lint result;
- a mission's pause state, steward and workstream status. The `held` field is a held folder, not a pause;
- a session id on history records, and a session's title or summary on the older history reads. Grouping those records by time would be a guess;
- a picture of a project file outside an indexed document, through the page image read `/v1/image`;
- a document's figure as a Work Output entry;
- a "spec brief" page kind, and a link from a lesson to a topic.

What is and is not served about roles and skills is in SCREEN-92 and SCREEN-93.

## 3. The window: title bar, sidebar and shared style

**SCREEN-15. One title bar, 52px high.** The left side holds the six role dots, the small `delphi` wordmark and the button that collapses the sidebar. The right side holds the workspace switcher and the connection indicator. No text is cut off at a window 1,024 px wide. [151/2.1#2, 138b/19.3#3]

**SCREEN-16. The app's own bar needs one extra window capability.** Dragging the window by it needs `core:window:allow-start-dragging`. The operator chose to grant exactly that capability; until it is granted, the system title bar stays above the 52px bar with its title hidden. The granting work has been merged. The capability list is in "The app's boundary, key and grants". [151/9.4#9, 151/11.2#7]

**SCREEN-17. The workspace switcher is as wide as the workspace name.** Its menu lists each workspace with a status dot and ⌘1 to ⌘9. It carries a badge with the number of items waiting across workspaces. A workspace that was not checked shows `not checked`, never `0`. [138b/19.3#3, 151/9.2#23]

**SCREEN-18. The connection shows a dot and "Connected".** A click opens a popover with the pairing id, the key's grants, the daemon's version, the workspace, and "Updating…" while a refresh runs. [138b/19.3#3, review:g7-f16]

**SCREEN-19. The title row shows only the dot and one short word.** The word says how the window is connected. It has the same contrast as body text and is never truncated. The key's grants are in the popover, where they wrap and are never cut to an ellipsis, and in the indicator's `aria-label`. [151/9.2#21, 151/9.2#22, review:g7-f16]

**SCREEN-193. The app shows when a relay is running.** (decided, not built) A relay may be started without a terminal, as a background service, so the operator must be able to see that one is running. What a relay may do is in "Approval tiers, cards and answers". [review:g1-d26]

**SCREEN-20. The sidebar has three groups, then Settings.** In order: **NOW** (Chat, Decisions, Councils), **KNOWLEDGE** (Library, Work Output), **ARCHIVE & TEAM** (History, Agents & Skills). Missions and Handoffs are not in the sidebar, because they are reached from History. "Library" is the name of the Research screen; its pages are described in "Pages: search, summary and topic pages". [138b/19.3#2, review:g7-f17]

**SCREEN-21. The sidebar holds only its groups and Settings.** The groups can be collapsed and each item has an icon. There is no list of single Councils under the groups; the Councils front page lists them. [151/2.1#3, 151/2.1#8, 151/9.2#20, 151/9.5#5]

**SCREEN-22. `Decisions` is the only item with a count badge.** [151/9.2#12, 151/9.2#13, 151/10.2#3]

- The badge counts every waiting card of every kind that Decisions can hold.
- A count the daemon cannot give is `?`, never `0`.
- While the sidebar is collapsed, the sidebar button in the title row carries the same count, so a waiting card is never out of sight.
- The Library has no badge for pending proposals.

**SCREEN-23. `Councils` shows a live dot, never a count.** The dot signals running work, not a static number. [151/9.6#5]

- While at least one Council is in round 1 or round 2, a 7px `--live` dot fades between full and 35% opacity: 2.4 s, ease-in-out, alternating.
- With no live Council, nothing is shown, never `0`.
- Under reduce motion (the bridge's flag, the workspace's `/reduce-motion` or the system setting) the dot is solid and still.
- The number of live Councils is in the item's accessible name ("2 councils in session") and tooltip. It is never announced.
- An escalated Council, or a verdict waiting on `Choose & Follow`, is a row in Decisions, never the dot.

**SCREEN-24. A verdict waiting on `Choose & Follow` is a row in Decisions.** (approved, not built) The council list serves where a verdict was chosen, so the read this row needs exists. Until the row is built, `Councils` still has no count badge: the dot says a Council is running, an escalated Council is a Decisions row, and an unfollowed verdict is visible on the Council's own page. [151/10.4#2, 151/10.6#3, 151/10.6#6, review:g7-f21]

**SCREEN-25. Dark (`#1a1816`) and Light (`#f7f5f2`) modes are both supported.** In light mode, role labels must use darkened hues that meet WCAG AA, not the raw dark-mode hexes. [151/2.1#9]

**SCREEN-26. Inputs look recessed.** Text inputs, search bars (`.search-wrap` with a leading icon) and scratchpad text areas must use `--field-bg`, `--field-border`, an inset shadow and a blue focus ring. This keeps inputs visually distinct from content cards and filter chips. [151/2.1#10]

**SCREEN-27. Filters are segmented controls.** [138b/19.3#4]

**SCREEN-28. The screens use plain words.** No raw error code is shown: `kb_empty` reads "The knowledge base had nothing on this yet". Ids, hashes and timestamps sit behind a "Details" toggle on the item, never in its first lines. [138b/19.3#5]

**SCREEN-29. Every screen shares three pieces from the prototype:** the bordered view header, the centred reading column and, where it applies, the split inbox. [151/9.1#4]

**SCREEN-30. A role is drawn only as its chip.** The chip is three face cells on a plate of the role's colour (`Plate` and `Agent` in `app/src/Badge.tsx`). It appears wherever an agent appears, Chat included. The app has no seven-cell mascot. [151/10.1#3]

**SCREEN-31. The mascot fields stay in the data until `ui/` is deleted.** `mascot`, `mascot_face` and `crown` remain in `ui_spec()` in `avatar.rs` and in `app/src/avatar-spec.json`, because the frozen console still draws them and `avatar.test.tsx` pins the app's table to the console's. [151/10.1#4, 151/11.2#6]

**SCREEN-32. An external link opens in the system browser only when the operator clicks it.** It is marked `↗`. Internal Markdown and spec links open in the app without running code. [151/3#4]

## 4. Chat

Chat is a message thread between the operator and the roles.

### The thread

**SCREEN-33. Chat looks like a group text.** The operator's messages are on the right. Replies are on the left, under the role's active theme header with a subtitle for role and host. Tool checks are small pills that expand (`Ran N checks · Show details ▸`). Normal inbound turns show no raw thinking and no "external/untrusted" labels, because those are noise there. [151/2.2#2]

**SCREEN-34. A reply is rendered once.** Its raw Markdown is never shown beside it. A long reply is clamped with "Show more". Pin to notebook, Save and Copy are in a ⋯ menu on the reply, and use `app.notes_pin` and `app.kb_save`. [138b/19.4#2]

**SCREEN-35. A short thread sits at the bottom.** "Stop all" asks once and says how many tasks will stop (the count: decided, not built). So does stopping another workspace that has running tasks. Stopping one task, or the workspace the window is attached to, acts at once. The question guards against lost work and costs one click on a rare act. [138b/19.4#3, review:g7-d12]

**SCREEN-36. One segmented control filters the thread:** Replies only (the default), All activity, Tool calls, Recorded changes, and All relays. All relays stays empty until relays of host sessions are served. [138b/19.4#4]

**SCREEN-37. Only a card made by the daemon carries buttons.** Text from any agent, relay or host is drawn inert and never becomes a control. [138b/19.4#5]

**SCREEN-38. Chat has no right rail and no roster.** The roles' live status is in Agents & Skills. A waiting entry in the thread keeps its inline `Open the card`. [151/9.2#4, 151/9.2#9, 151/9.2#10, 151/9.2#15, 151/10.5#2]

**SCREEN-39. The composer and a strip of running tasks with Stop sit under the thread.** The full view of a piece of work keeps all its fields and is one click from the strip. Stop all keeps its confirmation. This is layout only. [151/9.2#19]

### The composer

**SCREEN-40. Enter sends.** In Chat's composer, Enter with no modifier does what `Send` does, and only when `Send` is enabled, with the same checks for the `control` grant, busy state and empty prompt. No driver seat is needed. When `Send` is disabled, Enter does nothing; it does not add a new line. [151/13#4, 151/13#5, 138a/13.2#3]

**SCREEN-41. Shift+Enter adds a new line, and so does Option+Enter.** [151/13#6]

**SCREEN-42. Enter never sends while an input method is composing.** For Japanese, Chinese, Korean and others, it confirms the composition. [151/13#8]

**SCREEN-43. A quiet hint sits under the box:** "Enter to send · Shift+Enter for a new line". [151/13#9]

**SCREEN-44. These keys apply to Chat's composer only.** Other text boxes, such as notes, card answers and the Council question, keep their own behaviour. With the `@` list closed, Tab, the arrow keys and Escape pass through to the text box. [151/13#10, 151/13#11]

**SCREEN-45. The composer has no `To` field.** The operator names a role by an `@` mention in the text, and the daemon decides who gets the turn ("Driving work from the app", DRIVE-42 to DRIVE-44). There are no `@` pills under the composer. [138a/13.5#2, 138a/13.3#2, 151/11.1#3]

**SCREEN-46. Typing `@` opens a list of roles.** [138a/13.5#2, 138a/13.3#2, 151/11.1#4, 151/11.1#5, 151/12.1#2, 151/12.1#6]

- It opens when `@` stands at the start of the text or after whitespace. An `@` inside a word, as in an email address, stays literal and opens nothing.
- It lists every role the operator has not blocked (decided, not built `[review:g2-d01]`). Until that is built, it lists the interactive roles (`interactive_agents` of `session.snapshot`). Each shows its badge, the active theme's display name and its role id.
- It is filtered by the text between that `@` and the caret.
- Display names come from the `info` the window already reads. The composer makes no read of its own.

**SCREEN-47. Keys in the list:** the arrow keys move, Enter or Tab picks, and Esc closes. Enter picks and does not send. [151/11.1#6, 151/13#7]

**SCREEN-48. Picking a role writes the mention into the text.** The text from `@` to the caret becomes `@<display name>`, or `@<role id>` when the display name is not one plain word, followed by one space. Text after the caret stays, because a pick must never delete what the operator typed there. So "@arch|itect hi" becomes "@<display name> itect hi", which the operator sees before sending. The app sends the text as typed, with no target of its own. [138a/13.5#2, 138a/13.3#2, 151/12.1#3]

**SCREEN-49. The list stays closed** while the caret is outside a word that begins with `@`. While an input method is composing (`isComposing` or key code 229), no key picks from it. A console that holds the driver seat does not close it. [151/12.1#4, 138a/13.3#2, 138a/13.2#7]

**SCREEN-50. Limits of the list.** Nothing is sent on a pick. A role that is not listed cannot be picked. The list does not animate. [151/11.1#9]

**SCREEN-51. The list is accessible.** The text box keeps its own role. `aria-autocomplete`, `aria-controls` and `aria-activedescendant` are set only while the list is open. A polite status line gives the number of matches. [151/12.1#5]

**SCREEN-194. The app's first screen shows one or two suggested first questions.** (decided, not built; low priority) They are plain text that the operator can edit or ignore. Nothing is sent until the operator presses `Send`. The operator chooses the wording. [review:g8-d46]

## 5. The Decisions screen

Decisions is one inbox for everything that waits on the operator. The aim is that each item is clear and short, says what follows either way, and can be answered on the spot. [138b/19#4]

**SCREEN-52. It is a keyboard inbox.** The list is on the left and the open item on the right. ↑ and ↓ move. After an answer the next item opens. An empty inbox reads "Nothing needs you". [138b/19.5#2]

**SCREEN-53. The keys answer, with a guard.** 1 to 9 answer with the item's choices. `z` opens the snooze menu, then `l` is later today, `t` is tomorrow and `b` is until I'm back. Both go through the 500 ms guard and the nonce. Enter never answers. Approval cards, Red included, are answered by click only, so that no answer happens by surprise. [138b/19.17#9]

**SCREEN-54. Every kind of waiting card has a row.** That means every kind that `waiting(state)`, `state.approvals`, the fetch list and the source-card list can hold. Each row has `Open the card`, and the detail has a control to answer it. [151/9.2#11]

**SCREEN-55. The inbox separates approvals (`CANNOT BE UNDONE`), reversible lessons and source approvals.** An approval shows a command preview verified by the daemon, and offers `Deny`, `Defer` and `Approve & Execute`. [151/2.2#3]

**SCREEN-56. Each item shows, in this order:** [138b/19.5#3, 138b/19.5#4, 138b/19.5#5, 138b/19.17#5]

1. a one-line summary, labelled as the proposing role's;
2. two lines: **"If you accept: …"** and **"If you don't: …"**;
3. the controls;
4. after the answer, what happened.

Ids, metadata and text about where it is answered are behind Details.

- For a kind whose effects are fixed in code (a digest entry, a lesson, a setting proposal, a held research entry), the daemon writes both lines from the kind and the item. They are the fields `if_accept` and `if_decline` of `app.decision_get` and `app.owed_list`. They are computed, never agent text.
- For a raised decision, the proposer may supply `if_accept` and `if_decline`, each at most 200 characters. They are drawn inert and labelled "<role> says". They are stored, and covered by the item's hash, only when given, so an older decision keeps its hash. Without them, the item shows its title and options.

**SCREEN-57. Answers by kind.** (approved, not built in part: see SCREEN-65) [138b/19.5#6]

| Item | Answers | Methods |
| :-- | :-- | :-- |
| Digest entry | Accept, Edit, Drop, Defer | `app.digest_answer`, `app.digest_review` |
| Lesson | Keep, Drop, Mark, in one click | `app.lesson_*`, `app.retro_*`, under `review` |
| Grouped item ("staged learn notes") | expands to one row each, with "Keep all" | one bound answer sent per row |

**SCREEN-58. Defer on a decision is a snooze shared by all sessions.** `app.decision_snooze {id, hash, until}`, under `answer`, records it in the daemon, so host sessions and the app agree. Defer on a card is different: see SCREEN-59. [138b/19.5#7, 138b/19.17#6, 138b/19.15#4, review:g7-c10]

| Choice | Ends |
| :-- | :-- |
| Later today | 4 hours after the snooze |
| Tomorrow | 24 hours after the snooze |
| Until I'm back | at the operator's next typed turn in the app, a console or a host session |

A snooze hides the item and changes nothing else. It never answers, expires or delays any work. A Red card can never be snoozed. The timer that brings the item back only changes what is shown.

**SCREEN-59. Defer on a card or a Red item only moves its row down the operator's list.** It never changes the expiry, and a card that times out is denied. A Red card's row and detail show when it expires. [151/9.2#14, review:g7-c10]

**SCREEN-60. The list is steady.** Cards never move under the pointer. New ones wait behind "N new: show", which also says how many are Red ("2 new, 1 Red: show"). [151/9.2#14, 151/9.2#16]

**SCREEN-61. An answered item stays marked until the operator moves on.** Then it leaves the inbox and is found in History. [138b/19.5#10, 151/9.2#14, review:g7-c09]

**SCREEN-62. An item from a host session carries a tag naming the session:** `claude-code · <thread name>`, from the record's host field. (approved, not built: neither `app.decision_get` nor `app.owed_list` returns the host field, so no tag is drawn) [138b/19.5#8, 138b/19.17#16, 138b/19.17#29]

**SCREEN-63. Only Red cards and decisions that block a running task raise a system notification.** Its text is fixed words for the kind and the role, never the item's text, because it can show on a locked screen. No kind served today blocks a running task, so today only Red items notify; a blocking kind added later notifies too. [138b/19.5#9, 138b/19.17#7]

**SCREEN-64. The app calls the system's notification service directly.** (decided, not built) No package is added. When a Red item arrives and the window is hidden, the operator gets a system notice, and clicking it opens the item. Reason: an unseen Red item is denied when it times out, so a notice prevents lost work. It approves nothing. [138b/19.17#17, 138b/19.17#30, review:g7-d19]

- It is tested first in the unsigned release build, because macOS may limit an app without Apple signing.
- If macOS refuses it, the app keeps the Dock bounce and the badge, and says so.
- Until it is built, a Red item bounces the Dock icon while the window is out of sight, and the badge shows a count.

**SCREEN-65. Two parts of the inbox are still owed.** (approved, not built) [138b/19.17#14, 138b/19.17#15, 138b/19.17#27, 138b/19.17#28]

- Edit on a digest entry, Keep, Drop and Mark on a lesson, and "Keep all" on staged notes need the `app.lesson_*` and `app.retro_*` methods. Until they exist, the inbox offers the choices `app.decision_get` gives, picked by number.
- Held research has its two lines in code, but neither `app.owed_list` nor `app.decision_get` lists it, so the inbox does not show it.

**SCREEN-66. A terminal command appears only for pairing, grants or a gate-path merge, as one line to copy.** Provisional decisions, rules, proposals and notes also show one, behind Details, until the app has methods for them. [138b/19.5#11, 138b/19.17#10]

## 6. The decision record

A decision is anything Delphi is waiting on the operator to settle. The daemon gives every one the same shape, so there is one place to look and one shape to learn. [044/1#2, 044/1#8, 044/1.2#2, 044/1.3#2]

### Shape and sources

**SCREEN-67. The daemon assembles the list.** `decision.list` and `decision.get` are a read model over three sources. The view never reads the sources directly. [044/4.1#2]

| Field | Meaning |
| :-- | :-- |
| `id` | stable, `<source>:<source id>`, for example `provisional:dec_a`; `label` is the source id that is shown |
| `source` | `card`, `provisional` or `raised` |
| `kind` | `action`, `spec`, `build`, `question`, `council`, `release` or `budget` |
| `tier` | `red`, `amber` or `open` |
| `title` | plain text, at most 100 characters |
| `requester`, `task`, `raised_at`, `timeout_at?` | who asked, for which task, when; a timeout only where the source has one |
| `payload_blake3` | the hash of what the operator is asked to judge; it changes when that changes |
| `brief` | `{summary, changes[], recommendation?, state}` |
| `choices[]` | `{id, label, effect, reversible}`, a fixed set |
| `tickable` | computed by code, never set by an agent |
| `thread[]` | the saved conversation |

[044/4.1#4, 044/4.1#5, 044/4.1#6, 044/4.1#7, 044/4.1#8, 044/4.1#9, 044/4.1#10, 044/4.1#11, 044/4.1#12, 044/4.1#13, 044/4.1#14]

**SCREEN-68. The three sources.** [044/4.2#2, 044/4.2#3, 044/4.2#4]

- **Cards** become `kind: action` with the card's own tier. The choices are `Approve once`, `Allow similar actions this task` (Amber only) and `Reject`, with their existing effects through `approval.resolve`.
- **Provisional decisions** awaiting review become `kind: build`, tier `amber`. The choices are `ratify` and `reject` (with a note), through `decisions.review`. The recommendation needs no model: it is *ratify* when `risk` is `routine` and `second` is `concurred:*`, otherwise *no recommendation*. It comes from the daemon's own `outcome: allow`, `rationale`, `risk` and `second`.
- **Raised decisions** come from the tool `raise_decision`.

**SCREEN-69. Each kind has one fixed effect.** An effect that is not in this table does not exist. [044/1.1#3, 044/4.3#3, 044/4.3#4, 044/4.3#5, 044/4.3#6, 044/4.3#7, 044/4.3#8, 044/4.3#9, 044/4.3#10, 044/4.3#11, 044/10#4]

| Kind | Tier | What accepting does | Tickable |
| :-- | :-- | :-- | :-- |
| `action` (Red card) | red | the card's decision, via `approval.resolve` | never |
| `action` (Amber card) | amber | the same | not in version 1 |
| `spec` | red | `record` | never |
| `release` | red | `record` | never |
| `build` | amber | `decisions.review`, `ratified` or `rejected` | yes, when routine and seconded |
| `council` | amber | `record` | never |
| `budget` | amber | `record` | never |
| `question` | open | `record` | yes, when the recommended choice is reversible |

`record` means: write the answer (choice id, the operator's note and conditions, the time, the surface) into the decision, emit `decision.resolved`, and deliver it to the requester as an operator message. A condition in typed text, a raiser's text or a brief cannot add an effect.

**SCREEN-70. Accepting a `spec` decision does not change the spec's status.** It records the answer and tells the requester. Changing `status:` as an effect is left for a later change, because it writes to a protected governance file and needs its own design. See "Writing and approving a spec". [044/1.1#5, 044/12#2]

**SCREEN-71. The view decides nothing and changes no approval rule.** It shows, recommends and carries out the operator's choice. Which actions raise a card, and what may be provisional, are set elsewhere. A new kind of decision needs a spec. [044/1.1#2, 044/1.1#4]

### Raising a decision

**SCREEN-72. Only `orchestrator`, `architect` and `strategist` may call `raise_decision`.** `builder`, `scout` and bundle agents may not, so a span that reads untrusted content cannot put a decision in front of the operator. The raiser cannot resolve what it raised; it receives the answer as an operator message. [044/4.4#2, 044/4.4#14, 044/10#8, 044/12#2]

| Argument | Rule |
| :-- | :-- |
| `kind` | `spec`, `question`, `council`, `release` or `budget` |
| `title` | at most 100 characters |
| `summary` | at most 400 characters: what it is |
| `changes` | up to 5 lines of at most 120 characters: what accepting adds or changes |
| `choices` | 2 to 5 of `{id, label, reversible}`; a label is at most 80 characters |
| `recommendation` | optional `{choice_id, why}`; `why` is at most 200 characters; it must name one of the choices |
| `related` | optional logical path, task id, or both |
| `if_accept`, `if_decline` | optional, at most 200 characters each |

[044/4.4#4, 044/4.4#5, 044/4.4#6, 044/4.4#7, 044/4.4#8, 044/4.4#9, 044/4.4#10, 138b/19.17#5]

**SCREEN-73. At most 10 raised decisions may be open per mission.** A second call with the same `kind`, `title` and `related` updates the open one, with a new `payload_blake3`, instead of adding another. [044/4.4#13]

**SCREEN-74. Raised text is untrusted display text.** It is stored as plain text, limited in length, with control and escape sequences removed, and it is sanitized when drawn. [044/4.4#11, 044/10#5]

**SCREEN-75. Raising emits `decision.raised`.** The relay's notice of pending decisions lists raised ones too. [044/4.4#15]

### The brief and the cost

**SCREEN-76. Every decision has a brief.** It is two or three sentences in `summary`, up to five lines in `changes`, an optional `recommendation` `{choice_id, why}`, and a `state`. [044/1#3, 044/2#4, 044/4.4#12, 044/4.5#2, 044/4.5#3, 044/4.5#4, 044/4.5#5]

| State | Meaning |
| :-- | :-- |
| `authored` | written by the raiser, or derived by code from the daemon's own facts; no model call |
| `generated` | written once by a model, for a card whose payload needs a plain explanation |
| `plain` | the model was unavailable; fixed text from the card's classified facts (tool, path, size, tier, reason); no recommendation unless a rule supplies one; the entry says so |

**SCREEN-77. A recommendation is advice.** It comes from a model or a rule and never approves anything. "No recommendation: your call" is a legitimate answer and is shown in those plain words. [044/1#4, 044/1.3#3]

**SCREEN-78. Tokens are spent on a decision once.** [044/1#7, 044/1.3#5, 044/2#10, 044/7.1#3, 044/7.1#4, 044/7.1#5, 044/7.1#6, 044/7.1#7]

| Action | Tokens |
| :-- | :-- |
| open the view, list, filter, tick, batch-accept, re-open | none |
| a raised decision's brief | none: the raiser wrote it |
| a provisional decision's brief and recommendation | none: derived from the ledger |
| a card's `generated` brief | one `fast`-tier call, at most 500 output tokens, never repeated for the same payload |
| a typed question or answer | one call each, saved |

The daemon makes a card's brief when the card first appears, not when the view opens.

**SCREEN-79. The brief is cached with the decision.** The key is `blake3(decision source id · payload_blake3 · brief prompt version · model id)`. The file is `$DELPHI_HOME/missions/<mission>/decisions/<id>/brief.json`. It holds the brief, its `state`, the tokens spent, the model and the time. It survives restarts and is not synced. [044/7.2#2, 044/7.2#3]

**SCREEN-80. A changed payload makes a new key, a new brief and a new `payload_blake3`.** The old brief is kept for the record. The entry says `the payload changed since you last looked`. A decision can only be accepted against the payload the operator saw. [044/7.2#4, 044/10#6]

**SCREEN-81. A `plain` brief is not retried in a loop.** One later retry, by `r` in the detail view, is allowed. [044/7.2#5]

**SCREEN-82. The conversation about a decision is saved.** Every typed question, reading and reply is appended to `…/decisions/<id>/thread.jsonl` with its role, text, tokens and time. A reply already given is never made again. The thread is kept with the mission's records. `delphi debug bundle` may include it only when the operator asks, because it can contain their words. [044/7.3#2]

### Resolving

**SCREEN-83. Only the operator resolves a decision.** A decision may be answered only by a console, a relay, or an app key with the `answer` permission. (The app's answer to a provisional decision is under `review`; see "The app's other actions and hardening".) `decision.resolve`, `approval.resolve`, `approval.relay_resolve` and `decisions.review` accept a call only from a console or relay client; the app has its own methods. The recorded `by` names the client. An agent, a brief, a recommendation, a model's reading of typed words, or a timer cannot call them. No code path here acts outside the sandbox, approves its own action or raises the trust of outside content. How the app answers is in "Driving work from the app". [044/1.3#7, 044/6.1#2, 044/10#2, review:g7-c05]

**SCREEN-84. What that rule protects against, said plainly.** It is a broker boundary for an agent that has only Delphi's tools, because no Delphi tool resolves a decision. Against a process with the operator's own reach it is only a confirmation: such a process can open a console as the operator does. The recorded `by` is the operator's intent, not proof that no such process pressed the key. A relay answer comes from off the machine and follows the relay rules in "Approval tiers, cards and answers". [044/6.1#2]

**SCREEN-85. Bulk ticks are dropped.** The app has none, and none is planned. This rule and SCREEN-86 hold only for the frozen console's pane, until `ui/` is deleted. There, a decision is tickable only when the daemon finds all of these true. An agent never supplies the answer. [review:g7-f22, 044/1.3#4, 044/5.4#2, 044/5.4#3, 044/5.4#4, 044/5.4#5, 044/5.4#6, 044/5.4#7, 044/10#3]

1. Its `tier` is not `red`, and SCREEN-69 marks its kind tickable.
2. It has a recommendation, and `brief.state` is `authored` or `generated`, not `plain`.
3. Its `payload_blake3` is the one the recommendation was made for.
4. For `build`: `risk` is `routine` and `second` is `concurred:*`. For `question`: the recommended choice has `reversible: true`.
5. The view has shown its detail for this payload, by opening it or paging onto it.

A decision that stops meeting these loses its tick, with a note. Red decisions are never tickable, never batched, and never resolved by a reading without an explicit confirm.

**SCREEN-86. In that pane, several safe defaults can be accepted together, and each is checked again.** At acceptance, each item's `payload_blake3` must still be the one shown. A changed item is skipped and reported (`changed since you looked`), and the rest proceed. Items run one at a time through their own method. One failure does not stop the others, and each result is shown. [044/1#5, 044/2#11, 044/5.5#3, 044/5.5#4]

**SCREEN-87. Typed answers in the operator's own words are dropped.** The app answers with an item's choices, and no typed reading is planned for it. The steps below hold only for the frozen console's pane, until `ui/` is deleted. [review:g7-f22, 044/1#6, 044/2#9, 044/6.3#2, 044/6.3#3, 044/6.3#4, 044/6.3#5, 044/6.3#6, 044/6.3#7, 044/6.3#8, 044/10#5]

1. The typed text goes to one `fast`-tier call with no tools. The call also gets the record, its brief, its choices and the saved thread. The record and brief are fenced as untrusted data, because an agent wrote them. The typed text is the operator's.
2. It returns a question (`intent: question`, with a reply) or an answer (`intent: answer`, a `choice_id`, and zero to three short plain-text `conditions`).
3. A reply to a question is saved to the thread and shown. Nothing is decided.
4. An answer is shown as a **READ AS** card with the choice and each condition, and the line `nothing is decided yet`. The operator can confirm it, keep typing to change it, or discard it.
5. Confirming resolves the decision with that choice and runs only that choice's fixed effect. Conditions are not effects: they are saved, and delivered to the requester, who acts on them under its own authority. The view never executes one.
6. A `choice_id` that is not among the choices is discarded in code, and the reply reads `I could not match that to one of the choices`. The operator can then choose normally.

A reading is never confirmed automatically, for any tier. Text that is a bare choice (`2`, `accept`) is not sent to a model.

## 7. Agents & Skills

### The roster and the role page

**SCREEN-88. The roster lists the 13 roles in two groups: Working now and Available.** A role's row shows one of those two states and no other. `info.roles` holds 14 because it includes `operator`, which is the human, not an agent. A role's status is one line built in code from its current task's step events, never the operator's prompt. [151/2.4#4, 151/10.2#2, 138b/19.8#9, review:g7-f18]

**SCREEN-89. A role's page leads with who the role is.** That is its manifest's persona core. Then come what it is doing and what it has learned: its accepted lessons, readable. Tier, turn budget, write scopes and tools are behind Details. [138b/19.8#10]

**SCREEN-90. The page also follows the reference layout.** [151/2.4#5]

- An unboxed prose overview (`15px`, `72ch`) says what the role is for, its skills and how it differs from sibling roles.
- A section **LOCAL CUSTOMIZATIONS, LESSONS, AND SKILLS** shows the Local Instance and Org Bundle layers. Local items may carry a `Candidate for system` tag, which blocks nothing.
- **Open & System Lessons** follow.
- Skills are split into **Loaded by Default**, **Authorized Skills** (with layer badges) and **Not Allowed**.
- `Teach Lesson` is on the page.

**SCREEN-91. The manifest facts, lessons and authorized skills sit above the manifest's full text.** A long `AGENT.md` must not push them out of view. [151/12.6#4]

**SCREEN-92. What is served about a role:** [151/11.5#12, 151/11.5#13, 151/11.5#18, 151/12.3#15, 151/12.3#16, 151/12.3#17, 151/12.3#18]

- its manifest's `default_tier`, `max_turn_budget`, `authorized_skills`, and the `read`, `write` and `execute` lists of `default_access_scope`, from `AGENT.md` through `kb.get /v1/doc`. The `write` list is drawn as the write scope and `execute` as the deterministic tools. These are the manifest's **defaults**, not the role's effective permissions;
- its configured tier, from `app.settings_get`; `[review:g7-f19]`
- its lessons and open notes, from `memory.role`;
- the per-role counts of lesson files and open notes, from `memory.roles`.

**SCREEN-93. What is not served:** a skill's hardening; the skills a role is not allowed; the skills it loads by default; local customizations; authorization counts; and skill counts beyond the manifest's `authorized_skills`. No read counts grants or skills used per role. One sentence on the screen names what is not served. [151/11.2#5, 151/12.3#19, 151/12.3#20, 151/12.3#21, 151/12.3#22, 151/12.3#23, 151/12.3#24]

**SCREEN-94. The page should label every manifest default as a default.** Only Default Tier is labelled "the manifest's default". Turn Budget, Write Scope and Deterministic Tools are defaults too and carry no label. (approved, not built) [151/12.6#3]

**SCREEN-95. The front matter is read by a small reader with fixed keys and no new dependency, and drawn inert.** It closes only at a line of exactly `---`, trailing spaces allowed. A key it cannot read is not drawn. A value that is only `>`, `|`, `>-` or `|-` counts as unreadable. [151/11.5#18, 151/12.6#5]

**SCREEN-96. Lesson files are tagged by where they came from.** The `workspace` source is the workspace's working copy, not a ratified one, so it must not be called ratified. [151/12.6#2]

| `memory.role` source | Tag |
| :-- | :-- |
| "<scope> ratified" | "Ratified · <scope>" |
| `workspace` (`local/memory/agents/<role>/lessons.md`) | "Workspace lessons file · not ratified" |
| any other | "Lessons file (<source>) · not ratified" |

**SCREEN-97. The app gets a switch that blocks a role.** (decided, not built) Until it exists, the app has no Quarantine control, and quarantine is `/quarantine` in `delphi chat`. [151/11.3#2, review:g2-d14]

### Skills

**SCREEN-98. The skill catalog puts Local Instance and Org Bundle skills above System skills.** It has recessed search and the filters `All`, `Local Instance`, `Org Bundle`, `Markdown + Tools` and `Markdown-only`. The last two stay disabled with `Not live yet` until a skill's hardening is served. [151/2.4#4, 151/9.3#13, 151/12.3#13]

**SCREEN-99. A skill's layer is read from its path.** It is Local Instance under `skills/custom/`, Org Bundle under `bundles/`, and System otherwise. The path is daemon data and the folders are the fixed layout of a Delphi home, so nothing is invented. No separate layer field is served. [151/10.2#4]

**SCREEN-100. A skill opens its own page.** It shows what the skill does, which roles use it, and when it was last used, from the manifest and the skill-use events. It also shows the layer, the hardening badge (`Markdown + Tools` or `Markdown-only`), the deterministic tools and templates behind it, and the rendered `SKILL.md`. The hardening badge is not served yet. [138b/19.8#11, 151/2.4#6]

**SCREEN-101. The scout's fetch failures are one health line per host.** For example: "9 of 15 runs found nothing at <host> this month". They are summed from its failure notes and not shown as a list of lessons. Stopping the recording of fetch failures as lessons is a separate change to the learning rules; see "Learning and teaching". [138b/19.8#12, 138b/19.15#3]

### Teach Lesson

**SCREEN-102. `Teach Lesson` sends the lesson to the `orchestrator` first.** The orchestrator applies the Rule of 25, checks for contradictions, and offers to extend the lesson to sibling roles. [151/2.4#5, 151/11.3#9, 151/12.3#10]

**SCREEN-103. The box.** [151/11.4#3, 151/11.4#4, 151/11.4#5, 151/11.4#6, 151/11.4#7]

1. A primary `Teach Lesson` button in the page's head opens and closes a box under the breadcrumbs.
2. The box shows the orchestrator's chip with "orchestrator · lesson promotion" and a blue tag `Routes via <orchestrator's display name>`.
3. Under them: "Teaching prompts go to <orchestrator> first, who applies the Rule of 25, checks for contradictions, and offers to expand the lesson to sibling agents."
4. Then a text area ("Write the lesson or guardrail to teach…") and the row "Also prompt <orchestrator> to apply to:", with this agent checked and two sibling roles unchecked.
5. After `Send to <orchestrator>` succeeds, the tag turns green ("Sent to <orchestrator> for review") and the button is disabled ("Sent to <orchestrator> ✓"). Opening another agent resets the box.

**SCREEN-104. The siblings are the first two other roles in roster order that the operator can address.** That is every role not blocked (decided, not built `[review:g2-d01]`); until then, the interactive roles. There is no "More roles". A role enters the header only if the daemon names it, in `info.roles` except `operator`, or in `interactive_agents`. That covers the page's own role and each sibling. A role known only from a manifest path gets no checkbox, and the box says why. [151/11.4#9, 151/12.5#3]

**SCREEN-105. `Send` calls `app.task_submit {target: "orchestrator", prompt}`.** It needs `control` and no driver seat. The mission, `expected_seq` and `turn_id` go with it as with any turn ("Driving work from the app", DRIVE-35). The prompt is a header written by code, a delimiter, and the operator's text verbatim: [151/11.4#10, 151/11.4#11, 151/11.4#12, 151/11.4#13, 138a/13.2#3]

```
Teach request for roles: <role-id>[, <role-id>…]. Check the lesson below against the Rule of 25 and the roles' current lessons for contradictions; do not write any lesson yourself.
----- lesson as typed by the operator -----
<the operator's text>
```

The roles are the ticked ones, by role id, in checkbox order. The box shows the assembled prompt before `Send`. This one call is an exception to the rule that a prompt is sent exactly as typed, because its header is code text.

**SCREEN-106. When `Send` is disabled, the box says why.** It never names a seat as the reason. [151/11.4#14, 151/12.5#4, 138a/13.5#2]

- `control` is missing, or `orchestrator` cannot be addressed.

- The text is too long: "Over the length limit by N characters: shorten the lesson or tick fewer roles." The limit is the prompt limit minus the header and delimiter for the ticked roles.

**SCREEN-107. The tag turns green only when `app.task_submit` returns a task id.** It then shows the task id and `Open in Chat`. A refusal keeps it blue and shows the refusal. It never says that the lesson was learned. [151/11.4#15]

**SCREEN-108. The orchestrator never writes a lesson itself.** [151/11.4#16, 151/11.4#17, 151/11.4#18, 151/11.4#19]

- For a rule across roles it calls `suggest_rule` (orchestrator only; `add`, `merge` or `demote`; workspace or operator scope). The change is then a `/retro` proposal.
- For one role's lesson it replies with the exact command `delphi teach <role> '<T: … D: …>'` for the operator to type. The lesson is in single quotes, and each `'` in it is written `'\''`.
- No agent tool proposes a lesson for a named role: `suggest_rule` has no `role` field, and `note` stages only for its writer.

**SCREEN-109. Finishing stays at a terminal for now.** Proposed rules appear read-only in Decisions and are accepted with `delphi retro accept`. Finishing in the app belongs to "The app's other actions and hardening". [151/11.4#20, 151/11.7#6]

**SCREEN-110. Three proposals for that later work are recorded, and bind nothing yet.** (draft, not approved) [151/11.4#21, 151/11.4#22, 151/11.4#23, 151/11.4#24]

- A typed teaching form, if one is built, is never pre-filled, and above all not from the orchestrator's reply. That would turn agent text into an operator lesson accepted at once.
- `app.retro_accept` would let the operator finish in the app. It needs the `review` grant and a change to the gate file `app_grants.toml`.
- A proposal for one role needs a `role` field on `suggest_rule`, which is a change to the learning engine.

## 8. Councils

**SCREEN-111. The front page lists every Council across missions.** Each shows its question, its state (running, awaiting your choice, ruled) and its ruling in one line. The screen opens on this page. It has search and the pills `All`, `Active` and `Decided`. Running Councils are kept apart from saved records, and saved records show a badge for a minority report. [138b/19.6#2, 151/2.2#5, 151/9.5#8]

**SCREEN-112. "New Council" opens one sheet.** [138b/19.6#3]

- It holds a question box; the seats as badges, `architect`, `red-team` and `strategist` by default, which can be added or removed; Council or Panel; the tier in plain words (Usual, Quicker, Deeper); the daemon's token estimate; and Start.
- Start is disabled until there is a question. Start is the one confirmation. It calls `app.council_start`.
- The sheet also opens from Chat, with the thread attached as an excerpt that can be removed. The excerpt keeps to the Council's context limit and is cut from the oldest end, with a mark.

**SCREEN-113. If the daemon has no token estimate before Start, a read `app.council_estimate` under `read` supplies it.** [138b/19.12#19]

**SCREEN-114. A running Council shows its seats at work.** Each seat's badge has working dots and a one-line progress note built in code from its step events. The page also shows the rounds. It shows round 2's cross-examination, the debate between seats, and the round 1 stances once they are unsealed. This state is live and not saved. [138b/19.6#4, 151/2.2#6]

**SCREEN-115. The ruling card shows, in order:** the recommendation; each seat's stance in one line; the minority report verbatim, drawn inert; "If you choose <option>: …" for each option, from the record; the choose buttons; and "Read the deliberation", folded. [138b/19.6#5]

**SCREEN-116. The operator can answer in the app or in a host session, and the first choice wins.** The record's one-answer check decides. A choice made first in a host session shows "Chosen in <session> at <time>" and no buttons. [138b/19#6, 138b/19.6#5]

**SCREEN-117. A saved Council also shows** its question and criteria, the seated roles, and a card for the **Verbatim Minority Report & Objections**: unresolved dissent word for word, plus the objections settled in round 2. A **Round 1 & 2 Log** expands. The record's path, from `council.verdict` `path`, is beside the breadcrumbs. [151/2.2#7, 151/11.5#5, 151/11.5#6]

**SCREEN-118. A seat's `recommendation` is drawn with hidden characters escaped and cut at 80 characters with an ellipsis.** This applies in the stance line and in the seat's chip. [151/12.6#6]

## 9. Library

The Library is the operator's own encyclopedia. How its pages are made is in "Pages: search, summary and topic pages".

**SCREEN-119. The front page has** a prominent recessed search bar, **Bookmarked Pages** (kept in step with each article's `☆ Bookmark` / `★ Bookmarked` toggle), **Recently built** (the four pages built last), and **Topics & Knowledge Sources**, where mounted org bundles are first-class sources. "Recently built" stands in for featured articles, because no "featured" flag is served. There is no search in the head and no `All / Topics / Lessons / Sources` pills: the front page's own search does that work. [151/2.3#3, 151/11.2#3]

**SCREEN-120. Navigation is a breadcrumb trail, not a back button.** `Library › <Topic> › <Page>` can be clicked at every level. No assumed hierarchy is built in. [151/2.3#4, review:g7-f20]

**SCREEN-121. A page has** inline `<figure>` images and a sticky side panel on the right (`wiki-infobox`) with the `Vetted` status, metadata and `Contents`. Internal Markdown and spec links open in an in-app reader. External URLs (`↗`) open in the system browser. There is no `Vouched by` row, because the page reply has no such field. [151/2.3#5, 151/11.2#3]

**SCREEN-122. Each `<h2>` has a faint `+` that shows "Expand this section" on hover.** It opens a dispatch card that sends broad synthesis or source sweeps to `scout`, and targeted code or runtime questions to `investigator`. (approved, not built: drawn `Not live yet` while no method exists) [151/2.3#6, 151/12.3#3]

## 10. Work Output

**SCREEN-123. Work Output holds deliverables only:** documents, reports, one-pagers, decks, HTML and other artifacts, designs, images, and specs. It is for documents made as part of the goal; everything else that happened belongs to History. [138b/19#5, 138b/19.8#2]

**SCREEN-124. `app.outputs_list {group?, before?}`, under `read`, supplies the list.** It lists files written by the workspace's tasks that `delphi_core::artifact::classify` places in `Artifact`, plus `specs/` files grouped by subject folder (SCREEN-129). Research records, Council records, status files and Markdown notes are not listed; they are in the Library or History. [138b/19.8#3]

**SCREEN-125. It opens on a grid.** `?view=list` gives the list. [151/11.2#4]

**SCREEN-126. A card shows a preview and the document's own title.** [138b/19.8#4]

- Images and PDFs preview as images, through a daemon read that serves only files on the Work Output list (decided, not built). The limit stops that read from opening other files. `[review:g7-c11]`
- A deck shows its first slide when the format allows, else its title.
- An HTML artifact previews in a sandboxed frame with scripts, forms, navigation and network off. Its policy is `default-src 'none'; img-src data:; style-src 'unsafe-inline'`.

**SCREEN-127. Opening a card.** An image opens in an inline review view with `Open Original`. An interactive HTML deliverable opens in the system browser. A Markdown brief opens in the Library. [151/2.3#8]

**SCREEN-128. "Made for" links the card to the moment in History that started it.** The link comes from the daemon's prompt log. The prompt's text is shown only under `private`. [138b/19.8#5]

**SCREEN-129. Specs are grouped by their subject folder,** not by number ranges, because readable chapters replace the numbers. (decided, not built) There are pills for approved and draft, and an "All specs" view. [138b/19.8#6, review:g7-c12]

**SCREEN-130. Items made in host sessions carry the session tag.** They appear once host capture exists. (approved, not built) [138b/19.8#7]

## 11. History, missions and handoffs

**SCREEN-131. History is one vertical timeline.** It is zoomed by Day, Week or Month and grouped into chapters: a mission, an epic or a spec build. It shows how the project evolved, not a sample of prompts. [138b/19.7#2, 138b/19#5]

**SCREEN-132. Milestones are its backbone:** spec approvals, merges, releases, Council rulings, decisions answered, lessons accepted, research completed and deliverables made. `app.history_timeline {zoom, before?, limit}`, under `read`, returns each with its kind, time, chapter and a title drawn from the record. It returns no bodies and no operator text. [138b/19.7#3]

**SCREEN-133. Anything that can quote the operator needs `private`.** A session summary is three lines: Asked, Did, Left open. Operator prompts fold inside the moment they started. Both come from `history.view` under `private`. A key without it sees the milestone only. [138b/19.7#4]

**SCREEN-134. Missions are chapters, and handoffs are moments with Resume** (`app.handoff_resume`). [138b/19.7#5]

**SCREEN-135. "Rewind to here" appears on a moment of a mission, under `ratify`.** It must report what it undoes before it acts; if the engine's rewind does not already do so, a dry run is added to it. [138b/19.7#6, 138b/19.12#20]

**SCREEN-136. The head carries one quiet mark:** "All 7 records verified", from the integrity check. Times are local and relative. Ids are behind Details. A plain chat turn never carries a merge or done tag. [138b/19.7#7]

**SCREEN-137. History is a read-only audit log and is excluded from export.** [151/2.4#2]

**SCREEN-138. The Mission Notebook is a Missions view, opened from a chapter of History.** It helps a person pick up where they left off. It holds **Human Intent & Why**, **Guardrails & Non-Goals**, **Where We Left Off**, linked **Workstreams**, an editable **Operator Scratchpad** and `Continue in Chat`. Intent, guardrails and workstreams are `not wired`. [151/2.3#7, 151/9.3#19, review:g7-f23]

**SCREEN-139. Each mission row has a status line** from `app.missions_list`: `last_active`, `open` and `current`. The count of tasks waiting for a model exists for the current mission only, so other rows show only the `app.missions_list` fields. [151/11.5#8]

**SCREEN-140. Handoffs is a split view with no breadcrumbs.** The list is on the left with the opened row marked, and the handoff is beside it. It reads `app.handoff_list` and `app.handoff_get`. A row only opens a handoff. `Resume` is in the opened handoff and is armed first. A stale handoff says "Choose it in the list again." [151/2.4#2, 151/11.5#17, 151/12.2#2]

## 12. The Settings screen

What each setting is and how a change is written is in "Settings and ratification in the app". This section covers what the screen shows, and the protections around ratifying in the app.

### Layout

**SCREEN-141. Settings has five tabs and opens on the first** (approved, not built: today the screen has the first four, and the third is named `Workspace & Theme`). It is the central view of `$DELPHI_HOME/workspaces/<name>/config.toml`. Which row is drawn in which tab is in "Settings and ratification in the app" (SET-71 to SET-73). [151/2.5#2, 151/2.5#3, 151/2.5#4, 151/2.5#5, 151/2.5#6, 151/9.5#7, 138b/20.5#2, 138b/20.15#10]

| Tab | What it shows |
| :-- | :-- |
| `Connectors & CLIs` | The Model & Host Capability Matrix: `claude`, `agy`, `copilot`, `codex`, `gemini` CLI, `anthropic-api`, `gemini-api` and `local-ollama` across Host, Seat and Bridged (`✓` / `~` / `—`). Also Keychain credential references and `[connectors.*]`. |
| `Routing & Quotas` | Use and remaining allowance (`oauth` / `gh` `quota_source`, the `[bridge.limits]` ledger, API spend), and `[routing]` and `[budget]`: `assignment` (`static` or `discovered`), `enable_dynamic_scaling`, `cross_provider_builder_critic`, `max_cost_class ◆`, `single_call_harness`, the budget cap and `emergency_endpoint`. |
| `Workspace & Appearance` | Window appearance (`Dark` / `Light`), `[theme] name` (`greek`, `ponies`, `adventure`), reduce motion, `[privacy] default_mode`, and the daemon guardrails (SCREEN-148). |
| `config.toml` | A live preview that marks `◆` sections, with `Run delphi doctor` and `Propose Ratified Changes (◆)`. |
| `Terminal-Only & Charter` | Each line that is set at a terminal, with a Copy button, and the charter edit, drawn disabled until its branch path is built. |

**SCREEN-142. The screen never prints fixed text as if it were the operator's `config.toml`.** The capability matrix is labelled as reference. [151/9.1#7, 151/9.3#12]

**SCREEN-143. The operator edits and ratifies settings in place, under the `ratify` grant.** Pairing, grants, and the guarded kinds of setting listed in "Settings and ratification in the app" (SET-36) are held back from this screen. The screen's text and subtitle say that settings can be changed here, never that Settings only shows them (the wording fix: decided, not built). A row or checklist that names a terminal command records only that a terminal way exists too. [138b/19#3, 138b/19#8, review:g7-c02, review:g7-d07]

**SCREEN-192. Settings shows the app key's real permissions.** It lists the grants the key holds, and never a fixed "read-only", which is wrong for a paired key and misleads the operator about what the window can do. (decided, not built) [review:g7-c03]

**SCREEN-144. A setting that cannot be changed in the app says where it is set.** Its row shows its value once a read serves it. Until then it reads "set at a terminal" and names the command where one exists: `delphi chat`, `/settings`, `/pace`, `/budget`, or `/ratify` for `◆`. There is no `Change` or `Narrow` control on such a row. The words name `delphi chat`, not "the console", because the console is frozen. [151/11.3#4, 151/11.3#5, 151/11.3#7, 151/12.3#12]

**SCREEN-145. Appearance and reduce-motion choices made for the window apply to that window only.** [151/3#2]

**SCREEN-146. The reduce-motion row shows the window's real state.** It is read-only. It reads still when `DELPHI_REDUCE_MOTION`, `NO_COLOR`, the workspace's `/reduce-motion` or the system setting says so. The bridge's environment flag alone is not enough, because it could read "off" while the window was still. The row names `DELPHI_REDUCE_MOTION`, `/reduce-motion` and the system setting, not `NO_COLOR`. It reads "not read" when the window has no state to pass. [151/11.3#6, 151/12.4#2]

**SCREEN-147. Use is shown in tokens, not dollars.** Limits are tokens, never money. The figures come from `usage.get`. The cap is shown only as "set at a terminal". [151/11.3#8, 151/11.7#4, 151/11.7#7, 151/12.4#3]

**SCREEN-148. The daemon guardrails on this screen change in both directions.** A change that widens is Red: it shows the full diff and takes one confirm. (decided, not built) Until that is built they only narrow, and lifting a role's quarantine goes through `/ratify` or `delphi chat`. [151/3#3, review:g7-d07]

### Ratifying in the app: what protects it

**SCREEN-149. The `ratify` grant is new authority.** A key that holds it can change settings, governed files and missions, which until now only a terminal could. It is given only at a terminal, by name, with `delphi app grant <name> ratify`. Terminal pairing, code pairing and an upgrade give it to no key. It is not part of `settings`, because a key paired for narrowing changes would then silently gain widening ones. `delphi doctor` warns on a carrier that cannot deny `<home>/app/**`. [138b/19.10#2, 138b/19.11#2, 138b/19.14#5]

**SCREEN-150. In-app steps are confirmations, not a boundary.** Against a process with the operator's reach, the grant, the preview, the hash and the Red styling stop nothing: it can read the key, echo the hash and apply. The diff, the Red banner and the 500 ms guard protect against a mistaken click only. The broker boundary stays: no Delphi tool, bridge method or token gives an agent with only Delphi's tools any `app.ratify_*` method. [138b/19.10#3]

**SCREEN-151. No method in this chapter's timeline, output, snooze or ratify set takes the driver seat.** Order and staleness are kept by the daemon's hash of what was shown and, for ratification, by the base check at apply. `app.history_timeline`, `app.outputs_list` and `app.decision_snooze` only read, or record what is shown. None starts work, writes a rule, or changes trust, taint or tier. [138b/19.10#4, 138b/19.10#5]

**SCREEN-152. A successful preview writes nothing, not even an `app.request` record.** A refused preview and every apply write one `app.request`. [138b/19.17#11, 138b/19.11#3]

**SCREEN-153. An apply must match its preview.** [138b/19.11#3]

- A hash from a different home, workspace, method, kind, target, base or post-state is refused.
- A change to `ratified.lock` or the mission between preview and apply is refused with `ratify_stale`.
- An expired preview is refused.
- A successful apply is the same engine event as the console's, with `by: app:<key name>`.

**SCREEN-154. A preview belongs to the key that asked for it.** The binding hash (version 2) also covers the app key's name. Another key's apply is refused with `ratify_unknown` and does not use the preview up. The daemon's engine holds the previews. If recording or reloading fails after the change was written, the result is reported as applied, with a warning. [138b/19.17#21]

**SCREEN-155. A Red change is shown whole and applied with the same click.** Every target in `RED_TARGETS` previews as Red. Red covers, among others, a `base_url`, a harness `command`, an `env_allow` entry, a hook, a relay allowlist entry, `GOVERNANCE.md` and a manifest write scope. The view shows the whole projected diff, every changed key, none collapsed, with no default focus. Apply refuses within 500 ms of the diff being drawn. No Red apply raises a dialog: the charter forbids presenting a local confirmation as a defence, and the operator chose the same click with a full Red diff. [138b/19.11#4, 138b/19.14#4]

**SCREEN-156. Some things are held back.** [138b/19.11#5]

- A key classed as secret has no Apply, and its value never reaches the app.
- A `specs/` path previews as refused.
- Pairing and grant methods do not exist on the app socket.
- `app.pending_ratify` and `app.ratify_apply` refuse each other's targets. (approved, not built: `app.pending_ratify` does not exist yet)

**SCREEN-157. A setting is secret by its name, whatever its value.** That is any setting whose name, or any part of its path, is `api_key`, `token`, `secret` or `password`, or ends in `_key`, `_token`, `_secret` or `_password`. It is masked and has no Apply. The check for secrets in a diff reads only added and removed lines. [138b/19.17#23]

**SCREEN-158. The `setting` kind covers only the ratified blocks of `config.toml` today.** It does not cover live keys, or the overrides store that `settings.set` writes; such a target is refused with `ratify_unsupported`. It will cover every setting except the guarded kinds in SET-36 of "Settings and ratification in the app" (decided, not built). `SPEC.md` is not pinned in `ratified.lock`, so a preview of it is refused as not governed. [138b/19.17#12, review:g7-d07]

**SCREEN-159. A target is one plain value.** It names a key inside a block, so it has at least two parts. A whole block (`relay`, `hooks`) is refused, and so is an inline table at any depth, also inside a list. Each is refused with `ratify_unsupported`, until settings in table form can be changed in the app (SET-17 of "Settings and ratification in the app"; decided, not built). [138b/19.17#24, review:g7-d07]

**SCREEN-160. Paths are checked for links and letter case.** A target is refused when the path from the workspace or home down to the served file, the edit path, the ratified copy, `ratified.lock` or `config.toml` passes through a symbolic link. A name that differs only in letter case from a pinned name or a name on disk is refused too. The check runs at preview, at apply, and again under the scope's ratification lock. There, `ratified.lock`, the live bytes and `config.toml`'s previous contents are checked again before the write and any rollback. A file preview over an edit nobody ratified is refused with `ratify_pending`. [138b/19.17#22]

**SCREEN-161. A manifest change is Red unless proven otherwise.** It counts as not Red only when the engine's own manifest reader reads both versions and their front matter is equal. These make it Red: a byte-order mark, a carriage return, a front matter line starting `---` or `...`, a missing delimiter, or a manifest the reader refuses. Every operator-scope (`op:`) manifest, agent or theme, is Red. [138b/19.17#25]

**SCREEN-162. The local-peer check needs a process id above 0 and runs only for app connections.** Its refusal carries `reason: "ratify_not_local"`. [138b/19.17#25]

**SCREEN-163. In Delphi's own repository, a ratification never edits the file in place.** In a repository holding `merge-gates.toml`, applying to a listed path or a charter-class file leaves the working tree as it was and creates the branch `ratify/<preview_id>` with exactly the previewed diff. The app then shows one command to copy that pushes the branch and opens the pull request. The daemon does not push, because that would add a place where it starts a process, and a gate-path change ends at a terminal anyway. `[review:g7-f51]` The branch uses the engine's existing git worktree code, and the app starts no process. [138b/19.11#6, 138b/19.10#6, 138b/19.15#2]

**SCREEN-164. A batch with one stale member applies nothing.** Neither ratify method takes a batch yet; the slice that adds a batch form must meet this. (approved, not built) [138b/19.17#19, 138b/19.17#32]

## 13. Connecting a host from Settings

The operator can run `delphi connect <host>` from the `Connectors & CLIs` tab without leaving the app. The command itself is described in "The plugin, the launch path and delphi connect".

**SCREEN-165. It covers five hosts:** `claude-code`, `agy`, `copilot`, `codex` and `gemini`. It uses the same dry-run plan as the command, and one click in place of the command's question. A command to copy was not enough by itself: it forces the operator out of the app for routine setup that the daemon can already plan without a terminal. [152/1#2, 152/1.2#3]

**SCREEN-166. Three daemon methods serve it.** [152/2#3, 152/2#4, 152/2#5, 152/3#2]

| Method | Grant | What it does |
| :-- | :-- | :-- |
| `app.connect_status` | `read` | Runs the read-only `--status` check for the five hosts. Returns the status (`configured`, `missing`, `stale`, `incompatible` or `unknown`), the channel and the next action. |
| `app.connect_plan` | `read` | Runs `--dry-run` for a host and `connect`, `update` or `remove`. Returns the exact `argv`, target paths, the binary's `sha256` and `plan_blake3`. |
| `app.connect_run` | `control`, with a 500 ms click guard and a nonce | Runs exactly the planned operation. |

The first two write nothing.

**SCREEN-167. A run needs a matching plan and one click, with no typed phrase.** (decided, not built) `app.connect_run` runs only when `plan_blake3` matches the latest dry-run plan. Otherwise it refuses, and the app falls back to showing the CLI command. The reason is that changing a host's configuration without showing and binding the exact target paths weakens the operator's review. [152/2#5, 152/3#3, 152/6~Options-considered#2, 152/6~Options-considered#3, review:g7-d01]

- The daemon passes the operator's consent on to the command it starts. The consent is tied to that one plan and works once. Without it the run fails, because the command would ask its own question at a terminal the daemon does not have.
- There is no public command-line option that skips the question.
- Until this is built, the screen asks for a typed phrase and the run fails for that reason.

**SCREEN-168. No existing check is weakened.** The path and owner checks, the binary `sha256` verification and the refusal inside agent seats all stay. The host binary's digest is checked again before it runs. [152/1.1#2, 152/3#3]

**SCREEN-169. Nothing connects, updates or removes by itself.** Each needs a fresh dry-run plan and the operator's click on `Confirm & Run`. [152/1.1#3, review:g7-d01]

**SCREEN-170. The matrix has a `Host Connect` column** with `Connect…`, `Update…` and `Remove…` on rows that can be hosts. An action calls `app.connect_plan` and opens an inline **Dry-Run Plan & Consent** card. The card shows the exact command, the binary's digest, the target paths, `Confirm & Run` and `Copy Command`. When the window lacks `control`, it offers only `Copy Command`. (`Remove…` and `Copy Command`: decided, not built) [152/2#7, 152/2#8, review:g7-d01]

**SCREEN-171. The app does not start `delphi connect` itself.** The daemon does, because the app must stay behind the key's grants and the fixed list of places that may start a process. [152/6~Options-considered#4]

## 14. The console's decisions pane (frozen)

The frozen console draws the same decision record in its own pane until `ui/` is deleted. Only fixes apply here. The console in general is in the two "Frozen" chapters.

**SCREEN-172. The pane is a linear feed:** one column, one unboxed entry per decision. `/decisions` with no argument opens it. [044/2#3, 044/11#9]

**SCREEN-173. The top of the list.** [044/2#6, 044/5.1#2, 044/5.1#3, 044/5.1#4, 044/7.4#2]

- When something is needed, the header strip reads `⟦x?x⟧ <role>: N decisions needed · mm:ss remaining`. The timer is the earliest `timeout_at`, and is left out when no decision has one. Otherwise the idle badge strip shows.
- The count line reads `N decisions · K can take the recommendation`, with `a  tick every recommended item` at the right.
- The filter row has one chip per kind present, in the order action, spec, release, build, council, budget, question. Chips are coloured by tier; the active one is filled and bold. At the right it shows `summaries cached · 0 tokens   f change`. `f` moves to the next chip and wraps.

**SCREEN-174. Entries are ordered Red, then Amber, then open, oldest first within a tier.** Each takes five rows: the marker `❯`, tick box, dim id, title, tier and kind, and age; the summary on at most two rows; the recommendation row; and a blank row. The tick box shows only when tickable. The recommendation row is `✔ recommend accept · <why>` or `no recommendation: your call. <why>`. [044/5.1#5, 044/5.1#6, 044/5.1#7, 044/5.1#8, 044/5.1#9]

**SCREEN-175. Titles are red for `red`, orange for `amber` and plain for `open`.** The tier is always printed too, so nothing depends on colour. With `NO_COLOR`, only the colour changes. In this pane red is used only for Red-tier decisions, not for errors. [044/1.3#6, 044/2#5, 044/5.3#2]

**SCREEN-176. A filtered list shows one kind,** and its count line reads like `2 builds · hiding 3 other decisions`. `a` ticks only tickable items in the current filter. `esc` clears the filter. The filter never changes what a batch may include. [044/5.2#2]

**SCREEN-177. An unopened tickable decision shows `[?]`.** `space` and `a` cannot tick it. The list says `N not opened yet: open one (enter) to read it before it can be ticked`. The older card inbox follows the same rule: its approve-all `a` takes only cards shown in focus mode. [044/5.4#7]

**SCREEN-178. `y` with ticks opens a confirm page.** It asks `Accept N recommendations?`, lists each title with its exact effect in one line, then `not included: these need you one at a time` with the Red and other non-tickable items, then `Each acceptance is signed as you and logged`. `enter` accepts and `esc` goes back. [044/2#11, 044/5.5#2]

**SCREEN-179. The detail view, top to bottom:** [044/2#7, 044/6.2#2, 044/6.2#4, 044/7.3#2, 044/7.4#2]

1. a back line with `n of N · ↑ previous · ↓ next`, within the filter;
2. the id and title; the tier, kind, requester, task and how long it has waited;
3. one line with the file, the diff size, `d shows the diff`, and `summary cached, 0 tokens` or `summary generated · <n> tokens`;
4. **WHAT IT IS** and **WHAT IT ADDS OR CHANGES**;
5. a **RECOMMENDATION** card with the reason, **Accept recommendation** and the other choices; or a **NO RECOMMENDATION** card with the choices, nothing selected and no accept button;
6. the note `Prompt for more: type below to ask about this decision. Nothing is decided until you choose.`;
7. the prompt bar and the footer.

A Red decision with a recommendation shows `Red: you decide, nothing is ticked for you`. A saved thread shows under **EARLIER ON THIS DECISION · saved with it, 0 tokens to reopen**. A reply shows its cost when it arrives, and the footer's token count includes the spend.

**SCREEN-180. The prompt bar appears only in the detail view.** The list, the filtered list, the confirm page and the empty state have the footer and no prompt. In the detail view the bar belongs to that decision, not to the chat. Its placeholder is `or type here to answer in your own words`. [044/2#8, 044/5.1#10, 044/6.3#2, 044/9#2]

**SCREEN-181. After a decision, the pane moves to the next one in the filter.** When none is left it says `Nothing needs you.`, with the number of running tasks and the decisions of the last hour, each in its tier colour. [044/2#12, 044/6.2#5]

**SCREEN-182. Keys.** While the prompt holds text, `enter` sends the text and does not take the focused choice. [044/6.2#3, 044/6.3#8, 044/9#2]

| View | Keys |
| :-- | :-- |
| List | `↑ ↓` move · `enter` open · `space` tick · `a` tick every recommended item in the filter · `y` review ticks · `f` next filter · `esc` clear the filter, then leave · `shift+left` chat |
| Detail | `↑ ↓` previous or next · `tab`, `shift+tab` or `1`–`9` choose · `enter` take the focused choice · `d` diff or payload · `r` retry a `plain` brief · `esc` back |
| Confirm | `enter` accept · `esc` back |
| A reading shown | `enter` confirm · keep typing to change it · `tab` back to the choices · `esc` discard |

**SCREEN-183. A 300 ms guard ignores answering keys** just after a decision appears, after the pane opens, and on the confirm key. [044/5.5#5, 044/10#7]

**SCREEN-184. The pane adapts to its width.** The screen is pure data, and its golden screens are under `ui/test/snapshots*`. [044/8#3, 044/8#4, 044/8#5, 044/8#6]

| Size | Behaviour |
| :-- | :-- |
| 100 × 34 | five entries fit; more scroll |
| 80 × 24 | a summary shows its first sentence on one row; the recommendation row stays; the filter row drops the `summaries cached` text; WHAT IT ADDS OR CHANGES shows two lines; the prompt bar is one row |
| under 60 wide | the tier and kind wrap under the title; the chips become one `show: <kind> (f)` label |

## 15. Building and checking a screen

**SCREEN-185. A visual check compares the app with the prototype.** `node app/dev/visual-check.mjs` builds the app with fixture data and captures both, panel by panel, in dark and light. It writes the pairs side by side to an ignored directory outside `app/src`. [151/9.5#2, 151/9.5#20]

**SCREEN-186. It runs these fixture states:** zero cards, one card of each kind, 50 cards, a 120-character summary, disconnected, and read-only. [151/9.5#14]

**SCREEN-187. The check has limits.** It compares no pixels, adds no npm dependency, makes no network call beyond its local server and writes nothing else. It is not a CI check; adding it to CI needs its own pull request, because `.github/` is gate-changing. Without Chrome it exits non-zero and names the reason. [151/9.5#16, 151/9.5#17, 151/9.5#18]

**SCREEN-188. `built` does not mean conformant.** The visual check is necessary but not sufficient. A slice's record may say `state: built` and carry a second line, `conformance: owed: real-daemon capture, operator comparison note`. Its pull request repeats that line. It changes to `conformance: met` only when the record holds all of these: [151/9.5#19, 151/10.3#2, 151/11.6#10, 151/12.7#2, 151/12.7#3, 151/12.7#4, 151/12.7#5, 151/12.7#6, 151/12.7#7]

- the structural results of the check;
- the image pairs, on the pull request;
- one capture against a real daemon, in a scratch `--home <tmpdir>`;
- the operator's own comparison note.

A note alone does not close it. No PNG is committed.

**SCREEN-189. Missions, History and Handoffs are compared against a real daemon** in a scratch `--home <tmpdir>` with invented sessions, not the browser fixture. The fixture holds no private records. [151/9.4#8]

**SCREEN-190. The Decisions screen owes a side-by-side capture against v2,** recorded in a follow-up pull request. (approved, not built) [138b/19.17#18, 138b/19.17#31]

**SCREEN-191. A change that adds a method to a grant carries `crates/delphi/tests/app_grants.toml` with its code.** The test `app_grants.rs` holds that file equal to the grants in code, so the two cannot go in separate pull requests. The file is a gate path, so the operator merges it at a terminal. The app bridge's method table (`app/src-tauri/src/client.rs`) changes with it when the answer list changes, because the bridge's test holds the two equal. See "Merging to main". [138b/19.17#4, 138b/19.17#8, 138b/19.12#21]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| The 52px title bar, switcher, connection indicator and collapsible sidebar render in dark and light; light-mode role labels meet WCAG AA. [151/5#2, 151/9.5#4] | SCREEN-15, SCREEN-17, SCREEN-18, SCREEN-21, SCREEN-25 |
| Every text input, search bar and scratchpad uses the recessed tokens. [151/5#3, 151/9.5#10] | SCREEN-26 |
| Chat shows operator bubbles on the right, role bubbles on the left under theme headers, tool pills that expand, no thinking text and no right rail. [151/5#4, 151/9.5#9] | SCREEN-33, SCREEN-38 |
| In the read-only and paired states, the title row shows the dot and one short word, the popover shows the grants, and the `FIXTURE DATA` banner is present. [151/9.5#11, review:g7-f16] | SCREEN-9, SCREEN-18, SCREEN-19 |
| With the sidebar collapsed, the waiting count is in the title row. [151/9.5#12] | SCREEN-22 |
| In each fixture state, every waiting card is reachable from Decisions; a card of each kind opens from there, and one opens from its entry in the thread. [151/9.5#13, 151/9.2#18] | SCREEN-38, SCREEN-54 |
| Decisions separates approvals, reversible lessons and sources, with a command preview verified by the daemon. [151/5#5] | SCREEN-55 |
| Councils opens on its front page with its pills, shows the live round 2 view, and shows a saved Council with verdict, verbatim minority report and expandable log. [151/5#6] | SCREEN-111, SCREEN-114, SCREEN-117 |
| A mission opens into a notebook with its sections and an editable scratchpad. [151/5#7] | SCREEN-138 |
| The Library has its front page, bookmarks, bundle sources, clickable breadcrumbs, side panel, figures, in-app Markdown and hover expand. [151/5#8] | SCREEN-119, SCREEN-120, SCREEN-121, SCREEN-122 |
| Work Output shows image previews and an inline image view, and opens HTML in the browser. [151/5#9] | SCREEN-126, SCREEN-127 |
| Agents & Skills shows all 13 roles, the skill layers and filters, unboxed role prose, and Teach Lesson through the `orchestrator`. [151/5#10] | SCREEN-88, SCREEN-90, SCREEN-98, SCREEN-102 |
| Settings shows its five tabs in order, the matrix, use, routing and the `◆` boundary. [151/5#11, 138b/20.5#2] | SCREEN-141 |
| Settings lists exactly the grants the key holds, for a read-only key and for a paired key, and nowhere says that it never changes settings. [review:g7-c02, review:g7-c03] | SCREEN-143, SCREEN-192 |
| "Stop all", and stopping another workspace with running tasks, ask once with the task count; stopping one task or the attached workspace asks nothing. [review:g7-d12] | SCREEN-35 |
| Defer on a card moves its row down and leaves its expiry unchanged. An answered item stays marked until the selection moves, then is gone from the inbox and present in History. [review:g7-c09, review:g7-c10] | SCREEN-59, SCREEN-61 |
| In the unsigned release build, a Red item that arrives while the window is hidden raises a notice of fixed words, and a click opens the item; where macOS refuses it, the Dock bounce and badge remain and the app says so. [review:g7-d19] | SCREEN-63, SCREEN-64 |
| The preview read serves a listed image and PDF and refuses a file that is not on the Work Output list. [review:g7-c11] | SCREEN-126 |
| `npm run build` passes; component and state tests pass; each screen is compared by eye with its reference. [151/6#3] | SCREEN-1, SCREEN-185 |
| Enter sends once; with `Send` disabled it neither sends nor adds a line; Shift+Enter and Option+Enter add a line; with the `@` list open Enter picks; during composition it does neither. [151/13#12] | SCREEN-40, SCREEN-41, SCREEN-42, SCREEN-47 |
| The composer has no `To` field. `@` at the start of the text or after a space opens the list, and `@` inside a word does not. A pick writes the mention, keeps the text after the caret and sends nothing. [138a/13.5#2, 138a/13.3#2, 151/12.1#3] | SCREEN-45, SCREEN-46, SCREEN-48, SCREEN-50 |
| Teach Lesson: tests cover the prompt header, the refusals without `control` or without an `orchestrator` that can be addressed, a send that succeeds while a console holds the driver seat, the tag rule and inert drawing. [151/11.6#6, 151/11.4#14, 138a/13.7#3] | SCREEN-105, SCREEN-106, SCREEN-107 |
| Only `delphi app grant <name> ratify` gives `ratify`; a key without it is refused every `app.ratify_*` method; `delphi doctor` warns on the fixture carrier. [138b/19.11#2] | SCREEN-149 |
| A preview changes no byte of the workspace or home; each mismatched, stale or expired apply is refused; a good apply matches the console's event. [138b/19.11#3] | SCREEN-152, SCREEN-153 |
| Every Red fixture previews as Red with the whole diff; Apply refuses within 500 ms; a count of dialogs and windows stays at zero. [138b/19.11#4] | SCREEN-155 |
| No secret value appears in the bridge's traffic; a `specs/` path is refused; no pairing or grant method exists on the app socket. [138b/19.11#5] | SCREEN-156 |
| In a fixture core repository, the working tree is unchanged and `ratify/<preview_id>` holds exactly the previewed diff. [138b/19.11#6] | SCREEN-163 |
| `if_accept` and `if_decline` match fixtures for each fixed kind; supplied lines are inert, labelled, limited and hashed, and a changed line refuses the answer; a snooze changes nothing else; a Red card cannot be snoozed; a notification carries only kind and role. [138b/19.11#7] | SCREEN-56, SCREEN-58, SCREEN-63 |
| `app.history_timeline` returns no operator text and no bodies; a key without `private` sees milestones only; rewind needs `ratify`. [138b/19.11#8] | SCREEN-132, SCREEN-133, SCREEN-135 |
| `app.outputs_list` lists exactly the fixture's `Artifact` files and specs; the HTML preview runs no script, loads nothing from the network and cannot navigate; each spec fixture lands in the group of its subject folder. [138b/19.11#9, review:g7-c12] | SCREEN-124, SCREEN-126, SCREEN-129 |
| Each changed screen matches v2 in a recorded side-by-side capture; no text is cut at 1,024 px; nothing animates under reduce motion; every new string not typed by the operator passes the inert fixtures. [138b/19.11#10] | SCREEN-1, SCREEN-15, SCREEN-23, SCREEN-37, SCREEN-190 |
| `app.connect_status` and `app.connect_plan` write no file and start no host CLI. [152/5#2, 152/6#3] | SCREEN-166 |
| `app.connect_run` refuses without `control` and on a wrong plan hash, and runs only the verified fixed `argv`. One click completes a real connect, update and remove with no terminal; the consent is refused for another plan and on a second use. [152/5#3, review:g7-d01] | SCREEN-167, SCREEN-168 |
| Settings shows the `Host Connect` actions, `Remove…` and `Copy Command` included, and `Confirm & Run` asks for no typed phrase. [152/5#4, 152/6#4, review:g7-d01] | SCREEN-170 |
| In the console pane, the list, filtered list, confirm page and empty state have no prompt bar; every screen has the footer; the detail view has both. [044/11.1#2] | SCREEN-180 |
| A fixture with one Red card, one Amber card, one provisional and three raised decisions yields six entries in order. [044/11.1#3] | SCREEN-67, SCREEN-68, SCREEN-174 |
| Titles are coloured by tier; tier and kind are printed; the text is the same with `NO_COLOR`. [044/11.1#4] | SCREEN-175 |
| Red, `spec`, `release`, `council`, `budget` and Amber cards, builds that are not routine or not seconded, and questions with an irreversible recommendation have no tick box, and `a` never ticks them. [044/11.1#5] | SCREEN-69, SCREEN-85 |
| The filter shows one kind, `a` stays inside it, `esc` clears it, and chip counts equal the entries. [044/11.1#6] | SCREEN-173, SCREEN-176 |
| Opening, listing, filtering, ticking and batch-accepting make zero model calls; a card's brief makes one call per `payload_blake3`; a changed payload makes one more and says so. [044/11.1#7] | SCREEN-78, SCREEN-80 |
| With no model, a card's brief is `plain`, says so and has no recommendation; `r` retries once. [044/11.1#8] | SCREEN-76, SCREEN-81 |
| A batch skips and reports an item whose payload changed; the others proceed; each is signed `by` the console. [044/11.1#9] | SCREEN-86 |
| A typed answer resolves nothing until confirmed; an unknown `choice_id` is discarded; a condition is saved and delivered, never executed; the call has no tools and agent text is fenced. [044/11.1#10] | SCREEN-87 |
| `decision.resolve` refuses an agent span or bundle agent; an app key without `answer` cannot answer a raised decision; `raise_decision` refuses `builder`, `scout` and bundle agents; the raiser cannot resolve; an eleventh open one is refused; a repeat updates. [044/11.1#11] | SCREEN-72, SCREEN-73, SCREEN-83 |
| The thread survives a daemon restart and reopens with no model call. [044/11.1#12] | SCREEN-82 |
| At 80×24 and 100×34 every console screen matches its golden, and the 300 ms guard ignores an early answering key. [044/11.1#13] | SCREEN-183, SCREEN-184 |
