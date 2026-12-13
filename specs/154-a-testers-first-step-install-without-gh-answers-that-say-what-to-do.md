---
id: spec-154
title: "154: A tester's first step: install without gh, answers that say what to do, a Claude-only setup that can research, and an ask that does not spend unseen"
author: architect
timestamp: "2026-12-12T22:00:00Z"
status: draft
reviewed_by: []   # no review yet; under spec 153 this spec needs a cross-family red-team read, a Council, an operator-approved Panel, or the operator's quoted waiver before approval
source_type: internal_generated
confidence: medium   # every code fact below was read at main 009f0d75 (0.7.3); nothing was run except one anonymous query of GitHub's attestation API (§13)
source_mission: 2026-10-23-foundational-design
tags: [install, onboarding, mcp, daemon, setup, doctor, bridge, ask-family, testers, help-text]
amends: "specs/076 §3.3 (an anonymous build-record lookup, and the release signature, when gh is missing or signed out); specs/062 §8 (the shape of a host's answer when the daemon cannot be reached)"
---

# Spec 154: A tester's first step

## 1. Scope & Objectives

The operator is about to invite more testers. Three code paths stop a new tester at the first step, a fourth costs them tokens without saying so, and five help texts point them the wrong way. This spec fixes those and nothing else. Making the desktop app the main interface is planned separately (specs 137, 138a/b, 146) and is not part of this spec.

| # | Stops the tester when | Fix |
| :-- | :-- | :-- |
| 1 | they install with the documented anonymous `curl … | sh` and have no signed-in `gh` | look the download's SHA-256 up in GitHub's public build-record store anonymously; then the build's own release signature; then refuse (§2) |
| 2 | a host tool answers `daemon_not_running`, or reports a running daemon as not running | an answer with a plain `text` and a `next` that names the exact command; tell "not running" apart from "not reachable" (§3) |
| 3 | they have only a Claude subscription: research keeps nothing | `delphi setup` offers the bridge with one line and a y/N; `delphi doctor` says the same in one line (§4) |
| 4 | `ask_family` with a diff fails with "Resource temporarily unavailable (os error 35)" | the right socket wait, a bounded retry only where a retry cannot start anything twice, and a plain answer (§5) |
| 5 | the installer, `delphi help connect` and the reference point to the wrong command or describe bare `delphi` wrongly | five help-text corrections (§6) |

### 1.1 What is true today (cited)

- **install.sh.** `install.sh:47-48` sets `GH_OK=1` only when `gh` exists and is signed in (or `GH_TOKEN`/`GITHUB_TOKEN` is set). `install.sh:133-134` stops the install when `GH_OK != 1`, unless `DELPHI_SKIP_ATTESTATION=1`. The release-signature check (`"$bin" release status | grep -Eq '^release [^:]+: signed by '`, `install.sh:142-146`) runs only when `CHECK=none` survives, which happens only when `gh` is signed in and no attestation exists (`install.sh:127`). `install.sh:5` says "a public repository also works anonymously: curl … | sh". The script requires only `curl`, `tar` and `sha256sum` or `shasum` (`install.sh:73-74`, `:112-114`), not `jq`. It already parses GitHub JSON with `sed` (`install.sh:90`). Its tests are `crates/delphi/tests/install_sh.rs` and use a stub `gh` on `PATH`.
- **The repository is public** (the orchestrator confirmed this with `gh repo view` on 2026-12-12; not re-checked here).
- **What makes the build record.** The release workflow's `publish` job has `id-token: write` and `attestations: write` (`.github/workflows/release.yml:271-274`). It runs `actions/attest-build-provenance` v2 over `dist/*.tar.gz` and `dist/*.dmg` (`:285-292`), with `continue-on-error: true` (`:287`). It runs only on a tag push (`:267`).
- **The trust list is empty.** `release-keys.json` is `{"keys": []}`, and `crates/delphi/src/release.rs:17` compiles it in. So `release::status()` is `Unsigned` for every build, `delphi release status` prints `unsigned` (`release.rs:65-67`), and the release-signature check fails for every release today. Spec 036 §4: "Until step 3 nothing changes for anyone." Spec 036 §8 Q2: one key now, "two before anyone but you installs releases … do it when the first outside operator appears."
- **What the release signature covers.** Spec 036 §3: the manifest of the seed files only. "What the signature does not vouch for: the Rust code." Spec 076 §3.3 already calls it weaker than attestation: "the build reports its own signature, so it catches an unsigned or accidentally altered build, not an attacker who can replace the release files with a binary that lies."
- **`daemon_not_running`.** `crates/delphi-engine/src/mcp_daemon.rs:71` maps *every* `Client::connect` error to one string: "daemon_not_running: Delphi's daemon is not running for this workspace, so nothing was recorded. Start `delphi` in a terminal, or keep working in pack mode …". `mcp_host.rs:156-167` (`council_unavailable_for`) and the guide (`docs/guides/using-delphi-from-other-tools.md:150`) rely on that prefix. Since spec 146, bare `delphi` opens the desktop app when it can, otherwise `delphi chat` (`crates/delphi/src/start.rs:305-320`, `interface`; the `CMDS` row at `crates/delphi/src/main.rs:151`). Spec 136 §1.1 names the command that starts a stopped workspace: `delphi daemon start --workspace <name>` (spec 137 S2a).
- **The pattern to copy.** A research run that keeps nothing carries `empty: {reason, causes, text, next}`, and the answer repeats `text` and `next` (`docs/troubleshooting.md:60-79`). The `council_unavailable` answer keeps the old first line and adds one JSON line a host can parse (`mcp_host.rs:140-152`).
- **Claude subscription only.** `docs/troubleshooting.md:81-88`: a harness endpoint never serves a single call, so the scout keeps no claim. `delphi doctor` already warns about this (`crates/delphi/src/doctor.rs:391-401`, `check_single_calls`), in one sentence of about 120 words. `check_bridge_clis` (`doctor.rs:408-431`) says whether each CLI is eligible. `delphi setup` adds `claude-sub` as a harness endpoint (`crates/delphi/src/setup.rs:328-343`) and never mentions the bridge (`setup.rs:621-728`). The bridge flow takes setup's own `Ui`/`Env` traits (`crates/delphi/src/bridge_cmd.rs:26`, `run_for` at `:169`), refuses inside an agent's shell (`:328-331`, `crate::xenia_terminal::inside_an_agent_seat()`), and needs stdin and stdout to be terminals (`:348-353`). `docs/reference/cli.md:136` documents it.
- **`delphi doctor --fix` and the first start.** Remedies are an enum keyed from doctor findings by check and message prefix (`start.rs:51-99`). `apply_asking` asks each one with default **yes** (`start.rs:150`). The same remedies run in the preflight of a first bare `delphi` start (`start.rs:227-249`). The startup notice shows only the first line of the first warning, cut at 90 characters (`start.rs:120-137`).
- **ask_family's error 35.** `Client::read_value` treats `WouldBlock`/`TimedOut` as a read timeout (`crates/delphi-core/src/client.rs:77`). `ClientError::Io` displays the raw `io::Error` (`client.rs:32`), which on macOS reads "Resource temporarily unavailable (os error 35)": a socket read timeout is reported as EAGAIN. `HostLink::call_within` passes that through as text (`mcp_daemon.rs:72-82`). `socket_wait` gives `host.ask_family` and `host.review` the 20 s wait (`mcp_host.rs:41-47`, the list at `:44` names neither), and `ask_job` uses it for the first call (`mcp_host.rs:1294-1304`). In diff mode the daemon runs `self.diff_read(&c, &d).await` *before* it creates the task id (`crates/delphi-engine/src/service.rs:2006-2009` against `:2029`). It then writes `task.created` and spawns the jobs (`:2034-2059`) whether or not the MCP process is still listening. The comment at `mcp_host.rs:39-40` names this failure: "a socket that gives up first reports an error to the host while the daemon carries on, and for a foreign seat goes on spending." On 2026-12-12 a coordinator retried a diff-mode `ask_family` four times on this error before its cause was known, so unseen jobs may have started.
- **Help texts.** `install.sh:208` ends with `delphi mcp --print-config <host>`. The `connect` row (`main.rs:169`) lists only `claude-code|copilot|codex|gemini`, though the code takes `agy` (`crates/delphi-engine/src/host_install.rs:11`, `FILE_HOSTS`, through `crates/delphi/src/connect_files.rs:20-22`) and `agy --statusline` (`crates/delphi/src/connect_cmd.rs:463-474`). The generated reference intro (`crates/delphi/src/docs_cmd.rs:239`) and the man page (`docs_cmd.rs:271`) say bare `delphi` "opens the console". A fallback notice (`main.rs:1044`) suggests the bare `curl … install.sh | sh`.

