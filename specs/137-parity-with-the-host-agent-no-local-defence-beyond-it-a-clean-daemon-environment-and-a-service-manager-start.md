---
id: spec-137-parity-with-the-host-agent-no-local-defence-beyond-it-a-clean-daemon-environment-and-a-service-manager-start
title: "137: Parity with the host agent: no local defence beyond it, a clean daemon environment and a service-manager start"
author: architect
timestamp: 2026-12-01T00:00:00Z
status: approved   # by the operator on 2026-12-01 ("yes both 137 ans 136 are approved"), revision 3; revision 4 folds in Council t_0003's corrections and keeps the posture
approved_by: operator (2026-12-01)   # "yes both 137 ans 136 are approved"; amendment 137-A1: "approve 137 4.1"; amendment 137-A2 (§13): 2026-12-23, PR #1432, at 7247f6855, "yes, approve [the amendment of specs/151 in PR #1429] and 137-A2 as written"
reviewed_by: [council:t_0003]   # daemon Council of session host-0d4e33d74b032f73, 2026-12-01, record committed as missions/2026-12-01-parity-posture/councils/003-review-spec-137-revision-3-parity-with-t.md (the id t_0003 also names an unrelated knowledge-v2 record; this is the one meant); its changes are applied (section 12)
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # the posture is the operator's decision; the start and environment premises were observed on macOS on 2026-12-01 (section 6); Linux was not
source_mission: 2026-11-22-app-control-plane
tags: [spec, posture, governance, app, daemon, launchd, systemd, environment, sandbox, friction]
---

# Spec 137: Parity with the host agent

> **Status: approved** by the operator on 2026-12-01 ("yes both 137 ans 136 are approved"), revision 3, then asked for a Council review on the record ("get the council opinions on both"). **Revision 4** (2026-12-01) folds in Council `t_0003`'s findings, which kept the posture and corrected its reach; **revision 5** adds the operator's lesson-accept trim 1 and the architect's final review (`t_0006`); trim 2 was cut on that review (D11) (section 12). Revisions 1 and 2 (seat confinement and arming), reviewed by Panels `t_0001` and `t_0002`, are **replaced**: the operator chose the parity posture of section 2 on 2026-12-01 ("i like your plan and your pushback. responsible operation still matters but this feels like removing security theater and making delphi more effective"), and answered its decisions the same day (section 11).
> **Replaces:** sections 2 and 3 of the control-plane plan (`missions/2026-11-22-app-control-plane/design.md`, PR #878) and plan slices 137-1 to 137-3. Arming, daemon dialogs and their probes are no longer planned.
> **Amends (slice G, constitutional, Red-tier):** `GOVERNANCE.md` §5.4, and adds §5.13.
> **Amends (slices W, R, C):** about forty specs' wording (section 5), [`specs/129`](129-the-teaching-pipeline-lesson-cards-and-accept-at-a-terminal-or-in-the-app.md) §6 item 9 and slice S4a, and [`specs/085`](085-fixed-standing-limits-reminder.md)'s reminder text.
> **Absorbs:** the lock proof of plan 136 S1 (spec 136, PR #940, relies on slice S2a).

## 1. Why

### 1.1 The problem

Delphi runs beside host agents (Claude Code, agy) that act as the operator: the same OS user, the operator's files, a shell, a terminal. Many specs guard an act with a check that such an agent passes as easily as the operator does:

- **a terminal and a typed `yes` or word** (about a dozen specs, from `specs/005` to `specs/129`);
- **the console socket's scope** (`specs/044`, `specs/058`, `specs/061`, `specs/062`, `specs/103`);
- **a "not inside an agent seat" check** that reads an environment variable (`specs/069`, `specs/093` §9 J);
- **"agents cannot read or write this file"**, true only of Delphi's own file tools (`specs/011`, `specs/039`, `specs/040`, `specs/070`, `specs/072`, `specs/098` and others).

A defence stricter than the host agent's own adds friction and no security: whatever it blocks, the host agent beside it can do directly. The control-plane plan answered with more local machinery (seat confinement, arming, daemon dialogs; revisions 1 and 2 of this spec). Two cross-family reviews then asked for still more. The operator chose the other way.

Separately, two real problems remain whatever the posture:

1. **An ordinary daemon inherits the launcher's whole environment** (`crates/delphi-core/src/spawn.rs:266-273`): every API key and token the operator's shell exports reaches every seat, its transcripts and its logs. Only a spec 092 authorized daemon starts from an allowlist (`granted_env`, `spawn.rs:177`).
2. **A daemon dies with, and depends on, the terminal that started it**, and the app cannot start one without a terminal. The daemon also trusts the lock descriptor it is handed (`crates/delphi-engine/src/core_main.rs:53-54`), which a service manager cannot hand it.

### 1.2 Non-goals

- Defending against any process running as the operator on this machine, agents included (section 2).
- Apple code signing or notarization (operator, 2026-11-21: never).
- Changing the remote channels' security (relay, email answers, federation, serve; GOVERNANCE §5.10, §5.12).

### 1.3 Options considered

| Option | For | Against | Chosen |
| :-- | :-- | :-- | :-- |
| A. Confine Delphi's seats with its own seatbelt profile and arm the app by real human input (revisions 1-2) | the strongest local story | an unconfined host agent beside it can do what it blocks; two reviews kept widening it; dialogs, probes and canaries are friction and upkeep with no gain against that agent | no |
| B. Arm the app only; leave the terminal as it is | smaller than A | the app would be held to a higher bar than the terminal, which an agent passes anyway | no |
| C. **Parity:** no local defence beyond the host agent's; local checks are confirmations; security effort where Delphi adds a risk the host agent does not already carry | removes friction without losing a real control; aligns the specs honestly; the operator's choice | Delphi's unattended seats are more exposed than a watched host session (answered by slice S3) | **yes** |
| D. Keep the current text unchanged | no work | about forty specs claim boundaries that do not hold | no |

## 2. The posture

1. **Local parity, outside Delphi's mediation.** Delphi does not defend against what a process running as the operator can do **with its own reach** (a shell, the operator's files, a terminal): a host agent, or a seat whose carrier's own shell or file tools run on the machine. A check stricter than that reach adds friction without security.
2. **Delphi's broker stays a boundary.** What Delphi itself grants or refuses an agent **through its own tools, bridge, tokens, scopes and gates** is real security for any agent that has only those (a seat without a native shell, a Council seat, a toolless reader): the path guard, the not-a-seat refusals, token scopes, approval cards and taint gates confine it, and they stay enforced (section 3's §5.13 lists the clauses). A seat with a native shell is a stated gap in that boundary, not a reason to weaken it.
3. **Local checks against the operator's own reach are confirmations.** A typed `yes`, a console-scope method or an app's confirm button, when what it guards is reachable by a same-user process anyway, protects against a **mistake** and records **intent**; no spec may present it as a defence against a local process with the operator's reach. Friction is proportional to irreversibility.
4. **The app answers what the console answers.** A paired app on this machine, as the operator's own OS user, is a console the operator holds; it may answer any card the console may answer (§5.4 as amended), with one click. An answer that arrives from off the machine, through anything, is a relay answer under §5.10. Every answer is bound to its workspace, card, exact action and expiry: a stale, replayed, duplicated or other-workspace answer is refused. Pairing stays a step at this machine (spec 120 §13.1).
5. **Where Delphi does spend security effort**, because there it adds a risk a host agent alone does not carry:
   1. **Channels that reach beyond this machine:** the relay and email answers, federation (Xenia), remote serve. They keep real authentication (§5.10, §5.12 unchanged), and the checks Delphi runs locally on off-machine input (relay scope, sender allowlists, signatures) stay boundaries.
   2. **Inputs that are not the operator, even on this machine:** a web page reaching a loopback listener (Host and Origin checks against DNS rebinding), other OS users (socket and file modes), imported bundles (`specs/022` to `027`). A browser runs as the operator; the page inside it does not have the operator's reach.
   3. **What Delphi persists for later agents, and queued work:** lessons, the knowledge base, shared org memory, and jobs queued or resumed after a restart. Taint, provenance, review before promotion, undo and history (GOVERNANCE §4) stay as they are; a resumed job keeps its inputs' provenance; approving one action never promotes its inputs or waives an outbound control; and no Delphi surface turns a seat's or a host's input into `user_ratified`.
   4. **What leaves the machine:** outbound actions from tainted spans ask first (spec 145); labels gate the sinks (spec 141).
   5. **Unattended work:** headless seats and background jobs read untrusted text with no one watching. Budgets, the audit trail, and **the carrier's own sandbox where it has one** (slice S3).
   6. **Credentials:** not spread to every process (slice S1), never written into job files or logs.
   7. **Signatures others trust:** a Xenia signing key stays a file (operator, 2026-12-01) and signing stays behind its existing confirmation (`specs/024`, `specs/027`), as delegated authority: the confirmation guards the operator's intent, and the signature's recipients are covered by Xenia's own trust rules.
