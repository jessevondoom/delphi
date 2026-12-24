---
id: spec-120-the-app-scope-a-key-paired-from-a-terminal-and-grants-that-widen-one-at-a-time
title: "120: The app scope: a key paired from a terminal, and grants that widen one at a time"
author: architect
timestamp: 2026-11-14T00:00:00Z
status: approved   # by the operator, 2026-11-14, in a host session: "approve 120. add to the build plan". The spec was written from the operator's direction earlier that day ("shouldn't we be able to launch in a secure scope even without user involvement by spawning the app from a terminal with a signed key exchange or similar? i agree to narrowing scope but i think we start narrow and expand explicitly in order to maintain secure operations and support a wide feature set in the app."). The operator was shown a summary of the design and its open questions, not every line. It amends an operator decision (2026-10-25, spec 005 section 2.1). Section 12 (2026-11-15) is an amendment written from the operator's words of that day; it takes effect when the operator merges its pull request.
approved_by: operator (2026-11-14)
amendments: "2026-12-16, PROPOSED, not approved: the consent action (§15, 120-A2), an operator-present credential and a signed single-use challenge by which an app key gets the grant `pin` without a terminal step on the profile where a second factor is enrolled. Coordinates with 120-A1 (§14, PR #1267) and spec 062's proposed amendment (PR #1264)"
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: low   # written from the code on main (7db7ba36) and spec 111; nothing was run. The claims about the operating system's keychain on an unsigned app are from general knowledge and are to be checked in K3.
source_mission: 2026-11-14-knowledge-loop
tags: [spec, app, auth, scope, keys, grants, security]
---

# Spec 120: The app scope

> **Status: approved by the operator, 2026-11-14** (see the frontmatter). Follows the knowledge-loop specs (112 to 119).
> **Amends:** [`specs/005`](005-console-and-narrator-tui.md) §2.1 (a token for a scope that acts goes only to a client at a terminal; operator decision 2026-10-25) and [`specs/111`](111-the-desktop-app-a-read-only-window-on-the-daemon.md) §7, which says that if the app is ever to act it gets "a scope of its own that a terminal vouches for once and that can be revoked, designed in its own spec". This is that spec. **Extends:** [`specs/117`](117-the-encyclopedia-in-the-desktop-app-topic-pages-navigation-and-a-view-of-agent-memory.md) §6.

---

## 1. Scope and objectives

| # | Observation (2026-11-14) |
| :-- | :-- |
| E-1 | The app attaches on the narrator socket and can only read. Anything the operator wants to do from a page (ask a follow-up, have a section researched further, rebuild a page, dispute a statement) is a command copied to the clipboard (117 §6). |
| E-2 | The daemon gives a scope by the socket a client connects to, checks the peer's user id, and issues an acting token only to a client at a terminal. A window has no terminal, so the app cannot be given one. |
| E-3 | The operator wants the app to carry a wide set of features over time, each added on purpose, without loosening what keeps the daemon safe. |

Objective: the app proves who it is with a key that a terminal vouched for by starting it, with no prompt to answer; it starts with a narrow set of things it may ask for; and each widening is a named grant that a spec defines, a gate file lists and the operator gives at a terminal.

### 1.1 Non-goals

- The app never holds a console token, and the terminal rule is not relaxed for any other client.
- No grant in this spec answers an approval card, changes settings, edits governed files or merges. Those are named in §5 as later grants and are not built here.
- No remote use. The app talks to a daemon on the same machine as the same user.
- Not a defence against software already running as the operator; §8 says what that means.

### 1.2 Simpler alternative considered

*Give the app a second read-write socket guarded by the same file permissions and user-id check as the others.* Rejected: any program running as the operator could then connect and ask, with nothing to tell the app from another program and nothing to revoke. A key that a terminal paired gives the daemon a named client it can list, limit and remove. Also considered: *approve each request in the console.* That is what the clipboard already does, and it is the friction this spec removes for requests that need no approval.

---

## 2. Pairing: a terminal starts the app

1. `delphi app` is run at a terminal. It refuses when its input is not a terminal, by the test the console's attach uses.
2. It attaches to the daemon as a terminal client and asks for a pairing ticket (`auth.pair_ticket`): 32 random bytes, good for one use within 60 seconds.
3. It starts the app's executable directly and passes the ticket on an inherited pipe. The ticket is never in an argument, an environment variable or a file.
4. The app, on first run, makes an Ed25519 key pair. The private key goes in the system keychain; where there is none, in a file readable only by the operator under the home's `app/` folder. It never leaves the machine and the daemon never sees it.
5. The app connects to the daemon's app socket (§3) and sends `app.pair {ticket, public_key, app_version}`. The daemon checks the ticket, records the public key in `operator/app-keys.json` (a protected path no agent can write) with the time, a short name the terminal printed, and the grants `read` and `request`, and discards the ticket.
6. Nothing is asked of the operator: starting the app from a terminal is the vouching. The terminal prints the key's short name and its grants.
7. Later starts, from a terminal or from the Finder, need no ticket: the key is enough (§3). An app that has no paired key attaches on the narrator socket and reads, as it does today.
8. `delphi app list` shows keys with their grants and last use. `delphi app revoke <name>` removes one; its open connections are closed at once. A key unused for 180 days is removed. *(Amended by [`specs/129`](129-the-teaching-pipeline-lesson-cards-and-accept-at-a-terminal-or-in-the-app.md) §10.2, 2026-11-20.)* `delphi app revoke <name>`, and taking away the `request` grant, also cancel every request the key started that has not ended: a research run through the same cancel the research queue already has, a page rebuild at its next check (before its writer's model call, and once more before the page file is written; a rebuild past that last check runs to its end and its `app.request` event says the revoke came after it), and a request still being admitted at its next step. Each cancelled request writes `app.request` state `cancelled` with reason `revoked`, naming its request id and never text. `app.revoked` (and `app.granted`, for `request` taken away) gains `requests_cancelled` (the count and the ids) and `left_running`. A request admitted while the revoke runs is refused by a second check of the key's grant after admission, or cancelled. An update the key started (`app.update_apply`, §13.2) is not stopped, because an install ended halfway can leave a broken program: it runs to its end and the revoke names it in `left_running`.

## 3. Every connection proves the key

1. A new socket beside the others, `<hash>.app.sock`, with the same file permissions and the same peer user-id check. Connecting to it fixes the scope `app`, as the other sockets fix theirs.
2. On connect the daemon sends a 32-byte nonce. The app answers with its key's short name and a signature over the nonce, the socket's path, the daemon's instance id and the protocol version. The daemon verifies it against the recorded public key.
3. A good signature opens a session that lasts as long as the connection. There is no bearer token to store or steal; a recorded exchange cannot be replayed, because the nonce is new each time and the signature names this daemon and socket.
4. A bad signature, an unknown key or a revoked key closes the connection and writes an `app.refused` event. *(Amended by [`specs/129`](129-the-teaching-pipeline-lesson-cards-and-accept-at-a-terminal-or-in-the-app.md) §10.1, 2026-11-20; it replaced "Five refusals in a minute close the socket to new connections for a minute.")* There is no lockout: the daemon always sends the challenge. A refusal costs the caller, not the listener: after a connection's first failure the daemon waits before answering the next from the same peer, the wait doubling to a cap of five seconds, and it limits the unproven connections one peer may hold at once and the unproven connections the whole socket may hold. The cost is kept per peer (the connection's process id where the platform gives it, its user id otherwise), per key name claimed in the hello, and for the socket as a whole, because a process running as the operator can start new processes and so rotate a process id: the per-peer cost stops accidents and noise, and the global ceiling and the per-name cost stop the rest from locking a valid key out. A valid key's signature is never refused for the failures of others. The `app.refused` log aggregates: after the first twenty in a minute each further one adds to a count written once a minute. *Why:* the proof is an Ed25519 signature and the pairing ticket is single use, so guessing is not the threat; the lockout let any process of the operator's keep the app out, with 5 knocks a minute. A hostile process running as the operator can always interrupt its own daemon; the goal is that no cheap or accidental process can.
5. The session carries the key's grants as they are at that moment. A grant given or taken away applies to the next call.

## 4. Grants

A grant is a named list of methods. The lists live in one table in code and in one gate file, `crates/delphi/tests/app_grants.toml`, which is added to `merge-gates.toml`: a pull request that changes it cannot be merged on a chat quote and needs the operator at a terminal ([`specs/094`](094-core-repo-merge-flow.md)). A test fails when a method can be reached on the app socket that the file does not list under a grant.

### 4.1 `read`

Everything the narrator scope reads, and the read methods of 117 §3. Nothing here writes.

### 4.2 `request` (the first acting grant, built by this spec)

Four methods. Each asks the daemon to start something the operator could start from a terminal without being asked anything.

| Method | What it starts | What the app sends |
| :-- | :-- | :-- |
| `app.research_continue` | a further run on a topic ([`specs/112`](112-one-research-record-a-single-runner-topics-that-persist-and-claims-that-reach-the-library.md) §5) | topic id; optionally a section anchor; optionally a note the operator typed |
| `app.research_ask` | a new research topic from a follow-up question | the question the operator typed; optionally the topic id it follows |
| `app.page_rebuild` | a rebuild of a topic page | page slug |
| `app.page_dispute` | a dispute on a statement's claim | claim id; a note the operator typed |

Rules for all four:

