---
id: spec-154
title: "154: A tester's first step: install without gh, answers that say what to do, a Claude-only setup that can research, and an ask that does not spend unseen"
author: architect
timestamp: "2026-12-12T23:30:00Z"
status: approved   # by the operator, 2026-12-12, at aec65e8bf31a, as written (each OD at its recommendation)
approved_by: "operator (2026-12-12, PR #1170, at aec65e8bf31a, \"approve 1170 at aec65e8bf31a\"; erratum E1 on 2026-12-13, PR #1190, at c14055c9, \"merge 1190 when ready\")"
amendments: "2026-12-13, approved by the operator ('merge 1190 when ready'; PR #1190 at c14055c9; remedy chosen with 'go with your recommendation for the S1 issue' and 'follow your recommendations on outstanding decisions'; cross-family red-team read t_0007 with no P0, earlier reads t_0001, t_0002, t_0004 and t_0005 answered): erratum E1, the whole [bridge] table is pinned and served only from the ratified copy (new slice B1), and bridge setup at a terminal asks before it stores or writes, with a fresh keychain account per attempt (§4.2, §9 AC-S1b/AC-S1c, §8, §15)"
reviewed_by: []   # no Council or Panel; cross-family reads: openai/gpt-6.2-sol t_0024 (strategist seat asked red-team questions, P0 found) and re-read t_0025 at df6987b9 (P0 closed), disposed in §14
source_type: internal_generated
confidence: medium   # every code fact below was read at main 009f0d75 (0.7.3); nothing was run except the orchestrator's one anonymous query of GitHub's attestation API (§13)
source_mission: 2026-10-23-foundational-design
tags: [install, onboarding, mcp, daemon, setup, doctor, bridge, ask-family, testers, help-text]
amends: "specs/076 §3.3 (tier 2, the release signature, is retired from install.sh; an anonymous build-record lookup is added when gh is missing or signed out; a missing record now refuses with or without gh; the unpacked build is run only after a pass or an explicit opt-out); specs/062 §8 (the shape of a host's answer when the daemon cannot be reached)"
---

# Spec 154: A tester's first step

## 1. Scope & Objectives

The operator is about to invite more testers. Three code paths stop a new tester at the first step, a fourth costs them tokens without saying so, and five help texts point them the wrong way. This spec fixes those and nothing else. Making the desktop app the main interface is planned separately (specs 137, 138a/b, 146) and is not part of this spec.

| # | Stops the tester when | Fix |
| :-- | :-- | :-- |
| 1 | they install with the documented anonymous `curl … \| sh` and have no signed-in `gh` | look the download's SHA-256 up in GitHub's public build-record store anonymously and check the record's structure; otherwise refuse with the reason and the cure. The downloaded program is never run before a check passes or the tester opts out (§2) |
| 2 | a host tool answers `daemon_not_running`, or reports a running daemon as not running | keep the old first line; add one JSON line with a plain `text`, a `next` naming the exact command for the operator, and whether the request may have been sent; tell "not running", "not reachable" and "no answer" apart (§3) |
| 3 | they have only a Claude subscription: research keeps nothing | `delphi setup` offers the bridge with one line and a y/N; `delphi doctor` says the same in one line; one shared gate decides when anything may be asked (§4) |
| 4 | `ask_family` with a diff fails with "Resource temporarily unavailable (os error 35)" | the right socket wait, a retry only before the request is written, and an answer that says not to send it again (§5) |
| 5 | the installer, `delphi help connect` and the reference point to the wrong command or describe bare `delphi` wrongly | five help-text corrections (§6) |

### 1.1 What is true today (cited)

- **install.sh.** `install.sh:47-48` sets `GH_OK=1` only when `gh` exists and is signed in (or `GH_TOKEN`/`GITHUB_TOKEN` is set). `install.sh:127` asks `gh api …/attestations/sha256:$got --jq '.attestations | length' … || echo 0`: a gh error of any kind (rate limit, network, a 404) counts as "no record". `install.sh:133-134` stops the install when `GH_OK != 1`, unless `DELPHI_SKIP_ATTESTATION=1`. With `gh` signed in and no record (or a gh error), `CHECK=none` survives, and the script then **runs the unverified program**: `"$bin" --version` at `install.sh:141` (on every path), and `"$bin" release status | grep …` at `:142-146` to decide whether to trust it. `install.sh:5` says "a public repository also works anonymously: curl … | sh". The script requires only `curl`, `tar` and `sha256sum` or `shasum` (`install.sh:73-74`, `:112-114`), not `jq`. It already parses GitHub JSON with `sed` (`install.sh:90`). Its tests are `crates/delphi/tests/install_sh.rs` and use a stub `gh` on `PATH`.
- **The repository is public** (the orchestrator confirmed this with `gh repo view` on 2026-12-12; not re-checked here).
- **What makes the build record.** The release workflow's `publish` job has `id-token: write` and `attestations: write` (`.github/workflows/release.yml:271-274`). It runs `actions/attest-build-provenance` v2 over `dist/*.tar.gz` and `dist/*.dmg` (`:285-292`), with `continue-on-error: true` (`:287`), whose comment says install.sh then checks the release signature (`:286`). It runs only on a tag push (`:267`).
- **The trust list is empty.** `release-keys.json` is `{"keys": []}`, and `crates/delphi/src/release.rs:17` compiles it in. So every build of this repository reports `unsigned` (`release.rs:65-67`), and the release-signature path refuses every release today. A fork compiles in its own list.
- **What the release signature covers.** Spec 036 §3: the manifest of the seed files only. "What the signature does not vouch for: the Rust code." Spec 076 §3.3 calls it weaker than attestation: "the build reports its own signature". To get that report the installer must run the program it has not trusted.
- **`daemon_not_running`.** `crates/delphi-engine/src/mcp_daemon.rs:71` maps *every* `Client::connect` error to one string: "daemon_not_running: Delphi's daemon is not running for this workspace, so nothing was recorded. Start `delphi` in a terminal, or keep working in pack mode (roles, specs and memory still read)". Errors after connect pass through as `e.to_string()` (`:72-82`), so a write failure, a lost reply and a read timeout look alike. `mcp_host.rs:156-167` (`council_unavailable_for`) maps the prefix to `daemon_down` and pastes the whole error into its own first line (`council_unavailable`, `:143-152`). The guide (`docs/guides/using-delphi-from-other-tools.md:150`) relies on the prefix. Since spec 146, bare `delphi` opens the desktop app when it can, otherwise `delphi chat` (`crates/delphi/src/start.rs:305-320`; the `CMDS` row at `crates/delphi/src/main.rs:151`). Spec 136 §1.1 names the command that starts a stopped workspace: `delphi daemon start --workspace <name>` (spec 137 S2a).
- **The pattern to copy.** A research run that keeps nothing carries `empty: {reason, causes, text, next}` (`docs/troubleshooting.md:60-79`). The `council_unavailable` answer keeps the old first line and adds one JSON line (`mcp_host.rs:140-152`).
- **Claude subscription only.** `docs/troubleshooting.md:81-88`: a harness endpoint never serves a single call, so the scout keeps no claim. `delphi doctor` warns about this (`crates/delphi/src/doctor.rs:391-401`, `check_single_calls`) in one sentence of about 120 words; its `single_call_server` asks the router for role `writer` (`doctor.rs:380`), not `scout`. `check_bridge_clis` (`doctor.rs:408-431`) says whether each CLI is eligible. `delphi setup` adds `claude-sub` as a harness endpoint (`crates/delphi/src/setup.rs:328-343`) and never mentions the bridge (`setup.rs:621-728`). The bridge flow takes setup's own `Ui`/`Env` traits (`crates/delphi/src/bridge_cmd.rs:26`, `run_for` at `:169`), refuses inside an agent's shell (`:328-331`, `crate::xenia_terminal::inside_an_agent_seat()`), and needs stdin and stdout to be terminals (`:348-353`). `xenia_terminal::StdTerminal::interactive` checks stdin and **stderr** instead (`xenia_terminal.rs:33-43`).
- **`delphi doctor --fix` and the first start.** Remedies are an enum keyed from doctor findings by check and message prefix (`start.rs:51-99`). `apply_asking` asks each one with default **yes** (`start.rs:150`). The same remedies run in the preflight of a first bare `delphi` start (`start.rs:227-249`). The startup notice shows only the first line of the first warning, cut at 90 characters (`start.rs:120-137`).
- **ask_family's error 35.** `Client::read_value` treats `WouldBlock`/`TimedOut` as a read timeout (`crates/delphi-core/src/client.rs:77`). `ClientError::Io` displays the raw `io::Error` (`client.rs:32`), which on macOS reads "Resource temporarily unavailable (os error 35)". `socket_wait` gives `host.ask_family` and `host.review` the 20 s wait (`mcp_host.rs:41-47`; the list at `:44` names neither), and `ask_polled` uses it for the first call (`mcp_host.rs:61-62`). In diff mode the daemon runs `self.diff_read(&c, &d).await` *before* it creates the task id (`crates/delphi-engine/src/service.rs:2006-2009` against `:2029`). It then writes `task.created` and spawns the jobs (`:2034-2059`) whether or not the MCP process is still listening. The comment at `mcp_host.rs:39-40` names this failure. On 2026-12-12 a coordinator retried a diff-mode `ask_family` four times on this error, so unseen jobs may have started.
- **Help texts.** `install.sh:208` ends with `delphi mcp --print-config <host>`. The `connect` row (`main.rs:169`) lists only `claude-code|copilot|codex|gemini`, though the code takes `agy` (`crates/delphi-engine/src/host_install.rs:11`, `FILE_HOSTS`, through `crates/delphi/src/connect_files.rs:20-22`) and `agy --statusline` (`crates/delphi/src/connect_cmd.rs:463-474`). The generated reference intro (`crates/delphi/src/docs_cmd.rs:239`) and the man page (`docs_cmd.rs:271`) say bare `delphi` "opens the console". A fallback notice (`main.rs:1044`) suggests the bare `curl … install.sh | sh`.