6. **Stated limit.** Whatever a process with the operator's own reach can do (a host agent, or a seat's native shell), Delphi does not prevent. The operator chooses which host agents run, with which of their own permissions, and which carriers' native tools a seat gets.

## 3. Charter text (slice G; applied only by the operator's ratification)

**§5.4, replaced:**

> 4. **Destructive Action Gates:** irreversible actions (deleting untracked data, force-pushing, changing system state outside the workspace, high-risk shell commands) trigger a synchronous approval in the console or in a desktop app paired with this daemon, running on this machine as the operator's own OS user (`specs/120`). An answer that arrives from off the machine is a relay answer under §5.10, whatever carries it. Every answer is bound to its workspace, card, exact action and expiry. If no such client answers before the timeout, the action is **denied**, never approved. (§5.12 is an answer given in advance, never an answer to a timeout.) Against a process that already has the operator's own reach, this gate confirms intent rather than defends (§5.13).

**§5.13, added:**

> 13. **Parity With the Host Agent (`specs/137`):** Delphi does not defend against what a process running as the operator can do with its own reach outside Delphi's mediation: a host agent such as Claude Code or agy, or a seat whose carrier's own shell or file tools run on this machine. A check stricter than that reach adds friction without security, and no spec may present a local confirmation (a typed `yes`, a console or app answer) as a defence against such a process. What Delphi itself grants or refuses an agent through its own tools, bridge, tokens, scopes and gates remains a boundary and stays enforced: §4 (taint is computed, never declared; promotion needs `internal_empirical` or ratification; taint gates actions), §5.1, §5.5, §5.7, §5.9, §5.10, §5.11 and §5.12 are unchanged by this item. Checks on input that is not the operator (off-machine answers, web pages, other OS users, imported bundles) remain boundaries even where they run locally. Delphi's further security effort goes where it adds a risk a host agent alone does not carry: what leaves the machine, unattended work, and the spread of credentials.

## 4. Design of the build slices

### 4.1 A cleared environment for every daemon (slice S1)

1. **Every daemon's effective environment is built from an explicit list**, on every start path and from the first process the starter launches (helpers included), never from the shell: `PATH` (item 2), `HOME`, `USER`, `LOGNAME`, `SHELL`, `LANG`, `LC_ALL`, every `LC_*`, `TERM`, `TMPDIR`, the `XDG_*` directories, `DELPHI_RELEASE_VERSION`, and the display variables the app needs. It is **not** `granted_env`, which adds the authorized-run marker `DELPHI_AUTHORIZED_RUN=1` (`crates/delphi-core/src/spawn.rs:182`) and must stay unique to spec 092's path.
2. **The tool `PATH` is recorded and ratified, not inherited.** `delphi doctor` and `delphi init` take the terminal's `PATH`, show the directories that hold the configured harness CLIs and the tools seats use (`git`, `node`, `cargo`, `python3`, credential helpers), and propose `[daemon] path` for ratification. The daemon's `PATH` is that list; **when none is ratified, it is the `PATH` of the process that starts the daemon** (a `PATH` is not a secret, and an upgrade must not leave seats unable to find `claude` or `agy`), with `[harness.<cli>] path` directories added; a start with no `PATH` at all (launchd from the app) falls back to `/usr/bin:/bin:/usr/sbin:/sbin` plus those directories, and the doctor proposes `[daemon] path`. (A service-started daemon has no other `PATH`: P1b.) *(Amendment 137-A1, operator 2026-12-01: "approve 137 4.1", after the S1 builder found the stricter text broke upgrades.)*
3. **Credentials pass by name only.** A variable reaches the daemon when a ratified endpoint's credential reference names it (`env:NAME`), or when it is listed in the ratified `[daemon] env_pass` (for example `SSH_AUTH_SOCK`, `HTTPS_PROXY`). `command:` and `keychain:` references are resolved by the daemon as today. **What ratified configuration already names passes without an `env_pass` entry** (137-A1): every name in a ratified `[harness.<cli>] env_allow`, and Delphi's own non-reserved `DELPHI_*` settings variables (for example `DELPHI_LOG`, `DELPHI_EMBED_*`, `DELPHI_REQUIRE_SANDBOX`). Only variables nothing names are dropped. A seat gets only the variables its own endpoint and its CLI's `env_allow` name, plus the base.
   **A credential named by a ratification made while the daemon runs** (137-A1): the console that ratifies config naming a new `env:` variable passes that variable's value from its own environment to the daemon over the console socket, once, as part of the ratification; the daemon holds it in memory for the endpoints that name it. No restart is needed, and the value is never written to a file or a log. A console that lacks the variable says so, and the endpoint reports the missing name (item 6).