1. **Ids and typed text only.** The app sends identifiers and what the operator typed into a field. It never sends text taken from a page, a source or an agent; the daemon looks up what an id refers to. So nothing a document says can become a request.
2. **The daemon's rules still apply.** The request runs as the operator's, under the same budgets, limits and trusted-list rules as the same command at a terminal. Anything in it that would raise a card raises it where cards are raised today (the console, a host); the app shows that something waits and cannot answer it.
3. **Limits.** 30 requests an hour per key, 4 running at once. Past a limit the call is refused with the limit named.
4. **Record.** Each request writes an `app.request` event with the key's name, the method and the ids. `delphi app log` prints them.
5. Typed text is the operator's and carries no taint; it is bounded (2,000 characters) and is data to the scout, as a console prompt is.

## 5. Widening, one grant at a time

1. A new grant exists only when an approved spec, or an approved amendment to this one, names it and lists its methods; the gate file lists them; and the tests of §7 cover them.
2. A paired key does not gain a new grant by upgrading the app or the daemon. The operator gives it: `delphi app grant <name> <grant>` at a terminal. `delphi app grant <name> --remove <grant>` takes it away.
3. The grants foreseen, in the order they would likely come. None is built by this spec, and naming them here approves nothing:

| Grant | Would allow | Note |
| :-- | :-- | :-- |
| `curate` | pin a topic for everyone, start a topic, reading lists, mark a page read for agents to see | touches only library and topic files |
| `review` | keep or drop a provisional note, mark an item wrong, confirm a claim ([`specs/116`](116-memory-that-grows-a-provisional-tier-findings-consolidation-and-a-larger-start-context.md) §3) | writes memory the operator alone may write today; needs its own red-team pass |
| `settings` | change config keys from a fixed list | never keys that widen an agent's authority |
| `answer` | answer an approval card | the widest. It would amend the rule that Red actions are answered at a terminal, and should be the last considered, if at all |

4. Merging, releasing and editing governed files are not on this list and are not candidates.

## 6. What the app shows

1. With a paired key holding `request`, the four clipboard actions of 117 §6 become buttons. Without one, they stay clipboard actions and the app says how to pair (`delphi app`).
2. The title row says "Connected", and adds "read-only" when the window is not paired. The grants it holds are listed in Settings (`specs/151` §14.7). (Changed by erratum 151-A6-E2, `specs/151` §16.1, approved 2026-12-24.)
3. A request shows its state (queued, running, done, refused and why, waiting on a card elsewhere) from the events the app already reads.

## 7. Acceptance criteria

