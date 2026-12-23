---
id: rewrite-daemons
title: "The daemon, one per workspace"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, workspaces]
---

# The daemon, one per workspace

The **daemon** is the long-running Delphi process that serves one workspace. It runs the agents, writes the record of what happened, and answers the programs that show or drive the work. Those programs are its **clients**: the console, the narrator, the short `delphi` commands, the desktop app, a relay, and `delphi mcp` in a host tool. Clients hold no truth of their own. They attach to the daemon over Unix sockets, read a snapshot and follow a stream of events.

The parts fit together like this:

- One daemon runs per workspace, held to one by a lock.
- The daemon listens on five sockets in the Delphi home's `run/` folder. The socket a client uses decides what it may do.
- Everything that matters is an event in the mission's log. A database is derived from the log and can be rebuilt.
- After a crash, the daemon rebuilds the work from the log and asks about anything it cannot know.
- Each daemon announces itself with a small **presence file**, so the app and `delphi workspaces` can list every workspace.
- Consoles take turns through a **driver seat**: one console types into a workspace at a time. This rule goes when the full-screen console is deleted.
- A daemon can start at login, if the operator turns that on.
- Errors from every Delphi program go to one **error log**.

Three terms are used throughout. The **home** is `DELPHI_HOME`, else `~/.delphi`; it is written `<home>` or `$DELPHI_HOME`. The **workspace hash**, written `<h>`, names every file of a workspace's daemon. A **mission** is one piece of work, with its own event log.

The daemon's clean environment and its single starter are in *Security posture and authority invariants*. How cards are answered is in *Approval tiers, cards and answers*. The app may start a workspace, stop work, answer cards and send messages, each under its own permission; the rules are in *The app's boundary, key and grants* and *Driving work from the app*. [review:g4-c31]

## One daemon per workspace

A workspace has exactly one daemon. A second one stops with a clear message instead of racing the first.

**DAEM-1.** A workspace is identified by the hash of its canonical path (`realpath`): 12 hexadecimal characters of the blake3 hash. Nothing is keyed by the workspace's name. [005/2.1#2, 136/2#3, 136/3.3#2]