4. **Reserved names never pass**, even when listed: `DYLD_*`, `LD_*`, `DELPHI_AUTHORIZED_RUN`, `DELPHI_BRIDGE_*` and the other variables Delphi sets itself; listing one is a config error naming it.
5. **No value is written to a job definition, an argument or a log.** The plist or unit carries names and paths only. Values named under item 3, and the attempt secret of 4.2 item 4, reach a service-started daemon through one handoff file in `<home>/run/` (0600, created with `O_EXCL`, named for the start attempt, consumed once by the daemon of that attempt and deleted on read). A handoff file whose attempt is not running is removed by the next start, under the workspace lock. `keychain:` references are recommended over `env:`.
6. **A start with no terminal** (the app, `delphi mcp`'s auto-start) passes the `env:` credentials the starter itself has; a daemon that lacks one says which endpoint is unusable and why, rather than failing the start.
7. **Migration.** On the first start after the upgrade, a variable the previous daemon used that is named by no endpoint and no `env_pass` is listed by name (never value) by the doctor, with the line to add.

This is hygiene: it keeps keys out of seats, transcripts and logs that do not need them. It is not a defence against a host agent (section 2).

### 4.2 One starter: `delphi daemon start` (slices S2a and S2b)

| Platform | Backend |
| :-- | :-- |
| macOS | `launchctl bootstrap gui/<uid> <home>/run/<h>.plist` (0600, `RunAtLoad` true, no `KeepAlive`); stop with `launchctl bootout`. The plist lives in `<home>/run/`, never in `~/Library/LaunchAgents`. |
| Linux with a user systemd | `systemd-run --user --unit=delphi-<h>-<attempt> --collect` |
| Linux without one | double fork and `setsid` |

1. **Why:** the daemon outlives the terminal, the app can start one (spec 138a, slice 12), and every start path is one path.
2. **One starter for everyone:** the terminal launcher, `delphi daemon start|restart`, `delphi update`'s restart (`crates/delphi/src/main.rs:689`), `delphi mcp`'s auto-start and the app.
3. **The daemon takes its own lock by path** and signals readiness through its socket and presence file (S2a). A second daemon for the same workspace exits with status 4, without touching the first one's sockets or presence file. Launchers for one workspace are serialized by a start lock beside the workspace lock; stale sockets and presence files are removed only by the holder of the workspace lock. The lock file and its path are unchanged across an upgrade, so an old and a new daemon exclude each other.
4. **The console token without the readiness pipe.** Today the spawning launcher receives the console token over the private readiness pipe (`crates/delphi-core/src/spawn.rs:307-324`); a service-started daemon has no such pipe. The starter generates a random **attempt secret** and puts it in the attempt's handoff file (4.1 item 5). The daemon reads it once, and accepts exactly one `hello` presenting it, within the start timeout, answering with a console token, as the pipe did. The **attempt id** is public (job arguments, presence file) and authorizes nothing. A launcher at a terminal may instead attach through the existing TTY challenge (`spawn.rs:327-333`); `delphi run` uses the secret; `delphi mcp`'s auto-start receives **no** console token: it waits for readiness without the secret (the presence file and a scope-less ping) and then connects on the host socket as today; the app uses its own key (spec 120). The authority is the same as the pipe's: a 0600 file readable only by the operator's user.
5. **Each start is one attempt with its own id**; readiness, timeout and rollback act only on that attempt's job. A stale presence file is never taken as ready.
6. **Rollback:** a refused or never-ready attempt removes only its own job, plist or unit and handoff file; it never stops a daemon of a later attempt that holds the workspace lock. The reason and log path are printed and the starter exits non-zero.
7. **`started_from`** (`launchd`, `systemd`, `setsid`, `direct-authorized`) and the attempt id are in the presence file; a daemon from before this spec shows `unknown`, and `delphi update`'s restart replaces it.
8. **Spec 092 authorized runs keep the direct spawn path** (they need the grant descriptor and a fresh home, and `specs/092` refuses a granted daemon whose parent is pid 1); its regression tests are kept.
9. **What a service start may lose, probed before S2b merges (P16):** a launchd job is no longer attributed to the terminal, so macOS may refuse it a project in a protected folder (`~/Documents`, `~/Desktop`, `~/Downloads`), and an updated unsigned binary may raise keychain prompts again; a start over SSH or with no GUI session has no `gui/<uid>` domain. Each has a defined answer from P16: a fallback (for example `setsid` where `gui/<uid>` is absent) or a refusal that names the cause and the fix.

### 4.3 The carrier's own sandbox for unattended seats (slice S3)

1. A ratified key per harness, `[harness.<cli>] native_sandbox = "unattended" | "always" | "never"`, default `"unattended"`. Under `"unattended"` **every seat except the interactive session's own turn-by-turn seat** starts with the carrier's own sandbox switched on, where the carrier has one: dispatched seats, headless `delphi run`, background jobs, resumed work, Council and Panel seats, reviewers. Whether a client happens to be attached is not consulted (a read-only app watching is not supervision). The interactive seat keeps today's behaviour unless the operator chooses `"always"`. The red-team's request for an explicit per-run opt-in to run unsandboxed (Council `t_0003`) is declined: `"never"` per carrier is that opt-in, ratified once (D5).
2. **Per carrier, decided by a probe** (P14, slice S3's first step, written into section 6 before the code): Claude Code (its sandbox settings, passed through the launch's `--settings`), Codex (`--sandbox workspace-write`), agy and Copilot (whether they have one). For each: which of the carrier's tools it covers (shell only, or file tools too), what it does when it cannot start (refuse, or fall back to running unsandboxed), and its network policy.
3. **The receipt records evidence, not intent:** `on` only when the launch's own denial check passed (a write outside the worktree and a read of `<home>/run/` refused, inside the sandbox); `requested` when the flag was passed but no check ran; `none` when the carrier has no sandbox; `off` when disabled. A carrier whose sandbox falls back silently counts as `requested` at best.
4. **When it is not on**, an unattended seat of that carrier still runs as today and its receipt says so; the doctor lists those carriers. The worktree, scratch directory and Delphi's bridge must stay reachable inside the sandbox, or the carrier is `none`.
5. **A carrier's sandbox satisfies nothing in the charter.** It never stands in for the OS sandbox of §5.5 (approval of unsandboxed execution is unchanged), §5.12's verified sandbox, or spec 145's refusal of tainted execution outside Delphi's OS sandbox (145-A1 item 1), which are all unchanged. It is defence in depth for unattended seats, as section 2 item 5.5 says.

### 4.4 The fixed reminder (slice C)

`specs/085`'s reminder tells every seat its limits include "the sandbox". A harness seat's own shell does not run in Delphi's sandbox (`crates/delphi-engine/src/harness_run.rs:497`). The reminder names what holds for that seat: the sandbox for Delphi's own `shell` tool, the carrier's own sandbox where S3 turned it on, approval cards otherwise.

## 5. Aligning the other specs (slices W and R)

### 5.1 Slice W: wording

Each affected spec gets a short note in place, citing this spec's section 2, never a rewrite of its design and never a blanket note. **Each check is classified first**, by who it faces: (a) a process with the operator's own reach: a **confirmation** (section 2 item 3); (b) an agent that has only Delphi's tools: a **broker boundary**, kept and named as one (item 2); (c) input that is not the operator: a **boundary** (item 5.2). Most checks below face both (a) and (b): the note then says it is a boundary for Delphi-mediated agents and a confirmation against the operator's own reach. Four kinds of note:

1. **Checks a same-user process can pass** (a typed `yes` or word, a terminal check, console scope, a not-in-a-seat check), classified as above: `specs/005` §2.1 and test 13, `005d` §2, `010` §4 item 9, `024` §3.7, `025` §10.3, `027` (`TtyApprover`), `031` L2b and L5, `044` §6.1, `055` §11.1, `058` §7.4 and §14, `061` §6, `062` §8.3, `069` §1, §2, `074` §3, `075` §2.2, `093` §9 J, `100` §7.3, `102` §7 item 10, `108` §8, `119` §11, `129` §2 principle 3.
2. **"Agents cannot read or write this" holds for agents with only Delphi's tools (a broker boundary), not for a process with the operator's reach:** `001` §2.2, `011` §3.3 and §3.5, `012` §7, `024` §3.7.1, `039` §2, `040` (labelled set; §21.2; §21.6 "tamper-evidence against agents" becomes **detection, not prevention**, operator 2026-12-01), `070` §3, `072` §1.1 and §6.2, `092` TA-3, `098` §12.1, `101` §3 item 4, `102` §3.4.
3. **Host agents:** `077` §2 ("cannot … execute unsandboxed shell commands") and `121` §5 item 8 say host agents act with the operator's reach.
4. **Facts that are false today, corrected:** `061` §7 (a harness seat's own shell is not switched off for a Builder), `135` §14.7 rule 2 (native shell calls through the gate do not run in the sandbox), `005` §2.1 ("every sandbox profile denies `run/**`" holds for Delphi's own sandbox, not for harness seats), `008` §4 (a subscription harness is not limited to its provider's hosts), `002` §5 (the stale `--permission-prompt-tool` name).

The full list with line numbers is the impact review of 2026-12-01 (section 10), kept in the tracker for slice W. A spec on the list that is changed by another pull request first keeps its note for that pull request.

### 5.2 Slice R: spec 129's arming is retired

**Arming is retired everywhere in `specs/129`** (operator, 2026-12-01: "retire it"): §6 item 8 (armed sessions), §6 item 9 (the presence proof: `delphi app arm` with a typed `yes`, then a daemon dialog), §9 item 11, §10 item 3, OD-9, and slices S4 (as far as it arms) and S4a (the dialog probe), whose tracker rows become `superseded`. Kept from 129: the card's text-hash code, its origin and the digest. Cut: the hourly accept limit, which existed only to ration an armed session. Under section 2, accepting a lesson in the paired app is one click, as in the console; what protects later agents is §4's taint and review, unchanged. §6 item 8's limits are restated as section 2's stated limit.

**Trim 1: the operator's own typed lesson is accepted on creation** (operator, 2026-12-01: "yes trim as suggested"; narrowed on the architect's review, t_0006). A lesson the operator gives through an **explicit daemon command** at the console (`/teach <role> <text>`, or `delphi learn teach`), whose typed bytes are stored as the lesson text with no model rewriting, is created accepted at `user_ratified`, in **workspace scope** by default, and starts its probation at once. The lesson list shows its origin (`typed by the operator`) and the stored text beside one-click unteach. Anything else (free chat that asks a role to "remember" something, an agent's draft, research, a page, a bundle) makes a card under 129 §6 items 3 to 5 and needs the operator's one accept. An app composer for typed lessons is not added here: it reverses 129 OD-8, needs its own method and grant, and belongs to spec 138a.

**Trim 2: accept in a host's chat. Cut** (operator, 2026-12-01: "for trim 2 i meant to follow [the architect]'s recommendation", following the architect's review t_0006). `specs/129` §2's "no accept in a host's chat" stands: a host drafts the card, and the operator accepts it with one click in the app or console. The reason, from the architect (P0): The architect's objection: the accept goes **through Delphi's broker**, so a host, even one with no shell (a chat host reaching Delphi only through MCP), would declare its own reported text `user_ratified`. That is exactly what section 2 item 2 keeps as a boundary and GOVERNANCE §4.3 forbids ("taint is computed, never declared"); parity does not cover it, because the grant is Delphi's, not the host's own reach. "Drawn from that turn" cannot be checked by the daemon (`specs/104` §8; 129 §3 and §14 found no model-independent proof), and probation only counts uses. Trim 1 covers the operator's own words without it.

### 5.3 What the other dependencies keep

The specs that start daemons or read the daemon's environment coordinate with S1 and S2 as built: `005` (the auto-spawn's lock descriptor), `006` and `059` (update's restart), `016` (`delphi run`'s token over the spawn pipe moves to the socket hello), `083`, `130` and `136` (the "start it" command becomes `delphi daemon start`), `092` (keeps the direct path, 4.2 item 7), `093` (new spawn-site entries), `009`, `020`, `021`, `037`, `045` (credentials and `PATH`).

## 6. Observed premises (2026-12-01, macOS 26.6.2, Apple silicon)

| # | Question | Result |
| :-- | :-- | :-- |
| P1 | Is a job started by `launchctl bootstrap gui/<uid> <plist outside LaunchAgents>` its own process, outside the terminal's tree? | **Yes.** An unsigned probe binary reported `parent=/sbin/launchd` and itself as its responsible process; from the session's shell the same binary was attributed to `Terminal.app`. The job was booted out cleanly. |
| P1b | What environment does that job get? | 11 variables; `PATH=/usr/bin:/bin:/usr/sbin:/sbin`; none of the shell's own variables. A service-started daemon cannot find `claude` or `agy` without 4.1 item 2. |
| P14 | Which carriers have a native sandbox Delphi can switch on, and does the worktree, scratch and bridge stay reachable in it? | **Read from the installed CLIs, not run** (slice S3, 2026-12-03; no carrier was launched against the operator's accounts). **Claude Code 2.1.334:** a `sandbox` block in the `--settings` JSON Delphi already passes (`enabled`, `failIfUnavailable`, `autoAllowBashIfSandboxed`, `allowUnsandboxedCommands`, `filesystem.denyRead`, `filesystem.allowWrite`, `network.*`, all named in the binary). It covers the `Bash` tool only; the file tools stay under Delphi's permission bridge. With `failIfUnavailable` it refuses to start rather than run unsandboxed ("Refusing to start without a working sandbox"). Writes are allowed in the working directory, plus `allowWrite` (the seat's scratch); MCP servers (Delphi's bridge) are started by the CLI outside the Bash sandbox, so the bridge stays reachable. Network: the carrier's own default, not set by Delphi. Delphi sets `autoAllowBashIfSandboxed = false` so every command still reaches Delphi's gate, and `allowUnsandboxedCommands = false` so a command cannot ask to leave it. **agy:** `--sandbox` ("terminal restrictions"): shell only; its read and write limits and its fallback are not documented and cannot name `<home>/run/`, so an agy seat is `requested` at best. **Codex:** every seat is already `--sandbox read-only` with its shell switched off (`specs/047`), whatever the setting: `requested`, never widened. **Copilot:** its sandbox is set only interactively (`/sandbox`) and Delphi's Copilot seats have no shell tool for it to cover: `none`. The denial check is built for Claude Code only (section 4.3 item 3); a live run per carrier is by hand (section 10). |
| P15 | `systemd-run --user` and `setsid` on Linux, each separately, including the environment each passes | **Not run** (no Linux machine in this session). |
| P16 | A launchd-started daemon: a project in `~/Documents`; a keychain read after the `delphi` binary is updated; a start over SSH or with no GUI session | **Open**: before S2b merges (4.2 item 9). |

Revisions 1-2's probes of Delphi's own seatbelt profile (P2-P4, P10-P13) are kept in this spec's git history; nothing here relies on them.

## 7. Slices

| Slice | Criteria closed | Files | Lines (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| S0 | this spec | this file, tracker | — | — | — |
| G | AC-1 | `GOVERNANCE.md`, `ratified.lock` by the operator | 15 | S0 | the operator's ratification (gate path; the operator merges at a terminal) |
| B | AC-17 | tests only: the broker boundary of section 2 item 2 | 150 | S0 | — |
| W | AC-2 | about forty spec files, `compiled/` | 250 (text) | G ratified | — |
| R | AC-3, AC-19 | `specs/129` text and tracker; trim 1's `/teach` and `delphi learn teach` storing typed bytes accepted on creation | 150 | G ratified | — |
| C | AC-4 | `specs/085` text and the reminder string in code, its test | 40 | S0 | — |
| K | AC-20 | console answers bound to workspace, card, exact action hash and expiry; `context/invariant-enforcement.md` row | 120 | S0 | — |
| S1 | AC-5 to AC-7 | `spawn.rs` (an explicit daemon environment, not `granted_env`; helpers sanitized from the first launch), `config.rs`, `config.schema.json`, `docs/reference/config.md`, `doctor`, `init` | 300 | S0 | — |
| S2a | AC-8 (direct start), AC-9, AC-10, AC-18 | `core_main.rs` (lock by path, readiness with the attempt id, the attempt secret), the handoff file, `spawn.rs` | 300 | S1 | — |
| S2b | AC-8 (each backend), AC-11 to AC-14 | `delphi daemon start`, the three backends, the handoff file, update restart, `delphi mcp` auto-start, `CMDS` and the generated reference, `spawn_sites.toml` | 400 | S2a | P16; gate file: the operator merges at a terminal |
| S3 | AC-15, AC-16 | P14 written into section 6; `[harness.<cli>] native_sandbox`; launch flags and the denial check per carrier; receipts | 250 | S0 | P14 |

S2b exceeds the 300-line guidance (spec 133 §2.3) because the three backends share one rollback and one test harness; it may split by backend (`S2b-mac`, `S2b-linux`) if review prefers. W and R are text only, carry this spec's trailer, and wait for G's ratification so that the notes cite charter text in force.

## 8. Acceptance criteria

1. **AC-1:** `GOVERNANCE.md` §5.4 and §5.13 carry section 3's text, ratified (`ratified.lock` updated).
2. **AC-2:** every spec listed in 5.1 carries its note, citing `specs/137` §2, and `delphi lint` passes; the four corrected facts of 5.1 item 4 match the code they describe.
3. **AC-3:** every arming clause of `specs/129` listed in 5.2 is marked retired with the operator's words; S4a's tracker state is `superseded` (and S4's arming part); the hourly accept limit is gone and the text-hash code, origin and digest remain; nothing in code calls an arming step.
4. **AC-4:** the reminder text says which boundary holds for which seat, and its test fails if it claims the sandbox for a harness seat's own shell.
5. **AC-5:** a daemon started with `FOO_TOKEN=x` and `DYLD_INSERT_LIBRARIES=y` in the launcher's environment has neither, and has no `DELPHI_AUTHORIZED_RUN`; nor does any helper the starter launches before the daemon; with an endpoint whose credential is `env:FOO_TOKEN` it has `FOO_TOKEN`, and so does that endpoint's seat and no other seat; a reserved name in `env_pass` is a config error naming it; a start with no terminal that lacks a named credential starts, and the doctor and the endpoint's status name the missing variable. (Per backend: AC-11.)
6. **AC-6:** `[daemon] env_pass` passes exactly the listed names, and only once ratified.
7. **AC-7:** the daemon's `PATH` is the ratified `[daemon] path`, else the starting process's `PATH` plus the recorded harness directories, else (no `PATH` at all) the fixed list plus those directories; a ratified `env_allow` name and a non-reserved `DELPHI_*` setting pass without `env_pass`; an endpoint naming a new `env:` variable, ratified at a console while the daemon runs, works without a restart and the value appears in no file or log (137-A1); a recorded path that is missing or not executable is a doctor error naming the key; a real build (`cargo build` of a fixture crate) and a script-based CLI run from a seat with the recorded `PATH`.
8. **AC-8:** no plist, unit, argument list or log line written by a start contains a value passed under 4.1 item 3 or the attempt secret (a test greps them for a synthetic credential); the handoff file is gone after the daemon reads it, and one left by a crashed attempt is removed by the next start. (Per backend: AC-11.)
9. **AC-9:** a daemon started with no inherited descriptor takes the workspace lock by path; two concurrent starts for one workspace leave one daemon, and the loser exits with status 4, touching neither the winner's sockets nor its presence file.
10. **AC-10:** readiness is a presence file and a socket hello carrying the attempt id; a stale presence file is not taken as ready.
11. **AC-11:** `delphi daemon start` on macOS starts the daemon as a launchd job outside the terminal's tree (its parent is `launchd`), with the plist in `<home>/run/` mode 0600 and nothing in `~/Library/LaunchAgents`; on Linux under `systemd --user` and through `setsid`, each tested separately, each in its own session; AC-5 and AC-8 hold on each backend; P16's cases end in their defined fallback or refusal.
12. **AC-12:** every start path (launcher, `daemon start|restart`, update restart, `delphi mcp` auto-start) uses the starter; a source test fails if a new call to the direct spawn appears outside spec 092's path.
13. **AC-13:** a failed attempt removes only its own job, plist or unit and handoff file, leaves a running daemon of the same workspace untouched (including one started by a later attempt while the failed one timed out), prints the reason and log path, and exits non-zero; an old-version and a new-version daemon for one workspace never run together.
14. **AC-14:** `started_from` and the attempt id are in the presence file; a pre-137 daemon shows `unknown`; `delphi update`'s restart replaces it with a service-started one.
15. **AC-15:** with `native_sandbox = "unattended"`, an unattended seat (each kind in 4.3 item 1) of each carrier that has a native sandbox starts with it requested, and an interactive seat does not; `"always"` and `"never"` do as named; the receipt records `on` only after the denial check passed, else `requested`, `none` or `off`.
16. **AC-16:** inside the carrier's sandbox the seat reads and writes its worktree and scratch and reaches Delphi's bridge, and is refused a write outside the worktree and a read of `<home>/run/` (a stand-in in CI; one live run per carrier, recorded in the tracker).
17. **AC-17 (the broker boundary):** an agent with only Delphi's tools cannot, through any Delphi tool, the bridge or its token: answer its own card, ratify, raise a span's taint, write a never-writable path, or obtain a console or app token; a queued job resumed after a daemon restart keeps its inputs' lowest taint; approving a card does not raise the taint of the inputs behind it.
18. **AC-18:** the attempt secret is accepted in exactly one `hello`, within the start timeout, and only by the daemon of that attempt; the attempt id alone gets nothing; a terminal launcher attaches through the TTY challenge as before; `delphi mcp`'s auto-start ends on the host socket and never holds a console token.
19. **AC-19 (trim 1):** a lesson given by `/teach` or `delphi learn teach` is stored with exactly the typed bytes, accepted at `user_ratified` in workspace scope, on probation, listed as `typed by the operator` with one-click unteach; a lesson asked for in free chat, or drafted by an agent, makes a card that is not accepted until the operator accepts it; no host call creates an accepted lesson.
20. **AC-20 (console binding):** a console answer carries the card id, the workspace and the hash of the exact action it approves; it is refused when the card has expired, was already answered, belongs to another workspace, or when the action changed since the card was raised (a changed target or argument); exactly one answer commits.

## 9. Verification plan

| Criterion | How |
| :-- | :-- |
| AC-1 | `delphi lint` (the charter excerpt test), the operator's ratification |
| AC-2, AC-3 | `delphi lint`; `cargo test -p delphi --test docs`; a reviewer reads the diff |
| AC-4 | the reminder's existing test, extended |
| AC-5 to AC-8 | `spawn.rs` and `config.rs` tests; a daemon e2e per backend reading its own environment; a grep of the job files and log |
| AC-9, AC-10, AC-13 | daemon e2e: two concurrent starts; a stand-in that never becomes ready beside a live daemon (`DaemonReaper`) |
| AC-11 | macOS CI: start, read the parent, `bootout`; Linux CI: `systemd-run --user` where the runner has a user manager, else `setsid` |
| AC-12 | a source test over the direct spawn's call sites |
| AC-14 | presence and update-restart tests |
| AC-15, AC-16 | launch-argument tests per carrier with a stand-in; the denial check; one live run per carrier |
| AC-17 | engine tests: a span with only Delphi's tools tries each act through the bridge and its token; a restart-and-resume test of a tainted queued job |
| AC-18 | daemon e2e: hello with the secret twice, after the timeout, with the attempt id only, and from a second attempt; `delphi mcp` auto-start's scope |
| AC-19 | learning tests: typed bytes stored verbatim; free-chat and agent drafts make cards; a host call cannot create an accepted lesson |
| AC-20 | approval tests: stale, duplicate, other-workspace and changed-action answers refused; one commit under concurrent answers |

The console's answers gain the full binding of section 2 item 4 in slice K (AC-20); the **app**'s are tested where the app gains its answer method, in spec 138a, against the same check.

## 10. What is not verified

- **P14** was read from the installed CLIs, not run: no live denial check of any carrier on the operator's machine; **P15** (section 6).
- **Whether every confirmation in the code is labelled honestly** after W: W changes spec text; user-facing strings that call a confirmation a security check are found and fixed as they are met, not swept in this spec.
- **The cost of the posture is not measured.** Spec 138a's friction telemetry (E7) is where it shows.
- **The impact review** (2026-12-01) read about 130 of 149 specs in full and about 20 by targeted search (mostly `specs/106` to `specs/144`); slice W re-reads each spec it changes.

## 11. Decisions for the operator

| # | Decision | Answer |
| :-- | :-- | :-- |
| D1 | The parity posture (section 2) | **Yes**, 2026-12-01 ("i like your plan and your pushback … removing security theater and making delphi more effective") |
| D2 | Retire `specs/129`'s arming (5.2) | **Yes**, 2026-12-01 ("retire it") |
| D3 | The charter change (section 3) | the operator merges slice G "when ready" (2026-12-01) |
| D4 | Xenia signing keys | **stay a file**, signing behind its existing confirmation (2026-12-01: "keep the key and make it a file still") |
| D5 | The carrier's own sandbox for unattended seats (4.3) | **Yes**, 2026-12-01 ("sounds good") |
| D6 | `specs/040` §21.6 becomes detection, not prevention | **Yes**, 2026-12-01 ("agree") |
| D7 | `native_sandbox` defaults to `"unattended"` | recommended; reversible |
| D8 | Credentials named by a ratified endpoint pass without an `env_pass` entry | recommended; reversible |
| D10 | Trim 1: a lesson the operator types through an explicit command is accepted on creation (5.2) | **Yes**, 2026-12-01 ("yes trim as suggested"); narrowed to explicit daemon commands storing typed bytes, workspace scope, on the architect's review (t_0006) |
| D11 | Trim 2: accept in a host's chat for the operator's own words (5.2) | **Cut**, 2026-12-01 ("for trim 2 i meant to follow [the architect]'s recommendation"), on the architect's P0 (t_0006); §4.3 unchanged |
| D13 | Amendment 137-A1 to §4.1: the starter's `PATH` when none is ratified; already-named variables pass; a credential named at ratify time is handed over by the console | **Yes**, 2026-12-01 ("approve 137 4.1"), after the S1 builder found that the stricter text broke runtime ratification (8 e2e tests) and upgrades |
| D12 | `specs/136` OD-7: the driver seat is owned by a console instance plus a generation, one connection per role | **Yes**, 2026-12-01 ("yes") |
| D9 | Approval of the spec | **approved** 2026-12-01 ("yes both 137 ans 136 are approved"), with a Council review on the record requested ("get the council opinions on both … i likely won't change course"); revision 4 adds the review's corrections, which keep the posture |

## 12. Review

- **Revisions 1-2**, Panels `t_0001` and `t_0002` (2026-12-01; architect on Claude, red-team on OpenAI through Copilot; the Gemini strategist abstained both times, "Broken pipe"): both escalated with P0s against local confinement and arming. Records in the operator's Delphi home: `missions/host-0d4e33d74b032f73/councils/001-…` and `002-…`. Revision 3 does not answer them point by point: it removes the design they reviewed, by the operator's choice of posture (D1). What they found that still applies is kept: credentials out of job files and logs, loader variables never passed, attempt-bound readiness and rollback, unattended seats (S3).
- **Revision 3, Council `t_0003`** (2026-12-01, after the operator's approval, at the operator's request; architect on Claude, red-team on OpenAI through Copilot, the Gemini strategist abstained again, "Broken pipe"; record `missions/host-0d4e33d74b032f73/councils/003-…`). Both seats kept the parity premise and asked for the same correction of reach. Escalated with 8 P0s whose two option labels "differ in no clear way". Revision 4 answers each:
  - *Parity stops at Delphi's broker* (both): section 2 items 1-3, §5.13's text, AC-17, and W's classification by who a check faces.
  - *§5.4 has no locality limit; bind answers* (both): §5.4 and section 2 item 4 (this machine, the operator's own OS user; off-machine answers are relay answers; bound to workspace, card, action, expiry). The app's binding test moves to 138a.
  - *The console token after the readiness pipe goes* (architect, verified at `spawn.rs:307-324`): 4.2 item 4, the attempt secret; AC-18.
  - *S3 proves intent, not confinement* (both): 4.3 items 2-5 (`on` only with a denial check; `requested` otherwise; never satisfies §5.5, §5.12 or spec 145); AC-15, AC-16.
  - *§5.13 must list what it leaves enforced* (architect): §5.13 names §4, §5.1, §5.5, §5.7, §5.9 to §5.12; "undo is preferred to asking" is out of the charter.
  - P1s taken: not reusing `granted_env` (it sets `DELPHI_AUTHORIZED_RUN=1`, verified at `spawn.rs:182`); a ratified tool `PATH` and a real-build test; reserved names; helpers sanitized from the first launch; crash cleanup of handoff files; serialized launchers and attempt-owned rollback; lock continuity across upgrades; per-backend checks moved to S2b and Linux backends tested separately; P16 (protected folders, keychain after update, SSH and no-GUI); W and R after G; non-operator inputs (loopback Host and Origin, other OS users, imported bundles) and queued work in section 2 item 5.
- **Revision 5, the architect's final review** (Delphi help `t_0006`, 2026-12-01, at the operator's request: "consult [the architect] for any refinements as we finalize"; read the texts and the Council records, ran nothing). Applied: arming retired everywhere in 129, keeping its text-hash code, origin and digest and cutting the hourly limit (5.2); trim 1 narrowed to explicit commands storing typed bytes, workspace scope, no app composer (5.2, AC-19); `delphi mcp`'s auto-start gets no console token (4.2 item 4, AC-18); the handoff file and AC-8 moved to S2a and S2b, helper sanitizing and missing credentials tested (AC-5); console answers bound to the exact action and expiry in a new slice K with its enforcement-map row (AC-20); every seat but the interactive one sandboxed under `"unattended"`, with no attached-client detection, and the red-team's per-run opt-in declined (4.3 item 1); the lock loser exits 4 (4.2 item 3, AC-9). Its P0 to cut trim 2 was accepted by the operator (D11).
- **Still needed:** the operator's ratification of slice G.

## 13. Amendment 137-A2 (approved 2026-12-23): Delphi keeps itself running, and the host never talks about a daemon

**Status: approved** by the operator on 2026-12-23 (PR #1432, at `7247f6855`), in their words: "yes, approve [the amendment of specs/151 in PR #1429] and 137-A2 as written". They answered a question that asked for approval as written, accepting the outside reads as the required review and leaving unused projects running for now (OD-A2-1 (a)). `reviewed_by`: none; the reads are in §13.11.

**The operator's words (2026-12-23, verbatim):** "if we're spawning multiple daemons (and i question that) then it should be invisible to the operator in the app or in the host"; and, to the proposal to start it at login after asking once, "yes hide it in the host by default. don't ask. no one expects it to work like a daemon per project though i know why we built it that way."

**Amends:** §4.2's table (it gains the keeper; a project's own job stays as it is), §4.1 item 6, §4.2 items 2 and 4, AC-12 and AC-18 where they name an auto-start by `delphi mcp` (withdrawn), AC-11 where it says nothing is in `~/Library/LaunchAgents` (now: nothing but the keeper's file), and `specs/154` §3.2's words and its AC-D1a. K4 edits both specs' marked places in its own pull request, under this amendment. `specs/154` OD-2 stays: no host tool starts Delphi.

### 13.1 The problem

After a restart of the computer, or a crash, no daemon runs. The first Delphi tool a coding tool calls then answers `daemon_not_running` and asks the operator to type `delphi daemon start --workspace <name>`. The operator thinks in projects and did nothing to stop one.

This spec also contradicts `specs/154`: §4.1 item 6 and §4.2 items 2 and 4 speak of `delphi mcp`'s auto-start, and 154 OD-2 forbids it. 154 is the later decision and the code follows it. The mentions here are withdrawn.

**The principle.** The operator, 2026-12-23, verbatim: "consder the normalization of multiple daemons part of delphi's core job, not unlike a browser manages tabs. probably a pattern worth thinking about and remembering". A browser runs a process for each tab and nobody manages them. For Delphi, that means:

| A browser | Delphi | Where |
| :-- | :-- | :-- |
| you open a page, not a process | you pick a project; its process is Delphi's to start | `specs/151` §14.6 |
| your tabs are there after a restart | your projects run after login | §13.2 item 1 |
| a crashed tab says so, offers Reload, and the others go on | a crash stays in its project, is repaired, and is said when it cannot be | §13.2 item 2 |
| permissions are the browser's, not a process's | one set of app permissions | `specs/151` §14.7 |
| an unused tab is put to sleep and wakes when you return | not built here | §13.9 OD-A2-1 |

A later change that would make the operator start, stop, name, count or repair a process is measured against this table first.

### 13.2 Kept running

1. **One keeper for each home.** `delphi daemon keep` is a small process that the operating system starts at login and starts again if it ends. It starts each project through the one starter (§4.2), so every start is a fresh attempt with its own id and handoff file. It holds a lock, so a second one ends at once. It reads no key, opens no socket, talks to no model and answers nobody.
   - It keeps running every workspace that was started deliberately (at a terminal or from the app) after this amendment's release, and is not marked stopped (item 4). A project last used before that release joins at its next start, so an update wakes no old one.
   - It starts them side by side, two at a time, and gives each 30 seconds, so one that hangs on a protected folder or a keychain question does not hold up the rest. It marks a project "starting" when its turn comes. At 30 seconds it ends that attempt, clears the mark, and counts a failed start.
   - macOS: one file in `~/Library/LaunchAgents` (0600, `RunAtLoad`, `KeepAlive`), with the program, its arguments and the log path only. Each project's own job file stays in `<home>/run/` with no `KeepAlive`, as today.
   - Linux with a user systemd: one enabled user unit with `Restart=always`. It runs after the operator logs in; it does not turn on lingering.
   - Linux without one: no keeper. The operator starts Delphi as today, and §13.4's words apply.
2. **After a crash.** When a project's workspace lock is free, no start is under way, and it is marked neither stopped nor `crashed`, the keeper starts it again, at most three times in ten minutes. At the next crash or failed start in that time it leaves the project down and writes `crashed` in its presence file. The count is kept in `<home>/run/`, so a new keeper goes on with it. The app then says "stopped unexpectedly" (`specs/151` §14.6), and a host tool answers `daemon_not_running`, never that Delphi is running. Only the keeper's starts count. A deliberate start or an update clears the mark and the count; time alone does not clear the mark. The system never relaunches a project's daemon itself: its handoff file is gone after one read (§4.1 item 5), so the relaunch would be refused.
3. **Work does not resume by itself.** A daemon started at login or after a crash leaves unfinished tasks paused behind the present restart banner (`specs/138b` P6). A timer that came due while Delphi was down (`specs/017`) waits there too, and so does work that was queued but not begun, because a role can set one and nobody may be at the computer; a timer due later fires as today. It holds the grants, guards and ratified settings of any other start, and the keeper receives no console token.
4. **Stopped stays stopped.** `delphi daemon stop` first marks the workspace stopped in `<home>/run/`, under its start lock, and then ends the daemon. The starter, when the keeper calls it, reads both marks inside its own hold of that lock, so nothing can start in between. Stop waits for the lock, up to the start's time limit, where another starter would exit with status 4. An update, a restart command or an authorized run (§4.2 item 8) holds the start lock until it is done, so the keeper never races it. The next deliberate start (`delphi`, `delphi daemon start`, a pick in the app) clears the mark.
5. **When the login item is made.** By default, with no question: by the installer, by `delphi update`, and by the first start at a terminal or from the app. It is loaded at once, not at the next login. One plain line says so: "Delphi will keep running in the background, with any relay and timers you set up. `delphi daemon at-login off` turns this off." macOS shows its own notice as well.
   - A daemon, a seat and `delphi mcp` never make, change or remove it.
   - Only the operator's own home (`~/.delphi`) gets one by default, and only from the installed `delphi`. Any other home, a build from a worktree or `target/`, an authorized run's fresh home and every test get none. `delphi daemon at-login on --home <dir>` makes one for another home on purpose, in a file of its own name. Where it can't be loaded at once (a start over SSH), it says so and loads at the next login.
   - The seats' sandbox denies writes to every place a login starts programs from: `~/Library/LaunchAgents` on macOS; on Linux `~/.config/systemd`, `~/.local/share/systemd`, `~/.config/autostart`, and the same folders under `XDG_CONFIG_HOME` and `XDG_DATA_HOME`.
   - `off` removes the item and is remembered: no update, installer or start puts it back. `on` makes it again. Delphi's documented removal steps gain the line that removes it.
6. **An update** stops and starts each daemon as today. The login item names the installed `delphi` by its stable path, so an update does not rewrite it. The update also ends the running keeper, and the system starts the new one. A project whose daemon ran when the update began counts as used since the release.

### 13.3 Keys that live in a terminal

A daemon started at login has none of the shell's variables, so an endpoint whose credential is `env:NAME` has no key. Started from a terminal today, it has. Without a remedy this amendment would break those endpoints at every login.

1. Such a daemon starts and marks that endpoint "waiting for its key". Work goes to another endpoint as it does when one is down, and the receipt, the Council's ruling and the app each say so, so that a review meant for two model families never quietly runs on one. When no other endpoint can serve the call, it fails at once and says: "<endpoint> is waiting for its key. Open `delphi` in a terminal once, or keep the key in the keychain."
2. **The handover.** When the operator opens Delphi at a terminal (bare `delphi` or `delphi chat`), the console attaches through the terminal challenge of §4.2 item 4, as it can today to a daemon it did not start. It then passes the values of the `env:NAME` credentials the ratified configuration names and the daemon lacks (never a reserved name, §4.1 item 4), by 137-A1's path: over the console socket, in memory only, never written or logged. The daemon keeps them in its table of handed keys, not in its process environment. A variable that is unset or empty is passed over. It prints their names.
   - Commands that only read (`status`, `doctor`, `specs` and the like) hand over nothing.
   - `delphi daemon keys` does the same on purpose. It replaces a value the daemon holds, for a changed key, and `--all` does it for every running project of the home, printing each project and name it changed.
   - After a crash the key is gone again, and the endpoint waits again.
3. `delphi doctor` and Settings name the endpoint and recommend `keychain:`, which needs no terminal.
4. Setup proposes `keychain:` for a new key, with `env:` still allowed.

### 13.4 What the host says

1. **A tool called while Delphi starts** waits for it before it answers: up to 30 seconds while the project's start lock is held, and up to 15 while the keeper runs and the project is one it will start or start again. Otherwise it answers at once. When nobody answers and the workspace lock is free, the answer is `daemon_not_running`, whatever an old presence file says; `daemon_unreachable` is only for a daemon that holds the lock. It starts nothing itself.
2. **The words.** The two-line shape and the three slugs of `specs/154` §3 stay, because programs read them. What a person reads changes:
   - `daemon_not_running`, line 1 after the slug: "Delphi isn't running for <project>, so nothing was recorded. Roles, skills, specs and memory still work." `next`: "Ask the operator to open <project> in the Delphi app, or to run `delphi` in the project's folder."
   - `daemon_unreachable`: "Delphi is running but didn't accept the connection. Nothing was sent." `next`: "Try once more; if it keeps happening, ask the operator to run `delphi doctor`."
   - `daemon_no_answer`: its sentences stay; they do not name the daemon.
   - `run_by` and `starts_daemon: false` stay.
3. This changes `specs/154` AC-D1a, which holds line 1 to the old sentence byte for byte. The slug stays its first word, so a host that matches the prefix keeps working. The release notes say that line 1 changed.
4. The guide, the plugin's skills and the tool descriptions say "Delphi", not "the daemon", where a person reads them.

### 13.5 Authority

- **What changes:** a process that acts with the operator's accounts exists from login on, without a command that day. The operator chose this as the default on 2026-12-23, for every install.
- **What does not:** no agent, seat, host tool or message can start one, make the login item or clear a stopped mark through a Delphi tool. An agent with its own shell can run `delphi daemon start` today, and still can (§2).
- A configured relay listens whenever the daemon runs, and timers not yet due keep their time, so both now run from login. The line of §13.2 item 5 and the release notes say so.

### 13.6 Slices

| Slice | What | Depends on |
| :-- | :-- | :-- |
| K1 | the keeper, its limit and lock, the stopped mark | approval |
| K2 | the login item on macOS and Linux, `delphi daemon at-login on|off`, the installer and update | K1, K3 |
| K3 | the terminal hands over missing keys; the endpoint's "waiting" state; doctor and Settings | approval |
| K4 | the host's wait and words, the guide and skills | approval |

K3 comes before K2, so that no release starts daemons at login that have lost their keys.

### 13.7 Acceptance criteria

- **AC-A2-1.** A daemon killed by a signal is back within 30 seconds and its unfinished task and an overdue timer wait at the banner, having called no model. After the fourth crash in ten minutes it stays down, also an hour later and under a new keeper, its presence file says `crashed`, and a host tool answers `daemon_not_running` with §13.4's words.
- **AC-A2-2.** After `delphi daemon stop`, the keeper does not start it, also when the stop and the keeper's look run together, and after a new login. `delphi daemon start` starts it and clears the mark.
- **AC-A2-3.** The keeper starts two projects of a home, skips a stopped one, one never started and one last started before this release, and starts none twice. A second keeper ends. Killing the keeper leaves the projects running.
- **AC-A2-4.** The login file and unit hold no variable's value and no secret. A home other than `~/.delphi`, a build under `target/`, a seat and `delphi mcp` leave no login item: with an injected install path and a stand-in for the system's service manager, the default case writes one, and each exclusion by itself writes none. Another home's item does not replace the first.
- **AC-A2-5.** After `at-login off`, an update, the installer and a start at a terminal each leave it off.
- **AC-A2-6.** With an `env:` endpoint and a daemon started with an empty environment: the endpoint is "waiting for its key", another endpoint serves, the receipt says which family was missing; `delphi doctor` hands nothing over; the next `delphi chat` hands the key over, and the endpoint serves. `delphi daemon keys` replaces a wrong value. The value is in no file or log. The same message is refused on the host, app and narrator sockets, and on the console socket without the terminal challenge. An empty variable replaces nothing.
- **AC-A2-7.** A host tool called during a start gets its answer from the started daemon. With no keeper and none starting, it answers `daemon_not_running` at once, also when a crash left a presence file behind. No path in the MCP process starts one (`specs/154` AC-D1d still passes).
- **AC-A2-8.** What a person reads in the three host answers does not contain "daemon", apart from the slug, and each command in backticks in a `next` runs through the real command line's parser.
- **AC-A2-9 (live, on macOS and on Linux with systemd).** Log out and in: with no command typed, a host tool that needs the daemon answers from each project used since the release, and a question to a model whose key is in the keychain is answered. An endpoint whose key lives in a terminal says that it waits.

### 13.8 Simpler Alternative Considered

- **Let the host tool start it.** One change in one place, and nothing runs until it is wanted. It lets any tool call, from any agent, bring the operator's accounts to life, which `specs/154` OD-2 refused, and it passes the host's environment on. Rejected.
- **Change the words only.** The operator would still have to type a command after every restart. Rejected; it is what K4 alone gives, and K4 may ship first.
- **One process for all projects.** `specs/151` OD-11: a rewrite of the core, and it would still need to start at login. Not now.

### 13.9 Decision for the operator

- **OD-A2-1: projects you have not used for a while. Answered: (a), 2026-12-23.** (a) Start them all (recommended now: 22 to 73 MB each was measured, and nothing new is needed). (b) Put them to sleep as a browser does, and wake one when the app or a host tool asks. The keeper is the place for it. Waking on a host tool's request is what `specs/154` OD-2 forbids, so it needs its own spec. Look at it when an operator has more than ten projects, or the measured memory hurts.

### 13.10 What is not verified

- Nothing here was built or tried. The memory of a running daemon was read once, on the operator's Mac on 2026-12-23: 22 MB for one with little in it, 73 MB for this project's.
- Whether a login item may read a project in `~/Documents`, `~/Desktop` or `~/Downloads` (§4.2 item 9's question) at login, before any window is open.
- How macOS words its notice for an unsigned program, and whether an update raises it again.
- Whether a daemon started before the first window opens can read a `keychain:` credential without a question on the screen.

### 13.11 Red-team read (2026-12-23)

One cross-family read (`gemini-4-carbon-medium`, `red-team` seat, t_0004) of commit `41489e9c5`: four P0, two P1, verdict "changes". The receipt says it is not eligible as a required review (the project's `REVIEW.md` differs by five lines from the ratified one). A second read followed.

| Finding | Answer |
| :-- | :-- |
| P0: old projects, timers and queued work wake at login | §13.2 items 1, 3 and 5: only projects started since the release; overdue timers and queued work wait at the banner. A timer not yet due still keeps its time, and a configured relay listens; the line at install says so |
| P0: the system's own restart meets a used handoff file; exit code 4 and a stop would loop | §13.2 items 1, 2 and 4: a keeper starts projects through the starter, and the stopped mark is written first |
| P0: the key handover had no token, could latch a wrong key, and hid a missing model family | §13.3 |
| P0: a test or another home could install a login item | §13.2 item 5 |
| P1: AC-A2-8 could not pass; ACs left unamended; protected folders and the keychain | AC-A2-8; the Amends line; §13.2 item 1's limit; §13.10 |
| P1: every criterion could pass with Delphi stopped or misreported | §13.2 item 2, §13.4 item 1, AC-A2-1, -3 and -9 |

**The second read** (same model and seat, t_0005, commit `13bfec478`): two P0, five P1, verdict "changes", with the same note on eligibility. All seven were taken. The text was revised after it and has not been read a third time.

| Finding | Answer |
| :-- | :-- |
| P0: other folders a Linux login starts programs from | §13.2 item 5 |
| P0: the handover's names, empty values and socket were too loose; no words when nothing else can serve | §13.3 items 1 and 2, AC-A2-6 |
| P1: a gap between reading the stopped mark and the start | §13.2 item 4: the starter reads it inside its own lock |
| P1: the crash limit was off by one and began again every ten minutes; a hung start was never ended | §13.2 items 1 and 2, AC-A2-1 |
| P1: an update left the old keeper running | §13.2 item 6 |
| P1: "off" could be undone; a second home replaced the first's item; AC-A2-4 could pass falsely | §13.2 item 5, AC-A2-4 and -5 |
| P1: a host tool waited, or said Delphi was running, when nothing was | §13.4 item 1, AC-A2-7 |