### 1.2 Non-goals

- The desktop app as the main interface, onboarding screens, or anything in `app/` or `ui/`.
- Making the release key, or splitting the dev and release keys (spec 036 §4, §8 Q2). That is the operator's act, and with §2 it no longer blocks testers (OD-1).
- Checking a build record's Sigstore signature without `gh`. A shell script cannot do it with the tools install.sh may assume (§2.3).
- Removing `continue-on-error` from the release workflow's attest step. That is a gate-changing path (`.github/`) and is not mixed into a code bundle (§11).
- Starting the daemon from a host tool (OD-2 recommends against it).
- A `copilot`-only setup offer (OD-5).
- A request key that would make `host.ask_family` safe to resend (OD-4).

## 2. Fix 1: install without `gh`

### 2.1 Behaviour

The installer checks the download in this order. Items 1, 4 and 5 are unchanged. Items 2 and 3 are the new path when `gh` is missing or not signed in (`GH_OK=0`).

1. **`gh` build-record check** (unchanged): with `gh` signed in and a record on file, `gh attestation verify --signer-workflow …/release.yml` must pass. A failure stops the install and never falls through. With `gh` signed in and no record, go to item 3, as today.
2. **Anonymous build-record lookup** (new, the primary path without `gh`). install.sh asks GitHub itself, not a `DELPHI_API` mirror, so that a mirror cannot vouch for its own file:
   `GET https://api.github.com/repos/<owner>/<repo>/attestations/sha256:<hex>`, where `<hex>` is the SHA-256 install.sh computed (`$got`, `install.sh:111-115`).
   The request uses `curl` with the script's own HTTPS-only, TLS 1.2 settings (`install.sh:38-45`), `Accept: application/vnd.github+json`, no credentials, the body written to a file in `$tmp`, and the HTTP status read with `-w '%{http_code}'`. Not through `fetch`: its `-f` hides the status. The outcome:
   - **200, and at least one record passes:** pass (`CHECK=recorded`). A record passes when its decoded statement names this exact SHA-256 as its subject, the workflow path `.github/workflows/release.yml`, and the repository `https://github.com/<owner>/<repo>` (compared in lower case).
   - **200, records are readable, and none passes** (a record exists for these bytes, but from another workflow or repository): **stop**, install nothing, never fall through. This mirrors item 1.
   - **200 with no record, or no record can be read** (no base64 decoder, an unexpected shape): go to item 3, `WHY=no-record`.
   - **404**: no record for this file. This covers a private fork (`DELPHI_REPO`), a release made before records existed, and a release whose attest step failed (§1.1, `:287`). Go to item 3, `WHY=no-record`.
   - **403 or 429 with a body saying "rate limit"**: GitHub allows 60 anonymous API requests an hour from one address, and install.sh already spends one on `releases/latest` (`install.sh:90`). Go to item 3, `WHY=rate-limit`.
   - **Anything else, or curl failing (status `000`)**: GitHub could not be reached or refused. Go to item 3, `WHY=unreachable`.
