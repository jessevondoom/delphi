---
id: rewrite-app-boundary-and-grants
title: "The app's boundary, key and grants"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, app]
---

# The app's boundary, key and grants

Delphi's desktop app is a window on a running Delphi daemon. The operator uses it to see who is working and on what, follow a Council, read the knowledge base and find what the team made. When a terminal has vouched for the app, it can also ask the daemon to do things.

The app has two parts. The **window** is a web page that draws what it is given. The **bridge** is a small Rust program inside the app that talks to the daemon. The window never talks to the daemon itself.

What the app may do depends on what it can prove:

- **Without a key** the app attaches to the daemon's **narrator socket**, which only reads.
- **With a paired key** it attaches to the **app socket**. **Pairing** is the act by which the operator, at a terminal, has the daemon record the app's public key. The app then proves that key on every connection.
- A **grant** is a named list of methods that a key may call. A key starts with few grants, and the operator adds others one at a time.

This chapter covers the app's boundary, how it is built, pairing, the proof, the grants `read`, `request` and `update`, the consent action and the key store. Answering cards and starting work are in "Driving work from the app". Later actions are in "The app's other actions and hardening". Settings are in "Settings and ratification in the app". The current screen design is in "Screens".

Everything here is approved. Sections 11, 12 and 13 are marked `(approved, not built)`.

## 1. What the app is, and its boundary

The app attaches to two sockets at most, listens on none, and runs nothing that an agent or a document sent.

