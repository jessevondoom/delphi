---
id: spec-154
title: "154: A tester's first step: install without gh, answers that say what to do, a Claude-only setup that can research, and an ask that does not spend unseen"
author: architect
timestamp: "2026-12-12T18:00:00Z"
status: draft
reviewed_by: []   # no review yet; under spec 153 this spec needs a cross-family red-team read, a Council, an operator-approved Panel, or the operator's quoted waiver before approval
source_type: internal_generated
confidence: medium   # every code fact below was read at main 1535273a (0.7.3); nothing was run
source_mission: 2026-10-23-foundational-design
tags: [install, onboarding, mcp, daemon, setup, doctor, bridge, ask-family, testers]
amends: "specs/076 §3.3 (tier 2 also when gh is missing or signed out); specs/062 §8 (the shape of a host's answer when the daemon cannot be reached)"
---

# Spec 154: A tester's first step

## 1. Scope & Objectives

The operator is about to invite more testers. Three code paths stop a new tester at the first step, and a fourth costs them tokens without saying so. This spec fixes those four and nothing else. Making the desktop app the main interface is planned separately (specs 137, 138a/b, 146) and is not part of this spec.

| # | Stops the tester when | Fix |
| :-- | :-- | :-- |
| 1 | they install with the documented anonymous `curl … | sh` and have no signed-in `gh` | fall through to the build's own release-signature check (§2) |
| 2 | a host tool answers `daemon_not_running`, or reports a running daemon as not running | an answer with a plain `text` and a `next` that names the exact command; tell "not running" apart from "not reachable" (§3) |
| 3 | they have only a Claude subscription: research keeps nothing | `delphi setup` offers the bridge with one line and a y/N; `delphi doctor` says the same in one line (§4) |
| 4 | `ask_family` with a diff fails with "Resource temporarily unavailable (os error 35)" | the right socket wait, a bounded retry only where a retry cannot start anything twice, and a plain answer (§5) |

### 1.1 What is true today (cited)