1. **AC-1:** `delphi app` at a terminal starts the app, which pairs with no prompt; `operator/app-keys.json` holds one key with `read` and `request`.
2. **AC-2:** `delphi app` with its input not a terminal refuses and no ticket is issued.
3. **AC-3:** a ticket used twice, or after 60 seconds, is refused.
4. **AC-4:** a connection that replays a recorded signature, signs with another key, or names a revoked key is closed and an `app.refused` event is written.
5. **AC-5:** the app started from outside a terminal with a paired key opens a session; with no key it attaches read-only on the narrator socket.
6. **AC-6:** on the app socket, a method listed under no grant, or under a grant the key lacks, is refused; the gate-file test fails when the code's table and the file differ.
7. **AC-7:** `app.research_continue` with a parameter the table does not list (for example, free text for the query) is refused; the run it starts makes the same events as `delphi research continue` at a terminal.
8. **AC-8:** a request whose run needs a card raises the card in the console and not in the app, and no app method answers it.
9. **AC-9:** the 31st request in an hour is refused with the limit named.
10. **AC-10** (amended by [`specs/129`](129-the-teaching-pipeline-lesson-cards-and-accept-at-a-terminal-or-in-the-app.md) §10.2 and item 5, 2026-11-20; it read "`delphi app revoke` closes the key's open session at once"): `delphi app revoke` closes the key's open session at once and cancels the key's running requests; `app.revoked` counts and names them, and a request that arrives during the revoke is refused or cancelled, never left running.
11. **AC-11:** after a daemon and app upgrade that adds a grant to the table, an existing key's grants are unchanged.
12. **AC-21** (added by [`specs/129`](129-the-teaching-pipeline-lesson-cards-and-accept-at-a-terminal-or-in-the-app.md) §10.1 and item 5, 2026-11-20; numbered after section 13.3's): a flood of refused connections on the app socket, from one process and from processes that each knock once under a valid key's name, does not stop that key from connecting, and its signature is answered without waiting.

## 8. Authority and trust

- **What this changes.** A client that is not at a terminal can ask the daemon to start four kinds of work. This amends the operator's decision of 2026-10-25. The limit is that a terminal started and vouched for that client, the client proves its key on every connection, and what it may ask is a short list in a gate file.
- **What a document or a web page can do.** Nothing more than today. The app loads nothing from the network and renders stored text as data (111). Request methods take ids and typed text, so page text cannot be turned into a request.
- **What another user on the machine can do.** Nothing: the socket's file permissions and the peer user-id check are unchanged.
- **What software running as the operator can do.** It could read a key kept in a file, or drive the app's window. It can already type at the operator's terminal, so this spec does not defend against it and should not be read as doing so. A key in the system keychain is harder to read than a file. The app is unsigned today (operator decision, 2026-11-14), which may weaken the keychain's per-application protection; K3 checks what an unsigned app gets and the guide says it plainly.
- **Blast radius of a stolen key.** The four requests of §4.2, within their limits: token spend on research and page rebuilds, and disputes on claims. No approvals, no settings, no file edits, no merges. Revocation is one command.
- No agent can pair, grant or revoke: all three are terminal commands, and `operator/app-keys.json` is a protected path.
- **What the terminal proof of §13 is, plainly.** For an update or a pairing by code, the proof is: the approving client has a controlling terminal, and it types a code that the daemon handed only to the app connection that filed the request. A process of the operator's that files a request is handed its own code, can allocate a pseudo-terminal (`script` does) and approve its own request, or set `--auto` if it can run `delphi app grant` there. That is not worse than the ticket path of §2 and is the case this section already says it does not defend against. It does **not** satisfy "no path may approve its own action" against an agent that has a pseudo-terminal, which is why the `update` grant is off by default, and why it should not be given (or given `--auto`) to a key on a machine where agents run shell commands as the operator.

## 9. Verification plan

- Daemon tests for tickets, the handshake, replay, revocation and grants (AC-2 to AC-4, AC-6, AC-10, AC-11), with the gate-file test.
- Bridge tests against a socket the test serves, as 111's bridge tests are (AC-5), and the app's fixture tests for §6.
- Method tests for the four requests against the existing runner fakes (AC-7 to AC-9).
- One end-to-end check on a machine: pair from a terminal, quit, start from the Finder, ask a follow-up, revoke (AC-1). Recorded in the tracker.
- Red-team review before merge of K1 and K4, with fixtures: a document that tries to cause a request, a second program that connects to the app socket, a replayed handshake.

## 10. Slices

| Slice | Content | Hours |
| :-- | :-- | --: |
| K0 | this spec | 1-2 |
| K1 | the daemon: the app socket and scope, pairing tickets, the key record, the signed handshake, refusals, revocation | 10-12 |
| K2 | `delphi app`, `list`, `revoke`, `grant`, `log`; the terminal test; starting the app with the ticket on a pipe | 5-6 |
| K3 | the bridge: key pair, keychain or file, the handshake, falling back to read-only; what an unsigned app gets from the keychain, checked and written in the guide | 6-8 |
| K4 | the `request` grant: four methods, ids and typed text only, limits, events; the gate file and its test | 6-8 |
| K5 | the app: buttons in place of the clipboard, the paired state in the title row, request states | 4-6 |
| K6 | the red-team fixtures and the end-to-end check | 3-4 |
| | **Total** | **35-46** |

K1 to K3 need nothing from specs 112 to 119. K4 needs 112 R6 (continue) and 117 E1 (topic pages). K4 changes a gate file, so its pull request is merged by the operator at a terminal.

## 11. Open questions (the operator decides)

1. Are `read` and `request` the right grants to give at pairing, or should pairing give `read` only and `request` be granted by a second command?
2. Should a key expire after 180 days unused, sooner, or never?
3. Which grant of §5.3 should be specified next, once `request` has been used for a while?
4. (120-A2) Whether a legacy daemon that starts while the path is briefly absent can write something other than a plain file there. For example, a directory created by its `save` path via `DirBuilder` applies to the parent, not the file.
5. (120-A2) Whether `keys-restore` can tell an agent seat from a terminal as reliably as the other app commands.
6. (120-A2) Linux behavior for the cutover and `rmdir` ordering.
7. (120-A2) Whether any reader scans `local/missions/<id>/` and would trip on an `event-ids` file next to `events/`. A grep for directory listings of that folder should come first.
8. (120-A2) Whether a mission can be deleted while its audit entry is pending, which the "mission gone" case assumes.
9. (120-A2) Whether the numbering of `NNNNNN.jsonl` is claimed with `create_new`, and so is safe against two appenders.
10. (120-A2) Whether `.save(` is the only spelling a source scan must catch.
11. (120-A2) Whether an app-authenticated daemon-to-daemon call exists as a general call between two daemons of one home, or the hand-off needs a new small method. **Answered: none exists; block 1 needs none.**
12. (120-A2) Whether a mission log whose daemon is not running can be read for the dedup check without taking `events/.lock`.
13. (120-A2) Whether a legacy revoke in the gap between retirement and `mkdir` can ever succeed. After retirement the path is absent, so a legacy `load` finds no keys and the revoke finds nothing.
14. (120-A2) A key paired through a legacy daemon during the millisecond gap of the cutover is dropped and must be paired again (the default, pending the operator, because it adds friction in a rare case). Should it instead become a pending pairing request? The merge's **automatic intersection over a pause** (v3.13) is a default pending the operator for the same reason: an ambiguous late file can drop keys that were not revoked, at one re-pair per dropped key. The alternative is a paused cutover with a `doctor` line and the operator's confirmation, which leaves app authority unavailable until the operator acts.
15. **Moot: the exception was removed in v3.13.** (120-A2) Whether the red-team accepts the refined merge rule. It departs from the "both snapshots must hold it" correction, and it only narrows the capability loss.
16. (120-A2) Whether a daemon's `transact` is called often enough to publish deferred audit promptly. If a workspace's daemon runs idle for hours, its audit lags, which is acceptable but untested.
17. (120-A2) Whether `paired_at` and `last_used` survive the cutover's merge unchanged. `last_used` is rewritten on every proof, so the exported value may be stale by minutes.
18. (120-A2) Whether the `.retired*` files must be kept past `done` for forensics. They are deleted at `done`, and the `doctor` line is the only record.

## 12. Amendment (operator, 2026-11-15): the unsigned app keeps its key in a file

The operator's words, in a host session on 2026-11-15, after the trade-offs of the keychain and the key file were set out: "follow your recommendation for key file now." The recommendation was the key file while the app is unsigned, and the keychain once release signing ([`specs/036`](036-signed-releases-and-start-time-refresh.md)) gives the app a stable signature. The operator approves this section by merging the pull request that adds it.

1. Found while building K3 (checked on macOS 27.0.1): the keychain ties an item to the code signature of the build that wrote it. An unsigned or ad-hoc-signed app has a new identity at every build, so after each rebuild or update it cannot read its own key until the operator allows it in a system dialog, or pairs again. A dialog that comes with every update teaches the operator to allow without reading.
2. §2 item 4 is replaced: the app keeps its private key in `<home>/app/key.json`, readable and writable only by the operator (mode 0600, in a directory of mode 0700), on every system, while the app is not signed with a stable identity. The key never leaves the machine and the daemon never sees it, as before.
3. The limit, stated: any process running as the operator can read the file and present the key, and so act with the key's grants (`read` and `request`). A `request` asks and never approves (§4.2), Red actions still ask the operator, `delphi app revoke` removes the key at once, and an unused key is removed after 180 days. The keychain, where it works, would stop such a process; that protection waits for item 4.
4. When the app is signed with a stable identity, the keychain becomes the store on macOS again, by a later amendment that also moves an existing key from the file into the keychain and deletes the file.
5. A key already in the keychain from a build before this amendment is read once, written to the file and removed from the keychain; when it cannot be read (the system's dialog was refused), the app falls back to read-only and the terminal's `delphi app` pairs it again.
6. Slice: **K3b**, the key file on every system and the one-time move (2 to 3 hours), built before K5.

## 13. Amendment (operator, 2026-11-19): pairing by a code the operator types, and the `update` grant

The operator's words, in a host session on 2026-11-19, after a plan was set out: "code-approved pairing is acceptable and encouraged", "could we pull the update grant into scope?" and "follow your recommendation and start building. use subagents if you can". The recommendation: pair by a short code the operator types at a terminal, give `read` only at that pairing, and add an `update` grant that raises a card for each update, with a standing choice (`--auto`) the operator makes at a terminal. The operator was shown the plan, not this text. Extends §2 (pairing) and §5 (grants); changes no other rule of this spec.

### 13.1 Pairing by code (slice P1)

1. **Request.** An app that has no key sends `app.pair_request {public_key, app_version}` on the app socket, as a third method an unauthenticated connection may call (beside `app.pair` and `app.hello`). The daemon keeps the request pending and replies `{code, expires_in}`; the code is 7 characters from an alphabet with no look-alikes (`K7Q-4M2` style), made from the daemon's random source, and bound to this public key and this connection's instance.
2. **Show.** The app shows the code in its window with the words "Waiting for you to approve this at your terminal". It cannot approve, widen or skip.
3. **Approve.** At a terminal, `delphi app approve` lists the pending requests (the key's fingerprint, the app's version, how long ago) and asks the operator to **type the code shown in the app's window**. A matching code records the key. Pressing Enter alone approves nothing: a local process that files a request and waits for an Enter would not be approved. **No console card (built 2026-11-20, P1).** An approval card needs a task and a span (`Engine::ask_resolution` takes an `Asker` with both), a pairing request has neither, and a card is answered by a click, not by the code typed, which would give up the point of this item; so the terminal command is the approval and no taskless card path was added. The daemon-side test is the one `auth.pair_ticket` uses (`at_terminal(peer.pid)`) and the CLI refuses with no terminal and inside an agent seat, as `delphi app` does (§2 item 1). No agent can approve.
4. **Limits.** At most 3 requests pending, each good for 2 minutes and one approval; at most 6 requests an hour; past these the request is refused with the limit named and an `app.refused` event is written. A second request from the same public key replaces its first. A wrong code is a refusal; 3 wrong codes against one request cancel it.
5. **Grants.** A key approved by code holds `read` only. `delphi app approve --grant request` (typed at the same prompt) or a later `delphi app grant <name> request` gives `request`. This answers §11 item 1 for this path; the ticket path of §2 is unchanged and gives `read` and `request`.
6. **Events.** `app.pair_requested` and `app.pair_approved` join `APP_EVENTS`; `delphi app log` prints them with the key's name.
7. **The key is the same key.** Once recorded, the app proves it as §3 says; the request path changes only how a key comes to be recorded.

### 13.2 The `update` grant (slice U1)

1. **Not given at pairing, and never through an upgrade** (§5 item 2). `delphi app grant <name> update` at a terminal gives it; `--remove` takes it away. `delphi app grant <name> update --auto` records a standing authorization (§13.2 item 6).
2. **One method, `app.update_apply`, no parameters.** The app cannot name a version, URL, channel or path. The daemon applies only what `delphi update` would apply on its own.
3. **The same checks as `delphi update`, no more.** That is the SHA-256 of the tarball against the release's `.sha256` asset and a run of the new binary's `--version`, and the app rules of spec 122 §4. **There is no attestation check in the code today** (`gh attestation verify` is documented, not run): an update from the app is exactly as authentic as an update at a terminal, and a compromised release would reach a machine either way.
4. **How.** The `selfupdate` module is in the `delphi` crate and the daemon is in `delphi-engine`; the daemon does not call it. The daemon starts the program it is running as (`std::env::current_exe`, checked to be the installed `delphi`) with the arguments `update --no-restart --review --only-newer --version v<approved> --workspace <name> --home <home>`, on a detached child with no terminal, no inherited descriptor above 2, a private temporary directory and a minimal environment, and ends the child's whole process group when it is done or out of time. `<approved>` is the release the daemon found and the operator approved (or a standing `--auto` covered), made by the daemon from what `update --check` printed, never from the app; an install of any other release is a failure, written as `app.update_refused` with the reason `installed_different_release`. `--review` leaves the release's changes to the built-in agents and skills pending for `/ratify` instead of ratifying them unseen: the operator reviews them in `delphi chat` afterwards, and until then agents keep running the ratified copies. The program started must be the canonical path of the installed `delphi`, owned by the user, with every folder above it owned by the user or root and closed to group and other writers. This is a new process-start site: it is listed in `crates/delphi/tests/spawn_sites.toml` (a gate file) with this clause named (clause 1: apply; clause 2: the read-only check of item 12), and nothing else may start it.
5. **Approval at a terminal, by a code, not a card** (corrected 2026-11-20). An approval card needs a task and a span (`Engine::ask_resolution` takes an `Asker` with both) and an update request has neither, so no console card is built, for the same reason as §13.1 item 3. An `app.update_apply` from a key without the standing `--auto` becomes a **pending update request** in the daemon's state, as a pairing request is: one at a time (a second key's request is refused while one waits), good for 10 minutes, with a short code made as a pairing code is (same generator and alphabet). The code is returned **only** to the app connection that filed the request, and the app shows it ("Waiting for you to approve this at your terminal: type this code"). The admin method `app.update_pending` lists the request with the key's name and the release **the daemon** found, and **never the code**; `app.update_approve {code}` compares the typed code in constant time and needs console scope and `at_terminal(peer.pid)`. `delphi app approve` lists what waits and asks the operator to type the code shown in the app's window. Enter alone, or a wrong string, approves nothing, and 3 wrong codes cancel the request (a local program can cancel a request by guessing: a nuisance, and no more). With no terminal, or inside an agent seat, the command refuses, as in P1. The proof is the two things together: a client attached to a terminal, and a code that only the app's window shows. A process running as the operator that holds the key and a terminal is not defended against, as §8 says. A request not approved in 10 minutes is dropped and changes nothing.
6. **Standing authorization (`--auto`).** The operator, at a terminal, may record that this key's update requests skip the terminal approval. It is a visible record in `operator/app-keys.json` (`delphi app list` shows `update (auto)`), an `app.granted` event names it, and `--remove` or `delphi app revoke` ends it. It never covers anything but `app.update_apply`.
7. **Limits.** Only a version newer than the installed one, on the stable channel; no downgrade (`--rollback` and `--allow-downgrade` stay at a terminal); one apply an hour per key, and for any key none until 10 minutes after a failed apply or an hour after an install; none while one runs. **There is no lock shared with a `delphi update` run at a terminal or with an install, and none is added** (`delphi update` takes none; it replaces the file by renaming). What stands in its place is true and is all there is: this daemon's own in-process flag, the limits above, and a check in the program itself: the daemon passes `--only-newer`, and `delphi update --version` then refuses (exit 3, nothing installed) a release that is not newer than the program installed at that moment, so a program updated by hand after the daemon looked is never put back. A refusal is written as `app.update_refused` with the reason `not_newer`. A daemon that stops while an apply runs ends the child and its group first; a marker file beside the presence file (`<run>/<h>.update.lock`, the child's process id and start time, mode 0600, written when the child starts and removed when it ends) lets a new daemon see an apply that outlived an earlier one, and it starts none while that process is alive.
8. **After.** The daemon does not restart itself. `delphi update --no-restart` leaves running daemons on the old code; the daemon sets a `restart_pending` fact its next presence-file rewrite and its `app.update_state` events carry, and the start screen of spec 130 shows it with "restart when idle" as a copy button for `delphi daemon restart`. The running app keeps running; its next start uses the new build (spec 122 §4 item 3).
9. **Record.** Every request writes an `app.request` event (key name, method) and the outcome (`app.updated` with the versions, or `app.update_refused` with the reason). `delphi app log` prints them.
10. **The gate file.** `crates/delphi/tests/app_grants.toml` gains a third `[[grant]]`, `update`, with the one method; the tests that hold the table (`app_grants.rs`, `app_keys.rs`: the read and `request` rows are unchanged, `GRANTS` and the method counts grow by one) move with it. The pull request changes a gate file and a spawn-site file, so the operator merges it at a terminal.
11. **What a stolen key can do with this grant.** Ask the daemon to install the latest stable release, once an hour, with or without the operator's approval at a terminal (without only under `--auto`); nothing else. That is churn and, if a release were compromised, a faster path to it. It is why the grant is off by default and terminal approval is on by default.
12. **Availability** (added 2026-11-20). The daemon learns whether a newer stable release exists by starting `<current_exe> update --check --home <home>` (spawn-site clause 2; read-only; only what `delphi update --check` prints is parsed, bounded) at start and every 6 hours, and keeps the result in memory as `update_available` (a version string or null). It writes `update_available` and `restart_pending` (bool; set after a successful apply, cleared when the daemon starts) into its presence file ([`specs/130`](130-the-desktop-app-finds-every-daemon-and-says-what-each-is-doing.md) S1) as **optional** fields: `version` stays 1, readers ignore unknown keys, the file is rewritten when a field changes, and the key-name scan of spec 130 AC-2 still holds. The app's start screen and title row show an "Update to vX available" banner from the presence file of the attached daemon (`discover` carries the two fields to the window) with a copy button for `delphi update` and, only when the key holds `update`, an "Update now" button that sends `app.update_apply` (no parameters) through the existing request path.