3. **Release signature** (second layer): used after item 2 sends the install on, and (unchanged) when `gh` is signed in and no record exists (`WHY=no-attestation`). The unpacked build must report `signed by` a key in its trust list (`install.sh:142-146`). It refuses every build until the release key exists (§1.1), and then needs no change.
4. **Neither** (unchanged rule, new wording): stop and install nothing, unless `DELPHI_SKIP_ATTESTATION=1`. The message names the reason from item 2 (§2.2).
5. `DELPHI_INSECURE_TEST=1` and `DELPHI_SKIP_ATTESTATION=1` keep their meaning and their place before item 2. Neither makes the lookup run.

**Parsing without jq.** The statement is the base64 `payload` of each record's `dsseEnvelope`. A sketch (the builder may tighten it; the tests fix the behaviour):

```sh
# One-time probe for a base64 decoder: GNU and newer macOS take -d, older macOS -D.
B64=""
for f in -d -D; do [ "$(printf 'QQ==' | base64 "$f" 2>/dev/null)" = A ] && { B64="$f"; break; }; done
repo_lc="$(printf '%s' "$REPO" | tr 'A-Z' 'a-z')"
for p in $(tr ',{}[]' '\n\n\n\n\n' < "$tmp/att.json" | sed -n 's/^[[:space:]]*"payload"[[:space:]]*:[[:space:]]*"\([A-Za-z0-9+/=]*\)"[[:space:]]*$/\1/p'); do
  [ -n "$B64" ] || break
  s="$(printf '%s' "$p" | base64 "$B64" 2>/dev/null | tr -d ' \t\r\n' | tr 'A-Z' 'a-z')" || continue
  case "$s" in *"\"sha256\":\"$got\""*) ;; *) continue ;; esac   # the subject is these bytes
  read_any=1
  case "$s" in *"\"path\":\".github/workflows/release.yml\""*) ;; *) continue ;; esac
  case "$s" in *"\"repository\":\"https://github.com/$repo_lc\""*) passed=1 ;; esac
done
```