- **install.sh.** `install.sh:47-48` sets `GH_OK=1` only when `gh` exists and is signed in (or `GH_TOKEN`/`GITHUB_TOKEN` is set). `install.sh:133-134` stops the install when `GH_OK != 1`, unless `DELPHI_SKIP_ATTESTATION=1`. The tier-2 check (`"$bin" release status | grep -Eq '^release [^:]+: signed by '`, `install.sh:142-146`) runs only when `CHECK=none` survives, which happens only when `gh` is signed in and no attestation exists (`install.sh:127`). `install.sh:5` says "a public repository also works anonymously: curl … | sh".
- **The trust list is empty.** `release-keys.json` is `{"keys": []}`, and `crates/delphi/src/release.rs:17` compiles it in. So `release::status()` is `Unsigned` for every build, `delphi release status` prints `unsigned` (`release.rs:65-67`), and the tier-2 check fails for every release today. Spec 036 §4: "Until step 3 nothing changes for anyone." Spec 036 §8 Q2: one key now, "two before anyone but you installs releases … do it when the first outside operator appears."
- **What the release signature covers.** Spec 036 §3: the manifest of the seed files only. "What the signature does not vouch for: the Rust code." Spec 076 §3.3 already calls tier 2 weaker than tier 1: "the build reports its own signature, so it catches an unsigned or accidentally altered build, not an attacker who can replace the release files with a binary that lies."
- **`daemon_not_running`.** `crates/delphi-engine/src/mcp_daemon.rs:71` maps *every* `Client::connect` error to one string: "daemon_not_running: Delphi's daemon is not running for this workspace, so nothing was recorded. Start `delphi` in a terminal, or keep working in pack mode …". `mcp_host.rs:156-167` (`council_unavailable_for`) and the guide (`docs/guides/using-delphi-from-other-tools.md:150`) rely on that prefix. Since spec 146, `delphi` opens the desktop app when it can (`docs/reference/cli.md:11-18`). Spec 136 §1.1 names the command that starts a stopped workspace: `delphi daemon start --workspace <name>` (spec 137 S2a).
- **The pattern to copy.** A research run that keeps nothing carries `empty: {reason, causes, text, next}`, and the answer repeats `text` and `next` (`docs/troubleshooting.md:60-79`). The `council_unavailable` answer keeps the old first line and adds one JSON line a host can parse (`mcp_host.rs:140-152`).
- **Claude subscription only.** `docs/troubleshooting.md:81-88`: a harness endpoint never serves a single call, so the scout keeps no claim. `delphi doctor` already warns about this (`crates/delphi/src/doctor.rs:391-401`, `check_single_calls`), in one sentence of about 120 words. `check_bridge_clis` (`doctor.rs:408-431`) says whether each CLI is eligible. `delphi setup` adds `claude-sub` as a harness endpoint (`crates/delphi/src/setup.rs:328-343`) and never mentions the bridge (`setup.rs:621-728`). The bridge flow takes setup's own `Ui`/`Env` traits (`crates/delphi/src/bridge_cmd.rs:26`, `run_for` at `:169`), refuses inside an agent's shell (`:328-331`, `crate::xenia_terminal::inside_an_agent_seat()`), and needs stdin and stdout to be terminals (`:348-353`). `docs/reference/cli.md:136` documents it.
- **ask_family's error 35.** `Client::read_value` treats `WouldBlock`/`TimedOut` as a read timeout (`crates/delphi-core/src/client.rs:77`). `ClientError::Io` displays the raw `io::Error` (`client.rs:32`), which on macOS reads "Resource temporarily unavailable (os error 35)": a socket read timeout is reported as EAGAIN. `HostLink::call_within` passes that through as text (`mcp_daemon.rs:72-81`). `socket_wait` gives `host.ask_family` and `host.review` the 20 s wait (`mcp_host.rs:41-47`, the list at `:44` names neither), and `ask_job` uses it for the first call (`mcp_host.rs:1294-1304`). In diff mode the daemon runs `self.diff_read(&c, &d).await` *before* it creates the task id (`crates/delphi-engine/src/service.rs:2006-2009` against `:2029`). It then writes `task.created` and spawns the jobs (`:2034-2059`) whether or not the MCP process is still listening. The comment at `mcp_host.rs:39-40` names this failure: "a socket that gives up first reports an error to the host while the daemon carries on, and for a foreign seat goes on spending."

### 1.2 Non-goals

- The desktop app as the main interface, onboarding screens, or anything in `app/` or `ui/`.
- Making the release key, or splitting the dev and release keys (spec 036 §4, §8 Q2). That is the operator's act. OD-1 says why it gates fix 1.
- Starting the daemon from a host tool (OD-2 recommends against it).
- A `copilot`-only setup offer (OD-5).
- A request key that would make `host.ask_family` safe to resend (OD-4).

## 2. Fix 1: install without `gh`

### 2.1 Behaviour

The installer checks the download in this order. Only item 2 changes.

1. **Attestation** (unchanged): with `gh` signed in and an attestation on record, `gh attestation verify --signer-workflow …/release.yml` must pass. A failure stops the install and never falls through.
2. **Release signature** (widened): used when no attestation exists (as today) **or when `gh` is missing or not signed in** (new). The unpacked build must report `signed by` a key in its trust list (`install.sh:142-146`, unchanged). `install.sh:133-134` no longer stops the install. The path to tier 2 is set explicitly: `CHECK=none` stays the condition, and the reason is kept for the message (`WHY=no-attestation` or `WHY=no-gh`).
3. **Neither** (unchanged): stop and install nothing, unless `DELPHI_SKIP_ATTESTATION=1`.

`DELPHI_INSECURE_TEST=1` and `DELPHI_SKIP_ATTESTATION=1` keep their meaning and their place before item 2.

### 2.2 What the tester reads (plain words; the exact strings are fixed by tests)

