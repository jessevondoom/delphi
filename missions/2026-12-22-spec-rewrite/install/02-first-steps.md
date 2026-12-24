---
id: rewrite-first-steps
title: "First run, setup and capabilities"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, install]
---

# First run, setup and capabilities

This chapter covers a person's first minutes with Delphi and what keeps later starts quiet: installing it, starting it for the first time, connecting a model, and getting an answer that says what to do when something is missing. It also covers the *capabilities map*, a record of what the model tools on this machine can use.

The *operator* is the person who runs Delphi. The parts fit together like this:

1. The installer checks the download and puts `delphi` on the machine.
2. Bare `delphi` (the command with no arguments) creates what is missing, offers model setup, and opens an interface.
3. If the only model access is a Claude subscription, Delphi offers the *bridge*: a token that lets the `claude` command-line tool (CLI) serve single calls, which research and topic pages need.
4. Later starts do only cheap checks.
5. When a host tool (a coding tool such as Claude Code that calls Delphi) cannot reach the *daemon* (Delphi's background process), the answer says what happened and what to do.
6. `delphi capabilities` records what each model CLI offers, and any role can ask that record.

Neighbouring chapters hold the rest: "Releases, install and update" (channels, signing, the update state machine), "Projects: identity, scaffold, moves and resolution", "The daemon, one per workspace", and "delphi chat and retiring the console".

## 1. One front door

**FIRST-1.** The operator installs Delphi once, runs it from any directory, and reaches useful work without having to understand workspace internals. Registering a directory adds project features. Git is optional. The one-line model is: "Install once. Run anywhere. Register a directory when you want its own project context. Delphi shares home memory everywhere, adds the active project's memory, and asks before consequential changes." [059/1#2, 059/1#3, 059/1#4]

**FIRST-2.** Bare `delphi` is the path from first launch to everyday use. It resolves or creates the home and default-project state, works out whether model access is already usable, and offers only the setup that is missing. `delphi init`, `delphi setup` and `delphi doctor --fix` stay available for explicit administration. [059/4.1#2, 059/11#2]

**FIRST-3.** After setting up whatever is missing, bare `delphi` opens the desktop app when the app is installed, a display is there and this is a terminal. Otherwise it runs `delphi chat`, the line-mode terminal interface. This chapter calls whichever one opens "the interface". [154/6#6]

**FIRST-4.** Delphi's lifecycle has these states: [059/2#2, 059/2#3, 059/2#4, 059/2#5, 059/2#6, 059/2#7, 059/2#8, 059/2#9, 059/2#10]

| State | How the operator gets there | Result |
| :-- | :-- | :-- |
| Not installed | Installer or package manager | Verified CLI and console installed; a clear next action is printed. |
| Installed, no home | First `delphi` | Home and default workspace created; first-run setup offered; the interface stays reachable if setup is deferred. |
| Home ready, no model | `delphi` or `delphi setup` | Guided model setup can resume; local features that need no model can be used where available. |
| Home ready, no registered project | `delphi` in any directory | Uses the home plus the persistent default-project layer; does not register or write to the current directory. |
| Registered project | `delphi project register` or `delphi project init` | Uses the home plus project context and memory, from the root or any descendant; creates only explicitly authorized scaffold. |
| Returning healthy install | `delphi` | A lightweight preflight, then the interface; no repeated setup and no full doctor output. |
| Update available | `delphi update --check` or an informational notice | Shows the version and a concise release summary; no program file changes. |
| Update requested | `delphi update` | Verifies and stages the selected release, refreshes eligible built-ins, and reports completion and restart state. |

**FIRST-5.** These commands carry the lifecycle: [059/7#2, 059/7#3, 059/7#4, 059/7#5, 059/7#6, 059/7#7, 059/7#8, 059/7#9, 059/7#10]

| Command | What the operator wants |
| :-- | :-- |
| `delphi` | Start or resume onboarding, then open the interface, from any directory. |
| `delphi setup [--check]` | Configure or inspect model access; safe to resume. |
| `delphi project register [path]` | Give a directory its own project scope without requiring Git. |
| `delphi project init [path] [--yes]` | Create the approved project scaffold after showing what will be written. |
| `delphi project scope` | Show the home plus the active project or default scope, and why it resolved. |
| `delphi doctor [--fix]` | Inspect health; with `--fix`, list the safe repairs and ask once for them. |
| `delphi update --check` | Preview an available update without changes. |
| `delphi update` | Apply the selected, verified update and report its effects. |

**FIRST-6.** Help, the command reference, installer output, the README and Getting Started use this same vocabulary and sequence. They do not tell a new operator to run `init → setup → doctor → chat` as mandatory separate steps, and do not imply that `init`, `setup` and `doctor --fix` are all needed before first use. [059/7#11, 059/4.1#2]

### What onboarding never does

**FIRST-7.** Project choice and scaffold never happen silently. The project directory is untouched on a bare launch and a noninteractive launch. `delphi init` writes nothing into projects and makes no network call. [059/8#2, 059/11#3, 054/1.1#2]

**FIRST-8.** Credentials are queried only through approved credential sources and existing harness status interfaces. Setup never reads a provider CLI's credential files or a third-party login store, and never displays a secret value. [059/8#3, 059/4.3#2]

**FIRST-9.** Project and local content is untrusted input. Onboarding cannot ratify it, and cannot widen tool, network or sandbox authority. Onboarding adds no new authority of its own, and relaxes no verification, ratification, taint or approval gate. [059/8#4, 059/0#2, 054/1.1#2]

**FIRST-10.** A model call, network probe, installer verification, update check or release install is disclosed at the step where it happens. No model call is made solely to show onboarding screens. [059/8#5]

## 2. Installing

The installer (`install.sh`) checks who built a download before it runs it. If it cannot check, it refuses, says why, and says what to do. The mechanics of releases, channels and signing are in "Releases, install and update".

### 2.1 Paths and preconditions

**FIRST-11.** The installer script and Homebrew are both supported. Both install the CLI, and the full-screen console when the release contains it; check the download; and report the installed version and the next command. That command is `delphi`, from any directory. The installer checks as section 2.2 says. Homebrew checks the checksum in its formula, not a build record. The release job that updates the formula failed in the last three releases, because GitHub Actions may not open pull requests. [059/3.1#2, review:g8-f43]

**FIRST-12.** The installer requires no project, Git repository or model credential, and does not write into the current directory. [059/3.1#3]

**FIRST-13.** Run interactively, the installer may offer to launch `delphi` afterwards. Declining only ends the installer; it starts no other partial setup flow. Noninteractive output gives the same next action without prompting. [059/3.1#3]

### 2.2 Nothing runs before a check passes

**FIRST-14.** `install.sh` never runs the downloaded program, with any argument (`--version` included), until its internal `CHECK` value is `attested`, `recorded` or `skipped`. One gate sits before unpacking, and every refusal happens before the archive is unpacked. Only after `CHECK` is set is the archive unpacked and `"$bin" --version` run. [154/2.1#2, 154/2.1#19, 154/2.1#28]

**FIRST-15.** A valid SHA-256 checksum is always required. It is never described as proof of who published the file. After the checksum, the installer decides in this order: [059/3.2#2, 154/2.1#3, 154/2.1#4, 154/2.1#5, 154/2.1#9, 154/2.1#10]

| Order | Condition | What happens |
| :-- | :-- | :-- |
| 1 | `DELPHI_INSECURE_TEST=1` (local testing only) | `CHECK=skipped` |
| 2 | The GitHub CLI `gh` is signed in | `gh` is asked for the file's build record (FIRST-16) |
| 3 | `DELPHI_SKIP_ATTESTATION=1` | `CHECK=skipped`, with a warning; with no `gh`, no lookup is made |
| 4 | No `gh`, or not signed in | The anonymous build-record lookup (FIRST-18) |

A *build record* is GitHub's public statement of which workflow built a file.

**FIRST-16.** With `gh` signed in, `install.sh` asks `gh api repos/<repo>/attestations/sha256:<hex>` and tells the outcomes apart by gh's exit status, its output and its error text: [154/2.1#5, 154/2.1#6, 154/2.1#7, 154/2.1#8]

- **Records found:** `gh attestation verify --signer-workflow …/release.yml` must pass (`CHECK=attested`). A failure stops the install and never falls through.
- **No record** (an empty list, or HTTP 404): refuse, `WHY=no-record`.
- **Could not ask** (any other gh failure): refuse, `WHY=unavailable`. If gh's output cannot reliably separate this from "no record", both use `unavailable`; both refuse either way.

**FIRST-17.** `DELPHI_SKIP_ATTESTATION=1` accepts the checksum alone. It cannot skip the check when a signed-in `gh` found a record. The lookup without `gh` (FIRST-18) is openly called weaker than a verified record. Anything weaker than that lookup stays explicit, opt-in and visibly labelled as weaker, and is never chosen automatically. [154/2.1#6, 154/2.1#9, 059/3.2#4, 059/11#7, review:g8-c29]

**FIRST-18.** Installing a public release does not require signing into the GitHub CLI when its build record can be read publicly. Without a signed-in `gh`, `install.sh` asks `GET https://api.github.com/repos/<owner>/<repo>/attestations/sha256:<hex>`, where `<hex>` is the SHA-256 it computed itself. [059/3.2#3, 059/11#7, 154/2.1#10]

- It asks GitHub itself, never a `DELPHI_API` mirror, so that a mirror cannot vouch for its own file.
- It uses `curl` with HTTPS only and TLS 1.2, `Accept: application/vnd.github+json` and no credentials. The body goes to a file in the temporary directory and the status is read with `-w '%{http_code}'`.
- It does not use the script's `fetch` helper, whose `-f` hides the status.

**FIRST-19.** The lookup has six distinct outcomes: [154/2.1#11, 154/2.1#12, 154/2.1#13, 154/2.1#14, 154/2.1#15, 154/2.1#16, 154/2.1#17]

| Outcome | When | Result |
| :-- | :-- | :-- |
| `found` | 200, and at least one record passes the structural check | Pass, `CHECK=recorded` |
| `mismatch` | 200, at least one record is readable, its subject is this digest, and none passes | Stop, never falls through, with the "from elsewhere" message |
| `absent` | 404; or 200 with an empty `attestations` list; or 200 where no readable record has this digest as a subject | Refuse, `WHY=no-record` |
| `unreadable` | 200, but the body or a payload cannot be read: not JSON the reader accepts, no `awk` or no base64 decoder, a missing required field, or an unexpected `payloadType` or `predicateType` | Refuse, `WHY=unreadable` |
| `rate-limit` | 403 or 429 with "rate limit" in the body | Refuse, `WHY=rate-limit` |
| `unavailable` | Any other status, or curl failing (status `000`) | Refuse, `WHY=unavailable` |

**FIRST-20.** A record never passes on a shape the reader does not fully accept, so a change in GitHub's response refuses with `unreadable`. The reader is a small POSIX `awk` program that turns JSON into one `path<TAB>value` line per scalar, with array indices in the path. It uses neither `jq` nor `python3`, because neither can be assumed and two readers double what must be tested. It rejects malformed input as a whole (unbalanced brackets, a bad escape, trailing garbage). It matches exact paths, never a substring, so that a field outside its intended nesting does not count. [154/2.1#18, 154/2.1#20, 154/11#4, 154/11#5, 154/12#5]

**FIRST-21.** The structural check requires all of these. The decoder is probed once (`base64 -d`, then `-D`), and the decoded statement goes through the same reader. [154/2.1#21, 154/2.1#22, 154/2.1#23, 154/2.1#24, 154/2.1#25, 154/10#17]

| Path | Required value |
| :-- | :-- |
| `.attestations[i].bundle.dsseEnvelope.payloadType` | `application/vnd.in-toto+json` |
| `.attestations[i].bundle.dsseEnvelope.payload` | a base64 string |
| `.predicateType` | `https://slsa.dev/provenance/v1` |
| `.subject[j].digest.sha256`, for at least one `j` | the computed digest, lower case |
| `.predicate.buildDefinition.externalParameters.workflow.path` | `.github/workflows/release.yml` |
| `.predicate.buildDefinition.externalParameters.workflow.repository` | `https://github.com/<owner>/<repo>`, compared in lower case |
| `.predicate.buildDefinition.externalParameters.workflow.ref` | `refs/tags/$VERSION` |

The statement must be read, not just present: a record made by another workflow would otherwise pass. The tag stops a record made for another version. [154/11#6, 154/10#17]

**FIRST-22.** When the answer holds several records, one that matches every pinned field passes and the others are ignored. With no match, a record for this digest whose workflow path, repository or tag is present but different gives `mismatch`. A record missing a required path is `unreadable`, unless another record is `found`. With none readable, the outcome is `unreadable`. A duplicate key on a checked path, or a value of the wrong type, makes the record unreadable, never a pass. [154/2.1#26, 154/2.1#28]

**FIRST-23.** The reader is tested against a real API response, committed unchanged as `crates/delphi/tests/fixtures/build-record-<version>-<target>.json`, and against mutations of it. Before that, the API response is captured for every asset of one recent release (each tarball and the `.dmg`), with a note of which had records, because one asset may have a record while another does not. [154/2.1#27, 154/12#4]

### 2.3 What the person installing reads

**FIRST-24.** The exact messages are fixed by tests: [154/2.2#2, 154/2.2#3, 154/2.2#4, 154/2.2#5]

| Case | Message |
| :-- | :-- |
| Lookup found a record | `Build record found: GitHub holds a record that this repository's release workflow built this exact file for <version>. (Looked up without the gh CLI: the record's own signature was not checked on this machine.)` |
| Record from elsewhere | `GitHub holds a build record for this file, but it does not say this repository's release workflow built it for <version>. Nothing was installed.` |
| `gh` signed in and verified | The existing line for that path, unchanged |
| Any refusal | `Who built this download cannot be checked: <reason>. <cure> Or run it again with DELPHI_SKIP_ATTESTATION=1 to install on the checksum alone. Nothing was installed.` |

**FIRST-25.** Each refusal carries its reason and its cure: [154/2.2#6, 154/2.2#7, 154/2.2#8, 154/2.2#9, 154/2.2#10]

| `WHY` | `<reason>` | `<cure>` |
| :-- | :-- | :-- |
| `no-record` | `GitHub has no build record for this file, so this release cannot be checked` | `Install a release that has one (the latest usually does), or, for a private copy of Delphi whose plan cannot make build records, use the option below.` |
| `unreadable` | `GitHub's answer could not be read on this machine` | `Install gh and run gh auth login, then run this again.` |
| `rate-limit` | `GitHub allows 60 lookups an hour from one address without signing in, and that limit was reached` | `Wait an hour, or install gh and run gh auth login, then run this again.` |
| `unavailable` | `GitHub could not be asked` | `Check the connection and run this again, or install gh and run gh auth login.` |

Each anonymous install spends two of the 60 hourly requests, so many people behind one address can reach the limit. [154/12#6]

**FIRST-26.** The skip option is named only where it has an effect. When a signed-in `gh` found a record that failed to verify, the refusal does not mention `DELPHI_SKIP_ATTESTATION=1`, because the variable cannot bypass a found record. The `no-record` message does not suggest `gh auth login`, because a signed-in `gh` refuses that release too. [154/2.2#11, 154/2.2#12]

**FIRST-27.** The script's header comment explains the checks in four sentences or fewer: the checksum; then the build record (verified with `gh`, or looked up without it); the program is not run until one passes; otherwise the install stops, and `DELPHI_SKIP_ATTESTATION=1` accepts the checksum alone. `-h` prints the whole header and nothing below it. The anonymous line reads `(without gh, when GitHub holds the release's build record: curl -fsSL …/install.sh | sh)`. Help for anonymous installs says "when GitHub holds a usable build record for this file", and never that every release or platform has one. [154/2.2#13, 154/2.2#14, 154/2.2#11]

### 2.4 What the checks prove

**FIRST-28.** `gh attestation verify` establishes which workflow built these exact bytes without trusting the API response: it checks the record's signature and certificate locally, against the digest computed on this machine, and pins the workflow. [154/2.3#2]

**FIRST-29.** The anonymous lookup is a lookup, not verified provenance, and Delphi's text claims no more. [154/2.3#3, 154/2.3#4, 154/2.3#5, 154/2.3#6, 154/1.2#5, 154/12#7]

- **It establishes** that, over TLS, `api.github.com` returned from this repository's store a record naming these exact bytes and this repository's `release.yml` at the tag.
- **It does not establish** the signer's identity, since no signature or certificate is checked, or freshness, since an old record for the same bytes passes. It catches mistakes and mix-ups, not a hostile workflow inside the repository that can write records. It relies on GitHub's own access control over who can write records, which Delphi has not verified. [review:g8-c29]
- **It is still worth having** because it is independent of the release files and the program is not run to get it. A tarball swapped on a mirror (`DELPHI_DOWNLOAD`), or a replaced asset without a matching record, is caught.

**FIRST-30.** The release signature is not an install check. Getting its answer means running the unverified program and believing what it prints, and a hostile program prints `signed by …` as easily as a real one. Even a valid signature covers the seed files, not the code. It may return as an install check only through a spec that adds a verifier outside the download, never as "the build reports on itself". The release key does not affect `install.sh`. In `delphi update` the program already installed is a verifier outside the download, so the signature can count there (FIRST-123). [154/2.3#7, 154/1.2#3, 154/1.2#4, 154/7#3, 154/11#3]

**FIRST-31.** If provenance cannot be checked, installation stops with a specific reason and changes no installed program. Refusing is acceptable because `curl … | sh` already trusts its origin: the checks protect a person whose `install.sh` is intact against a swapped or damaged tarball, and claim nothing beyond that. A fork that has no build records needs `DELPHI_SKIP_ATTESTATION=1`, and the `no-record` cure says so. A signed-in `gh` check cannot be bypassed where a record exists, and a gh error never falls through to running the program. [059/3.2#4, 059/11#7, 154/2.3#8, 154/2.3#9, 154/2.3#10, 154/2.3#11, 154/12#3]

**FIRST-32.** Mirror and source overrides keep their HTTPS and warning rules. No release key or credential is embedded in a public installer. [059/3.2#5]

**FIRST-33.** A release published without a build record is refused for everyone who does not opt out. The release workflow must therefore fail loudly when its attest step fails: `continue-on-error: true` is removed from `release.yml`, and its comment about falling back to the release signature is rewritten. This is a gate-changing path, so it goes in its own pull request at the operator's terminal. `(approved, not built)` Until then, whoever cuts a release confirms each asset's record with `gh attestation verify` before announcing it. If the operator wants forks on private plans that cannot make records to keep releasing from this workflow, only the comment is fixed. [154/10#18, 154/12#2, 154/7#7, 154/1.2#6]

### 2.5 The completion message

**FIRST-34.** Success reports the installed version and path, whether the install directory is on `PATH`, whether the desktop app is present (decided, not built), and `Next: run delphi in any directory.` It does not tell the operator to `cd` into a repository. If setup was deferred, `delphi` stays the first-run command and `delphi setup` resumes setup explicitly. The console is not reported, because it is being removed. [059/3.3#2, review:g8-c59]

**FIRST-35.** The installer's closing hint is `To use Delphi from another coding tool: delphi connect claude-code (or copilot, codex, agy, gemini).` [154/6#3]

## 3. The first run

The first run gets the operator to their actual task. Project setup and model setup are separate, and either can wait.

**FIRST-36.** After a successful interactive `delphi init`, Delphi asks once, default yes: `Connect a model now? [Y/n]`. The reason is that a printed hint makes a person leave the flow and remember a second command. [054/2#2, 054/1.2#2, 054/5#2]

- Yes runs the same code as `delphi setup` for that home. No prints the existing hint.
- `--non-interactive`, or standard input that is not a terminal, skips the question and prints the hint. The output of `--non-interactive` stays exactly as it was, because scripts read it.
- A failure in setup is reported as `setup` reports it and does not undo the workspace.
- `delphi setup` itself is unchanged by this. [054/1.1#3]

**FIRST-37.** In a directory that is not within a registered project, Delphi starts in the default workspace, writes nothing to the directory and asks nothing. It prints one line with the exact command that registers this folder (the command in that line is decided, not built). The cost is that a new user must run one command to give the folder its own project. [059/4.2#2, 059/4.2#3, review:g8-d44]

**FIRST-38.** The operator can make the directory a project at any time, with or without Git, by running `delphi project register` or `delphi project init`, which previews the exact scaffold first. Bare `delphi` never creates project files and never assumes that a Git root is the intended project boundary. [059/4.2#4, 059/4.2#5, 059/11#3, review:g8-d44]

**FIRST-39.** Inside a registered project, that line is not printed, and subdirectories resolve to that project. For an existing workspace tied to a Git root, migration preserves its mapping and explains any one-time identity or scaffold action before writing project files. [059/4.2#6]

**FIRST-40.** Delphi detects configured and usable model paths with its credential-safe probes. If a model is available, it goes on to the interface. While no model is set up, it offers guided setup once per launch. Declining opens the interface when a useful local path exists; otherwise Delphi shows a concise explanation and the exact resume command. [059/4.3#2, 059/4.3#3, review:g8-c62]

**FIRST-41.** Setup can be resumed and is idempotent. A partial failure reports what completed and how to continue. It does not erase the home or require starting over. [059/4.3#4]

**FIRST-42.** Project setup and model setup are separate choices. Either may be deferred without blocking the other, or the use of what is available. [059/4.3#6, 059/11#4]

**FIRST-43.** No tour, project summary, research answer or optional preference is required before the interface opens. The first run has no tour and no animation. Any proposed first question or automatic research capture is optional. [059/4.3#5, 054/1.1#4]

**FIRST-44.** Piped, CI, `--no-onboard` and `DELPHI_NO_ONBOARD` starts do not prompt and do not scaffold project files. They may create the central home and default workspace, and they print concise next-step guidance. Existing scripting exit codes and command semantics stay stable. An explicit `delphi project init --yes` is the only noninteractive path that creates project scaffold files. [059/4.4#2]

**FIRST-45.** The app's first screen shows one or two suggested first questions about the operator's own project, as plain text the operator can edit or ignore. Nothing is sent until the operator presses send. The operator chooses the wording. Once answered, the finding is noted in the library (status "noted"). This has low priority. (decided, not built) [054/2#3, 054/3#4, 054/5#3, review:g8-d46]

## 4. When there is only a Claude subscription

With only a subscription, Delphi's agents can work, but nothing serves a *single call* (one prompt, one answer). Research and topic pages then keep nothing. The cure is the bridge. The single call itself is in "The turn loop, context and single-turn calls".

**FIRST-46.** One shared function detects this case for `doctor`, `setup` and the first start. It asks the router for the roles `scout` (research) and `writer` (topic pages), so that it says what the daemon will actually do. The Claude case holds when all four are true: [154/4.1#2, 154/4.1#3, 154/4.1#4, 154/4.1#5, 154/4.1#6]

- no allowed endpoint has a path other than `harness` (a model reached through a CLI);
- nothing serves a single call for `scout`, and nothing does for `writer`;
- an allowed harness endpoint names `claude`;
- `claude` is not eligible for the bridge only because no token is named.

**FIRST-47.** At the end of `delphi setup`, after the configuration is ratified and before "Done", setup makes the offer when FIRST-46 holds, the gate (FIRST-52) allows asking, and `config.toml` is clean (FIRST-59). It asks once, default no: [154/4.2#2, 154/4.2#3, 154/4.2#4, 154/4.2#20]

> `With only a Claude subscription, research and topic pages cannot keep anything yet. The fix uses a token from claude setup-token; those calls then count against your plan.`
> `Set it up now? [y/N]`

**FIRST-48.** A yes runs the bridge flow in the same process, exactly as `delphi bridge setup claude` does: its notice about cost, hidden token input, a test call, ratification and the keychain. Nothing new is granted by the offer: the operator makes the token and is still asked to ratify. [154/4.2#5, 154/12#10]

**FIRST-49.** A no, or a gate that does not allow asking, prints `Later: delphi bridge setup claude`. A no, a failed test call or a declined ratification leaves the config file and the credential store unchanged. [154/4.2#5, 154/15#3, 154/15#9]

**FIRST-50.** `delphi doctor` says it in a short first line that fits the 90-character startup notice, then the cure, then the detail. Plain `delphi doctor` stays read-only and asks nothing. [154/4.3#2, 154/4.3#3, 154/4.3#4, 154/10#13]

| Case | Lines |
| :-- | :-- |
| FIRST-46 holds | `research and topic pages cannot run: only a Claude subscription is set up`, then `Run delphi bridge setup claude (it asks for a token from claude setup-token), or add an API key with delphi setup.` |
| Otherwise | `research and topic pages cannot run: only subscription tools are set up`, then a line naming `delphi setup`; when Copilot is the only subscription tool, the line also names `delphi bridge setup copilot` |

Setup does not offer the Copilot bridge, because that bridge needs a model and a three-call probe. `docs/troubleshooting.md` names the bridge as the first cure for a Claude-only setup, beside the API endpoint. [154/10#15, 154/1.2#8, 154/4.3#6, review:g8-f65]

**FIRST-51.** `delphi doctor --fix` and the first bare `delphi` start offer the same flow as a remedy, behind the same gate, with default **no**. Other remedies default to yes. The first start does not offer it when guided setup already ran in the same start. If testers report the offer as noise at first start, it stays in `--fix` only. [154/4.3#5, 154/10#13, 154/1.1#10]

**FIRST-52.** One function, `may_ask_operator`, decides whether the bridge may be offered, at all three entry points (setup, `doctor --fix`, first start). Nothing else decides. It allows asking only when all hold: [154/4.4#2, 154/4.4#3, 154/4.4#4, 154/4.4#5]

- standard input **and** standard output are terminals;
- `inside_an_agent_seat()` is false and no marker on one shared list of host-agent markers is set. The list holds the markers that function recognizes plus `CLAUDECODE=1`. Adding a marker does not change that function elsewhere;
- no non-interactive flag was given: setup's `--yes` (which never takes a credential) and `--check`, and whatever makes the other two entry points non-interactive.

**FIRST-53.** The guarantee is only this: the offer appears when the process is interactive and not in a recognized agent shell. A terminal is not proof of a person, and an agent shell that the list does not know is not excluded. The bridge flow's own checks stay as a second line, and the operator must still make the token with `claude setup-token`. [154/4.4#6, 154/12#11]

## 5. Setting up the bridge: ratify first

`delphi bridge setup claude|copilot` and the offers in section 4 run the same flow. *Ratifying* is the operator's yes to a shown change; the ratified copy is what the daemon trusts. The order below makes a no leave nothing behind. [154/4.2#35, 154/15#9]

### 5.1 The bridge settings are ratified

**FIRST-54.** The whole `[bridge]` table is pinned with the access tables, because every key in it changes what runs or what it spends. An edit to any of them, the operator's own included, is a proposal for `/ratify`. [154/4.2#6, 154/4.2#7, 154/4.2#8, 154/4.2#9, 154/4.2#10, 154/4.2#11]

| Key | What it decides |
| :-- | :-- |
| `credential`, `probed` | what runs and with which token; a `command:[…]` reference runs a program |
| `[bridge.limits]` | how much one credential may spend |
| `[bridge.jobs]` | which jobs run through the bridge, `auto` among them |

**FIRST-55.** The daemon reads `[bridge]` only from the ratified copy, on every read path, as it does for every access table. [154/4.2#12]

**FIRST-56.** A home whose ratified copy predates this has no bridge keys pinned, so its bridge is not served until the operator ratifies once. `delphi doctor`'s first bridge line and the release notes say so and name `/ratify` as the action, because terminal setup refuses while that change is pending. An update never ratifies. [154/4.2#13, 154/4.2#14, 154/4.2#15, 154/4.2#16]

**FIRST-57.** Without a terminal (`from_flags`), the flow takes a reference (`keychain:`, `env:` or `command:`), never a token on the command line. It tests, writes the reference and does not ratify. The new reference is not served until `/ratify`; a previously ratified one keeps serving until then. The closing line says so. The clean-config check and the ratify-first order do not apply here. [154/4.2#17, 154/4.2#34, 154/4.2#20]

### 5.2 The order at a terminal

**FIRST-58.** At a terminal the flow asks for ratification before it stores or writes anything: [154/4.2#18, 154/4.2#35]

| Step | What happens |
| :-- | :-- |
| 0 | Check that `config.toml` is clean |
| 1 | Token input |
| 2 | Test call |
| 3 | The change is built and shown |
| 4 | The operator's yes |
| 5 | Re-check under the locks |
| 6 | Keychain store |
| 7 | Config write |
| 8 | The ratification is applied |

**FIRST-59.** `config.toml` is *clean* when the ratify module has no pending proposal for it and read its state without error. Either the file has never existed and nothing is pinned for it, or its pin matches. A pending proposal, a pin with no file, or a file with no pin is "another change pending". An unreadable lock or ratified copy stops the flow; it is never read as "no proposal". [154/4.2#19]

**FIRST-60.** The clean check runs at entry, so a dirty config never asks for a token or spends a test call, and again on step 3's own read, so an edit made during steps 1 and 2 is caught. On a dirty config the flow says so, names `/ratify`, and stores and writes nothing. [154/4.2#20]

**FIRST-61.** Steps 0 to 4 write nothing: no folder, file, proposal or temp file, and no keychain call. The typed token lives only in memory for the test call. A missing `config.toml` is read as empty bytes. A no, an end of input or an interrupted prompt at step 4 leaves the home and the workspace folder exactly as they were. [154/4.2#21]

**FIRST-62.** A `command:` reference the operator types at the terminal is run for the test call without a second question, because naming it was the consent (decided, not built: today the flow shows it and asks, default no). A `command:` reference that came from a file or a bundle is still shown first and asked about, default no, and a no stops the flow before step 2. The promise that a decline leaves nothing covers what Delphi writes (config, keychain, proposals, its own temp files), not side effects of a command the operator named or agreed to run. [154/4.2#25, review:g8-d14]

**FIRST-63.** Step 3 reads `config.toml` once (`B_before`) and builds the new bytes once (`B_after`) with `toml_edit`. It parses `B_after` and stops on an error. The shown diff and the expected pin come from `B_after`, and step 7 writes those same bytes, so what is shown and what is written cannot differ. The diff is against the ratified copy, with control, bidi and other `Cf` characters escaped as `/ratify` shows them. [154/4.2#22, 154/15#20]

**FIRST-64.** The diff and the pin cover the projection of the access tables, which includes the bridge keys. The full-file comparison only detects a change between steps 3 and 5. When a token is replaced under an unchanged reference, the projection does not change, so step 3 says plainly that the token under the named account will be replaced. [154/4.2#27]

**FIRST-65.** After the yes, the flow takes the config writer's lock and re-reads `config.toml` and the ratify state. If the file is no longer `B_before`, or a proposal has appeared, it stops before any keychain call and says nothing was stored or written. [154/4.2#23]

- It holds the lock through step 8, undo included. No lock is held across the prompt.
- Every caller takes the two locks in one order, the config lock and then the ratify guard (`locks/ratify.lock`), and never takes a lock it already holds. [154/4.2#23, 154/4.2#28, 154/4.2#29]

**FIRST-66.** Step 6 runs only when a token was typed. The token is stored under a new account for this attempt, `bridge-<cli>-<8 hex>`, never under an account that a served reference names, so no reader can use it until step 8 publishes it. [154/4.2#24]

- Before the store, the flow confirms that the account is absent. A read error stops it with nothing written.
- If the store returns an error, the flow reads the account again. An entry found is this attempt's and is deleted. A read that fails is reported as "may hold a token under account <name>", never guessed.
- When the operator gave a reference instead of a token, step 6 and its undo do nothing.

**FIRST-67.** Step 7 creates the workspace folder if it is missing, writes `B_after` to a `0600` temp file there, `fsync`s it and renames it over `config.toml`. [154/4.2#26]

**FIRST-68.** Step 8 applies the ratification for the pin computed in step 3, never a fresh re-hash. Once it succeeds, the old account is deleted if it was a `bridge-<cli>…` account that the earlier ratified reference named. A failure to delete it is reported, not undone. [154/4.2#27]

### 5.3 When a step fails

**FIRST-69.** Applying a ratification is all or nothing. It writes the ratified copy, then the lock, each atomically. If either fails, the earlier copy and lock are kept or restored before an error is returned, so a failed step 8 never changes trusted state. [154/4.2#28]

**FIRST-70.** A failure in step 7 or 8 undoes both, still under the lock. `config.toml` is put back to `B_before` (temp file, `fsync`, rename), or removed if it did not exist. The fresh account's entry is deleted; the old account was never touched. The message names the first error and the exact state of `config.toml` and the fresh account, including any undo that itself failed. [154/4.2#29, 154/4.2#30, 154/4.2#31, 154/4.2#32]

**FIRST-71.** Every reader checks the ratified copy's `blake3` against the lock entry, because the copy and the lock are two writes. A mismatched pair, from a crash or a read between the two, serves the last pair that matches, or nothing for the access tables, never the candidate. A restart in that state behaves the same, and `delphi doctor` names it. [154/4.2#33]

**FIRST-124.** `delphi doctor` reports a stored token that no setting refers to, such as one left by a crash during setup, and `doctor --fix` offers to delete it, with its own question (decided, not built). The token is unused, but it is still a credential. [review:g8-c61]

## 6. Routine startup

A healthy start is quiet: a few cheap checks, then the interface.

**FIRST-72.** Delphi resolves the workspace, the home layer and the project or default layer before it opens the interface. [059/5#2]

**FIRST-73.** When the install is healthy for the current release and workspace, startup does only the cheap checks needed to attach safely. It does not run a full doctor report or repeat onboarding. [059/5#3, 059/11#5]

**FIRST-74.** The deterministic doctor runs on first use of a release, and when a relevant change invalidates the cached health state. [059/5#4]

**FIRST-75.** The health cache covers only the program version and the settings file: a change to either runs the doctor again. What it does not cover is found in other ways. Changed protected files are counted each time an interface connects. A revoked credential is found by `delphi doctor` or by the next call that uses it. [059/8#6, review:g8-c60]

**FIRST-76.** `delphi doctor` is read-only by default. `doctor --fix` lists the safe fixes and asks once for all of them (decided, not built: today it asks before each). Ratification, sign-in, stored credentials and spending each keep their own question. It keeps the rules for Red cards (actions that always need the operator), and never bulk-ratifies protected content. [059/5#4, review:g8-d14]

**FIRST-77.** A failure that blocks safe operation is reported before the interface opens, with a concise explanation and a command that fixes it. Warnings that do not block appear as a compact notice and stay available in `delphi doctor`. [059/5#5, 059/11#5]

**FIRST-78.** A declined optional remedy is remembered for that preflight and is not asked twice in one launch. Declining setup never counts as a successful model configuration. [059/5#6]

**FIRST-79.** Startup notices and progress obey the reduced-motion and `NO_COLOR` rules. A healthy launch has no decorative delay and needs no animation. [059/5#7]

## 7. Updates, as the operator sees them

How an update is verified, staged and refreshed is in "Releases, install and update".

**FIRST-80.** `delphi update --check` changes nothing. It states the current and available versions, the release channel, a concise change summary, the verification state, and the workspace refreshes affected. [059/6#2]

**FIRST-81.** `delphi update` is the operator's explicit request to install the selected update. It verifies before it replaces files, and reports the program, built-in refresh and daemon-restart outcomes separately. [059/6#3]

**FIRST-123.** `delphi update` runs the installer's build-record check (section 2.2) by itself and asks nothing (decided, not built: today it checks only the checksum published beside the file). If that check cannot run on a machine, a valid release signature is enough, so nobody needs an extra tool to update. The installed program checks that signature itself and never takes the download's word for it. The reason for the check is that a download is input that is not the operator's, and updates are the most used way in. [review:g8-d04]

**FIRST-82.** An ordinary start may show a non-blocking update notice when the update metadata is already on the machine. It never fetches or installs a program to show that notice. No update is applied without an explicit update command or a separately ratified future policy. [059/6#4, 059/11#6]

**FIRST-83.** Workspace and project data, credentials, local memory and active work are not update targets. Update output names proposals and any action the operator still owes. [059/6#6]

**FIRST-84.** This chapter authorizes no new guarantee about update rollback, recovery, backups, partial-failure repair or transactions. Those need a separate spec and the operator's review. `--no-restart`, `--review`, channel selection and other update options keep their meanings. [059/6#5, 059/11#8, 059/9#9]

## 8. When a host tool cannot reach the daemon

A host tool reaches the daemon through Delphi's MCP server. When that fails, the answer says which stage failed, whether the request may have been sent, and what the operator can run.

**FIRST-85.** Failures are told apart by stage: connect, `auth.issue`, `hello`, the request's write, then the reply's read. [154/3.1#2, 154/3.1#3, 154/3.1#4, 154/3.1#5, 154/3.1#6, 154/3.1#7]

| Case | When | `error` | `sent` |
| :-- | :-- | :-- | :-- |
| Not running | connect fails with `NotFound` or `ConnectionRefused` | `daemon_not_running` | `no` |
| Not reachable | any other connect error, or a failure in `auth.issue` or `hello` | `daemon_unreachable` | `no` |
| No answer | any failure once the write has begun: a failed or partial write, a lost connection, a read timeout | `daemon_no_answer` | `maybe` |

A failed write counts as `maybe` because the daemon may have read the whole request.

**FIRST-86.** The answer has two lines. [154/3.2#2, 154/3.2#3, 154/3.2#4]

- **Line 1**, in the stopped case, is one fixed sentence, byte for byte, so that hosts matching it whole or by prefix keep working: ``daemon_not_running: Delphi's daemon is not running for workspace `<name>`, so nothing was recorded. Start `delphi` in a terminal from the project folder, or keep working in pack mode (roles, specs and memory still read). If this is not the workspace you are working in, start the host session again from the project folder``. With no resolved workspace it says `this workspace` in place of the name. For the other two words line 1 is `<word>: <text>`. [review:g8-f63]
- **Line 2** is one JSON object: `{"error": "<word>", "sent": "no"|"maybe", "text": "<one plain sentence>", "next": "<one sentence>", "run_by": "operator", "starts_daemon": false}`.

In the texts below, `<name>` is the workspace the MCP process resolved. When none is resolved, `--workspace` is left out.

**FIRST-87.** The texts are: [154/3.2#5, 154/3.2#6, 154/3.2#7, 154/3.2#8, 154/3.2#9, 154/5.2#3, 154/5.2#4, 154/5.2#5]

| Case | `text` | `next` |
| :-- | :-- | :-- |
| `daemon_not_running` | `Delphi is not running for this workspace, so this tool could not run. Roles, skills, specs and memory still work without it.` | ``Ask the operator to run `delphi daemon start --workspace <name>` in a terminal, then try again.`` |
| `daemon_unreachable` | `Delphi seems to be running, but it did not accept the connection. Nothing was sent.` | ``Ask the operator to run `delphi daemon status` in a terminal; if it says stopped, `delphi daemon start --workspace <name>`.`` |
| `daemon_no_answer`, read-only method | `Delphi did not answer within <N> seconds. It may have received this request.` | ``Try once more; if it keeps happening, ask the operator to run `delphi status`.`` |
| `daemon_no_answer`, any other method | the same text | ``Do not send this again: Delphi may already be acting on it. Tell the operator; they can run `delphi status` in a terminal to see what is running.`` |
| `daemon_no_answer`, first call of `host.ask_family` or `host.review` | `Delphi did not answer within <N> seconds. It may still be preparing this question and may start it and spend tokens on it; nothing here can stop it without its id.` | ``Do not ask again yet: a second ask may start a second set of jobs. Tell the operator; they can run `delphi status` in a terminal to see what is running.`` |

`delphi status` shows only how many tasks run, so it cannot identify a question sent to another model. [review:g8-f68]

The read-only methods are a fixed list in `mcp_daemon.rs`, such as `host.ask_result`, `host.help_result`, `host.council_status`, `host.council_result`, `host.research_result` and `host.handoff_get`. A method that is not on the list is treated as one that can act.

**FIRST-88.** For a Council, `daemon_not_running` and `daemon_unreachable` become `council_unavailable` with reason `daemon_down`. Only line 1 is passed on, so the host never sees two JSON lines. `daemon_no_answer` is never mapped to `daemon_down`, because the Council may have been accepted. `request_council` then answers with the `daemon_no_answer` shape and next: ``Do not ask again: the Council may have been accepted. Tell the operator; they can run `delphi status` in a terminal.`` [154/3.2#10, 154/11#8]

**FIRST-89.** The MCP server never starts the daemon. `run_by` and `starts_daemon` only describe this; tests enforce it. The reasons: the daemon acts on the operator's behalf with their endpoints, tokens and auto-approved commands; started from an agent's shell it would inherit that host's environment and process tree; and any tool call could then bring that authority into being without the operator's act. Every `next` names a command for the operator, never an action for the host. This wording changes in one case (decided, not built): once `delphi daemon start` drops everything from its environment that Delphi does not need, and a test proves it, `next` may let the host agent run that command when the operator asks. The spread of credentials is the real concern, and the cleaned start removes it for every caller. Until that test passes, the present messages stay. The MCP server itself still never starts the daemon. [review:g8-d45, 154/3.3#2, 154/1.2#7, 154/10#9, 154/10#10, 154/10#11, 154/10#12, 154/11#9]

**FIRST-90.** `host.ask_family` and `host.review` use the slow socket wait, because the daemon reads and batches the diff before it hands back an id and the socket must outlast that work. [154/5.1#2]

**FIRST-91.** A call makes at most three attempts in total, 250 ms and then 1 s apart. It retries only `daemon_unreachable`, that is, before any byte of the request was written, because those stages start no job. They use their own 5-second read timeout, so three attempts cannot stack three long waits. `daemon_not_running` answers at once, without retrying. Once the write has begun nothing is retried, because a retry could start the jobs twice. [154/5.2#2, 154/11#7]

**FIRST-92.** The raw `os error 35` text never reaches the host. The error log keeps it, redacted. [154/5.2#6]

**FIRST-93.** After the write begins, the daemon can still start a job whose id the host never sees. The rules above make that rare and visible, not impossible. Making `host.ask_family` safe to resend is not part of this spec. It is opened if `daemon_no_answer` on an ask shows up in the error log. [154/5.3#2, 154/10#14, 154/1.2#9, 154/12#9]

**FIRST-94.** The guide (`docs/guides/using-delphi-from-other-tools.md`), the tool descriptions and the release notes each say that the stopped case keeps its first line exactly, that a second JSON line is added, that there are two new words, and that `sent` says whether to resend. The release notes also say that a host which matched the whole result text breaks. [154/3.2#11, 154/12#8]

## 9. The capabilities map

What each model CLI can use (connectors, plugins, skills, agents, models) differs by machine, sign-in and project. `delphi capabilities` records it in one snapshot, before any session, so that the operator can see it and Delphi's roles can ask it. The map is built. [038/038#2, 038/1#2]

**FIRST-95.** The command installs and configures nothing. It calls no model unless told to, and does not list a CLI's built-in tools, because no CLI has a command for that. [038/1#3]

**FIRST-96.** The snapshot is `<home>/capabilities.json`. The command's forms are: [038/038#2, 038/2#2]

| Form | Effect |
| :-- | :-- |
| `delphi capabilities` | show the saved snapshot; collect one if none exists |
| `--refresh` | collect again, save, show |
| `--ask` | collect, also ask the models of `claude` and `agy` (spends a request each), save, show |
| `--json` | the snapshot as JSON |
| `--project <dir>` | also scan this project; repeatable |
| `--quiet` | save and print nothing; the background start uses it |
| `--home <dir>` | the Delphi home |

**FIRST-97.** It exits 0 on success, including when CLIs are missing or broken, and 1 if the snapshot cannot be written. It needs no terminal and no workspace. [038/2#3]

### 9.1 What is collected

**FIRST-98.** Each CLI is asked with its own commands, and some files are read: [038/3#3, 038/3#4, 038/3#5, 038/3#6, 038/3#7]

| CLI | Commands run | Read from disk |
| :-- | :-- | :-- |
| `claude` | `--version`, `auth status --json`, `mcp list`, `plugin list --json` | `~/.claude/skills`, `~/.claude/agents` |
| `agy` | `--version`, `mcp list`, `plugin list`, `agents`, `models` | `~/.gemini/config/mcp_config.json`; skills in `~/.gemini/antigravity-cli/builtin/skills`, `~/.gemini/skills`, `~/.agents/skills` |
| `codex` | `--version`, `mcp list --json`, `debug models` | none |
| `copilot` | `--version` | only whether `~/.copilot/config.json` exists; the file is never opened, because it may hold a token |
| `gemini` | `--version`, `mcp list`, `extensions list` | `~/.gemini/settings.json` (`mcpServers`) |
| `ollama` | `--version`, `list` | none |

**FIRST-99.** Every command has a 45-second limit, or 180 seconds for `--ask`. A hung CLI is killed and recorded. [038/3#2]

**FIRST-100.** For each project directory, `.mcp.json`, `.claude/skills`, `.agents/skills`, `.gemini/skills` and `.claude/agents` are read. The directories are every `--project`, the Git root of the working directory, and every project that a workspace in the home registers. Nothing is run inside a project. [038/3#8]

**FIRST-101.** A skill is a directory holding a `SKILL.md`, found up to three levels down. Its frontmatter `description` is kept, first line only for a folded or literal block, cut at 100 characters. [038/3#9]

**FIRST-102.** Every item carries a `source`: [038/4#2, 038/4#3, 038/4#4, 038/4#5]

| `source` | Meaning |
| :-- | :-- |
| `cli` | The CLI itself reported it. The most reliable. |
| `disk` | Read from a config file or directory. Accurate about what is configured, silent on whether it works. |
| `model` | A model was asked with `--ask`. Stored only in `asked`, shown under "asked, not verified", and never merged into the lists. A model can be wrong or leave things out. |

**FIRST-103.** The snapshot has `schema: 1` and these fields: [038/5#2]

| Record | Fields |
| :-- | :-- |
| `Snapshot` | `schema`, `taken_unix`, `delphi_version`, `clis` (list of `CliEntry`), `projects` (list of `ProjectEntry`) |
| `CliEntry` | `cli`, `installed`, `path`, `version`, `auth`; lists of `Item`: `mcp`, `plugins`, `extensions`, `skills`, `agents`, `models`; `asked` (optional string); `notes` (strings) |
| `ProjectEntry` | `path`; lists of `Item`: `mcp`, `skills`, `agents` |
| `Item` | `name`, `detail`, `source` |

**FIRST-104.** `auth` is `signed in, <plan>` or `signed out` where the CLI can say (`claude`), else empty. `notes` holds what could not be read and why. [038/5#3]

**FIRST-105.** A snapshot file that does not parse is treated as absent. Projects from an earlier snapshot are kept while their directory exists and they were not rescanned. A new schema number is a new file format, and a reader of `schema: 1` ignores fields it does not know. [038/5#3]

### 9.2 Privacy

**FIRST-106.** Config files give only a server's name and where it points: a URL with its query and fragment removed, or the command alone. `env`, `headers` and `args` are never read into the snapshot, because they hold tokens and keys. [038/6#2]

**FIRST-107.** No credential, token or account identifier is stored, the account's email included. The file has the user's default permissions inside the Delphi home, which is outside any project, so that it is not committed by accident. [038/6#3, 038/5#3]

**FIRST-108.** `--ask` sends a fixed prompt that carries no workspace content, and never runs unprompted. [038/6#4, 038/12#3]

### 9.3 Failures and refreshes

**FIRST-109.** The command never fails because a CLI misbehaves. The problem is recorded on that CLI and the rest is still collected: [038/7#2, 038/7#3, 038/7#4, 038/7#5, 038/7#6, 038/7#7]

| Case | What is recorded |
| :-- | :-- |
| Not on `PATH` | `installed: false`, no note |
| Non-zero exit | a note such as `` `agy models` exited 2: <first stderr line, 160 characters> `` |
| Timeout | `did not answer in 45s` |
| Exit 0, nothing on stdout, something on stderr | `printed only an error: …`; without this a broken install would read as "nothing configured" |
| Missing config file | skipped silently, since a missing file is normal |
| Config file that exists and cannot be read or parsed | a note naming the file, because otherwise the operator cannot tell why a server is missing (decided, not built: today it is skipped silently) [review:g8-c63] |

**FIRST-110.** `delphi setup` and a successful `delphi update` (neither with `--check`) start `delphi capabilities --refresh --quiet` as a detached process and do not wait, so no CLI can slow or fail them. After an update the process is the newly installed program, so `delphi_version` says which release took the snapshot. [038/8#2]

- A snapshot under 60 seconds old is not refreshed again.
- `DELPHI_NO_BACKGROUND_PROBE=1` turns the background start off.
- Two refreshes at once are harmless: the file is written beside its name and renamed over it, so a reader sees one whole snapshot.

**FIRST-111.** The daemon does not refresh the map on a schedule. A daily refresh is an open operator decision `(draft, not approved)`; the recommendation is no, because one command refreshes the map, and a timer that probes CLIs can wake a sleeping login or spend quota. [038/12#2, 038/12#3]

**FIRST-112.** Known limits: [038/10#2, 038/10#3, 038/10#4, 038/10#5]

- The free-text lists of `agy` and `gemini` are kept one line per item. Only their empty form has been seen, so a non-empty form may need a real parser.
- Servers packaged in `agy` plugins (`plugins/<name>/mcp_config.json`), and `claude`'s user-scope servers in `~/.claude.json`, are not read from disk. The latter already appear in `claude mcp list`.
- A connector that is configured but not logged in shows as listed. Only `claude`'s list reports health.
- A CLI changed since the last refresh shows its old state until the next `setup`, `update` or `--refresh`.

### 9.4 Any role can ask

**FIRST-113.** The map is not put in any prompt. One read-only tool, `external_available { need: "github" }`, answers `available:` or `not available:`. A role calls it only when it needs to know whether something outside Delphi is possible. [038/11#2, 038/11#3, review:g8-d15]

**FIRST-114.** Any role's call is answered (decided, not built: today every role but the orchestrator is refused with `only the orchestrator asks what is available`). The tool is Green (it never asks the operator) and writes nothing. It reads `<home>/capabilities.json`, finding the home from the workspace's `local/` directory. [038/11#4]

**FIRST-115.** Only a usable match is a yes. Every word of `need`, with filler such as "tool" or "connector" dropped, must appear in an item's name or description. [038/11#5]

| Item | Usable when |
| :-- | :-- |
| Skill, plugin, agent or model | it is present |
| Connector | the CLI reports it as connected |

It is not a yes when the connector failed its health check or needs authentication, is disabled, is only configured in a file (never health-checked), or belongs to a CLI that is signed out. A CLI that is not installed offers nothing.

**FIRST-116.** Every answer that is not a yes ends the same way: if the task needs it, stop and report that the external tool was not available; do not substitute or pretend. Having no map gives the same answer, with a note that the operator can run `delphi capabilities`. A map over seven days old still answers, with its age. [038/11#6]

**FIRST-117.** A yes names the CLI or project that offers the item and says that only a task on that CLI's seat can use it. The tool routes nothing. [038/11#7]

**FIRST-118.** The answer shows only names, reduced to plain characters and cut to 60 characters. Descriptions are text other people wrote, so they are matched but not shown, and the answer therefore does not lower the trust ceiling of the work that asked. [038/11#8]

## 10. Help texts that point the right way

**FIRST-119.** The `connect` row of the command help reads `connect Delphi to Claude Code, Copilot, Codex, Antigravity or Gemini CLI, with consent`. Its synopsis lists `claude-code|copilot|codex|agy|gemini` and the line `delphi connect agy --statusline`. Its detail says that `delphi connect agy` writes Delphi's own files, as for Codex and Gemini CLI, and that `--statusline` turns on agy's colour status line in its own settings file. `--status`, `--dry-run` and `--remove` are listed for `agy` only if the code supports them. [154/6#4]

**FIRST-120.** The notice shown by `delphi chat --full-screen` when `delphi-ui` is missing gives the same install command as `install.sh`'s header, and the same condition: without gh, when GitHub holds the release's build record. [154/6#5]

**FIRST-121.** The introduction of the generated command reference, and the man page, describe bare `delphi` as in FIRST-3. [154/6#6]

**FIRST-125.** After a Claude Code plugin update, the help advises restarting the session. It does not claim that a reload is enough, because that was never checked; a restart is the cautious advice, and the server note already gives it. [review:g8-c64]

**FIRST-122.** The strings added by the rules in sections 2, 4, 5, 8 and 10 use plain words. None contains a spec number, "seat", "family", "carrier", "attestation" or "Sigstore", except the variable name `DELPHI_SKIP_ATTESTATION`. [154/9#49]

## Acceptance checks

### First run, startup and updates

| Check | Proves |
| :-- | :-- |
| Unit tests of the `init` question cover interactive yes, interactive no, non-interactive and non-terminal. A scratch-home run shows the non-interactive output byte-identical. [054/3#3, 054/4#2] | FIRST-36 |
| The completion message is right in interactive and noninteractive installs, and says Delphi can run in any directory. [059/10#2] | FIRST-13, FIRST-34 |
| A public release installs without `gh auth login`. A tampered artifact, a missing checksum, an invalid or absent required build record, and an unsupported platform each leave installed files untouched. [059/10#3] | FIRST-15, FIRST-18, FIRST-31 |
| First launch behaves as section 3 says with a model, without one, with setup deferred, in a Git project, in an unregistered Git directory and in a non-Git directory. In an unregistered directory nothing is asked and one line gives the register command. No project file appears without explicit register or init. [059/10#4, review:g8-d44] | FIRST-7, FIRST-37 to FIRST-42 |
| Explicit project init works without Git, previews paths, preserves existing files and produces the standard layout. [059/10#5] | FIRST-5, FIRST-37 |
| A repeated healthy start does not repeat onboarding or print the full doctor report. A blocking finding is still shown, and warnings can still be inspected. [059/10#6] | FIRST-73 to FIRST-77 |
| A piped or headless launch neither prompts nor writes project files, and exit codes are stable. [059/10#7] | FIRST-44 |
| `delphi update` refuses a download whose build record does not verify, asks nothing, and accepts a valid release signature when the check cannot run. [review:g8-d04] | FIRST-123 |
| The update check changes nothing. Update output separates program replacement, workspace refresh and daemon restart, and claims no rollback or recovery. [059/10#8] | FIRST-80, FIRST-81, FIRST-84 |
| Output respects `NO_COLOR` and reduced-motion settings. [059/10#9] | FIRST-79 |

### Installer

| Check | Proves |
| :-- | :-- |
| Every install test uses a fake `curl` that serves the release, the downloads and the record with a chosen status and body, and logs every URL. `GH_TOKEN` and `GITHUB_TOKEN` are removed. "Signed out" and "missing" `gh` are separate cases. The stub build writes a marker file when run. [154/9#40] | the harness for the rows below |
| On every refusing or stopping path the marker file is absent and nothing is installed. On every passing path it appears only after the pass message. [154/9#41] | FIRST-14 |
| With `gh` missing, and with `gh` signed out, the committed fixture installs and prints "Build record found" with its version. [154/9#42] | FIRST-18, FIRST-23, FIRST-24 |
| Another workflow path, repository or tag stops with the "from elsewhere" message. A changed `payloadType` or `predicateType`, a removed `workflow` object and a truncated body are `unreadable`. Correct values outside the intended nesting do not pass. A record for another digest only is `absent`. [154/9#43] | FIRST-19 to FIRST-22 |
| Fixture mutations cover mixed lists, duplicate keys and wrong types. [154/2.1#28] | FIRST-22 |
| 404 and an empty list give `no-record`; 403 and 429 with "rate limit" give `rate-limit`; 500 and a curl failure give `unavailable`; no base64 decoder and no `awk` give `unreadable`. Each exits non-zero with its reason and cure and names the skip variable. `no-record` does not mention `gh auth login`. [154/9#44] | FIRST-19, FIRST-25, FIRST-26 |
| With `gh` signed in: a verified record installs; a failed one stops, with the skip variable too; no record refuses; any other `gh api` failure refuses. [154/9#45] | FIRST-16, FIRST-17 |
| With `gh` missing, the skip variable installs on the checksum with the warning and makes no `/attestations/` request. `DELPHI_INSECURE_TEST=1` behaves as before. [154/9#46] | FIRST-15, FIRST-17 |
| With `DELPHI_API` and `DELPHI_DOWNLOAD` set to a mirror, the lookup still goes to `https://api.github.com/…`. [154/9#47] | FIRST-18 |
| `install.sh -h` prints the whole header and nothing below it. The closing hint names `delphi connect`. The script has no `release status` call. [154/9#48] | FIRST-27, FIRST-30, FIRST-35 |

### Claude-only setup and the bridge

| Check | Proves |
| :-- | :-- |
| With only `claude-sub` allowed and no bridge credential, the first line of the doctor's `7 model-access` warning is the Claude line, at most 90 characters. With an API endpoint allowed there is no such line. [154/9#10] | FIRST-46, FIRST-50 |
| The remedy is offered with default no; an empty answer stores nothing; it is not offered after guided setup ran. [154/9#11] | FIRST-51 |
| At all three entry points nothing is asked or stored when either stream is not a terminal, when any marker is set (`DELPHI_SEAT=1` among them) or when any non-interactive flag is given. With none of these, the question appears. [154/9#12] | FIRST-52 |
| With a ratified bridge credential in a fake store, the bridged `claude` serves `scout` and `writer` and the doctor prints no `7 model-access` line. Without it, neither is served. [154/9#13] | FIRST-46 |
| Setup asks one y/N with default no. "No" prints the "Later:" line; "yes" shows the token prompt and the test call. [154/9#14] | FIRST-47 to FIRST-49 |
| After a no, a failed test call and a declined ratification, config bytes and credential store are unchanged. Ratification is asked before any `secret_set` or config write. [154/9#15] | FIRST-49, FIRST-58 |
| A no, an end of input and an interrupted answer leave home and workspace byte for byte as before, with zero `secret_*` calls. [154/9#16] | FIRST-61 |
| Each kind of dirty config refuses before the token prompt, with no test call and no `secret_*` call. A fresh workspace proceeds. Setup makes no offer on a dirty config. [154/9#17, 154/9#30] | FIRST-47, FIRST-59, FIRST-60 |
| A config changed just before the yes returns stops before any `secret_*` call, and the flow adds no write and does not undo the edit. A pending edit during step 2, pin-only drift, and an absent file turned empty are each caught on their own. [154/9#18, 154/9#29] | FIRST-60, FIRST-65 |
| Inside `secret_set`, a non-blocking try of the config lock fails. [154/9#19] | FIRST-65 |
| A `secret_get` error stops before `secret_set`, with nothing written. [154/9#20] | FIRST-66 |
| The token goes to a new `bridge-<cli>-<hex>` account. The served account is unchanged, and still served, until step 8 succeeds; it is then deleted. [154/9#21] | FIRST-66, FIRST-68 |
| A `secret_set` that writes and then errors leaves no entry. If the re-read also fails, the possible entry is reported by name. [154/9#22] | FIRST-66 |
| A typed `command:` reference is run with no question. One that came from a file or a bundle is shown first; it is not run on a no, and nothing is written. [154/9#23, review:g8-d14] | FIRST-62 |
| A stored token that no setting names is reported by the doctor, and is deleted only on a yes. [review:g8-c61] | FIRST-124 |
| A fault between the ratified copy's write and the lock's keeps the earlier pair served, after a restart too, and the doctor names it. [154/9#24] | FIRST-71 |
| Failures injected in steps 7 and 8 leave `config.toml` as `B_before`, or absent. An earlier keychain entry survives and a new one is deleted. The message names both states. [154/9#25, 154/9#26, 154/9#27, 154/9#28] | FIRST-70 |
| A fault inside the real apply, between copy and lock, leaves the earlier ratified copy and lock in place. [154/9#32] | FIRST-69 |
| The applier receives step 3's pin, and refuses if `config.toml` changes between steps 7 and 8. [154/9#33] | FIRST-68 |
| A reference given at the terminal makes no `secret_*` store, delete or snapshot of the setup account. The resolver's own read is asserted separately. [154/9#34] | FIRST-66 |
| A test on the real keychain, ignored in CI and run once by the builder with the result in the pull request, shows "not found" and a denied or locked read told apart. Only a verified "not found" selects deletion on rollback. [154/9#35, 154/15#22] | FIRST-66 |
| Each of `[bridge.claude] credential`, `[bridge.copilot] credential`, `[bridge.copilot] probed`, a `[bridge.limits]` value and a `[bridge.jobs]` value, edited alone, makes a proposal while the ratified value stays served. A ratified copy from before the change leaves both CLIs unserved, and the doctor's first bridge line names `/ratify`. A Copilot probe recorded only live is not trusted. [154/9#31] | FIRST-54 to FIRST-57 |
| `from_flags` writes the same bytes and output as before, plus one closing line that the bridge is served after `/ratify`. [154/9#36] | FIRST-57 |

### Answers to a host

| Check | Proves |
| :-- | :-- |
| With no socket file, the real MCP error result has the exact first line and a second line that parses with every field. `next` names the resolved workspace, or leaves the flag out. [154/9#2] | FIRST-86, FIRST-87 |
| A stale socket gives `daemon_not_running`. Another connect error, or a drop in `hello`, gives `daemon_unreachable`, `sent: no`. A peer that closes after part of the request, after all of it, or never replies gives `daemon_no_answer`, `sent: maybe`. [154/9#3] | FIRST-85 |
| Every command quoted in every `next` parses through the real CLI parser with its flags and values, `--workspace` equals the resolved workspace, and the wording is directed at the operator. [154/9#4] | FIRST-87, FIRST-89 |
| A scan finds no process-start call in `mcp_host.rs`, `mcp_daemon.rs` or `mcp_serve.rs` outside a named allowlist with reasons, and none reachable from a failure path. A counting hook records zero launches in every failure case. [154/9#5] | FIRST-89 |
| Each word starts the first line of the real result. A Council gives `daemon_down` for the first two words, and the whole result holds exactly one JSON object; it gives `sent: maybe` with its own `next` for the third. [154/9#6] | FIRST-86, FIRST-88 |
| A daemon started with `delphi daemon start` from a shell that holds unrelated variables and credentials has none of them. The host wording changes only after this passes. [review:g8-d45] | FIRST-89 |
| A listed read-only method gets "Try once more". Every other method, unknown ones included, gets "Do not send this again". [154/9#7] | FIRST-87 |
| `host.ask_family` and `host.review` return the slow wait. [154/9#8] | FIRST-90 |
| Two failed `hello`s then an answer succeed on the third attempt. Three give `daemon_unreachable` with no request sent. A partial write, and a request read but never answered, each arrive exactly once, with the ask's text and no `os error`. [154/9#9] | FIRST-87, FIRST-91, FIRST-92 |

### Capabilities map

| Check | Proves |
| :-- | :-- |
| On a fake machine (a scripted runner and a temporary home), the parsers read connectors with status, plugin JSON and the model tables, and read "No … configured" as none. [038/9#2, 038/9#3] | FIRST-98 |
| A missing CLI is recorded. A non-zero exit, a timeout, an exit 0 with only stderr, and a config file that exists but cannot be read each give a note; a missing config file gives none. [038/9#4, review:g8-c63] | FIRST-109 |
| Nested skills are found with descriptions, folded ones included. agy servers come from its config file when the list is free text. [038/9#5] | FIRST-98, FIRST-101 |
| `env`, `headers`, `args` and URL queries never reach the snapshot. [038/9#6] | FIRST-106 |
| Projects are scanned, rescanned ones replaced, vanished ones dropped and others kept. [038/9#7] | FIRST-100, FIRST-105 |
| The snapshot round-trips, and a bad file reads as absent. [038/9#8] | FIRST-103, FIRST-105 |
| `--ask` results are kept apart from the verified lists. [038/9#9] | FIRST-102 |
| The background command's program and arguments are right, as is when it starts and when it does not. The real detached start has no automated test: after a real `update` or `setup`, the snapshot's age is recent. [038/9#10, 038/9#12] | FIRST-110 |
| `delphi capabilities --help` works and the command list stays within its width. [038/9#11] | FIRST-96 |
| The lookup and every refusal, an answer to a role other than the orchestrator, the Green tier, no map, yes, not usable, absent, and the unmoved trust ceiling are tested, as is an answer to the orchestrator over a Claude seat's bridge. [038/11#9, review:g8-d15] | FIRST-113 to FIRST-118 |

### Help texts

| Check | Proves |
| :-- | :-- |
| The `connect` synopsis names every host in `host_install::FILE_HOSTS` plus `claude-code` and `copilot`, and the line `delphi connect agy --statusline`. [154/9#37] | FIRST-119 |
| The reference and the man page do not say "opens the console", and name the desktop app and `delphi chat`. `cargo test -p delphi --test docs` passes. [154/9#38] | FIRST-121 |
| The install command in the fallback notice equals the one in `install.sh`'s header, and both name the build-record condition. [154/9#39] | FIRST-120 |
| A test searches the new strings for the excluded words. [154/9#49] | FIRST-122 |