### 1.2 Non-goals

- The desktop app as the main interface, onboarding screens, or anything in `app/` or `ui/`.
- Making the release key, or splitting the dev and release keys (spec 036 §4, §8 Q2). After this spec the release key no longer affects installing.
- **Checking the release signature with a verifier outside the download.** No such verifier exists in the tools install.sh may assume. The release signature can return as an install check only through a later spec that adds one; it never returns as "the build reports on itself".
- Checking a build record's Sigstore signature without `gh` (§2.3).
- Changing `.github/workflows/release.yml` (its `continue-on-error` and its comment at `:286`). That is a gate-changing path, never mixed into a code bundle (OD-8).
- Starting the daemon from a host tool (OD-2).
- A `copilot`-only setup offer (OD-5).
- A request key that would make `host.ask_family` safe to resend (OD-4).

## 2. Fix 1: install without `gh`, and never run what is not checked

### 2.1 Behaviour

**The rule.** install.sh never runs the downloaded program (`"$bin"`, with any argument, `--version` included) until `CHECK` is `attested`, `recorded` or `skipped`. Every refusal happens before the archive is unpacked. The release signature is no longer an install check (§1.2).

After the checksum (unchanged, `install.sh:111-116`), the installer decides in this order:

1. **`DELPHI_INSECURE_TEST=1`** (unchanged, local testing only): `CHECK=skipped`.
2. **`gh` signed in** (`GH_OK=1`). install.sh asks `gh api repos/<repo>/attestations/sha256:<hex>` and tells three outcomes apart by gh's exit status, its output and its error text:
   - **records found:** `gh attestation verify --signer-workflow …/release.yml` must pass (`CHECK=attested`). A failure stops the install and never falls through (unchanged). `DELPHI_SKIP_ATTESTATION=1` cannot skip this check (unchanged).
   - **no record** (an empty list, or HTTP 404): **refuse**, `WHY=no-record`. *This changes today's behaviour*, which runs the program and greps its `release status`.
   - **could not ask** (any other gh failure): **refuse**, `WHY=unavailable`. Today this counts as "no record" (`|| echo 0`).
   If I1 finds that gh's output cannot reliably separate the last two, both use `WHY=unavailable`; the outcome (refuse) is the same.
3. **`DELPHI_SKIP_ATTESTATION=1`** (unchanged place and meaning): `CHECK=skipped`, with today's warning. With no `gh`, no lookup is made.
4. **No `gh`, or not signed in** (`GH_OK=0`): the **anonymous build-record lookup**. install.sh asks GitHub itself, never a `DELPHI_API` mirror, so that a mirror cannot vouch for its own file:
   `GET https://api.github.com/repos/<owner>/<repo>/attestations/sha256:<hex>`, where `<hex>` is the SHA-256 install.sh computed (`$got`).
   The request uses `curl` with the script's own HTTPS-only, TLS 1.2 settings (`install.sh:38-45`), `Accept: application/vnd.github+json`, no credentials, the body written to a file in `$tmp`, and the HTTP status read with `-w '%{http_code}'`. It does not go through `fetch`, whose `-f` hides the status. Outcomes, each distinct:

   | Outcome | When | Result |
   | :-- | :-- | :-- |
   | `found` | 200, and at least one record passes the structural check below | pass, `CHECK=recorded` |
   | `mismatch` | 200, at least one record is readable, its subject is this digest, and none passes | **stop** (never falls through), the "from elsewhere" message |
   | `absent` | 404, or 200 with an empty `attestations` list, or 200 where no readable record has this digest as a subject | refuse, `WHY=no-record` |
   | `unreadable` | 200 but the body or a payload cannot be read: not JSON the reader accepts, no `awk` or no base64 decoder, a record missing a required field, a `payloadType` or `predicateType` other than expected | refuse, `WHY=unreadable` |
   | `rate-limit` | 403 or 429 with "rate limit" in the body | refuse, `WHY=rate-limit` |
   | `unavailable` | any other status, or curl failing (status `000`) | refuse, `WHY=unavailable` |

   A record never passes on a shape the reader does not fully accept.