**DAEM-2.** Every daemon file sits in `<home>/run/`. [136/2#3]

| File | What it is |
| :-- | :-- |
| `<h>.lock` | the workspace lock, held by the daemon for its life |
| `<h>.sock` | the console socket |
| `<h>.narrator.sock` | the narrator socket |
| `<h>.relay.sock` | the relay's socket |
| `<h>.host.sock` | the socket `delphi mcp` uses |
| `<h>.app.sock` | the socket a paired app uses |
| `<h>.log` | this daemon's own output |
| `<h>.json` | the presence file (DAEM-49) |

**DAEM-3.** The daemon takes `<home>/run/<h>.lock` itself, by path, before it touches a socket. If another process holds the lock, it exits with code 4. So a daemon that cannot lock never removes a live daemon's sockets or presence file. [136/3.1#2]

**DAEM-4.** The lock is a coordination rule: two daemons must not race for one workspace's sockets. It is not a defence against a local agent, which runs as the operator and can stop or replace the daemon in other ways. [136/3.1#3]

**DAEM-5.** A client that finds no daemon starts one without any setup. Every start path goes through `delphi daemon start`. The daemon signals that it is ready through its socket and presence file, which carry the start attempt's id. The normal start waits up to 15 seconds for that signal. The starter is specified in *Security posture and authority invariants*. [005/2.1#2, 136/3.1#2, review:g4-f36]

**DAEM-6.** Starts that happen together do not race. A launcher retries the connection after waiting for its turn, because a daemon may have started meanwhile. A stale socket is removed only by a process that holds the lock. PID files are informational and never trusted, so a recycled PID cannot wedge a start. [005/2.1#4, 005/2.1#5]

**DAEM-7.** A run that the operator pre-authorized (see *Headless runs, timers and pre-authorized tests*) keeps a direct path. [136/3.1#2, 005/2.1#3, 005/2.1#6]

- The launcher takes an exclusive `flock` on the workspace lock and passes the locked file descriptor to the daemon across `exec` (`--lock-fd`). The daemon inherits the lock and does not take it again by path, so it cannot deadlock against its parent.
- The launcher closes its own copy and waits until the daemon writes to a readiness pipe, after binding, migrations and loading the manifests.
- The wait is 5 seconds. After that, the daemon's own log is shown.

**DAEM-8.** A daemon process started by hand (`delphi __core`) takes the lock by path like any other, so it is refused while a daemon runs. [136/3.1#3]

**DAEM-9.** The home is part of the key. One path under two homes gets two run folders and two daemons. This gap is accepted: a lock inside the workspace would be a file agents can write, and the case needs one path under two homes. Revisit it if it is seen. [136/2#6, 136/3.1#4, 136/1.1#5]

### What a refused start says

**DAEM-10.** One function prints one paragraph for every "already running" case, and the process exits non-zero. The cases are a daemon refused by the lock, a launcher that finds a daemon it cannot attach to because it has no terminal, and a pre-authorized run. [136/3.1#5, 136/3.1#6]

`Delphi is already running for workspace "research" (pid 4121, since 09:14, started by launchd). Open it with: delphi --workspace research. Stop it with: delphi daemon stop --workspace research.`

**DAEM-11.** The facts in the paragraph come from the presence file. A pre-authorized run puts its own first clause before them: "an authorized run needs a daemon of its own". [136/3.1#7]

**DAEM-12.** The launcher prints the paragraph at the terminal. The daemon that loses the lock prints it to its log. [136/3.1#8]

**DAEM-13.** When the presence file is missing or stale (not written yet, or naming a dead pid), the paragraph drops the pid, the time and how the daemon was started, and says `(no details yet)` instead. A stale file's facts are never reported as live. [136/3.1#9]

**DAEM-14.** The commands in the paragraph use the selector of DAEM-64. [136/3.1#10]

**DAEM-15.** The presence file's `started_from` says how the daemon was started: `launchd`, `systemd`, `setsid` or `direct-authorized`. It is untrusted display text. Every reader (the paragraph above, `delphi workspaces`, the app's card) limits it to 64 characters, drops control characters, shows any value outside the list as `unknown`, and uses it only as text. A daemon that wrote no value also shows `unknown`. It holds no secret. [136/3.1#11, 136/6#24]

## Attaching: sockets, tokens and the handshake

The socket a client connects to decides its scope. A capability token is needed on top of that, because sharing the operator's user id is not enough to tell the operator from the operator's other processes.

**DAEM-16.** `<home>/run/` has mode `0700` and socket files `0600`, so no other OS user or browser process can connect. The daemon also checks that the peer's user id equals its own (`SO_PEERCRED` or `getpeereid`). [005/2.1#7, 130/5#5]

**DAEM-17.** The same user id is not enough, because unsandboxed test runs, scripts and harnesses also run as the operator. DAEM-18 to DAEM-21 add further layers. [005/2.1#8]

**DAEM-18.** Every Delphi sandbox profile denies `$DELPHI_HOME/run/**` entirely: no read, no write and no Unix-socket connection. This holds for Delphi's own sandbox (its `shell` tool and sandboxed commands). It does not hold for a harness seat, because a carrier's own shell and file tools do not run in Delphi's sandbox. [005/2.1#9]

**DAEM-19.** A connection that takes its scope from a token must present that token. The daemon closes one that presents none. With no token a process gets no events, no snapshot and no Council streams, so an untrusted local process learns nothing. The app's socket uses a signed key instead of a token (see *The app's boundary, key and grants*). [005/2.1#10, 005/2.1#16]

**DAEM-20.** Tokens are issued only to clients attached to an interactive terminal, over the start channel or a terminal challenge. A program that starts the daemon gets its token by presenting a one-use secret from a private file, which is read once and deleted. The token itself is never in a file or in the environment. A pre-authorized run, which keeps the direct path of DAEM-7, receives it over the readiness pipe. After a daemon restart the token is issued again when the console reattaches through the terminal, so recovered approvals can still be answered. [005/2.1#10, 005/2.1#19, review:g4-c33]

**DAEM-21.** The socket fixes the scope, never what a client claims. A narrator token on the console socket, or a console token on the narrator socket, closes the connection without an answer. `auth.issue` on a socket issues only that socket's kind of token. [005/2.1#13]

| Scope | May do |
| :-- | :-- |
| console | privileged calls (`approval.resolve`, `/budget`, `/permissions`, ratification, `/rewind`) and reading |
| narrator | reading only; it cannot pause anything |

[005/2.1#11, 005/2.1#12, review:g4-c32]

**DAEM-22.** The narrator socket answers a fixed list of read methods and refuses every other name with `FORBIDDEN`. So a new method that changes something cannot be reached from it until someone adds it on purpose. A test names the list and tries every method that changes state. The list is `session.ping`, `events.subscribe`, `session.snapshot`, `observe.snapshot`, `observe.state`, `kb.search`, `kb.get`, `usage.get`, `budget.get`, `approval.list`, `permissions.get` and `ratify.list`. [005/2.1#13, review:g4-f35]

**DAEM-23.** A daemon has five sockets. Who attaches where: [136/2#8, 136/2#10, 136/2#11, 136/2#12, 136/2#13, review:g4-f36]

| Socket | Clients |
| :-- | :-- |
| console | the consoles, the short commands (`decisions`, `pages`, `timers`, `private-read`, `app`, `research`, `daemon status`, `stop` and `restart`), `delphi run`, the background job runner |
| narrator | the narrator window, `delphi status`, the host hooks, an unpaired app |
| host | `delphi mcp` |
| relay | the relay |
| app | a paired app |

**DAEM-24.** The narrator sees exactly what the console sees. Events leave the daemon already cleared of registered secrets, and the narrator shows model text only after removing terminal control sequences. It also sees live reasoning, which exists only in memory. [005/2.1#15]

**DAEM-25.** What the token, the terminal rule and the scope split are worth: [005/2.1#14, 005/2.1#17]

- They stop accidents and escalation through the interface: a bug or a keybinding in a watching window cannot approve or start anything.
- For an agent that has only Delphi's tools and bridge they are a boundary. It gets no console token through them.
- Against a process with the operator's own reach (a host agent, or a seat's native shell) they are a confirmation, not a defence. Such a process can use a terminal, read the operator's files and act as the operator does.

**DAEM-26.** A new console or window can always attach, also while a command runs outside the sandbox. The reason: such a command already has the operator's own access, so a check would guard nothing and could block the operator's own window. The unused check in the code is removed *(decided, not built)*. [005/2.1#18, review:g4-d19]

**DAEM-27.** The first JSON-RPC 2.0 call is `hello {protocol_version, binary_version}`. If the major versions differ, the client refuses to attach and tells the operator to run `delphi daemon restart`. This happens, for example, after `delphi update` replaces the binary under a running daemon. [005/2.1#20]

**DAEM-149.** After an update, a client may replace an older daemon by itself only when no task runs and no card waits. This is safe and saves the operator a manual restart. [review:g4-c35]

## The live stream

**DAEM-28.** The daemon gathers `agent.thinking.delta` and `agent.text.delta` events per span and sends merged frames every 16 ms (60 Hz). Several Council specialists together can emit more than 300 deltas a second, which would saturate a terminal and make the layout thrash. [005/2.1#21]

**DAEM-29.** Live frames carry their own number per client, `frame_seq` (`frame_from` to `frame_to`), which is never stored. The durable `seq` is given only when an event is appended to the log. So the two numberings cannot mix or reorder. [005/2.1#21]

**DAEM-30.** Each client has a bounded outbound queue, 1,024 frames by default. When it overflows, the daemon drops that client's queued frames and sends `resync_required`; the client then fetches `SessionSnapshot` again. So a stalled client never grows the daemon's memory or slows the others. [005/2.1#22]

**DAEM-31.** `SessionSnapshot` is the answer to `session.snapshot`: the state of the mission's task graph, open approvals and the agents, built from `state.db`. It is not an event and is never stored. [005/2.2#11]

### Stopping a task and the live picture

**DAEM-150.** `task.cancel` works in the console scope only. It stops one task or all of them. The app's own way to stop work is in *Driving work from the app*. [005d/8#2, review:g7-c20]

- The task ends as `task.cancelled`, and recovery never offers it again.
- The model call in flight is charged its full reservation, because its real usage cannot be known. A crash follows the same rule.
- Approvals that wait on the task are closed.
- A build's worktree is kept and nothing is merged.
- A command already running in a sandbox finishes or times out on its own, and its result is ignored.
- Each event commit runs as its own task, so an abort can never leave a gap in the sequence.

**DAEM-151.** `observe.state` is read-only. The daemon computes the picture once, so every client agrees. Streamed text is never part of it. [005d/8#3, review:g7-c20]

**DAEM-152.** Each node in `observe.state` carries `endpoint`, `model`, `tier`, `waiting`, `started_ms`, `ended_ms` (absent while it runs) and `after`, the ids of the nodes it follows. `after` comes from the event when the plan records it; otherwise it is derived from the parent and the order of creation, and the field's documentation says so. `pace` holds the last twelve per-minute token totals. Each task carries its `tokens`. [005/4.1#2, 005f/7#4, 005e/9.3#2, 005e/16#12, 005g/4#7, review:g7-c20]

### Alerts

**DAEM-153.** The daemon writes `monitor.alert` events. `{kind: "loop", tool, n, failed}` is written once, when a span's streak reaches six identical calls in a row or three failures in a row. `{kind: "cap", pct: 80 or 95}` is written once for each level. Loops need their own signal because an agent can return success while it spends its budget on retries. [034/5#11, 034/3#6, 034/2#7, review:g7-c20]

**DAEM-154.** An alert goes nowhere by itself. An operator hook on `monitor.*` carries it out. The relay does not, because it carries only its six approval and completion kinds, and sending alerts to a phone would be a decision of its own. [034/5#11, 034/5#21, review:g7-c20]

**DAEM-155.** There is no alert for silence: it would need a timer in the daemon. [034/5#18, review:g7-c20]

## The event log

The log is the only source of truth. Everything else the daemon keeps is derived from it.

### Files and writing

**DAEM-32.** A mission's log is split into segments, `local/missions/<id>/events/NNNNNN.jsonl`, rotated at 64 MB. `missions/<id>/events.jsonl` names the whole segmented log. `local/state.db` is an SQLite index that can be rebuilt from it. The daemon is the only writer of both. [005/2.3#2]

**DAEM-33.** The write order is: assign `seq`, append, `fsync`, and only then update SQLite or act on the event. [005/2.3#3]

- Every event is fsync'd before anything depends on it. `agent.block.complete`, `agent.usage`, approvals and `action.*` are always fsync'd at once.
- Only events that nothing depends on until the mission closes (narration text) may be batched, within 250 ms.
- A new segment also fsyncs its directory.
- At start the daemon cuts off a torn final line and replays the events past SQLite's `last_applied_seq`.

**DAEM-34.** Single token deltas are not stored. Each completed block (text, thinking, tool call, tool result) is stored once, as `agent.block.complete`. Live deltas exist only in the frame merger and in a ring buffer in memory per span, for reconnects. [005/2.3#4]

**DAEM-35.** During Round 1 of a Council, each seat's completed blocks stay in the daemon's memory. They are appended, and given their `seq`, in one fsync'd batch when the round is released. Live Round 1 streams go only to clients with a token, never to agents. Agents cannot read the log at all. [005/2.3#5]

### Redaction and retention

**DAEM-36.** Before an event reaches the disk or a client, a deterministic redactor masks known secret formats (provider API keys, `gh` tokens, PEM blocks, and `.env`-style `KEY=value` pairs for configured names) and every credential the daemon resolved while running. Those credentials are matched raw, in base64 and URL-encoded. One shorter than 12 characters is matched only in a key and value context, to avoid false positives. [005/2.3#6]

**DAEM-37.** A signed reasoning block is never altered while keeping its signature: [005/2.3#7, 005/2.3#8, 005/2.3#9, 005/2.3#10]

- In a live tool loop, the daemon keeps the exact signed blocks of the open loop in memory and replays only those.
- If redaction changes a signed block, the stored copy drops its signature and gets `replayable: false` and `signature_dropped_reason: "redacted"`. It is only ever replayed as an unsigned `<prior_reasoning_note>`. Recovery restarts an open tool loop whose stored signed blocks cannot be replayed, from the user turn that opened it.
- Reasoning that the provider redacted (opaque `data`) holds no plain text. It is stored and sent back byte for byte.

**DAEM-38.** `delphi gc` touches closed missions only. After 30 days it writes a new segment in which reasoning blocks become `{compacted: true, thought_blake3}`, with no text or signature. It then appends `log.compacted {replaced_segments, digest}`, and only after that deletes the old segments. `seq` values never change. [005/2.3#11]

### The envelope

**DAEM-39.** Every stored event is an `EventEnvelope`. Live frames are not envelopes. [005/2.2#2]

| Field | Meaning | Required |
| :-- | :-- | :-- |
| `v` | schema major version (1) | every event |
| `seq`, `timestamp`, `mission_id`, `type`, `payload` | order, time, mission, kind and content | every event |
| `agent`, `span_id`, `task_id`, `endpoint_id`, `access_path`, `model_tier`, `model_id`, `attempt` | who ran, where and on which model | `agent.*` events as well |
| `trace_id`, `parent_span_id`, `mode`, `round` | position in the run and in a Council | not stated as required |

[005/2.2#4]

**DAEM-40.** `endpoint_id`, `model_id` and `agent` always carry canonical ids and resolved values, never theme names. [005/2.2#4]

**DAEM-41.** Readers ignore fields they do not know and refuse a major version they do not know. That refusal is what lets a rollback detect a newer schema. [005/2.2#3]

### Event types

**DAEM-42.** The event types with a fixed payload: [005/2.2#5, 005/2.2#8, 005/2.2#9, 005/2.2#10]

| Event | Carries |
| :-- | :-- |
| `agent.block.complete` | `block`: a content block, with `provider_meta` and the `replayable` flag |
| `agent.usage` | `provider`, `input_tokens`, `cache_read_tokens`, `cache_write_tokens`, `output_tokens`, `thinking_tokens`, `cost_usd`, `reserved_usd`, `usage_source`, `cost_model`, `outcome`, optional `reservation_id` |
| `budget.reserve` | `reservation_id`, `amount` |
| `budget.release` | `reservation_id` |
| `task.created` | includes `prompt` |
| `dag.node.added` | also the stored section-tag `nonce` |
| `span.taint` | `ceiling`, `cause` |
| `provenance.stamp` | `zone`, `path`, `blake3`, `tier` |
| `task.output`, `task.completed`, `turn.interrupted`, `mission.recovered`, `endpoint.throttled`, `endpoint.reauth_required`, `ratify.applied`, `ratify.rejected`, `budget.cap` | their own subject |

Budget amounts are micro-USD for metered access and tokens for a subscription. `agent.usage.reservation_id` settles a reservation. The budget is rebuilt from `budget.reserve`, `budget.release` and `agent.usage` alone. The log rejects an `agent.usage` event with a missing field or an out-of-range `usage_source`, `cost_model` or `outcome`.

**DAEM-43.** The events of the model pool: [005/2.2#6]

| Event | Carries | Says |
| :-- | :-- | :-- |
| `model.exhausted` | `endpoint_id`, `model_id`, `reason`, `reset_at?`, `raw` (the provider's text, redacted) | an endpoint and model pair ran out of quota |
| `model.recovered` | `endpoint_id`, `model_id`, `by?` | it is back, by reset time or probe |
| `model.promoted` | `from`, `to`, `reason` | a span runs on a substitute |
| `model.degraded_confirm` | `state` (`asked`, `confirmed`, `declined`, `timed_out`), `substitute`, `detail?` | the question about using a weaker model, and its answer |
| `model.homogeneous` | `avoided`, `used` | a critic could not leave the author's model family |
| `task.blocked` | `reason: no_model`, `back_at`, `why` | a task waits for a model |
| `task.unblocked` | `resumed`, `waited_secs?` | that wait ended |

`from` and `to` are `{endpoint_id, model_id}`. `status.md` shows the pairs that are out, the latest substitutions and confirmations, and a task that waits for a model.

## The usage ledger

**DAEM-44.** Every model call produces one `agent.usage` event, fsync'd at once. The daemon derives the `usage_ledger` table in `state.db` from these events, so the ledger can be rebuilt. The budget enforcer, the narrator's agents pane, `/usage` and later efficiency tools all read this one ledger. [005/2.4#2]

**DAEM-45.** The ledger's columns are below. The primary key is `(mission_id, seq)`, because `seq` counts per mission. A second table, `applied (mission_id, last_seq)`, holds the highest `seq` applied for each mission. Applying is idempotent and strictly in order. An index covers `(mission_id, role, task_id)`. [005/2.4#3]

| Column | Type | Meaning |
| :-- | :-- | :-- |
| `mission_id`, `seq` | text, integer | the `agent.usage` event in that mission's log |
| `ts` | text | time |
| `task_id`, `span_id` | text | the task node and the span |
| `role` | text | role id, never a theme name |
| `mode` | text | `direct`, `dag` or `council` |
| `provider`, `model_id` | text | the concrete model, as resolved from configuration at call time |
| `model_tier` | text | `fast`, `workhorse` or `frontier` |
| `attempt` | integer | the retry-ladder attempt, 1 to 3 |
| `input_tokens` | integer | input that was not cached |
| `cache_read_tokens`, `cache_write_tokens`, `thinking_tokens` | integer, default 0 | |
| `output_tokens` | integer | |
| `cost_usd` | real | priced from the configured price table at call time |
| `reserved_usd` | real | the reservation made before the call, to study overshoot |
| `endpoint_id` | text | |
| `access_path` | text | `api`, `cloud`, `gateway-native`, `gateway-compat` or `harness` |
| `usage_source` | text | `reported` or `estimated` |
| `cost_model` | text | `metered` or `subscription` |
| `outcome` | text | `ok`, `failed_verification`, `rate_limited`, `error` or `cancelled` |

All columns are `NOT NULL`.

**DAEM-46.** Where the token counts come from: [005/2.4#4, 005/2.4#5, 005/2.4#6, 005/2.4#7]

| Case | Recorded as |
| :-- | :-- |
| `api`, `cloud`, `gateway-native` with a usage report | the provider's numbers, `usage_source = reported` |
| the same paths, a completed stream with no report | `outcome = error`, `cost_usd = reserved_usd`, tokens estimated as `ceil(utf8_bytes / 4)` |
| `harness`, `gateway-compat` that omit usage | estimated the same way, `usage_source = estimated`, `outcome = ok` |
| a call interrupted by a crash or kill | its full reservation, `usage_source = estimated`, `outcome = cancelled` |

**DAEM-47.** The first version records all of this and shows totals in the agents pane and `/usage`. Analysis of efficiency comes later, and needs no schema change: tokens per task, cache-hit ratio, the cost of retries, and cost per verified task by tier can all be computed from this table. [005/2.4#8]

## Recovering after an interruption

After a closed terminal, a daemon crash, `SIGKILL`, a reboot or a power loss, Delphi rebuilds the mission from what is on disk. It continues every node that can safely continue, and asks the operator about anything it cannot know. It never blindly redoes an external side effect, and never loses an approved result.

**DAEM-48.** Recovery works as follows. [005/2.5#2, 005/2.5#14, 005/2.5#15, 005/2.5#16, 005/2.5#17, 005/2.5#18]

1. It runs when the daemon starts, or with `delphi resume [<mission>]`.
2. It cuts off a torn final log line and rebuilds `state.db` past `last_applied_seq`.
3. It rebuilds each open mission's task graph and every node's last durable state, then reconciles each node by the table in DAEM-48b.
4. It writes `mission.recovered`, then shows a **recovery summary** in the console before any node resumes. The summary lists what will resume, rerun or wait, and what needs a decision. Only nodes with nothing to decide resume automatically (`[r]esume all`, `[s]elect`, `[p]ause mission`).

**DAEM-48a.** Everything needed to resume is an event, fsync'd at once: [005/2.5#3, 005/2.5#5, 005/2.5#6, 005/2.5#7, 005/2.5#8, 005/2.5#9, 005/2.5#10, 005/2.5#11, 005/2.5#12, 005/2.5#13]

| Event | Carries |
| :-- | :-- |
| `mission.created`, `dag.node.added`, `dag.node.state` | the task graph and each node's state, attempt number and ladder step |
| `handoff.sent` | the full `HandoffEnvelope`: pointers, constraints, routing directive |
| `agent.block.complete` | each completed block, signatures included, enough to rebuild an agent's turn history |
| `budget.reserve`, `budget.release`, `agent.usage` | reservations and actual use |
| `approval.requested`, `approval.resolved` | every approval and its answer |
| `action.intent`, then `action.result` | a pair written around every side effect outside the daemon's own files: outbound calls, `gh` operations, merges, dependency installs, harness launches. The intent is written first |
| `worktree.checkpoint` | the worktree's tree SHA after each tool step |
| `council.round` | round boundaries; Round 1 content stays in memory until the round is released |
| `provenance.stamp`, `ratify.*` | taint and ratification state |

**DAEM-48b.** What happens to a node depends on what it was doing: [005/2.5#19, 005/2.5#21, 005/2.5#22, 005/2.5#23, 005/2.5#24, 005/2.5#25, 005/2.5#26, 005/2.5#27, 005/2.5#28, 005/2.5#29, 005/2.5#30]

| The node was | On recovery |
| :-- | :-- |
| `pending`, `done`, `failed`, `escalated` | Unchanged. |
| in a model call that had not completed | The entire interrupted turn is discarded, completed blocks included, and retried from the last completed turn with the same routing directive, because reasoning providers reject partial assistant turns. The call is charged its full reservation (`cancelled`, `estimated`), because providers cannot report its use afterwards. It is no strike on the retry ladder. After 2 consecutive interruptions of the same turn, the node escalates instead. |
| in a tool step in a worktree | Changes after the last `worktree.checkpoint` are shown as a recovered-changes diff. *Keep* runs every changed path through the path guard (no `.git`, links or protected inodes), stamps the files `min(L3, external_ceiling)` (unverified) and writes a new checkpoint. *Discard* rewinds to the last checkpoint. |
| waiting on an approval | The approval is raised again, never assumed granted. Its original timeout restarts. |
| holding a granted Red approval, with no `action.intent` yet | The grant expires and the approval is raised again, so a stale grant can never be acted on after a restart. |
| in Council Round 1, with no `council.round {round: 1, state: released}` event | All held Round 1 blocks are discarded and Round 1 is rerun for all seats. This is safe because no seat saw another. The release event and the Round 1 blocks are written in one fsync'd batch before Round 2 is sent. |
| in Council Round 2 | Round 1 and the completed Round 2 outputs are kept. Only unfinished Round 2 seats rerun, against the same released Round 1, so Round 2 never critiques stances that were discarded. |
| past an `action.intent` with no `action.result` | The outcome is unknown. The daemon runs the action's check where one exists: the PR by branch, the webhook by idempotency key, the merge by commit SHA. If the check confirms the action, it appends and fsyncs `action.result {verified_by: check}`, so `/rewind` and the audit trail see the side effect. If it cannot verify, the node waits for the operator ("did this happen?"). It is never retried blindly. |
| in a harness subprocess | The process is gone. The task restarts from the last worktree checkpoint with a fresh harness session. Recovered changes are handled as above. |
| part-way through the retry ladder or budget | Both come from the log. Open reservations of interrupted calls are charged in full. Those of calls that never started are released. |

**DAEM-48c.** Every outbound action declares an idempotency key or an after-the-fact check in its tool definition. An action with neither is Red-tier on every attempt, recovery included. [005/2.5#31]

**DAEM-48d.** After every change of a node's state, the daemon writes `missions/<id>/status.md` again from the log: the goal, progress, current nodes, open approvals, pending decisions, spend against budget and the last recovery summary. The operator or a teammate can read where a mission stands without a running daemon. Delphi never reads the file back as truth. [005/2.5#32]

**DAEM-48e.** An agent resumes from its stored blocks, its `HandoffEnvelope`, its worktree and the mission's artifacts, never from a session on the model's side. A long-running node whose history is over the context budget takes the fresh-start path of the context circuit breaker (see *The turn loop, context and single-turn calls*), with the 5-line diagnostic built from the log. [005/2.5#33]

## The presence file

Each daemon announces itself with a small file. It lets a reader find daemons without starting a process or asking for new authority.

**DAEM-49.** The daemon writes `<home>/run/<h>.json` once it is ready to serve, and removes it with its sockets on a clean shutdown. The file has mode `0600`. It is written under a temporary name in the same folder and renamed. [130/2#2, 130/2#4, 130/1#4]

| Field | Value |
| :-- | :-- |
| `version` | 1 |
| `instance` | the daemon's instance id, 32 hexadecimal characters |
| `pid` | process id |
| `binary_version` | the release it runs |
| `workspace`, `workspace_name` | the absolute path, and the folder's base name |
| `home` | the absolute path of the Delphi home |
| `started` | the time it started |
| `narrator_socket`, `app_socket` | absolute socket paths |
| `started_from` | how it was started (DAEM-15) |
| the start attempt's id | which start produced it (DAEM-5) |
| `update_available` | optional: the newest stable release found, when it is newer than the one running |
| `restart_pending` | optional: an update was applied and the daemon still runs the old code |

[130/2#3, 136/3.1#2, 136/3.1#11, review:g4-f39]

**DAEM-50.** The file holds no secret: no token, key or ticket. A test fails if it has a field whose name contains `token`, `secret`, `ticket` or `key`. [130/2#5]

**DAEM-51.** A crash leaves a stale file, so a reader never trusts one. A daemon counts as **running** only when its narrator socket accepts a connection, answers `hello`, and the answer matches the file. The narrator's `hello` answer still carries no daemon id, so a reader matches the `pid`. That is weaker than matching the `instance`: a recycled pid on a reused socket path would pass. Otherwise the daemon is shown as **stopped**. A reader never deletes a presence file; the daemon's own restart overwrites it. [130/2#6, review:g4-f39]

**DAEM-52.** A narrator socket with no presence file beside it is listed as `older daemon`, with only its hash and whether it answers. [130/2#7, 130/1.2#4]

**DAEM-53.** What a presence file says is data. It is parsed within limits and never run. A name or path in it is shown as text and never used as a command, a URL or a file to open. Nothing in it affects a grant, a key or a pairing. A forged file can only show a card that fails its probe, or point at a socket the app could reach anyway. It cannot raise trust, because the app signs a challenge that names the socket it connected to. [130/5#3, 130/5#4]

**DAEM-54.** Delphi runs no registry daemon and keeps no shared database of daemons. Either would be a new long-lived process and a new authority. Discovery is local: same user, same home. There is no network discovery. [130/1.2#5, 130/1.1#3]

## Finding, naming and switching workspaces

The app and `delphi workspaces` show the same list: the daemons that run, and the workspaces that do not. The app never knows something the terminal cannot show.

### The list

**DAEM-55.** The list merges two sources by workspace hash: [136/3.4#2, 136/1#7, 130/3.1#2, 130/3.1#3]

- **Daemons**, from the presence files in `<home>/run/`. A file is read only if it is a regular file of at most 4 KiB, owned by the operator, with no group or other permission bits. Anything that cannot be parsed is skipped, not an error. Each narrator socket is then probed (DAEM-51).
- **Workspaces that are not running**, from a scan of `<home>/workspaces/*` in name order. An entry counts if it is a directory, owned by the operator, not a symbolic link, and holds a regular `config.toml`, which is the mark of a workspace. The scan reads names and file types, never contents.

A workspace started by path from outside `<home>/workspaces/` is listed while it runs and drops off when it stops. No list is remembered. [136/2#19, 136/3.4#2]

**DAEM-56.** The states, in the order the list sorts them where the sources set one: [130/4#2, 130/4#3, 136/3.4#3, 136/3.4#8]

| State | Means |
| :-- | :-- |
| `needs you` | an approval waits, or an agent waits on the operator; sorts first |
| `not checked` | the daemon runs but was not summarized, or did not answer in time; sorts after `needs you` and before `working` |
| `working` | agents are running |
| `idle` | the daemon runs and has nothing to do |
| `stopped` | a stale presence file and no daemon |
| `older daemon` | a socket with no presence file |
| `not running` | a workspace with no daemon and no stale presence file |

**DAEM-57.** `delphi workspaces [--json] [--home <dir>]` prints the list: name, state, path, version, needs-you count and `started_from`. [136/3.4#4]

**DAEM-58.** The app keeps its own scan instead of running `delphi`, because the two programs share no code. A test on each side holds the two lists equal over one fixture home. [136/3.4#5]

**DAEM-59.** The limits below never hide waiting work. [136/3.4#7, 136/3.4#8, 136/3.4#9, 136/3.4#10, 130/3.1#2, 130/3.3#7]

| Reader | Presence files | Folders | Summaries |
| :-- | :-- | :-- | :-- |
| the app | 32 | 64 | 8 daemons |
| `delphi workspaces` | 1,024 | 1,024 | not stated |

- A daemon that was not asked, or did not answer, is `not checked` and never `idle`. Waiting work can be unknown, but it is never shown as absent.
- When a limit cut the list, its last line says how many were not shown and names `delphi workspaces`. Past its own limit, that command prints the same line.

**DAEM-60.** For each running daemon the app opens a short read-only narrator connection with its own token, asks `observe.state` and closes it. It takes the agents that are `running`, `waiting on you` or `escalated`; the approvals waiting, with their count and the oldest `since_ms`; the session in flight and its mission; and the tokens and `spent_usd`. It reads each daemon at most once every 5 seconds, and only while the start screen or the list is showing. A daemon that does not answer within 2 seconds has no summary. [130/3.3#2, 130/3.3#3, 130/3.3#4, 130/3.3#5, 130/3.3#6, 130/3.3#7]

**DAEM-61.** The window shows tokens, not dollars. `spent_usd` is not displayed. [130/3.3#8]

### Names and commands

**DAEM-62.** The label is the base name of the workspace's folder. When two workspaces share a name, the list shows the shortened path under it, and the title row shows the path only then (`delphi · ~/work/delphi`). Within one home this happens only for a daemon whose workspace is not `<home>/workspaces/<name>`. [136/3.3#2, 136/3.3#3]

**DAEM-63.** A renamed folder is a new workspace with a new hash. Its old history stays where it was. There are no display names chosen by the user. [136/3.3#4, 136/1.1#6]

**DAEM-64.** Every command that Delphi prints or offers to copy names its workspace without ambiguity, through one **selector**: [136/3.3#5, 136/3.3#6, 136/3.3#7, 136/3.3#8, 136/3.3#9, review:g4-c34]

- It is `--workspace <name>`, plus `--home <home>` when the home is not the default.
- A value is quoted only when it contains characters that a POSIX shell treats specially, or begins with `~` or `-`. It is then put in single quotes, with an embedded `'` written `'\''`. A plain name is printed without quotes.
- A workspace that is not `<home>/workspaces/<name>` gets no command, only its path, because no `--workspace` value reaches it.
- One function builds it for the launcher's messages and `delphi workspaces`. The app holds its own copy for its copy buttons, kept equal by a fixture of hostile names: spaces, quotes, `$` and a leading `-`.

### The start screen, the title row and switching

**DAEM-65.** At start the app attaches directly when exactly one daemon runs or `DELPHI_WORKSPACE` names one. With several and no name it opens the workspace used last, if that one is running, and shows its name clearly with the list one click away. The clear name keeps the operator from working in the wrong workspace. If the last one is not running, it shows the start screen. *(reopening the last workspace: decided, not built; until then it shows the start screen)* With none it shows the empty state. [130/3.2#3, 130/1#6, review:g4-d20]

**DAEM-66.** The start screen has one card per workspace: name, shortened path, version, state, the counts of DAEM-60, and whether this app is read-only or paired there, and under which name. A card of a running daemon is a button that attaches. [130/4#2, 130/1#5]

**DAEM-67.** Picking a `needs you` card in the list attaches and answers nothing by itself. The operator then answers the request in that workspace, in the app under its permission to answer, or in a terminal. [130/4#3, 136/3.6#5, review:g4-c31]

**DAEM-68.** A card with no running daemon shows `delphi daemon start` with the selector and a copy button. The app may also start the workspace, under its own permission for that; the rules are in *Driving work from the app*. [130/4#4, 136/1.1#2, 136/3.6#6, review:g4-c31]

**DAEM-69.** When the daemon's version differs from the app's, the card shows both ("daemon 0.6.4, app 0.6.5") and says that `delphi update` restarts idle daemons. [130/4#5]

**DAEM-70.** With no daemon found, the window says "Nothing is running. Start Delphi in a terminal", with the start command and a copy button. When no `delphi` is found either, it says how to install it. [130/4#6, 136/3.6#6]

**DAEM-71.** In the title row, the workspace name sits next to the connection dot and is always a button that opens the list, even with one workspace. The name of the app's key is in the list's footer. The dot is green when attached and paired, hollow when attached read-only, and grey while reconnecting. [136/3.6#3, 136/3.6#7, 136/3.6#8, 136/1#8]

**DAEM-72.** Keyboard: the name can take focus; Enter opens the list; arrows move; Enter attaches; Escape closes. [136/3.6#9]

**DAEM-73.** Under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1`, nothing in the start screen, the title row or the list animates, and no spinner is shown. [130/4#8, 136/3.6#10]

**DAEM-74.** The window has three bridge commands for this: `daemons` (the daemons with summaries), `workspaces` (the merged list) and `attach`. None starts a process. None reads the filesystem outside the run folder, except for the directory entries of `<home>/workspaces/`. They are reads, and add no method or grant. [130/4#9, 136/3.4#6, 130/5#2, 130/1#7, 136/4#9, 136/4#10]

**DAEM-75.** `attach` takes only a workspace hash that the last list returned. It points the bridge at that daemon's sockets and connects again, as after a lost connection. A daemon that refuses the app's key is read on the narrator socket, and the window says so. [130/3.2#2, 130/4#9]

**DAEM-76.** The bridge tags each event with the hash of the daemon it came from. After a switch from A to B, the window drops every event tagged A, including one already in flight. [136/3.4#11]

**DAEM-77.** Every one of these app actions has a terminal equivalent: `delphi workspaces`, `delphi daemon start --workspace <name>`, `delphi --workspace <name>` to attach, and `delphi daemon stop`. [136/3.7#3]

**DAEM-78.** Not offered in this chapter: [130/1.1#4, 136/1.1#6, 136/1.1#7]

- a menu-bar item. It needs a Tauri plugin, which the app's dependency gate refuses. How the app tells the operator about a Red item is in the chapter on the app's screens; [review:g7-d19]
- stopping a workspace from the app;
- a `/workspace` command in the console;
- opening a console from the app, restarting when idle, showing the seat's holder on a card, or needs-you across workspaces in the dot. Each needs its own approved change.

### One app key per home

**DAEM-79.** A key paired at one daemon opens a session at every daemon of the same home, with the grants its record gives it, because all of them read the one record `<home>/operator/app-keys.json`. A daemon of another home refuses it. [130/3.2#2, 136/1#6, 136/2#14, 136/3.5#3]

**DAEM-80.** The signature still covers each daemon's nonce, instance id and socket path. So an exchange recorded at one daemon is refused by another. This binding stays. [130/3.2#2, 136/3.5#2]

**DAEM-81.** `delphi app revoke` at any daemon ends the key at every daemon of the home: [136/3.5#3, 136/3.5#4, 136/3.5#5, 136/3.5#6]

- the daemon that runs the revoke closes its own connections;
- every other daemon refuses the key at its next call, because the record is read on each call;
- a stream already open on another daemon closes when that daemon next reads the record: at its next call or its next event delivery, whichever comes first.

**DAEM-82.** Against a process running as the operator, the key check guards against mistakes, such as an unpaired copy of the app acting. It does not stop such a process, which can read the key file. Against an agent that has only Delphi's tools, pairing and grants remain boundaries: it cannot pair a key, grant itself anything or read the key file through those tools. Pairing itself is in *The app's boundary, key and grants*. [136/3.5#9, 136/3.5#10, 136/3.5#11, 136/4#2]

### What the app may start

**DAEM-83.** The spawn-site gate, which lists every place Delphi starts a process, scans `app/src-tauri/` as well as `crates/`. For this chapter's functions the app starts `delphi daemon where` and the system's `open` or `xdg-open`, and nothing else. [136/3.8#2, 130/1.1#2, 136/2#17]

## The driver seat

The driver seat belongs to whoever types into a workspace's console. One console holds it at a time. A second console is refused, or takes the seat over with `--take`. Every other client attaches without it. The seat exists because two consoles typing into one session, and two screens answering one card, are confusing. It goes when the full-screen console is deleted (DAEM-110). [136/1.2#3, 136/3.2#2, 136/1#5, review:g4-d18]

**DAEM-84.** The seat guards against confusion. It is not a security boundary. Any process running as the operator can attach without claiming it, or use `--take`. The console token's terminal check likewise confirms intent and stops no agent. The seat changes no authority. [136/3.2#72, 136/13.1#2, 136/4#4]

### Who holds it

**DAEM-85.** Only consoles hold or contend for the seat. The app never does. A console holding the seat does not refuse the app, and the app never makes a console use `--take`. A turn the app sends while a console drives shows on that console as one line. The order of app turns is in *Driving work from the app*. [136/13.1#3, 136/13.1#6, 136/13.1#7, 136/3.7#4]

**DAEM-86.** The seat belongs to a console **instance**, not to a connection, because every console has two connections: one for commands and one for events. Only these connections claim it. [136/3.2#3, 136/3.2#4, 136/3.2#5, 136/3.2#6, 136/3.2#7, 136/3.2#8, 136/3.2#9]

**DAEM-87.** Every other caller claims nothing and attaches while a console holds the seat: the launcher's own connection, `delphi run`, the research follow, `pages`, `decisions`, `timers`, `private-read`, `app`, `daemon status`, `stop` and `restart`, the job runner, `delphi mcp`, the relay, `delphi status`, the hooks and the app. So a host session is never refused because a console is open. [136/3.2#10]

### The claim

**DAEM-88.** A console claims the seat with an optional `driver` object in `hello` on the console socket. There is no new socket, scope or token. A `hello` without `driver` is admitted as a connection that does not drive. [136/3.2#11, 136/3.2#12, 136/3.2#13, 136/3.2#16, 136/3.2#17]

| Field | Value |
| :-- | :-- |
| `instance` | 16 random bytes in hexadecimal, made once per console process and shared by its two connections |
| `role` | `command` or `events` |
| `tty` | the terminal's name |
| `generation` | optional: the generation the console last held |
| `daemon` | the daemon instance id from the last reply this console saw, sent with `generation` |
| `take` | optional `true`: take the seat over |

**DAEM-89.** The daemon keeps one seat: `{instance, generation, pid, tty, since, bound: {command, events}}`. `pid` comes from the peer's credentials. `tty` is cut to 32 characters, without control characters. `generation` is a counter raised at every grant and every take; it starts at 1 each time the daemon starts. A granted `hello` answers with `seat: {instance, generation}` and the daemon's `instance`. [136/3.2#14, 136/3.2#15]

**DAEM-90.** The daemon's instance id is a fresh random id made at each start. It differs from the start attempt's secret and is never a credential: it is sent in replies and compared, and authorizes nothing. [136/12.2#5]

**DAEM-91.** The daemon honours `driver` and `take` only on a connection admitted with a console token. On the app, host, relay and narrator sockets, a `hello` carrying either is refused with `driver_not_allowed`, not ignored. On the app socket this holds for every key, `control` or not. Callers that hold a console token but do not drive cannot be told apart by scope, so for them the rule is kept on the client side (DAEM-87). [136/3.2#18, 136/13.1#3]

### Admission

**DAEM-92.** One function decides each claim, under one lock. The rows are read from top to bottom, and the first that matches decides. [136/3.2#19, 136/3.2#21, 136/3.2#22, 136/3.2#23, 136/3.2#24, 136/3.2#25, 136/3.2#26, 136/3.2#27, 136/3.2#28, 136/3.2#29, 136/3.2#30, 136/3.2#32, review:g4-f38]

| Seat | The claim presents | Result |
| :-- | :-- | :-- |
| any | a generation whose `daemon` is not this daemon's instance (it restarted) | handled as "no generation" below; `take` is not implied |
| free, and this instance held it last | no generation | reclaimed at the last generation, not raised |
| free | no generation | granted; the generation is raised |
| held by this instance | no generation | answered with the current generation; an older connection of the same role is closed first |
| held by this instance | the current generation | admitted; an older connection of the same role is closed first |
| held by this instance | another generation | admitted and rebound at the current generation, which the reply carries; an older connection of the same role is closed first |
| held by another instance | a generation, without `take` | refused: `driver_seat_lost` |
| held by another instance | no generation and no `take` | refused: `driver_seat_held {pid, tty, since}` |
| free | the generation last granted, same instance | reclaimed at that generation |
| free | any other generation | refused: `driver_seat_lost` |
| any | `take` and no generation | taken (DAEM-95) |

**DAEM-93.** At most one connection per role is bound to the seat, so two connections can never both drive. The rows for the holder's own instance exist so that a console cannot lock itself out when one of its connections drops while the other is binding. Only another instance can have raised the generation past the holder's, so a mismatch on the holder's own instance is not a displacement. [136/3.2#26, 136/3.2#31, 136/3.2#32]

**DAEM-94.** The seat is freed when the last connection bound to the current generation closes. A crash closes it too. There is no hold timer. A close of a connection that is not bound to the current generation changes nothing, so a late disconnect never clears a newer seat. A freed seat remembers its last holder and generation until the daemon restarts. [136/3.2#33]

### Taking over

**DAEM-95.** `delphi --take` and `delphi chat --take` move the seat in one atomic step. Under the seat's lock the daemon raises the generation, binds the seat to the new instance, closes every connection of the old generation, and logs `driver.taken {from_tty, by_tty, from_generation, generation}` to the event log and the error log. [136/3.2#34, 136/3.2#35, 136/3.2#36, 136/3.2#37, 136/3.2#38]

**DAEM-96.** `--take` needs a console token, so a terminal, as attaching does. It is used once, on the process's first claim, and never repeated on a reconnect. A take is visible and logged, not prevented. [136/3.2#40]

**DAEM-97.** The daemon sends the old console no notice, because a console cannot tell a take from a crash or a network fault by its connections closing. A closed connection always means "reconnect". The reconnect is refused because the seat is held, and that refusal ends the old console and names the holder's terminal. [136/3.2#39]

**DAEM-98.** The old driver is fenced at commit. Every request that changes state and arrives on a driver connection (answering a card, sending a turn, `/ratify`, a setting) is checked against the seat's current generation when it commits, not when it arrives. A mismatch is refused with `driver_seat_lost`. The list of these methods is fixed in the code (`crates/delphi-core/src/seat.rs`). The check and the commit are one critical section with the take, so every commit falls strictly before or after each take. [136/3.2#41, review:g4-f38]

**DAEM-99.** Open cards and running turns survive a take. [136/3.2#42]

- Cards keep their identity, payload and deadline, and the new driver answers them.
- A running task belongs to the mission and keeps running.
- A message the daemon accepted before the take stands. One it had not committed is refused.
- Text typed in the old console and not sent is lost when that console exits.

### Reconnecting, and how a console ends

**DAEM-100.** Any closed connection triggers a reconnect. On each connection the console presents its instance, its generation and the last daemon instance it saw. [136/3.2#43, 136/3.2#44, 136/3.2#45, 136/3.2#46, 136/3.2#47, 136/3.2#48]

- If the daemon has not restarted, the reconnect is admitted, even before the daemon sees the old connection close.
- If it has restarted, the claim is fresh and without `take`. The first console to claim a free seat wins. A seat held by another live instance is refused.
- After a lost claim reply, the console claims again with no generation, at most 3 times within 10 seconds.
- A displaced instance is refused with `driver_seat_held` or `driver_seat_lost`.

**DAEM-101.** A reconnect never resends a request that changes state and was sent before the connection closed. The console shows it as not sent, and the operator may send it again. Card ids are unique across daemon starts, so an old answer can never match a later card. [136/12.2#4]

**DAEM-102.** A refusal at start, a refusal or loss on reconnect, and retries used up all end the console the same way: both connections stop retrying, the terminal is restored, the console says why, and it exits with code 4. [136/3.2#49, 136/3.2#50, 136/3.2#51, 136/3.2#52, 136/3.2#53]

**DAEM-103.** At start, before a screen is drawn, the refused console prints: [136/3.2#54, 136/3.2#55, 136/3.2#57]

`A console is already open for "research" on ttys003 (since 09:14). Use that one, take it over here with: delphi --workspace research --take, or use the desktop app.`

The app is named as a full choice because it can also send messages. *(this wording is decided, not built)* [review:g4-f37]

Its command uses the selector of DAEM-64.

**DAEM-104.** On a refused reconnect it prints `The console for "research" is now open on ttys007 (since 09:20). This one has stopped.` [136/3.2#56]

**DAEM-105.** `--take` is carried to the full-screen console's first claim. When that console exits with code 3 (a version mismatch, before any claim) and `delphi chat` falls back to the inline console, the flag goes with it. Exit code 4 is final and never triggers the fallback. The words of a seat refusal, a lock refusal (DAEM-10) and a version fallback stay distinct. [136/3.2#58, 136/3.2#59, 136/3.2#60, 136/3.2#61, 136/3.2#62]

### What needs the seat

**DAEM-106.** These need no seat and are never fenced by generation: the short console commands, `delphi run`, and everything the app sends. [136/3.2#66, 136/3.2#67, 136/3.2#68, 136/13.1#5]

**DAEM-107.** The seat is about which console drives, not about who may answer a card. Every answer still passes the card checks: the card's identity, its payload hash, its deadline, and the rules on which channel may answer it. Only one answer to a card commits; a second, from any client, is refused as already answered. [136/3.2#69, 136/3.2#70, 136/3.2#71]

**DAEM-108.** The methods that only a driver should send are a second list, fixed in the same file as the list of DAEM-98. It holds no `app.*` method and no card answer. A connection without `driver` that sends one of them is admitted. The code has a refusal for that case, `driver_seat_required`, which is never switched on and is removed from the code *(decided, not built)*. [136/12.2#3, 136/13.1#5, review:g4-d18, review:g4-f38]

**DAEM-109.** One driving console is not guaranteed during an upgrade. [136/3.2#63, 136/3.2#64, 136/3.2#65, 136/3.2#66]

- A new console on an old daemon gets a reply without `seat`. It runs, and prints once: `this daemon keeps no driver seat; another console may be open (delphi daemon restart runs the new one)`.
- An old console on a new daemon sends no `driver` and is admitted without driving. A new console beside it is not refused.
- `delphi update` restarts the daemon. Consoles already open keep their old program until they exit.

**DAEM-110.** The seat and its rules are removed together with the full-screen console, and `delphi chat` gets none *(decided, not built)*. The app and chat can then be open together, and the first answer to a card counts. The reason: the seat prevents confusion, not misuse, and a separate check already lets an approval be answered only once (DAEM-107). [136/13.1#8, review:g4-d18]

## Starting at login

**(DAEM-111 to DAEM-126: approved, not built.)** A daemon started by hand or by a client does not come back after a reboot. The operator can turn on a login item that runs the existing starter once at each login. It applies to macOS and Linux. [155/0#2, 155/1#2, 155/1#5]

**DAEM-111.** The command is `delphi daemon login enable | disable | status [--workspace <name>] [--home <dir>]`. There is one login item per workspace. It runs `<stable path> daemon start --workspace=<name> --origin=login`, with `--home=<dir>` when the home is not the default. The `--flag=value` form means that a name beginning with `-` is never read as a flag. [155/3.1#1, 155/3.1#2]

**DAEM-112.** The item names the stable launch path `~/.local/bin/delphi`, never a versioned or build-tree path, because the next update would remove one. If that path does not resolve to a regular executable, `enable` refuses and prints the cure. The launch path is in *The plugin, the launch path and delphi connect*. [155/3.1#3, 155/5#2]

**DAEM-113.** What `enable` writes: [155/3.1#4, 155/3.1#5, 155/3.1#6]

| Platform | Item |
| :-- | :-- |
| macOS | A plist in `~/Library/LaunchAgents/`, labelled `<starter label>.login`, mode `0600`, `RunAtLoad` true, `KeepAlive` false. It holds `ProgramArguments` only, each argument its own string, so no shell reads it and spaces need no quoting. No environment block. |
| Linux with a user systemd | `$XDG_CONFIG_HOME/systemd/user/delphi-<h>-login.service` (`Type=oneshot`, `WantedBy=default.target`), then `systemctl --user enable`. `ExecStart` quotes each argument by systemd's rules and writes `%` as `%%` and `$` as `$$`, so expansion cannot change it. |
| elsewhere | Nothing. `enable` names the cause and prints the one command line the operator can add to their own login mechanism. |

**DAEM-114.** On macOS `enable` loads nothing now; the item runs at the next login. `--now` also runs `daemon start` once. [155/3.1#4]

**DAEM-115.** On Linux, `status` says that user units start at the operator's first login unless lingering is on. Delphi never runs `loginctl enable-linger`. [155/3.1#5]

**DAEM-116.** `enable` is the only way the login folders are written. Ordinary starts write nothing to `~/Library/LaunchAgents`. [155/10#3, 155/7#10]

**DAEM-117.** The command is refused for a scratch home and inside an agent seat, so Delphi's own agents cannot use it. It needs no terminal: a host session may run it when the operator asks. The reason: Delphi cannot prove that the words were the operator's, but a terminal never proved that either. `delphi doctor` shows when start-at-login is on and how to turn it off. These rules are no defence against a process with the operator's reach. *(decided, not built)* [155/3.1#7, review:g4-d10]

**DAEM-118.** Delphi gives its own agents no way to install the item: no MCP tool, no hook, no `--yes` and no app button. A process with the operator's reach could still write such a file itself; Delphi neither claims nor tries to prevent that. [155/2#3, 155/4#2]

**DAEM-119.** The item runs the same starter, with the same cleared environment, as a start at a terminal. It widens nothing a start can do. [155/4#3]

**DAEM-120.** There is no supervisor: no `KeepAlive` and no restart after a crash. There is no Windows design, because the daemon's code is Unix-only. [155/2#2, 155/2#4]

**DAEM-121.** `enable` and `disable` check ownership first. Before any call to the service manager, they read the file at the item's path and look for Delphi's marker comment on its first line. Without the marker the item is foreign: the command makes no `launchctl` or `systemctl` call, changes no file, and refuses, naming the path. `enable` writes only when nothing is there or the marker is. [155/3.1#9, 155/3.1#10]

**DAEM-122.** `disable` first unloads a marked item (`launchctl bootout gui/<uid>/<label>`, or `systemctl --user disable`), then removes the file. An unload that fails because nothing was loaded is no error. Any other unload error stops the command before the file is removed, and is reported. `disable` does not stop a running daemon; it says so and names `delphi daemon stop`. [155/3.1#11, 155/3.1#13]

**DAEM-123.** Each command is idempotent and reports each step it took. A partial failure is reported with the command that finishes it, and running the same command again finishes it. `status` shows it as `partial: <what is left>`. [155/3.1#8, 155/3.1#12]

**DAEM-124.** Before enabling, the command says what a login start may lack. It promises nothing about the login environment, because the operator may have set variables there. [155/3.1#14, 155/3.1#15, 155/3.1#16, 155/3.1#17, 155/1#8]

- A launchd login job gets a minimal `PATH`. Without a ratified `[daemon] path`, `enable` warns and shows the proposal of `delphi doctor`.
- Each endpoint whose credential is `env:NAME` is listed by name, with "may have no value after a login start" and a suggestion to use a `keychain:` or `command:` reference.
- If `DELPHI_DAEMON_BACKEND` is set in the shell, it says that the login start does not inherit the terminal's value, and that the login environment may set its own (`launchctl setenv`, `environment.d`).

**DAEM-125.** `daemon start` takes `--origin` with the value `login`, or its default `terminal`, and writes it into the attempt's record. It is an argument, not an environment variable, so nothing in the login environment can supply or remove it. `started_from` keeps its closed list. `delphi daemon status` tells the cases apart: [155/3.1#18, 155/3.1#19, 155/3.1#20, 155/3.1#21]

| Shown | When |
| :-- | :-- |
| `started at login` | the running daemon's attempt carries `origin: login` |
| `started from a terminal` | `origin: terminal`, which covers `enable --now` and any start by hand |
| `login item ran; a daemon was already running` | the login run found a daemon answering, so it started nothing and recorded only that and the time; the running daemon keeps its own origin |

**DAEM-126.** `delphi daemon login status` and `delphi daemon status` confirm over the socket. When only the pid check answers, they show `unconfirmed (pid alive, no answer)`. [155/3.2#6]

### The brief says when no daemon runs

**(DAEM-127 to DAEM-129: approved, not built.)** `delphi mcp` never starts a daemon, so without this line a host learns that none is running only when a tool call fails. [155/1#7, 155/1#9]

**DAEM-127.** `session-start` reads the presence file. It sends nothing to the daemon and stays within its 400 ms budget. [155/3.2#2]

| What it finds | Line |
| :-- | :-- |
| no presence file, or one whose pid is gone | the "no running daemon" line of DAEM-128 |
| a start in progress (the start lock is held, or an attempt's handoff file exists, with no presence file yet) | `a daemon start is in progress` |
| a live pid | nothing, because a live pid is not a live daemon: a pid can be reused after a crash |
| a presence file it cannot read or parse | nothing, because it cannot tell |

[155/3.2#3, 155/1#10]

**DAEM-128.** The line is fixed words and carries no text from another session: [155/3.2#4, 155/4#4]

`No running Delphi daemon was detected for this workspace: tools that need it (search_kb, ask_family, Councils, handoffs, research) will answer daemon_not_running. Tell the operator; they can run delphi daemon start at a terminal, or delphi daemon login enable to start it at each login. Do not start it unless the operator asks.`

Starting the daemon is an ordinary command that the operator may ask for. The last sentence stays `Do not start it yourself.` until `delphi daemon start` drops everything from the environment that Delphi does not need, and a test proves it. *(decided, not built)* [review:g4-c23, review:g8-d45]

When a login item is installed, it ends instead: `the login item is installed but no running daemon was detected; the operator can look at delphi logs`.

**DAEM-129.** The MCP tool `session_brief` returns the same brief with the same line. [155/3.2#5]

## The error log

One file collects errors from the CLI, the daemon and the console, so that a problem can be debugged without reproducing it. The guide is `docs/guides/debugging.md`. [039/039#2, 039/1#2]

### The file and its records

**DAEM-130.** The log is `$DELPHI_HOME/logs/delphi.log.jsonl`, in JSON Lines. The directory has mode `0700`, the file `0600`, and it is opened with `O_NOFOLLOW`. Each record is one write in append mode of at most 16 KB, so processes writing together cannot interleave inside a line, and no lock is held to write. [039/2#2]

**DAEM-131.** The file rotates at `max_mb` (10) and keeps `files` (3): `delphi.log.jsonl`, `.1` and `.2`. A non-blocking `flock` on a side file lets one process rotate while the rest keep appending. [039/2#2]

**DAEM-132.** A record holds: [039/2#3]

| Field | Value |
| :-- | :-- |
| `ts` | RFC 3339 UTC, with milliseconds |
| `level` | the level |
| `component` | `cli`, `daemon`, `engine`, `harness`, `provider`, `ui`, `xenia`, `relay` or `tool` |
| `pid`, `version`, `os` | the process |
| `slug` | a stable kind |
| `message` | the text |
| `context`, `chain`, `backtrace` | optional; the backtrace at debug only |
| `dropped` | how many records this process lost before this one |

**DAEM-133.** Context is a fixed list of keys. Any other key is dropped, whatever the caller passes, and adding one is a code change. There is no key for a body, a prompt, a file's contents, an environment value or a credential, so none can be logged by accident. The keys are `mission`, `task`, `span`, `command`, `args_shape`, `exit_code`, `harness`, `provider`, `status`, `duration_ms`, `tool`, `method`, `kind`, `model`, `role`, `attempt`, `stderr_tail`, `error_type`, `reason`, `from`, `to`, `retry_after_s`, `bytes`, `count`, `store`, `phase`, `view` and `arg_keys`. [039/2#4, 039/5#5]

**DAEM-134.** Every record is cleaned before it is serialized, in this order: [039/2#5]

1. Control, bidirectional, zero-width and line-separator characters are replaced. A newline becomes the two characters `\n`, so one record is one line.
2. The engine's secret redactor runs, including every credential the daemon resolved while running.
3. URL credentials and sensitive query values, bearer tokens, JWTs, DIDs, e-mail addresses, hexadecimal strings of 32 or more characters, and base64-like strings of 40 or more characters with both letters and digits are replaced.
4. The Delphi home becomes `$DELPHI_HOME`, and the user's home `~`.
5. Each field is cut: message 1,500 characters, context values 400, backtrace 4,000.

Redaction runs on at most the first 16 KB of a field.

**DAEM-135.** Known limit: redaction works by pattern. A secret in a shape no pattern knows would be written if it sat in a logged field. A harness's stderr tail is the one place where a third-party program's text reaches the log at the default level. It is cut to 4 KB, redacted and escaped, and captured only while the log is on. [039/6#2, 039/5#6]

**DAEM-136.** Logging is never in the way. Any failure (a missing or unwritable directory, a full disk, a symbolic link in the way, a panic inside the logger) drops the record and counts it. The logger never prints, returns an error or changes an exit code. The next record that is written carries the count; a process that dies first loses it. Callers format text only after checking the level. [039/2#6, 039/5#4]

**DAEM-137.** The levels are `off` (writes nothing, not even the directory), `error` (the default), `warn` and `debug`. `DELPHI_LOG` sets the level. So does `[logging] level` in `$DELPHI_HOME/operator/config.toml`, together with `max_mb` and `files`. The environment wins. [039/2#7]

**DAEM-138.** `delphi doctor` check 14 reports the effective level and its source, the path, the size, the cap and the drops recorded in the file. It warns when the directory is unwritable or records were dropped. [039/2#7]

**DAEM-139.** Agents cannot reach the log through Delphi's tools, because it holds text echoed from tools, stores and CLIs, which makes it a channel for prompt injection and leaks. [039/2#7, 039/2#8]

- `pathguard` denies `logs/` under any spelling (case, `./`, `//`, symbolic links, `..`), for reading and writing. It denies `operator/`, where the settings live, the same way.
- The settings file is not one of the ratified workspace files an agent can propose changes to.
- No RPC method returns log contents. The operator and their own tools read the file.
- This is a boundary for an agent that has only Delphi's tools. A process with the operator's reach can read and write both folders.

### What is captured

**DAEM-140.** The capture points: [039/3#3, 039/3#4, 039/3#5, 039/3#6, 039/3#7, 039/3#8, 039/3#9, 039/3#10, 039/3#11, 039/3#12, 039/3#13, 039/3#14, 039/3#15, 039/3#16, 039/3#17, 039/3#18, 039/3#19, 039/3#20, 039/3#21]

| What happened | Slug | Level |
| :-- | :-- | :-- |
| a daemon call returns an error: method and code; the message at debug only, the parameters never | `rpc_error` | error |
| a method refused on the narrator or relay socket | `rpc_forbidden` | warn |
| a client connection ended in an I/O error | `connection_error` | warn |
| a task ended in an error | `task_failed` | error |
| a tool call returned an error: tool, role, span, why, and argument names | `tool_failed` | warn |
| a harness run failed: reason, exit code, redacted stderr tail | `harness_failed` | error |
| a harness run ended on a spent quota | `harness_exhausted` | warn |
| a provider call failed: endpoint, model, HTTP status, error type | `provider_*` | error; warn for throttle, quota and unreachable |
| a model is marked exhausted | `quota_exhausted` | warn |
| the daemon failed to start (in the daemon, and in the launcher with the tail of the daemon's own log), or the launch lock timed out | `startup_failed`, `daemon_start_failed`, `launch_lock_timeout` | error |
| a panic in the CLI, the daemon or a worker thread: message, location, thread; then the previous hook runs | `panic` | error |
| a command ends non-zero: command, exit code, shape of its arguments (flag names, word count) | `cli_exit` | error; warn for exit code 2, and for exit code 1 of commands that report findings |
| a command prints an error and returns a code (`setup`, `init`, `needs`, start-up) | `cli_error` | error |
| a Xenia journal entry other than success | `xenia_<outcome>` | error for `tampering` and `rejected`; else warn |
| the relay could not deliver a card or notice, or a poll failed | `relay_delivery_failed` | error |
| the relay refused (rate limit, unknown sender) | `relay_refused` | warn |
| the tool bridge cannot reach the span's server | `bridge_unreachable` | error |
| the retrieval reranker or embedder cannot be used | `kb_*` | warn |
| in the console: an uncaught exception, an unhandled rejection, a render error, a stop | `uncaught_exception`, `unhandled_rejection`, `render_error`, `console_stopped` | error |

**DAEM-141.** Failures of agents' tool calls are `warn`, not `error`. They are routine, and at `error` they would drown the default log. Real failures of the engine around them surface as `task_failed`. [039/5#2]

**DAEM-142.** A provider's body or message is never logged, only the status and error type, because the text can echo the request. [039/3#10, 039/5#7]

**DAEM-143.** `tool_failed` carries a `kind`, read from the first line of the result: [039/3#22]

| `kind` | Means |
| :-- | :-- |
| `timeout` | the operator's approval timed out, or a command was killed at its limit |
| `denied` | policy refused the call: a path outside the role's zones, a missing permission, a read-only span, or a card the operator denied (a headless run does this for every Red action) |
| `invalid_args` | the call could not be attempted: a missing or malformed argument, or an unknown tool |
| `tool_error` | it ran and failed, or the text matched none of the others |

The first three are lower bounds: a refusal worded some other way counts as `tool_error`, never the reverse. The same `kind` is stored on the `tool.result` and `harness.bridge_call` events as `failure`, and not on a success.

**DAEM-144.** `arg_keys` lists the call's top-level argument names, sorted: at most 12, each at most 32 characters of letters, digits, `_` and `-`. A model chooses these names, so anything else is left out. Values are never logged, and neither is a hash of one, because a hash of a short path, a small number or a yes can be guessed back. Repeated calls are the loop nudge's job, not the log's. [039/3#22]

**DAEM-145.** The CLI's exit is logged by its shape, because no one place sees the text a command prints. Only commands that return an error to the top also log their text. Usage text, progress and most command output are not captured. [039/5#3, 039/6#3]

**DAEM-146.** After it logs a render error, the console rethrows it, so it stops and prints as it would without the log. [039/5#8]

### Reading it

**DAEM-147.** `delphi logs [--lines n] [--since 1h] [--level l] [--component c] [--mission id] [--json] [--follow] [--path]` reads the log. It is read-only and works offline. It cleans the text again when printing, because the file could have been edited and a terminal is not a safe place for escape sequences. `--follow` survives rotation. [039/4#2]

**DAEM-148.** `delphi debug bundle [--since 24h] [-o file] [--mission id] [--workspace n]` writes a gzip tar with mode `0600`. It never overwrites a file, and prints what it included: [039/4#3]

| File | Contents |
| :-- | :-- |
| `MANIFEST.txt`, `version.txt` | what is inside, and the version |
| `delphi.log.jsonl` | the records, each cleaned again |
| `config.txt` | the logging settings, and the key paths of the operator and workspace configuration with each string value replaced by its length |
| `doctor.txt`, `events.jsonl` | when a workspace resolves: the doctor's report, and the last 200 events of the mission with type, ids and an allow-list of short status fields only |

## Acceptance checks

Tests use a temporary home and stand-in `launchctl` and `systemctl` programs. No test writes a real login item. Checks by hand use scratch homes, never the real `~/.delphi`. [155/8#3, 136/7#23, 130/7#4]

| Check | Proves |
| :-- | :-- |
| A second daemon for a workspace exits with code 4 before it binds a socket; the first one's sockets and presence file are untouched. [136/6#2] | DAEM-3 |
| A launcher that cannot attach prints the paragraph and exits non-zero; the lock loser logs it; with an absent or stale presence file both print the "no details yet" form. [136/6#3] | DAEM-10 to DAEM-13 |
| A missing, unlisted, over-long or control-character `started_from` shows as `unknown` in the message, `delphi workspaces` and the app's card. [136/6#24] | DAEM-15 |
| A test names the narrator's method list and tries every method that changes state. [005/2.1#13] | DAEM-22 |
| A new console attaches while a command runs outside the sandbox. [review:g4-d19] | DAEM-26 |
| After an update, a client replaces an older daemon by itself only with no task running and no card waiting. [review:g4-c35] | DAEM-149 |
| `task.cancel` stops a task that waits on an approval, and the approval is closed. [005d/10#2, review:g7-c20] | DAEM-150 |
| The daemon writes the presence file when ready, with the stated fields and mode `0600`; a clean shutdown removes it. [130/6#2] | DAEM-49 |
| No field of the file is a token, key or ticket. [130/6#3] | DAEM-50 |
| Given a live file, a stale one, one that is not JSON, a symbolic link and one over 4 KiB, the daemon list has the first as running and the second as stopped, and skips the rest. [130/6#4] | DAEM-51, DAEM-55 |
| A narrator socket with no file is listed as `older daemon`. [130/6#5] | DAEM-52 |
| `delphi workspaces` and the app give the same list for one fixture home, and skip a symbolic link, a file, a folder without `config.toml`, another user's folder and the app's 65th entry. [136/6#15] | DAEM-55, DAEM-58 |
| The summary uses only `observe.state`; the narrator list and `app_grants.toml` are unchanged. [130/6#6, 136/6#32] | DAEM-60, DAEM-74 |
| With 70 folders and more than 8 daemons, nothing unchecked is shown as `idle`, and the overflow line gives the count and names `delphi workspaces`. A late event from A is not shown under B. [136/6#42] | DAEM-59, DAEM-76 |
| Copied commands with hostile names and a non-default home reach the intended workspace through `sh -c`; a workspace outside the home gets no command. [136/6#41] | DAEM-64 |
| Two daemons and no `DELPHI_WORKSPACE` open the workspace used last when it runs, with its name shown, and otherwise show the start screen; one attaches; none shows the empty state with the command. [130/6#7, review:g4-d20] | DAEM-65, DAEM-70 |
| `attach` with a hash not in the last list is refused and changes nothing. [130/6#8] | DAEM-75 |
| `needs you` sorts first and offers no answer; the name is a button with one workspace; a shared name shows its path. [130/6#9, 136/6#27, 136/6#28, 136/6#29, 136/6#30] | DAEM-56, DAEM-62, DAEM-67, DAEM-71 |
| A card with no daemon offers a copy button. Without the app's permission to start a workspace, nothing on it starts a process. [130/6#10, 136/6#31, review:g4-c31] | DAEM-68 |
| Under reduced motion nothing on the start screen, title row or list animates. [130/6#11, 136/6#25] | DAEM-73 |
| A key paired at A works at B of the same home with the same grants; another home's key is refused; after a revoke at A, B refuses the next call and closes the open stream. [136/6#10, 136/6#11, 136/6#12, 136/6#13, 136/3.5#7] | DAEM-79, DAEM-81 |
| The spawn-site gate scans `app/src-tauri/`, lists exactly the app's four sites, and fails when one is added. [136/6#26] | DAEM-83 |
| With the full-screen and the plain console each holding the seat, a second console is refused with the words and code 4, draws no screen and does not fall back; every non-driving client still attaches. [136/6#4] | DAEM-87, DAEM-102, DAEM-103, DAEM-105 |
| For both consoles: the two connections share one seat; killing one keeps it and it is bound again; `SIGKILL` of the console frees it. [136/6#5, 136/6#6, 136/6#7, 136/6#8] | DAEM-86, DAEM-94 |
| `--take` raises the generation and closes the old connections; the old console's reconnect is refused, and it names the new terminal and exits 4; `driver.taken` is logged; no notice is sent; a reconnect never sends `take`. [136/6#9] | DAEM-95 to DAEM-97, DAEM-104 |
| Only the two consoles' own connections send `driver`, tested per caller. [136/6#16] | DAEM-86, DAEM-87 |
| Reconnects: admitted before the old close is seen; a lost reply is recovered; a same-role connection replaces the older one; a displaced console exits 4; a daemon restart makes a fresh claim; a crashed connection reconnects. [136/6#17, 136/6#18, 136/6#19, 136/6#20, 136/6#21, 136/6#22, 136/6#23] | DAEM-92, DAEM-100, DAEM-102 |
| A queued answer from the old console is refused after a take and the card stays open; a late close leaves the new seat held; two concurrent takes, or claims, leave exactly one holder (run 100 times). [136/6#33, 136/6#34, 136/6#35, 136/6#36, 136/7#16] | DAEM-94, DAEM-95, DAEM-98, DAEM-99 |
| Version skew: a new console on an old daemon runs and prints the notice; an old console is admitted without driving. [136/6#37, 136/6#38, 136/6#39, 136/6#40] | DAEM-109 |
| A console never locks itself out when a connection drops during start or during a take; the holder's own mismatch is rebound, and another instance's is refused. [136/6#43, 136/6#44, 136/6#45, 136/6#46] | DAEM-92, DAEM-93 |
| A commit stalled between its check and its write while a take runs lands before the take or is refused, never under the new generation (run 100 times). [136/6#47] | DAEM-98 |
| `driver` or `take` is refused with `driver_not_allowed` on the app socket (for every key), and on the host, relay and narrator sockets; without `driver` each attaches. The job runner sends none. [136/6#48, 136/6#49, 136/6#50, 136/6#51, 136/6#52, 136/6#53, 136/13.1#4, 136/13.3#2] | DAEM-91 |
| A card id from before a restart is not found; the instance id differs between two starts and from the attempt secret. [136/12.2#4, 136/12.2#5] | DAEM-90, DAEM-101 |
| A connection without `driver` is never refused with `driver_seat_required`. [review:g4-d18] | DAEM-108 |
| On macOS `enable` writes one plist of mode `0600` with separate arguments and no environment block. [155/7#3] | DAEM-113 |
| On Linux `enable` writes one unit and enables it. [155/7#4] | DAEM-113 |
| `enable` refuses a scratch home, a seat and a missing stable path, each naming its cause, and runs without a terminal; elsewhere it prints the command line. `delphi doctor` shows when the login item is on and how to turn it off. [155/7#5, review:g4-d10] | DAEM-112, DAEM-113, DAEM-117 |
| With an unmarked file, `enable` and `disable` refuse and make no service-manager call; `disable` unloads then removes a marked item, does nothing the second time, and leaves a running daemon running. [155/7#6] | DAEM-121, DAEM-122 |
| `enable` lists what a login start may lack. [155/7#7] | DAEM-124 |
| The arguments parsed from the generated files record `origin: login`; `status` shows each of the three outcomes. [155/7#8] | DAEM-125 |
| The brief prints the line with no file or a dead pid, the in-progress line during a start, and nothing with a live pid or an unreadable file; it never connects to a socket; `session_brief` agrees. [155/7#9] | DAEM-127 to DAEM-129 |
| `delphi daemon start`, run from a host session with extra variables set, passes the daemon nothing from that environment that Delphi does not need. Until this passes, the line ends `Do not start it yourself.` [review:g8-d45] | DAEM-128 |
| No per-start job writes to LaunchAgents. [155/7#10] | DAEM-116 |
| No MCP tool, hook or `--yes` reaches `daemon login`. A seat's file tool is refused both login folders. Its command tool is refused `delphi daemon login enable`, `launchctl` and `systemctl --user enable`. [155/7#11] | DAEM-118 |
| For an `install.sh`, a custom-directory and a Homebrew layout, the item starts the updated binary after an update. [155/7#12] | DAEM-112 |
| Names and homes with spaces, `%`, `$` and a leading `-` survive in the plist and the unit. [155/7#13] | DAEM-111, DAEM-113 |
| A service manager that fails at each step gives a reported partial state that a rerun finishes; a real unload error leaves the file in place. [155/7#14] | DAEM-122, DAEM-123 |
| By hand, on a real macOS and a real Linux login: enable, `delphi update`, log out and in. This comes before the login item merges. [155/8#6] | DAEM-111 to DAEM-113 |