- Tier 2 passed after `gh` was missing:
  `The build's origin could not be checked: the gh CLI is missing or not signed in. The build says it carries a valid maintainers' release signature. That is the build reporting on itself: it shows this is a signed release, not who served the file to you.`
- Tier 2 passed after no attestation (today's line at `install.sh:145`, unchanged).
- Neither check possible, after `gh` was missing:
  `Who built this download cannot be checked: the gh CLI is missing or not signed in, and the build carries no maintainers' release signature. Install gh and run gh auth login, then run this again. Or run it again with DELPHI_SKIP_ATTESTATION=1 to install on the checksum alone. Nothing was installed.`
- The header comment (`install.sh:21-24`) says the same in two sentences. `-h` still prints lines 2 to 24: keep the range in step with the text.

### 2.3 The trust question: a build vouching for itself

**It is weaker than attestation, and the spec says so.**

- **Attestation is checked against something outside the download.** `gh` verifies a Sigstore-signed record from GitHub's attestation store against the SHA-256 computed on this machine, and pins the workflow that made it. It proves which workflow built these exact bytes.
- **The release signature is the downloaded program's own answer.** The installer runs the program it has not yet trusted (`--version`, `release status`) and greps what it prints. A hostile program prints `signed by …` as easily as a real one. Against someone who can replace release files, tier 2 proves nothing. It catches accidents: an unsigned or development build, a wrong asset, a partly altered build whose seed files no longer match their signature. Even a valid signature covers the seed files, not the code (spec 036 §3).
- **Tier 2 also runs an unverified program.** Tier 1 runs the program only after its attestation passed. Tier 2 runs it before anything vouches for it.

**Why it is still acceptable as a fallback:**

1. **`curl … | sh` already trusts the origin completely.** The installer script comes from the same release as the program, and nothing checks the script. Whoever can replace release files can replace `install.sh` and delete every check. So with no `gh`, the trust root is already "whoever can publish to the repository's releases". Tier 2 does not push it lower, as long as the text does not claim more (§2.2).
2. **The tester's real alternative is weaker.** Today the error tells a no-`gh` user to set `DELPHI_SKIP_ATTESTATION=1`, which checks the checksum alone, from the same origin as the file. Tier 2 is strictly stronger than that.
3. **The rule tier 1 protects still holds.** "Where attestations are available, tier 1 is used and cannot be bypassed" (spec 076 §3.3) guards against an attacker forcing a fall-through. An attacker cannot uninstall `gh` from the tester's machine, and a tester with `gh` signed in still gets tier 1. The only people who reach the new path are those who today get nothing or the checksum alone.

**What it does not fix:** with the trust list empty, tier 2 refuses every build (§1.1). Fix 1 helps testers only once a key exists (OD-1).

## 3. Fix 2: answers that say what to do when the daemon cannot be reached

### 3.1 Three cases, told apart

`HostLink::call_within` (`mcp_daemon.rs:69-83`) sorts its failures by stage and by `io::ErrorKind`:

| Case | When | `error` word |
| :-- | :-- | :-- |
| not running | connect fails with `NotFound` or `ConnectionRefused` (no socket file, or nobody listening) | `daemon_not_running` |
| not reachable | any other connect error (permission denied, `WouldBlock` from a full queue, anything else) | `daemon_unreachable` |
| no answer in time | a read times out (`WouldBlock` or `TimedOut`) after the request was written | `daemon_slow` |

### 3.2 The shape

Two lines, the pattern of `council_unavailable` (`mcp_host.rs:140-152`):

- **Line 1** keeps the token prefix hosts and `council_unavailable_for` already look for. Example: `daemon_not_running: Delphi is not running for this workspace, so nothing was sent.`
- **Line 2** is one JSON object: `{"error": "<word>", "text": "<one plain sentence>", "next": "<one sentence naming the exact command>", "starts_daemon": false}`.

The texts. `<name>` is the workspace the MCP process resolved; with none resolved, the `--workspace` flag is left out.

- `daemon_not_running`. text: `Delphi is not running for this workspace, so this tool could not run. Roles, skills, specs and memory still work without it.` next: ``Ask the operator to run `delphi daemon start --workspace <name>` in a terminal, then try again.``
- `daemon_unreachable`. text: `Delphi seems to be running, but it did not accept the connection.` next: ``Ask the operator to run `delphi daemon status` in a terminal; if it says stopped, `delphi daemon start --workspace <name>`.``
- `daemon_slow`. text: `Delphi did not answer within <N> seconds.` next: depends on the method (§5.2 for `ask_family` and `request_review`). Otherwise: `Try once more; if it keeps happening, ask the operator to run delphi status.`

`request_council` keeps its `council_unavailable` answer. `council_unavailable_for` maps `daemon_unreachable` and `daemon_slow` to `daemon_down` as well. The tool descriptions and `docs/guides/using-delphi-from-other-tools.md:150` gain one sentence naming the three words.

### 3.3 The authority line

The MCP server never starts the daemon (`mcp_host.rs:10-12`, `mcp_daemon.rs:4`), and this spec keeps it that way (OD-2). The answer *names* the command for the operator to run. `starts_daemon: false` states it in the data, so a host cannot read the answer as an offer.

## 4. Fix 3: a Claude-subscription-only setup that can research

### 4.1 Detection (one function, shared)

`single_call_server` moves from `doctor.rs:378-385` into a module both `doctor` and `setup` use, unchanged: it asks the router, so it says what the daemon will do. A setup is **harness-only without single calls** when all four hold:

- no allowed endpoint has a path other than `harness` (the test at `doctor.rs:394`);
- `single_call_server` returns `None`;
- an allowed harness endpoint names `claude`;
- `harness_single::eligibility(&cfg, "claude", …)` fails only because no token is named (the reason the doctor already prints at `doctor.rs:427`).

### 4.2 `delphi setup` offers the bridge

At the end of `setup::run`, after `ratify_config` (`setup.rs:724`) and before "Done", when the setup is harness-only without single calls **and** every one of these holds:

- stdin and stdout are terminals (the test at `bridge_cmd.rs:348`);
- `crate::xenia_terminal::inside_an_agent_seat()` is false (`bridge_cmd.rs:328`);
- `--yes` was not given (setup's `--yes` never takes a credential, `setup.rs:287`);
- this is not `--check`.

Setup then says one line and asks once, default no:

> `With only a Claude subscription, research and topic pages cannot keep anything yet. The fix uses a token from claude setup-token; those calls then count against your plan.`
> `Set it up now? [y/N]`

A yes calls `bridge_cmd::run_for(&CLAUDE, …)` **in this process**, with setup's own `Ui` and `Env`, `from_flags: false`, and the claude test (`bridge_test`, made `pub(crate)`). That runs the bridge's own notice, hidden token input, test call, keychain store and ratification, exactly as `delphi bridge setup claude` does. Nothing new is granted: the default is no, the token is the operator's to make, and the bridge flow still asks the operator to ratify. A no prints ``Later: delphi bridge setup claude``. Without a terminal, or inside an agent's shell, nothing is asked and the same "Later:" line is printed.

### 4.3 `delphi doctor` says it in one line

`check_single_calls` (`doctor.rs:391-401`) leads its warning with one plain line, and the current detail follows on the next line for whoever reads on:

> `research and topic pages cannot run: only a Claude subscription is set up. Run delphi bridge setup claude (it asks for a token from claude setup-token), or add an API key with delphi setup.`

The plain line names `claude` only when §4.1 holds. Otherwise it reads `…only subscription tools are set up…` and names `delphi setup`. `delphi doctor` stays read-only and asks nothing. `delphi doctor --fix`, which already asks before each repair at a terminal (`docs/troubleshooting.md:8`), offers the same y/N as §4.2 under the same four conditions (OD-3).

`docs/troubleshooting.md:81-88` gains the bridge as the first cure for a Claude-only setup, beside the API endpoint.

## 5. Fix 4: `ask_family` and `request_review` time out, and spend unseen

### 5.1 The right wait

`host.ask_family` and `host.review` join the slow wait in `socket_wait` (`mcp_host.rs:44`). The daemon's own work before it hands back the id is the diff read and batching (`service.rs:2006-2018`); the socket must outlast it (the invariant at `mcp_host.rs:39-40`). A test holds both methods on the slow list.

### 5.2 A bounded retry, only where a retry starts nothing

`HostLink::call_within` retries **at most twice**, 250 ms then 1 s apart, and **only** when the failure happened before the method's own request was written: the connect, `auth.issue` or `hello`. Those start no job. A failure after the method's request was written is **never** retried: for `host.ask_family` the daemon may already be preparing the jobs, and a resend could start a second set.

A read timeout on the first `host.ask_family`/`host.review` call answers `daemon_slow` (§3.2) with:

- text: `Delphi did not answer within <N> seconds. It may still be preparing this question and may start it and spend tokens on it; nothing here can stop it without its id.`
- next: `Do not ask again yet. Tell the operator; to see what is running, they can run delphi status in a terminal.`

The raw `os error 35` text never reaches the host; the error log keeps it, redacted (spec 039).

### 5.3 What stays open

After a socket timeout the daemon can still start a job whose id the host never sees. §5.1 makes that rare, §5.2 makes it visible, and neither makes it impossible. OD-4 records the follow-up.

## 6. Where this lives

**Recommendation: one new spec, 154, that names what it amends** (`amends:` in the frontmatter, and a one-line pointer added to spec 076 §3.3 in the spec's own pull request).

- Fix 1 changes the tier rule spec 076 §3.3 owns (076 is about install.sh signing; 074 is about plugin launch and update, so it is the wrong home).
- Fix 2 changes the answer shape spec 062 §8 owns.
- Fix 3 touches setup and doctor (specs 009 and 143).

Three amendments would mean three spec PRs and three build PRs, because a PR may not bundle slices of different specs. One spec lets the five small slices go in one bundle PR (at most 5 slices, about 1,200 lines, each slice its own commit), which suits a deadline set by inviting testers. The cost is a reader of 076 having to follow a pointer; the pointer line pays it.

## 7. Slices

| Slice | What | Files (expected) | Est. | Depends on |
| :-- | :-- | :-- | :-- | :-- |
| D1 | §3: three error words, the two-line answer, texts naming the workspace; `council_unavailable_for` maps all three; the guide's sentence | `crates/delphi-engine/src/mcp_daemon.rs`, `mcp_host.rs`, `docs/guides/using-delphi-from-other-tools.md` | 3 h | none |
| A1 | §5: `host.ask_family` and `host.review` on the slow wait; retry only before the method is sent; the `daemon_slow` text for asks | `mcp_daemon.rs`, `mcp_host.rs` | 3-4 h | D1 |
| S2 | §4.1, §4.3: the shared detection; the doctor's plain first line; the `--fix` offer; the troubleshooting text | `crates/delphi/src/doctor.rs`, a small shared module, `docs/troubleshooting.md` | 2-3 h | none |
| S1 | §4.2: setup's offer, calling the bridge flow in process | `crates/delphi/src/setup.rs`, `bridge_cmd.rs` (visibility only) | 4-5 h | S2 |
| I1 | §2: install.sh tier 2 when `gh` is missing or signed out; the messages; the header | `install.sh`, its tests, `docs/getting-started.md` if it repeats the rule | 2-3 h | none (useful only once OD-1's key exists) |

Order in a bundle: D1, A1, S2, S1, I1 (dependencies first; I1, the install path, last as the riskiest). Five slices take the cross-family review. Each slice is claimed with `delphi forge claim 154 <slice>`.

## 8. Acceptance criteria

1. **AC-I1a.** With no `gh` on `PATH` and a stub build whose `release status` prints `release vX: signed by did:key:… on …`, install.sh installs and prints §2.2's first message. With `gh` present but `gh auth status` failing, the same.
2. **AC-I1b.** With no `gh` and a stub build that prints `unsigned`, install.sh exits non-zero, installs nothing, and prints §2.2's refusal (it names `gh auth login` and `DELPHI_SKIP_ATTESTATION=1`).
3. **AC-I1c.** With `gh` signed in and an attestation that fails to verify, the install stops (tier 1 never falls through), as today.
4. **AC-I1d.** `install.sh -h` prints the updated header in full and nothing from below it.
5. **AC-D1a.** With no socket file, a daemon tool answers line 1 starting `daemon_not_running` and a line 2 that parses as JSON, with `text`, `next` and `starts_daemon: false`. `next` contains `delphi daemon start --workspace <name>` for the resolved workspace.
6. **AC-D1b.** A socket file with nobody listening answers `daemon_not_running`. A connect error of another kind answers `daemon_unreachable`. A read timeout after the request was written answers `daemon_slow`. `council_unavailable_for` maps all three to `daemon_down`.
7. **AC-D1c (fitness).** A test checks that the first two words after `delphi` in every `next` command are a command in the `CMDS` table, so an answer can never name a command that does not exist.
8. **AC-D1d.** No code path in `mcp_host.rs`, `mcp_daemon.rs` or `mcp_serve.rs` starts a process. The existing test at `mcp_daemon.rs:103-107` stays, and a new test asserts no child process after a `daemon_not_running` answer.
9. **AC-A1a.** `socket_wait("host.ask_family")` and `socket_wait("host.review")` return the slow wait.
10. **AC-A1b.** With a fake socket that times out on `auth.issue` twice and then answers, the call succeeds. A fake that times out after the method's request is written gets exactly one request (counted at the fake), and the host sees `daemon_slow` with §5.2's text and no `os error`.
11. **AC-S2a.** For a config whose only allowed endpoint is `claude-sub` and no `[bridge.claude] credential`, the doctor's `7 model-access` warning's first line equals §4.3's line. With an API endpoint allowed, there is no such line (unchanged).
12. **AC-S1a.** With the scripted `Ui`, a terminal, not inside an agent's shell, and a harness-only Claude config: one y/N, default no. "no" prints the "Later:" line and stores nothing. "yes" runs the bridge flow, so the test sees the token prompt and the test call.
13. **AC-S1b.** With `--yes`, with `--check`, without a terminal, or with `DELPHI_SEAT=1` set, nothing is asked and nothing is stored.
14. **AC-all.** No user-facing string added by this spec contains a spec number, "seat", "family" or "carrier" (a test greps the new constants).

## 9. Open decisions

- **OD-1. Fix 1 while the trust list is empty.**
  - (a) Build I1, and the operator makes the release key before inviting testers (spec 036 §4), with the dev/release split of spec 036 §8 Q2, whose trigger is "the first outside operator". Until then testers use the `gh` one-liner (`install.sh:4`).
  - (b) Also add an anonymous lookup of the public attestation API for the computed digest, with `curl` and no signature check, as a pass condition when `gh` is missing. It is independent of the release files (only a workflow in the repository can write that record), but it checks no signature, is rate-limited to 60 an hour per address, and works only for a public repository.
  - (c) Docs only: tell testers to install `gh`.
  - **Recommendation: (a).** Keep (b) as the fallback if the key cannot be made before invitations; it would be its own slice.
- **OD-2. May the plugin start the daemon from a host?**
  - The daemon acts on the operator's behalf: their endpoints and tokens, auto-approved commands inside the OS sandbox, relay answers.
  - A daemon started from an agent's shell inherits that host's environment and process tree, which spec 137 §4.1 (a clean daemon environment, a service-manager start) exists to avoid.
  - It would also let any tool call bring that authority into being without the operator's act. AGENTS.md: "No new code path may act outside the sandbox … or let content read from outside raise its own trust."
  - **Recommendation: no.** The answer names the command for the operator (`starts_daemon: false`). This matches your lean.
- **OD-3. Should the doctor itself ask y/N?** **Recommendation: no.** Plain `delphi doctor` stays read-only and prints the line. Only `delphi doctor --fix`, which already asks before each repair, offers the y/N. Reversal trigger: testers report running `doctor` and not knowing what to type.
- **OD-4. Make `host.ask_family` safe to resend.**
  - Options: a request key the MCP process generates and the daemon remembers for a few minutes; or the daemon checking that the connection is still open before spawning (`service.rs:2059`).
  - **Recommendation: not in this spec.** §5.1 removes the common cause. Open it if `daemon_slow` on an ask shows up in the error log after A1.
- **OD-5. A `copilot`-only setup.** The copilot bridge needs a model and a three-call probe (`bridge_cmd.rs:355-358`). **Recommendation:** leave it out of setup's offer; the doctor's line names `delphi bridge setup copilot` when copilot is the only subscription tool.
- **OD-6. Spec home.** **Recommendation: new spec 154 with pointers** (§6). The alternative is amendments 076-A, 062-A and 143-A, as three PR pairs.

## 10. Simpler alternative considered

- **Docs only.** Tell testers to install and sign in to `gh`, start the daemon, and run `delphi bridge setup claude`. Rejected: each is a step the tester meets only after failing, and the error texts are what they read at that moment. The answers in §3 and the doctor line in §4.3 *are* the docs, delivered where the failure happens.
- **Drop the release-signature check and keep only `DELPHI_SKIP_ATTESTATION=1`, with a better message.** Simpler by one branch. Rejected: tier 2 costs nothing to keep and catches the accidental cases (§2.3). Once the key exists it is the only check a no-`gh` tester gets above the checksum.
- **Retry `ask_family` on any error.** Simpler. Rejected: it starts the jobs twice when the first call already got through (§1.1).
- **Start the daemon from the plugin.** Simplest for the tester. Rejected on authority grounds (OD-2).

## 11. Failure modes considered

- **The key is never made:** I1 ships and helps no one, and the refusal text is the same as today's but clearer. Bounded by OD-1.
- **A host matched the old full sentence, not the prefix:** line 1 changes wording. The prefix stays, and `council_unavailable_for` uses `starts_with` (`mcp_host.rs:157`). Hosts matching whole sentences are not supported today either.
- **A tester answers yes to the bridge offer without understanding the quota cost:** the bridge's own notice (`bridge_cmd.rs:44`) is printed first, and the operator ratifies the change.
- **Setup's offer runs in a shell a model drives:** the agent-shell check and the terminal check match `delphi bridge setup`. A terminal is not proof of a person (`docs/reference/cli.md:76` says the same of `relink`). The token must still be made by the operator with `claude setup-token`.

## 12. Not verified

- Whether the repository is public, so the anonymous `curl` path works at all. A private repository needs `gh` for the download anyway (spec 076 §3.1).
- Whether `gh attestation verify` works while signed out.
- That `delphi daemon start --workspace <name>` is built (spec 137 S2a) with that flag. AC-D1c fails the build if it is not.
- How a tool's `Err` reaches the host (`mcp_wire::tool_err`, not read). Assumed: an `isError` text result.
- That today's "os error 35" came from the read timeout and not from elsewhere. Strongly inferred: connect errors never reach the host as raw text (`mcp_daemon.rs:71`), and macOS reports a receive timeout as EAGAIN. Not reproduced.
- That `diff_read` took over 20 s on the branch in question. Whether `host.review` also does slow work before its id (its handler was not read).
- Whether `delphi status` shows a running ask.
- The shape of `delphi doctor --fix` in code (documented at `docs/troubleshooting.md:8`, not read).
- Whether install.sh has existing tests and where.
- That a bridged `claude` serves the scout specifically: the doctor's `single_call_server` asks for role `writer` (`doctor.rs:380`); spec 143 and `bridge_cmd.rs:44` say the scout's calls are among those served.

## 13. Review

None yet.
