---
id: pilot-daemon
title: The daemon
author: architect
timestamp: 2026-12-22T19:10:00Z
source_type: internal_generated
confidence: medium
source_mission: 2026-12-22-spec-consolidation-pilot
tags: [pilot, specs, daemon]
status: draft
note: Feasibility pilot. It grants no permission to build. Specs 005, 039, 104, 130, 136, 137, 154 and 155 remain the authority.
---

# The daemon

This text states what is true now under eight approved specs. Each rule ends with the source units it carries. "(approved, not built)" marks a rule that has approval and no code. Every rule from spec 155 is in that state. No other rule's build state is claimed here.

Terms:
- `<home>` is `DELPHI_HOME`, else `~/.delphi` [130/3.1#3].
- `<h>` is the workspace hash (D-1).
- **Console**: the operator's interactive client.
- **Host**: a coding tool that uses `delphi mcp`.
- **Seat**: an agent process that Delphi runs. The **driver seat** (section 8) is something else.
- **Own reach**: a shell, the operator's files, a terminal.

## 1. Identity and lock

**D-1.** `<h>` is the first 12 hex characters of the blake3 hash of the canonical workspace path (`realpath`). [005/2.1#2, 136/2#3]

**D-2.** Every daemon file is in `<home>/run/`: `<h>.lock`, `<h>.sock` (console), `<h>.narrator.sock`, `<h>.relay.sock`, `<h>.host.sock`, `<h>.app.sock`, `<h>.log` and the presence file `<h>.json`. [136/2#3, 005/2.1#13, 130/2#2]

**D-3.** One home and workspace path has at most one daemon. The daemon takes `<h>.lock` itself, by path, before it touches any socket, so a daemon that cannot lock never removes a live daemon's sockets or presence file. It holds the lock for its life. [136/1#2, 136/1#4, 136/3.1#2, 137/4.2#8, 005/2.1#6]

**D-4.** A second daemon for the same workspace exits with status 4 before it binds a socket. It does not touch the first daemon's sockets or presence file. A hand-started `__core` follows the same rule. [137/4.2#8, 137/8#10, 136/3.1#2, 136/3.1#3, 136/6#2]

**D-5.** Launchers for one workspace are serialized by a start lock beside the workspace lock. A launcher that waited tries the connect again before it starts anything, because a daemon may have started meanwhile. [137/4.2#8, 005/2.1#3, 005/2.1#4]

**D-6.** Only the holder of the workspace lock removes stale sockets and presence files, because a live daemon holds that lock and so none is live. A pid is informational and never proves that a daemon lives, so a recycled pid cannot block a start. [137/4.2#8, 005/2.1#5]

**D-7.** The lock file and its path do not change across an upgrade, so an old and a new daemon exclude each other. [137/4.2#8, 137/8#14]

**D-8.** The lock is a coordination rule. It is not a defence against a local agent, which runs as the operator and can stop or replace the daemon in other ways. [136/3.1#3, 136/4#2]

**D-9.** The same path under two homes gets two daemons. This gap is accepted. A lock inside the workspace is not used, because agents could write it, and the case needs one path under two homes. Revisit it if the case is seen. [136/2#6, 136/3.1#4, 136/1.1#5]

**D-10.** A daemon refused by the lock, and a launcher that finds a daemon it cannot attach to (no terminal, or a grant run), print one paragraph from one function in `crates/delphi-core/src/presence.rs` and exit non-zero:
`Delphi is already running for workspace "research" (pid 4121, since 09:14, started by launchd). Open it with: delphi --workspace research. Stop it with: delphi daemon stop --workspace research.`
The facts come from the presence file. The daemon that loses the lock prints the paragraph to its log. A grant run keeps its first clause, "an authorized run needs a daemon of its own", and adds the rest. The commands use D-52's selector. [136/3.1#5, 136/3.1#6, 136/3.1#7, 136/3.1#8, 136/3.1#10, 136/2#18]

**D-11.** When the presence file is missing or stale, the paragraph drops the pid, the time and `started_from`: `Delphi is already running for workspace "research" (no details yet). Open it with: … Stop it with: …`. It never reports a stale file's facts as live. [136/3.1#9]

## 2. Sockets, scopes and permissions

**D-12.** `<home>/run/` has mode 0700 and each socket 0600. The daemon also checks that the peer's user id equals its own (`SO_PEERCRED` or `getpeereid`). So no other OS user and no browser process can connect. [005/2.1#7, 130/5#5, 136/2#3]

**D-13.** The transport is JSON-RPC 2.0 over Unix sockets, plus an event stream. [005/2#2]

**D-14.** Every connection needs a capability token. The daemon closes one that presents none, so it gets no event, no snapshot and no Round 1 stream. A user-id check alone is not enough, because the operator's own scripts, harnesses and unsandboxed test runs share that id. Two exceptions exist: the scope-less readiness ping (D-28), and the app socket, where the app proves its key (`specs/120`). [005/2.1#10, 005/2.1#16, 137/4.2#9]

**D-15.** A console token is issued only to a client attached to an interactive terminal, by a TTY challenge, or once to the presenter of the attempt secret (D-27). An authorized run gets it over the spawn pipe. A token never travels in the environment or a file. See conflict C-2 for the other scopes. [005/2.1#10, 136/2#7, 137/4.2#9, 137/4.2#13]

**D-16.** Scopes. `console` allows privileged calls (`approval.resolve`, `/budget`, `/permissions`, ratification, `/rewind`) and reading. `narrator` is read-only, plus pause and inspect from Step 5. [005/2.1#11, 005/2.1#12]

**D-17.** The socket fixes the scope, whatever a client claims. A narrator token on the console socket, or a console token on the narrator socket, closes the connection without an answer. `auth.issue` on a socket issues only that socket's kind of token. The split stops accidental and UI-level escalation: a bug or a keybinding in a watching window cannot approve or start anything. It does not stop a hostile process of the same OS user. [005/2.1#13, 136/2#7]

**D-18.** The narrator socket answers a fixed list of read methods: `session.ping`, `events.subscribe`, `session.snapshot`, `observe.snapshot`, `observe.state`, `observe.diff`, `kb.search`, `usage.get`, `budget.get`, `approval.list`, `permissions.get`, `ratify.list`. It refuses every other name with `FORBIDDEN`, so a new mutating method is unreachable from it until someone adds it to the list on purpose. A test names the list and tries every mutating method. See C-9. [005/2.1#13]

**D-19.** The narrator sees what the console sees. Events leave the daemon already redacted. The Narrator strips terminal control sequences before it shows model text. It also sees live reasoning, which exists only in memory. [005/2.1#15]

**D-20.** While an unsandboxed (Amber) command runs, a new console or narrator attachment needs confirmation from an attached console. [005/2.1#18]

**D-21.** After a daemon restart, the token is issued again when the console reattaches through the terminal. Recovered approvals stay answerable. [005/2.1#19]

**D-22.** The first call is `hello {protocol_version, binary_version}`. If the major versions differ, the client refuses to attach and tells the operator to run `delphi daemon restart`. [005/2.1#20]

**D-23.** Delphi's own sandbox denies `<home>/run/**` entirely: no read, no write, no socket connect. This covers Delphi's `shell` tool and its sandboxed commands. It does not cover a carrier's own shell or file tools. [005/2.1#9, 137/5.1#6]

## 3. Starting and stopping

**D-24.** There is one starter. The terminal launcher, `delphi daemon start`, `delphi daemon restart`, `delphi update`'s restart and the app all use it. Running `delphi` connects to the daemon and starts one if none answers. A new direct spawn outside spec 092's path fails a source test. `delphi mcp` is conflict C-1. [137/4.2#6, 137/4.2#7, 137/8#13, 005/2.1#2, 136/3.1#2]

**D-25.** Backends:

| Platform | Start | Stop |
| :-- | :-- | :-- |
| macOS | `launchctl bootstrap gui/<uid> <home>/run/<h>.plist`; plist 0600, `RunAtLoad` true, no `KeepAlive` | `launchctl bootout` |
| Linux with a user systemd | `systemd-run --user --unit=delphi-<h>-<attempt> --collect` | not stated |
| Linux without one | double fork and `setsid` | not stated |

A start's plist is in `<home>/run/`. No start writes to `~/Library/LaunchAgents`. The daemon outlives the terminal that started it. [137/4.2#3, 137/4.2#4, 137/4.2#5, 137/4.2#6, 137/8#12, 155/7#10, 155/10#3]

**D-26.** `DELPHI_DAEMON_BACKEND` in the launcher's environment is honoured first: `setsid` anywhere, `launchd` only on macOS, `systemd` only elsewhere. After that, a scratch home uses `setsid`. After that, the platform decides. [155/1#5]

**D-27.** Each start is one attempt. The starter makes a public **attempt id** and a random **attempt secret**.
- The id is in the job's arguments and the presence file. It authorizes nothing.
- The secret is in the attempt's handoff file (D-41). The daemon reads it once. It accepts exactly one `hello` that presents it, within the start timeout, and answers with a console token. The authority is the same as the old readiness pipe's, because only the operator's user can read the file.
- `delphi run` uses the secret. A launcher at a terminal may use the TTY challenge instead. The app uses its own key.

[137/4.2#9, 137/4.2#10, 137/8#19]

**D-28.** A daemon is ready when its presence file and its socket `hello` carry the attempt's id. A caller that holds no secret uses the presence file and a scope-less ping. A stale presence file is never taken as ready. A daemon becomes ready only after its sockets are bound, migrations have run and the manifest is loaded. [005/2.1#6, 137/4.2#8, 137/4.2#9, 137/4.2#10, 137/8#11, 136/3.1#2]

**D-29.** A refused or never-ready attempt removes only its own job, plist or unit, and handoff file. It never stops a daemon of a later attempt. The starter prints the reason and the log path, and exits non-zero. [137/4.2#11, 137/8#14, 005/2.1#6]

**D-30.** `started_from` is `launchd`, `systemd`, `setsid` or `direct-authorized`. It and the attempt id are in the presence file. A daemon from before spec 137 shows `unknown`, and `delphi update`'s restart replaces it. [137/4.2#12, 137/8#15, 155/1#6]

**D-31.** Spec 092 authorized runs keep the direct spawn path. They need the grant descriptor and a fresh home, and spec 092 refuses a granted daemon whose parent is pid 1. Its regression tests are kept. [137/4.2#13, 137/8#13]

**D-32.** A service start may lose three things: access to a project in `~/Documents`, `~/Desktop` or `~/Downloads`, because a launchd job is not attributed to the terminal and macOS may refuse it; keychain access without new prompts, because Delphi's binary is unsigned (D-142) and an updated one may raise them again; and a `gui/<uid>` domain (over SSH, or with no GUI session). Each ends in a defined fallback, such as `setsid` where `gui/<uid>` is absent, or in a refusal that names the cause and the fix. [137/4.2#14, 137/8#12]

**D-33.** `delphi update` restarts only folders under `<home>/workspaces/` that hold a `config.toml`. [136/2#19]

## 4. Environment

**D-34.** Every daemon's environment is built from an explicit list, never from the shell. This holds on every start path and from the first process the starter launches, helpers included. The base is `PATH`, `HOME`, `USER`, `LOGNAME`, `SHELL`, `LANG`, `LC_ALL`, every `LC_*`, `TERM`, `TMPDIR`, the `XDG_*` directories, `DELPHI_RELEASE_VERSION` and the display variables the app needs. [137/4.1#2, 137/8#6]

**D-35.** An ordinary daemon never uses `granted_env`. That function adds `DELPHI_AUTHORIZED_RUN=1`, which stays unique to spec 092. [137/4.1#2]

**D-36.** The daemon's `PATH` is the ratified `[daemon] path`. If none is ratified, it is the starting process's `PATH` plus the `[harness.<cli>] path` directories, because a `PATH` is not a secret and an upgrade must not leave seats unable to find `claude` or `agy`. If there is no `PATH` at all, it is `/usr/bin:/bin:/usr/sbin:/sbin` plus those directories, and the doctor proposes `[daemon] path`. [137/4.1#3, 137/8#8]

**D-37.** `delphi doctor` and `delphi init` take the terminal's `PATH`, show the directories that hold the configured harness CLIs and the tools seats use (`git`, `node`, `cargo`, `python3`, credential helpers), and propose `[daemon] path` for ratification. A recorded path that is missing or not executable is a doctor error that names the key. [137/4.1#3, 137/8#8]

**D-38.** Beyond the base, a variable passes only if one of these names it:
- a ratified endpoint's credential reference `env:NAME`;
- the ratified `[daemon] env_pass` (for example `SSH_AUTH_SOCK`, `HTTPS_PROXY`), exactly the listed names and only once ratified;
- a ratified `[harness.<cli>] env_allow`.

Delphi's own non-reserved `DELPHI_*` settings (for example `DELPHI_LOG`, `DELPHI_EMBED_*`, `DELPHI_REQUIRE_SANDBOX`) also pass. The rest are dropped. `command:` and `keychain:` references are resolved by the daemon. A seat gets the base plus only the variables its own endpoint and its CLI's `env_allow` name. [137/4.1#4, 137/8#6, 137/8#7, 137/8#8, 137/11#10]

**D-39.** When a console ratifies config that names a new `env:` variable while the daemon runs, it passes that value from its own environment over the console socket, once, as part of the ratification. The daemon holds it in memory for the endpoints that name it. No restart is needed. The value is never written to a file or a log. A console that lacks the variable says so, and the endpoint reports the missing name. [137/4.1#4, 137/8#8]

**D-39a.** The bridge keys are pinned: `[bridge.claude] credential`, `[bridge.copilot] credential`, `[bridge.copilot] probed`, and each `[bridge.limits]` and `[bridge.jobs]` value. Editing any one alone makes a pending proposal, and the daemon keeps serving the ratified value. A ratified copy from before this rule, with a live bridge, leaves both CLIs unserved, and doctor's line names `/ratify`. A copilot probe recorded only live is not trusted. Doctor's first bridge line names the cure. A `from_flags` run leaves the reference unserved until `/ratify`. Each case is tested. [154/9#31]

**D-40.** Reserved names never pass, even when listed: `DYLD_*`, `LD_*`, `DELPHI_AUTHORIZED_RUN`, `DELPHI_BRIDGE_*` and the other variables Delphi sets itself. Listing one is a config error that names it. [137/4.1#5, 137/8#6]

**D-41.** No value passed under D-38, and no attempt secret, is written to a job definition, an argument or a log. The plist or unit carries names and paths only. Those values reach a service-started daemon through one handoff file in `<home>/run/`. The file is 0600, created with `O_EXCL`, named for the attempt, consumed once by that attempt's daemon and deleted on read. The next start removes a handoff file whose attempt is not running, under the workspace lock. `keychain:` is recommended over `env:`. [137/4.1#6, 137/8#9, 137/2#12]

**D-42.** A start with no terminal passes the `env:` credentials the starter has. A daemon that lacks one still starts. The doctor and the endpoint's status name the missing variable and say why the endpoint is unusable. [137/4.1#7, 137/8#6]

**D-43.** On the first start after the upgrade, the doctor lists by name, never by value, each variable the previous daemon used that no endpoint and no `env_pass` names, with the line to add. [137/4.1#8]

**D-44.** The cleared environment is hygiene: it keeps keys out of seats, transcripts and logs that do not need them. It is not a defence against a host agent. [137/4.1#9]

## 5. Login start (approved, not built)

Every rule in this section, D-45a to D-45m, is approved and not built. The section applies to macOS and Linux [155/0#2]. There is no Windows design, because Delphi's daemon code is Unix-only [155/2#4].

**D-45a.** The commands are `delphi daemon login enable | disable | status [--workspace <name>] [--home <dir>]`. The login item is opt-in, one per workspace. It runs the existing starter once at login: `<stable path> daemon start --workspace=<name> --origin=login`, with `--home=<dir>` when the home is not the default. The `=` form is used so that a name beginning with `-` is never read as a flag. There is still one start path. Nothing else about how a daemon starts or stops changes. The work includes the `CMDS` entry, the generated reference, `docs/reference/config.md` and a doctor hint. [155/9#7, 155/1#2, 155/3.1#1, 155/3.1#2, 155/4#3]

**D-45b.** The item names `~/.local/bin/delphi` (`specs/074` §10.1). If that does not resolve to a regular executable, `enable` refuses and prints the cure of 074 §10.1 item 3. The stable path is used because `delphi update` replaces the binary behind it. A versioned or build-tree path is never written, because the next update removes a versioned one. The link for a custom directory or Homebrew is made only by `delphi connect` or by the operator. [155/3.1#3]

**D-45c. macOS.** A plist in `~/Library/LaunchAgents/`, labelled `<starter label>.login`, mode 0600, `RunAtLoad` true, `KeepAlive` false. `ProgramArguments` holds each argument as its own string, so no shell reads it and a space needs no quoting. There is no environment block. `enable` loads nothing now; the item runs at the next login. `--now` also runs `daemon start` once. [155/3.1#4]

**D-45d. Linux with a user systemd.** `$XDG_CONFIG_HOME/systemd/user/delphi-<h>-login.service`, `Type=oneshot`, `WantedBy=default.target`, then `systemctl --user enable`. `ExecStart` quotes each argument by systemd's rules and writes `%` as `%%` and `$` as `$$`, so specifier and variable expansion cannot change it. `status` says that user units start at the operator's first login unless lingering is on. Delphi never runs `loginctl enable-linger`. [155/3.1#5]

**D-45e. Elsewhere.** `enable` writes nothing, refuses, names the cause and prints the one command line the operator can add to their own login mechanism. [155/3.1#6, 155/7#5]

**D-45f.** The command refuses a scratch home, a call inside an agent seat and a call without a terminal. These checks confirm intent. They are not a defence against a process with the operator's own reach. [155/3.1#7]

**D-45g. Ownership.** Before any service-manager call, `enable` and `disable` read the file at the item's path and look for Delphi's marker comment on its first line. Without the marker, the command makes no `launchctl` or `systemctl` call, changes no file, and refuses, naming the path. `enable` writes only if nothing is there or the file carries the marker; a marked file is rewritten. [155/3.1#9, 155/3.1#10]

**D-45h. Disable.** On a marked file, `disable` first unloads (`launchctl bootout gui/<uid>/<label>`, or `systemctl --user disable` on the unit), then removes the file. "Nothing was loaded" is not an error. Any other unload error stops the command before removal and is reported. `disable` does not stop a running daemon; it says so and names `delphi daemon stop`. [155/3.1#11, 155/3.1#13]

**D-45i.** Each command is idempotent and reports each step. A partial failure is reported with the command that finishes it, and running the same command again finishes it. `status` shows `partial: <what is left>`. [155/3.1#8, 155/3.1#12]

**D-45j.** Before it enables, the command says what a login start may lack. It promises nothing about the login environment, which is launchd's or systemd's user environment and not a terminal's, because the operator may have set variables there.
- Without a ratified `[daemon] path`, it warns and shows the doctor's proposal, because a launchd login job gets a minimal `PATH`.
- It lists each endpoint whose credential is `env:NAME` with "may have no value after a login start", and suggests `keychain:` or `command:`.
- If `DELPHI_DAEMON_BACKEND` is set in the shell, it says that the login start does not inherit it and that the login environment may set its own (`launchctl setenv`, `environment.d`).

[155/1#8, 155/3.1#14, 155/3.1#15, 155/3.1#16, 155/3.1#17]

**D-45k.** `started_from` keeps its closed list; a login start still reports `launchd` or `systemd`. `daemon start --origin` accepts `terminal` (the default) and `login`. The origin is an argument, never an environment variable, so nothing in the login environment can supply or remove it. The starter writes it into the attempt's record. `delphi daemon status` shows one of:
- `started at login`: the running daemon's attempt carries `origin: login`;
- `started from a terminal`: `origin: terminal`, which includes `enable --now`;
- `login item ran; a daemon was already running`: the login run found a daemon answering, started nothing, and recorded only that outcome and its time. The running daemon keeps its origin.

[155/3.1#18, 155/3.1#19, 155/3.1#20, 155/3.1#21]

**D-45l.** Delphi gives an agent no way to install the item: no MCP tool, no hook, no `--yes`, no app button. 155 OD-3 recommends an app button later, behind its own confirm and under the grants of `specs/120`; no answer is recorded in the units. A seat's file tool is refused a write to `~/Library/LaunchAgents` and `$XDG_CONFIG_HOME/systemd/user`. Its mediated command tool is refused `delphi daemon login enable`, `launchctl` and `systemctl --user enable`. Delphi does not claim to stop a process with the operator's own reach. [155/2#3, 155/4#2, 155/7#11, 155/10#5]

**D-45m.** Delphi is no supervisor. It has no `KeepAlive` and no restart after a crash. A per-start plist in LaunchAgents with `KeepAlive` is not used, because it would turn every start into an install. [155/2#2, 155/10#4]

## 6. Presence, names and the list of workspaces

**D-46.** The daemon writes `<h>.json` once it is ready to serve and removes it with its sockets on a clean shutdown. The file is 0600, written to a temporary name in the same folder and renamed. Its fields are `version` (1), `instance` (32 hex), `pid`, `binary_version`, `workspace`, `workspace_name`, `home`, `started` (RFC 3339 UTC, such as `2026-11-19T10:00:00Z`), `narrator_socket` and `app_socket`, plus the two of D-30. `workspace`, `home` and both sockets are absolute paths. [130/1#4, 130/2#2, 130/2#3, 130/2#4]

**D-47.** The presence file holds no token, key or ticket. A test fails on a field name that contains `token`, `secret`, `ticket` or `key`. Nothing in the file affects a grant, a key or a pairing. [130/2#5, 130/5#4]

**D-48.** A reader never trusts a presence file, because a crash leaves a stale one. A reader never deletes one, because the daemon's own restart overwrites it. A daemon is `running` only when its narrator socket accepts a connection, answers `hello`, and the reply's instance equals the file's. While the reply carries no `instance`, the reader compares `pid`. Otherwise the daemon is `stopped`, except as D-57 says for a slow one. [130/2#6, 155/1#10]

**D-49.** Text from a presence file is parsed, bounded and shown as text. It is never used as a command, a URL or a file to open. A forged file can only make a card that shows as stopped, or point at a socket the app could connect to anyway. It cannot raise trust, because the app signs a challenge that names the socket it connected to. [130/5#3]

**D-50.** Every reader treats `started_from` as untrusted text, used as nothing but text: at most 64 characters, no control characters. It holds no secret. A missing value, a value off D-30's list, a longer one, or one with control characters is shown as `unknown`. [136/3.1#11, 136/6#24]

**D-51.** The key of a workspace is its hash. Its label is the folder's base name. A renamed folder is a new workspace, and its history stays where it was. There are no user-chosen display names. Two workspaces with one name show the shortened path under the name, and the title row shows the path only then. Within one home this happens only for a daemon whose workspace is not `<home>/workspaces/<name>`. [136/3.3#2, 136/3.3#3, 136/3.3#4, 136/1.1#6]

**D-52.** Every printed or copied command names its workspace with one selector: `--workspace <name>`, plus `--home <home>` when the home is not the default. Each value is quoted for a POSIX shell (single quotes, an embedded `'` as `'\''`). A workspace that is not `<home>/workspaces/<name>` gets no command, only its path, because no `--workspace` value reaches it. One function builds the selector. The app's copy is kept equal by a fixture of shell-hostile names: spaces, quotes, `$` and a leading `-`. [136/3.3#5, 136/3.3#6, 136/3.3#7, 136/3.3#8, 136/3.3#9]

**D-53. The list.** The app and `delphi workspaces [--json] [--home <dir>]` show the same list, merged by hash from two sources:
- running daemons, from the presence files;
- a scan of `<home>/workspaces/*`: at most 64 entries in name order, directories only, owned by the operator, not symbolic links, holding a regular `config.toml`. The scan reads names and file types, never contents.

A workspace elsewhere is listed only while it runs. There is no remembered list. The command prints name, state, path, version, needs-you count and `started_from`. The app never knows something the terminal cannot show. [136/1#7, 136/3.4#2, 136/3.4#4, 136/3.4#5, 136/3.4#6, 136/4#9]

**D-54.** The app's `discover` reads at most 32 presence files of at most 4 KiB. Each must be a regular file owned by the operator with no group or other mode bits. It skips what it cannot parse; that is not an error. A `<h>.narrator.sock` with no file beside it is an `older daemon`, listed with its hash and whether it answers. Discovery is local: same machine, same user, same home. There is no registry daemon and no shared database of daemons, because either would be a new long-lived process and a new authority. [130/1.2#5, 130/2#7, 130/3.1#2, 130/1.1#3, 136/3.4#7]

**D-55.** States are `working`, `idle`, `needs you`, `stopped`, `older daemon`, `not running` (no daemon and no stale presence file) and `not checked`. `needs you` means that an approval waits or an agent is `waiting on you`. It sorts first, then `not checked`, then `working`. [130/4#2, 130/4#3, 136/3.4#3, 136/3.4#8]

**D-56.** For each running daemon the app opens a short-lived read-only narrator connection with its own token, closed after the read, and calls only `observe.state`. It takes: agents that are `running`, `waiting on you` or `escalated`; approvals waiting (count, oldest `since_ms`); the session in flight and its mission; tokens and `spent_usd`. It shows tokens and not `spent_usd`. It summarizes at most 8 daemons, at most one read each every 5 seconds, only while the start screen or switcher shows. [130/3.3#2, 130/3.3#3, 130/3.3#4, 130/3.3#5, 130/3.3#6, 130/3.3#7, 130/3.3#8, 136/3.4#7]

**D-57.** Limits never hide waiting work. A running daemon that was not summarized, or did not answer within the 2-second probe, is `not checked`, never `idle`. Waiting work can be unknown, but it is never shown as absent. When a limit cut the list, its last line says how many were not shown and names `delphi workspaces`. That command reads up to 1,024 folders and run entries and prints the same line past that. [130/3.3#7, 136/3.4#8, 136/3.4#9, 136/3.4#10]

**D-58.** The app's bridge has three reads: `daemons`, `workspaces` and `attach(hash)`. `attach` re-points the bridge at that daemon's narrator and app sockets and re-attaches both connections, as after a lost connection. It takes a hash from the last list only. Another hash is refused and changes nothing. None of the three starts a process. The only read outside the run folder is the directory entries of `<home>/workspaces/`. [130/3.2#2, 130/4#9, 136/3.4#6, 130/5#2]

**D-59.** After a switch, the window drops every event tagged with the old daemon's hash, including one in flight. [136/3.4#11]

**D-60. Start screen.** With one running daemon, or one named by `DELPHI_WORKSPACE`, the app attaches. With several and no name it shows the start screen. With none it says "Nothing is running. Start Delphi in a terminal", with the command and a copy button. When no `delphi` is found, it says how to install (the one-liner of `specs/122` §3). See C-6. [130/1#6, 130/3.2#3, 130/4#6]

**D-61.** Each workspace is one card: name, shortened path, version, state word, the counts of D-56, and this app's pairing state. A card attaches. A workspace that does not run shows `delphi daemon start` with D-52's selector and a copy button, and nothing that starts a process. When versions differ, the card shows both and says `delphi update` restarts idle daemons. [130/1#5, 130/4#2, 130/4#4, 130/4#5, 136/1.1#2, 136/6#31]

**D-62.** The list offers no answer to a waiting card. It says "answer it in the console". [130/4#3, 136/6#28, 136/1#9, 136/4#10]

**D-63.** The title row shows the workspace name as a button next to the connection dot. It opens the list, even with one workspace. [136/1#2, 136/1#8, 136/6#29]

**D-64.** Under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1`, nothing in the title row, start screen or list animates. [130/4#8, 136/6#25]

**D-65.** The app starts only `delphi daemon where` and the system's `open` or `xdg-open`. The spawn-site gate scans `crates/` and `app/src-tauri/`, and `spawn_sites.toml` lists the app's four sites. `spawn_sites.rs` and `spawn_sites.toml` are gate paths: the operator merges a change to either at a terminal (`specs/094`). Starting a daemon from the app belongs to `specs/138a`. [130/1.1#2, 136/2#17, 136/3.8#2, 136/4#11, 136/4#12, 136/1.1#2]

**D-65a.** The app has no notification, Dock badge or menu-bar item. Each needs a Tauri plugin, which the dependency gate refuses (`app/dev/check-deps.mjs`: at most 10 production packages, an allowlist), and is a later amendment. See C-10. [130/1.1#4, 136/1.1#7]

**D-65b.** The workspace list has no Stop and the console has no `/workspace <name>` command. 136 recommends both limits for now (OD-3, OD-4): `delphi daemon stop` stays at the terminal, a Stop is a power for the action table of `specs/138a`, and `delphi --workspace <name>` from the shell is enough. No operator answer is recorded in the units. [136/1.1#6, 136/9#6, 136/9#7]

**D-65c.** These are also not included, and each is its own amendment: needs-you across workspaces in the dot, "open a console here", restart when idle, and the seat holder shown on a card. [136/1.1#7]

**D-65d.** The workspace list and switcher move no power to the app: nothing in them answers, approves, edits governed files, merges or changes settings. The console keeps everything it does. What else the app may do is decided in its own specs, such as `specs/138a`. [136/1#9]

**D-66.** The app's list and `delphi workspaces` are two implementations, because the app and `delphi` share no code. The command's scan is in `delphi-core`; the app's is in its `locate.rs`, beside `discover`. One fixture home holds them equal. Discovery adds no narrator method and no grant, and `app_grants.toml` does not change. [136/3.4#5, 130/1#7, 130/0#2]

**D-67. The brief** (approved, not built). `session-start` reads the presence file. It sends the daemon nothing, connects to no socket and stays within 400 ms.
- With no presence file, or one whose pid is gone, it prints: `No running Delphi daemon was detected for this workspace: tools that need it (search_kb, ask_family, Councils, handoffs, research) will answer daemon_not_running. Tell the operator; they can run delphi daemon start at a terminal, or delphi daemon login enable to start it at each login. Do not start it yourself.`
- When a login item is installed, the line ends instead: `the login item is installed but no running daemon was detected; the operator can look at delphi logs`.
- While the start lock is held, or a handoff file exists, with no presence file yet, it says `a daemon start is in progress`.
- With a live pid, it says nothing about the daemon rather than claim it is up: the check counts `EPERM` as alive, and a pid can be reused after a crash. With a file it cannot read or parse, it says nothing, because it cannot tell.

`session_brief` carries the same line. The line holds no text that another session wrote. [155/1#9, 155/3.2#2, 155/3.2#3, 155/3.2#4, 155/3.2#5, 155/4#4]

**D-68.** `delphi daemon status` and `delphi daemon login status` may connect, and confirm over the socket. When only the pid check answers, they show `unconfirmed (pid alive, no answer)`. (approved, not built) [155/3.2#6]

## 7. App key

**D-69.** An app key is per home. Every daemon of a home reads `<home>/operator/app-keys.json` on every call. A key paired at one daemon opens a session at every daemon of that home with the grants the record gives. A daemon of another home refuses it. The signature covers the daemon's nonce, instance id, protocol major and socket path, so an exchange recorded at one daemon is refused by another. A daemon that refuses the key is read on the narrator socket, and the window says so. The app keeps its private key in a file, per home. [130/3.2#2, 136/1#6, 136/2#14, 136/3.5#2, 136/3.5#3, 136/3.5#8]

**D-70.** `delphi app revoke` at any daemon ends the key everywhere in the home. The daemon that runs it closes its own connections. Every other daemon refuses the key at its next call, because the record is read on each call, and closes an open stream at its next call or next event delivery, whichever comes first. [136/3.5#3, 136/3.5#4, 136/3.5#5, 136/3.5#6]

**D-71.** If one key did not work across daemons, making it do so would widen authority. The handshake's binding to the socket and instance would stay, because it stops a recorded exchange being replayed at another daemon. The key would carry only the grants the operator gave it. The signature, the grants table and `app_grants.toml` would not change. The change would need the operator's acceptance as a named amendment; the earlier decision for one key per home does not stand in for it. [136/3.5#2, 136/4#6, 136/4#7, 136/4#8]

**D-72.** Against a process with the operator's own reach, the key check guards against mistakes, such as an unpaired copy of the app acting. It does not stop such a process, which can read the key file as the operator can. Against an agent with only Delphi's tools, pairing and grants are boundaries: it cannot pair a key, grant itself anything or read the key file. Pairing stays a step at this machine. [136/3.5#9, 136/3.5#10, 136/3.5#11, 137/2#5]

## 8. The driver seat

The full admission table and field shapes are in `specs/136` §3.2.

**D-73.** A workspace has at most one driving console. A second console is refused with `driver_seat_held`, prints §3.2 item 9's words and exits 4, without drawing a screen and without falling back to the inline console. This refusal is distinct from the lock refusal, by D-10's words, and from the UI's version fallback, which is exit code 3 (`specs/136` §3.2 item 10). `--take` takes the seat over. Every other client attaches as before. The app does not hold the seat. [136/10.1#13, 136/1#5, 136/6#4, 136/1.1#4]

**D-74.** The seat belongs to a console instance id and a generation. A console's connections share it, with at most one bound per role. The daemon keeps the seat, not a file the clients check, because a file check races, survives a crash and can be skipped. A newer connection of the same role, instance and generation replaces the older one. The seat frees at once, with no hold timer, when the last connection bound to its current generation closes; a crash closes it. The last holder can reclaim a freed seat by its instance and generation. [136/11#5, 136/6#6, 136/6#7, 136/6#8, 136/6#20, 136/9#10, 137/11#14]

**D-75.** `--take` raises the generation, closes every old connection and writes `driver.taken` to the event log. The old console gets no notice, because it could not tell a take from a crash by its connections closing; a closed connection always means reconnect. It tries to reconnect, is refused, stops both connections, restores the terminal, names the new holder's terminal and exits 4. A reconnect never sends `take`. [136/6#9, 136/6#21, 136/4#4]

**D-76.** Reconnects:
- With the current instance and generation, a reconnect is admitted, even before the daemon has seen the old connection close; the old one is then closed.
- A claim whose reply was lost is recovered within a bounded retry.
- After a daemon restart, an old generation with the old daemon instance is a fresh claim without `take`: it gets a free seat, and is refused when another live instance holds the seat.
- A connection of the holding instance that presents another generation, at the same daemon, is rebound at the current one. The same hello from another instance is refused `driver_seat_held`.
- A crashed connection leads to a reconnect, not an exit.

[136/6#18, 136/6#19, 136/6#22, 136/6#23, 136/6#46]

**D-77.** A console never locks itself out. If one of its connections drops during start or during a take, before the companion binds, both the companion and the reconnect are admitted at the same generation. A console displaced by the take is still refused `driver_seat_held`. [136/6#43, 136/6#44, 136/6#45]

**D-78.** A state-changing request on a driver connection commits before a take, and the take waits for it, or it is refused `driver_seat_lost` after the take. This holds even when the request stalls between its generation check and its write. It never commits under the new generation. A refused card answer leaves the card open for the new driver. A late close of an old connection leaves the new seat held. Concurrent claims or takes leave one holder. App answers and non-driver console commands need no seat and are not fenced. Card checks still apply to them, and only one answer commits. The methods that count as state-changing are an explicit list, by the kinds of `specs/136` §3.2 item 6 and §12.2 item 1, and each is tested. [136/6#34, 136/6#35, 136/6#36, 136/6#47, 136/8#6, 136/10.3#7]

**D-79.** Only the two consoles' own connections send `driver`: `attachAsConsole` on both UI connections, and `chat::connect` with its reader. A `hello` with `driver` or `take` and no console token is refused `driver_not_allowed`. The job runner (`bridge_cmd::with_daemon`) holds a console token and sends no `driver`. The daemon cannot refuse it by scope, so a test checks the client side. [136/6#16, 136/6#48, 136/6#53]

**D-80.** Exclusivity is not guaranteed during an upgrade. A new console whose daemon's reply has no `seat` runs and prints a one-line notice. An old console that sends no `driver` is admitted without driving, and a new console beside it is not refused. [136/6#38, 136/6#39, 136/6#40]

**D-81.** The seat is a coordination rule, not a boundary. It removes the confusion of two consoles typing into one session and two screens answering one card. `--take` needs a console token. [136/4#2, 136/4#4]

## 9. Host calls and failure words

**D-82.** `delphi mcp` reaches the daemon on the host socket. It never holds a console token. [137/4.2#9, 137/8#19, 136/2#13]

**D-83.** A call has stages: connect, `auth.issue`, `hello`, the method's write, its reply's read. Failures have three words. `sent` is `maybe` for every failure after the write begins, because a failed write is ambiguous.

| When | `error` | `sent` |
| :-- | :-- | :-- |
| connect fails with `NotFound` or `ConnectionRefused` | `daemon_not_running` | `no` |
| any other connect error, or a failure in `auth.issue` or `hello` | `daemon_unreachable` | `no` |
| any failure once the write has begun: failed or partial write, lost connection, read timeout | `daemon_no_answer` | `maybe` |

[154/3.1#2, 154/3.1#4, 154/3.1#5, 154/3.1#6, 154/3.1#7]

**D-84.** The answer has two lines. Line 1 is `<word>: <text>`. For `daemon_not_running`, line 1 is instead the older sentence, byte for byte (`not_running_sentence`, `crates/delphi-engine/src/mcp_daemon.rs:183-186`), so hosts that match it whole or by prefix keep working. Line 2 is one JSON object: `{"error": "<word>", "sent": "no"|"maybe", "text": "<one plain sentence>", "next": "<one sentence>", "run_by": "operator", "starts_daemon": false}`. [154/3.2#2, 154/3.2#3]

**D-85.** Fixed text. `<name>` is the workspace the MCP process resolved. When none is resolved, `--workspace` is left out. [154/3.2#4]
- `daemon_not_running`. text: `Delphi is not running for this workspace, so this tool could not run. Roles, skills, specs and memory still work without it.` next: ``Ask the operator to run `delphi daemon start --workspace <name>` in a terminal, then try again.`` [154/3.2#5]
- `daemon_unreachable`. text: `Delphi seems to be running, but it did not accept the connection. Nothing was sent.` next: ``Ask the operator to run `delphi daemon status` in a terminal; if it says stopped, `delphi daemon start --workspace <name>`.`` [154/3.2#6]
- `daemon_no_answer`. text: `Delphi did not answer within <N> seconds. It may have received this request.` [154/3.2#7]
  - A read-only method on a fixed list in `mcp_daemon.rs`, built from the daemon's handlers (such as `host.ask_result`, `host.help_result`, `host.council_status`, `host.council_result`, `host.research_result`, `host.handoff_get`). next: ``Try once more; if it keeps happening, ask the operator to run `delphi status`.`` [154/3.2#8]
  - Every other method, including one not on the list. next: ``Do not send this again: Delphi may already be acting on it. Tell the operator; they can run `delphi status` in a terminal to see what is running.`` [154/3.2#9]
  - `host.ask_family` and `host.review`. text: `Delphi did not answer within <N> seconds. It may still be preparing this question and may start it and spend tokens on it; nothing here can stop it without its id.` next: ``Do not ask again yet: a second ask may start a second set of jobs. Tell the operator; they can run `delphi status` in a terminal to see what is running.`` [154/5.2#3, 154/5.2#4, 154/5.2#5]

**D-86. Council.** `request_council` maps `daemon_not_running` and `daemon_unreachable` to `council_unavailable` with `reason: daemon_down`, and passes line 1 only, so the host never sees two JSON lines. `daemon_no_answer` is not mapped. It keeps `sent: maybe`, with next: ``Do not ask again: the Council may have been accepted. Tell the operator; they can run `delphi status` in a terminal.`` [154/3.2#10]

**D-87.** One call makes at most three attempts, 250 ms then 1 s apart. It retries only `daemon_unreachable`, because the stages before the write start no job. Those stages use a read timeout of 5 s, so three attempts cannot stack three long waits. `daemon_not_running` answers at once. Once the write has begun, nothing is retried, because the daemon may already be preparing the work. [154/5.2#2]

**D-88.** The raw `os error 35` text never reaches the host. The error log keeps it, redacted. [154/5.2#6]

**D-89.** The MCP server never starts the daemon. The daemon acts with the operator's authority (their endpoints and tokens, auto-approved sandboxed commands, relay answers), and a start would let any tool call bring that authority into being without the operator's act. A daemon started from an agent's shell would also inherit that host's environment and process tree. `run_by: "operator"` and `starts_daemon: false` only describe this rule. Every `next` names a command for the operator, never an action for the host. [154/3.3#2, 154/10#12, 155/1#7, 155/6#4]

**D-90.** The guide, the tool descriptions and the release notes say four things: the stopped case keeps its first line exactly; a second JSON line is added; two new words exist; `sent` says whether to resend. The release notes also say that a host which matched the whole result text breaks. [154/3.2#11, 154/12#8]

**D-91.** The quick wait is 20 s and the slow wait is 80 s. `host.ask_family`, `host.review` and `host.ask_result` take the slow wait. The daemon reads and batches the diff before it hands back the id, and the socket must outlast that work. A test holds `host.ask_family` and `host.review` on the slow list. [154/5.1#2, 104/2#7]

**D-92.** After the write begins, the daemon can still start a job whose id the host never sees. This stays possible. The caller is told not to repeat the call. [154/5.3#2, 154/12#9]

## 10. Long jobs, progress and concurrency

**D-93.** `ask_family` is a job. The daemon's `host.ask_family` starts the seat and returns the `ask_id` with no wait for the answer. The MCP process polls `host.ask_result` in short calls for up to 45 s. It then returns the answer, or `{"ask_id", "status": "working", "retry_after_seconds", "note"}`, and the seat carries on. [104/2#2, 104/12#3]

**D-94.** `ask_result {ask_id, wait?: bool}` returns the working shape (with `workers`, `tail`, `stalled`) or the finished answer. With `wait: true` it holds at most 25 s. Only the session that asked may read it. Another session's id, a finished-and-read id and an unknown id get the same refusal sentence. [104/2#3]

**D-95.** The finished answer carries `display`, `signature` and `identity` for the role that answered (the `strategist`, run on the served family), plus its receipt fields. The `note` says the family shown is the served one. [104/2#4]

**D-96.** `cancel_job` accepts an `ask_id` of this session, stops the seat and ends the task as `task.cancelled`. The budget check (`[seats] max_foreign_seats`, `max_foreign_tokens`) runs before anything is spent. [104/2#5, 104/2#6, 104/2#8]

**D-97.** The aim is that no seat is orphaned: the host must always be able to stop a seat it started. D-92 states the case that stays possible. If `notifications/cancelled` arrives for an `ask_family` whose id the host has not received, or the input closes while one is in flight, the MCP process calls `host.cancel_job` for that id with the reason "the host cancelled the request before it received the id". A cancelled request gets no reply. [104/12#3, 104/4#4, 104/4#7]

**D-98.** In every other case `notifications/cancelled {requestId}` stops the server waiting and sends no reply. It does not cancel the daemon's job. Only `cancel_job` does, and the working answer says so. [104/4#4]

**D-99. Progress.** When a waiting tool's request carries `_meta.progressToken`, the server sends `notifications/progress`: `progress` is the whole seconds waited, there is no `total`, and `message` is one fixed-form line. The tools are `ask_family`, `ask_result`, `request_help`, `help_result`, `council_status`, `council_result`, `council_brief`, `council_submit` in its waiting form, and `research_result`. At most one is sent every 5 s per request, and none after the reply. Without a token none is sent. `initialize` declares nothing new, because progress is a base-protocol utility keyed by the client's token. [104/3#2, 104/3#4, 104/3#5, 104/3#6]

**D-100.** The daemon builds the line in the running job's `progress_line` field: the phase, or the workers as `role state, elapsed`. It is at most 200 characters. It never holds agent-written text, the question, the answer or a tail line. A session with a live private-read mark gets the fixed phrase of `specs/103` §4 instead. [104/3#3, 104/3#7, 104/12#5]

**D-101.** The one long daemon call is not replaced by polling, because most waiting tools have no short status call and `council_submit` is a write that cannot be sent again. While it is outstanding, a second thread asks a read-only status every 5 s: `host.council_status` with `wait: false`, `host.research_status`, `host.help_result` with `wait: false`, or `host.ask_result` with `peek: true`, which does not take the answer, because an ask answer is read once. For `ask_family`, the MCP process's own polling supplies the line. Before `request_help` has an id, the line is "waiting for the orchestrator". The daemon's waits bound the total. [104/3#5, 104/12#5]

**D-102. Concurrency.** `delphi mcp` reads on one thread. It runs each `tools/call`, `resources/read` and `prompts/get` on a worker, at most 8 at once; a ninth waits. `initialize`, `ping`, `tools/list`, `prompts/list` and `resources/list` are answered on the reading thread, in order. [104/4#2]

**D-103.** Replies and notifications are written whole, one line at a time, under one lock. Reply order is completion order; the JSON-RPC `id` pairs replies with requests. The session's state (the pack ledger, the agent-name pool, the client name, the project) is shared under locks. No tool's answer depends on the order of two requests in flight, except that a `spawn_agent_pack` cap is counted atomically. [104/4#3, 104/4#5]

**D-104.** When the input closes, the server waits at most 2 s for workers, then exits. `delphi bundle serve` shares the wire and stays sequential. [104/4#6, 104/4#7]

## 11. Event stream and durability

**D-105.** The daemon buffers `agent.thinking.delta` and `agent.text.delta` per span and flushes frames every 16 ms. A live frame carries a per-client `frame_seq` (`frame_from`..`frame_to`), which is never persisted. The durable `seq` is assigned only on append, so the two numberings cannot interleave or reorder. Coalescing keeps concurrent streams from saturating the terminal. [005/2.1#21]

**D-106.** Each client has a bounded outbound queue, default 1,024 frames. On overflow the daemon drops that client's queued frames and sends `resync_required`. The client then fetches `SessionSnapshot` again. A stalled client never grows daemon memory or slows other clients. [005/2.1#22]

**D-107.** The event log is the only source of truth: segments `local/missions/<id>/events/NNNNNN.jsonl`, rotated at 64 MB. `missions/<id>/events.jsonl` means the whole segmented log. `local/state.db` is a derived index that can be rebuilt: SQLite in WAL mode, holding the FTS5 and vector indexes. The daemon is the single writer of both. [005/2.3#2]

**D-108.** Write order: assign `seq`, append, `fsync`, then update SQLite or act. Every event is fsync'd before anything depends on it. Only narration text may be batched, within 250 ms, because nothing depends on it until the mission closes. `agent.block.complete`, `agent.usage`, approvals and `action.*` are always fsync'd at once. A new segment also fsyncs its directory. On startup the daemon truncates a torn final line and replays events past `last_applied_seq`. [005/2.3#3, 005/2.5#14]

**D-109.** Per-token deltas are not persisted. Each completed block is persisted once as `agent.block.complete`. Live deltas exist only in the coalescer and a per-span memory ring buffer for reconnects. [005/2.3#4]

**D-110.** During Council Round 1, each seat's completed blocks stay in daemon memory. They are appended in one fsync'd batch, and get their `seq`, when the barrier releases. Live Round 1 streams go only to clients with a token, never to agents. Agents with only Delphi's tools cannot read the log. [005/2.3#5, 005/2.5#11]

**D-111.** Before an event reaches disk or a client, a redactor masks known secret formats (provider API keys, `gh` tokens, PEM blocks, `KEY=value` for configured names) and every credential resolved at run time, in raw, base64 and URL-encoded forms. A literal shorter than 12 characters is matched only in key/value context, to avoid false positives. [005/2.3#6]

**D-112.** A signed reasoning block is never altered while it keeps its signature. A live tool loop replays the exact signed blocks from memory, and only those. If redaction changes one, the persisted copy drops its signature, gets `replayable: false` and `signature_dropped_reason: "redacted"`, and is replayed only as an unsigned `<prior_reasoning_note>`. Recovery restarts an open tool loop whose persisted signed blocks are not replayable from the user turn that opened it; this is an exception to D-117's mid-call row. Provider-redacted reasoning (opaque `data`) holds no plaintext, so it is persisted and echoed byte for byte. [005/2.3#7, 005/2.3#8, 005/2.3#9, 005/2.3#10]

**D-113.** `delphi gc` (Step 5) touches closed missions only. After 30 days it writes a new segment in which reasoning blocks become `{compacted: true, thought_blake3}`, without text or signature. It then appends `log.compacted {replaced_segments, digest}`, and only then deletes the old segments. `seq` values never change. [005/2.3#11]

## 12. Recovery

**D-114.** After any interruption (a closed terminal, a daemon crash, `SIGKILL`, a reboot, power loss), Delphi rebuilds the mission from durable state, continues what it safely can and asks about what it cannot know. It never redoes an outside side effect blindly and never loses an approved result. [005/2.5#1]

**D-115.** These events are fsync'd at once and carry what a resume needs:
- `mission.created`, `dag.node.added`, `dag.node.state`: Epic structure, node state, attempt number, ladder step;
- `handoff.sent`: the full `HandoffEnvelope` (pointers, constraints, routing directive);
- `agent.block.complete`: each completed block, signatures included, enough to rebuild an agent's turn history;
- `budget.reserve`, `budget.release`, `agent.usage`;
- `approval.requested`, `approval.resolved`;
- `action.intent` then `action.result`: a write-ahead pair around every side effect outside the daemon's own files (outbound calls, `gh` operations, merges, dependency installs, harness launches);
- `worktree.checkpoint`: the tree SHA after each tool step;
- `council.round`: round boundaries;
- `provenance.stamp`, `ratify.*`: taint and ratification state.

[005/2.5#2, 005/2.5#4, 005/2.5#5, 005/2.5#6, 005/2.5#7, 005/2.5#8, 005/2.5#9, 005/2.5#10, 005/2.5#11, 005/2.5#12]

**D-116.** On start, or on `delphi resume [<mission>]`, the daemon: truncates a torn line and rebuilds `state.db`; rebuilds each open mission's Epic and node states; reconciles each node (D-117); writes `mission.recovered`; and shows a recovery summary in the console before any node resumes. The summary lists what will resume, rerun or wait, and what needs a decision. Only nodes with nothing to decide resume automatically (`[r]esume all`, `[s]elect`, `[p]ause mission`). [005/2.5#13, 005/2.5#14, 005/2.5#15, 005/2.5#16, 005/2.5#17]

**D-117.** Reconciliation:

| Node was | On recovery | Source |
| :-- | :-- | :-- |
| `pending`, `done`, `failed`, `escalated` | unchanged | 005/2.5#20 |
| mid model call | the whole interrupted turn is discarded, its completed blocks included, because reasoning providers reject partial assistant turns. It is retried from the last completed turn with the same routing directive. The call is charged its full reservation (`outcome = cancelled`, `estimated`), because providers cannot report its usage afterwards. It is no ladder strike. After 2 consecutive interruptions of the same turn the node escalates | 005/2.5#21 |
| mid tool step in a worktree | changes after the last `worktree.checkpoint` are shown as a recovered-changes diff. Keep: every changed path passes the path guard of `specs/001` §2.2 (no `.git`, links or protected inodes), files are stamped `min(L3, external_ceiling)` (unverified), a new checkpoint is written. Discard: rewind to the last checkpoint | 005/2.5#22 |
| waiting on an approval | raised again, never assumed granted; the original timeout restarts | 005/2.5#23 |
| Red approval granted, no `action.intent` yet | the grant expires and the approval is raised again, so a stale grant is never acted on after a restart | 005/2.5#24 |
| Council Round 1, no `council.round {round: 1, state: released}` event yet | buffered blocks are discarded and Round 1 reruns for all seats, which is safe because no seat saw another. Before Round 2 dispatch, the release event and the Round 1 blocks are written in one fsync'd batch | 005/2.5#25 |
| Council Round 2 | Round 1 and completed Round 2 outputs are kept; only unfinished seats rerun, against the same Round 1, so Round 2 never critiques stances that were discarded | 005/2.5#26 |
| `action.intent` without `action.result` | outcome unknown. The daemon runs the action's check (PR by branch, webhook by idempotency key, merge by commit SHA). If confirmed, it appends and fsyncs a synthetic `action.result {verified_by: check}`, so `/rewind` and the audit trail see the side effect. If not, the node asks the operator "did this happen?" and waits. Never retried blindly | 005/2.5#27 |
| harness subprocess | restarts from the last checkpoint with a fresh session; recovered changes as above | 005/2.5#28 |
| ladder or budget mid-flight | both come from the log. Reservations of interrupted calls are charged in full; those of calls never started are released | 005/2.5#29 |

[005/2.5#18, 005/2.5#19]

**D-118.** Every outbound action declares an idempotency key or a post-hoc check. An action with neither is Red-tier on every attempt, recovery included. [005/2.5#30]

**D-119.** After every node state change the daemon regenerates `missions/<id>/status.md` from the log: goal, Epic progress, current nodes, open approvals, pending decisions, spend against budget and the last recovery summary. It is a projection, so that a person can see where a mission stands without a running daemon. Delphi never reads it back as truth. [005/2.5#31]

**D-120.** An agent resumes from its persisted blocks, `HandoffEnvelope`, worktree and mission artifacts, never from a model-side session. A node whose history exceeds the context budget uses the fresh-start path of `specs/004` §4.1, with the 5-line diagnostic built from the log. [005/2.5#32]

**D-121.** A queued job that resumes after a restart keeps its inputs' provenance and lowest taint. [137/2#9, 137/8#18]

## 13. Error log

**D-122.** The CLI, the daemon and the console append to one JSON Lines file, `<home>/logs/delphi.log.jsonl` (directory 0700, file 0600). Each append uses `O_APPEND`, `O_NOFOLLOW` and one write per record of at most 16 KB, so concurrent processes cannot interleave inside a line and no lock is held to write. The file rotates at `max_mb` (10) and keeps `files` (3): `delphi.log.jsonl`, `.1`, `.2`. A non-blocking `flock` on a side file lets one process rotate while the rest keep appending. [039/2#2]

**D-123.** A record has `ts` (RFC 3339 UTC, milliseconds), `level`, `component` (`cli daemon engine harness provider ui xenia relay tool`), `pid`, `version`, `os`, `slug` (a stable kind), `message`, optional `context`, `chain` and `backtrace` (debug only), and `dropped` (how many records this process lost before this one). [039/2#3]

**D-124.** Only these context keys are kept: `mission task span command args_shape exit_code harness provider status duration_ms tool method kind model role attempt stderr_tail error_type reason from to retry_after_s bytes count store phase view arg_keys`. Any other key is dropped, whatever the caller passes. No key exists for a body, a prompt, file contents, an environment value or a key, so none can be logged by accident. Adding one is a code change. [039/2#4, 039/5#5]

**D-125.** Every field is sanitized before it is serialized, in this order:
1. Control, bidi, zero-width and line-separator characters are replaced, so one record is one line. A newline becomes the two characters `\n`.
2. The secret redactor runs, with every credential the daemon resolved at run time (`SecretRegistry::register` also registers it with the log).
3. These are replaced: URL credentials and sensitive query values, bearer tokens, JWTs, DIDs, e-mail addresses, hex strings of 32 or more characters, and base64-like strings of 40 or more with letters and digits.
4. The Delphi home becomes `$DELPHI_HOME`, and the user's home `~`.
5. Fields are truncated: message 1500 characters, context values 400, backtrace 4000.

Redaction runs on at most the first 16 KB of a field. [039/2#5]

**D-126.** Logging is best-effort and synchronous but cheap: one small write. It never prints, returns an error or changes an exit code. Any failure (an unwritable or missing directory, a full disk, a symlink in the way), including a panic inside the logger, which is caught, drops the record and counts it, and the next record written carries the count. The count is not kept in a side file, so the doctor reads it from the log. A process that dies first loses its count. Callers format only after `elog::enabled(level)`, or pass a closure. [039/2#6, 039/5#4]

**D-127.** Levels are `off` (nothing, not even the directory), `error` (default), `warn` and `debug`. `DELPHI_LOG` sets the level and wins over `[logging] level` in `<home>/operator/config.toml`, which also holds `max_mb` and `files`. An agent cannot propose changes to that file, because it is in the operator's scope and is not one of the ratified workspace files. `delphi doctor` check 14 reports the effective level and its source, the path, size, cap and recorded drops. It warns when the directory is unwritable or records were dropped. [039/2#7]

**D-128.** `pathguard` denies `logs/` and `operator/` to agents for reading and writing. For `logs/` it does so under any spelling (case, `./`, `//`, symlinks, `..`). The reason is that the log holds text echoed from tools, stores and CLIs, which makes it a prompt-injection and leak channel. The denial is written in policy and does not rest on no zone mapping the path. No RPC method returns log contents; the operator and their own tools read the file. This is a broker boundary. A process with the operator's own reach can read and write both. [039/2#7, 039/2#8]

**D-129.** Capture points:

| Event | Slug | Level | Source |
| :-- | :-- | :-- | :-- |
| RPC handler error (method and code; message at debug only; never params) | `rpc_error` | error | 039/3#3 |
| method refused on the narrator or relay socket | `rpc_forbidden` | warn | 039/3#4 |
| client connection ended in an I/O error | `connection_error` | warn | 039/3#5 |
| task ended in an error (all six sites that write `task.failed`) | `task_failed` | error | 039/3#6 |
| tool call returned an error (tool, role, span, why it failed and the names of its arguments; never the text and never a value) | `tool_failed` | warn | 039/3#7, 039/5#2 |
| harness run failed (reason, exit code, redacted stderr tail) | `harness_failed` | error | 039/3#8 |
| harness run ended on a spent quota | `harness_exhausted` | warn | 039/3#9 |
| provider call failed (endpoint, model, HTTP status, error type; never the body or the provider's message, because they can echo request text) | `provider_*` | error; warn for throttle, quota, unreachable | 039/3#10, 039/5#7 |
| model marked exhausted (failover decision) | `quota_exhausted` | warn | 039/3#11 |
| daemon failed to start (logged in the daemon, and in the launcher with the tail of the per-daemon log); launch lock timed out | `startup_failed`, `daemon_start_failed`, `launch_lock_timeout` | error | 039/3#12 |
| panic in the CLI, the daemon or a worker thread (message, location, thread; backtrace at debug), then the previous hook runs | `panic` | error | 039/3#13 |
| command ends non-zero (command, exit code, and the shape of its arguments: flag names and word count) | `cli_exit` | error; warn for code 2, and for code 1 of commands that report findings | 039/3#14, 039/5#3 |
| command prints an error and returns a code (`setup`, `init`, `needs`, start-up) | `cli_error` | error | 039/3#15 |
| Xenia journal entry other than success | `xenia_<outcome>` | error for `tampering`, `rejected`; else warn | 039/3#16 |
| relay card or notice not delivered, or poll failed | `relay_delivery_failed` | error | 039/3#17 |
| relay refused (rate limit, unknown sender) | `relay_refused` | warn | 039/3#18 |
| tool bridge relay cannot reach the span's server | `bridge_unreachable` | error | 039/3#19 |
| reranker or embedder unusable | `kb_*` | warn | 039/3#20 |
| console: uncaught exception, unhandled rejection, render error, console stopped | `uncaught_exception`, `unhandled_rejection`, `render_error`, `console_stopped` | error | 039/3#21 |

**D-130.** In `tool_failed`, `kind` is `timeout`, `denied`, `invalid_args` or `tool_error`.
- `timeout`: the operator's approval timed out, or a command was killed at its limit.
- `denied`: policy refused the call (a path outside the role's zones, a role without the permission, a read-only span), or the operator denied its card. A headless run denies every Red action.
- `invalid_args`: a missing or malformed argument, or an unknown tool.
- `tool_error`: it ran and failed, or nothing else matched.

`kind` is read from the first line of the result, because a command's output may say anything and begins with `$ <command>`; a command's timeout marker is on the second line. It is a lower bound: an unrecognized refusal is a `tool_error`, never the reverse. `arg_keys` holds the top-level argument names, sorted, at most 12, each at most 32 characters of letters, digits, `_` and `-`; anything else is left out, because a model chooses these names. Neither a value nor a hash of one is logged, because a hash of a low-entropy value can be guessed back from the log. Repeats are therefore not detected by hashing; they stay with the loop nudge (`specs/045` T1). `tool.result` and `harness.bridge_call` events store the same word as `failure`, not on a success, so `specs/033` can count it. The level is `warn` because an agent's failing tool call is routine and would drown the default log at `error`; real engine failures surface as `task_failed`. [039/3#22]

**D-131.** A harness CLI's stderr is captured only while the log is on, into a 4 KB tail. Otherwise it is discarded. The console's React boundary rethrows after logging, so Ink stops and prints as before. The UI also logs through `uncaughtExceptionMonitor`. [039/5#6, 039/5#8]

**D-132.** `delphi logs [--lines n] [--since 1h] [--level l] [--component c] [--mission id] [--json] [--follow] [--path]` is read-only and offline. It sanitizes text again when it prints, because the file could have been edited and a terminal is not a safe place for escape sequences. `--follow` survives rotation. [039/4#2]

**D-133.** `delphi debug bundle [--since 24h] [-o file] [--mission id] [--workspace n]` writes a gzip tar, 0600, and never overwrites. It holds `MANIFEST.txt`, `version.txt`, `delphi.log.jsonl` (sanitized again) and `config.txt` (logging settings, and the key paths of the operator and workspace config with each string value replaced by its length). When a workspace resolves, it adds `doctor.txt` and `events.jsonl` (the last 200 events of the mission: type, ids and an allow-list of short status fields). It prints what it included. [039/4#3]

## 14. Posture and authority

**D-134.** Delphi does not defend against what a process running as the operator can do with its own reach: a host agent, or a seat whose carrier's own tools run on the machine. A stricter check adds friction without security. The operator chooses which host agents run, with which permissions, and which carriers' native tools a seat gets. [137/2#2, 137/2#14, 137/3#5, 005/2.1#14, 005/2.1#17]

**D-135.** What Delphi grants or refuses an agent through its own tools, bridge, tokens, scopes and gates is a boundary and stays enforced: the path guard, not-a-seat refusals, token scopes, approval cards and taint gates. It is real security for any agent that has only those: a seat without a native shell, a Council seat, a toolless reader. A seat with a native shell is a stated gap, not a reason to weaken it. GOVERNANCE §4, §5.1, §5.5, §5.7 and §5.9 to §5.12 are unchanged. [137/2#3, 137/3#5]

**D-136.** An agent with only Delphi's tools cannot answer its own card, ratify, raise a span's taint, write a never-writable path, or obtain a console or app token. Approving a card does not raise the taint of its inputs. [137/8#18, 137/2#9, 005/2.1#17]

**D-137.** A local check against the operator's own reach (a typed `yes`, a console-scope method, an app's confirm button) is a confirmation when what it guards is reachable by a same-user process anyway. It guards against a mistake and records intent. No spec or slice may present it as a defence against such a process. Friction is proportional to irreversibility. [137/2#4, 137/3#5, 136/4#2]

**D-138.** Each spec that states such a check says who it faces: the operator's own reach (a confirmation), an agent with only Delphi's tools (a broker boundary), or input that is not the operator (a boundary). A check that faces both of the first two is named as both: a boundary for Delphi-mediated agents and a confirmation against the operator's own reach. The note is short, in place, and cites `specs/137` §2. It is never a rewrite of the design and never a blanket note. [137/5.1#2, 137/5.1#3, 137/5.1#4, 137/5.1#5]

**D-139.** GOVERNANCE §5.4: an irreversible action (deleting untracked data, force-pushing, changing system state outside the workspace, a high-risk shell command) triggers a synchronous approval in the console or in a desktop app paired with this daemon, on this machine, as the operator's own OS user. If no such client answers before the timeout, the action is denied, never approved. An authorization under §5.12 is an answer given in advance, never an answer to a timeout. An answer from off the machine is a relay answer under §5.10. [137/3#3, 137/2#5]

**D-140.** A paired app on this machine may answer any card the console may answer, with one click. Every answer is bound to its workspace, card, exact action (by hash) and expiry. An answer is refused when it is replayed, or when the card has expired, was already answered, belongs to another workspace, or when the action changed. Exactly one answer commits. The app's answer method is in `specs/138a`. [137/2#5, 137/8#21, 137/9#16]

**D-141.** Delphi spends security effort where it adds a risk that a host agent alone does not:
1. Channels beyond this machine (relay and email answers, federation, remote serve) keep real authentication, and local checks on their input stay boundaries. [137/2#7]
2. Input that is not the operator is bounded: Host and Origin checks on a loopback listener against DNS rebinding, socket and file modes against other OS users, checks on imported bundles. A browser runs as the operator, but the page inside it does not have the operator's reach. [137/2#8]
3. Lessons, the knowledge base, shared memory and queued jobs keep taint, provenance, review before promotion, undo and history. Approving one action never promotes its inputs or waives an outbound control. No surface turns a seat's or a host's input into `user_ratified`. [137/2#9]
4. Outbound actions from tainted spans ask first (`specs/145`), and labels gate the sinks (`specs/141`). [137/2#10]
5. Unattended work has budgets, the audit trail and the carrier's own sandbox where it has one, because it reads untrusted text with no one watching. [137/2#11]
6. Credentials are not spread to every process and never written into job files or logs. [137/2#12]
7. A Xenia signing key stays a file, and signing stays behind its existing confirmation, as delegated authority. The confirmation guards the operator's intent; the signature's recipients are covered by Xenia's own trust rules. [137/2#13, 137/11#6]

[137/2#6]

**D-142.** Delphi never uses Apple code signing or notarization. This is the operator's decision of 2026-11-21 ("never"). [137/1.2#3]

### The carrier's own sandbox

**D-143.** `[harness.<cli>] native_sandbox` is `"unattended"` (default), `"always"` or `"never"`, and is ratified. Under `"unattended"`, every seat except the interactive session's own turn-by-turn seat starts with the carrier's sandbox on, where it has one: dispatched seats, headless `delphi run`, background jobs, resumed work, Council and Panel seats, reviewers. The interactive seat is sandboxed only under `"always"`. Whether a client is attached is not consulted, because a read-only app watching is not supervision. There is no per-run opt-out; `"never"` is that choice. [137/4.3#2, 137/11#9]

**D-144.** Per carrier: [137/4.3#3, 137/6#5]
- **Claude Code:** a `sandbox` block in `--settings` with `failIfUnavailable` (it refuses to start rather than run unsandboxed), `autoAllowBashIfSandboxed = false` (every command still reaches Delphi's gate) and `allowUnsandboxedCommands = false` (a command cannot ask to leave the sandbox). It covers the `Bash` tool only; file tools stay under Delphi's permission bridge. Writes are allowed in the working directory and the seat's scratch. The CLI starts Delphi's bridge outside the `Bash` sandbox, so the bridge stays reachable. The network policy is the carrier's default, not set by Delphi. The denial check of D-145 is built for this carrier only.
- **agy:** `--sandbox`, shell only; `requested` at best, because its read and write limits and its fallback are not documented and cannot name `<home>/run/`.
- **Codex:** always `--sandbox read-only` with its shell off (`specs/047`), whatever the setting; `requested`, never widened.
- **Copilot:** `none`, because its sandbox is set only interactively (`/sandbox`) and Delphi's Copilot seats have no shell tool for it to cover.

**D-145.** The receipt records evidence. `on`: the launch's denial check passed (a write outside the worktree and a read of `<home>/run/` were refused, inside the sandbox). `requested`: the flag was passed and no check ran, or the carrier can fall back silently. `none`: the carrier has no sandbox. `off`: disabled. [137/4.3#4]

**D-146.** When the sandbox is not on, the seat still runs, its receipt says so, and the doctor lists the carrier. The worktree, scratch and Delphi's bridge must stay reachable inside it, or the carrier is `none`. [137/4.3#5]

**D-147.** A carrier's sandbox is defence in depth for unattended seats and satisfies nothing in the charter. It never stands in for the sandbox of §5.5, §5.12's verified sandbox, or spec 145's refusal of tainted execution outside Delphi's OS sandbox. [137/4.3#6]

**D-148.** The fixed reminder (`specs/085`) names what holds for the seat: Delphi's sandbox for its own `shell` tool, the carrier's sandbox where it is on, approval cards otherwise. It never claims the sandbox for a harness seat's own shell, because that shell does not run in Delphi's sandbox. [137/4.4#2, 137/8#5]

## 15. Neighbouring rules kept here

These belong to other areas, but their full text lives in the source units. They move when those areas are written.

**D-149. Lessons.** Arming is retired everywhere in spec 129, with the presence proof and the hourly accept limit, which existed only to ration an armed session. Slices S4 of spec 129 (as far as it arms) and S4a (the dialog probe) are `superseded`. What protects later agents is the taint and review of GOVERNANCE §4, unchanged. The card's text-hash code, origin and digest stay. The operator accepts a lesson card with one click in the paired app or in the console. The explicit commands named next create a lesson already accepted. A lesson the operator gives at the console through `/teach <role> <text>` or `delphi learn teach` is stored as the exact typed bytes, with no model rewriting, and created accepted at `user_ratified`, in workspace scope by default, on probation at once. It is listed as `typed by the operator`, with its text and one-click unteach. Anything else (free chat that asks a role to remember something, an agent's draft, research, a page, a bundle) makes a card that needs the operator's one accept. A host may draft the card. No host call creates an accepted lesson, and there is no accept in a host's chat. The reason: the accept goes through Delphi's broker, so a host, even one with no shell, would declare its own reported text `user_ratified`, and taint is computed, never declared (GOVERNANCE §4.3). Parity does not cover this, because the grant is Delphi's and not the host's own reach. The daemon cannot check that a text came from the operator's turn, and probation only counts uses. No app composer for typed lessons is added: it would reverse 129 OD-8, needs its own method and grant, and belongs to `specs/138a`. [137/5.2#2, 137/5.2#3, 137/5.2#4, 137/8#4, 137/8#20]

**D-150. Standing consent.** The amount is `[access] standing_foreign_tokens` (default 0), read only from the ratified copy, so a change takes effect only after the operator ratifies it. It is not in `[seats]`, because that is read from the live `config.toml`, which a host agent with a shell can edit. Under one lock, the daemon sums the last 24 hours of standing-consent spend and the ceilings of standing seats still running, adds this seat's ceiling, compares, and records the reservation before the seat starts. Actual tokens replace the reservation when the seat ends. `max_foreign_seats` and `max_foreign_tokens` are per Council or per call, so this sum is the only cumulative bound. Standing consent is refused for a session with a live private-read mark, because it would send host-supplied text to another vendor with no per-call yes. The call then needs `operator_confirmed`, which is host-reported; the caps bound a seat either way. [104/12#6, 104/12#7]

**D-151. Relayed Panels.** A batch is checked completely before anything is stored: every seat a host seat of this Panel, none twice, none already submitted, the round correct, the Round 2 shape. The check comes first because `barrier.put` cannot be undone. A Round 2 shape refusal names only that seat and the required closing lines, never stance text. Each stance carries `submission: "single" | "batch"`, and not who submitted it, because the server cannot tell a seat from the moderator. If any Round 1 stance came in a batch, the record and card say `isolation: host-reported, relayed` and `blind_round_1: host-reported`. The ruling's note then says that Delphi held the release barrier but could not see whether the host kept its seats apart. The skill tells the moderator to start all seats of a round in parallel, each in its own subagent with only its brief, and not to read or summarise a Round 1 answer before submitting the batch. [104/12#8, 104/12#9]

**D-152. Witness.** A Round 1 batch may carry `witness: {independent: true, how}`, with `how` at most 200 characters, flattened. Anything else is refused as malformed and nothing is stored. The record and card say `independence: witnessed by the moderator (host-reported): <how>` when every Round 1 batch carried it, else `independence: not witnessed`. Single submissions are as before and need no witness. The witness is a recorded attestation, not a new trust level. `counts_as_independent_review` is true only when no Round 1 batch lacks a witness and at least two known model families gave stances, because a witness says the seats ran apart, not that they differ. Families are counted as the Panel's `families` line counts them, and a Panel with fewer than two is labelled `homogeneous` (`[H-008]`). `not_independent_because` lists `not witnessed` and `single family`; it is empty, and absent from the record, when the Panel counts. A record without it is read as `not witnessed`. The card's fixed line names every reason; for `single family` it says "only one model family gave stances (single family), so its seats may share blind spots". The `reviewed-by` lint says the record's reasons. No gate requires a counted review. [104/12#10, 104/12#11]

## 16. Acceptance checks

`login` means `crates/delphi/tests/daemon_login.rs`. Those tests use stand-in `launchctl` and `systemctl` and write no real login item [155/8#3].

| Check | Rules | Source and test |
| :-- | :-- | :-- |
| A daemon with no inherited descriptor takes the lock by path. Two concurrent starts leave one; the loser exits 4 and touches nothing of the winner's | D-3 to D-6 | 137/8#10, 136/6#2, 137/9#7 |
| A launcher that cannot attach prints the paragraph with pid, time and `started_from`, and exits non-zero. The lock loser logs it. An absent or stale file gives "no details yet" | D-10, D-11 | 136/6#3 |
| With `FOO_TOKEN` and `DYLD_INSERT_LIBRARIES` in the launcher, the daemon and its helpers have neither, and no `DELPHI_AUTHORIZED_RUN`. With `env:FOO_TOKEN` named, the daemon and that endpoint's seat alone have it. A reserved name in `env_pass` is a config error. A start lacking a credential still starts and names it | D-34, D-35, D-38, D-40, D-42 | 137/8#6 |
| `env_pass` passes exactly the listed names, only once ratified | D-38 | 137/8#7 |
| `PATH` follows its three cases. `env_allow` names and `DELPHI_*` settings pass. A credential ratified at run time works without a restart and appears in no file or log. A bad recorded path is a doctor error. `cargo build` of a fixture crate and a script-based CLI run from a seat | D-36 to D-39 | 137/8#8 |
| No plist, unit, argument or log line holds a synthetic credential or the secret. The handoff file is gone after reading; the next start removes a crashed one | D-41 | 137/8#9 |
| Readiness needs the presence file and a hello with the attempt id; a stale file fails | D-28 | 137/8#11 |
| On macOS the parent is `launchd`, the plist is 0600 in `<home>/run/`, nothing from a start is in LaunchAgents. On Linux, `systemd --user` and `setsid` are tested separately, each in its own session. The environment and no-value checks hold per backend. D-32's cases end as defined | D-25, D-32 | 137/8#12, 155/7#10, 137/9#8; existing starter tests |
| A source test fails on a new direct spawn outside spec 092 | D-24, D-31 | 137/8#13 |
| A failed attempt removes only its own things, leaves a later daemon alone, prints reason and log path, exits non-zero. Old and new versions never run together | D-7, D-29 | 137/8#14 |
| `started_from` and the attempt id are present; an old daemon shows `unknown`; update's restart replaces it | D-30 | 137/8#15 |
| The secret works in exactly one hello, in time, at its own daemon. The id alone gets nothing. The TTY challenge still works. `delphi mcp` never holds a console token | D-15, D-27, D-82 | 137/8#19, 137/9#13 |
| The macOS item: one 0600 plist in a temporary home, the stable path and arguments as separate strings, no environment block | D-45a, D-45c | 155/7#3; `login` `mac_item_has_args_only` |
| Linux: one unit, then `systemctl --user enable` | D-45d | 155/7#4; `login` `linux_unit_is_enabled` |
| Refusals name their cause: scratch home, seat, no terminal, no stable path, elsewhere (with the command line) | D-45b, D-45e, D-45f | 155/7#5; `login` `refusals_name_their_cause` |
| An unmarked file: both commands refuse with no service call recorded. A marked one: unload, then remove. A second `disable` succeeds. A running daemon stays, and the command says so | D-45g, D-45h | 155/7#6; `login` `lifecycle_touches_only_its_own_item` |
| `enable` lists a missing path, `env:` credentials and an exported backend | D-45j | 155/7#7; `login` `enable_lists_what_a_login_start_may_lack` |
| The arguments parsed from the generated files record `origin: login`; `status` shows the three outcomes; with a daemon answering, nothing starts | D-45k | 155/7#8; `login` `status_names_a_login_start_from_the_generated_item` |
| The brief: down line with no file and with a dead pid; nothing with a live pid (even a non-daemon) or an unreadable or unparsable file; start-in-progress line for a held lock or a handoff file; never connects; `session_brief` agrees | D-67 | 155/7#9, 155/8#4; `host_hooks::tests::brief_says_only_when_the_daemon_is_surely_down` |
| No tool, hook or `--yes` reaches `daemon login`; the seat refusals hold | D-45l | 155/7#11; `login` `no_mediated_path_installs_the_item`, `mcp_host::tests::no_tool_names_daemon_login` |
| After `enable` and an update, the item starts the new binary for `install.sh`, a custom directory and Homebrew | D-45b | 155/7#12; `login` `item_survives_an_update_per_install_method` |
| Spaces, `%`, `$` and a leading `-` survive in plist and unit (`systemd-analyze verify` where present) | D-45c, D-45d | 155/7#13; `login` `arguments_survive_quoting` |
| A failure at each step is reported and finishable; a real unload error leaves the file; a rerun finishes | D-45h, D-45i | 155/7#14; `login` `partial_failure_is_reported_and_finishable` |
| By hand before the login item merges: a real macOS and a real Linux login, with enable, update, log out and in; the result is recorded | section 5 | 155/8#6, 155/9#8 |
| The presence file is written when ready, 0600, removed on clean shutdown; no field is a secret | D-46, D-47 | 130/6#2, 130/6#3 |
| `discover` returns the live daemon as running and the stale one as stopped, and skips non-JSON, a symbolic link and a file over 4 KiB. A socket with no file is `older daemon` | D-48, D-54 | 130/6#4, 130/6#5 |
| The summary uses only `observe.state`; the narrator list and `app_grants.toml` are unchanged | D-56, D-66 | 130/6#6, 136/6#32 |
| Two daemons and no name: start screen. One: attaches. None: the empty state with the command | D-60 | 130/6#7 |
| By hand, once, where a display is available: two scratch homes' worth of workspaces (`delphi init --home <tmp>`, never the real `~/.delphi`), both daemons up, the built app started with `DELPHI_HOME` set, the screen read, one card clicked, the title row's switcher used | D-58, D-60, D-61, D-63 | 130/7#4 |
| `attach` with an unlisted hash is refused and changes nothing | D-58 | 130/6#8 |
| A waiting card sorts first and offers no answer. A stopped or `not running` card has a copy button and starts nothing. The name is a button with one workspace. A shared name shows the path | D-51, D-55, D-61 to D-63 | 130/6#9, 130/6#10, 136/6#28 to 136/6#31 |
| Nothing animates under reduced motion | D-64 | 130/6#11, 136/6#25 |
| Both list implementations agree on one fixture home and skip a link, a file, a folder with no `config.toml`, another user's folder and a 65th entry | D-53, D-66 | 136/6#15 |
| `started_from` shows as one of five words, tested in each reader | D-50 | 136/6#24 |
| The spawn-site list holds exactly four app sites; a fifth fails | D-65 | 136/6#26 |
| For shell-hostile names (spaces, quotes, `$`, a leading `-`) and a non-default home, `sh -c` on the copied text reaches the right workspace and home. One outside the home gets no command | D-52 | 136/6#41 |
| With 70 folders and more than 8 daemons, nothing unchecked is `idle`, and the overflow line names the count and command. A late event from A is not shown under B | D-57, D-59 | 136/6#42 |
| A key from A works at B with the same grants; another home's key is refused; after a revoke at A, B refuses the next call and closes the open stream. If the cross-daemon half fails, work stops for review | D-69 to D-71 | 136/6#11 to 136/6#14, 136/3.5#7 |
| A second console is refused with the full-screen and the plain console each holding the seat. While it is held, these attach: `delphi pages`, `decisions`, `daemon status`, `mcp`, `status`, `run`, the job runner and the app | D-73 | 136/6#4 |
| For both the full-screen and the plain console: its two connections share one seat and it does not refuse itself; either connection may die without losing the seat, and the console binds it again; SIGKILL of the console frees it, and the next console gets it | D-74 | 136/6#5 to 136/6#8, 136/10.1#14 |
| The take, reconnect, daemon-restart, lost-reply, self-lockout and version-skew cases behave as stated. Dropped connections, restart, lost reply and version skew are tested with both real consoles | D-75 to D-77, D-80 | 136/10.1#14, 136/6#9, 136/6#18 to 136/6#23, 136/6#38, 136/6#39, 136/6#44 to 136/6#46 |
| One test per caller for who sends `driver`. Never: `launch_ui`'s own connection, `run`, the research follow, `pages`, `decisions`, `timers`, `private-read`, `app`, `daemon status\|stop\|restart`, the job runner, `mcp`, the relay, the app | D-79 | 136/6#16 |
| `driver` without a console token is refused on the app, host, relay and narrator sockets; the same client without it attaches | D-79 | 136/6#49 to 136/6#53 |
| With both real consoles: queued answer after a take, late close, a concurrent claim and take. Also two concurrent takes and two concurrent claims. A state-changing request stalled between its generation check and its write while a take runs, repeated 100 times | D-78 | 136/10.1#14, 136/6#34 to 136/6#36, 136/6#47 |
| With no socket file, the real MCP result has line 1 equal to the fixed sentence and line 2 with every field; `next` names the resolved workspace, or no flag | D-84, D-85 | 154/9#2 |
| Fake peers: no listener is not running; another connect error or a drop in hello is unreachable; part read, all read then closed, and never answered are each no answer | D-83 | 154/9#3 |
| Every command quoted in a `next` parses through the real `CMDS` table, flags and values included, and `--workspace` equals the resolved workspace. Every such `next` begins "Ask the operator" or "Tell the operator", or names `delphi status` for the operator | D-85, D-89 | 154/9#4 |
| Every process-start call in `mcp_host.rs`, `mcp_daemon.rs` and `mcp_serve.rs` is on a named allowlist with a reason and unreachable from failure paths. A counting hook records zero starts. The older no-start test stays | D-89 | 154/9#5 |
| Line 1 starts with its word for all three. The Council mapping holds, with one JSON object in the result | D-84, D-86 | 154/9#6 |
| A listed read gets "Try once more"; any other or unlisted method gets "Do not send this again" | D-85 | 154/9#7 |
| `socket_wait` is slow for `host.ask_family` and `host.review` | D-91 | 154/9#8 |
| Two failed hellos, then success on the third attempt. Three failures: exactly three attempts and no request. A partial write: one request, no second connection, no `os error`. A silent peer: one request | D-87, D-88 | 154/9#9 |
| New user-facing strings hold no spec number and none of "seat", "family", "carrier", "attestation", "Sigstore", except the name `DELPHI_SKIP_ATTESTATION` | D-85 | 154/9#49 |
| An ask answered within the hold returns in one call; a slower one returns an id, then the answer with a `display` line. Another session is refused. `cancel_job` ends it. Cancel before the id, or a closed input, stops the seat. The golden tool list and catalog are regenerated | D-93 to D-97 | 104/2#8, 104/12#3 |
| A waiting call with a token gets at least one line before its reply and none after; without a token, none. No question, answer or tail text. A marked session gets the fixed phrase | D-99, D-100 | 104/3#7 |
| A quick call after a waiting one is answered first. Of nine waiting calls, eight run. A cancelled request gets no reply and serving continues. 200 mixed requests parse line by line. The pack cap holds under 20 parallel calls | D-98, D-102, D-103 | 104/4#8 |
| The narrator list is named by a test that tries every mutating method | D-18 | 005/2.1#13 |
| The broker boundary: each act is tried through the bridge and its token; a tainted queued job is restarted and resumed | D-121, D-136 | 137/8#18, 137/9#12 |
| Stale, duplicate, other-workspace and changed-action answers are refused; one commits under concurrent answers | D-140 | 137/8#21, 137/9#15 |
| Each kind of unattended seat starts with its sandbox requested and an interactive one does not; `always` and `never` do as named; the receipt needs evidence | D-143, D-145 | 137/8#16 |
| Inside the sandbox the seat uses its worktree, scratch and bridge, and is refused an outside write and a read of `<home>/run/`. A stand-in in CI; one live run per carrier, recorded in the tracker | D-145, D-146 | 137/8#17 |
| The reminder's test fails if it claims the sandbox for a harness seat's own shell | D-148 | 137/8#5 |
| GOVERNANCE carries §5.4 and §5.13, ratified. Each listed spec carries its note, citing `specs/137` §2, and `delphi lint` passes. The four corrected facts of 137 §5.1 item 4 match the code they describe. The arming clauses are marked retired and no code arms | D-134 to D-139, D-149 | 137/8#2 to 137/8#4 |
| Typed bytes are stored verbatim; free chat and agent drafts make cards; no host call creates an accepted lesson | D-149 | 137/8#20, 137/9#14 |
| Of N parallel requests over the standing amount, exactly the number that fit run | D-150 | 104/12#6 |

## 17. Conflicts for the operator

**C-1. Does `delphi mcp` start a daemon?** 137 §4.2 item 2 lists "`delphi mcp`'s auto-start" as a user of the one starter, and items 4 and AC-12 and AC-18 assume it. 154 OD-2 and §3.3 say the MCP server never starts one. [137/4.1#7, 137/4.2#7, 137/4.2#9, 137/8#13, 137/8#19, 154/3.3#2, 154/10#9 to 154/10#12] Code: it never starts one (`mcp_daemon.rs:4`, and an allowlist test at `:382-397`). Recommendation: 154 wins. Strike the auto-start from 137. This text follows 154.

**C-2. Does every token need a terminal?** 005 says "Tokens are issued only to clients attached to an interactive TTY". 130 has the app take a narrator token by itself, and `delphi mcp` uses the host socket with no terminal. [005/2.1#10, 130/3.3#2, 137/4.2#9] Code: only console and relay tokens need a terminal; narrator and host tokens do not (`crates/delphi-core/src/server.rs:912-922`, whose comment cites an operator decision of 2026-10-25 for the narrator). Recommendation: state the code's rule.

**C-3. New attachments during an Amber command.** 005 requires confirmation for a new narrator attachment. 130 has the app open narrator connections unprompted, up to every 5 s. [005/2.1#18, 130/3.3#2, 130/3.3#7] Code: `auth.issue` refuses every scope, host included, while the Amber flag is set (`server.rs:926-928`). The list then cannot summarize that daemon, and by the code's stages a host would see `daemon_unreachable`. Recommendation: the operator decides whether read-only narrator and host tokens are exempt. Until then 005 governs.

**C-4. Two printed command forms ignore the selector rule.** 136 says every printed command uses the quoted selector with `--home`, and none for a workspace outside the home. 154 fixes `delphi daemon start --workspace <name>` with neither. 155's brief line fixes `delphi daemon start` with no workspace. [136/3.3#5 to 136/3.3#9, 136/6#41, 154/3.2#4 to 154/3.2#6, 155/3.2#4] Code: `start_command` prints the bare name (`mcp_daemon.rs:189-195`). Recommendation: 136's rule wins. Change 154's and 155's texts before 155 is built.

**C-5. The start timeout.** 005 says 5 s. 137 replaces the mechanism and names a "start timeout" with no number. [005/2.1#6, 137/4.2#9] Code: 15 s for the starter (`START_TIMEOUT`); 5 s remains in the authorized-run path (`READY_TIMEOUT`) (`crates/delphi-core/src/spawn.rs:26-34`). Recommendation: write 15 s and 5 s into the rule.

**C-6. Reattach at start.** 130 says the switcher does not remember the last daemon. 136 OD-5 recommends reattaching to the last workspace and calls it the operator's decision. [130/9#3, 136/9#8] No answer is recorded in the units. Code not checked. Recommendation: record the operator's answer. D-60 states 130's default.

**C-7. Does the app answer cards?** 130 says "The app never answers". 137 says a paired app may answer any card the console may. [130/4#3, 137/2#5, 137/3#3] Recommendation: read 130 as limited to the workspace list, which offers no answer (136 AC-13). The answer method is spec 138a's. D-62 and D-140 follow this.

**C-8. `--workspace=<name>` or `--workspace <name>`.** 155 uses the first in the generated item, so a leading `-` is never read as a flag. 136 uses the second in printed commands. [155/3.1#2, 136/3.3#6] Recommendation: keep both, one for generated arguments and one for printed commands, unless AC-16's leading `-` case fails.

**C-9. Code differs from an approved list.** The narrator list in code has `kb.get` and lacks `observe.diff` (`server.rs:42`; source 005/2.1#13). `mcp_daemon.rs:101` logs with component `mcp`, which is not on 039's list (`elog.rs:45`; source 039/2#3). Recommendation: find the approving text for each, or correct the code.

**C-10. Open question: a Dock badge and a notification for "needs you".** They need a Tauri plugin and an amendment to `specs/111` §2 and the dependency gate. 130 asks whether this is worth a spec of its own. [130/9#2, 130/1.1#4, 136/1.1#7] No answer is recorded in the units. The dependency gate (`app/dev/check-deps.mjs`) refuses such a plugin. Recommendation: the operator answers, or leaves it closed. D-65a states the current rule.

Overlaps already settled by the later text:
- the client-held lock and passed descriptor: 137 over 005 [005/2.1#3 to 005/2.1#6];
- "nothing in LaunchAgents" applies to per-start jobs: 155 over 137 [155/10#3];
- `ask_family` takes the slow wait: 154 over 104 A1 [154/5.1#2];
- keys are per home, the start command is `delphi daemon start`, and the name is always a button: 136 over 130;
- an unanswered daemon is `not checked`: 136 over 130 [130/3.3#7];
- 155 AC-1 omits `--origin=login`; its §3.1 item 1 and AC-6 include it.

## 18. Limits not verified

- That a LaunchAgent running a one-shot start at login reaches `gui/<uid>` and the daemon starts [155/11#2].
- That `launchctl bootout` of a `RunAtLoad`-only job that already ran behaves as D-45h assumes [155/11#3].
- D-32's cases, also at login: protected folder, keychain after an update, no GUI session [137/6#7, 155/11#4].
- `systemd-run --user` and `setsid` on a real Linux machine [137/6#6, 137/10#2, 155/11#5].
- No person has run the Homebrew install; its test uses a stand-in [155/11#6].
- That the brief's file read and one signal-0 call fit 400 ms on every machine [155/11#7].
- Carrier sandboxes were read from the installed CLIs (Claude Code 2.1.334), with no live denial check [137/6#5, 137/10#2].
- A launchd job gets 11 variables and `PATH=/usr/bin:/bin:/usr/sbin:/sbin`. This was observed on macOS 26.6.2 [137/6#3, 137/6#4].
- User-facing strings that call a confirmation a security check are fixed as they are met, not swept [137/10#3].
- The cost of the parity posture is not measured [137/10#4].
- Whether operators run two consoles on purpose is not measured [136/8#4].
- One seat of one model family checked the admission table [136/8#5].
- The per-home key was read from code when 136 was written; its test is the proof [136/8#3].
- A process recycled onto a stale pid and socket path would pass D-48's pid comparison [130/2#6].
- Log redaction is by pattern. A secret of unknown shape in a logged field would be written. The harness stderr tail is the one place where text written by a third-party program reaches the log at the default level. It is capped at 4 KB, redacted and escaped, and the log is outside agent reach (D-128) [039/6#2].
- About 240 `eprintln!` calls, the sandbox and adapter crates, and silent `let _ =` sites do not reach the log [039/6#3, 039/5#3].
- Deferred for the log: recording the time a hot path waits on a lock, `delphi logs --grep`, shipping records to a collector, and a console view of the log [039/6#3].
- Resending `host.ask_family` is not safe. A request key is deferred until `daemon_no_answer` on an ask appears in the error log [154/10#14].

## 19. Units kept in their own specs

These units were in the source set but state no daemon rule. They are not carried here, and their specs remain the authority.

| Units | Subject | Stays in |
| :-- | :-- | :-- |
| 154/9#10 to 154/9#30, 154/9#32 to 154/9#36, 154/10#13, 154/10#15, 154/12#10, 154/12#11 | the Claude bridge offer, its gate, credential storage and rollback | `specs/154` §4 |
| 154/9#37 to 154/9#39 | help text for `connect`, the console and install | `specs/154` §6 |
| 154/9#40 to 154/9#48, 154/10#2 to 154/10#7, 154/10#17, 154/10#18, 154/12#2 to 154/12#7 | `install.sh` and build records | `specs/154` §2 |
| 137/5.1#3 to 137/5.1#7, 137/5.3#2 | which specs receive a wording note or coordinate with 137 | `specs/137` §5 |