### 13.3 Acceptance criteria

- **AC-12.** A request filed by a process that then waits is not approved by an Enter at the terminal; only the code typed.
- **AC-13.** `delphi app approve` refuses with no terminal and inside an agent seat, and the daemon refuses an approve that did not come from a controlling terminal.
- **AC-14.** A fourth pending request, a seventh in an hour, a third wrong code, and an expired request are each refused with the limit named, with an `app.refused` event.
- **AC-15.** A key approved by code holds `read` and nothing else; `request` comes only from the prompt's flag or `delphi app grant`.
- **AC-16.** `app.update_apply` on a key without `update` is refused (the table test); with `update`, it carries no parameter and a call with any is refused.
- **AC-17.** Without `--auto`, the call creates a pending update request naming the release the daemon found, and nothing is changed until the operator types, at `delphi app approve` at a terminal, the code the app's window shows; Enter, a typed version, a wrong code, a denial or an expiry changes nothing, and neither the console's list nor any event holds the code.
- **AC-18.** The daemon's only new spawn is the clause named in `spawn_sites.toml`, with the argument list of §13.2 item 4 and nothing taken from the app.
- **AC-19.** A release no newer than the installed one, or a second call within the hour, is refused with the reason.
- **AC-20.** After an apply, `delphi app log` shows the request and the outcome, and the start screen shows the restart-pending fact.

### 13.4 Slices

| Slice | Content | Hours |
| :-- | :-- | --: |
| P1 | `app.pair_request`, the pending list, `delphi app approve`, events, the app's code screen (the console card was dropped, §13.1 item 3) | 8-12 |
| U1 | the `update` grant, `app.update_apply`, the spawn site, the terminal approval (§13.2 item 5), `--auto`, the availability check (item 12), `restart_pending`, the app's banner and button | 10-14 |

P1 changes `server.rs`'s handshake and `APP_ADMIN_METHODS`. U1 changes two gate files and is merged by the operator at a terminal; it needs a red-team pass before merge (spec 120 §9).

## 14. Update caller compatibility (120-A1)

