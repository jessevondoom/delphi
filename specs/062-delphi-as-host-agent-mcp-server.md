---
id: spec-062-delphi-as-host-agent-mcp-server
title: "062: Delphi for host agents: roles, project knowledge, help and Councils over MCP, and learning back"
author: architect
timestamp: 2026-10-31T00:00:00Z
status: approved   # §6.4 (2026-11-16) is an amendment written from the operator's words of that day and takes effect when the operator merges its pull request; by the operator, 2026-10-31 ("approve the spec if it was built on the rules you showed"): D-1..D-5 ratified; D-6..D-9 follow the architect's recommendations; Q-1..Q-5 stay open and each blocks only the slice named in §12. The text as written is approved when this pull request merges.
approved_by: operator (2026-10-31; 062-A5 approved 2026-12-21, PR #1397, at 803679ce6, with the Council waiver, "yes approve both with the council waiver, merge when green")
amendments: "2026-10-31, approved by the operator ('approve the spec changes as needed'): `builder` servable (D-6, §4.3, invariant 8); `route` moves from S2 to S3 (§11); 2026-11-01, asked for by the operator ('i'd like to work around this issue in the code ... since it's visible i'd rather it just work'): a host-raised span may launch in the Claude CLI harness (§6.3); 2026-11-07, approved by the operator ('approve the items in 3', after a Council review of Anthropic's context-engineering posts): search results say what they left out, and a `detail` choice (S12, §11); 2026-11-21, from the operator's words on the Stage 0 defects ('fix them all in the order you see fit'): a host's Council seats run read-only from their first turn and the host mark is keyed by mission (§7.4); 2026-11-21, the operator ('follow your recommendations'): a read-only span has no durable side effects and sends no cards to the operator (§6.3); 2026-12-16, PROPOSED, not approved (drafted by the `architect`; operator decisions D1, D2 and D4 recorded in his words): the MCP server resolves its project from the operator's word first, then from where it was launched, then from the host's roots (§3.3.1, §11 S13a and S13b, §17); 2026-12-17, approved by the operator ('approve spec 062-A4 (#1285) and merge 1285'): 062-A4, S13a part 2 roots mechanics, the 064 §5 item 3 text change, and the Copilot `.mcp.json` decision (§3.3.2); 2026-12-21, draft 062-A5 (§3.3.3): host configs pass the project folder through a fail-open wrapper, and --check reports the resolution"
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec, mcp, host-agents, claude-code, copilot, codex, roles, council, memory, handoff]
---

# Spec 062: Delphi for host agents

> **Status: approved by the operator, 2026-10-31.** Slices follow §11, one per pull request. Extends [`specs/025`](025-plugin-skill-and-tool-compatibility.md) §4.4 (`delphi bundle serve`, read-only knowledge), uses [`specs/041`](041-agent-registry-routing-and-role-extensions.md) §5.6 (`request_help`), [`specs/003`](003-collaboration-and-council.md) §4 (Council), [`specs/058`](058-project-scopes-scaffolding-and-promotion.md) (project scopes), [`specs/004`](004-memory-and-coaching.md), [`specs/031`](031-layered-learning-and-training-mode.md) and [`specs/050`](050-memory-lifecycle-types-supersession-and-trace-mining.md) (staged learning). Amends nothing; where 025 §4.4 says the served surface is read-only, this spec adds a second server and leaves `bundle serve` as it is.
> **Amendment 062-A1 (section 6.5):** Approved by the operator on 2026-12-03 (in one message with the forge-commands amendment to spec 135: "… are approved as recommended"). Every open question of section 6.5 takes its recommendation. Its slices may now be claimed and built, once this text is on `main`.
> **Amendment 062-A2 (section 3.3.1): PROPOSED, not approved.** Drafted by the `architect` on 2026-12-16 while the operator was unavailable. It takes effect only when the operator approves it, and it needs the cross-family red-team read first. No slice of it may be claimed before then.
> **Amendment 062-A5 (section 3.3.3): approved 2026-12-21.** Host configs pass the project folder through a fail-open wrapper, enabled per host only on a recorded probe, and `delphi mcp --check` reports the resolution. Asked for by `specs/001` §6H.10 item 1 before slice 001-H2.

## 1. Scope & Objectives

An operator uses Delphi and also another coding tool (Claude Code, Copilot CLI, Codex, others): a **host**. This spec lets a host, on the same machine, use Delphi without leaving its own session:

1. **Act as a Delphi role.** The host asks for a role by name and receives an assembled *agent pack*: the same governance preamble, role instructions, heuristics, lessons, operator profile summary and project layer a Delphi agent would run with, so it can act as that role in another context (§4).
2. **Know the project.** In a folder that is a registered Delphi project (058), the host can read the approved specs, their status, the context index and project memory (§5).
3. **Ask for help.** The host raises a structured request; Delphi's orchestrator chooses who answers, including itself, and the answer returns as a handoff (§6).
4. **Ask for a Council.** The host raises a question with details; a Council rules; the ruling comes back legible to the host (§7).
5. **Teach Delphi.** What the host learns is *proposed* into Delphi's staged learning and becomes memory only when the operator ratifies it, so it can carry into a pure Delphi session (§8).

### 1.1 Non-Goals

- **Widening authority.** Nothing here lets a host act outside a sandbox, approve its own action, or raise the trust of content it read. Red actions still always ask. A role served to a host is **instructions, not authority** (§4.4).
- **Remote hosts.** Same machine and same user only in this spec (§3.2). A later spec may add remote access, and would bring back a first-call approval card and a stronger identity.
- **Dollar budgets for host use.** Rejected by the operator as too complex across services (§9). There are no counts either (§9): the on/off toggle is the only setting.
- **Host write access to the project.** Dispatched agents are read-only for host-originated requests in this version (§6.3).
- **Replacing `delphi bundle serve`.** It stays frozen and golden-tested.
- **A new memory store.** Host proposals use the existing staged-learning queue.

### 1.2 Simpler Alternative Considered

*Export roles as a Claude Code plugin only* (spec 025 already makes every bundle a valid plugin). That gives a host the role text but not the assembled memory, not project awareness, not Councils, and no way back. It stays as the delivery format of the plugin and skill (§10) and is not enough alone. *Let the host call `delphi run`.* Works, but returns console text and an exit code, not a structured answer, and gives the host no role pack. Kept as the dispatch mechanism underneath §6, not as the interface.

## 2. Principles

1. **One builder.** An agent pack is produced by the code that builds the IPR blocks 1-4 for a Delphi agent (`specs/002` §2), never by a second renderer, so the pack cannot drift from what the agent has learned.
2. **The MCP process is read-only and offline.** Like `bundle serve`, it opens no network and writes nothing. Anything that writes, dispatches or spends goes through the daemon's local socket, which applies scope, taint and the toggle.
3. **Content, not commands.** Everything a host sends (a question, a note, context pointers) is untrusted data at the host's tier. It cannot dispatch, choose scope, name tools or raise trust.
4. **Propose, never silently change.** Host-originated learning is staged (031, 050) and ratified by the operator.
5. **Fail closed, degrade honestly.** When the daemon is down, read-only tools still answer from files; tools that need it say so and never start it silently.

## 3. Server, transport and trust boundary

### 3.1 The server

`delphi mcp [--workspace <name>] [--home <dir>]`: an MCP server on stdio. It reuses the framing, size caps (64 KiB request line, 500-character query, 256 KiB result), path guard and "always an answer or silence, never a crash" rules of `bundle_serve.rs`, moved to a shared module. `delphi bundle serve` keeps its two tools and its golden `tools/list`.

### 3.2 Same machine, same user

- stdio is local by construction. Calls that reach the daemon use its existing unix socket, which is `0600` in a `0700` directory and refuses a peer whose UID differs (`delphi-core/src/server.rs`). **No new authentication is introduced.**
- A setting `[mcp] allow_remote = false` is reserved for the later spec and is refused with a clear message when set to `true` in this version.
- **A host socket, for writes only (S5).** The daemon binds a third unix socket, `<hash>.host.sock`, beside the console, narrator and relay sockets, with the same permissions and UID check. Its token scope is `host`, which needs no terminal (the MCP process is spawned by another tool), and it may call only `session.ping`, `host.propose_note`, `host.record_session_summary`, `host.handoff_put` and `host.handoff_get`. It cannot subscribe to events, and no other scope's token works on it. `delphi mcp` never starts a daemon: with none running a write tool answers `daemon_not_running` and the host keeps working in pack mode.
- Because the operator works both sides, **no approval card is raised for a first call.** The remaining defenses are read-only dispatch, content-not-commands and the toggle. A host steered by injected content is the residual risk and is why those stay mandatory.

### 3.3 Scope resolution

The workspace is chosen as in 058 §3.2 from the server's working directory (or `--workspace`). A folder outside every registered root gets the default project and the home layer only, and **the server never registers or scaffolds a folder** (058 §3.3). A duplicate or corrupt registration fails closed to home scope with a diagnostic.

### 3.3.1 Amendment 062-A2 (APPROVED): the MCP server resolves its project from the operator's word first, then from where it was launched, then from the host's roots