The field names (`dsseEnvelope.payload`, and the SLSA v1 predicate's `buildDefinition.externalParameters.workflow.{path,repository,ref}`) are what `attest-build-provenance` v2 is expected to write. They are **not verified** (§13). I1 starts by reading one real release's response (with `curl`, by hand, outside the build) and adjusts the patterns to it before writing the shell.

### 2.2 What the tester reads (plain words; the exact strings are fixed by tests)

- Lookup passed:
  `Build record OK: GitHub holds a record that this repository's release workflow built this exact file. (Found without the gh CLI: the record's own signature was not checked on this machine.)`
- Lookup found a record from elsewhere:
  `GitHub holds a build record for this file, but it was not made by this repository's release workflow. Nothing was installed.`
- Release signature passed, after the lookup sent the install on. One line, with `<reason>` from the list below:
  `GitHub's build record could not be checked: <reason>. The build says it carries a valid maintainers' release signature. That is the build reporting on itself: it shows this is a signed release, not who served the file to you.`
- Release signature passed after `gh` found no record (today's line at `install.sh:145`, unchanged).
- Neither check passed:
  `Who built this download cannot be checked: <reason>, and the build carries no maintainers' release signature. <cure> Or run it again with DELPHI_SKIP_ATTESTATION=1 to install on the checksum alone. Nothing was installed.`

| `WHY` | `<reason>` | `<cure>` |
| :-- | :-- | :-- |
| `no-record` | `GitHub has no public build record for this file` | `Install gh and run gh auth login, then run this again.` |
| `rate-limit` | `GitHub allows 60 lookups an hour from one address without signing in, and that limit was reached` | `Wait an hour, or install gh and run gh auth login, then run this again.` |
| `unreachable` | `GitHub could not be reached` | `Check the connection and run this again, or install gh and run gh auth login.` |

- The header comment (`install.sh:21-24`) is rewritten in four sentences or fewer: checksum, then the build record (with `gh`, or looked up anonymously without it), then the release signature, then the stop and `DELPHI_SKIP_ATTESTATION=1`. `-h` prints the header with `sed -n "2,24p"` (`install.sh:68`): keep the range in step with the new length.

### 2.3 The trust question

There are three layers, from strongest to weakest. The spec says what each one proves.

**`gh attestation verify` (item 1).** `gh` checks a Sigstore-signed record from GitHub's store against the SHA-256 computed on this machine, verifies the signature and certificate locally, and pins the workflow that made it. It proves which workflow built these exact bytes, without trusting the API response.

**The anonymous lookup (item 2).**
- *What it proves:* GitHub's store holds a record for these exact bytes, and that record names this repository's release workflow. The answer comes from `api.github.com` over TLS. GitHub accepts a record into a repository's store only from a caller with write access to that repository's attestations: a workflow run given `attestations: write` (as `publish` is, `release.yml:271-274`) or a token holding that permission.
- *What it does not prove:* install.sh checks no Sigstore signature and no certificate, unlike `gh attestation verify`. It trusts GitHub's API to answer honestly and to have checked the record when it was stored (not verified, §13). Because the signature is not checked, the workflow path in the record is taken as written. Another workflow in this repository with `attestations: write` could write a record that names `release.yml`. The path check catches mistakes and mix-ups, not a hostile workflow inside the repository.
- *Why it still beats the build vouching for itself:* it is **independent of the release files**. The answer comes from GitHub's store, not from the download, and the program is not run to get it. Someone who swaps the tarball on a mirror (`DELPHI_DOWNLOAD`), or replaces a release asset but not the record, is caught. The release signature cannot catch either, because a replaced program prints whatever it likes.

**The release signature (item 3).** This is the downloaded program's own answer. The installer runs the program it has not yet trusted (`--version`, `release status`) and greps what it prints. A hostile program prints `signed by …` as easily as a real one. It catches accidents: an unsigned or development build, a wrong asset, a partly altered build whose seed files no longer match their signature. Even a valid signature covers the seed files, not the code (spec 036 §3). It also runs an unverified program, which items 1 and 2 do not.

**Why the fall-through order is acceptable:**
1. **`curl … | sh` already trusts the origin completely.** The script comes from the same release as the program, and nothing checks the script. Whoever can replace every release file can replace `install.sh` and delete every check. No layer in install.sh protects a `curl … | sh` user against that attacker. Items 2 and 3 protect a user whose `install.sh` is intact (run from the tagged source, a saved copy, or `gh release download`) against a swapped or damaged tarball. Neither lowers the trust root, as long as the text does not claim more (§2.2).
2. **The tester's real alternative is weaker.** Today the error tells a no-`gh` user to set `DELPHI_SKIP_ATTESTATION=1`, which checks the checksum alone, from the same origin as the file. Both new layers are stronger than that.
3. **The rule item 1 protects still holds.** "Where attestations are available, tier 1 is used and cannot be bypassed" (spec 076 §3.3). An attacker cannot uninstall `gh` from the tester's machine, and a tester with `gh` signed in still gets item 1. A record found anonymously that names another workflow stops the install, as item 1 does. Only a missing record, a rate limit or an unreachable GitHub falls through, and each says so.
4. **A private fork loses nothing.** Its lookup is a 404 and it goes on to the release signature, as a no-`gh` install of a private repository would. A private repository needs `gh` for the download anyway (spec 076 §3.1).

## 3. Fix 2: answers that say what to do when the daemon cannot be reached

### 3.1 Three cases, told apart

`HostLink::call_within` (`mcp_daemon.rs:70-83`) sorts its failures by stage and by `io::ErrorKind`:

| Case | When | `error` word |
| :-- | :-- | :-- |
| not running | connect fails with `NotFound` or `ConnectionRefused` (no socket file, or nobody listening) | `daemon_not_running` |
| not reachable | any other connect error (permission denied, `WouldBlock` from a full queue, anything else) | `daemon_unreachable` |
| no answer in time | a read times out (`WouldBlock` or `TimedOut`) after the request was written | `daemon_slow` |

### 3.2 The shape

Two lines, following `council_unavailable` (`mcp_host.rs:140-152`):

- **Line 1** keeps the token prefix that hosts and `council_unavailable_for` already look for. Example: `daemon_not_running: Delphi is not running for this workspace, so nothing was sent.`
- **Line 2** is one JSON object: `{"error": "<word>", "text": "<one plain sentence>", "next": "<one sentence naming the exact command>", "starts_daemon": false}`.

The texts follow. `<name>` is the workspace the MCP process resolved. When none is resolved, the `--workspace` flag is left out.

- `daemon_not_running`. text: `Delphi is not running for this workspace, so this tool could not run. Roles, skills, specs and memory still work without it.` next: ``Ask the operator to run `delphi daemon start --workspace <name>` in a terminal, then try again.``
- `daemon_unreachable`. text: `Delphi seems to be running, but it did not accept the connection.` next: ``Ask the operator to run `delphi daemon status` in a terminal; if it says stopped, `delphi daemon start --workspace <name>`.``
- `daemon_slow`. text: `Delphi did not answer within <N> seconds.` next: depends on the method (§5.2 covers `ask_family` and `request_review`). Otherwise: `Try once more; if it keeps happening, ask the operator to run delphi status.`

`request_council` keeps its `council_unavailable` answer. `council_unavailable_for` also maps `daemon_unreachable` and `daemon_slow` to `daemon_down`. The tool descriptions and `docs/guides/using-delphi-from-other-tools.md:150` each gain one sentence naming the three words.

### 3.3 The authority line

The MCP server never starts the daemon (`mcp_host.rs:10-12`, `mcp_daemon.rs:4`), and this spec keeps it that way (OD-2). The answer *names* the command for the operator to run. `starts_daemon: false` says so in the data, so a host cannot read the answer as an offer.

## 4. Fix 3: a Claude-subscription-only setup that can research

### 4.1 Detection (one function, shared)

`single_call_server` moves from `doctor.rs:378-385` into a module that `doctor`, `setup` and `start` all use, unchanged. It asks the router, so it says what the daemon will do. A setup is **harness-only without single calls** when all four hold:

- no allowed endpoint has a path other than `harness` (the test at `doctor.rs:394`);
- `single_call_server` returns `None`;
- an allowed harness endpoint names `claude`;
- `harness_single::eligibility(&cfg, "claude", …)` fails only because no token is named (the reason the doctor already prints at `doctor.rs:427`).

### 4.2 `delphi setup` offers the bridge

At the end of `setup::run`, after `ratify_config` (`setup.rs:724`) and before "Done", the offer is made when the setup is harness-only without single calls **and** every one of these holds:

- stdin and stdout are terminals (the test at `bridge_cmd.rs:348`);
- `crate::xenia_terminal::inside_an_agent_seat()` is false (`bridge_cmd.rs:328`);
- `--yes` was not given (setup's `--yes` never takes a credential, `setup.rs:287`);
- this is not `--check`.

Setup then says one line and asks once, default no:

> `With only a Claude subscription, research and topic pages cannot keep anything yet. The fix uses a token from claude setup-token; those calls then count against your plan.`
> `Set it up now? [y/N]`

A yes calls `bridge_cmd::run_for(&CLAUDE, …)` **in this process**, with setup's own `Ui` and `Env`, `from_flags: false`, and the claude test (`bridge_test`, made `pub(crate)`). That runs the bridge's own notice, hidden token input, test call, keychain store and ratification, exactly as `delphi bridge setup claude` does. Nothing new is granted: the default is no, the operator makes the token, and the bridge flow still asks the operator to ratify. A no prints ``Later: delphi bridge setup claude``. Without a terminal, or inside an agent's shell, nothing is asked and the same "Later:" line is printed.

### 4.3 `delphi doctor` says it in one line

`check_single_calls` (`doctor.rs:391-401`) gives its warning a short first line. That line fits the 90-character startup notice (`start.rs:121-127`). The cure follows on line 2, and the current detail after it for whoever reads on:

> `research and topic pages cannot run: only a Claude subscription is set up`
> `Run delphi bridge setup claude (it asks for a token from claude setup-token), or add an API key with delphi setup.`

The first line names Claude only when §4.1 holds. Otherwise it reads `research and topic pages cannot run: only subscription tools are set up`, and line 2 names `delphi setup`. `delphi doctor` stays read-only and asks nothing.

**The offer in `--fix` and at first start (OD-3).** A new remedy, `Remedy::BridgeClaude`, is keyed in `remedies()` (`start.rs:75-99`) from a `7 model-access` warning starting with the Claude form of the first line. It runs `bridge_cmd::run_for` as in §4.2, under the same four conditions. Unlike the other remedies, it is asked with **default no** (`apply_asking` asks every remedy with default yes, `start.rs:150`; this one gets its own default). The preflight of a bare `delphi` start (`start.rs:233-238`) does not offer it when `Remedy::Setup` already ran in the same start, because setup's own offer (§4.2) has asked.

`docs/troubleshooting.md:81-88` gains the bridge as the first cure for a Claude-only setup, beside the API endpoint.

## 5. Fix 4: `ask_family` and `request_review` time out, and spend unseen

### 5.1 The right wait

`host.ask_family` and `host.review` join the slow wait in `socket_wait` (`mcp_host.rs:44`). Before it hands back the id, the daemon reads the diff and batches it (`service.rs:2006-2018`). The socket must outlast that work (the invariant at `mcp_host.rs:39-40`). A test holds both methods on the slow list.

### 5.2 A bounded retry, only where a retry starts nothing

`HostLink::call_within` retries **at most twice**, 250 ms then 1 s apart, and **only** when the failure happened before the method's own request was written: the connect, `auth.issue` or `hello`. Those start no job. A failure after the method's request was written is **never** retried: for `host.ask_family` the daemon may already be preparing the jobs, and a resend could start a second set.

A read timeout on the first `host.ask_family`/`host.review` call answers `daemon_slow` (§3.2) with:

- text: `Delphi did not answer within <N> seconds. It may still be preparing this question and may start it and spend tokens on it; nothing here can stop it without its id.`
- next: `Do not ask again yet. Tell the operator; to see what is running, they can run delphi status in a terminal.`

The raw `os error 35` text never reaches the host. The error log keeps it, redacted (spec 039).

### 5.3 What stays open

After a socket timeout the daemon can still start a job whose id the host never sees. §5.1 makes that rare and §5.2 makes it visible, but neither makes it impossible. OD-4 records the follow-up.

## 6. Fix 5: help texts that point the right way

Five items. Each was checked at its file and line at 009f0d75.

1. **install.sh's closing hint** (`install.sh:208`) points to `delphi mcp --print-config <host>`. It becomes: `To use Delphi from another coding tool: delphi connect claude-code (or copilot, codex, agy, gemini).` `delphi connect` takes all five (§1.1). In slice I1, since it is the same file.
2. **The `connect` row** (`main.rs:169`). `about`: `connect Delphi to Claude Code, Copilot, Codex, Antigravity or Gemini CLI, with consent`. The synopsis lists `claude-code|copilot|codex|agy|gemini` wherever it lists `codex|gemini` today, and adds the line `delphi connect agy --statusline`. `detail` gains one sentence, with no spec number: `delphi connect agy` writes Delphi's own files as for Codex and Gemini CLI, and `--statusline` turns on agy's colour status line in its own settings file. The builder confirms `--status`, `--dry-run` and `--remove` for `agy` against `connect_files.rs` before listing them (they go through the same `handles` gate, `connect_files.rs:20-22`).
3. **The fallback notice** (`main.rs:1044`). It is shown only by `delphi chat --full-screen` when `delphi-ui` is missing. It suggests `curl -fsSL …/install.sh | sh`. With §2 that command works without `gh` on the public repository, so the wording stays. A test holds it equal to the anonymous line in install.sh's header (`install.sh:5`), so the two cannot drift.
4. **The reference intro and the man page** (`docs_cmd.rs:239`, `:271`) say bare `delphi` "sets up whatever is missing and opens the console". Both become: sets up whatever is missing, then opens the desktop app when it is installed, a display is there and this is a terminal; otherwise it runs `delphi chat`, the line-mode terminal interface (`start.rs:305-320`; the `CMDS` row at `main.rs:151` already says this). `docs/reference/cli.md` and `docs/reference/delphi.1` are regenerated (AGENTS.md, "Generated files").
5. **A plugin update in Claude Code** (whether it needs a restart or a `/plugin` reload): not verified, and not changed here (§13).

## 7. Where this lives

**Recommendation: one spec, 154, that names what it amends** (`amends:` in the frontmatter, and a one-line pointer added to spec 076 §3.3 in the spec's own pull request).

- Fix 1 changes the tier rule spec 076 §3.3 owns.
- Fix 2 changes the answer shape spec 062 §8 owns.
- Fix 3 touches setup and doctor (specs 009 and 143).
- Fix 5 corrects help text that specs 146 and 110 left behind.

Separate amendments would mean several spec PRs and build PRs, because a PR may not bundle slices of different specs. One spec lets the six slices go in two bundle PRs of the same spec (§8).

## 8. Slices

| Slice | What | Files (expected) | Est. | Depends on |
| :-- | :-- | :-- | :-- | :-- |
| D1 | §3: three error words, the two-line answer, texts naming the workspace; `council_unavailable_for` maps all three; the guide's sentence | `crates/delphi-engine/src/mcp_daemon.rs`, `mcp_host.rs`, `docs/guides/using-delphi-from-other-tools.md` | 3 h | none |
| A1 | §5: `host.ask_family` and `host.review` on the slow wait; retry only before the method is sent; the `daemon_slow` text for asks | `mcp_daemon.rs`, `mcp_host.rs` | 3-4 h | D1 |
| S2 | §4.1, §4.3: the shared detection; the doctor's short first line; `Remedy::BridgeClaude` with default no, in `--fix` and the first start; the troubleshooting text | `crates/delphi/src/doctor.rs`, `start.rs`, a small shared module, `docs/troubleshooting.md` | 3-4 h | none |
| S1 | §4.2: setup's offer, calling the bridge flow in process | `crates/delphi/src/setup.rs`, `bridge_cmd.rs` (visibility only) | 4-5 h | S2 |
| H1 | §6 items 2-4: the `connect` row, the reference intro and man page, the notice test; regenerated reference | `crates/delphi/src/main.rs`, `docs_cmd.rs`, `docs/reference/cli.md`, `docs/reference/delphi.1` (generated) | 1-2 h | none |
| I1 | §2 and §6 item 1: read one real record response first; the anonymous lookup, its outcomes and messages; the release signature as second layer; the header and `-h` range; the closing hint; tests with a fake `curl` | `install.sh`, `crates/delphi/tests/install_sh.rs`, `docs/getting-started.md` if it repeats the rule | 5-7 h | none |

**Priority and bundles.** Six slices exceed the five-slice cap, so they go in two PRs of spec 154, each slice its own commit with its own `Implements-Spec` trailer and tracker file:

- **PR 1: D1, A1, S2, S1** (the silent-spend fix first, since it is used daily, then the Claude-only setup). About 1,100 hand-written lines with tests. Four slices, so it takes the cross-family review. If it grows past about 1,200 lines, S1 moves to PR 2.
- **PR 2: H1, I1.** About 500 lines. H1 goes first and I1 last, as the riskiest. It depends on nothing in PR 1 and may be opened alongside it. If S1 moves here, the order is H1, S1, I1.

Each slice is claimed with `delphi forge claim 154 <slice>`. No gate-changing path is in either PR.

## 9. Acceptance criteria

1. **AC-D1a.** With no socket file, a daemon tool answers line 1 starting `daemon_not_running` and a line 2 that parses as JSON, with `text`, `next` and `starts_daemon: false`. `next` contains `delphi daemon start --workspace <name>` for the resolved workspace.
2. **AC-D1b.** A socket file with nobody listening answers `daemon_not_running`. A connect error of another kind answers `daemon_unreachable`. A read timeout after the request was written answers `daemon_slow`. `council_unavailable_for` maps all three to `daemon_down`.
3. **AC-D1c (fitness).** A test checks that the first two words after `delphi` in every `next` command are a command in the `CMDS` table, so an answer can never name a command that does not exist.
4. **AC-D1d.** No code path in `mcp_host.rs`, `mcp_daemon.rs` or `mcp_serve.rs` starts a process. The existing test at `mcp_daemon.rs:102-107` stays, and a new test asserts there is no child process after a `daemon_not_running` answer.
5. **AC-A1a.** `socket_wait("host.ask_family")` and `socket_wait("host.review")` return the slow wait.
6. **AC-A1b.** With a fake socket that times out on `auth.issue` twice and then answers, the call succeeds. With a fake that times out after the method's request is written, exactly one request arrives (counted at the fake), and the host sees `daemon_slow` with §5.2's text and no `os error`.
7. **AC-S2a.** For a config whose only allowed endpoint is `claude-sub` and has no `[bridge.claude] credential`, the first line of the doctor's `7 model-access` warning equals §4.3's first line and is at most 90 characters. With an API endpoint allowed, there is no such line (unchanged).
8. **AC-S2b.** With the scripted `Ui` and that config, `remedies()` includes `Remedy::BridgeClaude`. Its question defaults to no. Answering with an empty line stores nothing. In a preflight where `Remedy::Setup` ran, it is not offered.
9. **AC-S1a.** With the scripted `Ui`, a terminal, not inside an agent's shell, and a harness-only Claude config: one y/N, default no. "no" prints the "Later:" line and stores nothing. "yes" runs the bridge flow, so the test sees the token prompt and the test call.
10. **AC-S1b.** With `--yes`, with `--check`, without a terminal, or with `DELPHI_SEAT=1` set, nothing is asked and nothing is stored.
11. **AC-H1a.** The `connect` row's synopsis names every host in `host_install::FILE_HOSTS` plus `claude-code` and `copilot`, and the line `delphi connect agy --statusline`. A test reads both.
12. **AC-H1b.** `cli_markdown()` and `man_page()` do not contain "opens the console". Both name the desktop app and `delphi chat`. `cargo test -p delphi --test docs` passes on the regenerated files.
13. **AC-H1c.** A test holds the install command in the `main.rs:1044` notice equal to the anonymous `curl` line in install.sh's header.
14. **AC-I1a.** All install tests use a fake `curl` on `PATH`. It serves `releases/latest`, the fixture downloads (honouring `-o`), and `attestations/sha256:<hex>` with a status and body chosen by the test. The body's payload is a base64 statement built for the digest in the URL. The tests remove `GH_TOKEN` and `GITHUB_TOKEN`. "gh signed out" uses a stub `gh` whose `auth status` fails. "gh missing" uses a `PATH` holding only links to the tools the script needs, resolved at test time.
15. **AC-I1b.** With `gh` missing, a 200 whose record names `.github/workflows/release.yml` and this repository, and a stub build that prints `unsigned`: install.sh installs and prints §2.2's "Build record OK" line. The same with `gh` signed out.
16. **AC-I1c.** A 200 whose only record names `.github/workflows/ci.yml` stops the install, installs nothing and prints §2.2's line for a record from elsewhere, even when the stub build prints `signed by`. A record naming the right workflow but another repository stops it too.
17. **AC-I1d.** A 200 whose record's subject is a different SHA-256 does not count. With no other record, the install goes on to the release signature with `WHY=no-record`.
18. **AC-I1e.** A 404 with a signed stub build installs and prints the release-signature line with the `no-record` reason. A 404 with an unsigned build exits non-zero, installs nothing, and prints the refusal naming `gh auth login` and `DELPHI_SKIP_ATTESTATION=1`.
19. **AC-I1f.** A 403 whose body says "API rate limit exceeded", with an unsigned build, prints the refusal with the hourly-limit reason and cure. A curl failure (status `000`) prints the "could not be reached" reason. Neither installs.
20. **AC-I1g.** With `DELPHI_API` and `DELPHI_DOWNLOAD` set to an `https` mirror and `gh` missing, the fake `curl`'s log shows the record lookup went to `https://api.github.com/repos/<repo>/attestations/sha256:<hex>`, not to the mirror.
21. **AC-I1h.** With `gh` signed in and a record that fails to verify, the install stops (item 1 never falls through), as today. The existing tests in `install_sh.rs` keep passing.
22. **AC-I1i.** `install.sh -h` prints the updated header in full and nothing from below it. The closing hint names `delphi connect`.
23. **AC-all.** No user-facing string added by this spec contains a spec number, "seat", "family", "carrier", "attestation" or "Sigstore". A test greps the new constants and install.sh's new messages.

## 10. Open decisions

- **OD-1. Fix 1, and the release key.**
  - (a) Build the anonymous lookup as the primary path without `gh`, with the release signature as a second layer that starts working once a key exists (§2). This is I1.
  - (b) Release signature only, and the operator makes the key before inviting testers (the earlier recommendation).
  - (c) Docs only: tell testers to install `gh`.
  - **Recommendation: (a).** The lookup is independent of the release files and needs no key, so making the release key **no longer blocks inviting testers**. The operator makes it later, at their own pace (spec 036 §4). It then covers the cases where the lookup cannot decide: the hourly limit, an unreachable GitHub, a private fork, or a release whose record was not made. Spec 036 §8 Q2's trigger for splitting dev and release keys ("the first outside operator") is unchanged by this spec and may now arrive before the key does. Reversal trigger: I1's first step shows that the API does not carry the record inline (§13), which leaves (b).
- **OD-2. May the plugin start the daemon from a host?**
  - The daemon acts on the operator's behalf: their endpoints and tokens, auto-approved commands inside the OS sandbox, relay answers.
  - A daemon started from an agent's shell inherits that host's environment and process tree, which spec 137 §4.1 (a clean daemon environment, a service-manager start) exists to avoid.
  - It would also let any tool call bring that authority into being without the operator's act. AGENTS.md: "No new code path may act outside the sandbox … or let content read from outside raise its own trust."
  - **Recommendation: no.** The answer names the command for the operator (`starts_daemon: false`).
- **OD-3. Where the bridge offer appears.** **Recommendation:** plain `delphi doctor` stays read-only and prints the line. `delphi doctor --fix` and the first bare `delphi` start offer it through `Remedy::BridgeClaude`, default no, and not a second time after setup asked (§4.3). The first start is where a new tester actually is. Reversal trigger: testers report the offer as noise at first start, in which case keep it in `--fix` only.
- **OD-4. Make `host.ask_family` safe to resend.**
  - Options: a request key that the MCP process generates and the daemon remembers for a few minutes; or the daemon checking that the connection is still open before spawning (`service.rs:2059`).
  - **Recommendation: not in this spec.** §5.1 removes the common cause. Open it if `daemon_slow` on an ask shows up in the error log after A1.
- **OD-5. A `copilot`-only setup.** The copilot bridge needs a model and a three-call probe (`bridge_cmd.rs:355-358`). **Recommendation:** leave it out of setup's offer. The doctor's line names `delphi bridge setup copilot` when copilot is the only subscription tool.
- **OD-6. Spec home.** **Recommendation: spec 154 with pointers** (§7).
- **OD-7. Pin the record to the release's tag.** The statement is expected to carry the workflow's `ref` (`refs/tags/vX.Y.Z`), and the release workflow publishes only on a tag push (`release.yml:267`). **Recommendation:** require the ref to equal `refs/tags/$VERSION` when I1's first step shows the field is present. It costs one more pattern and stops a record for another version's bytes, which the subject check already makes unlikely.

## 11. Simpler alternative considered

- **Docs only.** Tell testers to install and sign in to `gh`, start the daemon, and run `delphi bridge setup claude`. Rejected: the tester meets each step only after failing, and the error text is what they read at that moment. The answers in §3, the doctor line in §4.3 and the install messages in §2.2 *are* the docs, delivered where the failure happens.
- **Release signature only, no lookup.** One branch fewer. Rejected: it refuses every build until a key exists, and even then it is the build reporting on itself (§2.3).
- **Accept any record in the store, without reading the statement.** Simpler parsing. Rejected: a record from another workflow (a test or a dry run that attests) would pass, and the operator asked for the release workflow to be named.
- **Drop the release signature now that the lookup exists.** Rejected: it costs nothing to keep and covers the cases the lookup cannot decide (OD-1).
- **Retry `ask_family` on any error.** Simpler. Rejected: it starts the jobs twice when the first call already got through (§1.1).
- **Start the daemon from the plugin.** Simplest for the tester. Rejected on authority grounds (OD-2).

## 12. Failure modes considered

- **A release publishes with no record.** The attest step has `continue-on-error: true` (`release.yml:287`). Testers without `gh` then get a 404 and, until the key exists, the refusal. Mitigation in this spec: the refusal says why and names the cure. Outside this spec: whoever cuts a release confirms the record with `gh attestation verify` after publishing. Removing `continue-on-error` is a gate-changing PR of its own.
- **GitHub changes the response shape.** The lookup finds nothing readable and falls through to the release signature, with `WHY=no-record`. It never passes on a shape it cannot read.
- **Many testers behind one address.** Each install spends two of the 60 anonymous requests an hour (`releases/latest`, the lookup), so a room of testers can reach the limit. The message says so and names `gh auth login` as the way around it.
- **A hostile workflow inside the repository writes a record naming `release.yml`.** It passes, since no signature is checked (§2.3). It sits inside the trust root `curl … | sh` already has.
- **A host matched the old full sentence, not the prefix.** Line 1 changes wording. The prefix stays, and `council_unavailable_for` uses `starts_with` (`mcp_host.rs:157`). Hosts matching whole sentences are not supported today either.
- **A tester answers yes to the bridge offer without understanding the quota cost.** The bridge's own notice (`bridge_cmd.rs:44`) is printed first, and the operator ratifies the change.
- **Setup's offer runs in a shell a model drives.** The agent-shell check and the terminal check match `delphi bridge setup`. A terminal is not proof of a person (`docs/reference/cli.md:76` says the same of `relink`). The operator must still make the token with `claude setup-token`.

## 13. Not verified

- ~~That `GET /repos/{owner}/{repo}/attestations/{digest}` answers anonymously~~ **Verified 2026-12-12 by the orchestrator:** for the v0.7.2 `aarch64-apple-darwin` tarball (sha256 `119f404c…5f34`), the unauthenticated request returned HTTP 200 with one attestation, carrying both `bundle` inline and `bundle_url`. `bundle.dsseEnvelope.payload` decodes (base64) to an SLSA provenance v1 statement whose `predicate.buildDefinition.externalParameters.workflow` is `{ref: refs/tags/v0.7.2, repository: https://github.com/jessevondoom/delphi, path: .github/workflows/release.yml}`. I1's precondition holds; I1 still re-reads one response before writing the shell.
- The SLSA predicate's field names and nesting as `attest-build-provenance` v2 writes them (`workflow.path`, `workflow.repository`, `workflow.ref`).
- That GitHub checks a record's signature when it is stored, which is what the anonymous lookup relies on in place of a local check.
- That 0.7.3's assets have records (the attest step may have failed silently, `release.yml:287`).
- The rate-limit answer's exact status (403 or 429) and body wording. The tests accept either status with "rate limit" in the body.
- That `base64 -d` or `-D` exists on every macOS and Linux install.sh supports. With neither, the lookup falls through (§2.1).
- Whether `gh attestation verify` works while signed out.
- That `delphi daemon start --workspace <name>` is built (spec 137 S2a) with that flag. AC-D1c fails the build if it is not.
- How a tool's `Err` reaches the host (`mcp_wire::tool_err`, not read). Assumed: an `isError` text result.
- That today's "os error 35" came from the read timeout and not from elsewhere. Strongly inferred: connect errors never reach the host as raw text (`mcp_daemon.rs:71`), and macOS reports a receive timeout as EAGAIN. Not reproduced.
- That `diff_read` took over 20 s on the branch in question. Whether `host.review` also does slow work before its id (its handler was not read).
- Whether `delphi status` shows a running ask.
- That `delphi connect agy` takes `--status`, `--dry-run` and `--remove` (H1 confirms this before listing them).
- That a bridged `claude` serves the scout specifically: the doctor's `single_call_server` asks for role `writer` (`doctor.rs:380`); spec 143 and `bridge_cmd.rs:44` say the scout's calls are among those served.
- Whether Claude Code needs a restart or a `/plugin` reload after a plugin update. The operator's 0.7.3 test run will settle it. If it does, `delphi connect claude-code --update` should say so in one line, in a later change.

## 14. Review

None yet.