**Status: approved** by the operator on 2026-12-16 (PR #1267, at `6e1a4c57`), in their words: "approve specs … 120-A1 (#1267), …" (one line that approved eleven amendments at once; the rest of it names the others). Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) of this head cleared it.

> **Operator decision, 2026-12-16 (verbatim):** "choose the lower friction / higher capability options for any outstanding choices".
>
> Applied here:
> - the legacy `--only-newer` call exits 0 once the program is installed;
> - the spec 120 text is its own amendment, 120-A1;
> - spec 006's amendment A7 and spec 074's amendment A1 are two PRs;
> - the default path gets no new operator step (consent in A7.7, locks in A7.9);
> - removal capability is kept (spec 074's amendment A1, part (c)).
>
> Applied in v4 (2026-12-16, under the same words):
> 1. After a commit with a follow-up incomplete, the exit is 0 without `--status-exit` and 4 with it. Decided.
> 2. An interrupted `connect --update`: confirmed. Removal is narrowed to the old payload in the unattributable-interruption window, and one `connect --update` restores it.
> 3. A half-removed plugin tree: an open condition, to be verified at build. If a host does not skip a plugin directory without its manifest, the choice returns to the operator.
>
> Applied in v4.2 (2026-12-16, under the same words; none adds a step on the default path):
> - D1. The app opts into `--status-exit` through an environment variable, `DELPHI_STATUS_EXIT=1`, not through a `--help` probe. *Why:* An old program ignores an unknown variable, so there is no probe to go stale, and the argv stays unchanged.
> - D2. A reinstall of identical bytes does no program rename. It runs the follow-ups only. *Why:* It removes the commit ambiguity without a new witness, and it costs nothing.
> - D3. `--review` keeps its §3.7 meaning and is not a gate. A7.5 no longer says a review can be declined. *Why:* There never was a prompt. A prompt would be new friction.
> - D4. The host command is the only owner of the `connections` lock. *Why:* It needs no change to the host entry, so it works before #1268 merges.
> - D5. If the plugin manifest is kept, removal of its dependent files stops. *Why:* A half-removed registered tree breaks the host, which is a worse loss than leaving files. This closes the open condition 3 of the PR decision block.
>
> Applied in v4.3 (2026-12-16, under the same words; none adds a step on the default path):
> - V1. Digests travel in the child's environment, and an updater that ignores them is reported as not enforcing. *Why:* No new flag or argv change. Prevention where supported, and nothing blocked where not.
> - V2. An approval with no digest gets the explicit version-only result. *Why:* It adds no friction and never claims more than it checked.
> - V3. A displaced operator edit is kept until the operator moves it back, and `doctor` prints the `mv`. *Why:* No new command, and no edit is lost.
> - V4. The tree-level decision means a stopped removal restores the whole tree. *Why:* It replaces the half-tree case with a clean state.
>
> Applied in v4.4 (2026-12-16, under the same words; none adds a step on the default path, and none is a real operator decision):
> - V5. A resumed transaction completes unchecked and says so, and the digests are not enforced against it. *Friction or capability:* No friction. A new install can never strand an old one.
> - V6. An aside copy stays when the quiescence tests do not pass, and `doctor` lists it with the command. *Friction or capability:* A small amount of leftover state, but no edit is lost.
> - V7. A destructive host deregister never runs when files are retained. *Friction or capability:* A kept file can leave the registration present, with a printed command. That is the lesser harm, and no capability is lost.
>
> Open questions (the architect's v4.4 Not verified list, to be settled at build):
> - Whether an updater can print `verified:` lines without breaking the legacy "Installed" output parse. I assume the new lines come after it.
> - Whether `fuser` or `lsof` exists on the supported platforms. The rule falls back to "keep".
> - Whether every host's status check can show a disabled registration. If one cannot, that host's outcome is `stop`.
>
> Applied in v4.5 (2026-12-16, under the same words; none adds a step on the default path, and none needs the operator):
> - V8. Aside copies stay by default, and `doctor` offers `mv` or `rm`. *Friction:* Some leftover files and a `doctor` line. This is optional cleanup, not a required step.
> - V9. When the manifest cannot be proven restorable, the registration stays disabled, not broken. *Friction:* The plugin is off until the next `connect --update`. That is friction on a failure path only, and it is the safe state.
>
> Open questions (the architect's v4.5 Not verified list, to be settled at build):
> - Whether a host can disable a registration without deleting files, for every host.
> - That a cross-process lock honored by editors exists. I assume none, so the "keep" default always applies.

**Owner and companion context.** This section is the contract between the daemon's update caller (`crates/delphi-engine/src/app_update.rs`) and `delphi update`. Spec 006 (A7.3, A7.7, A7.9) and spec 074 (its amendment A1, part (c)) are companion context. They are not prerequisites: this section is complete and shippable without them. Where it names a feature of an unmerged amendment, the interim rule below applies.

1. **Argv.** The standalone slice keeps the existing argv unchanged: `update --no-restart --review --only-newer --version vX --workspace WS --home H`. It passes no `--status-exit`.
2. **Spawned identity.** The caller resolves the updater's real path once and spawns exactly that path, not a `PATH` lookup. Before the call it records that file's sha256 and `--version`.
3. **Opt-in by environment.** The caller keeps the argv of item 1 unchanged. When it wants the status exit it sets `DELPHI_STATUS_EXIT=1` in the child's environment. A program that supports it behaves as with `--status-exit`. An older program ignores the variable. There is no help probe, and no `doctor --json` probe decides anything. Because nothing is probed, a binary replaced at the same path between the decision and the spawn cannot make the caller use a stale probe result. Whatever runs is reconciled by item 7.
4. **Legacy exit 0.** `update --only-newer` without `--status-exit` exits 0 once the program is installed, even when a follow-up is incomplete. It prints `Installed <tag>` as today. A caller that parses only exit 0 keeps working.
5. **With `--status-exit`**, exit 4 means "installed, follow-up incomplete". The caller shows the three status lines (`step:`, `state:`, `repair:`).
6. **Skips.** Exit 3 means "not newer". It is a skip in this call.

   **A skip does not set `restart_pending`, and it does not keep it by itself.** The flag is always re-decided by the identity rule of item 8, and that rule has precedence. After a skip (exit 3):
   - installed identity differs from running: `restart_pending` is true, as it was before;
   - installed identity equals running: `restart_pending` is false, so a stale pending flag is cleared.

   The skip changes only the reported call outcome.
7. **Every result is reconciled.** After any exit code, any signal, a timeout, a missing or unparseable output, and even when `Installed <tag>` parses, the caller reads the installed identity of the exact path again, read-only (`--version`, and the sha256 of the file). It decides from identity, never from the updater's output or exit code alone.

   **Reconciliation classifies two things separately.**

   | | Meaning |
   | :-- | :-- |
   | Call outcome | `success` (exit 0, or 4 with the opt-in), `skip` (exit 3), `failure` (exit 1 or another code), `ambiguous` (signal, timeout, missing output) |
   | Binary change | `changed-to-approved`, `unchanged` (identity equals the pre-call value), `changed-other` |

   The caller reports both. It does not call a result a failure because the binary is unchanged.

   | Outcome | Binary | Report |
   | :-- | :-- | :-- |
   | skip | unchanged | a skip. `restart_pending` per the identity rule (item 8), which has precedence (item 6). |
   | success | unchanged, equals approved | success, with `approved_verified` true. This is an identical-byte success or an already-installed one. |
   | success | unchanged, not approved | failure ("the updater reported success, but the installed program is not the approved one") |
   | success or exit 4 | changed to approved | success, `restart_pending` per the identity rule (item 8) |
   | failure | unchanged | failure, no change, the retry rule of item 9 |
   | failure or ambiguous | changed to approved | legacy post-commit: `approved_verified` true, `restart_pending` per the identity rule (item 8), follow-ups unknown |
   | any | changed to something else | failure, reported |

   - **Approved identity.** The approval of §13.2 approves a version for the platform this app runs on. At approval, the app reads the release's signature-verified checksum file (the one §13.2 already checks during the update) and records, for that platform, every digest it lists:
     - `archive_sha256`, the digest of the release archive;
     - `exe_sha256`, the digest of the extracted executable, when the checksum file lists it.

     The caller never takes a digest from the updater's output.

     The caller passes what it recorded in the child's environment: `DELPHI_EXPECT_ARCHIVE_SHA256` and `DELPHI_EXPECT_EXE_SHA256`.

     **Prevention (receiver contract).** An updater that supports `DELPHI_EXPECT_ARCHIVE_SHA256` and `DELPHI_EXPECT_EXE_SHA256` checks them as follows.
     - **Archive.** It hashes the downloaded archive before unpacking. A mismatch exits 1, with nothing staged and nothing changed.
     - **Executable.** It hashes the staged executable in step 2 of 006 A7.5, the verification step, before any backup or journal is written. A mismatch exits 1, with nothing changed.
     - **A pending transaction that predates the approval.** A resume has no approval to check against. A resumed run applies the expectations only if the journal records the same expected digests. Otherwise it completes the old transaction unchecked and prints "resumed an earlier install; digests not enforced". It never abandons the old transaction to enforce the new expectation.
     - **Variables that are unset or empty.** They are skipped.

     **Enforcement is never assumed.** The result carries `archive_digest` and `exe_digest`, each one of `enforced`, `unverified` or `not_supplied`. A digest is `enforced` only when the caller supplied it and the matching line (`verified: archive`, `verified: exe`) appeared. A supplied digest with no line is `unverified`. If the aggregate `digest_enforced` is kept, it is `enforced` only when every supplied digest is `enforced`, `unverified` when any supplied digest is not, and `not_supplied` when none was supplied. A missing line means unverified, and an old updater prints none. The caller does not infer enforcement from exit 0. The version-only fallback stays for approvals with no digest.

     **Reporting.** After the call the caller reads the installed file:
     - with `exe_sha256`, `approved_verified` reports `identity`, and a mismatch is reported as a wrong install (it was not prevented, because an older updater cannot check);
     - without it, `approved_verified` reports `version`, from `--version`, and never claims more.
8. **Separate facts.**
   - `approved_verified`: the installed identity equals the approved release.
   - **`restart_pending` is decided by one rule.** It is true when the installed program's identity differs from the running program's identity, and false otherwise. The exit code (0, 4 or any other) does not set it. A legacy exit 1 after a commit, an ambiguous result and an exit 4 all go through the same comparison. A skip leaves it as it was, and the rule re-evaluates it. Item 5 states the exit code only as a hint for the reported call outcome.
   - `skipped_this_call`: this call exited 3.

   They are three fields and are never merged.
9. **No blind retry.** The caller never re-runs a mutating command because of a failed or ambiguous result alone. After reconciliation (item 7) it may offer one retry, only when the installed identity is unchanged from before the call, and only when the operator confirms. A retry is the same command. A journal left by an earlier run is resumed by that command and not by the caller. The caller does not read the journal to decide.
10. **Acceptance criteria.**
    - **120-AC1:** the legacy call returns 0 after install.
    - **120-AC2:** `DELPHI_STATUS_EXIT=1` is set only when the caller wants exit 4, and an older program that ignores it behaves as legacy.
    - **120-AC3:** A skip with installed ≠ running keeps the flag. A skip with installed = running clears it.
    - **120-AC4:** a fake legacy program that installs and exits 1 is called once, and `restart_pending` and `approved_verified` are set separately.
    - **120-AC5:** a program that fails before commit gets no flag change and no retry.
    - **120-AC6:** a new updater killed right after the rename gives `approved_verified` true and `restart_pending` true, with no retry.
    - **120-AC7:** a timeout, a signal, a missing output and an unknown exit code each take the reconciliation of item 7.
    - **120-AC8:** a changed `PATH` between resolving the updater's path and the spawn does not change which file runs.
    - **120-AC9:** the binary at the same path is replaced between the decision and the spawn: the result is reconciled and no stale probe is used.
    - **120-AC10:** a legacy fake that prints a parseable `Installed <tag>` and exits 1 after the rename gives `approved_verified` and `restart_pending` from identity, and no retry.
11. **Tests.**
    - The `parse_installed` cases for exits 0, 1, 3 and 4.
    - The mixed-version cases: a new caller with an old program, and an old caller with a new program.
    - The environment table: `DELPHI_STATUS_EXIT` set or unset, against a program that supports it and one that ignores it.
    - The same-path replacement test (120-AC9).
    - A fake updater that renames and then kills itself (120-AC6).
    - A release with both digests, with the archive digest only, and with neither. A staged executable that mismatches (a new updater refuses, an old one installs and the caller reports it). An approval record from before this change (version only).
    - A success with the approved binary already installed. A success with a different installed binary. One test per row of the table.
    - A new updater with a mismatched archive and with a mismatched executable exits 1 and changes nothing.
    - A new updater with a matching digest prints the line, and the caller reports `enforced`.
    - An old updater ignores the variables, and the caller reports `unverified`.
    - A pending journal without the digests is resumed and printed as unchecked.
    - A pending journal with the same digests is checked.
    - Exit 0 with the installed program equal to the running one gives `restart_pending` false. Exit 1 with a changed installed program gives true. Exit 4 with a changed program gives true.
    - Both supplied, only the archive line printed: archive `enforced`, exe `unverified`, aggregate `unverified`. Only the archive supplied and its line printed: the aggregate is `enforced`.
12. **Interim rule.** Until spec 006's amendment A7 (#1265) merges, no installed updater supports `DELPHI_STATUS_EXIT`, so the variable is ignored and the caller behaves as item 4. After it merges, the opt-in works through the program's own support of the variable, with no change to this PR.
13. **Slice.** 9.5 h (9 h in v4.4, 8 h in v4.3, 6 h in v4.2, 5 h in v4, 3 h in v3): the exact-path spawn, the environment opt-in, the reconciliation and its classification, the approved identity with the digest recording and passing, the receiver contract for the digests with per-digest enforcement, the single `restart_pending` rule and the skip precedence, and the tests.

## 15. Amendment 120-A2 (APPROVED): the consent action

**Status: approved** by the operator on 2026-12-16 (PR #1270, at `9e6e9071`), in their words: "approve specs … 120-A2 (#1270), …" (one line that approved eleven amendments at once; the rest of it names the others). Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) of this head cleared it.

**Why.** A grant is given by the operator (§5 item 2), and a `request` asks and never approves (§4.2). Spec 062's proposed amendment (PR #1264) wants one in-app act that gives the grant `pin` with no terminal step. A method that a key calls to widen itself would let a raw caller do the same, because the daemon authenticates a key, not a click. This section adds a **consent action**, which is not a request and not a grant.

1. **The consent credential.** An app has a second key pair for consent. The public half is recorded in the key's own entry in `operator/app-keys.v2.json`, with the key's `pin_epoch` and the used challenge nonces (§15 item 3a). The private half stays in `<home>/app/consent.json` (mode 0600, directory 0700) and is never sent. It is recorded **only at an operator-present act**: (a) `delphi app` pairing (§2), (b) `delphi app approve` (§13.1), where the code typed covers both public keys, or (c) a second-factor verification of the kind GOVERNANCE §5.10 describes, typed in the app, bound to this key and this home. No other path records one. A key that has none gets `consent_unavailable`.
2. **The methods** `app.consent_begin` and `app.consent_commit`. They sit under **no grant**, in a "consent" list that the gate file names (§5 item 1). Any key may call them on its own authenticated connection, and the check applies to every key, a `read`-only key and a `request` key alike. The daemon refuses unless the key has a registered credential and the signature verifies.
3. **The challenge.** Random 128 bits, single use, valid 60 seconds, bound to: the home id, the key's fingerprint, the grant (`pin`), the action (`allow`), the daemon's boot id, the key's `pin_epoch`, and the purpose (`pin` or `commit_spec`) and, for `commit_spec`, the binding id. The key signs its canonical encoding with the consent credential.

**3a. One home-wide transaction.**
- **Every writer of the key store** takes the home lock and re-reads the store before writing. The store is `operator/app-keys.v2.json` after the migration and `operator/app-keys.json` only before it (§3a, migration). Today every write goes through `KeyStore::save` (`crates/delphi-core/src/app_keys.rs:401`: a temp file at 0600, fsync, rename), with no file lock. The only lock is a mutex inside one daemon.
  - `KeyStore::save` is not called by itself again. A new `KeyStore::transact(|store| …)` takes a home-wide file lock (`<home>/operator/app-keys.lock`, `flock`), re-reads the key store, applies the change, then saves.
  - **`KeyStore::transact` is the only way to change the key store.** The writers that use it are: pair (`server.rs:1289`), approve (`:1486`), revoke (`:1517`), `delphi app grant` (including `--remove pin`, `:1557`), the prune (`:1017`), `app_prove`'s `last_used` write (`:1307`), `app.pin_remove`, consent enrollment, `app.consent_commit`, and `delphi app keys-restore` (rollback only, below).
  - **A stale write can no longer restore a removed key.** Before this change `app_prove` loads the store, a revoke removes a key, and `app_prove` then saves its stale copy. That would resurrect the key and its grants. After this change every writer re-reads under the lock.
  - **`app_prove` is rate-limited.** It writes `last_used` at most once per 60 seconds per key. The field is informational, so no behaviour depends on it. This keeps the lock off the proof path.
- `KeyStore::transact` holds a home-wide file lock (`<home>/operator/app-keys.lock`, `flock`), not a daemon-local one. Under that lock it does these steps, in order:
  1. Re-read the key store.
  2. Check that the key is live.
  3. Check that the key's `pin_epoch` equals the challenge's.
  4. Check that the digest of this key's entry (its grants, fingerprint and consent record) equals the digest bound at `app.consent_begin`.
  5. Mark the challenge nonce used, in the same write.
  6. Apply the grant.
  7. Add `app.consent` and `app.granted` to `pending_audit` in the same replacement, with a transaction id. They are published after the commit (the audit bullet below), never before it.
  8. Commit as one atomic replacement (the bullet "A commit is one atomic replacement" below). Success is returned only after the rename and directory fsync.
- A failure in 2 to 4 returns `consent_invalid` (revoked, stale epoch) or `consent_stale` (the entry changed). Nothing is written.
- **Consent runs only when every writer honors the lock.**
  - Each daemon of the home reports `lock_capability: 2` in its `app.hello` and `doctor` output. The daemon calls `workspaces::discover` (`workspaces.rs:250`: presence files, then sockets, then a `hello` with a 2-second timeout) and requires every daemon found to report `lock_capability: 2`. If any live daemon does not report the capability, `app.consent_begin`, `app.consent_commit` and enrollment return `consent_unavailable`, and `doctor` names the workspace to restart. These count as **not capable**, and consent returns `consent_unavailable`:
    - a scan that was cut short;
    - a socket with no presence file (a daemon from before spec 130);
    - a probe that went unanswered.

    `doctor` names the workspace or socket concerned. The check reruns under the home lock immediately before the migration.
  - The app then shows the terminal text of D4 for that key. The Allow returns on its own once the daemon is restarted.
- **The store moves to a fence a legacy writer cannot cross.**
  - **Migration.** When `workspaces::discover` (§3a gate) finds every daemon capable, one daemon takes the home lock and migrates once.

    **Cutover.** The retired path `operator/app-keys.json` becomes an empty **directory** (mode 0500). A legacy build cannot authenticate from a directory (`load` fails) and cannot write over one (`save`'s rename fails with `EISDIR`). It therefore serves no key and loses none, because the keys live in `app-keys.v2.json`. The cutover runs under the home lock, after the `workspaces::discover` gate, in this order:
      1. Rename `app-keys.json` to `app-keys.json.retired`. These bytes are the final legacy state. A legacy write acknowledged before this rename is in them. After it, the path is absent, so a legacy `load` finds no keys.
      2. Build `app-keys.v2.json` **from the `.retired` bytes** (merged with any v2-only data, which does not exist on a first migration). Write it with `cutover: "pending"`, fsync it and fsync the folder. It serves no authority.
      3. `mkdir app-keys.json` (mode 0500), then fsync the folder. If it fails with `EEXIST`, a legacy save landed a file in the gap. **Never delete it before `done`; whether its contents count is decided by the merge rule.** Rename it to `app-keys.json.retired.N`, read its bytes, merge them as below, rewrite the pending v2 file, and retry. After five attempts, leave v2 `pending`, serve no authority and have `doctor` name the case. A retry later picks up from the same state.

         **A is the bytes retired at step 1. B is a file a legacy save landed afterwards (`.retired.N`).** A newer file is **not** newer authority, and an older one is not either. The merge is **revocation wins**:
         - **The merge.** Start from the survivor set **S = A**. For each late file B in the order they landed, set **S = S ∩ B**: a key (by `public_key`) survives only if it is in both, and a key's grants (by name) survive only if they are in both. A key found only in a B is dropped and named by `doctor`. The result does not depend on which snapshot looks newer, and **it can never restore a key or grant that either snapshot lacks**. A legacy revoke of the last key saves an empty B, and the empty B makes S empty.
         - **A key found only in B is dropped.** It is not imported, and `doctor` names it ("a key paired during the cutover must be paired again"). The case needs a legacy daemon to pair in a gap of milliseconds, so it is rare. There is no "unapproved" state, because `delphi app approve` approves a pending pairing request and not a key that is already in a file.
         - Both files are kept until `done` and are then deleted. `doctor` reports any key or grant the merge removed.

         **Recovery recomputes; it never resumes a partial merge.** Before marking the cutover `done`, and on every resume, the daemon rebuilds the survivor set from A and every retained `.retired.N`, under the lock: S = A ∩ B1 ∩ … ∩ Bn. Intersection is order-free, so a crash at any step converges on the same S. The `.retired*` files are deleted only after `done` is durable.

         **The cost.** An ambiguous late file costs capability, never safety. A B written from the absent window, or loaded before a later pairing, can drop keys that were not revoked. That needs a legacy daemon that started after the gate, plus a legacy write in a gap of milliseconds. `doctor` names every key dropped, and `.retired*` files stay until `done`. The operator re-pairs those keys.

         The cutover stays `pending` only for the reasons already listed (five failed attempts), never to wait for an operator.
      4. Rewrite v2 with `cutover: "done"` and fsync. Then remove `.retired*` and `app-keys.json.tmp`. A paused legacy save leaves a `.tmp` with old keys. It is never read as authority. If it is found after step 4 (a legacy save that finished writing late), `doctor` reports "an old build wrote to the retired key path" and removes it.

    **No daemon serves an app authority check until `cutover` is `done`.** A daemon that starts and finds `pending` finishes from step 3 under the lock before it serves any authority check. The gate (`workspaces::discover`) runs before step 1. A legacy daemon that starts between the scan and step 3 reads either the real file or an absent path. It cannot make a v2 revoke fail, because v2 serves no authority before step 4.

    **Rollback decision (lower friction):** none on the default path. Downgrading to a legacy build leaves its app access disabled, because `load` fails and it trusts no key. It does not leave it unsafe. The release note says so, and it names `delphi app keys-restore`, a terminal command that reverses the cutover. It is for rollback only and is never needed on a forward path.

    **`delphi app keys-restore`** runs at a terminal only (refused inside an agent seat by the same check that covers every form of `delphi app`) and takes the home lock.
      1. Rewrite `app-keys.v2.json` with `authority: "exported"` and fsync. From here every v2 daemon refuses all app authority, because keys are re-read on each call. An `app.revoke` or `app.grant` in flight is serialized by the lock and either finishes before this step or is refused after it.
      2. Export from **the current v2** only the **live** (unrevoked) keys and **every grant, as its plain name**. An old build ignores names it does not know, so it carries all v2 grants and none are dropped. Consent credentials, epochs, nonces and `pending_audit` are not exported. Publish `pending_audit` first, as recovery does. Never export from a retired snapshot.
      3. Write the legacy file as version 1 to a temp file, `rmdir app-keys.json`, rename the temp file into place, and fsync the folder.
      4. Print "app access needs the previous build", and keep v2 as `authority: "exported"` with the export digest.

    **Resumable.** Step 1 records `export: {state: "pending", digest, file: "app-keys.json.export"}` in the v2 file. Step 3 writes the export to `app-keys.json.export`, fsyncs it, then `rmdir`s the directory and renames the export into place, fsyncs the folder, and records `export.state: "done"`. After a crash, the v2 build still serves no authority. A legacy build sees a directory and trusts nothing. `delphi app keys-restore` run again decides by what is at the retired path:

    | At `app-keys.json` | `app-keys.json.export` | Action |
    | :-- | :-- | :-- |
    | a directory | present | resume: `rmdir`, rename, fsync, mark `done` |
    | absent | present | resume: rename, fsync, mark `done` |
    | **a regular file** | gone | **the export was already published.** Mark `done` **without touching the file**. |
    | a directory | gone | regenerate the export from v2 and resume (v2 is still authoritative, because `exported` blocks its authority and no legacy daemon could write) |

    If the file is regular, compare its keys with the recorded export digest, for information only. A difference is reported ("n changes since the export"). **It is never overwritten**, so a legacy revoke made after the rename stays. A later re-upgrade imports the current legacy file, as before.

    A v2 daemon that finds `pending` prints "run `delphi app keys-restore` to finish".

    **Projection.** Each legacy field round-trips as itself:
      - Each exported key carries **every field `AppKey` requires**, copied from the v2 record as it was built from the legacy file: `name`, `public_key`, `paired_at` and `last_used`, which have no serde default, and `app_version`, which has one. v2 keeps all five. The export also copies the grants (plain names) and `update_auto` as its own field. A key missing any required field is not exported, and the command names it.
      - **`update_auto` is its own field** and is copied from v2's `update_auto`. It is **never** inferred from the `update` grant, and never set when v2 has none;
      - anything v2 holds without a legacy field (consent credentials, epochs, nonces, `pending_audit`) is **not exported**. The command prints one line per kind of loss.

    **Re-upgrade.** The migration finds `exported`, renames the old v2 file to `app-keys.v2.json.exported` and **never reads it as authority again**. It builds a **new** v2 from the active legacy file, with `generation` incremented. Consent data is kept only for keys still present in that legacy file.
  - **Until the migration happens** (a legacy daemon is running) nothing changes and consent stays off, as today.
- **A commit is one atomic replacement.** `KeyStore::transact` takes the home lock, reads `app-keys.v2.json`, applies the change (grant, epoch, nonce, entry) and writes a temp file. `transact` fsyncs the file, renames, then **fsyncs the folder**, which `save` does not do today. The cutover does the same after each of its renames and after the `mkdir`. The new `save` for test fixtures does it too. Success is returned only after that. Readers read the one file, so they never see a split snapshot.
- **Audit is published after the commit.** Each `pending_audit` entry records `{event_id, txn, destination: {workspace, mission}, event}`. A transaction that spans several destinations writes one entry per destination. Add `event_id` to the event (`event.rs:10`), with `#[serde(default)]`, so older files without it still load. The publisher does a **synchronous append that returns its error**, replacing the background task that ignores errors. It targets the entry's `destination` and not the daemon's default mission. Dedup uses an **id index file** per destination: `<workspace>/local/missions/<id>/event-ids`, one id per line, append-only. It sits **beside** the mission's `events/` folder, not inside it, so nothing that lists `events/` sees it. A `destination` is `{workspace, mission}`, so the path is built from those two fields. The publisher creates the file on first use, with the mission's folder mode. The publisher checks it, then appends the event, fsyncs, appends the id and fsyncs. A crash between the event and the id leaves a duplicate on replay. Before the first append of an entry, the publisher records `replay_checkpoint: {segment, offset}` (the log's current end) in the `pending_audit` entry, durably. Dedup searches the log **from the checkpoint to its end** for the `event_id`, and checks the id index. No window of 64 entries is used. The entry is cleared only after the event and the id are durable. Live (non-replayed) events use the same call, so no event is lost on error. Recovery replays the remaining entries before the first authority check. **A daemon publishes only for the workspace it serves.** `pending_audit` is home-wide, and each entry names its `destination` workspace and mission. A daemon appends an entry only when the entry's workspace is its own. It does this at start, after each `transact` it commits, and when a `Locked` retry timer fires. An entry for another workspace stays pending, untouched, until a daemon that serves that workspace runs. **No daemon calls another.** There is no hand-off method and no credential for one. (The app's `stop_elsewhere` call, signed with `<home>/app/key.json`, is not reused. No daemon holds that key.) A `Locked` result is a retry and never a clear. If the mission folder is missing (the mission was deleted), the entry is cleared and `doctor` reports "audit event dropped: mission gone". It does not retry forever.
- **Recovery runs before the first authority check.** A daemon recovers under the home lock before serving any app authority check after a start: it finishes a pending cutover (above) and publishes any `pending_audit`. This needs no new write when there is nothing pending.
- `save` is public only under `#[cfg(any(test, feature = "test-support"))]`, and writes the v2 store. No production code calls it, and every production writer uses `transact`. A source-scan test fails if a non-test file mentions `.save(` on a key store.

**3b. First enrollment of an older key's credential** (the key has no consent credential).
- A new method pair, `app.consent_enroll_begin` and `app.consent_enroll_commit`, sits in the consent list and under no grant.
- **Daemon-verified path.** The app generates the key's consent key pair and sends the public half. The operator types the home's second-factor code in the app (GOVERNANCE §5.10). The daemon itself verifies that code, and the app never decides it.
- **Binding.** The enrollment challenge is bound to the key's fingerprint, the home id, the new public key, the daemon boot id and the key's `pin_epoch`. It is single use and valid 60 seconds.
- **Attempt limits.** Five wrong codes per home in ten minutes, then a lock-out that doubles with each repeat. Every attempt is audited with the key name and outcome, never the code.
- **No silent replacement.** A key that already has a credential gets `consent_exists`. Replacing it needs the operator at a terminal (`delphi app approve` for that key), which is an equal alternative.
- The public half is written by `KeyStore::transact` (3a). The private half stays in `<home>/app/consent.json`.
- One in-app dialog may combine enrollment and the Allow, with one code entry for the enrollment and the Allow signed afterwards with the new credential.

4. **Scope.** Two uses, each its own purpose and each bound to exactly what it names, and nothing else:
   - the grant `pin`, action `allow` (item 3);
   - the action `commit_spec`, bound to **one spec binding id** (spec 107's proposed amendment, PR #1266, item 3). The signed challenge carries the binding id, the binding's sha256, its scope (repository, task, path, base commit, amendment number), **the operator's correction choice** (`none` or `same_scope`), the home id, the key's fingerprint, the daemon boot id and the purpose. Changing any of them invalidates the signature.
     - **Supersession is rechecked when the authorization is written.** The daemon writes the authorization only if the binding is still the latest for its scope at that moment, under the lock on the authorization store. Otherwise it returns `superseded` and writes nothing.
     - **Disabled until the gates are active.** `commit_spec` returns `consent_unavailable` while `SPEC_COMMIT_ENABLED` (spec 107's proposed amendment, PR #1266, item 1) is false in the build, or while GOVERNANCE.md at the binding's base commit does not carry the §1.4 bound-commit exception. A user of the repository without that text gets no `commit_spec`.
     - It writes the operator authorization of 107 and nothing else, and it gives no grant. It is single use.

   Another grant or action needs its own amendment (§5 item 1).
5. **Revocation.** `delphi app grant <name> --remove pin`, `delphi app revoke <name>` and the app's `app.pin_remove` each raise the key's `pin_epoch` and delete its pending challenges. A challenge or signature from an older epoch fails `consent_invalid`. A pending Allow cannot restore a removed grant.
6. **The limit, stated.** The consent action defeats a caller that holds the pairing key and the socket but not the consent credential. It does not defeat a process running as the operator that can read both files (§12 item 3; GOVERNANCE §5 item 13). It is a confirmation, not a defence.
7. **Tests and slice.** The tests of 062 test 33, and these:
   - **Race.** On two daemons sharing a home, remove the key (or `pin`) on daemon B while daemon A commits a pending Allow. Run 200 interleavings. After each run the grant is never present for a removed key, and the nonce is used at most once.
   - **Mixed version.** With a running daemon that does not report `lock_capability` (an older build, a socket without a presence file, or an unanswered probe), `consent_begin`, `consent_commit` and enrollment return `consent_unavailable` and write nothing. After that daemon is restarted on a capable build, the same flow succeeds. Separately, a key entry changed outside the consent flow between `consent_begin` and `consent_commit` makes the commit fail `consent_stale`, through the digest of step 4.
   - **Enrollment, tested separately from pairing:**
     - correct code → one credential for exactly this key and home;
     - wrong code, an expired challenge, a replayed one and a challenge for another key are each refused;
     - the sixth attempt in the window is locked out;
     - a key with a credential gets `consent_exists`;
     - no path gives a second credential without the terminal act.
   - A `commit_spec` signature does not give `pin`, and a `pin` signature does not authorize a commit. A `commit_spec` for a superseded or consumed binding id is refused. A request key and a read-only key both fail the raw call.
   - Each of the six writers races a `consent_commit`, 200 interleavings each: no stale save restores a removed key, grant or epoch.
   - A proof racing a revoke never resurrects the key.
   - A `last_used` write is not made twice within 60 seconds.
   - **Delayed legacy write.** With a registered daemon that does not report `lock_capability`, consent returns `consent_unavailable` and writes nothing. After the daemon reports the capability, the same flow succeeds. A delayed stale `save` by a capable daemon outside `transact` cannot be written, because `save` is public only under `#[cfg(any(test, feature = "test-support"))]` and no production code calls it. A source-scan test fails if a non-test file mentions `.save(` on a key store.
   - **Legacy start after a successful scan.** After the migration, start a legacy build from `main`: a legacy build's `load` fails on the directory, trusts no key, and records none. The build from `main` is run against the cut-over home, and the test asserts an error and no keys. No app authenticates through it. Its writes to the old path change nothing in the v2 file. Repeat with a pending `pending_audit` entry: the new daemon publishes it once on its first call.
   - **Crash points.** Inject a crash before the temp file, after the temp file, after the rename, and after the directory fsync. A restart shows the whole old state or the whole new state. The nonce is used at most once, and no pending Allow restores a removed grant.
   - **First call after a crash.** After a crash with no write since, the first `pin` call reads one consistent file, and `pending_audit` is published exactly once.
   - A legacy `save` is paused after writing its tmp file and before the rename. The cutover completes, then an `app.revoke` runs in v2. The legacy save is released and fails with `EISDIR`. Both the old and the new sockets then refuse the revoked key. Add three crash tests, each by the cutover's step numbers:
     - After step 1: the path is absent and `.retired` exists. The restart rebuilds v2 from `.retired`.
     - After step 2: v2 is `pending` and `.retired` exists. The restart finishes from step 3.
     - After step 3: the directory exists and v2 is `pending`. The restart does step 4.

     In each, nothing serves authority before `done`, and no acknowledged legacy revoke is lost.
   - The `EISDIR` test runs on macOS, and Linux needs its own run before the cutover is enabled there. The gate treats an untested platform as not capable.
   - A legacy `app.revoke` is acknowledged after the first migration attempt has read v1 and before the retirement. The final v2 has the key revoked, because step 2 read the retired bytes. Add a second test for the `EEXIST` case: a legacy save lands a file between steps 1 and 3, and its revoke is in the final v2 and not lost.
   - A late acknowledged revoke: B, written by a legacy save acknowledged after step 1, lacks a key that A has. The key is revoked in the final v2.
   - A late stale save that would undo an A-side revoke: the key stays revoked and its grant stays removed.
   - A stale B with a revoke in A: the key stays revoked.
   - The last-key revoke: A holds K, a legacy revoke saves an empty B, and K stays revoked.
   - Two late files in a row: B1 revokes K1, and B2 is a stale snapshot that still holds K1. K1 stays revoked.
   - A crash just after an empty B is retired and before the new S is saved. Recovery leaves the key revoked.
   - B2 lacks a key paired after B2 was loaded. That key is dropped and named. The test documents the cost.
   - An empty A with a stale B: A stands empty.
   - A revoke before the downgrade: the key is not exported, and it does not return after the re-upgrade.
   - A revoke during the downgrade: it is refused after step 1, or already in v2. The key is absent either way.
   - A revoke done on the legacy build while downgraded: it is absent after the re-upgrade.
   - A crash after `authority: "exported"` and before the rename, then a re-run, completes the export once. A key with `update` and without `update_auto` stays that way after the round trip, and so does the reverse.
   - The crash falls after the rename and before `done`. A legacy `app.revoke` removes a key. The restore retry marks `done`, leaves the file as the revoke left it, and a re-upgrade does not bring the key back.
   - The file `keys-restore` writes is loaded by the real `KeyStore::load` of a build from `main`. It returns the same keys, with `paired_at` and `last_used` intact.
   - `keys-restore` in a seat is refused.
   - The exported set is a subset of v2's live keys and grants.
   - **Success reporting.** No path reports success before the rename and directory fsync.
   - **Audit.** No `app.granted` appears before the commit, and a replay publishes it once.
   - Two events are pending, one for workspace W1 and one for W2. The first append (to W1) is durable and the process crashes before its entry is cleared. After the restart, W1's mission log holds that event once, found by its `event_id` across segments. W2's event is published through W2's daemon, or stays pending if that daemon is not running. `pending_audit` ends empty once both daemons have run. Run the test against the real `local/missions/<id>/` path.
   - "Exactly one event with that `event_id`" is counted across segments. One case has the id in the previous segment, because a new segment was claimed after the first append and before the crash.
   - More than 64 events (and a segment rollover) land between the append and the id write. Replay still finds the event once and appends nothing.
   - Replay from W1's daemon leaves W2's entry pending and writes nothing to W2's log. W2's daemon appends it at start, once.
   - Change only the correction choice in an otherwise valid challenge: the signature is invalid. A binding that is superseded between `consent_begin` and `consent_commit` is refused `superseded`. With the flag off, `commit_spec` is refused.
   - A cut scan, a socket without a presence file and an unanswered probe are each `consent_unavailable`.

   This amendment's code is part of 062 S13b.
8. **Coordination.** §14 is 120-A1 (#1267). This is §15. Both PRs change the front-matter `amendments:` entry and the `.json` sidecar, so whichever merges second rebases. They share no text.
9. **Edits to earlier text.** §13 item 6 says the `--auto` record lives "in `operator/app-keys.json`". It now reads "in the key store (`operator/app-keys.v2.json` after the migration)". Readers of the old file move to the v2 file or to `transact`: `app_requests.rs:355`, `app_update.rs:605` and `doctor.rs:1039`, and readers at `server.rs:1014`, `:1325` and `:1332`. §11 gains items 4–18, this amendment's open questions. `save` keeps its signature and writes the v2 store for the 23 test callers outside the module. It is a public test-only function (`#[cfg(any(test, feature = "test-support"))]`).

**Decisions taken by the `architect` (v3.5), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. *(Superseded by v3.6 decision 1.)* **Consent waits for every daemon, with no file-format change.**
   - A format change could make an old daemon lose keys, which is worse than waiting.
   - The cost is that the in-app Allow shows the terminal text until each older daemon is restarted. That is friction only during the upgrade.
2. *(Superseded by v3.6 decision 2.)* **A write-ahead journal that rolls forward**, not a single combined file. This keeps the sidecar and makes a crash recoverable.
3. **`commit_spec` is gated on the build flag and the charter text**, not on a manual switch.

**Decisions taken by the `architect` (v3.6), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. **The fence is a storage move, not a scan.**
   - A scan only observes. A durable fence has to be one that legacy writers cannot write past.
   - The store moves to a new file, `operator/app-keys.v2.json`. *(Superseded by v3.7 decision 1.)* The old `app-keys.json` becomes an empty, valid store.
   - A legacy daemon that starts later (or after a rollback) finds no keys there and fails safe. It writes only the old path, which nothing reads, so nothing real can be lost.
   - I rejected "keep consent disabled until the home can enforce a fence", because that state never improves.
2. **One file replaces the journal and the sidecar.**
   - The v2 file holds the keys, grants, consent credentials, epochs and used nonces. One temp-fsync-rename plus a directory fsync is crash-atomic, so there is no split snapshot for readers.
   - The journal of v3.5 is dropped.
3. **Audit records ride in the same file** as pending entries and are published idempotently after the commit.

**Decisions taken by the `architect` (v3.7), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. A directory fence replaces the stub.
2. The rollback command exists for downgrades only.

**Decisions taken by the `architect` (v3.7 leftovers), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. The audit dedup uses an id index plus a short tail check. The id index was chosen over a tail scan alone, because it needs no scan of the whole log. The tail check covers only the crash gap.
2. `save` keeps its signature as a public test-only writer.
4. The restore command exists for rollback only.

**Decisions taken by the `architect` (v3.8), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. **Superseded decision.** An earlier text kept the newer legacy file on a conflict. That is replaced by the merge rule above. Neither snapshot is newer authority. A revoked key or grant stays revoked, and every late file narrows the survivor set (see the merge).
2. Restore is terminal only, with no daemon stop. Disabling v2 authority is a durable write, and daemons re-read keys every call, so none needs stopping.
3. Re-upgrade imports the legacy state and renames the old v2 aside.

**Decisions taken by the `architect` (v3.9), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. `keys-restore` is **not** `widens`. It exports only keys and grants that v2 already authorizes, and it drops consent credentials. It narrows or equals, and never widens. So no widening ritual is added: terminal only, seat-refused by `delphi app`'s existing check.
2. The audit dedup keeps `event-ids` beside `events/`, rather than naming an event file by `event_id` with `create_new`. The numbered file names are already the order readers use.

**Decision taken by the `architect` (v3.10), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. No new lock path or lock-stealing. A deferred append is acceptable, because audit order is not an authority check.

**Decisions taken by the `architect` (v3.11), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. Revocation wins on the `EEXIST` merge (a key or grant survives only if both snapshots hold it); a key only in the late file is dropped and must re-pair (see the drop rule).
3. `keys-restore` is resumable from a recorded export file.
4. `update_auto` is copied, never inferred.
5. A checkpoint replaces the 64-entry window.

**Decisions taken by the `architect` (v3.12), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. No cross-daemon call exists. Each daemon publishes for its own workspace.
2. A key found only in B is dropped and re-pairs. **A default pending the operator**, because it adds friction in a rare case (§11 item 14).
3. **Superseded by v3.13 decision 1.** The merge rule takes B into account only when it shares a key with A. **Pending a red-team read** (§11 item 15).

**Decisions taken by the `architect` (v3.13), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

1. The merge is an intersection with the survivor set, with no exception.
2. Automatic intersection beats a pause. **A default pending the operator**, because it adds friction in a rare case (§11 item 14).
3. A regular file at the retired path means the export was published, and recovery never overwrites it.