5. **Only after `CHECK` is set**, the archive is unpacked and `"$bin" --version` runs (today's `install.sh:138-141`, moved after the decision; `:142-146` are deleted).

**The structural check (no jq).** install.sh gains a small POSIX `awk` JSON reader (`awk` is added to the tools checked at the top; without it, the lookup's outcome is `unreadable`). The reader turns a JSON document into one `path<TAB>value` line per scalar, with array indices in the path (in the style of JSON.sh). It rejects malformed input as a whole (unbalanced brackets, a bad escape, trailing garbage). Matching is on **exact paths**, never on a substring of the text, so a field placed outside its intended nesting does not count:

- Outer document: for each `i`, `.attestations[i].bundle.dsseEnvelope.payloadType` = `application/vnd.in-toto+json`, and `.attestations[i].bundle.dsseEnvelope.payload` is a base64 string. A decoder is probed once (`base64 -d`, then `-D`). The decoded statement goes through the same reader.
- Statement: `.predicateType` = `https://slsa.dev/provenance/v1`. At least one `j` with `.subject[j].digest.sha256` = `$got` (lower case).
- `.predicate.buildDefinition.externalParameters.workflow.path` = `.github/workflows/release.yml`.
- `.predicate.buildDefinition.externalParameters.workflow.repository` = `https://github.com/<owner>/<repo>` (compared in lower case).
- `.predicate.buildDefinition.externalParameters.workflow.ref` = `refs/tags/$VERSION` (OD-7, now required: the field is present in the record read on 2026-12-12, §13).

A record whose subject is this digest but which fails any of the last three lines is a `mismatch`. A record missing any path above is `unreadable`, unless another record is `found`.

**The fixture.** I1 starts by capturing, by hand and outside the build, the API response for each asset of one recent release (every tarball and the `.dmg`). It commits one of them unchanged as `crates/delphi/tests/fixtures/build-record-<version>-<target>.json` (public data) and notes in the PR which assets had records. The tests run the reader against that fixture and against mutations of it (§9).

**Mixed and malformed records (re-read t_0025).** When the answer holds several records, a record that matches every pinned field (subject digest, workflow path, repository, tag) passes, and any others are ignored. With no match, a record whose fields are present but different gives `mismatch`. With none readable, the outcome is `unreadable`. The JSON reader matches each field at its exact path. A duplicate key on that path, or a value of the wrong type, makes the record unreadable, never a pass. Fixture mutations in AC-I1e cover mixed lists, duplicate keys and wrong types. One gate sits before unpacking: no refusal path unpacks or runs the program, and the marker test of AC-I1e shows zero executions on every refusal.

### 2.2 What the tester reads (plain words; the exact strings are fixed by tests)

- Lookup found a record:
  `Build record found: GitHub holds a record that this repository's release workflow built this exact file for <version>. (Looked up without the gh CLI: the record's own signature was not checked on this machine.)`
- A record from elsewhere:
  `GitHub holds a build record for this file, but it does not say this repository's release workflow built it for <version>. Nothing was installed.`
- `gh` signed in and verified: today's line (`install.sh:130`), unchanged.
- Any refusal:
  `Who built this download cannot be checked: <reason>. <cure> Or run it again with DELPHI_SKIP_ATTESTATION=1 to install on the checksum alone. Nothing was installed.`

| `WHY` | `<reason>` | `<cure>` |
| :-- | :-- | :-- |
| `no-record` | `GitHub has no build record for this file, so this release cannot be checked` | `Install a release that has one (the latest usually does), or, for a private copy of Delphi whose plan cannot make build records, use the option below.` |
| `unreadable` | `GitHub's answer could not be read on this machine` | `Install gh and run gh auth login, then run this again.` |
| `rate-limit` | `GitHub allows 60 lookups an hour from one address without signing in, and that limit was reached` | `Wait an hour, or install gh and run gh auth login, then run this again.` |
| `unavailable` | `GitHub could not be asked` | `Check the connection and run this again, or install gh and run gh auth login.` |

The skip option is named only where it has an effect. On a signed-in path where a record was found and `gh attestation verify` failed, the refusal does not mention `DELPHI_SKIP_ATTESTATION=1`, because the variable cannot bypass a found record there. The anonymous help says "when GitHub holds a usable build record for this file", never that every release or platform has one.

`no-record` does not suggest `gh auth login`. With this spec, a signed-in `gh` refuses a release with no record too, so it would not help.

- The header comment (`install.sh:21-24`) is rewritten in four sentences or fewer: checksum; then the build record (verified with `gh`, or looked up without it); the program is not run until one passes; otherwise the install stops, and `DELPHI_SKIP_ATTESTATION=1` accepts the checksum alone. `-h` prints the header with `sed -n "2,24p"` (`install.sh:68`): keep the range in step with the new length.
- The anonymous line at `install.sh:5` says when it works: `(without gh, when GitHub holds the release's build record: curl -fsSL …/install.sh | sh)`.

### 2.3 The trust question

**`gh attestation verify` (item 2).** `gh` checks a Sigstore-signed record against the SHA-256 computed on this machine. It verifies the signature and certificate locally, and pins the workflow that made the record. It establishes which workflow built these exact bytes without trusting the API response.

**The anonymous lookup (item 4). This is a lookup, not verified provenance.**
- *What it establishes:* over TLS, `api.github.com` returned, for this repository's store, a record whose statement names these exact bytes and this repository's `release.yml` at the tag `$VERSION`. GitHub accepts a record into a repository's store only from a caller with write access to that repository's attestations (not verified, §13).
- *What it does not establish:* TLS authenticates the endpoint, not the statement's signer. install.sh checks no Sigstore signature and no certificate, so the signer's identity is not established, and the workflow path, repository and ref are taken as written. Freshness is not established either: an old record for these bytes passes. The ref pin means the record at least names this version's tag. A workflow inside this repository with `attestations: write` could write a record naming `release.yml`; the check catches mistakes and mix-ups, not a hostile workflow inside the repository.
- *Why it is still worth having:* it is **independent of the release files**, and the program is not run to get it. A swapped tarball on a mirror (`DELPHI_DOWNLOAD`), or a replaced release asset without a matching record, is caught.

**Why the release signature is gone as an install check.** Getting its answer means running the unverified program (`--version`, `release status`) and believing what it prints. A hostile program prints `signed by …` as easily as a real one, and it has already run by then. Even a valid signature covers the seed files, not the code (spec 036 §3). The earlier draft kept it as a second layer. That ran unverified code on every no-record path, and with `gh`, the same happened on today's no-record path.

**Why refusing is acceptable:**
1. **`curl … | sh` already trusts the origin.** Nothing checks the script itself, so whoever can replace every release file can replace `install.sh`. The checks protect a user whose `install.sh` is intact against a swapped or damaged tarball. The text claims no more than that (§2.2).
2. **Today, nothing that works stops working.** The trust list is empty (§1.1), so every no-record release is already refused, with or without `gh`. The one real loss is a fork that compiles in its own key and has no build records (a private repository on a plan that cannot make them, spec 076 §3.3 tier 2). Such a fork now needs `DELPHI_SKIP_ATTESTATION=1`, and the `no-record` cure says so.
3. **The rule item 2 protects still holds and is stronger.** "Where attestations are available, tier 1 is used and cannot be bypassed" (spec 076 §3.3). A tester with `gh` signed in still gets item 2, and a gh error no longer falls through to running the program.

## 3. Fix 2: answers that say what to do when the daemon cannot be reached

### 3.1 Cases, told apart by stage

D1 splits the client's one call into stages: connect, `auth.issue`, `hello`, then the method's request write, then its reply read (`crates/delphi-core/src/client.rs` gains a write step and a read step, or an error that carries the stage). `HostLink::call_within` (`mcp_daemon.rs:70-83`) then sorts failures:

| Case | When | `error` word | `sent` |
| :-- | :-- | :-- | :-- |
| not running | connect fails with `NotFound` or `ConnectionRefused` | `daemon_not_running` | `no` |
| not reachable | any other connect error, or a failure in `auth.issue` or `hello` | `daemon_unreachable` | `no` |
| no answer | any failure once the method's request write has begun: a failed or partial write, a lost connection, a read timeout | `daemon_no_answer` | `maybe` |

`sent: "maybe"` is used for every failure after the write starts. A failed write is ambiguous: the daemon may have read the whole request.

### 3.2 The shape

- **Line 1, the stopped case: exactly today's sentence** (`mcp_daemon.rs:71`), byte for byte, so hosts that match it whole or by prefix keep working. For the two new words, line 1 is `<word>: <text>`.
- **Line 2** is one JSON object: `{"error": "<word>", "sent": "no"|"maybe", "text": "<one plain sentence>", "next": "<one sentence>", "run_by": "operator", "starts_daemon": false}`.

`<name>` is the workspace the MCP process resolved. When none is resolved, the `--workspace` flag is left out.

- `daemon_not_running`. text: `Delphi is not running for this workspace, so this tool could not run. Roles, skills, specs and memory still work without it.` next: ``Ask the operator to run `delphi daemon start --workspace <name>` in a terminal, then try again.``
- `daemon_unreachable`. text: `Delphi seems to be running, but it did not accept the connection. Nothing was sent.` next: ``Ask the operator to run `delphi daemon status` in a terminal; if it says stopped, `delphi daemon start --workspace <name>`.``
- `daemon_no_answer`. text: `Delphi did not answer within <N> seconds. It may have received this request.` next depends on whether the method can do anything:
  - **A read-only method** (a fixed list in `mcp_daemon.rs`, such as `host.ask_result`, `host.help_result`, `host.council_status`, `host.council_result`, `host.research_result`, `host.handoff_get`; D1 builds the list from the handlers): ``Try once more; if it keeps happening, ask the operator to run `delphi status`.``
  - **Any other method, including any method not on the list:** ``Do not send this again: Delphi may already be acting on it. Tell the operator; they can run `delphi status` in a terminal to see what is running.`` §5.2 has the `ask_family` text.

**Council.** `council_unavailable_for` maps `daemon_not_running` and `daemon_unreachable` (`sent: no`) to `daemon_down`, and passes **line 1 only** into `council_unavailable`, so the host never sees two JSON lines. `daemon_no_answer` (`sent: maybe`) is **not** mapped to `daemon_down`. `request_council` answers the `no_answer` shape with next: ``Do not ask again: the Council may have been accepted. Tell the operator; they can run `delphi status` in a terminal.``

**The wire change is documented.** The guide (`docs/guides/using-delphi-from-other-tools.md:150`), the tool descriptions and the release notes each say: the stopped case keeps its first line exactly; a second JSON line is added; two new words exist; `sent` says whether to resend. A host that matched the whole result text, both lines, breaks, and the release notes say so.

### 3.3 The authority line

The MCP server never starts the daemon (`mcp_host.rs:10-12`, `mcp_daemon.rs:4`), and this spec keeps it that way (OD-2). Two fields only describe this: `run_by: "operator"` and `starts_daemon: false`. Tests enforce it (AC-D1d): no process-start call on any failure path, and every `next` names a command for the operator, never an action for the host.

## 4. Fix 3: a Claude-subscription-only setup that can research

### 4.1 Detection (one function, shared)

`single_call_server` moves from `doctor.rs:378-385` into a module that `doctor`, `setup` and `start` all use. It asks the router for role **`scout`** (research) and role `writer` (topic pages), so it says what the daemon will do for the role that failed. A setup is **harness-only without single calls** when all four hold:

- no allowed endpoint has a path other than `harness` (the test at `doctor.rs:394`);
- `single_call_server` returns `None` for `scout` and for `writer`;
- an allowed harness endpoint names `claude`;
- `harness_single::eligibility(&cfg, "claude", …)` fails only because no token is named (`doctor.rs:427`).

### 4.2 `delphi setup` offers the bridge

At the end of `setup::run`, after `ratify_config` (`setup.rs:724`) and before "Done", the offer is made when the setup is harness-only without single calls **and** the shared gate (§4.4) allows asking.

Setup then says one line and asks once, default no:

> `With only a Claude subscription, research and topic pages cannot keep anything yet. The fix uses a token from claude setup-token; those calls then count against your plan.`
> `Set it up now? [y/N]`

A yes calls `bridge_cmd::run_for(&CLAUDE, …)` **in this process**, with setup's own `Ui` and `Env`, `from_flags: false`, and the claude test (`bridge_test`, made `pub(crate)`). That runs the bridge's own notice, hidden token input, test call, ratification and keychain store, as `delphi bridge setup claude` does. Nothing new is granted: the default is no, the operator makes the token, and the bridge flow still asks the operator to ratify. A no, or a gate that does not allow asking, prints ``Later: delphi bridge setup claude``. A no, a failed test call or a declined ratification leaves the config file and the credential store unchanged.

**The bridge keys are pinned (erratum E1, slice B1).** Today the ratified pin (`config.toml#access`, `delphi_core::lock::access_blocks`) covers the access tables and `PINNED_KEYS` only. `[bridge.*]` is outside it, so `delphi bridge setup` writes a credential reference that nothing ratifies, despite `specs/143` saying the bridge is "ratified like any configuration". A `command:[…]` reference runs a program. E1 changes this:

- **What is pinned.** The whole `[bridge]` table joins the access tables (`ACCESS_KEYS`).
  - `credential` and `probed` decide what runs and with which token.
  - `[bridge.limits]` decides how much one credential may spend.
  - `[bridge.jobs]` decides which jobs run through the bridge, `auto` among them.
  - Every key the parser reads under `[bridge]` (`crates/delphi-adapter/src/config.rs` ~1967-2030) therefore changes what runs or what it spends. An edit to any of them, the operator's own included, is a proposal for `/ratify`, as an edit to `[routing] max_cost_class` is.
- **Where the daemon reads them.** It reads `[bridge]` only from the ratified copy, as it reads every access table. Every read path takes the parsed configuration built from that overlay.
- **Upgrade.** A home whose ratified copy predates the change has no bridge keys pinned.
  - Its bridge is not served until the operator ratifies once.
  - `delphi doctor`'s first bridge line and the release notes say so, naming `/ratify` as the action: terminal setup refuses while that change is pending.
  - An update never ratifies (§3.7).
- **`from_flags`.** It writes the reference and, as before, does not ratify; its bytes and printed outcome are unchanged. What changes is serving: the new reference is not served until `/ratify`, where before E1 it was served at once. A previously ratified reference keeps serving until then. Its closing line says so.

**Ratify first (erratum E1, §15).** At a terminal, `bridge_cmd::run_for` asks for ratification **before** it stores or writes anything. The order: (0) a clean-config check, (1) token, (2) test call, (3) the change built and shown, (4) the operator's yes, (5) the re-check under the locks, (6) the keychain store, (7) the config write, (8) the ratification applied.

- **What clean means.** `config.toml` is clean when the ratify module (`delphi_engine::ratify::list`) has no pending proposal for it, and the module's state was read without error (an unreadable lock or ratified copy is an error that stops the flow, never "no proposal"). Either it has never existed and nothing is pinned for it, or its pin matches. A pending proposal, a pin with no file, or a file with no pin is "another change pending".
- **Step 0 and step 3 both check it.** The check runs at entry, before the token prompt, so a dirty config never asks for a token or spends a test call. It runs again on step 3's own read, so an edit made during steps 1-2 is caught. On a dirty config the flow says so, names `/ratify`, and stores and writes nothing. `setup::run` makes its §4.2 offer only when the config is clean (after `ratify_config` was accepted). This check applies at a terminal only; `from_flags` is unchanged.
- **Nothing before the yes.** Steps 0-4 write nothing: no folder, no file, no proposal, no temp file, and no keychain call. The token typed in step 1 lives only in memory for the test call. A missing `config.toml` is read as empty bytes. A no, an end of input or an interrupted prompt at step 4 leaves the home and the workspace folder exactly as they were.
- **Step 3: one buffer.** Step 3 reads `config.toml` (`B_before`) and builds `B_after` once with `toml_edit` from that read. It parses `B_after` with `delphi_adapter::config::Config::parse` and stops on an error. The shown diff and the expected pin are computed from `B_after`; step 7 writes those same bytes. The diff is shown against the ratified copy with control, bidi and other `Cf` characters escaped, as `/ratify` shows them.
- **Step 5: under the config lock.** After the yes, the flow takes the config writer's lock (`delphi_core::registry_lock`, the one `merge_config` takes) and re-reads `config.toml` and the ratify state. If `config.toml` is no longer `B_before`, or a proposal has appeared, it stops before any keychain call and says nothing was stored or written. It holds that lock through step 8. `ratify::apply` takes its own guard (`locks/ratify.lock`). The flow never takes a lock it already holds, and takes the two in one order, config then ratify. If `ratify` has no entry point that fits, S1 adds one. No lock is held across the prompt.
- **Step 6, only when a token was typed: a fresh account.** The token is stored under a new account for this attempt, `bridge-<cli>-<8 hex>`, never under the account a served reference names. `B_after`'s reference names that fresh account, so no reader can use the new token until step 8 publishes it. Before the store, `Env::secret_get` (returning `Result<Option<…>>`) confirms the fresh account is absent. An error stops the flow with nothing written. If `secret_set` returns an error, the flow reads the account again: an entry found is this attempt's, and it is deleted. A read that fails is reported as "may hold a token under account <name>", never guessed. When the operator gave a reference instead of typing a token, step 6 and its undo do nothing.
- **A `command:` reference given at the terminal** is shown, and the flow asks before running it for the test call (default no). A no stops the flow before step 2. The decline guarantee covers what Delphi writes: config, keychain, proposals and its own temp files. It does not cover side effects of a command the operator named and agreed to run.
- **Step 7** creates the workspace folder if it is missing, writes `B_after` to a `0600` temp file there, `fsync`s it and `rename`s it over `config.toml`.
- **Step 8** applies the ratification for the expected pin computed in step 3, never a fresh re-hash. Once it succeeds, the old account (the one the earlier ratified reference named, if it was a `bridge-<cli>…` account) is deleted. No ratified reference names it any longer, and a failure there is reported, not undone. That pin is the hash of `access_blocks(B_after)`, the projection that now includes the bridge keys. The diff shown in step 3 is the diff of that projection against the ratified copy; the full-file comparison is used only to detect a change between steps 3 and 5. When a token is replaced under an unchanged reference, the projection does not change. Step 3 then says plainly that the token under the named account will be replaced.
- **Apply is all or nothing.** `ratify::apply` writes the ratified copy and then the lock, each atomically. If either step fails, the earlier copy and lock are left in place, or restored, before it returns an error. A failed step 8 therefore never leaves trusted state changed. The ratify guard is taken by every caller in one order, config lock then ratify guard. S1 lists every caller that takes them, and none takes them in reverse.
- **A failure in step 7 or 8 undoes both.** Still under the lock:
  - `config.toml` is put back to `B_before` (temp, `fsync`, `rename`), or removed if it did not exist.
  - The fresh account's entry is deleted. The old account was never touched.
  - The message names the first error and the exact state of `config.toml` and the fresh account, including any undo that itself failed.
- **Readers see one committed generation.** The ratified copy and the lock are two writes. Every reader checks the copy's `blake3` against the lock entry, as the ratify module requires for any ratified copy. A mismatched pair, from a crash or a reader between the two writes, serves the last pair that matches, or nothing for the access tables, never the candidate. A restart in that state behaves the same, and doctor names it.
- **Without a terminal** (`from_flags`): unchanged. It takes a reference (`keychain:`, `env:`, `command:`), never a token on the command line; it tests, writes the reference and does not ratify.

The order applies to `delphi bridge setup claude|copilot` as well, since setup calls the same function. This amends `specs/143` §2.9 (steps 3-5).

### 4.3 `delphi doctor` says it in one line

`check_single_calls` (`doctor.rs:391-401`) gives its warning a short first line that fits the 90-character startup notice (`start.rs:121-127`), then the cure, then the current detail:

> `research and topic pages cannot run: only a Claude subscription is set up`
> `Run delphi bridge setup claude (it asks for a token from claude setup-token), or add an API key with delphi setup.`

The first line names Claude only when §4.1 holds. Otherwise it reads `research and topic pages cannot run: only subscription tools are set up`, and line 2 names `delphi setup`. `delphi doctor` stays read-only and asks nothing.

**The offer in `--fix` and at first start (OD-3).** A new remedy, `Remedy::BridgeClaude`, is keyed in `remedies()` (`start.rs:75-99`) from a `7 model-access` warning starting with the Claude form of the first line. It runs `bridge_cmd::run_for` as in §4.2, behind the same shared gate, and is asked with **default no** (its own default, unlike `apply_asking`'s yes at `start.rs:150`). The preflight of a bare `delphi` start (`start.rs:233-238`) does not offer it when `Remedy::Setup` already ran in the same start.

`docs/troubleshooting.md:81-88` gains the bridge as the first cure for a Claude-only setup, beside the API endpoint.

### 4.4 One gate for all three entry points

One function, `may_ask_operator(flags) -> Result<(), Why>`, lives in the shared module. Setup's offer (§4.2), `doctor --fix`'s remedy and the first start's remedy (§4.3) call it, and nothing else decides. It allows asking only when **all** hold:

- stdin **and** stdout are terminals;
- `crate::xenia_terminal::inside_an_agent_seat()` is false, and none of the host-agent markers in one list in this module is set. The list starts with the markers `inside_an_agent_seat()` already recognizes, plus `CLAUDECODE=1` if it does not already (not verified, §13). Adding a marker here does not change `inside_an_agent_seat()` elsewhere;
- no non-interactive flag was given: setup's `--yes` (which never takes a credential, `setup.rs:287`) and `--check`, and for `doctor --fix` and the first start whatever flag makes them non-interactive today (S2 lists them from `start.rs`).

**The guarantee, stated as it is:** the offer appears only when the process is interactive and not in a recognized agent shell. A terminal is not proof of a person, and an agent shell this list does not know is not excluded. The bridge flow's own checks (`bridge_cmd.rs:328-353`) stay as a second line, and the operator must still make the token with `claude setup-token`.

## 5. Fix 4: `ask_family` and `request_review` time out, and spend unseen

### 5.1 The right wait

`host.ask_family` and `host.review` join the slow wait in `socket_wait` (`mcp_host.rs:44`). Before it hands back the id, the daemon reads the diff and batches it (`service.rs:2006-2018`). The socket must outlast that work (`mcp_host.rs:39-40`). A test holds both methods on the slow list.

### 5.2 A retry only before the request is written

`HostLink::call_within` makes **at most three attempts in total**, 250 ms then 1 s apart. It retries **only** a `daemon_unreachable` failure, that is, before any byte of the method's request has been written (connect, `auth.issue`, `hello`; these start no job). The stages before the write use a short read timeout of their own (5 s), so three attempts cannot stack three long waits. `daemon_not_running` answers at once, without retrying. Once the method's request write has begun, nothing is retried, whatever happens: for `host.ask_family` the daemon may already be preparing the jobs.

A `daemon_no_answer` on the first `host.ask_family`/`host.review` call answers:

- text: `Delphi did not answer within <N> seconds. It may still be preparing this question and may start it and spend tokens on it; nothing here can stop it without its id.`
- next: ``Do not ask again yet: a second ask may start a second set of jobs. Tell the operator; they can run `delphi status` in a terminal to see what is running.``

The raw `os error 35` text never reaches the host. The error log keeps it, redacted (spec 039).

### 5.3 What stays open

After the write begins, the daemon can still start a job whose id the host never sees. §5.1 makes that rare, and §5.2 makes it visible and tells the caller not to repeat it, but neither makes it impossible. OD-4 records the follow-up.

## 6. Fix 5: help texts that point the right way

Five items, each checked at its file and line at 009f0d75.

1. **install.sh's closing hint** (`install.sh:208`). It becomes: `To use Delphi from another coding tool: delphi connect claude-code (or copilot, codex, agy, gemini).` In slice I1, since it is the same file.
2. **The `connect` row** (`main.rs:169`). `about`: `connect Delphi to Claude Code, Copilot, Codex, Antigravity or Gemini CLI, with consent`. The synopsis lists `claude-code|copilot|codex|agy|gemini` wherever it lists `codex|gemini` today, and adds the line `delphi connect agy --statusline`. `detail` gains one sentence: `delphi connect agy` writes Delphi's own files as for Codex and Gemini CLI, and `--statusline` turns on agy's colour status line in its own settings file. The builder confirms `--status`, `--dry-run` and `--remove` for `agy` against `connect_files.rs` before listing them.
3. **The fallback notice** (`main.rs:1044`), shown only by `delphi chat --full-screen` when `delphi-ui` is missing. It names the same condition as install.sh's header line (§2.2): without gh, when GitHub holds the release's build record. A test holds its command equal to the `curl` line in install.sh's header.
4. **The reference intro and the man page** (`docs_cmd.rs:239`, `:271`). Both become: sets up whatever is missing, then opens the desktop app when it is installed, a display is there and this is a terminal; otherwise it runs `delphi chat`, the line-mode terminal interface. `docs/reference/cli.md` and `docs/reference/delphi.1` are regenerated.
5. **A plugin update in Claude Code** (restart or `/plugin` reload): not verified, and not changed here (§13).

## 7. Where this lives

**Recommendation: one spec, 154, that names what it amends** (`amends:` in the frontmatter, and a one-line pointer added to spec 076 §3.3 in this spec's own pull request).

- Fix 1 changes the tier rule spec 076 §3.3 owns. It **retires tier 2** (the release signature) from install.sh, adds the anonymous lookup, makes a missing record refuse with or without `gh`, and replaces "The unpacked build is run only for `--version` and `release status`" with "the unpacked build is not run until a check passes or the operator opts out".
- Fix 2 changes the answer shape spec 062 §8 owns.
- Fix 3 touches setup and doctor (specs 009 and 143).
- Fix 5 corrects help text that specs 146 and 110 left behind.
- `release.yml:286-287` becomes stale. It is fixed in its own gate-changing PR (OD-8), not here.

Separate amendments would mean several spec PRs and build PRs, because a PR may not bundle slices of different specs.

## 8. Slices

| Slice | What | Files (expected) | Est. | Depends on |
| :-- | :-- | :-- | :-- | :-- |
| D1 | §3: the client's stages; three error words with `sent`; today's line 1 kept for the stopped case; the JSON line; the read-only method list; `council_unavailable_for` with line 1 only and no mapping for `no_answer`; the guide's and descriptions' sentences; the release-notes line | `crates/delphi-core/src/client.rs`, `crates/delphi-engine/src/mcp_daemon.rs`, `mcp_host.rs`, `docs/guides/using-delphi-from-other-tools.md` | 4-5 h | none |
| A1 | §5: `host.ask_family` and `host.review` on the slow wait; at most three attempts, only before the write, with a short pre-write timeout; the ask's `no_answer` text | `mcp_daemon.rs`, `mcp_host.rs` | 3-4 h | D1 |
| S2 | §4.1, §4.3, §4.4: the shared detection (scout and writer); the shared gate; the doctor's short first line; `Remedy::BridgeClaude` with default no, behind the gate; the troubleshooting text | `crates/delphi/src/doctor.rs`, `start.rs`, a small shared module, `docs/troubleshooting.md` | 4-5 h | none |
| S1 | §4.2: setup's offer behind the shared gate, calling the bridge flow in process; the ratify-first order (erratum E1); needs B1 merged | `crates/delphi/src/setup.rs` (the offer; `Env::secret_get` and `secret_delete`), `bridge_cmd.rs` (the order of `run_for`), `crates/delphi-engine/src/ratify.rs` and `crates/delphi/src/home.rs` (in-memory diff and a lock-compatible apply, only if not already exposed) | 8-10 h | S2 |
| H1 | §6 items 2-4: the `connect` row, the reference intro and man page, the notice and its test; regenerated reference | `crates/delphi/src/main.rs`, `docs_cmd.rs`, `docs/reference/cli.md`, `docs/reference/delphi.1` (generated) | 1-2 h | none |
| I1 | §2 and §6 item 1: capture the fixture first; nothing run before a pass; the gh outcomes; the anonymous lookup with the `awk` reader and its six outcomes; the release-signature check removed; messages; header, line 5 and `-h` range; closing hint; tests with a fake `curl` and the fixture | `install.sh`, `crates/delphi/tests/install_sh.rs`, `crates/delphi/tests/fixtures/build-record-*.json`, `docs/getting-started.md` if it repeats the rule | 8-10 h | none |
| B1 | Erratum E1: the `[bridge]` table pinned (`ACCESS_KEYS`), read from the ratified copy, the upgrade line in doctor and the release notes; AC-S1c's "bridge keys pinned" case | `crates/delphi-core/src/lock.rs`, the daemon's pinned-key overlay, `crates/delphi/src/doctor.rs`, a changelog fragment | 3-4 h | none |

**Priority and bundles.** Six slices exceed the five-slice cap, so they go in two PRs of spec 154, each slice its own commit with its own `Implements-Spec` trailer and tracker file:

- **PR 1: D1, A1, S2, S1** (the silent-spend fix first, since it is used daily, then the Claude-only setup). About 1,150 hand-written lines with tests. Four slices, so it takes the cross-family review. If it grows past about 1,200 lines, S1 leaves it and goes in a PR of its own (one slice), not into PR 2.
- **PR 2: H1, I1.** About 800 lines. H1 first, I1 last as the riskiest. It depends on nothing in PR 1 and may be opened alongside it.

Each slice is claimed with `delphi forge claim 154 <slice>`. No gate-changing path is in either PR. OD-8's `release.yml` change, if the operator wants it, is a separate PR at the terminal.

## 9. Acceptance criteria

1. **AC-D1a.** With no socket file, a daemon tool's real MCP error result (as the host receives it, through `mcp_wire`) has a first line **equal** to today's `mcp_daemon.rs:71` sentence, and a second line that parses as JSON with `error: daemon_not_running`, `sent: no`, `text`, `next`, `run_by: operator` and `starts_daemon: false`. `next` contains `delphi daemon start --workspace <name>` for the resolved workspace, and leaves the flag out when none is resolved.
2. **AC-D1b.** Against a fake peer: a socket file with nobody listening answers `daemon_not_running`. A connect error of another kind, or a peer that drops during `hello`, answers `daemon_unreachable` with `sent: no`. A peer that closes after reading part of the method request, one that closes after reading all of it, and one that reads all of it and never replies each answer `daemon_no_answer` with `sent: maybe`.
3. **AC-D1c (fitness).** A test tokenises every command quoted in every `next`. Each must parse through the real CLI parser (the `CMDS` table): command path, every flag, and the flag's value. `--workspace`'s value must equal the workspace the test resolved. Every `next` that names a command begins "Ask the operator", "Tell the operator" or names `delphi status` for the operator, never as an action for the host.
4. **AC-D1d (no start).** A scan test lists every process-start call (`std::process::Command`, `delphi_core::spawn`, any launcher) in `mcp_host.rs`, `mcp_daemon.rs` and `mcp_serve.rs`. Any found must be in a named allowlist with a reason and must not be reachable from `HostLink`'s failure paths. With a counting test hook on the launcher seam, every case in AC-D1b records **zero** launch or spawn calls. The existing test at `mcp_daemon.rs:102-107` stays.
5. **AC-D1e (legacy and Council).** For each of the three words, `starts_with(<word>)` holds on the first line of the real MCP error result. `request_council` with `daemon_not_running` or `daemon_unreachable` answers `council_unavailable` with `reason: daemon_down`, and its first line contains exactly one JSON object in the whole result. `request_council` with `daemon_no_answer` does **not** answer `daemon_down`; it carries `sent: maybe` and §3.2's Council `next`.
6. **AC-D1f.** A read-only method on the list gets the "Try once more" `next` on `daemon_no_answer`. Every other method, and a method name not on the list, gets "Do not send this again".
7. **AC-A1a.** `socket_wait("host.ask_family")` and `socket_wait("host.review")` return the slow wait.
8. **AC-A1b.** With a fake peer that fails `hello` twice and then answers, the call succeeds on the third attempt. With one that fails `hello` three times, the host sees `daemon_unreachable` after exactly three attempts and no method request arrives. With one that fails the method write partway, exactly one partial request arrives, there is no second connection, and the host sees `daemon_no_answer` with §5.2's text and no `os error`. With one that reads the whole `host.ask_family` request and never replies, exactly one request arrives (counted at the peer).
9. **AC-S2a.** For a config whose only allowed endpoint is `claude-sub` and has no `[bridge.claude] credential`, the first line of the doctor's `7 model-access` warning equals §4.3's first line and is at most 90 characters. With an API endpoint allowed, there is no such line (unchanged).
10. **AC-S2b.** With the scripted `Ui` and that config, `remedies()` includes `Remedy::BridgeClaude`. Its question defaults to no. Answering with an empty line stores nothing. In a preflight where `Remedy::Setup` ran, it is not offered.
11. **AC-S2c (the gate, at all three entry points).** For setup's offer, `doctor --fix` and the first-start preflight, each with a harness-only Claude config: nothing is asked and nothing is stored when stdin is a terminal and stdout is not; when stdout is a terminal and stdin is not; when `DELPHI_SEAT=1`; when each other marker on the gate's list is set; and when each non-interactive flag is given. With both terminals, no marker and no such flag, the question appears.
12. **AC-S2d (the bridge actually serves research, offline).** With a harness-only Claude config plus a ratified `[bridge.claude]` credential in a fake credential store, the shared `single_call_server` returns the bridged `claude` for role `scout` and for role `writer`, and the doctor prints no `7 model-access` line. Without the credential, both return `None`.
13. **AC-S1a.** With the scripted `Ui`, the gate allowing, and a harness-only Claude config: one y/N, default no. "no" prints the "Later:" line. "yes" runs the bridge flow, so the test sees the token prompt and the test call.
14. **AC-S1b.** After "no", after "yes" followed by a failed test call, and after "yes" followed by a declined ratification, the config file's bytes and the fake credential store are unchanged. The ratification question comes before any `secret_set` call and any config write (the fake records the order).
14a. **AC-S1c (erratum E1).** Tests use the scripted `Ui`, the recording fake `Env` (it logs every call in order and can fail any one), and an injectable writer and applier for steps 7 and 8. Each case snapshots both the Delphi home and the workspace folder:
    - **No, end of input, interrupted.** A no, an end of input, or an interrupted answer at the question leaves both trees byte for byte as before, including whether `config.toml` exists. There are zero `secret_*` calls.
    - **Dirty config.** A dirty config (a pending proposal, a pin with no file, a file with no pin) refuses before the token prompt, with zero test calls and zero `secret_*` calls. A fresh workspace with no `config.toml` and no pin is clean and proceeds.
    - **Changed before the yes.** A `config.toml` changed from inside the `Ui`'s answer, just before it returns yes, stops before any `secret_*` call, with both trees unchanged.
    - **The lock is held.** Inside the fake `secret_set`, a non-blocking try of the config lock fails.
    - **Keychain read error.** A `secret_get` error stops before `secret_set`, with nothing written.
    - **Fresh account.** The token is stored under a new `bridge-<cli>-<hex>` account, and an existing served account's entry is byte for byte unchanged until step 8 succeeds. Reading the served configuration between steps 6 and 8 yields the old token. After a successful apply, the old account is deleted.
    - **`secret_set` error.** A fake `secret_set` that writes and then errors leaves no entry (re-read, delete). One whose re-read also fails reports the possible entry by name.
    - **`command:` consent.** A `command:` reference at the terminal is not run on a no, and nothing is written.
    - **Between the two publications.** A fault between the ratified copy's write and the lock's leaves the served configuration on the earlier pair. So does a restart from that state, and doctor names it.
    - **Failure in step 7 or 8.**
      - A failure injected in step 7, and one in step 8, each leave `config.toml` as `B_before` (or absent, as before).
      - With an earlier entry present, the keychain ends holding that entry. With none, the new one is deleted.
      - The message names both states.
    - **Each check fires on its own.** The tester seam makes a pending edit during step 2, and the flow refuses before the question. Step 5 is also tested with drift in the pin only, and with a file that goes from absent to empty. In the changed-before-yes case, the trees are compared with their state after the hook's edit: the flow adds no write and does not undo the edit.
    - **Dirty config suppresses setup's offer.** `setup::run` does not make its offer on a dirty config.
    - **Bridge keys pinned (B1).** Each of these keys, edited alone, makes a pending proposal, and the parsed configuration the daemon serves keeps the ratified value: `[bridge.claude] credential`, `[bridge.copilot] credential`, `[bridge.copilot] probed`, a `[bridge.limits]` value, and a `[bridge.jobs]` value. A ratified copy from before the change, with a live bridge, leaves both CLIs unserved, and doctor's line names `/ratify`. A copilot probe recorded only live is not trusted. Doctor's first bridge line names the cure. A `from_flags` run leaves the reference unserved until `/ratify`.
    - **Apply failure leaves trust unchanged.** A fault injected in the real `ratify::apply`, after the copy is written but before the lock is, leaves the earlier ratified copy and lock in place.
    - **Pinned hash.** The applier receives the pin computed in step 3. A test hook that changes `config.toml` between steps 7 and 8 makes the apply refuse.
    - **A reference instead of a token.** A reference given at the terminal makes no `secret_*` store, delete or snapshot of the setup account. Resolving the reference for the test call may read what it names, through the resolver, and that read is asserted separately.
    - **The real keychain.** A test against the real `Env`, ignored in CI and run once by S1's builder with the result in the PR, shows "not found" and a denied or locked read mapped apart. Only a verified "not found" selects deletion on rollback. A `secret_set` that returns an error is treated as a possible change: the flow restores the earlier entry if there was one.
    - **`from_flags`.** The path writes the same bytes and prints the same outcome as before the erratum, plus one closing line that the bridge is served after `/ratify`.
15. **AC-H1a.** The `connect` row's synopsis names every host in `host_install::FILE_HOSTS` plus `claude-code` and `copilot`, and the line `delphi connect agy --statusline`. A test reads both.
16. **AC-H1b.** `cli_markdown()` and `man_page()` do not contain "opens the console". Both name the desktop app and `delphi chat`. `cargo test -p delphi --test docs` passes on the regenerated files.
17. **AC-H1c.** A test holds the install command in the `main.rs:1044` notice equal to the `curl` command in install.sh's header line, and both texts name the build-record condition.
18. **AC-I1a (harness).** All install tests use a fake `curl` on `PATH`. It serves `releases/latest`, the fixture downloads (honouring `-o`), and `attestations/sha256:<hex>` with a status and body chosen by the test, and it logs every URL. The tests remove `GH_TOKEN` and `GITHUB_TOKEN`. "gh signed out" uses a stub `gh` whose `auth status` fails. "gh missing" uses a `PATH` holding only links to the tools the script needs, resolved at test time. The stub build, when run with any argument, writes a marker file and prints `unsigned`.
19. **AC-I1b (nothing runs before a pass).** On **every** refusing or stopping path in AC-I1d through AC-I1h, the marker file does not exist afterwards and nothing is installed. On every passing path it exists, and only after the pass message.
20. **AC-I1c (found, against the real response).** With `gh` missing and the committed fixture served for its own digest (the fake download serves bytes with that digest), install.sh installs and prints §2.2's "Build record found" line with the fixture's version. The same with `gh` signed out.
21. **AC-I1d (structure, by mutation of the fixture).** Each of these stops the install with the "from elsewhere" message: the workflow path is `.github/workflows/ci.yml`; the repository is another one; the ref is another tag. Each of these is `unreadable` and refuses: `payloadType` changed; `predicateType` changed; the `workflow` object removed; the body truncated. A statement with the right workflow path, repository and ref placed **outside** `predicate.buildDefinition.externalParameters.workflow` (for instance in a sibling object) does not pass. A record whose only subject is a different digest makes the outcome `absent`.
22. **AC-I1e (each unavailable outcome).** With `gh` missing: 404 → `no-record`; 200 with an empty list → `no-record`; 403 with "API rate limit exceeded" → `rate-limit`; 429 with "rate limit" → `rate-limit`; 500 → `unavailable`; curl failing (status `000`) → `unavailable`; no base64 decoder on `PATH` → `unreadable`; no `awk` on `PATH` → `unreadable`. Each exits non-zero, prints §2.2's refusal with its reason and cure, and names `DELPHI_SKIP_ATTESTATION=1`. The `no-record` text does not mention `gh auth login`.
23. **AC-I1f (signed-in regressions).** With `gh` signed in: records found and `gh attestation verify` passing → installs (unchanged). Records found and verify failing → stops; with `DELPHI_SKIP_ATTESTATION=1` too, still stops. No record → refuses with `no-record` (changed from today). `gh api` failing otherwise → refuses (changed from today). The existing tests in `install_sh.rs` keep passing, except those that asserted the release-signature path, which are replaced by these.
24. **AC-I1g (bypasses).** `DELPHI_SKIP_ATTESTATION=1` with `gh` missing installs on the checksum with today's warning, and the fake `curl`'s log shows **no** request to `/attestations/`. `DELPHI_INSECURE_TEST=1` behaves as today.
25. **AC-I1h (mirror).** With `DELPHI_API` and `DELPHI_DOWNLOAD` set to an `https` mirror and `gh` missing, the fake `curl`'s log shows the lookup went to `https://api.github.com/repos/<repo>/attestations/sha256:<hex>`, not to the mirror.
26. **AC-I1i.** `install.sh -h` prints the updated header in full and nothing from below it. The closing hint names `delphi connect`. The script contains no `release status` call.
27. **AC-all.** No user-facing string added by this spec contains a spec number, "seat", "family", "carrier", "attestation" or "Sigstore", except the environment variable name `DELPHI_SKIP_ATTESTATION`. A test greps the new constants and install.sh's new messages.

## 10. Open decisions

- **OD-1. Fix 1.**
  - (a) Anonymous lookup with structural checks as the only check without `gh`. A missing or unreadable record refuses with or without `gh`. The program is never run before a pass or opt-out. The release signature is retired as an install check (§2). This is I1.
  - (b) The earlier draft: lookup, then the release signature as a second layer. Rejected: it runs the unverified program on every no-record path.
  - (c) Release signature only, after the operator makes the key. Rejected for the same reason.
  - (d) Docs only: tell testers to install `gh`.
  - **Recommendation: (a).** It needs no release key, so the key no longer blocks inviting testers or affects installing. It removes the existing execution on the `gh`/no-record path. Its cost is that a release with no build record is refused for everyone, which is true in practice today (empty trust list, §2.3). Reversal trigger: I1's fixture capture shows the API no longer carries the record inline, which leaves (d) until a verifier exists.
- **OD-2. May the plugin start the daemon from a host?**
  - The daemon acts on the operator's behalf: their endpoints and tokens, auto-approved commands inside the OS sandbox, relay answers.
  - A daemon started from an agent's shell inherits that host's environment and process tree, which spec 137 §4.1 exists to avoid.
  - It would let any tool call bring that authority into being without the operator's act (AGENTS.md: "Do not widen authority").
  - **Recommendation: no.** The answer names the command for the operator, and AC-D1c/d enforce that the MCP process starts nothing.
- **OD-3. Where the bridge offer appears.** **Recommendation:** plain `delphi doctor` stays read-only and prints the line. `delphi doctor --fix` and the first bare `delphi` start offer it through `Remedy::BridgeClaude`, default no, behind the shared gate, and not a second time after setup asked. Reversal trigger: testers report the offer as noise at first start; then keep it in `--fix` only.
- **OD-4. Make `host.ask_family` safe to resend.** Options: a request key the MCP process generates and the daemon remembers for a few minutes; or the daemon checking that the connection is still open before spawning (`service.rs:2059`). **Recommendation: not in this spec.** Open it if `daemon_no_answer` on an ask shows up in the error log after A1.
- **OD-5. A `copilot`-only setup.** The copilot bridge needs a model and a three-call probe (`bridge_cmd.rs:355-358`). **Recommendation:** leave it out of setup's offer. The doctor's line names `delphi bridge setup copilot` when copilot is the only subscription tool.
- **OD-6. Spec home.** **Recommendation: spec 154 with pointers** (§7).
- **OD-7. Pin the record to the release's tag.** **Recommendation: required** (§2.1). The field is present in the record read on 2026-12-12 (§13). It stops a record for another version's bytes, which the subject check already makes unlikely.
- **OD-8. The release workflow (gate-changing, the operator's PR at the terminal).** With this spec, a release whose attest step failed cannot be installed by anyone without the opt-out. **Recommendation:** in a separate PR, remove `continue-on-error: true` at `release.yml:287` so that such a release fails loudly instead of publishing, and rewrite the comment at `:286`, which says install.sh falls back to the release signature. Until then, whoever cuts a release confirms its records with `gh attestation verify` for each asset before announcing it. Reversal trigger: the operator wants forks on private plans that cannot make records to keep releasing from this workflow; then keep `continue-on-error` and fix only the comment.

## 11. Options considered (simpler alternatives)

- **Docs only.** Rejected: the tester meets each step only after failing, and the error text is what they read at that moment.
- **Keep the release signature as a second layer.** Rejected (OD-1 b): it runs unverified code to get a self-report.
- **Substring matching on the decoded statement (the earlier sed/grep sketch).** One less piece of shell. Rejected: it can match a field outside its intended nesting.
- **Use `jq` or `python3` when present.** Rejected: neither can be assumed, and two readers double the test surface. The one `awk` reader is tested against a real response.
- **Accept any record in the store without reading the statement.** Rejected: a record from another workflow would pass.
- **Retry `ask_family` on any error.** Rejected: it starts the jobs twice when the first request got through.
- **Map `no_answer` to `daemon_down` for Council.** Simpler. Rejected: a Council may have been accepted.
- **Start the daemon from the plugin.** Rejected on authority grounds (OD-2).

## 12. Failure modes considered

- **A release publishes with no record** (`continue-on-error`, `release.yml:287`). Every install is refused with `no-record`, which says why and what to do. Mitigations: OD-8, and the release check before announcing.
- **An older release, or a fork's.** No record → `no-record`, with the cure to install a release that has one, or to opt out for a private copy whose plan cannot make records.
- **One asset has a record and another does not** (a platform built separately, or the `.dmg`). The tester on that platform gets `no-record`. I1's capture of every asset, and the release check, find it before testers do.
- **GitHub changes the response shape.** The reader refuses with `unreadable`; it never passes on a shape it does not accept.
- **Many testers behind one address.** Each install spends two of the 60 anonymous requests an hour. The message says so and names `gh auth login`.
- **A hostile workflow inside the repository writes a record naming `release.yml` and the tag.** It passes the anonymous lookup, since no signature is checked (§2.3). It sits inside the trust root `curl … | sh` already has; `gh` users still get the signature check.
- **A host matched the old full sentence.** Line 1 is unchanged for the stopped case. A host that matched the whole result text breaks on the new second line; the release notes say so.
- **A caller resends after an ambiguous failure.** `sent: maybe` and the `next` text say not to; OD-4 is the real fix.
- **A tester says yes to the bridge without understanding the quota cost.** The bridge's own notice (`bridge_cmd.rs:44`) comes first, and the operator ratifies.
- **The offer runs in a shell a model drives that the gate does not recognize.** The gate's guarantee is limited to what it recognizes (§4.4). The operator must still make the token.

## 13. Not verified

- ~~That `GET /repos/{owner}/{repo}/attestations/{digest}` answers anonymously~~ **Verified 2026-12-12 by the orchestrator:** for the v0.7.2 `aarch64-apple-darwin` tarball (sha256 `119f404c…5f34`), the unauthenticated request returned HTTP 200 with one attestation, carrying `bundle` inline and `bundle_url`. `bundle.dsseEnvelope.payload` decodes (base64) to an SLSA provenance v1 statement whose `predicate.buildDefinition.externalParameters.workflow` is `{ref: refs/tags/v0.7.2, repository: https://github.com/jessevondoom/delphi, path: .github/workflows/release.yml}`. I1 still captures every asset of one release before writing the shell.
- That the other assets of a release (other tarballs, the `.dmg`) have records, and that 0.7.3's do.
- The `payloadType` and `predicateType` values exactly as served (expected `application/vnd.in-toto+json`, `https://slsa.dev/provenance/v1`). I1's fixture settles them.
- That GitHub checks a record's signature when it is stored, and that only callers with attestation write access can store one.
- The rate-limit answer's exact status and body. The tests accept 403 or 429 with "rate limit".
- How `gh api` reports a 404 versus other errors (exit status, stderr text). If it cannot be told apart, both refuse as `unavailable`.
- That `awk`, and `base64 -d` or `-D`, exist on every system install.sh supports. Without them the lookup refuses as `unreadable`.
- Whether `delphi update` runs its own download check with a release-signature tier. If it does, it is out of this spec's scope and should get the same rule in a follow-up.
- Which markers `inside_an_agent_seat()` recognizes, and whether Claude Code sets `CLAUDECODE=1` in its shell. S2 reads the function first.
- Which flags make `doctor --fix` and the first start non-interactive today.
- Whether `mcp_host.rs`, `mcp_daemon.rs` or `mcp_serve.rs` contain any process-start call today (AC-D1d lists them).
- That `delphi daemon start --workspace <name>` and `delphi status` exist with those flags. AC-D1c fails the build if not.
- How a tool's `Err` reaches the host (`mcp_wire::tool_err`, not read). Assumed: an `isError` text result. AC-D1a tests through it.
- That today's "os error 35" came from the read timeout. Strongly inferred, not reproduced.
- That `diff_read` took over 20 s on the branch in question. Whether `host.review` also does slow work before its id.
- Whether `delphi status` shows a running ask.
- That `delphi connect agy` takes `--status`, `--dry-run` and `--remove` (H1 confirms).
- Whether Claude Code needs a restart or a `/plugin` reload after a plugin update.

## 14. Review

### 14.0 Re-read t_0025 (2026-12-12), §2 and §14 only, at `df6987b9`

gpt-6.2-sol via copilot (the same model as t_0024), strategist seat asked red-team questions; the red-team seat was not offered. Run by the spec 146 session on a pointer file extracted from the branch. **Verdict: the P0 is closed at the spec level.** No new P0 within the stated threat model.

| Finding | Disposition | Reason |
| :-- | :-- | :-- |
| 1: one gate before unpacking; a marker test showing zero executions on every refusal path | Adopted | §2.1 "Mixed and malformed records" paragraph; AC-I1e. |
| 2: outcome precedence for mixed records; typed path matching that rejects duplicate keys | Adopted | Same paragraph; fixture mutations. |
| 3: say "usable record for this asset"; don't offer the skip flag where it has no effect | Adopted | §2.2. |
| 4: the anonymous pass trusts GitHub's record store, not a signer; hostile record writers are out of scope | Noted | §2.3 already states it. Signature verification before execution is a non-goal here. |

### 14.1 Read t_0024 (2026-12-12)

ask t_0024, gpt-6.2-sol via copilot, a strategist seat asked red-team questions (the red-team seat was not offered), run by the spec 146 session on pointer files from branch `spec/154-tester-first-step` at 8eeab37802d0. Verdict: request changes. Whether this read meets spec 153's cross-family red-team minimum is the operator's call (frontmatter).

| Finding | Disposition | Reason |
| :-- | :-- | :-- |
| 1. P0: the installer runs the unverified download (`--version`, `release status`) before deciding to trust it; the empty key list does not prevent that; the seed signature does not cover the binary; also on the existing `gh`/no-record path | Accepted | Confirmed at `install.sh:127` (`\|\| echo 0`) and `:141-146`. §2.1 now never runs `"$bin"` before `CHECK` is set, and every refusal comes before unpacking. The release signature is retired as an install check, and a verifier outside the download is a non-goal (§1.2). `gh` with no record, or a gh error, now refuses. That changes spec 076 §3.3 tier 2, stated in `amends:` and §7. Cost: releases with no record are refused for everyone, as in practice today (empty trust list); forks with their own key need the opt-out (§2.3, OD-1, OD-8). AC-I1b checks every refusing path with a marker-writing stub. |
| 2. P1: TLS authenticates the endpoint, not the signer; substring matching can match fields outside their nesting; absent, malformed and mismatched are not told apart; call it a lookup | Accepted | A POSIX `awk` JSON reader with exact-path matching replaces the sed/grep sketch (§2.1). Six named outcomes, with `absent`, `unreadable` and `mismatch` separate. A real captured response is committed as a fixture, and mutation tests cover out-of-nesting fields (AC-I1c/d). The ref is pinned to the tag (OD-7). §2.3 and the messages say "lookup" and "record found" and state that signer identity and freshness are not established. |
| 3. P1: `starts_daemon: false` describes and does not enforce; a live-child check can miss a launcher that exits; parse the recommended commands | Accepted | AC-D1d: a scan of the three MCP files with a named allowlist, and a counting launcher hook asserting zero launch calls on every failure path (replacing the live-child check). AC-D1c parses each `next` command through the real CLI parser, flags and resolved workspace included, and requires operator-directed wording. `run_by: operator` added. OD-2 kept. |
| 4. P1: a TTY plus a negative seat check does not establish a person or exclude a host agent's shell; testing only `DELPHI_SEAT=1` proves less than claimed | Accepted | One shared gate, `may_ask_operator`, at all three entry points (§4.4), with stdin and stdout both required, one marker list (with `CLAUDECODE=1` pending verification) and the non-interactive flags. The guarantee is restated as "interactive and not a recognized agent shell". AC-S2c tests each terminal direction, each marker and each flag at each entry point. |
| 5. P1: "never resend after the request is written" leaves failed writes ambiguous; a generic "Try once more" invites a duplicate | Accepted | The client is split by stage (D1). Retry only before any method-write attempt, at most three attempts in total, with a short pre-write timeout (§5.2). Every failure after the write starts is `daemon_no_answer` with `sent: maybe`. "Try once more" only for a fixed read-only list, and "Do not send this again" for everything else, unknown methods included (§3.2). AC-A1b and AC-D1b/f test partial writes, full writes and lost replies against a fake peer. |
| 6. P1: the prefix survives only for `daemon_not_running`; exact-text and whole-result matchers can break; mapping slow to down hides a possibly accepted Council | Accepted | Line 1 of the stopped case is kept byte for byte (§3.2). The wire change is documented in the guide, the tool descriptions and the release notes, which name the whole-result break. `council_unavailable_for` gets line 1 only and does not map `daemon_no_answer`, which gets its own "may have been accepted" next. AC-D1a/e test real MCP error results. |
| 7. P1: the bridge criteria show a prompt and a test call, not that the scout can use the result; the detector asks about the writer | Accepted | Detection asks for `scout` and `writer` (§4.1). AC-S2d checks offline that a ratified bridge makes `single_call_server` serve the scout. AC-S1b checks that "no", a failed test call and a declined ratification leave config bytes and the credential store unchanged. |
| 8. P2: one response does not cover all assets or platforms; older releases, private forks, rate limits and missing decoders need predictable outcomes; regression cases for authenticated installs and bypasses; anonymous help conditional on a usable record | Accepted | I1 captures every asset of one release first (§2.1). AC-I1e covers each unavailable outcome (404, empty list, 403, 429, 5xx, `000`, no decoder, no `awk`). AC-I1f covers signed-in regressions, AC-I1g covers bypasses (no lookup when skipped), and §12 covers older releases, forks and per-asset gaps. The header line, the `main.rs:1044` notice and AC-H1c now state the build-record condition. |

## 15. Erratum E1 (2026-12-13): the bridge keys are pinned, and S1 ratifies before it stores or writes

**Status: approved** by the operator, 2026-12-13 ("merge 1190 when ready"; PR #1190 at `c14055c9`). The S2 builder (PR #1189) stopped S1 on this conflict:
- §4.2 and AC-S1b require that a declined ratification leave the config file and the credential store unchanged.
- `bridge_cmd::run_for` (`crates/delphi/src/bridge_cmd.rs` ~224-248 at main `54c66ee0`) stores the token in the keychain (step 3) and writes `[bridge.claude] credential` (step 4) *before* it asks for ratification (step 5).
- So a decline today leaves both written, plus a pending proposal.
- S1's file list allowed `bridge_cmd.rs` "visibility only", so S1 could not fix it.

The operator chose the remedy on 2026-12-13: "go with your recommendation for the S1 issue".

**Options considered**
- **(a) Chosen:** ratify first, with the order given in §4.2. A declined bridge leaves nothing behind, which is what a tester expects. It costs a change to `run_for` that also reaches `delphi bridge setup`, so it amends 143 §2.9.
- **(b)** Reword AC-S1b to "a declined ratification stays a pending proposal". This keeps the code but leaves a stored token and a written reference after a no.
- **(c)** Undo after a decline: delete the entry and rewrite the config. That is two writes under the locks to reach the state that never writing gives.

**Changed:**
- §4.2: "The bridge keys are pinned" (new slice B1) and a "Ratify first" paragraph.
- §8: B1 is listed after I1, so a slice range written before E1 ("D1 through I1") does not reach it. B1 and S1 each need their own merge words.
- §9: AC-S1b gains the order check, and AC-S1c is new.
- §8: S1's files and estimate, now 8-10 h.

S1 goes in its own PR. Nothing else in the spec changes.

**Failure modes:**
- A crash between steps 6 and 7 leaves the new token under the account while `config.toml` is unchanged. If no reference named the account before, nothing uses it. If one did, the new token, which the operator tested and said yes to, is in use at once. Since the pin covers `config.toml`'s bytes, not the keychain, nothing shows a pending `/ratify`. The ratify-first order cannot close this crash window; the token is one the operator just approved.
- The diff shown and the bytes written could differ. They cannot: one buffer, the pinned `H_after`, and the re-check under the locks.

**Not verified:**
- Whether the real keychain separates "not found" from a read error, as `Env::secret_get` requires (on macOS, `security` exit 44 against a denied or locked keychain). S1 checks this in the real `Env` before relying on it.

**Review.** Read t_0001 (gemini-4-carbon-medium, 2026-12-13) returned `verdict: changes`. Its pointer did not resolve, so it read the question rather than the text, and a second read of this text is owed. Each finding is answered in §4.2:

| Finding | Answer |
| :-- | :-- |
| P0: the excerpt could not be read | Re-read owed |
| P0: another pending change could be ratified unseen | The flow refuses when another change is pending |
| P0: TOCTOU between the diff, the write and the ratification | Re-check under the registry locks; one buffer; temp, `fsync`, `rename`; pinned `H_after` |
| P1: the rollback could delete an earlier token | The earlier entry is read first and restored |
| P1: `from_flags` could launder edits or take a token in argv | Unchanged and never ratifies; a reference only |
| P1: writes before the question survive a no | Nothing is written before the yes; a missing file is read as empty bytes |
| P2: the shown text and the hashed bytes could differ; control characters | One `toml_edit` buffer; `Cf` escaped |
| P2: the criteria need test seams | AC-S1c names the scripted `Ui` and the recording fake `Env` |

A second read (t_0002, gemini-4-carbon-medium, 2026-12-13), of this text, returned `verdict: changes`. Each finding is answered in §4.2:

| Finding | Answer |
| :-- | :-- |
| P0: a failed step 8 rolled back the keychain but left `config.toml` written | A failure in step 7 or 8 puts back both `config.toml` and the keychain |
| P0: a fresh workspace (no file, no pin) was always refused; check at start against at step 3 | "Clean" is defined by the ratify module; a fresh workspace is clean. The check runs at step 0 and again at step 3. Setup offers only when clean; `from_flags` is not gated |
| P1: a keychain read error counted as "none"; a reference given made a keychain call; a missing folder | `secret_get` returns `Result<Option>` and an error stops the flow; keychain steps only when a token was typed; step 7 creates the folder |
| P1: a lock deadlock in step 8; parse check dropped; S1's file list | Config lock, then ratify's own guard, never re-entered; `Config::parse` at step 3; `ratify.rs` and `home.rs` added to S1 |
| P1: criteria no test can show (pinned hash, lock held, two folders, interrupted, failures in steps 7 and 8) | AC-S1c: try-lock inside `secret_set`, a hook between steps 7 and 8, both trees snapshotted, injected writer and applier |
| P2: crash prose claimed the next run would notice | Corrected: nothing shows; the token is the one just approved |

A third read (t_0004, openai gpt-6.2-sol, 2026-12-13) found **no P0** and returned `verdict: changes`. Its first P1 led to a code check: the pin did not cover `[bridge.*]` at all (`crates/delphi-core/src/lock.rs:40-50`). The operator chose to pin the bridge keys ("follow your recommendations on outstanding decisions", 2026-12-13). Answers:

| Finding | Answer |
| :-- | :-- |
| P1: what the operator ratifies (the pin is `config.toml#access`) | The bridge keys are pinned (B1). The diff and pin are of the projection; the full file only detects drift. A token replaced under the same reference is said plainly. |
| P1: the step-3 check is untested; pin-only and absent-to-empty drift; an unreadable ratify state | AC-S1c "each check fires on its own"; an unreadable state stops the flow; setup's offer is suppressed on dirty config. |
| P1: lock scope and order across callers | Config lock then ratify guard, held through apply and undo; S1 lists every caller. |
| P1: a failed apply could leave trusted state changed | Apply is all or nothing, with a fault injected inside the real apply. |
| P1: real keychain mapping; resolver reads for references; `secret_set` error after a change | Real-`Env` test once in S1's PR; resolver reads asserted apart; a `secret_set` error restores. |
| P2: observable criteria | Trees compared after the hook's edit; states per case; `from_flags` behaviour stated (no longer served before `/ratify`). |

A fourth read (t_0005, 2026-12-13) was served through the codex carrier by a family Delphi could not identify, so it does not count as cross-family. Its findings:

| Finding | Answer |
| :-- | :-- |
| P1: the code still writes before it ratifies; no clean or lock checks in the code | True of main; that is what S1 changes. The spec is the order S1 builds. |
| P1: other `[bridge.*]` keys can change what runs or spends | The whole `[bridge]` table is pinned: `limits` and `jobs` decide spend and unattended use |
| P2: the upgrade cases per key; every read path | AC-S1c lists each key and the parsed configuration the daemon serves |
| P2: `from_flags` "unchanged" against "not served" | Bytes and outcome unchanged, plus one closing line; serving changes |

A fifth read (t_0006, Gemini) did not run: the agy CLI hung and was killed, with 0 tokens spent. A sixth (t_0007, openai gpt-6.2-sol, 2026-12-13, cross-family) found **no P0** and returned `verdict: changes`. Answers:

| Finding | Answer |
| :-- | :-- |
| P1: a `command:` resolver runs before consent, so a decline may leave state | The flow asks before running a `command:` reference. The decline guarantee covers what Delphi writes. |
| P1: a failed store that created an entry is not cleaned | Re-read after a `secret_set` error: delete this attempt's entry, or report it by name |
| P1: overwriting a served account lets readers use the new token before apply | A fresh account per attempt; the reference is published by apply; the old account is deleted after |
| P1: the copy and the lock are two writes | Readers check the pair and serve the last matching pair or nothing; restart and doctor tested |
| P2: the upgrade message names a dead end; `from_flags` and the old reference | `/ratify` named; the old ratified reference keeps serving until then |