**Status: approved** by the operator on 2026-12-16 (PR #1264), in their words: "approve specs 062-A2 (#1264), …" (one line that approved eleven amendments at once; the rest of it names the others). Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) cleared it at `9871658f`; the only change since is a merge of `main` that settled `compiled/` by rule.

**Problem.** `Server::new` and `without_workspace` take the folder from `std::env::current_dir()` (`crates/delphi-engine/src/mcp_host.rs:1035`, `:1053`). The Copilot CLI plugin starts `${HOME}/.local/bin/delphi mcp` from its own plugin folder (`~/.copilot/installed-plugins/delphi/delphi`), which is not a registered project. Every project-bound tool then fails with "your working directory is not inside a project registered" (`service.rs:2162`, `:2206`). Those tools are `ask_family` with a diff, `request_review`, `scaffold_status` and project scope. The operator also switches projects often and has no way to say where the current workspace is. §3.3 says the project comes from "the server's working directory". This amendment keeps that as the last fallback, adds automatic detection before it, and adds an operator-only way to state the project.

**Rule 1: precedence.** The server resolves one folder. The first source that yields a project **admitted for this host session** (Rule 2) wins:

1. **Session pointer** (Rule 4).
2. **User pointer** (Rule 4).
3. `delphi mcp --cwd <dir>`, set in the host's configuration.
4. `DELPHI_PROJECT_DIR`, set in the host's configuration. The flag wins over the variable.
5. **The launch folder**, `std::env::current_dir()`, when it lies in a registered project admitted for this session. This is today's behaviour, and it is **kept as it is**: it is never replaced by a root.
6. **The client's MCP `roots`**, consulted **only** when source 5 did not yield a project. After `initialize` and `notifications/initialized`, a server that saw `capabilities.roots` sends one `roots/list` request, and again on `notifications/roots/list_changed`. Each root goes through Rule 2. If exactly one admitted project results, it wins. If the roots yield two or more **different** admitted projects, the result is the home layer with reason `ambiguous`. The server never takes the first root, and never guesses.
7. The home layer with the diagnostic of Rule 2. This is today's result for a launch folder outside every registered project.

Detection (3 to 7) stays automatic, and an explicit pointer wins until cleared. The server never blocks `initialize` or `tools/list`. No tool that needs no project ever waits for a root. A project-needing call that arrives while `roots/list` is outstanding waits at most the rest of a 2-second timeout. This happens only when the launch folder gave no project, so the call would otherwise have failed with the error in the Problem section.

**Rule 2: registration is not authorization. Every source passes the same session-scope check.**

- The server canonicalises a folder from any source (symlinks resolved). It refuses non-absolute paths, paths that do not exist and, for roots, any non-`file://` URI.
- **One resolver for every caller, unchanged.** A folder from any source is canonicalised and goes through `scope::resolve` (058 §3.2 path rule, then 058 §23.3.1 `placement` narrowing). That is the resolver `search_kb` and the tools use today. **This amendment does not change nested resolution:** the most specific registered root containing the folder wins, and several ids registered at the same root give the existing closed diagnostic. It does not adopt an "exactly one root" rule. 064 §5 item 3 is changed only by the launch-first order (D1), not by its nesting behaviour. A folder outside every registered root gives the home layer with a diagnostic. An invalid supplied root never falls back to another folder.
- **Admission is one named predicate, `scope::admit(ws_dir, launch_cwd, candidate)`.** `candidate` is a folder (flag, env, root, launch) or a `project_id` (pointer, turned into its registered root with `scope::project_root`). `placement` returns `Option<Held>`, not a project, so admission is composed from the fields `resolve` returns. It is admitted as `Project(id)` only if **all** hold:
  1. **The launch folder is not held.** The launch folder is the session's **immutable launch folder**.
     - The MCP process reports it in `session_open`. The daemon holds it in the in-flight open and publishes it into the record at `session_commit`, from the connection that holds the nonce. It never records a launch folder from a call without a valid token.
     - Each later call carries `launch_cwd` as a check. A different value is refused `launch_changed`. A call with no valid instance token is refused `session_instance_mismatch` before any `launch_cwd` is read.
     - `launch_cwd` is distinct from `Caller.cwd`, which switches with the project.
     - The held check applies to this recorded launch folder. It ignores the daemon's `current_dir()` and the switched `HostLink` cwd (`scope.rs`, placement of the launch folder).
     - **A held launch folder refuses every candidate.** The held state of the recorded launch folder is checked independently of the candidate. A healthy pin, flag, environment value or root cannot substitute for a held launch folder. Each is refused `launch_held`, and the session stays held and read-only (test 27).
  2. **The candidate is registered and healthy.** `resolve(ws_dir, candidate_folder)` returns `project == Some(id)`, `id != default`, `held == None`, `diagnostic == None` and `marker_problem == None`. `scope::is_registered(id)` holds and the root exists.
  3. **Selection is separate from sharing.**
     - **Which scopes may be selected.** A source may select any registered project that is healthy and not held (clause 2), **private projects included.**
       - Selecting P gives the session P's own layer, exactly what a native launch in P gives. A native launch inside a private project is unchanged.
       - A pin to a private project from elsewhere is the operator's explicit act and is allowed. A root is the host's own folder, as the launch folder would be.
     - **What privacy governs.** Privacy and `research_sharing` govern what flows **between** projects (`visible_to`, the sharing rules). They are unchanged and are **not** an admission rule. `host_visibility` derives a mission stamp. It is not a host-admission policy and is not used as one.
     - **Reasons.** A project that is removed, whose root is missing, held or marker-broken is not selectable. There is no "private" revocation, and the earlier promise of one is withdrawn.
     - **No new setting is added.**

  Anything else gives the home layer and a reason code: `launch_held`, `launch_changed`, `held`, `unregistered`, `not_admitted`, `ambiguous`, `stale`. The host never sees a project name or a path (R8).
- **Where it runs.** `admit` is a **pure, read-only function** over the registry, the marker walk and the settings. It is callable in the MCP process **with no daemon**, so daemon-free project reads (§4.6) keep working. The daemon runs the same function again and is **authoritative** for every daemon-bound request (Rule 3a). A parity test holds the two equal on a fixture table.
- **R8 is kept.** No diagnostic, `session_brief` line, `doctor` line or error that reaches the host names a private or foreign project or prints a path. Names appear only on the operator's own surfaces (the app, the terminal, `delphi chat`), as the registry shows them today. The existing taint and egress checks apply to everything the server returns, unchanged.
- A source never registers a project, writes a `.delphi-project` marker, scaffolds anything, or changes a project's trust, label or scope.
- A **named** source (`--cwd`, env or pointer) that is refused by this check does not fall through; it gives the home layer and a diagnostic that names the source (not the project). A **stale** pointer (its project was removed or its root is missing) is the one exception: it is shown stale and falls through.
- The model cannot supply a folder, a project id or a pointer. No tool parameter and no tool result changes the project.

**Rule 2a. The session record.**
- **One authoritative record, home-wide.** Each session has a file `<home>/run/sessions/<session>.json` (the record), beside the presence files, written under the session's `.gate` lock (below). Every daemon of the home reads and writes it through that lock. This is separate from the per-workspace session pointer `<workspace>/local/mcp/sessions/<id>.json`, and `<home>/local/` is not used. It holds the session id, the launch folder, the uid, the current instance's token hash, the ownership chain (the instances that have held the session, in order) and the time the instance opened. It also holds `owner_mode` (`lock` or `fallback`), `generation` (a u64, incremented at every publish), `owner_peer`, `fallback_since`, `owner_socket`, `owner_gone_at` (a timestamp, unset until a confirmed loss, written only if unset, and cleared on reattachment) and `attach_seq` (a u64, reset to 0 at each new generation). `owner_socket` is published **atomically with `owner_peer` and `attach_seq`**, in the same record replacement under `.gate`. Every daemon of the home reads and writes this one file. No daemon keeps its own copy as the authority.
- **Opening.** The MCP process begins with `session_open` and finishes with `session_commit` (acquisition below). The daemon returns the instance token at `session_commit`, not at open. The launch folder it sends is captured at process start (never the current folder). The MCP process keeps the token in memory and sends it with every call. A model-reachable argument cannot set it.
- **Validity.** Any daemon checks a token by comparing its hash with the record's current instance. A call with no valid token for a record that has a live instance gets `session_instance_mismatch`. The daemon never records a launch folder from a call without a valid token.
- **Four files per session** in `<home>/run/sessions/`, none of them replaced in place except the record:
  - `<session>.gate`, a stable lock file that serializes every open and every record write across daemons;
  - `<session>.hold`, a stable inode created once by the daemon under the gate and never replaced, which the MCP process locks;
  - `<session>.json`, the record, replaced atomically;
  - `<session>.open`. `.open` is the in-flight opening (`{base_generation, opener_peer, nonce_hash, expires}`). Only the daemon writes it, and Commit deletes it.
- **Acquisition, in order:**
  1. **Begin.** The MCP process calls `session_open(session, launch_folder, nonce)` with a random 128-bit nonce it chose. Under the gate the daemon refuses `session_in_use` if the `.hold` lock is held, or if another open is in flight (an unexpired `<session>.open`, 30 seconds). Otherwise it creates `.hold` if missing and records the in-flight opening in `<home>/run/sessions/<session>.open`, under `.gate`, holding `{base_generation, opener_peer, nonce_hash, expires}` and the `.hold` inode id. It never writes an opening into the record, which holds committed values only. A second Begin while an unexpired `.open` exists is refused with `session_in_use`. Commit deletes the file. An expired one is replaced by the next Begin. This lets another daemon see the in-flight opening, which a daemon-local state would hide.
  2. **Lock.** The MCP process opens `.hold` read-write and takes an exclusive, non-blocking `flock` on that descriptor. Failure means someone else holds it, and it reports `session_in_use` without a commit.
  3. **Commit.** The MCP process calls `session_commit(nonce)`. Under the gate the daemon checks that the nonce matches the in-flight open and that the `.hold` inode equals the recorded one. It checks that the lock is **held** by trying the lock itself and failing. Only then does it mint the token, write the token's hash, the ownership chain and the inode id into the record (atomic replacement), delete `<session>.open`, and return the token.
  - The record is published only at step 3, so no token exists for an instance that does not hold the lock, and only one open can be in flight.
  - Begin stores **`base_generation`** in the in-flight opening: the record's `generation` at Begin (0 if no record). The opener writes `(base_generation + 1, nonce hash)` into `.hold` once it holds the lock. The daemon creates the file with mode 0600 for the same user, and the MCP process opens it read-write. Commit, under `.gate`, requires:
    - the opening is unexpired and its `opener_peer` matches the caller;
    - the record's current `generation` **equals `base_generation`**, which means nobody published since Begin;
    - the lock is held, and `.hold` equals `(base_generation + 1, nonce hash)`.

    It then publishes `generation = base_generation + 1` **once**. A record whose generation has moved gives `session_instance_mismatch`. `opener_peer` is part of the in-flight opening, separate from the record's `owner_peer`. Commit copies it to `owner_peer`. An MCP process that cannot write `.hold` (a sandboxed seat) has no lock path and uses the fallback. That is unchanged.
- **One ownership decision.** Begin, Commit and the fallback all decide **under `.gate`**, reading the record's `owner_mode` and `generation`, and they publish a successor only through one function:
  - **`owner_mode = lock`:** the owner is gone only if the `.hold` probe finds the lock free **and** the record's token holder has no live connection. A held lock means `session_in_use`.
  - **`owner_mode = fallback`:** the owner is gone only on a **confirmed** loss. A refused or closed connection to `owner_socket` is confirmed, and the 30 s `owner_gone_at` grace starts then. A probe that stalls or times out is **unknown**, not loss. It never starts the window and never lets a successor publish. It refuses with `session_in_use`.

    The probe never runs under `.gate`. The decision procedure is:
    1. Under `.gate`, snapshot `(owner_peer, generation, owner_mode, attach_seq, owner_socket)`. Release.
    2. Probe outside the lock (`ping`, then `session_held`), against **exactly that `owner_socket`**.
    3. Reacquire `.gate`. Apply the result **only if** all five still match. A snapshot taken after the reattach names B's socket, so a later probe asks B. Otherwise discard the result and evaluate once more against the new record. If it moved again, refuse with `session_in_use`.

    Starting the grace window writes `owner_gone_at` only if it is unset, so two daemons that both observe the loss keep the earlier time. A successor is published only after the grace has elapsed **and** a fresh probe, taken by the same three steps, confirms the loss again.
  - A normal opener against a live fallback owner is refused exactly like a fallback opener.
  - A successor writes `generation + 1`.
  - A record whose `generation` is stale is invalid.
  - Begin reads the record only under `.gate`.
- **Acceptance.** Any daemon of the home accepts a token whose hash is in the committed record, from any connection. Tokens are not tied to the issuing daemon. Test 42 and the later cross-daemon steps rely on this.
- **Liveness is the held lock.** Any daemon asks whether an instance is live by trying `flock(LOCK_SH|LOCK_NB)` on `.hold` and releasing it at once. There is no lease and no heartbeat.
- **Daemon A restarting while its MCP process stays alive.** The MCP process still holds the lock, and the record is on disk. Daemon B and the restarted A accept the existing token by its hash. A competing open at B sees the lock held and is refused `session_in_use`. The MCP process sends its token on its next call and needs no re-open.
- **A legitimate reconnect after the owner exits.** The lock is free, so a new `session_open` with the same launch folder and uid succeeds and appends to the ownership chain.
- **Fallback when the MCP process cannot open `.hold`** (a sandbox that also denies reading `<home>/run`).
  - The daemon holds the connection and is the owner, named in its presence file. Another daemon asks it with `session_live` over its socket.
  - This is weaker than the lock, and it is used only where the lock cannot be taken. The test records which hosts use it.
  - **Where the MCP process cannot take the lock.** A sandboxed MCP process cannot reach `<home>/run` at all (mode 0700, `spawn.rs:67`). It never takes the lock or writes `.hold`, and it **always uses the fallback**. The daemon opens, creates and writes everything on its behalf. D's `.hold` binding applies only to the lock path, that is, a MCP process that can open `.hold` read-write.
  - **How `session_live` finds the owner.** Presence files do not name the host socket. So the session record carries `owner_socket` (the daemon's socket path), written when the daemon accepts a fallback open. `session_live` calls `ping` on `owner_socket`. A timeout is unknown. The probe then asks the owner daemon through a second call, **`session_held(session)`**, only after the `ping` answers. The call is made with a token from `auth.issue`, which the cross-daemon path already needs. A `ping` answer proves only that the daemon is up. **`session_held` decides.** Only `session_held` returning true means live. A refused or closed connection on `ping` is confirmed loss. A `ping` answer where `session_held` cannot be obtained (no token) is unknown, so it refuses with `session_in_use`.
  - **The owner connection.** On the fallback, the MCP process opens **one connection** to its owner daemon at `session_commit` and keeps it. The connection is bound to `(session, generation, token hash)`. The MCP process keeps **one idle owner connection beside the per-call connections**. `HostLink` keeps its connection-per-call pattern (`attempt`, `mcp_daemon.rs:109–128`) and is not changed to share one connection. A small `OwnerLink` in the MCP process holds the idle connection and the reconnect thread. It is used only for held-ness and reattachment, never for RPCs. `session_held` is true if and only if **that exact connection** is open. A closed connection starts the grace window, as a confirmed loss.
  - **Reattachment.** An MCP process whose connection dropped (a daemon restart, a blip) reconnects with its token and generation. A background thread retries every 5 s, so an idle process does not wait for its next call. Any daemon of the home verifies the token hash against the committed record under `.gate` and checks that the generation is current. It then clears `owner_gone_at`, records the new `owner_peer`, and increments **`attach_seq`**. This is not a new generation. A reattach to daemon B writes B's socket, B's peer and the new `attach_seq` together.
  - **Stale loss.** The snapshot in the probe procedure includes `attach_seq`. A probe result applies only if `generation`, `owner_peer` and `attach_seq` all match. A reattachment during the grace window, or while a probe is out, therefore discards the stale loss. A successor publishes only if `attach_seq` is unchanged since the snapshot.
  - **The platform limit.** `flock` was checked on macOS only. On a platform where the lock probe is untested, the daemon uses the fallback, and the test records which platform used which mode. Linux needs its own run before the lock mode is used there.
- **The limit is stated.** A same-user process can create or hold the `.hold` lock and the record's files. That is the same-user limit of 136 §3.5 item 4.
- **Recovery after a daemon or machine restart.** The record, the launch folder and the chain are on disk. After a **machine restart** the `.hold` lock is free. After a **daemon-only restart** the MCP process still holds it, and the record and token stay valid, so the restarted daemon accepts the existing token and refuses a competing open (the acquisition text). A reconnect after the owner has really exited resumes as above. Disk-backed results stay readable through the chain.
- **Result ownership** is the session id and the chain: a result is readable by an instance in the chain of the session that raised it, and by no other session. An in-memory result lives with its daemon, as today.

**Rule 2b. The session opens lazily.**
- The MCP process records its launch folder at start, in memory, and does not call the daemon for `initialize` or `tools/list`. Neither is ever blocked by a daemon.
- `session_open` and `session_commit` run, in that order, before the first daemon-bound call. With no daemon, the project-bound read tools serve as in Rule 3 (daemon-free reads, test 29) and no session record is needed.
- When a daemon appears later, the next daemon-bound call opens the session first, with the launch folder captured at start, even if the process's current folder has changed since.

**Rule 3: no capability decrease and no friction increase.**

- A launch whose folder is in a registered, admitted project **keeps that binding**, whatever the client's roots say. Roots can only add a project where today the launch yields none.
- With no pointer, no flag, no env and a launch folder in a registered project, nothing new happens: no extra request, no wait. On every host that works today, resolution is identical. The plugin case, where the launch folder is outside every registered project, is the only one where roots are asked, and it fails today.
- Detection adds no prompt, no setup step and no registration. `--print-config`, `delphi connect` and old `.mcp.json` files stay valid. Using a pointer is optional. The golden `tools/list` is unchanged.
- **One text change in 064 §5 item 3:** its "client's `roots` when offered, else the process folder" becomes "the resolution of 062 §3.3.1". Today's code asks for no roots (a search of `mcp_host.rs` finds no `roots/list`), so today's behaviour is the process folder, and this change keeps it for every launch that has a registered folder.

**Rule 3a: a project switch is a new binding, not an edit of the old one.**

- **A binding** is the pair (project id, scope generation). The generation is a counter kept per host session and raised whenever the resolved project, or its admission, changes. A switch takes effect at the next tool-call boundary. A call reads the binding once at its start and keeps it to its end.
- **Every project-dependent request** from the MCP process to the daemon (`HostLink`) carries the binding, and so does every project resource URI and every asynchronous result. The daemon compares it with the session's current binding and refuses a mismatch with the typed error `scope_changed`. It never re-resolves silently. A local read and a daemon call can therefore never serve different projects within one call.
- **A switch opens a new project-bound mission** through `mission_at` with the new project's folder. The old mission keeps its stamp. It is never re-stamped, and its taint and held state are not discarded (`mission_at` already never re-scopes an existing mission, and nothing in this amendment changes that).
- **The session's label high-water mark carries over** to the new binding by 141's max-label rule. Data the model already holds from project A stays tainted in a session now bound to B.
- **Old references.** A project resource URI issued under a previous binding is refused `scope_changed`. It never resolves against the new project. A **new request** that carries an old binding gets `scope_changed`.
- **The read path.** `result_fetch(id)` serves **read** methods only: `ask_result`, `help_result`, `research_result`, `research_status`, `council_result`, `council_status` (which can return a ruling) and the result of `request_review`. Each checks the originating session instance (2a), the original scope, current admission of the originating project, and current egress. The three refusals of the existing text apply, and `result_withheld` never consumes.
- **Mutating methods stay on a separate, scoped write path.**
  - `research_feed` changes a live job (`research_jobs.feed`). It is allowed only for the originating session instance, only while the session's current binding equals the job's originating binding, and only after `admit` passes. Otherwise it gets `scope_changed` and the job waits and times out as today. It never goes through `result_fetch`.
  - `cancel_job` only ends work. It is allowed for the originating session instance in any project. It reads no result.
  - `council_submit` and `request_research`, like any new request, carry the current binding.
- **Provenance in two stamps.**
  - **At submission** the result records: the originating session, project, scope generation, the scope stamp, and the launch folder's identity.
  - **At completion** it records the **final computed taint** and its **handling**. That is the highest label of everything the job read until it finished, including material of a lower tier read after it was queued. It also records the completion time.
  - **The label served is the final one**, never the submission stamp where the final is higher.
- **Release.** Before a result is released, three checks run:
  1. **Same originating session.** The session id is the one in the stored key.
  2. **Current admission of the originating project.** Run `admit` again for it.
  3. **Current egress and sharing.** Apply the current egress rules to the final taint and handling. Apply the existing cross-project rule, `visible_to` with its sharing exceptions, when the session is now in another project.
- **Three distinct refusals.**
  - `scope_revoked`: the originating project is removed, missing, held or marker-broken, whether or not the session is still bound to it. A result is never served "as an old binding" after one.
  - `result_withheld`: the project is fine but the session is now in another project and `visible_to` or sharing forbids the flow. It is not a revocation, and it is not consumed. Switching back to the originating project makes the result fetchable again. The message names no project to the host (R8). The operator surfaces say which project to switch back to.
  - `scope_changed`: only for a **new request** that carries an old binding.
  A benign switch therefore never acts as a revocation, and a revocation never reads as a benign switch.

**Reconnect, per method.** "Today" is code the architect read. Every row below is read from code (`service.rs`), and test 40 holds each row to it.

| Method | Store today | Key | Read once? | Rule after this amendment |
| :-- | :-- | :-- | :-- | :-- |
| `ask_result` | memory (`asks`) | `(session, ask_id)` | yes; `peek` does not consume | a refusal never consumes |
| `help_result` | memory (`helps`) | `(host-<session>, help_id)`; the caller's session must match | no: copied, not removed | unchanged |
| `research_status`, `research_result` | memory (`research_jobs`) while running, then research records on disk | id and session | no; readable from a second daemon (tests ~9046–9077) | unchanged. Status and progress payloads carry no result text, so they are served under the originating-session check alone, and `scope_revoked` still applies. The disk path keeps working after a daemon restart, and the originating-session check applies to both stores |
| `council_status`, `council_result` | the mission log on disk | `host-<session>` and council id | no; `council_result` can wait 25 s | unchanged. The release checks run before the wait and again at release, because the scope can change during the wait. `council_status` can return a ruling, so it is a result read. When its payload carries a ruling, the three release checks apply. A status payload without a ruling is served under the originating-session check alone. |
| `request_review` | memory (`asks`) | `(session, task_id)` | yes: `wait_ask` removes it; unread finished entries are pruned after 1 h | a refusal never consumes. The 1 h prune is unchanged |

**Rules for all rows.**
- A refusal never consumes and never changes retrievability.
- No method becomes more restrictive than today for the same session id. A test dumps each method's store, key and read-once behaviour before and after.
- A method that persists results today (research records, the council mission log) still does after a resume.
- A result job's stamps follow the two-stamp rule already in the text.
- A payload that carries no result text and no ruling is a status. It is served under the originating-session check alone. One that carries either is a result and is released only after the three checks.

- **In-flight work.** Work already running under the old binding finishes under it. It is not cancelled and not re-scoped.
- Packs stay frozen per §4.5.

**Rule 4: the operator's pointer, with three equal entry points.**

The pointer is the operator's explicit word on which registered project a host session works in. There are three ways to set, show and clear it, and **each is first-class and works fully on its own**. None is required, and none is a fallback or a twin of another:

- **The app's selector** (spec 136 §3.6), in a project section under the workspace name.
- **The terminal:** `delphi workspace set <dir> [--session <id> | --all]`, `delphi workspace show`, `delphi workspace clear [--session <id> | --all]` and `delphi workspace sessions`.
- **`delphi chat`:** `/workspace`, with the same arguments as the terminal command.

All three call the same functions in one module (`workspace_pointer`, in `delphi-core`) and write the same files. A pin made in one is therefore seen at once in the other two, in `doctor`, and by the MCP server's next tool call. Every action has the same meaning whichever entry point the operator used.

*What the pointer holds, where, and when it is read.*

- It holds a `project_id`, never a path. `set` turns `<dir>` into a `project_id` at the moment of the command and refuses an unregistered folder with `not inside a registered project; run delphi project register <dir> first`. It never registers anything.
- The files live under `<workspace>/local/mcp/`: `pointer.json` (the user pointer) and `sessions/<id>.json` (a session pointer). The directory is mode 0700 and the files are mode 0600, owned by the user. They are regular files, never symlinks, and are written atomically. Each has a schema version, the `project_id` and a time.
- Each live MCP process keeps a presence file `sessions/<id>.live`: session id, host name, process id, launch folder, resolved project and source. Presence files of ended processes, and their session pointers, are swept at the next `set`, `show` or `doctor`.
- The MCP server stats both pointer files at each tool call and rereads a changed file. A switch needs no restart. A change clears the project cache and the Delphi link's working folder (`link.set_cwd`) together. Packs stay frozen per §4.5.

*Scope, shared by all three entry points.*

- The default scope is the live sessions of the workspace the entry point is attached to. With one live session, the action pins that session. With none, it writes the user pointer, which applies to future sessions. With several, the entry point asks the operator to choose: the app shows a picker; the terminal and `delphi chat` print the live sessions and ask for `--session <id>` or `--all`.
- `--all` writes the user pointer, which applies to every session that has no session pointer of its own. A session pointer always beats the user pointer, so `--all` never moves a session the operator pinned alone. Two sessions on two projects are the normal case.
- **Revision epoch.** `<workspace>/local/mcp/revision` holds `(epoch, n)`. `n` rises under the lock at every write. A clear keeps a tombstone. Revisions and Undo tokens are compared **for equality only**, never by order. If the counter file is lost or corrupt, recovery starts a **fresh random 128-bit epoch** (wall time is not a guarantee), and **every outstanding Undo token is invalid**. The app then says "that change can no longer be undone". A sweep never changes the epoch.
- **Picker commits** (app) and the terminal's `--session <id>` carry the **session instance** they displayed: session id, process id and start time from the presence file. The commit is refused `session_changed` if that session ended or was replaced, and the entry point then re-lists.
- **Undo** carries the revision it would revert. The check and the revert are **one operation under the same lock** (compare-and-swap). If the revision has moved, it does nothing and says so. The revert itself takes a new revision.
- **One audit record per set, clear or refusal**, written once by the shared module. It carries: time, **outcome** (`set`, `cleared`, `undone` or `refused:<reason code>`), scope (`session` or `user`), `project_id` (the one requested, never a path), session id, entry point, **revision** (the new one, or the one observed on a refusal), and, for the app, the **key name** and the id of its `app.request` record. That one record is also the daemon's `app.request` record, so no fact is written twice. A refusal made before the module can write (an agent-seat refusal with no write access) is not logged, and test 12 says so.

*The app's selector.*

- When a workspace is attached, a section under its name lists that workspace's registered projects and its live sessions: host name, resolved project and source.
- Clicking a project pins it. With **one** live session, the click pins it and shows `Pinned for <host>` with an Undo, with no prompt. With **none**, it writes the user pointer and says so. With **several**, the app opens a **picker**: the sessions (host, project, source) plus `All sessions`. The operator ticks one or more and confirms. There is no terminal refusal and no extra prompt in the one-session case.
- A `Unpin` button on each pinned session and on the user pointer clears it at once. After a clear, the entry point says which source now applies (for example `Now: user pointer, Project X`).
- If the app holds no `pin` grant, the project section is read-only (the `pin` grant, below). The rest of the selector works.
- A folder that is not registered is not offered. A hint line shows `delphi project register <dir>` with a copy button. The app registers nothing.
- The workspace list, its states, sort, keyboard rules and reduced-motion rule (136 §3.6) are unchanged. If the project section cannot load (an older daemon with no `app.projects`), it shows one line and hides itself, and the rest of the selector works. A key without the `pin` grant does **not** hide the section. It shows the read-only section and the Allow remedy of Rule 4.

*How the daemon tells an app click from an agent call.* This reuses specs 120, 136 and 138a, with nothing new:

- The daemon authenticates a **key**, not a click. The app acts through its paired key on the app socket, only through methods listed under a grant (138a §2.1). Grants are re-read on every call, a revoke applies at the next call, and every call writes an `app.request` record (key name, method, ids, outcome, no text).
- This amendment adds the grant **`pin`** (`app.pin_set`, `app.pin_clear`), the read method `app.projects` under `read`, and `app.pin_remove`, which any key holding `pin` may call. The consent action that **gives** `pin` is `app.consent_begin` and `app.consent_commit` of spec 120's proposed amendment (PR #1270). They sit outside the grant table and `request` still cannot approve anything. All three pin calls take a `project_id` the registry holds and admit it only through Rule 2.
- An agent with only Delphi's tools cannot reach an `app.*` acting method, pair a key or grant itself anything (138a §5; 136 §3.5 item 4). No MCP tool, prompt or resource writes or clears a pointer.
- **A pointer is not proof of operator intent.** It records that something running as the operator, holding a key or writing the file, asked for it. The same-user limitation of 136 §3.5 item 4, 137 §2 and 138a §5 is kept, and the amendment does not remove it.
- **The `pin` grant: given in-app, on every profile (operator decision D2).**
  - **Default at pairing.** A key paired by `delphi app` gets `pin`, with `read` and `request`, on **every** profile. This is an **exception to 138a OD-1, for `pin` only**. `answer` and `control` keep OD-1's verified-profile rule unchanged.
  - **Code pairing stays read-only.** A key paired by code (120 §13.1) holds `read` only. It reaches `pin` through the in-app Allow or the terminal grant below. A key is never upgraded silently, and no re-pair is ever forced.
  - **In-app remedy for a key without `pin`: a consent action, not a request** (spec 120's proposed amendment, PR #1270).
    - **Offered** when the key has a registered consent credential (a key paired by `delphi app` or approved by code after this change). Also offered when the home's second factor is enrolled and the operator types the code.
    - **How it works.** The app asks in its own dialog and signs a daemon challenge with the key's consent credential. The daemon verifies it and gives `pin`. No terminal step is needed.
    - **Not offered** for an older key with neither. The section then shows `delphi app grant <name> pin` with a copy button (D4). The terminal and `delphi chat` still switch at once.
    - **No silent upgrade, no forced re-pair.**
  - **In-app `Remove pin`.** It calls `app.pin_remove` (any key holding `pin`; it needs no consent, because it only reduces authority). It removes **this app key's authority to switch**. It does **not** remove existing pointers (they stay until `Unpin`), and it does **not** stop direct file writes to `<workspace>/local/mcp/` on a profile that is not verified. The dialog says so in one line. It bumps the key's `pin_epoch` (spec 120's proposed amendment, PR #1270).
  - **Terminal grant, equal and never required.** `delphi app grant <name> pin` and `delphi app grant <name> --remove pin` do the same on any profile. `delphi app revoke <name>` removes the key and closes its open connections at once. `delphi app list` shows `pin`.
  - **Disclosure on unprotected profiles.** On a profile that is unsupported, disabled or unverified, `delphi doctor` shows one standing line while `pin` is held (`pin held on an unverified carrier profile: see §17`). The grant output and the in-app dialog state the same exposure once. Neither adds a prompt.
  - **One read-only field.** `app.hello` gains `carrier_profile` (`verified`, `unverified`, `off` or `unsupported`), so the app and `doctor` can show the profile state. Nothing probes at pairing time.
  - The terminal and `delphi chat` entry points never depend on `pin`.

*The terminal and `delphi chat`.*

- They write the pointer files directly, with no daemon running and no key. They sit outside app-grant revocation, and the amendment says so: the audit line, not a grant, is what records them (below).
- They need no TTY and no literal `connect`. They refuse in the model-reachable cases only: from the MCP surface, from the daemon, and inside an agent seat. For the seat test they reuse **only** the predicate `xenia_terminal::inside_an_agent_seat()`. They do **not** reuse `connect_run::may_run_here`, which requires the literal argument `connect` and a terminal on both stdin and stdout, so a script outside an agent seat succeeds.
- **The pointer directory is protected from unattended seats where the profile is verified.** `<workspace>/local/mcp/` is not writable by an unattended seat inside Delphi's carrier sandbox. On an unverified, disabled or unsupported profile **it is not protected**. Test 25 states both outcomes, and §17 states the limit.
- `delphi chat` needs no driver seat for `/workspace`.

*Tamper, taint and the bound.*

- The pointer is data, looked up only in the registry. The server reads a pointer only if it is a regular file (not a symlink), owned by the current user, not writable by group or others, and valid for the schema. Otherwise it ignores it, writes one diagnostic naming the file, and goes to the next source.
- A pointer whose project was removed, or whose root is missing, is **stale**: it is shown as stale everywhere, the server falls through to the next source, and the pointer is kept until the operator clears it.
- **The bound:** a forged or stale pointer can select only a project that Rule 2's check admits for a host session. It cannot register, scaffold, raise trust, widen a label or reach outside the registry. It cannot change what an already-bound mission was stamped with (Rule 3a).
- The file records the **actual entry point** (`app`, `terminal` or `chat`), the revision and the time. Nothing in any surface says "pinned by you" as a statement of fact about who acted.

**Rule 5: say which source resolved the project, from one record.**

- One function builds a **resolution record** for each session: the winning source (`session-pointer`, `user-pointer`, `flag`, `env`, `launch-folder`, `roots`, `home`), each higher source that did not win with a **reason code** (`skipped`, `stale`, `unregistered`, `not_admitted`, `launch_held`, `launch_changed`, `held`, `ambiguous`), the pointer's entry point and revision where one applies, and the binding generation.
  - `session_in_use` (a second live connection claims a session id, Rule 2a) and `session_instance_mismatch` (a call without the instance token). Both are refusals of the connection and not of a project. Each returns R8 text that names no project and no path.
- Every surface renders that record: `delphi workspace show`, `delphi doctor` (one line per live session: `mcp project: <name> (source: <source>; shadowed: <list or none>)`, and `none running` with no session), `session_brief`, and the app's badge and project section. The criteria below require the **same record** on every surface, not the same wording. Each surface may phrase it for its reader, and a fixture holds the app's mapping from reason code to text equal to the CLI's.
- **R8 applies on the host-facing surface.** `session_brief` shows source and reason codes and no project name when the project is private or foreign, and never a path. The operator surfaces show names.
- The app's source line is **labelled by the actual source**: `Pinned from the app`, `Pinned from the terminal`, `Pinned from delphi chat`, `Detected from the host`, `Set in the host's configuration`, `Detected from where the host started`. A stale or shadowed source adds one line with the fix, for example `Your pin is stale; using detection`.

**Decisions taken by the operator, 2026-12-16.** The operator said: "choose the lower friction / higher capability options for any outstanding choices". Applied here, this settles:

- **D1: the launch folder comes before roots.** The operator chose the lower-friction option. This changes 064 §5 item 3's order only. Nesting is unchanged.
- **D2: the app can grant `pin` in-app, with no terminal step, on every profile.** The operator chose the higher-capability option. Pairing by `delphi app` gives `pin`. The in-app Allow is enabled for a key that has a registered consent credential, or for any key when the home's second factor is verified (spec 120's proposed amendment (PR #1270), item 3b, which enrolls the credential). Only a legacy key with neither, on a home with no second factor, needs the one terminal grant `delphi app grant <name> pin`. The terminal grant is an equal alternative everywhere. No key is upgraded silently, and none is forced to re-pair. Code pairing itself stays read-only. The terminal grant and revoke are an equal alternative, and they are never required, with one exception: a legacy key with neither a consent credential nor a verified home second factor reaches `pin` only through `delphi app grant <name> pin` (D4). Revoking is always possible at the terminal and in the app. The exposure that continues on unverified profiles is disclosed in §17, not only "until 137 S3 merges". Its Allow is now the consent action of spec 120's proposed amendment (PR #1270). A key paired before this change gets the Allow only through D4.
- **D4: the Allow for a key paired before this change, with no second factor.** Option (i), applied under the operator's standing words of 2026-12-16 ("choose the lower friction / higher capability options for any outstanding choices"): A key paired before this change has no consent credential. If the home's second factor is enrolled, the app offers the Allow after enrolling the credential in the same dialog. If it is not, the app shows `delphi app grant <name> pin` with a copy button. Options (ii), a forced re-pair, and (iii), an unverified first enrollment, are not taken.
- **D3: a held launch folder cannot be lifted by a pin or a root** (Rule 2, admission clause 1). This is not one of the operator's choices. It stays as drafted, and it affects only folders that are already held and read-only today.

D1, D2 and D4 rest on the operator's own words of 2026-12-16. No `approved_by` is written. The amendment still takes effect only on the operator's approval of the spec text.

**Decisions taken by the `architect` (v3.5), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

4. **Session liveness by a kernel `flock`, not a lease timer.** It needs no heartbeat traffic, and takeover is instant when the owner exits.
5. **One home-wide session record file**, not per-daemon memory.
6. **The session opens lazily.**

**Decisions taken by the `architect` (v3.6), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

4. **The session lock and the record are separate.** The lock file is a stable inode, and the record is replaced atomically.

**Decisions taken by the `architect` (v3.7), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

3. A stalled probe refuses and never starts a window.
4. An expired lock-holder blocks rather than being killed.

**Decisions taken by the `architect` (v3.7 leftovers), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

3. `ping` is the probe, and a second call decides liveness.

**Decisions taken by the `architect` (v3.8), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

4. The commit publishes once from a stored base. The probe uses snapshot, probe outside the lock, then a recheck. A moved record is evaluated once more, then refused.

**Decision taken by the `architect` (v3.11), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

6. The owner connection is session-long, with a background reconnect every 5 s and an `attach_seq`.

**Decision taken by the `architect` (v3.12), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

4. `OwnerLink` sits beside `HostLink`.

**Decision taken by the `architect` (v3.13), under the operator's standing words of 2026-12-16:** "choose the lower friction / higher capability options for any outstanding choices". No `approved_by` is written.

4. `owner_socket` is atomic with the attachment, and the probe uses the snapshot's socket.

**Per host (the plugin `.mcp.json` change).**

| Host | Change |
| :-- | :-- |
| Copilot CLI plugin | Keep `{"command":"${HOME}/.local/bin/delphi","args":["mcp"]}`. Rely on roots and on the pointer. If a probe shows Copilot offers no `roots`, add `"env":{"DELPHI_PROJECT_DIR":"${PWD}"}` **only if** the Copilot CLI documentation shows it substitutes `${PWD}` (or an equivalent) at launch. Record the probe in 148 §4. |
| Claude Code | No change. It starts the server in the project folder and offers roots. |
| Codex, Gemini CLI, Antigravity | No change. The pointer works as for every host. Add `--cwd` or the env variable only where a probe shows a launch from the wrong folder. |
| Any host without roots or env substitution | The pointer is the fix, from the app, the terminal or `delphi chat`. |

`delphi mcp --print-config` and the `delphi connect` plan show the final argv, environment and folder source. They keep fixed argv templates and write no user-specific folder into a global file. `DELPHI_PROJECT_DIR` is read at server start only and is never written into a plan.

**Implementation notes.**

- Add `Server::resolve_project_dir(pointers, flag, env, roots, cwd)` as a pure function that returns the registered project, the source and the list of shadowed sources with reasons. `apply_resolution(...)` calls `with_cwd`, which stays the only way to set the folder.
- `Server::new` stops reading `current_dir()` itself. `run` passes the flag, the env and `current_dir` as the last source.
- `serve` is a synchronous stdio loop. A server-initiated `roots/list` needs a server-chosen request id, and the loop must match the answer by id without losing queued client messages.

**Tests.**

1. Precedence, table-driven over the seven sources, each with its own admitted project, **and** the case where the launch folder is in a registered project while the client's roots name another. The launch binding must win and no `roots/list` request may be sent.
2. A root inside a registered project resolves it from a plugin-folder cwd (the reported bug).
3. A root is consulted only when the launch folder gives no project; an invalid supplied root gives the home layer and never falls back to another folder (064 §5 item 3).
4. No source registers, marks, scaffolds, or changes trust or labels. Diff the registry and the folders before and after, for `--cwd`, env, roots and `set` from each entry point. It also covers a registered but **not admitted** project (held, or refused by `admit` (held, marker problem, unregistered, same-root duplicate, ambiguous). A private project is not refused): refused for every source, including pointers, with a diagnostic that names no project.
5. Hostile roots (`http://`, relative, `..`, a symlink out of a project, an oversized URI) fall back and never panic.
6. A client without `roots`, one that errors, and one silent for more than 2 seconds: `initialize` and `tools/list` are unaffected, and all existing `with_cwd` tests pass unchanged. A launch in a registered project sends no `roots/list` and has no added delay (measured against the same launch with the client lacking roots).
7. `roots/list_changed` re-resolves.
8. A named source refused by `admit` gives the **home layer only**, with a diagnostic naming the source and no project. A stale pointer falls through and is shown stale.
9. A pointer set in another process changes the next tool call's project with no restart. Clearing it returns to detection.
10. Two live sessions, one pinned alone, then `set --all`: the pinned one does not move. A scope-less `set` with two live sessions asks the operator to choose. A picker or `--session` commit is refused `session_changed` when the session ended or was replaced.
11. Pointer tamper: a symlink, a wrong owner, a group- or world-writable file, bad JSON and an unknown schema version are each ignored with one diagnostic.
12. A script outside an agent seat, with no TTY and not entered as `connect`, can `set`, `show` and `clear`. The same calls are refused inside an agent seat, from the MCP surface and from the daemon. The test calls `inside_an_agent_seat()` and not `may_run_here`. A refusal inside an agent seat with no write access to `local/mcp/` writes no record. The test asserts the refusal message and the absence of a record. A refusal the module can write (for example `launch_held` or `not_admitted`) writes exactly one record.
13. Dead sessions' presence files and session pointers are swept.
14. `doctor` and `show` print the source line, the shadowed list with reason codes and the fix. A `pin` grant on an unverified profile adds the warning line.
15. All four tools, `scaffold_status`, `request_review` and `ask_family` with a diff, and project scope, each succeed from the plugin-folder client, once through roots and once through a pointer.
16. A manual check on a real Copilot CLI, recorded in 148 §4. Not yet run.
17. The same pin through the app, the terminal and `delphi chat` gives pointer files and audit records that are equal **semantically** (same `project_id`, scope and revision; the entry point and the time differ), compared with a fixed clock or by field, not by bytes.
18. (daemon) `app.pin_set` and `app.pin_clear` are listed only under `pin`, and `app.projects` only under `read`. A key without `pin` is refused. A key with `pin` cannot reach `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, pairing or any grant method. Grants are re-read on each call, a revoke applies at the next call, and each call writes `app.request`. The consent methods are listed under no grant, give only `pin`, and refuse every other grant name.
19. (daemon) An agent with only Delphi's tools (a `Host` or `Narrator` scope) cannot call `app.pin_set`, `app.pin_clear` or `app.projects`. An agent with only Delphi's tools cannot call `app.consent_begin` or `app.consent_commit`.
20. (app) One session pins with an Undo. None writes the user pointer. Several open the picker. `Unpin` clears and shows `Now: user pointer`. A stale Undo does nothing. A key without `pin` shows the read-only section.
21. (app) The badge shows the six actual-source labels and the stale case, equal to the CLI's by reason code (fixture). The existing workspace list, its sort, states, keyboard behaviour and reduced-motion behaviour are unchanged: spec 136's tests pass, and a daemon without `app.projects` leaves the selector working with one line. A key without `pin` shows the read-only section. The badge and source line render the resolution record, and no text anywhere says the operator pinned it.
22. Concurrent writes of one scope from two entry points leave a valid file, never a torn one.
23. (binding) After a switch from A to B, a request carrying A's binding gets `scope_changed`; a resource URI from A does not resolve against B; the old mission's stamp and taint are unchanged and no re-stamp happens; a new mission is stamped B; the session's label high-water mark is kept; an async result submitted under A is not served under B's binding. It is read only through the old-result path (tests 30 and 35).
24. (R8) No host-facing diagnostic, brief line or error names a private or foreign project or a path, for each source.
25. (sandbox, both outcomes)
    - **On a verified profile**, an unattended seat is refused on three paths: `connect()` to the app socket, a read of `key.json`, and a direct write of `local/mcp/` (pointer files and counter).
    - **On an unverified, off or unsupported profile**, the test asserts that the exposure is *disclosed*: `app.hello` reports the state, the `doctor` line shows while `pin` is held, and the in-app dialog and the grant output carry the disclosure text. Denial is asserted only where the profile is verified.
    - Both outcomes are tested through the socket and through the file directly. The verified-profile case is pending until 137 S3 merges.
26. (admission) A table over `held`, `unregistered`, `marker_problem`, same-root duplicate, `default`, and `launch_held`, `launch_changed` and `ambiguous` roots. A private project is selectable and is not in the refusal table, for every source. The in-process `admit` and the daemon's give equal results.
27. **(held launch)** The launch folder is held and the candidate is a healthy project. A pin, a flag, an env value and a root are each refused `launch_held`. The session stays held and read-only.
28. (nested) A folder inside an inner registered project, reached by each source, resolves the inner project exactly as `search_kb` does today. Roots naming two different projects give `ambiguous` and the home layer. A same-root duplicate gives the existing diagnostic.
29. (no daemon) With no daemon, a pinned project's read tools serve it. A held or refused candidate is refused with R8 text. When the daemon starts, its first call re-runs `admit` and a mismatch gives `scope_changed`.
30. (old result, benign) After A→B with A admitted, the same session fetches A's result through the old-result path. The result is served under its final computed taint only if current admission and egress allow the flow. Otherwise it gets `result_withheld`, is not consumed, and becomes fetchable again after a switch back to A. Another session is refused. The label high-water mark rises.
31. (old result, revocation) With A removed, unregistered or held, an A result fetch gives `scope_revoked`, both while bound to A and after a fall to the home layer. It never gives `scope_changed` and never serves a result.
32. (record) One record is written per set, clear, undo and refusal, with outcome, revision and, for the app, the key name and `app.request` id. Two entry points give **semantically equal** records (a fixed clock or a field comparison). Concurrent Undo and set leave exactly one winner. Revisions are never reused after a clear and re-create, a sweep, or a counter loss.
33. (pairing and consent) Run on both profile states:
    - `delphi app` pairing gives `pin`.
    - Code pairing stays `read`.
    - A pre-change key is not upgraded or forced to re-pair.
    - **Raw calls fail:** a `request` key and a code-paired `read` key each call `app.consent_commit` without a valid signature and get `consent_invalid`. Neither is exempted from the check.
    - `app.pin_remove`, `app.pin_set` and `app.pin_clear` from a `read`-only key (code-paired or not) each get `grant_missing`. A key with `pin` succeeds. This holds through the socket and, for the pointer files, is the profile-dependent case of test 25.
    - **A real Allow works** for both key classes when a credential is enrolled. It gives `pin` only, writes `app.consent` and `app.granted`, and no other grant is gained.
    - **Replay and pending Allow:**
      - A replayed challenge, an expired one, one for another key, home or daemon boot, and one signed under an older `pin_epoch` all fail.
      - After `--remove pin`, `delphi app revoke` or `app.pin_remove`, a pending Allow cannot restore the grant.
    - The terminal grant and revoke give the same results.
34. (admission) A native launch inside a private project works. A pin from elsewhere to a private project selects it. A root in a private project selects it. A held launch folder refuses a healthy pin, flag, env and root, **with the daemon's `current_dir()` elsewhere and with `link.set_cwd` switched.** A changed `launch_cwd` is refused `launch_changed`.
35. (results) A job that reads lower-tier material after it was queued is served under the final taint, not the submission stamp. The three refusals are each distinct. A result is not consumed by `result_withheld`. Reconnect with the same session id keeps each method's retrievability from the "today" table.
36. (epoch) After the counter file is lost with the highest revision swept, the epoch is fresh and every old Undo token fails. Equality is the only comparison.
37. (Remove pin) It requires `pin`: a key without it gets `grant_missing`. It removes the key's authority only. Pointers stay, and the direct-file write on an unverified profile still works.
38. (session instance) A second host connection that claims a live session id gets `session_in_use` and cannot read the first's results. After the first ends, a resume with the same launch folder inherits its disk-backed results. A resume with a different launch folder is refused. A call without a token for a live session gets `session_instance_mismatch`.
39. (write path) After A→B, `research_feed` for an A job gets `scope_changed` and the job is untouched. `cancel_job` from the originating session still works. Neither goes through `result_fetch`.
40. (reconnect table) Dump each row's store, key and read-once behaviour from `main` and compare it with this table. The `council_result` wait rechecks admission at release. A research result stays readable from a second daemon of the same home, and ownership is checked there too.
41. (D4) A key with a credential, and a key with a verified second factor, get the in-app Allow. A legacy key with neither gets only the terminal text.
42. (cross-daemon) The cases below, each its own check.
    - Daemon A restarts while its MCP process stays alive: B accepts the existing token, and a competing open at B is refused `session_in_use`.
    - Two simultaneous opens: exactly one proceeds to commit, and the other gets `session_in_use`.
    - An opener that took the nonce but never locked cannot commit. A `session_commit` with the right nonce while the lock is not held is refused.
    - A reconnect after the owner exits succeeds with the same folder and uid and fails with another.
    - The owner daemon restarts while its MCP process is alive. The connection drops and the grace window starts. The MCP process reattaches with its token within 5 s. `attach_seq` rises and the session **continues**. A competing open during the window is refused.
    - The owner daemon restarts and the MCP process is gone. No reattachment arrives, and the session **ends** after the grace window. A successor can then begin.
    - The token's record survives a record replacement and the lock inode never changes.
    - A normal opener against a live fallback owner.
    - A normal opener against a fallback owner whose probe stalls. The result is `session_in_use`, with no window started.
    - A confirmed loss, then the grace period, then a successor, with the generation incremented.
    - An expired opener tries to Commit after a successor's Begin. It is refused.
    - A successor Commits with a matching `.hold` and succeeds.
    - A Commit from a peer other than the one that began is refused.
    - A `.hold` written by a different generation is refused.
    - A normal open, with no record and then with an existing one, succeeds. A superseded opener is refused, because another successor published first and moved the generation.
    - Two daemons probe the same session at once, and one window starts. The owner changes during a probe: the stale result is discarded, and the successor is not published on it.
    - An idle gap between RPCs, longer than the grace window, keeps the session held. No successor can begin.
    - A reattach while a probe is outstanding: the probe result is discarded, and no successor publishes.
    - A reattach after a successor has published is refused with `session_instance_mismatch`.
    - Daemon A goes away. The owner reattaches to daemon B. A third daemon C starts a takeover. C's snapshot has B's socket, the probe of B answers live, and the takeover is refused.
    - A probe against A's old socket was already outstanding when the reattach happened. Its result (a refused connection) is discarded by the recheck at step 3.
43. (restart) After both daemons restart, the record, launch folder and chain are recovered and a reconnect resumes.
44. (lazy open) With no daemon, `initialize` and `tools/list` return within their deadlines, and a project-bound read works. After a daemon starts, the next daemon-bound call opens the session, and the launch folder equals the one captured at process start even after a `chdir`.

**Acceptance criteria.**

- AC-1: Launched from the plugin folder, `scaffold_status`, `request_review`, `ask_family` with a diff and project scope all succeed, through roots and, separately, through a pointer (test 15).
- AC-2: The operator switches projects with one app click, one terminal command, or one `delphi chat` command. Each works alone, with no restart, and the next tool call uses the new project.
- AC-3: Two concurrent host sessions can sit on two projects, and one `set --all` never moves a session pinned on its own.
- AC-4: No source and no entry point registers or scaffolds a project, or raises trust or labels. No MCP tool writes a pointer.
- AC-5: one resolution record (source, shadowed sources with reason codes, entry point, revision, generation) is rendered by every surface, within R8 on the host-facing one. Parity means the same record, not the same wording.
- AC-6: A launch whose folder is in a registered project resolves as today, sends no `roots/list` and waits for nothing. Only a project-needing call with no launch project can wait, for at most 2 seconds, and it fails today.
- AC-7: The 148 §4 probe records whether Copilot offers roots and substitutes `${PWD}`. This stays open until a real run.
- AC-8: The app's workspace list, states, keyboard and reduced-motion behaviour are unchanged (spec 136's tests pass). If the project section cannot load, the rest of the selector works.
- AC-9: The terminal and `delphi chat` commands work with no TTY and no daemon outside an agent seat (test 12), and refuse only in the model-reachable cases.
- AC-10: A pin made through any one entry point is seen by the other two and by `doctor`.
- AC-11: every source passes `admit`. A registered project that is not admitted is refused for every source, and a held launch folder is never lifted by a pin or a root (tests 26, 27).
- AC-12: One session never serves two projects. After a switch, a request, resource URI or async result of the old binding is refused or returned stamped with its own project, and the old mission is not re-stamped (test 23).
- AC-13: the selector and the terminal can each switch projects with no restart. The selector needs no terminal step for a key that has `pin`, a registered consent credential, or a verified home second factor. The one terminal grant is needed only for a legacy key with none of these. The terminal and `delphi chat` work with no app (test 12).
- AC-14: nested resolution and daemon-free reads are as today (tests 28, 29).
- AC-15: A benign switch is not a revocation. A result is served under its final taint when the flow is allowed, and otherwise gets `result_withheld`, is kept and is fetchable after a switch back. A revocation (removed, unregistered or held) gives `scope_revoked`. Neither is ever mistaken for the other (tests 30, 31 and 35).
- AC-16: the consent action cannot be exercised by a raw call or a replay (test 33).
- AC-17: the held check uses the immutable launch folder, and private projects launch and pin as today (test 34).

**Lint rule** for this amendment, its code comments, tests and docs: name a role by its id (`architect`, `builder`, `red-team`), never by a theme name. A grep for the theme names in the changed files must return nothing.

**Spec 146 §5 row.** Add one row to the parity table, numbered after the last row, in the table's own columns: feature `Say which project a host session works in: /workspace set, show, clear, sessions (062-A2 Rule 4)`; old home `none (new in 062-A2)`; new home `the app's selector, \`delphi workspace\`, and \`delphi chat\`'s \`/workspace\``; status: the table's value for a feature covered by both the app and a terminal command (the builder checks the table's vocabulary).

**Files that must change** (named from paths I saw exist; none of their contents was read).

- **Core and engine:**
  - new `crates/delphi-core/src/workspace_pointer.rs`;
  - `crates/delphi-core/src/app_keys.rs` (the `pin` grant);
  - `crates/delphi-core/src/server.rs` (route `app.pin_*` and `app.projects`);
  - `crates/delphi/tests/app_grants.toml`;
  - `crates/delphi-engine/src/app_requests.rs` (dispatch and record);
  - `crates/delphi-engine/src/mcp_host.rs` (the resolver, the `roots/list` request and the per-call reread);
  - `crates/delphi-engine/src/scope.rs` (new `admit`);
  - `crates/delphi-engine/src/service.rs` (the result fetch path);
  - `crates/delphi-engine/src/host_rpc.rs` (`launch_cwd`);
  - `crates/delphi-engine/src/service.rs` (`result_fetch` provenance);
  - `crates/delphi-core/src/app_keys.rs` (consent credential and `pin_epoch`);
  - `operator/app-keys.json` (schema).
- **CLI and `chat`:**
  - `crates/delphi/src/main.rs` (the `workspace` command and the `doctor` line);
  - `crates/delphi/src/main.rs` (`delphi app grant pin`);
  - `crates/delphi/src/chat.rs` (`/workspace`);
  - `crates/delphi/src/commands.json` if spec 146 R1 has merged, or `ui/src/commands.json` if it has not (the builder checks which).
- **App:**
  - `app/src/workspaces.ts` and `app/src/screens/Workspaces.tsx` (project section and picker);
  - `app/src/components/Chrome.tsx` and `app/src/titlebar.ts` (the badge);
  - `app/src/bridge.ts` and `app/src-tauri/src/bridge.rs` (the new calls);
  - `app/src-tauri/src/client.rs` (only if the method list lives there);
  - `app/src/theme.css` (styles);
  - the app (the consent dialog).
- **Specs:** 062 §3.3.1, §11, §12 (Q-6a, Q-7a, Q-8a, Q-9a) and §17, and the front matter's `amendments:` and the banner line; 074 §10 and 148 §3 and §4 (one cross-reference line each); 136 §3.6 (the project section); 138a §2.1 (the `pin` grant); 146 §5 (the row above).
  - `specs/138a` line 72 (the note) and line 81 (the one-sentence `pin` exception). Those are the only 138a passages changed. They merge at the operator's terminal under 094.
  - `specs/064` §5 item 3 (the launch-first order only)

### 3.3.2 Amendment 062-A4 (APPROVED): what S13a part 2 builds

**Status: approved** by the operator on 2026-12-17 (PR #1285), in their words: "approve spec 062-A4 (#1285) and merge 1285". Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) cleared it at `b737adbe` in its fourth round.

This amendment details Rule 1 source 6 of §3.3.1 (the client's MCP `roots`) for S13a part 2. It is in effect as approved above.

Before enabling a roots-derived project on any daemon-backed method, implement the Rule 2 and Rule 3a checks needed for that method. The daemon validates the session instance and recorded immutable launch folder, re-runs `admit`, and requires the result to match the request's captured binding before project data is read or work is started. A mismatch returns `scope_changed`; the daemon never substitutes another project by resolving `Caller.cwd`. A roots-derived call must not fall through to the legacy cwd-only daemon path. Local and daemon-backed work use the same per-call binding, including the folder and link selected for it. Keep non-roots launches unchanged. Test a registry change between local admission and daemon dispatch, and assert that no data is returned and no work is started in the replacement project.

**R-1. When roots are eligible.** After initialization, roots are eligible only if the client declared `capabilities.roots`, no higher-priority source won or ended resolution with a refusal, and the immutable launch folder is not held. A stale pointer falls through under §3.3.1 Rule 2; any other refused named source that ends resolution leaves the session home-only and sends no roots request.

**R-2. When the request is sent.** If R-1 holds at `notifications/initialized`, send the initial request immediately. If a later tool-call boundary first makes roots eligible, or makes them eligible again after a higher-priority source took over, use a still-current snapshot or send one request without waiting for `list_changed`. Repeated calls in the same eligibility period do not restart discovery after silence or failure; R-3 controls refresh. Start a monotonic 2 s deadline when the complete request is written. A call that needs the project may wait only until that deadline; a refresh never extends a call's existing deadline. Calls that need no project never wait. Test a launch project that stops resolving without a client notification; when pointers land, also test a shadowing pointer being cleared or going stale.

**R-3. Replies and refreshes.** Track at most one roots request per connection. A usable, unsuperseded reply accepted before a waiting call's deadline wakes that call to resolve against the reply under R-7. The call still falls back at its original deadline if resolution has not completed. A deadline expires the wait, not the id: a still-current reply accepted after a call's deadline can supply roots only to calls whose resolution begins after its acceptance. It never changes a binding already captured.

On `notifications/roots/list_changed`, invalidate the prior snapshot for new calls. If no request is tracked, send a refresh immediately if R-1 holds. If a tracked request's deadline has expired, retire its id and do the same. Otherwise mark the request superseded, coalesce changes, and send one refresh on the first of a matching terminal response or expiry of the original request's deadline, after rechecking R-1. A superseded response can release the slot but its payload is never applied. Recheck source precedence and admission before publishing a binding.

Test that an on-time usable reply serves a call already waiting, and that `list_changed` after a successful response and id retirement sends a fresh request without waiting for another tool call.

**R-4. No usable answer.** At the deadline, release each waiting call with no usable roots and the existing reason `skipped` if roots were needed. An error or malformed response identifiable as the current reply ends the wait early with the same result. An oversized frame that cannot be matched safely is discarded without guessing its id; the existing deadline still applies. Ambiguity retains `ambiguous`. Test silence followed by a change notification, a prompt reply to a superseded request, a reply to a retired id, and an unsuperseded late reply.

**R-5. Ids and the read loop.** Use connection-local server request ids of the form `"delphi-roots-<n>"`, never reused on that connection. Only a JSON-RPC response with the exact tracked id can complete the request. Retire that id on terminal completion. Requests, notifications, duplicate replies and replies to retired ids do not advance discovery. For an unmatched response, log only a fixed message; do not print the id or payload. Preserve 104 §4 worker limits, cancellation and completion-order replies. Neither the roots wait nor filesystem admission runs on the reader or occupies a tool worker before dispatch. Cancellation removes a waiting call without a reply; it does not cancel discovery for other calls. Test a roots-waiting call followed by `tools/list`, a home-only call and cancellation.

**R-6. Limits and root inputs.** Enforce the existing 64 KiB stdio frame cap before JSON decoding and treat a reply with more than 256 roots as unusable. Refuse an individual URI over 4,096 bytes. Accept only local `file` URIs with empty or `localhost` authority, no userinfo, port, query or fragment, and a single strict conversion to an absolute local filesystem path. Reject malformed or ambiguous encodings. Do not fetch, resolve a network authority, or use the root `name` as a path or scope hint. Only the host's session-folder list on the MCP control channel supplies roots; tool arguments, resource content and model-provided text cannot supply them. Apply Rule 2 admission to each candidate. Multiple roots for the same project are not ambiguous; multiple distinct admitted projects are.

**R-7. Switching on `list_changed`.** Until S13a part 5 lands, roots may establish the first project in the session or restore that same project from home; they may not select another project even through an intervening home-only state. Record the first project for the life of the session; timeout, ambiguity, removal and revocation do not clear it. At a tool-call boundary, serialize the check that the source decision and roots snapshot are still current, the first-project latch check or write, and publication and capture of the Rule 3a binding. A resolution computed from a superseded snapshot cannot publish; resolve again from current state without extending the call's roots deadline. Change the scope generation as Rule 3a requires, including on a fall to home. Do not reuse the previous project's folder or daemon link for a home-only call. This does not override higher-priority sources or change an in-flight call's binding. Test concurrent publication from old and new snapshots, A→home→B (remains home), A→home→A (restores A if admitted), and revocation while bound to A. Defer only the positive A→B switch test to part 5.

**R-8. The `session_brief` line.** Render `project source: <source> (shadowed: <source> <code>, …)` using only the fixed source labels and reason codes from the captured resolution record. Roots-related diagnostics, errors and stderr use fixed text and codes only; never echo a URI, root name, filesystem path, project identifier or name, response id, or parser or filesystem error text. Keep generation and pointer fields deferred. Test with sentinel strings in root names, URIs and invalid replies, and assert none appears on stdout or stderr.

**R-9. Copilot `.mcp.json`: no change in part 2.** No documentation shows `${PWD}` substitution. A literal `${PWD}` would be a refused named source, which blocks both the launch folder and roots: a capability loss. If the live check (test 16) shows that Copilot sends no roots, the pointer is the fix, per the host table.

**Part 2 tests:** 1 (roots part), 2, 3, 5, 6, 15 (roots part) and 28 (roots part). Only the positive A→B switch part of test 7 moves to part 5 (R-7). Test 16 stays manual.

**Simpler alternative considered:** drop the 2 s wait and always serve the home layer until roots answer. Rejected: the first call would fail where it could succeed.

### 3.3.3 Amendment 062-A5 (approved 2026-12-21): host configs pass the project folder, and `delphi mcp --check` reports the resolution

**Status: approved, at `803679ce6`.** `approved_by: operator (2026-12-21)  # on the operator's words, "yes approve both with the council waiver, merge when green"`, answering the orchestrator's question whether to approve 062-A5 at 803679ce6 with the Council waiver and OD-A5-1 to 3 as proposed, and merge PR #1397 once CI is green. Recorded by the orchestrator session that holds the operator's turn. Reviewed by a cross-family `red-team` read (three rounds, accept); no Council (waived). OD-A5-1 to 3 are decided as their recommendations. Drafted by the `architect` from a code reading of `main` at `d63344687` and the H0.5 report (`dev/host-probe/001-h0.5/README.md`), read as data.

**What is true on `main` today.**
1. `delphi mcp` resolves `--cwd`, then `DELPHI_PROJECT_DIR` (the flag wins), then the launch folder. Every source passes `scope::admit`, and a refused named source does not fall through (`crates/delphi-engine/src/mcp_detect.rs:59-72`; the flag is read at `crates/delphi/src/main.rs:1322`, where a `--cwd` with no value is invalid, never absent). A launch folder that cannot be read falls back to `$PWD`, then `$CLAUDE_PROJECT_DIR` (`crates/delphi/src/home.rs:561-572`). This amendment keeps that order exactly (§3.3.1 Rule 1).
2. No configuration Delphi writes passes a folder. `config_snippet_with`, the plugin `.mcp.json` and agy's `mcp_config.json` all start `delphi mcp` with no other argument (`crates/delphi-engine/src/mcp_hosts.rs`). agy's file already runs through `/bin/sh -c` (`specs/147` §2.4).
3. `delphi mcp --check <host>` exists (`specs/071` E2, `specs/105` A7). It reports the plugin's state, the hooks file, the session-hooks switch and the status line, and exits non-zero unless the plugin is `configured`. It says nothing about the project.
4. The plugin configurations are per user, not per project, and §3.3.1 writes no user-specific folder into a global file. §3.3.2 R-9: an unexpanded variable is a refused named source that blocks the launch folder and roots.

**Host facts (H0.5 only; anything else is marked not verified).**

| Host | What H0.5 shows | What it does not |
| :-- | :-- | :-- |
| Claude Code | the MCP server is a direct child of the `claude` process (5.1) | the server's working folder, its environment, and whether `.mcp.json` substitutes a variable: **not verified** |
| Copilot CLI | hooks and the server share one `copilot` parent (2.5, 5.1); hook input carries `cwd` (2.1); the hook environment carries `COPILOT_PROJECT_DIR` and `CLAUDE_PROJECT_DIR`, and `COPILOT_AGENT_SESSION_ID` is inherited from an outer session (11.7) | whether the server's environment carries `COPILOT_PROJECT_DIR`, and whether a nested session inherits an outer value: **not verified** |
| agy | a hook runs with `$PWD` set to its `hooks.json` folder, and the workspace is only on stdin (`cwd`, `workspacePaths`; finding 2) | the server's launch folder and environment: **not verified**. No variable naming the workspace is known. That `mcp_config.json` has no `cwd` key comes from 001 §6H.10, not from H0.5: **not verified** here |

**Rule 1. One wrapper, failing open.** Where a host's row in the table of Rule 2 is `verified`, the configuration Delphi writes for it starts the server through `/bin/sh -c`. The wrapper passes `--cwd "$V"` only when the host variable `V` is set to an absolute path, and otherwise runs `delphi mcp` exactly as today:
`/bin/sh -c 'case "$V" in /*) exec "$1" mcp --cwd "$V" ;; *) exec "$1" mcp ;; esac' sh <delphi>`
- The shell expands the variable at launch, so the configuration needs no host substitution and holds no folder. An unset, empty or relative value passes nothing, so it can never become a refused named source (§3.3.2 R-9).
- `<delphi>` is the existing command (`PLUGIN_COMMAND`, `absolute_command`, or agy's `cd && pwd` form).
- One pure function, `mcp_hosts::project_arg(host) -> Option<&'static str>`, names the variable. Every writer (`--print-config`, `plugin export`, `delphi connect`, the shipped `ecosystem/` files) uses it, and `None` keeps today's text.
- **The script is a constant.** The configuration text holds the script exactly as above. It never holds `${V}`, `$V` outside the script, or any other form the host itself substitutes before the shell parses it, so a value is only ever data to the shell, never script text. `<delphi>` (`PLUGIN_COMMAND`, `absolute_command`, or agy's resolved form) is passed to the shell as a separate argument (`$1`), never written into the script, so the script text is one constant for every writer and every install.
- A host with no wrapper (Windows) keeps today's configuration.
- **Fallback is today's behavior.** When the wrapper passes nothing, `DELPHI_PROJECT_DIR` (if the host's environment carries one) and the launch folder are read exactly as today (§3.3.1 Rule 1). This amendment adds no new input on fallback.

**Rule 2. A host is enabled only on a recorded probe.**

| Host | Variable | Status |
| :-- | :-- | :-- |
| Claude Code | `CLAUDE_PROJECT_DIR` | not verified: today's configuration |
| Copilot CLI | `COPILOT_PROJECT_DIR` | not verified: today's configuration |
| agy | none known | no mechanism: roots and the pointer (§3.3.1) |

A row turns `verified` only when a probe under `dev/host-probe/062-a5/` shows, on that host and version, with redacted fixtures:
- (a) the variable is in the MCP server's own environment;
- (b) it names the session's workspace when the host starts in a subfolder and when it starts in the plugin folder's case (§3.3.1 Problem);
- (c) a host session started inside another one does not inherit the outer session's value (H0.5 11.7 shows that inheritance for a session id);
- (d) for every writer of that host's configuration (`--print-config`, `plugin export`, `delphi connect`, the shipped `ecosystem/` files), the script as the host delivers it (byte-equal to the constant) and the server's final argv, recorded by a stub binary at a `<delphi>` path that holds a space and a quote, with `V` set to a value that holds a space, a quote, `$(…)` and `;`. The argv is exactly `mcp --cwd <the value>` and nothing else runs.

The plugin artifact is shared across hosts, so the wrapper is written only into a host-specific configuration whose row is `verified`. A shared file keeps today's text until every host that reads it is verified.

A probe that fails (c) leaves the row unverified: a stale `--cwd` outranks a correct launch folder (§3.3.1 Rule 1, source 3 over 5).

**Rule 3. `delphi mcp --check [<host>]` reports the resolution, as a diagnostic only.** It adds a `project:` block after the existing lines:
- **Server.** It calls `mcp_detect::detect` with this terminal's folder as the launch folder, and with the `--cwd` and `DELPHI_PROJECT_DIR` given to `--check`. There is no second resolver. It prints:
  - the source that wins, by its fixed label (`flag`, `env`, `launch-folder`);
  - the admission (`project` or `home` with its reason code);
  - each shadowed source with its code.
- **Not knowable here.** Roots: `decided by the host at start; not checked here`. Pointers: `not built` until S13b, and after S13b the user pointer only, since a session pointer needs a session.
- **What the host passes.** With a host named: `passes --cwd from $V (set|unset in this terminal)` or `passes nothing`, from `project_arg`.
- **Hooks.** The project the hooks would resolve for this folder (their stdin `cwd`). If it differs from the server's, one line: `mismatch: the hooks and the server would resolve different projects`.
- **No names or paths.** The `project:` block prints only fixed labels and reason codes, never a project name or a path, wherever it runs. It does not rely on `inside_an_agent_seat()`, which is a heuristic. An operator who wants the name reads it from `delphi projects` (§3.3.1 R8). The existing lines of `--check` are unchanged; any path they already print is outside this amendment.
- **Host context.** `--check` runs in a terminal, not in the host session, so it cannot see the session's own variable. When `V` is unset in this terminal it prints `host context: unknown here`, not a guess.
- **The exit code** keeps its meaning (the plugin's state). The `project:` block never changes it.
- **`--check` enforces nothing.** 001-H2 enforces the run-time agreement (001 §6H.10 item 1).

**Unchanged.** §3.3.1 Rules 1, 2 and 2a; §3.3.2; R8; the golden `tools/list`; `DELPHI_PROJECT_DIR` is read at server start only; no source registers, marks or scaffolds anything.

**Simpler alternatives considered.**
- *A per-project configuration with an absolute `--cwd`, written by `delphi connect --here`.* Rejected: it writes the operator's path into project files that are often committed, it needs one write per project, and a source would be changing the project.
- *No configuration change; rely on 001-H2's run-time refusal.* That is this amendment's state for every unverified host. It is not the whole design, because a refused call strands work where a verified variable would have resolved correctly.

**Acceptance criteria (each with its test).**

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-A5-1 | Every configuration writer passes a folder only for a `verified` row, never holds a literal folder, and never holds an unexpanded host variable outside the wrapper | `a5_config_passes_folder_only_on_verified_hosts` |
| AC-A5-2 | The wrapper with `V` unset, empty or relative runs `delphi mcp` with today's argv; with `V` absolute it passes `--cwd V` (a stub binary records argv) | `a5_wrapper_unset_var_launches_as_today`, `a5_wrapper_set_var_passes_cwd` |
| AC-A5-3 | `--check` reports the same source and admission as the server for the same inputs: launch folder in a project; flag beats env; a refused env value gives home with its code and no fall-through | `a5_check_equals_server_resolution` |
| AC-A5-4 | The `project:` block prints no project name or path, inside a seat or not (sentinel names and paths, stdout and stderr) | `a5_check_project_block_prints_no_name_or_path` |
| AC-A5-8 | For every writer, the script text is byte-equal to the constant and holds no `${V}` or `<delphi>`; a stub binary at a `<delphi>` path holding a space and a quote records argv `mcp --cwd <value>` exactly for a `V` holding a space, a quote, `$(…)` and `;`, and nothing else runs | `a5_wrapper_value_is_data_not_script` |
| AC-A5-5 | The `project:` block never changes the exit code | `a5_check_project_lines_do_not_change_exit_code` |
| AC-A5-6 | A hooks folder and a server resolution that differ print the `mismatch` line, and the exit code is unchanged | `a5_check_reports_hooks_mismatch` |
| AC-A5-7 | Every `verified` row cites a probe folder that exists; the golden `tools/list` is unchanged | `a5_verified_rows_cite_probe`, existing golden test |

**Decisions for the operator.**

| # | Question | Recommended |
| :-- | :-- | :-- |
| OD-A5-1 | Does 001-H2 wait for each host's probe, or only for S14? | Only for S14: unverified hosts keep roots and the pointer, and H2's run-time check refuses a mismatch. Changing 001's H2 text needs its own 001 erratum; this amendment does not make that change |
| OD-A5-2 | Copilot's hooks carry both `COPILOT_PROJECT_DIR` and `CLAUDE_PROJECT_DIR`. Which one? | `COPILOT_PROJECT_DIR`, since the other is Claude's name (H0.5 11.7) |
| OD-A5-3 | agy has no known variable | Roots and the pointer, until a probe finds one |

**Residual (stated, red-team read 1).** An absolute path is not proof that the session owns that project. A verified host variable that is stale but still names a registered project selects that project. It is still the operator's own project and still passes `scope::admit`, so no authority widens, but a read may come from the wrong project. Probe items (b) and (c) are the guard. 001-H2's run-time agreement refuses messaging on a mismatch; general MCP reads have no such check until the S13b pointer.

**Not verified.** Every host row of Rule 2. Hours are the architect's estimates.

### 3.4 The toggle

`[mcp] enabled = true` (default on). The operator turns the feature off in `config.toml` or with `/mcp off` (and back with `/mcp on`) in the console. When off, `delphi mcp` still starts, so a host's configuration does not break, and answers every tool call with `disabled_by_operator`. The state is shown in `delphi status` and `delphi doctor`.

## 4. Agent packs (act as a role)

### 4.1 Tools and prompts

| Surface | Purpose |
| :-- | :-- |
| `list_roles` | each role's ID, one-line purpose, whether it is servable (§4.3), and the skills it may use |
| `get_agent(role)` | the assembled agent pack (§4.2); also served as an MCP **prompt** per role so a host can adopt it with a slash command |
| `list_skills`, `get_skill(name)` | the skill catalog and one `SKILL.md`, loaded on demand and never part of the pack's frozen prefix |
| `route(task, domain?, role?)` | the dry-run route of `delphi route` (which agent fits), advisory (slice S3) |

Role IDs only, never theme names, outside `themes/`.

### 4.2 What a pack contains

Built by the daemon-independent assembly path where possible (§4.6), in the order of 002 §2:

1. the **governance preamble**, including the fixed statement that nothing later relaxes it;
2. the **role instructions** (`agents/<role>/AGENT.md` and any bundle extension, 041 §5);
3. **heuristics** for release, team, operator and workspace scope, role-filtered, broadest first;
4. the role's **lessons** (operator then workspace; role isolation holds: only this role's lessons);
5. the **operator profile summary** (at most 1 KiB), **omitted by default for hosts** (§12, D-3);
6. the **project layer** of 058 when the folder resolves to a project: project memory for this role and the `_index.md` pointer;
7. the role's **skill index** (names and one-line descriptions, not bodies);
8. a header: pack **content hash**, the scopes included, the Delphi version, and `tuned_for` (the model class Delphi assigns this role), so the host can judge fit.

The 12 KiB combined cap and per-scope budgets of 004 §5.2 apply to items 3-6. Every part carries its scope, tier and provenance.

### 4.3 Which roles are servable

On demand, any role by name. A per-role manifest field `host_servable` (default `true`) lets a role refuse. **`messenger` ships with `host_servable: false`**: its outbound operations rely on Delphi's cards, which do not travel (§4.4). The operator turns it on by changing that field in the workspace's ratified agent override. **`builder` is servable** (operator decision, 2026-10-31, amending D-6): a host acting as the Builder gets the role's judgement, TDD discipline and lessons, but not the isolated worktree, the sandbox or the merge gates, so its writes are governed by the host's own permissions. The pack header says so.

### 4.4 Instructions, not authority

A pack states the role's access scope as **advice**. The host is bound by its own permissions, not the role's. The server's `instructions` and each pack header say so. A role's loop machinery (turn budgets, circuit breakers, handoff contracts, Council behaviour) is Delphi harness code and does not run in a host. The rule linter rejects role or pack text that claims to grant a host authority.

### 4.5 Frozen per host session

A pack is byte-stable for a given content hash. A host re-fetches only when the hash changes; lessons learned mid-session go in the tail, never the prefix (002 cache-stability invariant).

### 4.6 Daemon-free assembly

Packs, role and skill listings, and project reads must work with no daemon running. The first slice (S2) verifies the IPR block 1-4 builder is callable from a read-only process; if it is not, S2 extracts it into a read-only function first. Everything that dispatches or writes needs the daemon.

## 5. Project awareness

In a registered project, the server serves, each with scope, tier and provenance and never as orders:

- **resources:** `delphi://project/<path>` for `_index.md` and the `.md` files under `specs/`, `plans/`, `context/` and `research/` (only a path that was enumerated is served; symlinks, hidden files and anything past the size and count caps are skipped);
- **tools:** `specs_status` ("what may be built?": each spec and its status; `buildable` only when `approved`), `search_project(query)` and `search_memory(query, role?)` over the project and home layers (the role's own memory plus operator-promoted summaries; with no role, only the shared ones), and `route(task, domain?, role?)`, a dry run of the agent registry that dispatches nothing. Search is lexical until the hybrid retriever (§11, S8). Every result is `external_untrusted`.

Reading project files keeps their real provenance and taint; registration does not ratify content (058 §4.1). A host may not read another role's memory, another project's memory, operator-private files or anything outside the closed set the path guard lists.

## 6. Asking for help

### 6.1 `request_help`

`request_help({ need, tried, kind?, suggested_target?, context_pointers? })`: the shape of 041 §5.6, with `kind` of `expertise`, `second_opinion` or `decision`. The request enters the daemon as content for the **orchestrator**, which chooses who answers (via `search_agent_registry`, a specialist, a Council seat for `second_opinion`, or itself) exactly as for a Delphi agent. `suggested_target` is advisory: the orchestrator sees it only as a name, and only if it is a role of this workspace. The request runs as a task of the host session's own mission, starts below full trust (`L0`, the host's content), and is fenced in the prompt as a question, not an instruction.

**Waiting (S6).** The call waits up to 45 seconds for the answer. A slower answer returns `status: working` and a `help_id`; `help_result({ help_id })` (same session only; it does not count as another request) waits up to 25 seconds more. Which hosts tolerate long tool calls is Q-4, so the wait is bounded rather than assumed. 
### 6.2 The answer

A structured result: `status` (`answered`, `unanswered`, `failed` or `working`), `answered_by` (role ID; the last role consulted, else the orchestrator), `consulted` (every role asked), the answer (at most 8000 characters, redacted), and the `help_id` of the task; never the specialist's whole working context. A host sees *who* answered. The answer names its own evidence in its text; a separate pointer list and a handoff envelope per answer are not built (amended in S6).

### 6.3 Read-only dispatch

For a host-originated request, the dispatched agent runs under its own role scope **narrowed to read-only**: it investigates and advises, it does not write, run code or open worktrees in the host's project. Anything stronger needs a later spec.

**How (S6).** The engine marks the task ID as host-raised (`Engine::run_task_for_host`); every span of that task, the orchestrator's and any it dispatches, has its write globs and write tools removed, its `execute` list cut to `agent-dispatch` and `org-context` (no commands, timers, settings or worktree), and no connector tools. `exec_tool` also refuses any tool the span was not offered, so the narrowing does not rely on the model. Nothing limits how often a host may ask (§9); each request is logged as `host.help.requested` in the host session's mission.

**Harness seats (amended 2026-11-01).** Working from another harness is a primary use, so a host request must reach the operator's Claude CLI seat like any other task. The launch refusal for a span at `L1` or lower (020 §3, 009) existed because a harness runs its own loop; a host-raised span's loop cannot act, so the refusal does not apply to it: it runs with no native tools, no claude.ai connectors and no auto-approval, and is offered only the read-only tools above. Nothing else moves: the ceiling stays `L0`, the answer stays untrusted, no per-session approval is asked (the operator can see every request in the host session's mission, and `/mcp off` stops them), and an ordinary span at `L1` or lower is still refused.


**No change log, no cards (amended 2026-11-21).** The operator decided on 2026-11-21 ("follow your recommendations") that a read-only span has no durable side effects and sends no cards to the operator. The narrowing above left four tools that write no file but still leave a mark: `record_change` (the operator's change log), `raise_decision` (a decision card), `request_research` (a research card) and `ratify_fact` (a ratification request). A prompt-injected read-only seat could therefore write to the change log or put attacker-worded cards in front of the operator. A read-only span, host-raised or marked read-only by its handoff, is now offered none of the four, and `exec_tool` refuses each by name, telling the seat to say it in its answer so the moderator or the host raises it. `dispatch_agent` stays for the orchestrator's synthesis seat as above. The same holds, under GOVERNANCE §4.3, for any span whose ceiling is `federated_peer` or lower (it has read untrusted or peer text): it loses `record_change`, `raise_decision` and `request_research` (not offered when the span starts there; refused at call time once it drops there, since a span's offer is fixed when it starts); `ratify_fact` stays there, because spec 040 has the validator send it after reading the web and the daemon checks the claim against its own fetches before anything is written. A toolless span already had none of them.

### 6.4 Amendment (operator, 2026-11-16): the operator's role answers, and the answer is signed by its author

The operator's words, in a host session on 2026-11-16: "i've seen many instances when working in a claude host where i ask for a strategist review but get to orchestrator replying instead", and, after an audit listed eight fixes (fix 5: "make `request_help` honest and steerable"): "execute on the changes above". The operator approves this section by merging the pull request that adds it. It amends §6.1 and §6.2 where they differ.

1. **Found.** Every request ran as the orchestrator, with `suggested_target` advisory only, so a role the operator asked for by name looked the same as a host's guess. And `answered_by` was the last role consulted while `answer` was always the orchestrator's own text: an orchestrator summary could carry a strategist's badge.
2. **`role`**: an optional argument, a canonical role ID that the operator named. When it names a role of the workspace that hosts are served (and that the engine can run), that role runs the task itself, told that the operator asked for it by name and not to hand the question on. A `role` that names no such role is refused with a fixed sentence, so the operator's choice is never quietly replaced. Without `role` the orchestrator chooses, as before. `suggested_target` is unchanged.
3. **`answered_by` is the author of `answer`**: the role that ran the task (the named role, or the orchestrator). `consulted` still lists every role asked along the way; when it is not empty, `drew_on_note` says the answer is the author's own text and the consulted roles are not its authors. The display line is signed by `answered_by`, so it is always the author's.
4. **`ran_on`**: what the task ran on, from Delphi's own events for the task: the model when an event names one (`model.assigned`, `model.promoted`, `model.homogeneous`) and the tier from the dispatch record, with `source: delphi`. When no event names a model it says so and gives the tier.
5. **Authority.** Unchanged: the task runs read-only at L0, whichever role runs it; every span is narrowed as §6.3 says; a host still cannot choose an inside-only role (one that hosts are not served). The named role is the operator's choice relayed by the host, and it raises nothing.
6. Not verified: run end to end against a live daemon with a real model. A test of the result's shape (author, `ran_on`) is the evidence.


### 6.5 Amendment 062-A1 (approved 2026-12-03): a help request with its pointers preloaded and a reading budget (2026-12-03)

**Status: Approved by the operator on 2026-12-03 (in one message with the forge-commands amendment to spec 135: "… are approved as recommended").** Spec 062 stays approved, with its original `approved_by`; this section now shares that status. Every open question below (Q-6 to Q-10) is decided as recommended. Its slices may now be claimed and built, once this text is on `main`. Written by a builder agent on 2026-12-03; no Council has read it. Its siblings are spec 135's forge-commands amendment (PR #955) (`forge preflight`, `forge sync`, `ci why`) and spec 106's proposed just-in-time amendment (PR #956) (the builder's context loaded just in time), each in its own pull request: the operator's words of 2026-12-03 that start all three are "yes please", to moving deterministic merge and CI checks into Delphi commands and loading context just in time, and the question "will the builder understand how to operate and use delphi tooling in the merge and CI/CD steps?"

**Why here.** `request_help` is defined for Delphi's own agents by [`specs/041`](041-agent-registry-routing-and-role-extensions.md) §5.6 (the shape, the orchestrator decides, two requests per task) and for hosts by this spec's §6, which adds `context_pointers`, runs the request as a help task, narrows its spans to read-only (§6.3) and shapes the answer (§6.2). What this amendment changes (what a pointer delivers, how much the help task may read, what the answer reports) is all §6's. It is not spec 106's: packs played no part in the failure. A Delphi agent's own request (041 §5.6) runs on the same engine path; whether it gets the same budget is Q-7 (decided 2026-12-03: yes, after H5's live run), an amendment to 041 in its own pull request.

1. **Found.** A builder's `request_help` (reported to the operator on 2026-12-03) failed at 526k tokens, over the 500k cap of a span (`[harness] subscription_budget_tokens`), and returned nothing. The request named files, and the help task explored the repository around them. Today a pointer is a line in the prompt, never read by the daemon (`host_rpc::pointer_lines`: "this reads no content"), so every span of the task reads each pointed file itself and then whatever else it judges useful; nothing bounds that reading but the span cap, and a span stopped at the cap returns no answer. The task spends the most exactly when it answers least.
2. **The pointers are preloaded.** The daemon reads each pointer that `resolve_pointer` resolves to one file of a registered project (a regular file whose real path stays inside the project root; no `.git` segment, as today), and puts its text in the task's prompt as a fenced excerpt: the lines a `#L<a>-L<b>` suffix names, else the first 200 lines with the file's line count. Each excerpt is at most 12,000 characters and all of them together at most 40,000; what is cut is said in the excerpt's last line. A pointer that resolves to nothing, to several projects, or to a file that cannot be read is listed with the reason and not read. The text is the host's project content: the task already starts at `L0` (§6.1) and the excerpts are fenced as data, as the question is; nothing here raises trust or reads outside a project.
3. **A reading budget.** A help task has one: `reading_budget` (an optional argument, in tokens, from 10,000 to 200,000; default 60,000, and 30,000 when the request has no `context_pointers`). Every result of a read tool returned to any span of the task (`read_file`, `search_project`, `search_kb`, `search_memory`, `query_memory`, `kb_retrieve`, `specs_show`, and the others §6.3 leaves a read-only span) counts toward it, estimated as the daemon estimates prompt size (`prompt_budget.rs`); the preloaded excerpts do not. At 80 percent the next read result carries the line "reading budget nearly spent: answer from what you have". At 100 percent `exec_tool` refuses every read tool for the rest of the task with "answer with what you have; say what you could not read" (the sentence 041 §5.6 uses for a third request). The model is not trusted to stop: the refusal is code.
4. **A lower cap for a help task's spans.** Each span of a help task is capped at the smaller of the span cap and 200,000 tokens, so a task that ignores 3 is stopped at 200k, not 500k. A span stopped at a cap gives `status: "unanswered"`, `reason: "budget"` and the list of what it read, instead of `failed` with nothing.
5. **The prompt says to answer from the excerpts.** The task's brief gains one fixed sentence: "The excerpts below are what the asker pointed at. Answer from them first; read more only for what they lack, and name what you read." Fixed text, this spec's; no model writes it.
6. **The answer reports its reading.** §6.2's result gains `read`: `{"excerpts": n, "excerpt_chars": n, "not_read": [{"pointer", "reason"}], "tool_reads": n, "tokens_read": n, "budget": n, "budget_hit": bool}`. When `budget_hit` is true or the status is `unanswered`, the result's `next` says: "ask again with narrower context_pointers (line ranges) on what was not answered", with the pointers that were cut.
7. **§9 still holds.** This bounds the size of one request, as the 8,000-character answer does; it is not a count or a quota, and no request is refused for how often it is made.

**How the builder uses it.**
- **Result `next`**, item 6; the tool's result is already structured JSON, so there is no separate `--json`.
- **Skill text.** `skills/spec-driven-build/SKILL.md` and the host plugin's `delphi` skill (its text in `crates/delphi-engine/src/mcp_hosts.rs`; `ecosystem/` regenerated) gain: "When you ask for help (`request_help`), point at what the helper must read, with line ranges (`crates/x/src/y.rs#L40-L120`), at most 10 pointers. The helper answers from those under a reading budget; it does not explore for you. If the answer says the budget was hit, ask again with narrower pointers."
- **`AGENTS.md` (proposed; a gate path, the operator's own pull request at a terminal):** "When you call `request_help`, pass `context_pointers` with line ranges for what the helper must read; it answers from them under a reading budget and does not explore the repository."
- **Eval cases.** `dev/skill-evals/help_requests/` (`cases.json`, `checks.py`, `run.py`, `README.md`; standard library only; a subdirectory, because `dev/skill_trigger_eval.py` reads every `dev/skill-evals/*.json` as trigger rows): a builder's situation (a review of a three-file change, a failing test it cannot explain, a design question on one function), and a check on the `request_help` call the builder writes: it has `context_pointers`, each with a line range where the situation names lines, at most 10, and no `reading_budget` above the default without a stated reason. `run.py selftest` (offline) runs a good and a bad canned call through each check; `run.py live --budget-tokens <n> --yes` asks a model with the builder's compact pack and the skill text. **Bar:** 5 of 6 cases on two families.
- **One live run.** A builder asks for help on a real pull request's review, with three pointers: the answer arrives with `budget_hit` false, `tokens_read` under the budget, and the record (the call, the `read` block, the answer's quality in one line) goes in the slice's tracker file.

**Acceptance criteria.**
- **AC-9 (item 2):** a pointer with a line range yields those lines; one without yields the first 200 with the count; the 12,000 and 40,000 character caps cut with a note; a pointer outside every project, through a symbolic link out, or into `.git` is listed as not read and its file is never opened (a test with a file outside the root).
- **AC-10 (item 3):** with a scripted seat that keeps reading, the nearly-spent line appears at 80 percent and every read tool is refused from 100 percent with the fixed sentence; the excerpts do not count; `reading_budget` outside 10,000 to 200,000 is refused.
- **AC-11 (item 4):** a help span is capped at 200,000 tokens; a span stopped at a cap gives `unanswered`, `reason: "budget"` and its reads.
- **AC-12 (item 6):** the result carries `read` with true counts, and `next` when the budget was hit.
- **AC-13 (§6.3, §14):** a help task with excerpts has no write, execute or network capability, as before; the excerpts never reach a span outside the task.
- **AC-14:** the skill lines and the eval's selftest are in place; the live eval meets its bar; the live run is recorded.

**Verification plan.** AC-9 in `host_rpc.rs` tests with a temporary project; AC-10 to AC-12 in `service.rs` tests with the scripted seat the help tests use (`host.request_help`); AC-13 by the invariant tests of §14; AC-14 by `run.py selftest`, a recorded live eval and the tracker record.

| Slice | Criteria closed | Files | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| H0 | (this amendment) | this file, `compiled/`, `missions/2026-10-23-foundational-design/tracker/062/H0.md` | 2 | none | none (approved 2026-12-03) |
| H1 | AC-9, AC-13 | `crates/delphi-engine/src/host_rpc.rs` (`pointer_lines` becomes excerpts), its tests | 5-7 | H0 | none |
| H2 | AC-10 to AC-12 | `crates/delphi-engine/src/service.rs` (the help task's budget and result), the `exec_tool` read counter for a help task (`crates/delphi-engine/src/engine.rs`), `crates/delphi-engine/src/harness_run.rs` (the lower cap), `crates/delphi-engine/src/mcp_host.rs` (`reading_budget` in the schema), `docs/reference/` | 8-12 | H1 | none (Q-6 decided 2026-12-03) |
| H3 | AC-14 (text and selftest) | `skills/spec-driven-build/SKILL.md`, `crates/delphi-engine/src/mcp_hosts.rs`, `ecosystem/`, `docs/reference/catalog.md`, `dev/skill-evals/help_requests/` | 3-4 | H2 | none |
| H4 | (the `AGENTS.md` line) | `AGENTS.md` | 0.5 | H3 | gate-changing: the operator merges it at a terminal (Q-9) |
| H5 | AC-14 (live) | H5's tracker file | 1-2 | H3 | the operator's yes to spend the live eval's tokens |

Total about 20 to 28 hours.

**Authority.** Unchanged and narrowed: the daemon now reads the pointed files itself, which the task's spans could already read under the same read-only scope (§6.3); it reads nothing outside a registered project and adds nothing a span could not read. The budget and the lower cap only take reading away. The answer stays untrusted, the task stays at `L0`, and no span gains a tool.

**Not verified.** That 60,000 tokens is enough for a good answer to a typical review question (H5 is the first measure); that a model answers well from excerpts it did not choose; that the token estimate of `prompt_budget.rs` tracks the provider's count closely enough for an 80 percent warning to land before the cap.

**Decisions for the operator (decided 2026-12-03, as recommended).**

| Q | Question | Decision | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| Q-6 | A help task's default reading budget of 60,000 tokens (30,000 with no pointers) and a span cap of 200,000: these numbers? | Decided 2026-12-03: Yes, to be revisited after H5. | yes | H2 |
| Q-7 | Give a Delphi agent's own `request_help` (041 §5.6) the same budget and cap, by a short amendment to spec 041 in its own pull request? | Decided 2026-12-03: Yes, after H5's live run. | yes | none here |
| Q-8 | The budget, caps and excerpt sizes as constants plus the per-request `reading_budget` argument, or as `[mcp]` configuration keys? | Decided 2026-12-03: Constants and the argument; no new key. | yes | H2 |
| Q-9 | The `AGENTS.md` line above: this wording? | Decided 2026-12-03: Yes; the operator merges it at a terminal. | yes | H4 |
| Q-10 | A request with no `context_pointers`: allowed with half the budget (as written), or refused? | Decided 2026-12-03: Allowed with half the budget; the result says pointers would have helped. | yes | H2 |

### 6.6 Amendment 062-A3 (APPROVED): the refusal of an ordinary span at `L1` or lower narrows to carriers whose hook is proven and whose capabilities are validated (2026-12-15)

**Status: approved** by the operator on 2026-12-16 (PR #1260, at `a211efd4`), in their words: "approve specs … 058 E3 (#1260), …" (one line that approved eleven amendments at once; the rest of it names the others). Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) of this head cleared it. It is part of spec 058's erratum E3 (#1260), which those words approve. It follows spec 058 §24.13 (erratum 058-A12-E2), rule 2, with spec 009 amendment A3 (#1260) and spec 020 amendment A1 (#1272). It was drafted as 062-A2 and is numbered 062-A3 on approval, because #1264 gives that number to another amendment of this spec (§3.3.1 there).

**What changes.** The 2026-11-01 amendment under "Harness seats" ends: "and an ordinary span at `L1` or lower is still refused." That clause is replaced by:

1. **An ordinary span at `L1` or lower** is refused where the hook of its carrier is not proven (spec 020 amendment A1 rule 1, #1272: a record that covers every enabled capability and every failure of the hook, bound to the executable and the configuration, and current), or where the text reaches it by a path that bypasses Delphi's tools and hook. That is what `main` does. Where the hook is proven, a span that starts at `L1` or lower runs with the capabilities the carrier validates at the start of their effect (spec 020 amendment A1 rule 4, #1272), and a capability that is not so validated is not offered to it. A span tainted mid-way gets no new below-threshold bytes until every affected native grant is validated, disabled or drained, and otherwise gets pointers (spec 020 amendment A1 rule 4A, #1272). Delphi's own tools taint the span under spec 145, with the taint published before any byte is returned and a Delphi tool's effect started inside the span's lock (020 amendment A1 rule 3, #1272).
2. **An attended chat turn of the orchestrator is unchanged:** below-threshold text never reaches the process that holds tools (020 amendment A1 rule 6, #1272).
3. **A host-raised span is unchanged.** It runs with no native tools, no claude.ai connectors and no auto-approval, offered only the read-only tools above. Its ceiling stays `L0`, the answer stays untrusted, and the read-only narrowing of §6.3 and the 2026-11-21 notes (no `record_change`, `raise_decision`, `request_research` for a read-only span or a span at `federated_peer` or lower) stand. The hook's gating is never a way to widen what a host-raised span may do.
4. This amendment widens nothing for a host session. Spec 058 §24.9 item 1 still holds: a host session's permissions are the host's.

## 7. Councils

### 7.1 `request_council`

`request_council({ question, options?, context_pointers, stakes? })` raises an on-demand Council (003 §4.2). The question and context are untrusted input at the host's tier; context goes as pointers, dereferenced as each seat's role (002 block 5). It returns a **Council id immediately.**

### 7.2 Asynchronous by default

`council_status(id)` returns the round and state; `council_result(id)` returns the ruling when done. A host whose tool calls can wait (§12, Q-4) may pass `wait: true`; the server sends MCP progress notifications while it waits and still bounds the wait.

### 7.3 A legible ruling

The result is structured and host-friendly, not console UI: the decision, the options considered, each seat's position, the dissent verbatim (GOVERNANCE minority report), the reasoning and the Council id. **A ruling is advice to the host and binds nothing in the host.** Where it creates a Delphi decision, that decision is recorded as proposed in the decisions pane and the operator ratifies it.

**How (S7, assumptions the operator can change).** The Council runs in the host session's own mission (`host-<session>`), convened by the daemon with the default seats (text-only, as every Council) on a fenced proposition built from `question`, `options`, `stakes` and `context_pointers`; pointers are named in the proposition, not read by the host server. A repo-relative pointer is written as `@project/<name>/<path>` when the file is inside a registered project (several matching projects are all listed, none adds a note), and the proposition names the registered projects; a pointer never reaches outside a project root. The ID is the Council's task ID. `council_status` and `council_result` read the state and ruling from that mission's log, so a daemon restart loses nothing and only the session that raised the Council can read it. States: `deliberating` (with the round), `decided`, `needs_operator` (the Council escalated to the operator), `not_decided` (too few seats answered) and `failed`. `council_result` with `wait: true` waits at most 25 seconds (Q-4: no call blocks for the whole Council). The ruling carries the dissent verbatim from the Council's record. A host's ruling creates **no** Delphi decision and no card; the record stays in the host mission for the operator to read. Councils are not rate-limited (§9).

### 7.4 Amendment (2026-11-21, Stage 0 fix): "text-only" means read-only, from the first turn

The operator's words, on the Stage 0 defects of 2026-11-20: "fix them all in the order you see fit." The operator approves this section by merging the pull request that adds it. It amends §7.3 where they differ.

1. **Found.** §7.3 says a host's Council seats are "text-only, as every Council", but only Round 2 and repair seats were: Round 1 and the synthesis seat ran with the role's whole manifest, so a seat could call its role's write tools (red-team may write `missions/**/councils/**`, the records later moderators read). And the host mark of §6.3 was kept by task ID alone, so a host task could narrow another mission's task with the same ID.
2. **Read-only, not toolless.** A Council a host raised is a host-raised task: every seat runs narrowed as §6.3 says from its first turn (no write globs or write tools, `execute` cut, no connector tools, a call to a tool the span was not offered refused). Round 1 and synthesis seats keep their read tools, because the pointers of §7.1 are dereferenced as each seat's role. Round 2 and repair seats stay toolless, as in every Council.
3. **Keyed by mission.** The host mark is kept by mission and task ID, so it narrows only the host's own task.
4. Unchanged: which tools a read-only span keeps (§6.3); the ceiling, the record and everything else in §7.

## 8. Learning back

### 8.1 Proposals

- `propose_note({ role, text, evidence })` stages a lesson for the named role.
- `record_session_summary({ summary, decisions?, open_questions? })` stages a summary.
- `handoff_put` / `handoff_get`: a host session's state as a handoff envelope (`schemas/handoff-envelope.schema.json`), so a pure Delphi session can resume it (030).

### 8.2 Rules (the daemon enforces; the MCP process cannot)

1. **Scope is forced** to the caller's resolved scope (058 §4.2); a host cannot choose a broader one.
2. **Role-keyed.** A note lands only in the named role's staged lessons, and only for a servable role; role isolation holds. Bounds: a note is at most 350 characters with at most 300 of evidence; a summary at most 1000 with at most 10 decisions and 10 open questions of 200 each. A handoff's context pointers must be relative and may not contain `..`; a handoff read is limited to the caller's own project.
3. **Evidence required.** A proposal carries a session or transcript pointer and, when it changes a rule, which rule; without it the deterministic dedupe and contradiction checks (050) cannot run and the proposal is refused.
4. **Provenance label** `host:<tool>/<model>`, shown at review, because a lesson learned under another model may not transfer.
5. **Taint.** Proposals are content at the host's tier (below `federated_verified`); they never exceed it and never become always-loaded without the operator's ratification (031 §2, 004 §5). The existing 350-character rule cap, Rule-of-25 and 12 KiB caps apply.
6. **Never self-promoting.** A proposal cannot ratify itself or raise another's trust.

### 8.3 Transcript ingest (optional)

`delphi learn ingest --from claude-code|codex|copilot [--project]` reads a host's session transcripts **after** a session, opt-in per project, runs deterministic trace mining (050 ML-5) and *proposes* the findings. It needs no host cooperation and no host self-report. Transcript formats change without notice, so each reader is versioned, fixture-tested, and refuses a format it does not recognize.

**How (S9).** `delphi learn ingest --from claude-code --role <role> [--path <file|dir>] [--enable]` (assumption for Q-1, which the operator can change: **opt-in per project**). `--enable`, run from inside a project, writes a marker `local/projects/<id>/ingest.optin`; without it ingest refuses, and the default project is no exception. The reader (`transcript.rs`) is for Claude Code major version 2 and refuses a log that is not JSON lines, holds no user or assistant record, or names another major version. No model reads the log. Two fixed rules run: a message a person typed that opens with a correction cue (`no`, `stop`, `instead`, ...), and a tool failure that the same tool later got past. Each finding becomes an L0 `learn.staged` note (trigger `host_transcript`, keyed to the `--role`, with `claude-code session <id> line N` as evidence) in the mission `host-ts<hash of the session id>`, stamped with the project's scope. Quoted text is cleaned and cut; nothing in a log is followed. Reading a log again stages nothing twice (the evidence pointer is the key). It needs the daemon stopped, like `learn drop`. The Codex and Copilot readers follow when their formats have fixtures; they are refused by name until then.

**How (S10).** Console only, so a host can reach none of it. *Note (`specs/137` §2, slice W):* "a host can reach none of it" holds for a host that reaches Delphi only through its MCP tools (a **broker boundary**, kept); a host agent with the operator's own reach can open a console as the operator does, so for it console scope is a **confirmation**, not a defence (GOVERNANCE §5.13). `/resume-host [session]` calls `handoff.resume`: the daemon reads the newest handoff a host left for the console folder's project (`read_handoff`, so never another project's) and starts one ordinary task for the handoff's target role (the orchestrator if that role is not enabled), whose prompt carries the handoff between "BEGIN/END HOST HANDOFF" markers as context to read, never instruction. It runs at that role's usual tier, under the usual cards. `/mcp [on | off]` calls `mcp.get` / `mcp.set`: it shows the switch and how many host lessons (host notes, summaries and mined transcript findings) wait in `delphi learn list`, and flips `[mcp] enabled` by editing `config.toml` in place with `toml_edit`, so every comment and other key survives; it refuses a file it cannot parse. Both servers read the file on each call, so it takes effect at once. Lessons are reviewed through the existing `delphi learn` and ratify flow; S10 adds no second review path.

**How (S11).** A security review covered every new write, spend and read path (the read-only MCP process and project search, the host socket and its whitelist, host notes, help, Councils and handoffs, transcript ingest, the read-only index open, the `[mcp]` switch). Its one finding (medium): the fence around host text in a handoff, Council or help prompt could be closed by the text itself, since the end marker was plain text and only one pass removed it, and a handoff's pointer lines were not stripped at all. Fixed: host text goes through `host_rpc::defuse`, which turns every run of three hyphens into `- - -`, so no host string can contain a marker however it is arranged (`clean` applies it to every host field, and `resume_prompt` applies it again to what it reads back from disk); `handoff.resume` also re-checks that the handoff's target role is servable and enabled. A test builds the hostile handoff and counts the markers. Nothing else was found exploitable. No limits were added.

## 9. No limits, no quotas (amended 2026-10-31, S6)

**The operator decided that there is no limit or quota on local MCP interaction, and none on CLI execution.** Using Delphi as a harness from another system (its orchestration and coordination, knowledge base, Councils and agent behaviors) is an encouraged use, not a risk to meter. The only setting is the toggle:

| Key | Default | Meaning |
| :-- | :-- | :-- |
| `enabled` | `true` | the toggle (§3.4) |

The counters first proposed here (`max_help_per_session`, `max_concurrent_councils`, `cooldown_seconds`, `max_proposals_per_session`) are **removed**, and `[mcp]` rejects them as unknown keys. Metering will be considered later if it is needed; if it is, it is a new decision with its own spec.

What stays is not a quota: the existing `[budget]` settings still govern what a *task* may spend, for a host's request as for any other; the size bounds on a single note, summary or handoff (§8.2) are input limits, not rates; the `L0` tier, the read-only narrowing (§6.3) and the sandbox are authority rules and are unchanged.

A host session is a server process lifetime (a random 16-hex session ID the MCP process makes; the model never supplies it, nor the tool name or the folder, which the process takes from the handshake and its working directory). It labels what a session staged and groups its requests; it is not a counter.

## 10. Plugin, skill and host configuration

- `delphi mcp --print-config <claude-code|copilot|codex|agy>` prints the host's configuration snippet; `delphi doctor` points to it (it prints the command, not the snippet).
- `delphi plugin export --host claude-code` writes a plugin containing `.mcp.json` and a **skill** (`skills/delphi/SKILL.md`) that tells the host *when* to consult Delphi: before acting in a Delphi project, when work leaves the host's expertise, when a decision is contested.
- Equivalent instructions files for the other hosts are generated, not hand-written (listed in the catalog). "agy" is not documented in the sources used to write this spec; its support is decided at §12 Q-5.

## 11. Slices (one per pull request; none starts before approval)

| # | Slice | Depends on |
| :-- | :-- | :-- |
| S0 | this spec: approved 2026-10-31 (merges with this pull request) | |
| S1 | extract shared MCP framing and guards; `delphi mcp` skeleton, `enabled` toggle, golden `tools/list` | S0 |
| S2 | confirm or extract a daemon-free IPR 1-4 builder; agent packs, `list_roles`, `list_skills`/`get_skill`, prompts, `host_servable` | S1 |
| S3 | project resolution, spec and context resources, `specs_status`, `search_project`, `search_memory`, `route` (moved from S2: it ranks bundle agents, a project-context question) | S1 |
| S4 | host config printers, plugin and skill export, `delphi doctor` snippet; docs (§13); manual host checks recorded | S2, S3 |
| S5 | daemon endpoint for host requests, `propose_note`, `record_session_summary`, handoff in/out | S2 |
| S6 | `request_help` | S5 |
| S7 | `request_council`, `council_status`, `council_result` | S5 |
| S8 | read-only `state.db` open, so `search` uses vectors and the reranker (025's deferred `Kb::open_readonly`) | S1 |

**How (S8).** `Kb::open_readonly` opens `local/state.db` with `SQLITE_OPEN_READ_ONLY` and `query_only`: no schema work, no WAL change, and a missing or foreign file is an error, never a new index. The installed embedder is attached only if the index already holds vectors from that same model (it cannot rebuild them). `search_project` and `search_memory` use the index only to **order** the documents they already allowed: indexed hits lead, the keyword ranking follows, and a path the index returns that is not an allowed document is never served, so role isolation and the `external_untrusted` label are unchanged. With no index, no model or no hit, search is the keyword search it was.
| S9 | transcript ingest, Claude Code first, then Codex and Copilot | S5 |
| S10 | resume a host handoff in a Delphi session; console `/mcp` toggle and review surfaces | S5 |
| S11 | security review and red-team pass over every new write, spend and read path | all |
| S12 | search results say what they left out: `matched`, `returned`, `limit` and a fixed-text `hint`; `detail` concise or full; the bridge's cut notice says how much was cut | S3 |
| S13a | Detection: `--cwd`, `DELPHI_PROJECT_DIR`, the launch-first order, `roots/list` with timeout, the shared admission check (Rule 2), the pure `scope::admit` and its parity test, the held-launch check, `launch_cwd` and the selection rule, the old-result read path with its two-stamp provenance, the per-method table and `scope_revoked`, the binding and `scope_changed` (Rule 3a, in `service.rs`, `mission_at` use, `HostLink` and the resource URIs), the diagnostics, the `session_brief` source line, the 064 §5 item 3 text change, the Copilot `.mcp.json` per the probe, Rule 2a (the home-wide session record, the four-file `session_open`/`session_commit` acquisition, `flock` liveness, the fallback window, the ownership mode and generation, the `.hold` binding at Commit, the `ping` and `session_held` probe, the base generation at Commit and the `.open` file, the probe's snapshot and recheck, the owner connection, the reattach thread and `attach_seq`, and `owner_socket` in the attachment and the snapshot), Rule 2b (lazy open), the read-path and write-path split, the filled table; tests 1-8, 15 (roots part), 16, 23, 24, 26-31, 34, 35, 38-40 and 42-44 | S3 |
| S13b | The pointer: the shared `workspace_pointer` module, `delphi workspace`, `delphi chat`'s `/workspace`, the per-call reread, the model-reachable refusals through `inside_an_agent_seat()`, the session-instance binding; the revision counter and lock, the one-record audit, the atomic Undo; the `pin` grant with `app.pin_set`, `app.pin_clear`, `app.pin_remove` and `app.projects`, the consent methods and credential of spec 120's proposed amendment (PR #1270), the epochs, the terminal grant and `--remove`, the `carrier_profile` field and the doctor line; the app's project section, picker, badge and actual-source labels; the 146 §5 row; D4 eligibility text; the home-wide transaction in one v2 file, the `lock_capability` gate, the store move with the cutover directory built from the retired bytes and reconciled, its recovery, the offline `delphi app keys-restore` handoff and re-upgrade import, `pending_audit` with routing, `event_id`, the synchronous append, the id index and replay, the move of the six key-store readers to the v2 file and a test-only writer, the enrollment path with limits and the `commit_spec` action of spec 120's proposed amendment (PR #1270); tests 9-14, 15 (pointer part), 17-22, 25, 32, 33, 36, 37 and 41 | S13a |
| S14 | 062-A5 (§3.3.3): `project_arg`, the fail-open wrapper in every configuration writer, the `project:` block of `--check`, AC-A5-1 to AC-A5-7; each host row stays unverified until its probe | S13a |

**How (S12, amended 2026-11-07).** A reply from `search_project` or `search_memory` adds `matched` (documents that matched before the cut), `returned`, the `limit` applied (after the clamp to 10) and, only when it helps, a `hint`: one of Delphi's fixed sentences with at most one number ("3 more matched: raise `limit` (at most 10) or add specific words to the query"; "nothing matched: try fewer or different words"; "the query has no searchable words: use words of two or more letters or digits"). The hint never repeats the query or any document text, so a hostile query or file cannot write into it. `detail` is a plain string of two values, `concise` or `full`, default `full`: `concise` leaves out each result's line preview and keeps its layer, path, line, `source_type` and the note that it is data, so a caller scanning many results spends less and reads the one it wants with `resources/read`. It is a scalar enum, not an array, so agy and Gemini hosts, which refuse an array schema without `items`, accept it. A value other than the two is refused with a fixed sentence that does not repeat it. Callers that send neither see only added fields. The bridge's cut notice (a result over 400,000 characters) says the limit and the size of the result, and how to ask for less. This changes what a reply says about itself and nothing else: no tool gains authority, no new path reads or writes anything, and nothing a model reads from outside raises its own trust. Not in S12: `kb_retrieve`, `query_memory` and `search_kb` keep their shapes (a later slice, once S12's effect on calls per task is read from the log, 033). The Council's review named `kbserve.rs` as a place with bare errors; a check of the code on 2026-11-07 found that file is the console's knowledge-window API, not a surface a model reads, and that the errors a model reads already name the argument and the limit.

- **S13a: 65–73 h** (was 16–22). This adds the pure `scope::admit` and its parity test, the held-launch check, the nesting tests, the old-result read path and `scope_revoked`, and `launch_cwd`, the selection rule, the two-stamp result provenance and the per-method table, and Rule 2a (the home-wide session record, the four-file `session_open`/`session_commit` acquisition, `flock` liveness, the fallback window, the ownership mode and generation, the `.hold` binding at Commit, the `ping` and `session_held` probe, the base generation at Commit and the `.open` file, the probe's snapshot and recheck, the owner connection, the reattach thread and `attach_seq`, and `owner_socket` in the attachment and the snapshot), Rule 2b (lazy open), the read-path and write-path split and the filled table. Tests 1–8, 15 (roots part), 16, 23, 24, 26–31, 34, 35, 38–40 and 42–44.
- **S13b: 110.5–121.5 h** (was 24–32). This adds the counter and lock, the one-record audit, the atomic Undo, the `pin` pairing matrix, the terminal grant, the consent methods, the credential, the epochs and `Remove pin`, the `carrier_profile` field and the doctor warning, the D4 eligibility text, and the home-wide transaction in one v2 file with the `lock_capability` gate, the store move with the cutover directory built from the retired bytes and reconciled, its recovery, the offline `delphi app keys-restore` handoff with the re-upgrade import and their tests, and `pending_audit` with routing, `event_id`, the synchronous append, the id index and replay (about 39 h), the enrollment path with limits (about 5 h), the `commit_spec` action with its full-choice signature and gates (about 5 h) and their tests (about 9 h), moving the six readers (`app_requests.rs:355`, `app_update.rs:605`, `doctor.rs:1039`, `server.rs:1014`, `:1325`, `:1332`) to the v2 file or `transact` (about 3 h) and a test-only writer for the tests that call `save` directly (about 3 h) of spec 120's proposed amendment (PR #1270). Tests 9–14, 15 (pointer part), 17–22, 25, 32, 33, 36, 37 and 41.
- **S14: 6–9 h** (wrapper and writers 2–3, `--check` block 2–3, tests 2–3; AC-A5-8 is included). The probe of Rule 2 is about 1 h of operator time per host and is outside these hours.
- **Total: about 176–195 h.** The red-team reads of S13a and S13b (about 1 h each) are outside these hours. S13b still splits at the grant boundary. `app_grants.toml` and 138a are changed at the operator's terminal under 094.
- **062's slice S13b depends on spec 120's proposed amendment (PR #1270) being approved.**

S13b is larger than one usual pull request. If review asks, it splits at the grant boundary into the module-and-CLI part and the app part, with no change to the text above. S13b changes `app_grants.toml`, which the operator merges at a terminal under spec 094. It needs a `red-team` read of the diff before merge (about 1 hour, outside the slice hours) and a cross-family review under 153.


**Estimate (one engineer):** about 41-50 working days; S0-S4 (read-only value) about three weeks.

## 12. Decisions and open questions

**Decided by the operator (2026-10-31 design discussion), ratified by this approval:**

- **D-1.** Roles are requested on demand by name; some roles may refuse (`host_servable`).
- **D-2.** Help and Councils are routed through the orchestrator; a Council ruling is legible to the host.
- **D-3.** Same machine and same user only; no first-call card; remote access is a later setting.
- **D-4.** No dollar budget; an on/off toggle (default on). **Amended 2026-10-31: the count limits were dropped; the toggle is the only setting (§9).**
- **D-5.** Proposals use the existing propose mechanism.

**Recommended by the architect and approved with the spec (the operator may change them on request):**

- **D-6.** `messenger` defaults to not servable. *Amended 2026-10-31 by the operator: `builder` is servable too (S2).*
- **D-7.** The operator profile is omitted from packs for hosts by default (an operator setting may include it).
- **D-8.** Dispatch for host requests is read-only in this version.
- **D-9.** Proposals carry `host:<tool>/<model>` and reviewers see it.

**Open (each blocks only the slice named; the operator answers before that slice starts):**

- **Q-1** (blocks S9). Is transcript ingest opt-in per project (recommended) or per workspace?
- **Q-2** (answered by assumption, S5; the operator may overrule). Host notes carry the provenance label `host:<tool>/<model>` and tier `L0` only; there is no new "host-observed" label. The model is self-reported and is shown at review as such. An `L0` note is below the promotion floor (058-A2), so it can be reviewed and ratified into a role's staged lessons by the operator but is never promoted to home memory on its own.
- **Q-3** (blocks S1). Is stdio the only transport in this version (recommended)?
- **Q-4** (blocks S7). Which hosts support long-running tool calls or progress notifications? Unverified for Copilot CLI, Codex and agy.
- **Q-5** (answered 2026-10-31). "agy" is Antigravity, Google's Gemini CLI; in scope for S4. Its snippet follows the Gemini CLI `settings.json` and stays unverified until checked against a live host.
- **Q-6a** (blocks S13a; 062-A2). Whether the two-step probe needs `ping` and `session_held` to be one call. They are two round trips under a recheck, accepted for lower friction.
- **Q-7a** (blocks S13a; 062-A2). Whether the cross-daemon `.open` check holds when `<home>/run` is unreadable to a sandboxed seat. The fallback decides there, and the `.open` file is written by the daemon.
- **Q-8a** (blocks S13a; 062-A2). Whether a 5 s reconnect thread in the MCP process is allowed in the carrier sandbox and survives the host's own process management.
- **Q-9a** (blocks S13a; 062-A2). Whether a probe against a socket whose file has been replaced by a newer daemon can reach the wrong process. The `ping` answer carries no session identity, so `session_held` on that socket still decides.

## 13. Documentation and generated files

Documentation lands with S4 (not before the behavior exists), and every slice that adds a command or key updates its references in the same pull request:

- a guide, `docs/guides/using-delphi-from-other-tools.md`: set-up per host, the role pack, project awareness, asking for help and Councils, the toggle, and the same-machine rule;
- `docs/guides/builds-and-councils.md` gains a "Councils raised by a host" paragraph (S7);
- the `CMDS` table in `crates/delphi/src/main.rs` (`mcp`, `plugin`, `learn ingest`), then regenerate `docs/reference/cli.md`, `delphi.1` and `catalog.md`;
- `[mcp]` keys: `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `crates/delphi-engine/src/boot.rs`, `schemas/config.schema.json`, `docs/reference/config.md`;
- the `host_servable` field: `schemas/agent-manifest.schema.json` and its lint;
- `llms.txt`, `docs/README.md` and the spec tracker.

## 14. Authority invariants (what the tests prove)

1. `delphi mcp` opens no network socket and writes no file; a test runs it with the network denied and the home read-only.
2. A tool call that needs the daemon never starts one.
3. A host cannot name a scope, a role other than its request's, a tool, or a tier; content in a request never changes any of them.
4. A request from another UID is refused by the existing socket check.
5. Dispatched agents for host requests have no write, execute or network capability.
6. A proposal never becomes always-loaded without ratification; a proposal without evidence is refused.
7. With `enabled = false`, every tool answers `disabled_by_operator` and nothing reaches the daemon.
8. A `messenger` pack (and any role with `host_servable: false`, or a `host_servable` that is not a boolean) is refused until the operator enables it.
9. Packs and project resources contain no theme names, no other role's lessons, no other project's memory and no operator-private data beyond what D-7 allows.
10. A pack for the same inputs has the same content hash.

## 15. Acceptance criteria

- **AC-1 (packs):** `get_agent(<role>)` returns the assembled pack for every servable role; a golden pack per role; a changed lesson changes the hash.
- **AC-2 (project):** in a registered project the host lists and reads approved specs and gets `specs_status`; in an unregistered folder it gets home scope only and nothing is registered.
- **AC-3 (help):** a request returns `answered_by`, the answer and a handoff id; any number of requests are answered (§9).
- **AC-4 (Council):** a raised Council returns an id; `council_result` returns the structured ruling including dissent; a second concurrent Council is refused.
- **AC-5 (learning):** a proposal appears in `delphi learn list` with its `host:` label, is ratified at the console and then appears in the role's next pack; a pure Delphi session resumes a host handoff.
- **AC-6 (toggle):** `enabled` is honored at every call and operator-editable; the toggle works from config and `/mcp`; no other `[mcp]` key exists and no call is refused for how often it is made.
- **AC-7 (hosts):** a session of each supported host lists the tools and fetches a pack (manual, recorded with the host's version).
- **AC-8:** every invariant of §14 has a test.

## 16. Verification

Unit tests for the framing and guards (moved from `bundle_serve.rs`, which keeps its own); a scripted stdio client over every method and every refusal, plus a `tools/list` golden; pack goldens; the daemon tests for scope forcing, evidence, limits and read-only dispatch with a mock model; transcript-reader fixtures per host version; no test reaches a network. The host checks are manual and recorded. Close with `delphi lint --repo .`, the workspace tests and clippy per `AGENTS.md`.

## 17. Known limits

A different model acting as a role may decide differently from the model Delphi assigns it (`tuned_for` says so; role evals from 048 can later measure it). A host is not bound by a role's scope, so a pack can be ignored. Councils are slow and the async result depends on the host polling. Transcript formats are not stable. Lessons learned under one model may not transfer, which is why proposals carry their origin.

**Amendment 062-A2 (PROPOSED, not approved).** The pointer and the key check do not stop a process that runs as the operator, a host agent with a shell and a pseudo-terminal included, and a pointer is not proof of operator intent. Their effect is bounded to selecting among projects that pass the session-scope check, with no change to trust, labels or an existing mission's stamp. Until 137 S3's sandbox has merged, an unattended seat can write the pointer directory (test 25 is pending). A pointer is per workspace, so an entry point shows only the sessions of the workspace it is attached to.

**Exposure of the `pin` grant (062-A2; operator decision D2, 2026-12-16).**

- A pointer is not proof of operator intent. The pointer and the key check do not stop a process that runs as the operator. Their effect is bounded to choosing among projects that pass `admit`. They change no trust, no label and no existing mission's stamp.
- Because `pin` is given on every profile, **the exposure does not end when 137 S3 merges. It stays on every unsupported, disabled or unverified profile.** There, an unattended seat that can read `<home>/app/key.json` or connect to the app socket can call `app.pin_set` and `app.pin_clear`. A seat that can write `<workspace>/local/mcp/` can set or clear a pointer with no key at all.
- A usable app key reaches every workspace daemon of the home (136 S3), including through `All sessions` and `--all`, which write the user pointer. It can therefore redirect eligible sessions and change what a host receives, with no label change.
- **What limits it:**
  - `admit` and registry-only lookup;
  - Rule 3a (a switch opens a new mission and keeps the old taint);
  - the one audit record naming the key;
  - the standing `doctor` line;
  - a one-step remedy: `Remove pin` in the app, `delphi app grant <name> --remove pin`, or `delphi app revoke`.
- On a verified profile, 137 S3 denies the key file and the socket to unattended seats, and the exposure is closed except for a process outside those seats.
- The consent action defeats a caller that holds only the pairing key and the socket. It does not defeat a process that can read both `<home>/app/key.json` and `<home>/app/consent.json`. On a verified profile, 137 S3 denies `<home>/app/**`. On the others the exposure continues and is disclosed. This is a confirmation, not a defence (GOVERNANCE §5 item 13).


> **Amended by [`specs/064`](064-knowledge-retrieval-for-agents-and-mcp.md) (2026-11-01):** agent and MCP knowledge retrieval, scope per request, and the search-page order (see 064 §3 to §8).