- **APPB-1. Purpose.** The app shows what no host shows: activity across sessions, a Council's deliberation, the knowledge base and what the team produced. These are documents, lists and graphs, which a character grid draws badly. [111/1#4, 111/1#7]
- **APPB-2. What it may do.** The connection decides. [120/2#8, 120/3#6, 111/7#2]

  | The app has | It attaches to | It may |
  | :-- | :-- | :-- |
  | no paired key | the narrator socket | read, as the terminal narrator could, and no more |
  | a paired key | the app socket | call the methods of the grants the key holds at that moment |

  The rules that keep the narrator socket read-only are the daemon's, and the app does not change them.
- **APPB-3. Never a console token.** The app never holds a console token, never opens the console, relay or host socket, and never asks for their scopes. The reason: the daemon gives an acting token only to a client at a terminal, and a window has no terminal. So the app has a scope of its own, `app`, which a terminal vouches for and which can be revoked. The terminal rule is not relaxed for any other client. [111/2#2, 111/7#3, 120/1#4, 120/1.1#2, 120/8#2]
- **APPB-4. Same machine, same user.** The app talks only to a daemon on the same machine, running as the same user. There is no remote use. [120/1.1#4]
- **APPB-5. Platforms and signing.** There is no Windows build, because the daemon's sockets are Unix sockets. The bridge builds only where Unix sockets exist, and no Linux build has been made. There is no signed or notarized build: the operator has no Apple Developer ID and accepts the system's prompt for an unsigned app. [111/1.1#5, 111/1.1#6, 111/9#6]
- **APPB-6. No listener.** The app opens no port and no socket of its own. The window talks to the bridge through the framework's in-process channel. A page served to a browser on `127.0.0.1` was not chosen, because an open port needs its own authentication and cross-origin rules, and it has no window of its own. [111/2#4, 111/1.2#2]
- **APPB-7. Model text is text.** Markdown from an agent or a document is drawn in full: headings, emphasis, links, lists with tasks, quotes, tables, rules, fenced code and pictures. The text is first turned into data, and elements are made from that. [111/2#6, 111/8#5, 120/8#3]
  - Nothing is ever parsed as HTML. Raw HTML in the text is shown as text.
  - The page's content policy allows no remote resource, and the window loads nothing from the network.
  - A picture beside a workspace document is asked of the daemon, which decodes it and sends pixels. A picture on the web is named, and opens outside the app.
  - A document's front matter is shown as its facts and tags.
- **APPB-8. Files the app writes.** The app writes no file under a project. Under the Delphi home it writes its key in `<home>/app/` (APPB-38) and, once built, its consent credential there (APPB-107). A file that another chapter gives the app is defined there. The window's own preferences, such as its theme and which sections are folded, are kept in the window's local storage. [111/2#5, 120/12#4, 120/15#4]
- **APPB-9. Three things outside its window.** Each is started by a click. [111/2#7, 111/2#8, 111/2#9, 111/2#10]

  | Action | Limits |
  | :-- | :-- |
  | *Show in the Finder* a file that the daemon listed or an agent named | The file must be inside the workspace or a registered project's folder once links are followed. It is revealed, not opened. |
  | *Open* such a file in the system's browser or viewer | Only a page or deck (`.html`), a document (`.pdf`, `.md`, `.txt`), a picture or a recording. Never a program, a script or an archive. The list is fixed in the bridge. |
  | *Open a web address* in the system's browser | `http` or `https` only. |

  A deck is HTML and belongs in the browser, as do pictures and recordings. An opened page runs in the browser, not in the app.
- **APPB-10. Processes the app starts.** The app starts `delphi daemon where`, whose output it reads as data, and the system opener (`/usr/bin/open -R`, and `open` or `xdg-open`) for the three clicks above, each on a target the bridge has checked. Starting a daemon from the app is in "Driving work from the app". Nothing that the daemon, an agent or a document sent is ever run. Each process start is listed in `crates/delphi/tests/spawn_sites.toml`, whose test scans the app. [111/2#10, 111/7#4]
- **APPB-11. What is not a candidate for a grant.** Merging, releasing and editing governed files are not on the list of possible grants. Merges stay as "Merging to main" says. [111/7#5, 120/5#10]

## 2. How the app is put together

The bridge does the talking and holds the fixed list of calls. The window only draws.

- **APPB-12. Where it lives.** The app is in `app/`, outside the Cargo workspace. `app/src` is the window (TypeScript and React), and `app/src-tauri` is the bridge (Rust). The app has its own lock files. The workspace's dependency policy and CI do not cover it until a later spec brings it into a release. [111/3.1#2]
- **APPB-13. Finding the daemon.** The bridge runs `delphi daemon where`, which prints the socket paths, the roles with their colours, the avatar table and the name pool. [111/3.2#2, 111/3.2#3, 111/8#2]
  - It looks for `delphi` in `DELPHI_EXE`, then `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`, because a window started from the Finder has no shell `PATH`.
  - It always names a workspace: `DELPHI_WORKSPACE`, else `default`. Without a named workspace the command resolves one from the folder it runs in, and fails outside a project.
  - If the command fails, the bridge computes the default workspace's narrator socket itself (`<home>/run/<hash>.narrator.sock`, with the hash that `delphi_core::spawn::layout` makes) and uses its built-in copy of the avatar table.
- **APPB-14. Attaching to the narrator socket.** The bridge calls `auth.issue` with scope `narrator`, then `hello` with protocol major 1. It keeps two connections, one for calls and one for `events.subscribe`. It uses its own small client of newline-delimited JSON-RPC. It does not depend on `delphi-core`, which would bring SQLite and an async runtime into a program that needs neither. [111/2#2, 111/3.2#4]
- **APPB-15. A fixed list of calls.** The window's code cannot name a method. It calls the bridge's commands, and each command stands for one listed method. On the narrator socket the list is a subset of the daemon's narrator allowlist: `session.ping`, `events.subscribe`, `session.snapshot`, `observe.state`, `observe.snapshot`, `kb.search`, `kb.get`, `usage.get` and `approval.list`. Through `kb.get` the bridge asks for six reads only: `/v1/search`, `/v1/documents`, `/v1/doc`, `/v1/image`, `/v1/kinds` and `/v1/collections`. Methods on the app socket are bounded by the grants in section 7. [111/2#3]
- **APPB-16. Passing things on.** The bridge forwards the daemon's notifications (`event`, `delta.frame`, `resync_required`) to the window, coalesced. [111/3.2#5]
- **APPB-17. Not connected.** The bridge does not start a daemon by attaching: that would attach as the console, which needs a terminal. With no daemon, the window says so and says how to start one. The bridge keeps retrying, and attaches again when the daemon restarts. A refusal from the daemon reaches the window as an error, not as a crash. [111/3.2#6, 111/6#15]
- **APPB-18. How the window stays current.** The window keeps no folded state of its own. It asks for `observe.state` at start and after a reconnect, and again at most every 300 ms after an event. The activity stream is `observe.snapshot` (the newest events of the kinds the daemon folds) plus what arrives live. [111/3.3#2, 111/9#3, 111/9#4]
  - `delta.frame` carries live text only. The bridge forwards it and the window does not draw it yet.
  - Tool calls reach the stream only while the window is attached, because the daemon's snapshot leaves them out. An earlier tool call is not shown after a restart.
- **APPB-19. It runs as a plain web page.** With no bridge present the window reads a fixture, so every screen runs in a browser and in tests without the app or a daemon. The fixture was recorded from the terminal narrator's simulator before that was retired, and is kept by hand. [111/3.3#3, 111/6#14]
- **APPB-20. Building it.** `app/dev/build.sh` runs every check, builds an unsigned `Delphi.app`, and runs a smoke test on the built app. An app built on the machine opens without a prompt. The guide is `docs/guides/desktop-app.md`. The dependency gate requires every version to be exact and hashed, three production packages, and no install script. [111/8#9, 111/6#14]

## 3. What the window shows

These are the app's first screens and the rules behind them. "Screens" holds the current layout and visual language.

### Look

- **APPB-21. Colour.** Warm greys, dark by default, and light when the system is. A role's colour is the only saturated colour on screen. Role colours are sent by the daemon's CLI (`delphi_core::research::role_look` and its light pair). They are never a table of the app's own. [111/4#3]
- **APPB-22. Two light colours for each role.** One colour cannot be both bright and readable as text, so a role has two on a light surface. Both are in the avatar library (`chassis_rgb_light`, `fill_rgb_light`; `role_look_light`, `role_fill_light`), whose tests hold these rules and keep every pair of roles at least as far apart as before. [111/4#4]

  | Colour | Used for | Contrast |
  | :-- | :-- | :-- |
  | text colour | the role's name; the console's glyphs | 4.5:1 on white, on a cream terminal and on the app's light surfaces |
  | fill, brighter | chips, bars and strokes; a host's chip, because its text is dark | 3:1 on those surfaces as a graphic, with a dark face on it at 4.5:1 |

- **APPB-23. An agent is always written one way.** On one line: a filled chip with its three face cells, then its name in bold in its colour, then `(role)` in regular grey. [111/4#5]
  - The chip's face is dark on the fill in both themes. The face is the avatar table's for what the agent is doing: idle, working, thinking, waiting, success, surprise, alarm or escalated.
  - An idle or working face blinks in the table's own frames (the scout, one eye at a time). Each chip starts a blink 9 to 33 seconds after its last, so that no two blink together. A thinking face looks left and right. A waiting face has a slow ring. All of it stops under the system's reduce-motion setting.
  - A role's manifest page is headed by the large form, the table's mascot: crown, seven-cell face, chin.
  - The bracket badge is the terminal's form and is not drawn in the app.
  - When an older `delphi` sends no name of its own for a role, the role is written once.
- **APPB-24. The mark and the menu.** The mark is six small rounded bars, in the colours of the orchestrator, strategist, architect, scout, red-team and builder, before the word `delphi`. Menu items span the column, with a smaller note under the label (how many are live, how many wait). Sections with a capital heading fold. The whole menu hides behind one button. [111/4#6, 111/4#7]
- **APPB-25. Names.** The app shows the names that the daemon's CLI sends, which are the active theme's, and holds no theme's names. An older `delphi` sends role ids, and the app shows those. [111/4#8, 111/8#3]

### Screens

- **APPB-26. Who is speaking.** A `task.output` event names no agent, so the stream takes the speaker from the task: the `target` that its `task.created` named, else the flow the state records. A flow that is not a role, such as a build, is shown as the orchestrator's. [111/8#4]
- **APPB-27. Long replies.** A reply over 600 characters shows its start and a button for the rest. [111/8#5]
- **APPB-28. Activity.** A stream of what agents said, read and recorded, newest first, each entry tinted in its role's colour. Beside it is the roster of agents, with what each is doing and its model family. A card shows when something waits on the operator. [111/5#2]
- **APPB-29. Council.** The question, the stages, and one column for each seat with its lens and family. While the Council runs, an activity stream sits under the seats and can be narrowed to one seat. In the blind round a seat's words are shown nowhere: the window shows that the seat is working and what it reads. Once the verdict is in, the verdict and the dissent take the stream's place, and the stream folds under them. [111/5#3]
- **APPB-30. Knowledge base.** A start page, a page of results, and a page for each document showing its label, its status and who vouched for it. The start page has search, the collections with their counts, what changed last, and how many proposals wait. It shows nothing about searches that came up short, because the narrator socket does not say. A listing holds at most 200 documents. [111/5#4, 111/8#6]
- **APPB-31. A document is read on a page of its own.** Wherever a document or item is chosen (a search result, a work output item, a manifest), it takes the full width of the content, with one clear button back to where it was opened from. Choosing the screen's menu item goes back too. The app shows at most the menu and one column of content beside it, plus the roster on Activity. The reason: a column beside a list is not legible. [111/5#5]
- **APPB-32. Work output.** What the team produced for a mission, grouped by what is there, in a grid or a list. It does not assume specifications and code, because many projects are research and reports. [111/5#6, 111/8#7]
  - It is drawn from the document listing and the state: documents under `missions/`, research summaries (a summary and its sources file shown as one), context, memory, what agents recorded as changes, and builds. A group with nothing in it is not offered. A mission's generated status page is listed only when the mission has nothing else.
  - The list says what a thing is and who made it. Where it lives and when it changed are on the item's own page. Every item carries a picture of what it is.
  - The maker is the role that recorded a change, or the `author` the listing gives. A role is written as an agent always is. Any other author, such as the operator or an import, is a plain name. A daemon that sends no author leaves it out.
  - Skills, manifests and the charter are configuration, not output, and are not listed here.
  - The listing holds the 200 most recently changed documents of the workspace that the daemon serves. A registered project's own folder is listed only by a daemon that indexes it.
- **APPB-33. Agents and skills, and Settings.** Agents and skills lists each role with a manifest under `agents/` and each skill, and opens a manifest in the reader. A role that the daemon says is not allowed or is switched off is marked. Settings shows the window's own preferences and, read from `session.snapshot`, the daemon's approval mode, budget, solo mode, and what is running and waiting, with where to change them. Changing settings from the app is in "Settings and ratification in the app". [111/5#7, 111/8#8]
- **APPB-34. No new narrator reads.** The app's first screens are drawn from `kb.get` and `observe.state`. `projects.list` and the page methods stay off the narrator allowlist. [111/5#8]
- **APPB-35. No project switcher.** The title row shows the workspace's name and folder and switches no project. A daemon serves one workspace, projects are registered inside it, and none of the narrator reads takes a project. A project switcher would need a daemon read that is scoped by project, and so its own spec. Switching between daemons is in "The daemon, one per workspace". [111/8#11]

## 4. Pairing: a terminal starts the app

The operator runs `delphi app` at a terminal. Starting the app that way is the vouching, so there is no prompt to answer.

- **APPB-36. `delphi app` needs a terminal.** It refuses when its input is not a terminal, by the same test that the console's attach uses. No ticket is then issued. [120/2#2, 120/7#3]
- **APPB-37. The ticket.** The command attaches to the daemon as a terminal client and asks for a pairing ticket (`auth.pair_ticket`): 32 random bytes, good for one use within 60 seconds. It starts the app's executable directly and passes the ticket on an inherited pipe. The ticket is never in an argument, an environment variable or a file. [120/2#3, 120/2#4]
- **APPB-38. The key.** On first run the app makes an Ed25519 key pair. The private key is kept in `<home>/app/key.json`, readable and writable only by the operator (mode 0600, in a directory of mode 0700), on every system, while the app is not signed with a stable identity. The key never leaves the machine and the daemon never sees it. [120/2#5, 120/12#4]
- **APPB-39. Why a file and not the keychain.** macOS ties a keychain item to the code signature of the build that wrote it. An unsigned or ad-hoc-signed app has a new identity at every build. After each update it could not read its own key until the operator allowed it in a system dialog or paired again. A dialog that comes with every update teaches the operator to allow without reading. When the app is signed with a stable identity, a later amendment makes the keychain the store on macOS again, moves an existing key into it and deletes the file. [120/12#3, 120/12#6]
- **APPB-40. A key left in the keychain by an older build.** It is read once, written to the file and removed from the keychain. When it cannot be read (the system's dialog was refused), the app falls back to read-only, and `delphi app` pairs it again. [120/12#7]
- **APPB-41. What the daemon records.** The app connects to the app socket and sends `app.pair {ticket, public_key, app_version}`. The daemon checks the ticket and then discards it. It records the public key in `operator/app-keys.json`, a protected path that no agent can write, with the time, a short name that the terminal printed, and the grants `read` and `request`. The terminal prints the key's short name and its grants. "Driving work from the app" says when pairing at a terminal gives more. [120/2#6, 120/2#7]
- **APPB-42. Later starts need no ticket.** From a terminal or from the Finder, the key is enough. An app with no paired key attaches on the narrator socket and reads. [120/2#8]
- **APPB-43. Listing and expiry.** `delphi app list` shows the keys with their grants and last use. A key unused for 180 days is removed. [120/2#9]

## 5. Pairing by a code

An app that was opened on its own shows a short code. The operator types that code at a terminal.

- **APPB-44. The request.** An app with no key sends `app.pair_request {public_key, app_version}` on the app socket. It is one of three methods that an unauthenticated connection may call, with `app.pair` and `app.hello`. The daemon keeps the request pending and answers `{code, expires_in}`. The code is 7 characters in the style `K7Q-4M2`, from an alphabet with no look-alikes. It comes from the daemon's random source and is bound to this public key and this connection's instance. [120/13.1#2]
- **APPB-45. What the app shows.** The code, with the words "Waiting for you to approve this at your terminal". The app cannot approve, widen or skip. [120/13.1#3]
- **APPB-46. Approving.** `delphi app approve` lists the pending requests (the key's fingerprint, the app's version, how long ago) and asks the operator to type the code shown in the app's window. A matching code records the key. Pressing Enter alone approves nothing, so a local process that files a request and waits for an Enter is not approved. The command refuses with no terminal and inside an agent seat. The daemon makes its own check, `at_terminal(peer.pid)`, the one `auth.pair_ticket` uses. No agent can approve. [120/13.1#4]
- **APPB-47. No card for pairing.** A card needs a task and a span, and a pairing request has neither. A card is also answered by a click and not by typing the code, which would give up the point of the code. So the terminal command is the approval. [120/13.1#4]
- **APPB-48. Limits.** At most 3 requests are pending, each good for 2 minutes and one approval. At most 6 are made in an hour. Past a limit the request is refused with the limit named, and an `app.refused` event is written. A second request from the same public key replaces its first. A wrong code is a refusal, and 3 wrong codes against one request cancel it. [120/13.1#5]
- **APPB-49. Grants.** A key approved by code holds `read` only. `delphi app approve --grant request`, typed at the same prompt, or a later `delphi app grant <name> request` gives `request`. [120/13.1#6]
- **APPB-50. After approval.** `app.pair_requested` and `app.pair_approved` are recorded, and `delphi app log` prints them with the key's name. The key is then proved like any other. The path changes only how a key comes to be recorded. [120/13.1#7, 120/13.1#8]

## 6. Every connection proves the key

A signature over a fresh challenge opens a session. There is nothing to store or replay.

- **APPB-51. The app socket.** The app socket is `<hash>.app.sock`, beside the others, with the same file permissions and the same check of the peer's user id. Connecting to it fixes the scope `app`. File permissions and a user-id check alone were not enough: any program running as the operator could connect, with nothing to tell it from the app and nothing to revoke. [120/3#2, 120/1.2#2]
- **APPB-52. The challenge.** On connect the daemon sends a 32-byte nonce. The app answers with its key's short name and a signature over the nonce, the socket's path, the daemon's instance id and the protocol version. The daemon verifies it against the recorded public key. [120/3#3]
- **APPB-53. The session.** A good signature opens a session that lasts as long as the connection. There is no bearer token to store or steal. A recorded exchange cannot be replayed, because the nonce is new each time and the signature names this daemon and socket. [120/3#4]
- **APPB-54. A refusal.** A bad signature, an unknown key or a revoked key closes the connection and writes an `app.refused` event. [120/3#5]
- **APPB-55. No lockout.** The daemon always sends the challenge, and a valid key's signature is never refused for the failures of others. A refusal costs the caller, not the listener. [120/3#5]
  - After a connection's first failure the daemon waits before it answers the next from the same peer. The wait doubles, to a cap of five seconds.
  - The daemon limits the unproven connections that one peer may hold at once, and those that the whole socket may hold.
  - The cost is kept per peer (the process id where the platform gives it, else the user id), per key name claimed in the hello, and for the socket as a whole. A process running as the operator can start new processes and so change its process id. The per-peer cost stops accidents and noise. The global ceiling and the per-name cost stop the rest from locking a valid key out.
  - The reason: the proof is an Ed25519 signature and the ticket is single use, so guessing is not the threat. A lockout let any process of the operator's keep the app out with 5 knocks a minute. A hostile process running as the operator can always interrupt its own daemon. The goal is that no cheap or accidental process can.
- **APPB-56. The refusal log.** After the first twenty `app.refused` events in a minute, each further one adds to a count that is written once a minute. [120/3#5]
- **APPB-57. Grants apply at the next call.** The session carries the key's grants as they are at that moment, so a grant given or taken away applies to the next call. [120/3#6]

## 7. Grants

A key may call what its grants list, and nothing else.

- **APPB-58. One table and one gate file.** The lists live in one table in code and in `crates/delphi/tests/app_grants.toml`, which is in `merge-gates.toml`. A pull request that changes that file cannot be merged on a chat quote and needs the operator at a terminal. A test fails when the app socket can reach a method that the file does not list under a grant. [120/4#2]
- **APPB-59. How a new grant comes to exist.** An approved spec or amendment names it and lists its methods, the gate file lists them, and tests cover them. [120/5#2]
- **APPB-60. No key gains a grant by an upgrade** of the app or the daemon. The operator gives it at a terminal with `delphi app grant <name> <grant>`, and takes it away with `delphi app grant <name> --remove <grant>`. [120/5#3]
- **APPB-61. `read`.** Everything the narrator scope reads, plus the read methods of the encyclopedia. Nothing in it writes. Other chapters add reads to it, and the gate file is the full list. [120/4.1#2]
- **APPB-62. Other grants.** This chapter defines `read`, `request` and `update`. `jobs`, `answer`, `control`, `private`, `review` and `ratify` are listed in the gate file and defined by the neighbouring app chapters. Some grants were foreseen here, and naming one approves nothing. Those entries carry these limits: [120/5#4, 120/5#5, 120/5#6, 120/5#7, 120/5#8, 120/5#9]

  | Grant | Would allow | Limit |
  | :-- | :-- | :-- |
  | `curate` | pin a topic for everyone, start a topic, reading lists, mark a page read for agents to see | touches only library and topic files |
  | `review` | keep or drop a provisional note, mark an item wrong, confirm a claim | writes memory that the operator alone may write, so it needs its own red-team pass |
  | `settings` | change config keys from a fixed list | never keys that widen an agent's authority |
  | `answer` | answer an approval card | the widest; to be the last considered, because it amends the rule that Red actions are answered at a terminal |

## 8. The `request` grant

`request` lets the app ask the daemon to start work that the operator could start from a terminal without being asked anything.

- **APPB-63. The methods.** [120/4.2#2, 120/4.2#3, 120/4.2#4, 120/4.2#5, 120/4.2#6, 120/4.2#7]

  | Method | What it starts | What the app sends |
  | :-- | :-- | :-- |
  | `app.research_continue` | a further run on a topic | topic id; optionally a section anchor; optionally a note the operator typed |
  | `app.research_ask` | a new research topic from a follow-up question | the question the operator typed; optionally the topic id it follows |
  | `app.page_rebuild` | a rebuild of a topic page | page slug |
  | `app.page_dispute` | a dispute on a statement's claim | claim id; a note the operator typed |

  `app.research_cancel`, also under this grant, is in "The app's other actions and hardening".
- **APPB-64. Ids and typed text only.** The app sends identifiers and what the operator typed into a field. It never sends text taken from a page, a source or an agent. The daemon looks up what an id refers to. So nothing a document says can become a request. A parameter that the table does not list is refused. [120/4.2#8, 120/4.2#9, 120/7#8]
- **APPB-65. The daemon's rules still apply.** A request runs as the operator's, under the same budgets, limits and trusted-list rules as the same command at a terminal. Anything in it that would raise a card raises it where cards are raised. The app shows that something waits. No `request` method answers a card; the `answer` grant is in "Driving work from the app". [120/4.2#10, 120/12#5]
- **APPB-66. Limits.** 30 requests an hour for each key, and 4 running at once. Past a limit the call is refused with the limit named. [120/4.2#11]
- **APPB-67. The record.** Each request writes an `app.request` event with the key's name, the method and the ids. `delphi app log` prints them. [120/4.2#12]
- **APPB-68. Typed text.** It is the operator's and carries no taint. It is at most 2,000 characters, and is data to the scout, as a console prompt is. [120/4.2#13]
- **APPB-69. What the window shows.** With a key that holds `request`, the four page actions are buttons. Without one they copy a command to the clipboard, and the app says how to pair (`delphi app`). The title row shows whether the window is read-only or paired, and the grants it holds. Each request shows its state from events the app already reads: queued, running, done, refused and why, or waiting on a card elsewhere. [120/6#2, 120/6#3, 120/6#4]

## 9. Revoking a key

`delphi app revoke <name>` ends a key and the work it started.

- **APPB-70. It takes effect at once.** The key is removed and its open connections are closed. [120/2#9]
- **APPB-71. It cancels the key's work.** Revoking a key, or taking away its `request` grant, cancels every request the key started that has not ended. [120/2#9]

  | Work | When it stops |
  | :-- | :-- |
  | a research run | through the research queue's own cancel |
  | a page rebuild | at its next check: before its writer's model call, and once more before the page file is written. A rebuild past that last check runs to its end, and its `app.request` event says that the revoke came after it. |
  | a request still being admitted | at its next step |

- **APPB-72. What is recorded.** Each cancelled request writes `app.request` with state `cancelled` and reason `revoked`, naming its request id and never text. `app.revoked` carries `requests_cancelled` (the count and the ids) and `left_running`. So does `app.granted` when `request` is taken away. [120/2#9]
- **APPB-73. A request during the revoke.** A request admitted while the revoke runs is refused by a second check of the key's grant after admission, or it is cancelled. It is never left running. [120/2#9, 120/7#11]
- **APPB-74. An update is not stopped.** An update that the key started runs to its end, because an install ended halfway can leave a broken program. The revoke names it in `left_running`. [120/2#9]

## 10. The `update` grant

`update` lets the app ask the daemon to install the latest stable release. It is off by default, and each update is approved at a terminal unless the operator has said otherwise.

### Asking and approving

- **APPB-75. How it is given.** Never at pairing, and never through an upgrade. `delphi app grant <name> update` at a terminal gives it, and `--remove` takes it away. [120/13.2#2]
- **APPB-76. One method, no parameters.** `app.update_apply` takes nothing. The app cannot name a version, URL, channel or path, and a call with any parameter is refused. The daemon applies only what `delphi update` would apply on its own. [120/13.2#3, 120/13.3#6]
- **APPB-77. The gate file.** `app_grants.toml` lists `update` with its one method, and the tests that hold the table cover it. [120/13.2#11]
- **APPB-78. Approval by a typed code.** Without the standing `--auto`, a call becomes a **pending update request**. [120/13.2#6]
  - One request waits at a time, and a second key's request is refused while it does. It is good for 10 minutes, and is then dropped and changes nothing.
  - It has a short code, made as a pairing code is. The code is returned only to the app connection that filed the request. The app shows it with "Waiting for you to approve this at your terminal: type this code".
  - `delphi app approve` lists what waits and asks the operator to type that code. Enter alone, or a wrong string, approves nothing. 3 wrong codes cancel the request. So a local program can cancel a request by guessing, which is a nuisance and no more.
  - With no terminal, or inside an agent seat, the command refuses.
  - The proof is two things together: a client attached to a terminal, and a code that only the app's window shows.
  - There is no console card, for the reason in APPB-47.
- **APPB-79. The two terminal methods.** `app.update_pending` lists the request with the key's name and the release that the daemon found, and never the code. `app.update_approve {code}` compares the code in constant time, and needs console scope and `at_terminal(peer.pid)`. [120/13.2#6]
- **APPB-80. Standing authorization.** `delphi app grant <name> update --auto`, at a terminal, records that this key's update requests skip the approval. It covers nothing but `app.update_apply`. It is a visible record in the key store: `delphi app list` shows `update (auto)`, and an `app.granted` event names it. `--remove` or `delphi app revoke` ends it. [120/13.2#2, 120/13.2#7]
- **APPB-81. Limits.** Only a version newer than the installed one, on the stable channel. There is no downgrade: `--rollback` and `--allow-downgrade` stay at a terminal. One apply an hour for each key. For any key, none until 10 minutes after a failed apply or an hour after an install, and none while one runs. [120/13.2#8]

### Applying

- **APPB-82. The same checks as `delphi update`, no more.** They are the SHA-256 of the tarball against the release's `.sha256` asset, a run of the new program's `--version`, and the app rules in "Releases, install and update". Nothing checks the release's attestation (`gh attestation verify` is documented, not run). So an update from the app is exactly as authentic as one at a terminal, and a compromised release would reach the machine either way. [120/13.2#4]
- **APPB-83. How the daemon applies it.** The daemon starts the program it is running as (`std::env::current_exe`) with: [120/13.2#5]

  ```
  update --no-restart --review --only-newer --version v<approved> --workspace <name> --home <home>
  ```

  - The child is detached, with no terminal, no inherited descriptor above 2, a private temporary directory and a minimal environment. The daemon ends the child's whole process group when it is done or out of time.
  - `<approved>` is the release that the daemon found and the operator approved, or that a standing `--auto` covered. The daemon makes it from what `update --check` printed, never from the app.
  - An install of any other release is a failure, written as `app.update_refused` with the reason `installed_different_release`.
- **APPB-84. `--review`.** The release's changes to the built-in agents and skills stay pending for `/ratify` instead of being ratified unseen. The operator reviews them in `delphi chat` afterwards. Until then agents keep running the ratified copies. [120/13.2#5]
- **APPB-85. Which program may be started.** It must be the canonical path of the installed `delphi`, owned by the user. Every folder above it must be owned by the user or root and closed to group and other writers. [120/13.2#5]
- **APPB-86. The process-start site.** It is listed in `crates/delphi/tests/spawn_sites.toml`, a gate file, with two clauses: apply, and the read-only check. Nothing else may start it. [120/13.2#5]
- **APPB-87. No lock is shared** with a `delphi update` run at a terminal or with an install, and none is added: `delphi update` takes none, and replaces the file by renaming. What stands in its place is the daemon's own in-process flag, the limits of APPB-81, and `--only-newer`. With it, `delphi update --version` refuses a release that is not newer than the program installed at that moment (exit 3, nothing installed). So a program updated by hand after the daemon looked is never put back. The refusal is written as `app.update_refused` with the reason `not_newer`. [120/13.2#8]
- **APPB-88. A daemon that stops during an apply** ends the child and its group first. A marker file beside the presence file (`<run>/<h>.update.lock`, holding the child's process id and start time, mode 0600) is written when the child starts and removed when it ends. A new daemon uses it to see an apply that outlived an earlier daemon, and starts none while that process is alive. [120/13.2#8]
- **APPB-89. After an apply.** The daemon does not restart itself, so running daemons stay on the old code. The daemon sets `restart_pending`, which its presence file and its `app.update_state` events carry. The start screen shows it as "restart when idle", with a copy button for `delphi daemon restart`. The running app keeps running, and its next start uses the new build. [120/13.2#9]
- **APPB-90. The record.** Every request writes an `app.request` event (key name, method) and the outcome: `app.updated` with the versions, or `app.update_refused` with the reason. `delphi app log` prints them. [120/13.2#10]

### Knowing that a release exists

- **APPB-91. The check.** At start and every 6 hours the daemon runs `<current_exe> update --check --home <home>`. It is read-only, and only what that command prints is parsed, bounded. The daemon keeps the result in memory as `update_available`, a version string or null. [120/13.2#13]
- **APPB-92. The presence file.** It carries `update_available` and `restart_pending` (a bool) as optional fields. `version` stays 1, readers ignore unknown keys, and the file is rewritten when a field changes. [120/13.2#13]
- **APPB-93. The banner.** The start screen and title row show "Update to vX available", from the attached daemon's presence file, with a copy button for `delphi update`. Only when the key holds `update` is there also an "Update now" button, which sends `app.update_apply`. [120/13.2#13]

## 11. Judging an update by what is installed (approved, not built)

This section is the contract between the daemon's update caller (`crates/delphi-engine/src/app_update.rs`) and `delphi update`. The caller decides from the identity of the installed program, never from the updater's words or exit code alone. The section can be built without the matching updater work in "Releases, install and update". [120/14#4]

### The call

- **APPB-94. The exact program.** The caller resolves the updater's real path once and starts exactly that path, not a `PATH` lookup. Before the call it records that file's sha256 and `--version`. [120/14#6]
- **APPB-95. Asking for the status exit.** The argument list stays as in APPB-83, with no `--status-exit`. When the caller wants the status exit it sets `DELPHI_STATUS_EXIT=1` in the child's environment. A program that supports it behaves as with `--status-exit`, and an older one ignores it. There is no help probe, and no `doctor --json` probe decides anything, so a program replaced between the decision and the start cannot make the caller use a stale answer. [120/14#5, 120/14#7, 120/14#3]
- **APPB-96. Exit codes.** [120/14#9, 120/14#10, 120/14#12, 120/14#18, 120/14#26]

  | Exit | Meaning in this call |
  | :-- | :-- |
  | 0 | The program is installed. Without the status exit this holds even when a follow-up is incomplete. The updater prints `Installed <tag>`, so a caller that parses only exit 0 keeps working. |
  | 1 | A failure. |
  | 3 | Not newer: a skip. |
  | 4 | Only with the status exit: installed, follow-up incomplete. The caller shows the three status lines (`step:`, `state:`, `repair:`). |

- **APPB-97. The interim.** While no installed updater supports `DELPHI_STATUS_EXIT`, the variable is ignored and exit 0 means what the table says without it. The opt-in then works through the program's own support, with no change here. [120/14#8, 120/14#75]

### Reconciling

- **APPB-98. Every result is reconciled.** After any exit code, a signal, a timeout, a missing or unparseable output, and even when `Installed <tag>` parses, the caller reads the installed identity of the exact path again, read-only (`--version` and the file's sha256). It decides from that. [120/14#15]
- **APPB-99. Two separate classes.** The caller reports both, and does not call a result a failure because the program is unchanged. [120/14#16, 120/14#17, 120/14#18, 120/14#19, 120/14#20]

  | Class | Values |
  | :-- | :-- |
  | Call outcome | `success` (exit 0, or 4 with the opt-in), `skip` (exit 3), `failure` (exit 1 or another code), `ambiguous` (signal, timeout, missing output) |
  | Binary change | `changed-to-approved`, `unchanged` (identity equals the value before the call), `changed-other` |

- **APPB-100. What is reported.** [120/14#21, 120/14#22, 120/14#23, 120/14#24, 120/14#25, 120/14#26, 120/14#27, 120/14#28]

  | Outcome | Program | Report |
  | :-- | :-- | :-- |
  | skip | unchanged | a skip |
  | success | unchanged, equals approved | success, `approved_verified` true (identical bytes, or already installed) |
  | success | unchanged, not approved | failure: "the updater reported success, but the installed program is not the approved one" |
  | success or exit 4 | changed to approved | success |
  | failure | unchanged | failure, no change; the retry rule of APPB-103 |
  | failure or ambiguous | changed to approved | `approved_verified` true, follow-ups unknown |
  | any | changed to something else | failure, reported |

- **APPB-101. `restart_pending` has one rule.** It is true when the installed program's identity differs from the running program's, and false otherwise. No exit code sets it. The rule takes precedence over a skip: after exit 3 the flag stays true when installed and running differ, and a stale flag is cleared when they are equal. A skip changes only the reported outcome. [120/14#11, 120/14#12, 120/14#13, 120/14#14, 120/14#45]
- **APPB-102. Three facts, never merged.** `approved_verified` (the installed identity equals the approved release), `restart_pending`, and `skipped_this_call` (this call exited 3). [120/14#43, 120/14#44, 120/14#46, 120/14#47]
- **APPB-103. No blind retry.** The caller never re-runs a changing command because of a failed or ambiguous result alone. After reconciling it may offer one retry, only when the installed identity is unchanged from before the call and only when the operator confirms. A retry is the same command. That command, not the caller, resumes a journal left by an earlier run, and the caller does not read the journal to decide. [120/14#48]

### The approved digests

- **APPB-104. What an approval records.** An approval is of a version, for the platform this app runs on. At approval the app reads the release's signature-verified checksum file and records, for that platform, every digest it lists: `archive_sha256` (the release archive) and, when listed, `exe_sha256` (the extracted executable). The caller never takes a digest from the updater's output. It passes what it recorded in the child's environment, as `DELPHI_EXPECT_ARCHIVE_SHA256` and `DELPHI_EXPECT_EXE_SHA256`. [120/14#29, 120/14#30, 120/14#31, 120/14#32, 120/14#33]
- **APPB-105. What a supporting updater does.** [120/14#34, 120/14#35, 120/14#36, 120/14#37, 120/14#38, 120/14#3]
  - It hashes the archive before unpacking it. A mismatch exits 1, with nothing staged and nothing changed.
  - It hashes the staged executable in the verification step, before any backup or journal is written. A mismatch exits 1, with nothing changed.
  - A variable that is unset or empty is skipped.
  - When it resumes an earlier install, it applies the expectations only if the journal records the same expected digests. Otherwise it completes the old install unchecked and prints "resumed an earlier install; digests not enforced". It never abandons the old install to enforce the new expectation, so a new install cannot strand an old one.
- **APPB-106. Enforcement is never assumed.** The result carries `archive_digest` and `exe_digest`, each `enforced`, `unverified` or `not_supplied`. [120/14#39, 120/14#40, 120/14#41, 120/14#42]
  - `enforced` needs both a supplied digest and the updater's matching line (`verified: archive`, `verified: exe`). A supplied digest with no line is `unverified`, and an old updater prints none. Exit 0 proves nothing about it.
  - If an aggregate `digest_enforced` is kept, it is `enforced` only when every supplied digest is, `unverified` when any supplied digest is not, and `not_supplied` when none was supplied.
  - After the call the caller reads the installed file. With `exe_sha256`, `approved_verified` reports `identity`. A mismatch is reported as a wrong install that was not prevented, because an older updater cannot check. Without it, `approved_verified` reports `version`, from `--version`, and never claims more.

## 12. The consent action (approved, not built)

A consent action lets the operator give one named permission inside the app, with no terminal step. It is neither a request nor a grant. It exists because the daemon authenticates a key, not a click: a method that a key could call to widen itself would let any raw caller do the same. [120/15#3]

### What it is

- **APPB-107. The consent credential.** The app has a second key pair for consent. The public half is recorded in the key's own entry in `operator/app-keys.v2.json`, with the key's `pin_epoch` and its used challenge nonces. The private half stays in `<home>/app/consent.json` (mode 0600, directory 0700) and is never sent. A key without a credential gets `consent_unavailable`. [120/15#4]
- **APPB-108. When it is recorded.** Only at an act where the operator is present, and by no other path: [120/15#4]
  - pairing with `delphi app`;
  - `delphi app approve`, where the code typed covers both public keys;
  - a second-factor verification of the kind GOVERNANCE §5.10 describes, typed in the app and bound to this key and this home.
- **APPB-109. The methods.** `app.consent_begin` and `app.consent_commit` sit under no grant, in a "consent" list that the gate file names. Any key may call them on its own authenticated connection, and the same check applies to a `read`-only key and a `request` key. The daemon refuses unless the key has a registered credential and the signature verifies. [120/15#5]
- **APPB-110. The challenge.** Random, 128 bits, single use, valid 60 seconds. It is bound to the home id, the key's fingerprint, the grant (`pin`), the action (`allow`), the daemon's boot id, the key's `pin_epoch` and the purpose (`pin` or `commit_spec`), and, for `commit_spec`, the binding id. The app signs its canonical encoding with the consent credential. [120/15#6]
- **APPB-111. Two uses, and no others.** Each is its own purpose, bound to exactly what it names: the grant `pin` with the action `allow`, and the action `commit_spec`. What `pin` gives is in "Projects: identity, scaffold, moves and resolution". Another grant or action needs its own amendment. [120/15#77, 120/15#78, 120/15#79, 120/15#83]
- **APPB-112. `commit_spec`.** It writes one operator authorization for one spec binding, and nothing else. It gives no grant and is single use. The authorization itself is in "What a role's worker may read and write". [120/15#79, 120/15#80, 120/15#81, 120/15#82]
  - The signed challenge carries the binding id, the binding's sha256, its scope (repository, task, path, base commit, amendment number), the operator's correction choice (`none` or `same_scope`), the home id, the key's fingerprint, the daemon boot id and the purpose. Changing any of them invalidates the signature.
  - The daemon writes the authorization only if the binding is still the latest for its scope at that moment, under the lock on the authorization store. Otherwise it returns `superseded` and writes nothing.
  - It returns `consent_unavailable` while `SPEC_COMMIT_ENABLED` is false in the build, or while GOVERNANCE.md at the binding's base commit does not carry the §1.4 bound-commit exception. A user of the repository without that text gets no `commit_spec`.

### Committing and withdrawing

- **APPB-113. The commit is one transaction.** Under the home-wide lock (APPB-120) the daemon does these steps in order: [120/15#7, 120/15#13, 120/15#14, 120/15#15, 120/15#16, 120/15#17, 120/15#18, 120/15#19, 120/15#20, 120/15#21, 120/15#22]
  1. Re-read the key store.
  2. Check that the key is live.
  3. Check that the key's `pin_epoch` equals the challenge's.
  4. Check that the digest of the key's entry (its grants, fingerprint and consent record) equals the digest bound at `app.consent_begin`.
  5. Mark the challenge nonce used, in the same write.
  6. Apply the grant.
  7. Add `app.consent` and `app.granted` to `pending_audit` in the same replacement, with a transaction id. They are published after the commit, never before it.
  8. Commit as one atomic replacement. Success is returned only after the rename and the directory fsync.

  A failure in steps 2 to 4 returns `consent_invalid` (revoked, or a stale epoch) or `consent_stale` (the entry changed), and nothing is written.
- **APPB-114. Taking it away.** `delphi app grant <name> --remove pin`, `delphi app revoke <name>` and the app's `app.pin_remove` each raise the key's `pin_epoch` and delete its pending challenges. A challenge or signature from an older epoch fails with `consent_invalid`. So a pending Allow cannot restore a removed grant. [120/15#84]

### A key that has no credential yet

- **APPB-115. Enrolling in the app.** `app.consent_enroll_begin` and `app.consent_enroll_commit` sit in the consent list, under no grant. The app generates the consent key pair and sends the public half. The operator types the home's second-factor code in the app, and the daemon itself verifies it. The app never decides it. The challenge is bound to the key's fingerprint, the home id, the new public key, the daemon boot id and the key's `pin_epoch`. It is single use and valid 60 seconds. One dialog may combine enrollment and the Allow, with one code entry for the enrollment and the Allow signed afterwards with the new credential. [120/15#69, 120/15#70, 120/15#71, 120/15#72, 120/15#75, 120/15#76]
- **APPB-116. Attempt limits.** Five wrong codes for a home in ten minutes, then a lock-out that doubles with each repeat. Every attempt is audited with the key name and the outcome, never the code. [120/15#73]
- **APPB-117. No silent replacement.** A key that already has a credential gets `consent_exists`. Replacing it needs the operator at a terminal (`delphi app approve` for that key). That is an equal alternative to enrolling in the app. [120/15#74]

### When it is available, and what it is worth

- **APPB-118. Only when every daemon honours the lock.** Each daemon reports `lock_capability: 2` in its `app.hello` and `doctor` output. The daemon finds the home's other daemons with `workspaces::discover` (presence files, then sockets, then a `hello` with a 2-second timeout) and requires every one to report it. If any does not, `app.consent_begin`, `app.consent_commit` and enrollment return `consent_unavailable`. These count as not capable: a scan that was cut short, a socket with no presence file, and a probe that went unanswered. [120/15#23, 120/15#24, 120/15#25, 120/15#26, 120/15#27]
- **APPB-119. How the operator learns of it.** `doctor` names the workspace or socket to restart. The app shows the terminal text for that key in place of the Allow, and the Allow returns by itself once the daemon is restarted. Consent is a confirmation, not a defence. It defeats a caller that holds the pairing key and the socket but not the consent credential. It does not defeat a process running as the operator that can read both files. [120/15#24, 120/15#28, 120/15#29, 120/15#85]

## 13. The key store (approved, not built)

Today the store is `operator/app-keys.json`, and each daemon guards it with a lock of its own. This section moves it to `operator/app-keys.v2.json`, with one lock for the whole home. A key or grant that was revoked must never come back, whatever crashes or whichever older daemon writes late. [120/15#8]

### Writing

- **APPB-120. One way to change it.** `KeyStore::transact` takes a home-wide file lock (`<home>/operator/app-keys.lock`, `flock`), re-reads the store, applies the change and saves. Every writer uses it: pair, approve, revoke, `delphi app grant` (including `--remove pin`), the prune of unused keys, the `last_used` write, `app.pin_remove`, consent enrollment, `app.consent_commit` and `delphi app keys-restore`. The reason: a writer that saves a stale copy could bring back a key that a revoke had just removed, with its grants. [120/15#8, 120/15#9, 120/15#10, 120/15#11]
- **APPB-121. `last_used`** is written at most once every 60 seconds for each key, which keeps the lock off the proof path. The field is informational, and no behaviour is meant to depend on it. [120/15#12]
- **APPB-122. A commit is one atomic replacement.** `transact` writes a temp file, fsyncs it, renames it and fsyncs the folder. Success is returned only after that. The cutover does the same after each of its renames and after its `mkdir`. The one file holds the keys, grants, consent credentials, epochs, used nonces and pending audit entries, so readers never see a split snapshot. [120/15#65, 120/15#150]
- **APPB-123. `save` is for tests only.** It is public only under `#[cfg(any(test, feature = "test-support"))]`, and writes the v2 store with the same folder fsync. A source-scan test fails if a non-test file mentions `.save(` on a key store. [120/15#68, 120/15#65, 120/15#136]
- **APPB-124. Readers move too.** Every reader of the old file, in the server, `app_requests.rs`, `app_update.rs` and `doctor.rs`, reads the v2 file or uses `transact`. The `--auto` record lives in the key store. [120/15#136]

### Moving from the old file

- **APPB-125. When it happens.** Once, by one daemon under the home lock, when every daemon found is capable (APPB-118). The check runs again under the lock immediately before. While a legacy daemon is running, nothing changes and consent stays off. [120/15#28, 120/15#31, 120/15#64]
- **APPB-126. The fence.** The retired path `operator/app-keys.json` becomes an empty directory (mode 0500). An older build cannot load keys from a directory and cannot rename a file over one (`EISDIR`). So it serves no key and loses none, because the keys live in the v2 file. A scan alone only observes; the fence has to be one that an older writer cannot write past. [120/15#30, 120/15#32, 120/15#145]
- **APPB-127. The cutover.** In this order, under the lock: [120/15#32, 120/15#33, 120/15#34, 120/15#35, 120/15#42, 120/15#43]
  1. Rename `app-keys.json` to `app-keys.json.retired`. These bytes are the final legacy state and hold every legacy write acknowledged before the rename.
  2. Build `app-keys.v2.json` from the `.retired` bytes, with `cutover: "pending"`. Fsync it and the folder. It serves no authority yet.
  3. `mkdir app-keys.json` (mode 0500), then fsync the folder. On `EEXIST`, a legacy save landed a file in the gap. Rename it to `app-keys.json.retired.N`, merge it by APPB-128, rewrite the pending v2 file and retry. After five attempts, leave v2 `pending`, serve no authority and have `doctor` name the case. A later retry picks up from there. The cutover stays pending for no other reason, and never to wait for an operator.
  4. Rewrite v2 with `cutover: "done"` and fsync. Then remove the `.retired*` files and `app-keys.json.tmp`.

  A `.tmp` left by a paused legacy save is never read as authority. If one is found after step 4, `doctor` reports "an old build wrote to the retired key path" and removes it.
- **APPB-128. Merging a late file: revocation wins.** Start from A, the bytes retired in step 1. For each late file B, keep a key (by `public_key`) only if it is in both, and keep a key's grant (by name) only if it is in both. Neither file counts as newer authority, so the result can never restore a key or grant that either one lacks. An empty B, saved by a legacy revoke of the last key, empties the result. A key found only in a B is dropped, not imported. `doctor` names every key or grant the merge removed, with "a key paired during the cutover must be paired again" for a dropped key. [120/15#36, 120/15#37, 120/15#38, 120/15#39]
- **APPB-129. What the merge costs.** An ambiguous late file costs capability, never safety: it can drop keys that were not revoked, and the operator pairs those again. It needs a legacy daemon that started after the check and a legacy write in a gap of milliseconds. Merging automatically instead of pausing for the operator, and dropping a key found only in B, are defaults that still wait for the operator's word, because they add friction in a rare case. [120/15#41, 120/11#15, 120/15#176, 120/15#180]
- **APPB-130. Recovery recomputes.** Before marking the cutover `done`, and on every resume, the daemon rebuilds the result from A and every retained `.retired.N`, under the lock. The order does not matter, so a crash at any step ends in the same result. The `.retired*` files are deleted only after `done` is durable. [120/15#40]
- **APPB-131. No authority before `done`.** No daemon serves an app authority check until `cutover` is `done`. A daemon that starts and finds `pending` finishes from step 3, under the lock, first. [120/15#44]
- **APPB-132. An untested platform counts as not capable.** The fence test runs on macOS, and Linux needs its own run before the cutover is enabled there. [120/15#108]

### Recording what happened

- **APPB-133. Audit follows the commit.** Each `pending_audit` entry records `{event_id, txn, destination: {workspace, mission}, event}`, with one entry for each destination. The event gains `event_id` with `#[serde(default)]`, so older files still load. The publisher appends synchronously and returns its error, to the entry's destination and not the daemon's default mission. The entry is cleared only after the event and its id are durable. Live events use the same call, so no event is lost on an error. [120/15#66]
- **APPB-134. No duplicates on replay.** Before the first append of an entry, the publisher durably records `replay_checkpoint: {segment, offset}`, the log's current end, in the entry. It then checks an id file, `<workspace>/local/missions/<id>/event-ids` (one id per line, append-only, created on first use with the mission folder's mode), and searches the log from the checkpoint to its end for the `event_id`. It appends the event, fsyncs, appends the id and fsyncs. The id file sits beside `events/`, not inside it, so nothing that lists `events/` sees it. [120/15#66]
- **APPB-135. Each daemon publishes for its own workspace.** It does so at start, after each `transact` it commits, and when a retry timer fires. An entry for another workspace waits, untouched, until a daemon that serves it runs. No daemon calls another: there is no hand-off method and no credential for one. A `Locked` result is retried and never cleared. If the mission was deleted, the entry is cleared and `doctor` reports "audit event dropped: mission gone". A late entry is acceptable, because audit order is not an authority check. [120/15#66, 120/15#168]
- **APPB-136. Recovery comes first.** After a start, a daemon finishes a pending cutover and publishes any `pending_audit`, under the home lock, before it serves any app authority check. With nothing pending, it writes nothing. [120/15#67]

### Going back to an older build

- **APPB-137. A downgrade disables app access, safely.** An older build trusts no key, because it cannot load the directory. The release note says so and names the way back, `delphi app keys-restore`. That command is for rollback only and is never needed going forward. [120/15#45]
- **APPB-138. `delphi app keys-restore`** runs at a terminal only and is refused inside an agent seat, by the check that covers every form of `delphi app`. No daemon needs stopping, because daemons re-read keys on every call. It adds no further confirmation, because it exports only what v2 already authorizes and so never widens. It takes the home lock and does this: [120/15#46, 120/15#47, 120/15#48, 120/15#49, 120/15#50, 120/15#51, 120/15#162, 120/15#165]
  1. Rewrite v2 with `authority: "exported"` and `export: {state: "pending", digest, file: "app-keys.json.export"}`, and fsync. From here every v2 daemon refuses all app authority. A revoke or grant in flight finishes before this step or is refused after it.
  2. Publish `pending_audit`. Then export, from the current v2 and never from a retired file, the live keys and every grant by its plain name. An older build ignores names it does not know.
  3. Write the export, as version 1, to `app-keys.json.export` and fsync it. Then `rmdir app-keys.json`, rename the export into place and fsync the folder. Record `export.state: "done"`.
  4. Print "app access needs the previous build", and keep v2 as `authority: "exported"` with the export digest.
- **APPB-139. Resuming it.** A v2 daemon that finds `pending` prints "run `delphi app keys-restore` to finish". Run again, the command decides by what is there: [120/15#51, 120/15#52, 120/15#53, 120/15#54, 120/15#55, 120/15#56, 120/15#57, 120/15#58]

  | At `app-keys.json` | `app-keys.json.export` | Action |
  | :-- | :-- | :-- |
  | a directory | present | `rmdir`, rename, fsync, mark `done` |
  | absent | present | rename, fsync, mark `done` |
  | a regular file | gone | the export was already published: mark `done` without touching the file |
  | a directory | gone | make the export again from v2 and resume; v2 is still authoritative, because `exported` blocks its authority and no legacy daemon could write |

  A regular file is never overwritten, so a revoke made on the older build stays. Its keys are compared with the export digest for information only, and a difference is reported as "n changes since the export".
- **APPB-140. What is exported.** For each key: `name`, `public_key`, `paired_at`, `last_used`, `app_version`, its grants by plain name, and `update_auto`. `update_auto` is copied as its own field. It is never inferred from the `update` grant, and never set when v2 has none. A key that lacks a required field is not exported, and the command names it. Consent credentials, epochs, nonces and `pending_audit` are not exported, and the command prints one line for each kind of loss. [120/15#48, 120/15#59, 120/15#60, 120/15#61, 120/15#62]
- **APPB-141. Upgrading again.** The migration finds `exported`, renames the old v2 file to `app-keys.v2.json.exported` and never reads it as authority again. It builds a new v2 from the active legacy file, with `generation` incremented. Consent data is kept only for keys still present in that legacy file. [120/15#63]

## 14. What this protects against, and what it does not

- **APPB-142. A document or a web page** can do nothing more than before. The app loads nothing from the network and draws stored text as data, and requests take only ids and typed text. [120/8#3]
- **APPB-143. Another user on the machine** can do nothing: the socket's file permissions and the check of the peer's user id stop them. [120/8#4]
- **APPB-144. Software running as the operator is not defended against.** It can read the key file and act with the key's grants, or drive the app's window. It can already type at the operator's terminal. The keychain, where it works, would stop it from reading the key, but that waits for a signed app. What still holds: a request asks and never approves, `delphi app revoke` removes a key at once, and an unused key is removed after 180 days. [120/1.1#5, 120/8#5, 120/12#5]
- **APPB-145. What the terminal code proves.** It proves that the approving client has a controlling terminal and types a code that the daemon handed only to the app connection that filed the request. A process running as the operator that files a request is handed its own code. It can allocate a pseudo-terminal (`script` does) and approve its own request, or set `--auto`. That is not worse than the ticket path, but it does not satisfy "no path may approve its own action" against an agent that has a pseudo-terminal. This is why `update` is off by default. It should not be given, or given `--auto`, to a key on a machine where agents run shell commands as the operator. [120/8#8]
- **APPB-146. A stolen key** can do what its grants allow, and revocation is one command. [120/8#6, 120/13.2#12]

  | Grant | What a stolen key can do |
  | :-- | :-- |
  | `request` | The requests of section 8, within their limits: token spend on research and page rebuilds, and disputes on claims. No approvals, settings, file edits or merges. |
  | `update` | Ask for the latest stable release once an hour, without the operator's approval only under `--auto`. That is churn and, if a release were compromised, a faster path to it. So the grant is off by default, and terminal approval is on by default. |

- **APPB-147. No agent can pair, grant or revoke.** All three are terminal commands, and `operator/app-keys.json` is a protected path. [120/8#7]

## 15. The terminal narrator is retired

The app replaced the terminal's read-only narrator window.

- **APPB-148. The old commands.** `delphi observe` and its alias `delphi narrator`, with or without `--once`, answer with one line that says the narrator is retired and where the app's guide is, and exit 2. `/observe`, `/narrator` and `/visualize` in every console give the same line. [111/10#2, 111/10#4, 111/10#5]
- **APPB-149. What stays, because something else uses it.** [111/10#8, 111/10#9, 111/10#10, 111/10#11, 111/10#12, 111/10#13, 111/10#14]
  - The daemon's narrator socket, its scope and its read methods. The app attaches to them, and the console's history uses `observe.snapshot`.
  - `delphi daemon where` and the start-up information it prints.
  - The avatar library and its mascot rows, which the app draws.
  - The console's knowledge deck (`archives.ts`).
  - `[[hooks.observe]]`, a different feature with a similar name.
  - The theme pack's `labels.narrator` and the config key `[tui] auto_spawn_narrator`, which are still read without error so that an existing theme or config loads. The key does nothing.
- **APPB-150. What was lost.** A read-only view over ssh or in tmux. The console and `delphi status` remain there. The app needs a desktop. [111/10#15]

## Acceptance checks

### Boundary, build and screens

| Check | Rules | Source |
| :-- | :-- | :-- |
| The dependency gate and type check pass. State-to-screen tests pass on the recorded fixture. | APPB-19, APPB-20 | [111/6#14] |
| A chip is drawn from the avatar table for every role in every activity: three face cells dark on the role's colour, with the brighter fill on a light window. An agent is always its chip, its name and its role. | APPB-22, APPB-23 | [111/6#14] |
| A blind round shows no seat's words. | APPB-29 | [111/6#14] |
| Markup in a reply or document is escaped, never read as HTML. | APPB-7 | [111/6#14, 111/8#5] |
| Against a test socket, the bridge attaches with scope `narrator` and protocol major 1, and an unlisted method cannot be sent. | APPB-14, APPB-15 | [111/6#15] |
| A daemon's refusal reaches the window as an error. The bridge attaches again after the socket closes. With no daemon it says so and keeps trying. | APPB-17 | [111/6#15] |
| The built app starts against a stand-in daemon in a temporary folder. The daemon sees two `auth.issue` for scope `narrator`, two `hello`, `events.subscribe`, `observe.state` and `observe.snapshot`. Any other scope or unlisted method fails the test. | APPB-14, APPB-15, APPB-20 | [111/6#16, 111/8#9] |

### Pairing, proof, grants and requests

| Check | Rules | Source |
| :-- | :-- | :-- |
| `delphi app` at a terminal starts the app, which pairs with no prompt. The store holds one key with `read` and `request`. | APPB-36, APPB-41 | [120/7#2] |
| With its input not a terminal, `delphi app` refuses and no ticket is issued. | APPB-36 | [120/7#3] |
| A ticket used twice, or after 60 seconds, is refused. | APPB-37 | [120/7#4] |
| A replayed signature, a signature by another key and a revoked key each close the connection and write `app.refused`. | APPB-53, APPB-54 | [120/7#5] |
| Started outside a terminal, the app opens a session with a paired key, and reads on the narrator socket with none. | APPB-42 | [120/7#6] |
| A method under no grant, or under one the key lacks, is refused. The gate-file test fails when code and file differ. | APPB-58 | [120/7#7] |
| `app.research_continue` with an unlisted parameter is refused. The run it starts makes the same events as `delphi research continue`. | APPB-64, APPB-65 | [120/7#8] |
| A request whose run needs a card raises it where cards are raised, and no `request` method answers it. | APPB-65 | [120/7#9] |
| The 31st request in an hour is refused with the limit named. | APPB-66 | [120/7#10] |
| `delphi app revoke` closes the session and cancels running requests. `app.revoked` counts and names them. A request during the revoke is refused or cancelled. | APPB-70, APPB-71, APPB-72, APPB-73 | [120/7#11] |
| After an upgrade that adds a grant to the table, an existing key's grants are unchanged. | APPB-60 | [120/7#12] |
| A flood of refused connections, from one process or from processes that each knock once under a valid key's name, does not stop that key from connecting or make it wait. | APPB-55 | [120/7#13] |
| Fixtures: a document that tries to cause a request, a second program that connects to the app socket, and a replayed handshake. | APPB-53, APPB-54, APPB-64 | [120/9#6] |
| On a real machine: pair from a terminal, quit, start from the Finder, ask a follow-up, revoke. | APPB-36, APPB-42, APPB-63, APPB-70 | [120/9#5] |
| An Enter at the terminal does not approve a waiting request; only the typed code does. | APPB-46 | [120/13.3#2] |
| `delphi app approve` refuses with no terminal and inside an agent seat. The daemon refuses an approve from a client with no controlling terminal. | APPB-46 | [120/13.3#3] |
| A fourth pending request, a seventh in an hour, a third wrong code and an expired request are each refused with the limit named and an `app.refused` event. | APPB-48 | [120/13.3#4] |
| A key approved by code holds `read` only. `request` comes only from the prompt's flag or `delphi app grant`. | APPB-49 | [120/13.3#5] |

### The `update` grant

| Check | Rules | Source |
| :-- | :-- | :-- |
| `app.update_apply` is refused without `update`, and with any parameter. | APPB-76 | [120/13.3#6] |
| Without `--auto`, the call creates a pending request that names the daemon's release. Enter, a typed version, a wrong code, a denial or an expiry changes nothing. Neither the console's list nor any event holds the code. | APPB-78, APPB-79 | [120/13.3#7] |
| The daemon's only process start for this is the clause in `spawn_sites.toml`, with nothing taken from the app. | APPB-83, APPB-86 | [120/13.3#8] |
| A release no newer than the installed one, or a second call within the hour, is refused with the reason. | APPB-81 | [120/13.3#9] |
| After an apply, `delphi app log` shows the request and the outcome, and the start screen shows that a restart is pending. | APPB-89, APPB-90 | [120/13.3#10] |

### Judging an update (approved, not built)

| Check | Rules | Source |
| :-- | :-- | :-- |
| The legacy call returns 0 after an install. `parse_installed` is tested for exits 0, 1, 3 and 4. | APPB-96 | [120/14#50, 120/14#61] |
| `DELPHI_STATUS_EXIT=1` is set only when wanted. It is tested set and unset, against a program that supports it and one that ignores it, and with a new caller on an old program and the reverse. | APPB-95, APPB-97 | [120/14#51, 120/14#62, 120/14#63] |
| A skip keeps the flag when installed and running differ, and clears it when they are equal. | APPB-101 | [120/14#52] |
| Exit 0 with installed equal to running gives `restart_pending` false. Exit 1 or 4 with a changed program gives true. | APPB-101 | [120/14#73] |
| A legacy program that installs and exits 1, with or without a parseable `Installed <tag>`, is called once. `approved_verified` and `restart_pending` come from identity. | APPB-98, APPB-102, APPB-103 | [120/14#53, 120/14#59] |
| A program that fails before its commit changes no flag and is not retried. | APPB-101, APPB-103 | [120/14#54] |
| An updater killed right after the rename gives `approved_verified` and `restart_pending` true, with no retry. | APPB-100, APPB-103 | [120/14#55, 120/14#65] |
| A timeout, a signal, a missing output and an unknown exit code are each reconciled. | APPB-98 | [120/14#56] |
| A changed `PATH` does not change which file runs. A program replaced at the same path before the start is reconciled, with no stale probe used. | APPB-94, APPB-95 | [120/14#57, 120/14#58, 120/14#64] |
| One test for each row of the result table, including success with the approved program already installed and success with a different one installed. | APPB-100 | [120/14#67] |
| Releases with both digests, the archive digest only, and neither; and an older approval record that holds only a version. | APPB-104, APPB-106 | [120/14#66] |
| A new updater with a mismatched archive or executable exits 1 and changes nothing. An old one installs, and the caller reports the mismatch. | APPB-105, APPB-106 | [120/14#66, 120/14#68] |
| A matching digest with its line is `enforced`. An old updater gives `unverified`. | APPB-106 | [120/14#69, 120/14#70] |
| Both digests supplied with only the archive line printed: archive `enforced`, exe `unverified`, aggregate `unverified`. Only the archive supplied, with its line: aggregate `enforced`. | APPB-106 | [120/14#74] |
| A pending journal without the digests is resumed and printed as unchecked. One with the same digests is checked. | APPB-105 | [120/14#71, 120/14#72] |

### Consent (approved, not built)

| Check | Rules | Source |
| :-- | :-- | :-- |
| Two daemons share a home; one removes the key or `pin` while the other commits a pending Allow, 200 interleavings. The grant is never present for a removed key, and the nonce is used at most once. | APPB-113, APPB-114 | [120/15#87] |
| With a daemon that does not report `lock_capability` (an older build, a socket without a presence file, a cut scan, an unanswered probe), consent and enrollment return `consent_unavailable` and write nothing. After a restart on a capable build they succeed. | APPB-118 | [120/15#88, 120/15#99, 120/15#133] |
| A key entry changed between begin and commit fails with `consent_stale`. | APPB-113 | [120/15#88] |
| A correct code records one credential for exactly this key and home. | APPB-115 | [120/15#89, 120/15#90] |
| A wrong code, and an expired, replayed or other key's challenge, are each refused. The sixth attempt in the window is locked out. | APPB-115, APPB-116 | [120/15#91, 120/15#92] |
| A key with a credential gets `consent_exists`, and no path gives a second one without the terminal act. | APPB-117 | [120/15#93, 120/15#94] |
| A `commit_spec` signature does not give `pin`, nor the reverse. A superseded or consumed binding is refused. A `request` key and a `read`-only key both fail the raw call. | APPB-109, APPB-111, APPB-112 | [120/15#95] |
| Changing only the correction choice invalidates the signature. A binding superseded between begin and commit is refused `superseded`. With the build flag off, `commit_spec` is refused. | APPB-112 | [120/15#132] |

### The key store (approved, not built)

| Check | Rules | Source |
| :-- | :-- | :-- |
| Each writer races a consent commit, 200 interleavings each, and a proof races a revoke. No stale save restores a removed key, grant or epoch. | APPB-120 | [120/15#96, 120/15#97] |
| `last_used` is not written twice within 60 seconds. | APPB-121 | [120/15#98] |
| A source scan fails if a non-test file calls `.save(` on a key store. | APPB-123 | [120/15#99] |
| A build from `main`, started after the migration, errors on load, trusts no key, and changes nothing in v2. | APPB-126, APPB-137 | [120/15#100] |
| Crashes before the temp file, after it, after the rename and after the directory fsync each leave the whole old or whole new state. No success is reported before the rename and fsync. | APPB-122 | [120/15#101, 120/15#126] |
| After a crash, the first call reads one consistent file, and pending audit is published exactly once. | APPB-134, APPB-136 | [120/15#102] |
| A legacy save paused before its rename fails with `EISDIR` after the cutover, and a key revoked since is refused on both sockets. | APPB-126, APPB-127 | [120/15#103] |
| A crash after cutover step 1, 2 or 3 is finished on restart. Nothing serves authority before `done`, and no acknowledged legacy revoke is lost. | APPB-127, APPB-130, APPB-131 | [120/15#104, 120/15#105, 120/15#106, 120/15#107] |
| A legacy revoke acknowledged before the retirement, or landed between steps 1 and 3, is in the final v2. | APPB-127, APPB-128 | [120/15#109, 120/15#110] |
| A stale late file restores no revoked key or grant: with a revoke in A, with an empty A, and with two late files in a row. | APPB-128 | [120/15#111, 120/15#112, 120/15#114, 120/15#117] |
| A legacy revoke of the last key saves an empty late file and stays revoked, also across a crash before the result is saved. | APPB-128, APPB-130 | [120/15#113, 120/15#115] |
| A key that a late file lacks, because it was paired later, is dropped and named. | APPB-128, APPB-129 | [120/15#116] |
| A key revoked before, during or after a downgrade is absent after the re-upgrade. | APPB-138, APPB-141 | [120/15#118, 120/15#119, 120/15#120] |
| A crash between `exported` and the rename, then a re-run, completes the export once. `update` with and without `update_auto` round-trips unchanged. | APPB-139, APPB-140 | [120/15#121] |
| A crash after the rename, then a legacy revoke: the retry marks `done` and leaves the file as it is, and the key does not come back. | APPB-139 | [120/15#122] |
| A build from `main` loads the exported file with the same keys and with `paired_at` and `last_used` intact. The exported set is a subset of v2's live keys and grants. | APPB-140 | [120/15#123, 120/15#125] |
| `delphi app keys-restore` in an agent seat is refused. | APPB-138 | [120/15#124] |
| No `app.granted` appears before its commit, and a replay publishes it once. | APPB-133, APPB-134 | [120/15#127] |
| A replay finds an event once across segments, also after a rollover and more than 64 later events. | APPB-134 | [120/15#129, 120/15#130] |
| With events pending for two workspaces, each daemon publishes only its own, once, on the real `local/missions/<id>/` path. The other entry waits. | APPB-135 | [120/15#128, 120/15#131] |
