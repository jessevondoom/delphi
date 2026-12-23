---
id: rewrite-authoring-and-exchange
title: "Making bundles, and outside plugins and skills"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, sharing]
---

# Making bundles, and outside plugins and skills

An **org bundle** is a directory of an organisation's knowledge, skills, agents and guidance that other people can add to Delphi. This chapter covers two things: how a person makes a bundle and gets it to others, and how Delphi exchanges content with tools that are not Delphi, such as Claude Code plugins, standard skills, MCP servers and `AGENTS.md` files.

Four kinds of people use it:

- An **author** or **publisher** writes, checks, packages, signs and publishes a bundle.
- An **adopter** is the operator of an install that adds one.
- An operator with a plugin or skill from another tool brings it into Delphi.
- A user of another agent reads bundle knowledge there, through an export or a small read-only server.

The usual path is: `init` or `import`, write, `validate`, review the redaction report, `package`, `sign`, then share. Every way of sharing ends in the same `add`.

The bundle's layout, manifest, trust levels and adoption rules are in "Org bundles: format, trust and use". Identities, rosters, stewards and freshness are in "Xenia: federation, trust and records". The trust tiers written here as L0 to L4 are defined in "Taint, provenance and launching a turn". Delphi's own host plugin is in "The plugin, the launch path and delphi connect".

## What outside content may do

- **AUTH-1.** Delphi takes a plugin's text and caps its authority. Everything that would run, grant or configure stays with the tool that defined it, or waits for an explicit operator mapping. [025/2.3#14]
- **AUTH-2.** Third-party content falls into four classes. [025/6#2, 025/6#3, 025/6#4, 025/6#5, 025/6#6]

| Class | Examples | How it is loaded | Authority |
| :-- | :-- | :-- | :-- |
| Text to retrieve | `knowledge/**`, a skill's `references/`, `AGENTS.md` | Bounded, marked results and `read_file` slices, at the source's tier | None. The reader's ceiling drops to the content's tier. |
| Text to follow | `SKILL.md`, `agents/*.md`, `behavior/roles/*.md`, goals, perspectives, rules | On add, for the roles named; agents run on a host role | Never widening. `required_permissions` must fit the role, `tools` are intersected, and guidance has no permission keys. |
| Tools to call | MCP servers from `.mcp.json` | Inert until the operator approves the address and the exact tool list, once | The operator's classification. A tainted span is restricted further. |
| Things that run | Hooks, `bin/`, scripts, LSP servers, monitors, workflows, `stdio` servers | Not loaded: ignored, inert or refused | None |

- **AUTH-3.** A declaration never grants. A bundle declares what it touches (`touches.roles`, `touches.connectors`, `touches.network = false`), and `validate` checks that against the tree. A skill declares `required_permissions` in Delphi's vocabulary; an agent declares `tools` in Claude Code's. Each says "I will need X of what the host already has". `validate` or `add` drops or refuses what the host lacks. This is a limit of the schema, not a ratification. [025/6#7]
- **AUTH-4.** A role served by a subscription CLI gets a bundle's skills, agents and guidance through the compiled prompt, like Delphi's own. The CLI's own plugins stay out (`--setting-sources ""`), so a Claude Code user with the same bundle installed as a plugin does not get it twice in a Delphi span. [025/6#8]
- **AUTH-5.** Delphi does not run Claude Code hooks, commands, output styles, LSP servers, monitors, workflows or `bin/` executables. [025/1.1#2]
- **AUTH-6.** Delphi does not convert its role manifests into Claude Code agents, or the reverse. A Claude Code agent runs on a Delphi role; it never becomes one. [025/1.1#3]
- **AUTH-7.** There is no hosted registry, marketplace service or live peer transport. Every transport is files or git, and hosting is git. Nothing is published to a store automatically, because publishing sends content out and keeps the publish gate. [025/1.1#4, 027/1.1#2, 027/1.1#3, 027/1.1#4]

## Writing a bundle

### Starting one

- **AUTH-8.** `delphi bundle init <dir> --org <org> --name <name>` writes a skeleton that validates as it stands: [027/2.1#2, 027/10.2#3]

| File | Content |
| :-- | :-- |
| `bundle.toml` | Filled in, with `review_by` one year out and `compat.delphi` set to this build |
| `README.md` | A skeleton that says what the operator agrees to by adding the bundle |
| `CHANGELOG.md` | Started |
| `knowledge/index.md` | Lists one example document |
| `behavior/goals.md`, `behavior/perspectives.md` | Frontmatter and one commented example each: valid and empty |

- **AUTH-9.** `init` does not write `evals/delphi/kb-eval.json`. Validation needs at least ten questions there, so a file holding only the two required controls would fail the first `validate`. `[sections]` leaves out `evals`, and the printed next steps say to add it. [027/10.2#3]
- **AUTH-10.** `init` refuses a non-empty directory and a bad `--org` or `--name`. In a place inside a registered project of any workspace under `--home` it warns and goes on, because where the bundle lives is the operator's choice (decided, not built: today it refuses). It says nothing about other git working trees, because an organisation's bundle often lives in its own repository. [027/2.1#2, 027/10.2#3, review:g8-d15]
- **AUTH-11.** Most of a good bundle is written by people. An author can run `delphi bundle validate` from the shell while writing, to see caps and warnings; it also runs on save in the console's deck. [027/2.2#2]

### Drafting from what Delphi already knows

- **AUTH-12.** `delphi bundle distill [paths]` asks the `writer` role to propose bundle files from existing knowledge. It is a daemon task on the same path as `delphi run`. The full-screen console also offers `/distill` until it is deleted. Command and console both call the RPC `bundle.distill`, which has console scope only and never runs from a relay. After that the terminal command does the work and the app shows it; `delphi chat` gets only what is needed to answer a card. This is part of the check that must pass before the console is deleted. (the app view is decided, not built) [027/2.3#2, 027/10.2#4, 027/10.2#6, review:g8-d33]
- **AUTH-13.** `distill` only proposes; a person moves files into the bundle. It writes nothing under the bundle's `knowledge/` or `behavior/`, and it never packages or adds. [027/2.3#5]
- **AUTH-14.** The inputs are a fixed allow-list, resolved without a model and enforced by the path guard: `context/**` and `specs/**` (the team's), `missions/*/decisions.md`, and `missions/*/councils/*-verdict.md`. Team rules arrive this way, as `context/team-heuristics.md`. A path named inside a source is text and is never resolved. [027/2.3#3, 027/10.2#4, review:g8-f62]
- **AUTH-15.** Endorsed (L2) Xenia records and the bundle's previous version are also allowed inputs. Both are `(approved, not built)`: the records waited for the store, and reading the previous version would make the daemon read an arbitrary directory. An author can copy the previous version's files into `team/context`. [027/2.3#3, 027/10.2#6]
- **AUTH-16.** `distill` never reads operator scope, `memory/agents/**`, `events.jsonl`, raw transcripts, connector payloads or worktrees. A workspace with `[workspace] isolated = true` is refused outright. [027/2.3#3, 027/10.2#4, 027/6#3]
- **AUTH-17.** The writer's span is narrowed before its first turn. It has one tool, `write_file`; it may write only under `missions/<id>/distill/<date>-<task>/**`; it has no `execute` and no worktree. It takes no subscription-CLI route, because that CLI has tools the guard does not govern. With only such endpoints configured, the span escalates instead of running. [027/10.2#4]
- **AUTH-18.** Each source is masked before the model reads it: secrets, paths, e-mail addresses, and the workspace's identifiers and handles. When the span ends, the drafts are scanned again. The task's closing note carries the findings and every refused input with its reason. [027/10.2#4]
- **AUTH-19.** Drafts are staged in the mission, at `<ws>/local/missions/<id>/distill/<date>-<task>/knowledge/`, never in the bundle. A directory inside the bundle would be hashed and packaged, and an unreviewed draft must never ship. `validate` fails on any `.distill` path inside a bundle. [027/10.2#5]
- **AUTH-20.** Each draft has a `summary`, `pointers` to its sources, and provenance stamped by the daemon (author `writer`, `internal_generated`). The span starts at L3 and falls with its sources' tiers. `validate` refuses a file stamped L0 for `behavior/`. [027/2.3#4, 027/10.2#4]
- **AUTH-21.** `distill` never invents goals or perspectives. It may quote one that a ratified document states, with the pointer. [027/2.3#7]
- **AUTH-22.** Before proposing a file, `distill` shows the nearest existing files in the bundle, and each draft carries a diff against any file it would replace. `(approved, not built)` [027/2.3#4, 027/2.3#6, 027/10.2#6]
- **AUTH-23.** The writer is not in the default `[agents] enabled` list, so `distill` tells the operator to enable it. [027/10.2#11]

The masks match patterns. A secret in an unknown shape reaches the model, and the closing scan and `validate` miss it too. A person's name that is not a configured handle is not found. The operator's other roles can read the staged drafts through the normal `missions/**` scope. A draft's quality and faithfulness are the model's, which is why a person reads each file. [027/10.2#12]

### Adding library sources

- **AUTH-24.** `delphi bundle sources add <dir> <source-id>…` copies sources from the library with their licence record, internal by default, and writes `meta.json` from the library record. It refuses only a source flagged `private`. An author can also write `sources/<id>/{source.md, meta.json}` by hand. [027/2.3a#2, review:g8-f58]
- **AUTH-25.** `validate --report` lists each source with its licence class, size and warnings, and never prints source text. For a `public` bundle it also lists each `source-licence` warning. `package` prints these warnings and finishes; `publish`, an upload or a mirror shows them inside its one approval, not as a separate question. (decided, not built: today `package` also asks) [027/2.3a#2, review:g8-d37]

### Checking and redacting

- **AUTH-26.** `delphi bundle validate <dir>` runs the bundle checks. With `--report <file>` it also writes the **redaction report**: every hit of the privacy scan, with `file:line`, class and a masked description (a character count, a domain or a path prefix). Handles and identifiers are shown, because they are not secrets. The action and reason columns are blank for the author, and an approval block is there for a person. Warnings are marked in the class cell. [027/2.4#2, 027/10.2#7]
- **AUTH-27.** The report path must be outside the bundle; `--report` refuses a path inside it, including one reached through a symlinked parent. A report inside the bundle would be packaged with it. [027/10.2#5]
- **AUTH-28.** The report, the scan that `validate` fails on, and the mask that `distill` uses all come from the same function, `scan::scan_text`, so they cannot disagree. [027/10.2#7]
- **AUTH-29.** The scan covers path and secret classes, local user paths, and e-mail addresses other than `publisher.contact`. It warns, and does not fail, on: [027/6#4, 027/10.2#7, 027/10.2#8, 027/10.2#9]
  - the workspace's `[privacy] identifiers`;
  - names in the workspace's `[privacy] handles` and in the Xenia store's member list, because a decision record may properly name its author. Both sources are kept, so that people outside the list are covered (reading the member list is decided, not built) [review:g8-c57]. The operator's profile is prose and is not scanned for names;
  - `transcript` text, which names a mission's event log or record, such as `events.jsonl`, `local/missions/`, a workspace's `local/`, or a logged `"type":"task.…"` event.
- **AUTH-30.** `--workspace <name>`, or `DELPHI_WORKSPACE`, loads that workspace's identifiers and handles into the scan. `package` and `sign` also print every warning, with a pointer to `--report`. [027/10.2#7, 027/10.2#9]
- **AUTH-31.** The authoring skill asks the author to account for every hit in the report, and asks a person to approve it before `package`. `(prompt-only)`: no command enforces this step. The enforced approval is the one at `publish` (AUTH-100), because publishing is where content leaves. [027/2.4#2, 027/2.3#5, 027/6#5, 027/10.2#9, review:g8-c54]
- **AUTH-32.** A knowledge file taken from a mission carries a pointer to the mission file at its commit. It never carries the mission's text beyond the summary. [027/6#7, 027/6#6]
- **AUTH-33.** Operator scope never enters a bundle, and an isolated workspace cannot publish. [027/6#3]
- **AUTH-34.** A published secret must be rotated. A tombstone hides it; it does not recall it. [027/6#8]

### The authoring skill

- **AUTH-35.** The skill `skills/org-bundle-authoring`, with `templates/redaction-report.md`, is authorised for the `writer` role. It walks an agent through these steps: open or scaffold; `distill` from allowed sources; write what only a person knows (README, changelog, guidance, policy); keep instructions out of knowledge; run `validate --report` and work every finding; write evals; optionally ship vectors; stop for the person's approval of the report; then `package`. The person runs `sign`. [027/2.6#2, 027/10.2#11]
- **AUTH-36.** Its safety rules are: never include credentials, personal data beyond a work handle, customer data, transcripts or local paths; never write into a project repository; never package, sign or publish without the approved report; carry the lowest tier forward. `(prompt-only)` [027/2.6#2]
- **AUTH-37.** In Claude Code the same skill works without the `delphi` commands. The agent gathers, distils and reports by hand, and asks the person to run `validate`, `package` and `sign`. [027/2.6#2]
- **AUTH-38.** The skill also has steps for `package --vectors`, pointer sources with `access`, `touches.connectors`, and `[extends.<role>]` once that is built, so that a bundle built interactively is complete. `(approved, not built)` [027/12#28, 027/12#29, 027/12#30, 027/12#31, 027/12#32, 027/12#33]

## Packaging and signing

- **AUTH-39.** `delphi bundle package <dir>` writes `.delphi-bundle/files.json`, records the retrieval numbers (AUTH-117), builds vectors when given `--vectors`, and writes the archive. [027/2.5#2]
- **AUTH-40.** Local `package` needs no approval, because nothing leaves the machine. AUTH-25 says where licence warnings are printed and where they are approved. [027/6#7, 027/10.2#9, review:g8-d37]
- **AUTH-41.** The archive is `<name>-<version>.xbundle`: a POSIX ustar tar of the bundle tree, including `.delphi-bundle/*`, `.claude-plugin/plugin.json` and `vectors/`. Entries are sorted bytewise, regular files only, mode `0644`, with `mtime` fixed to the write time of `files.json`, no uid or gid names and no extended headers. Two archives of the same tree are identical byte for byte. [027/3#1, 027/3#2]
- **AUTH-42.** The archive is uncompressed. The text is small, vectors do not compress, and a decompressor would hide the size check: zip bombs are a documented threat. [027/3#2]
- **AUTH-43.** A bundle's identity is the bundle hash inside the archive, not the archive's own hash. [027/3#4]
- **AUTH-44.** `delphi bundle sign <dir>` writes `sig.json` with this install's Xenia identity, after showing the file list and hashes. It needs one approval that covers those exact bytes: a typed challenge at a terminal, or an approval in the paired app (decided, not built). There is no `--yes`. `publisher.did` must equal the key's DID. `publish` can sign in its own step instead (AUTH-101). [027/2.5#2, review:g8-d06]
- **AUTH-45.** `validate --against <previous>` names the smallest honest version bump. `sign` and `publish` refuse a lower one. [027/2.5#2]
- **AUTH-46.** Run `package --vectors` before `sign`. It changes `bundle.toml` and the tree, which invalidates an earlier signature. [027/10.2#10]

## Shipping vectors

A **vector** is the number form of a piece of text that lets search match by meaning. The pieces are **chunks**, and the model that makes the vectors is the **embedder**. A publisher may ship a **vector cache** so that adopters do not have to compute it: a corpus of 50,000 chunks is roughly 4 hours of laptop CPU, against about 150 MB shipped and under a minute to check. It pays from a few thousand chunks up when the embedder matches; below that, local embedding takes minutes. [027/5.6#2]

### Making a cache

- **AUTH-47.** `package --vectors` embeds the bundle's `knowledge/` with the publisher's installed embedder, in batches of 16 chunks. It writes `vectors/<model>-<dim>-<format>-<chunker>.dlphvec`, merges its entry into `vectors/index.json`, and sets `vectors = true` under `[sections]`. It covers knowledge files only; a skill's reference notes are processed on each machine (AUTH-165). The command is built; only its test with the real model is left. [027/5.1#2, 027/10.2#10, 027/12#6, 027/12#7, review:g8-f59, review:g8-d41]
- **AUTH-48.** It uses the same chunking and key functions as the adopter's check, so the keys are equal by construction. A cache for the same model is replaced; caches for other models are kept. If the text has changed, a kept cache is stale and validation fails the package with the count. [027/10.2#10]
- **AUTH-49.** It refuses, with a message, when no embedder is installed, when the model fails (and says how far it got), above 100,000 chunks or 256 MiB, or when `knowledge/` is empty. [027/10.2#10]
- **AUTH-50.** It warns when the model is not `bge-base-en-v1.5`, because few adopters will match. Shipping is recommended when the publisher uses that default model. [027/5.1#2, 027/10.2#10]
- **AUTH-51.** Vectors are written and read as `f32`. The smaller `i8` form is deferred: an `i8` cache is ignored with a note. Once the reader supports it, `i8` is recommended above 5,000 chunks, with a proposed spot-check floor of 0.97. [027/5.1#2, 027/5.3#3, 027/10.1#7, 027/12#7]

### Accepting a cache

- **AUTH-52.** The adopter's key match and spot check are the trust boundary, so a publisher's cache never needs to be trusted. [027/12#7]
- **AUTH-53.** At `add`, a cache is used only if `model_id`, `dim`, `embedding_format` and `chunker_version` all equal the install's own, compared as strings. A cache that differs in any part is ignored whole. When none matches, `add` prints `vectors: no matching cache for <model id>; embedding locally`. `--no-vectors` ignores all shipped caches. [027/5.2#2, 027/10.1#4]
- **AUTH-54.** The install chunks the bundle's own text and computes each key itself, so a shipped vector is reachable only through a key that the text produces. The key includes the logical path `bundles/<org>/<name>/knowledge/…`, so a cache works only for the org and name it was built for. Entries whose key matches no chunk, or whose window count differs, are noted and ignored. [027/5.3#2, 027/10.1#3, 027/10.1#5]
- **AUTH-55.** Any unreachable entry is a warning at `validate`. More than 1% unreachable fails it, because the cache was then built from other text. [027/5.3#2, 027/10.1#3]
- **AUTH-56.** A sample of chunks is embedded again locally and compared: 2% of the reachable chunks, at least 20 and at most 500, chosen by sorting `blake3(bundle hash || key)` so that it can be reproduced. Every window of each sampled chunk must reach a cosine similarity of 0.98 or more. That value is provisional until one run with the real model is recorded. A failed match only causes a local rebuild. [027/5.3#3, 027/10.1#5, review:g8-c56]
- **AUTH-57.** Any failure discards the whole cache, logs `bundle.vectors_rejected` with the failing keys, and falls back to local embedding. A rejected cache is never tried again for that bundle hash. A check that could not run, because the model errored, is neither a pass nor a rejection: the cache is not used, and the check is tried again at the next `add`. [027/5.3#3, 027/10.1#5]
- **AUTH-58.** The verdict is written to `$DELPHI_HOME/bundles/<org>/<name>/<hash>.vectors.json`, beside the bundle's tree, so nothing a bundle ships can name it. It is either `verified` with the numbers or `rejected` with the failing keys. A verified cache is not sampled again when the index is rebuilt. [027/5.5#2, 027/10.1#5]
- **AUTH-59.** With no embedder installed, nothing can be compared or sampled. `add` says the caches are unverified and unused, and the bundle is searched by its words until a model is installed. [027/10.1#6]
- **AUTH-60.** A cache over 256 MiB or 100,000 chunks is ignored with a note. A bundle over that size is indexed by words at once and embedded locally in the background. [027/5.4#6, 027/10.1#7]
- **AUTH-61.** Vectors affect ranking only. They carry no text, never change a tier and never bypass the visibility filter, and the reranker still reads the actual text. A poisoned vector outside the sample can at worst move a chunk up or down a list. [027/5.3#4, 027/10.1#13]

### Loading and progress

- **AUTH-62.** Search by words works as soon as `add` returns. Accepted vectors are applied without a model call. The remaining chunks are embedded in the background by a detached `delphi kb index` process, because a thread of the short `add` would die with it. [027/5.4#2, 027/5.4#3, 027/10.1#9]
- **AUTH-63.** A result from a bundle whose vectors are incomplete carries `(lexical only: vectors N% ready)`. The note is per bundle and goes when that bundle is complete. [027/5.4#3, 027/10.1#10]
- **AUTH-64.** `delphi bundle list` shows readiness, such as `vectors 100% (shipped, verified)`, `100% (local)` or `42%`. `kb stats`, `delphi doctor` and `/org` read the same source, and `doctor` warns about a discarded cache. [027/10.1#10]
- **AUTH-65.** An update embeds only chunks whose text changed. A chunk without a vector is simply the next one, so a restart resumes with no separate job state. Two passes at once are safe but waste work, because no lock spans processes yet. [027/5.4#4, 027/5.4#5, 027/10.1#8, 027/10.1#9]
- **AUTH-66.** `bundle.vectors_progress` and `bundle.vectors_rejected` are written to a mission's log when a task starts: progress when its numbers differ from the last, a rejection once per cache. A long embedding therefore shows as counts at each task, not as a stream. [027/10.1#11]
- **AUTH-67.** Shipped caches stay in the bundle's cache directory; applied vectors live in `state.db`. `remove` drops the rows, and `gc` removes the directory with its verdict file. `state.db` can be rebuilt: deleting it and adding again gives the same vectors. [027/5.5#2, 027/10.1#5]

## Pointers and connectors a bundle needs

A **pointer source** is a bundle source with `capture_level: "pointer"`: it names a document and holds none of its text. The rules in this section are `(approved, not built)`.

- **AUTH-68.** When `search_kb` or `kb_retrieve` matches a pointer source's title, summary or keywords, the result lists it as a **locator**, never as content. A locator has the title; the `canonical_url`; the licence and rights holder; the connector or host it needs; and the line "not read by Delphi". [027/12#8, 027/12#9, 027/12#10, 027/12#11, 027/12#12, 027/12#13, 027/12#14, 027/12#15]
- **AUTH-69.** The connector or host comes from the optional `access` key in the source's `meta.json`, else from the URL's host. `access` is one connector name or `"web"`. The name is free: there is no fixed list of service names. It is a declaration, never a grant. [027/12#14, 027/12#21, 027/12.1#4, review:g8-d43]
- **AUTH-70.** A locator is inert, untrusted data. It is fenced as bundle content with the bundle's provenance, and it keeps that provenance in a brief, a copy or a result. It is never phrased as an instruction, and Delphi never tells an agent to fetch it. [027/12#15, 027/12#16]
- **AUTH-71.** Delphi never fetches the URL, and the locator carries no text from it. Delphi points; the host reads, with the operator's own access. Delphi must not fetch pointers through a connector of its own: that would give it access the operator's host already has, for no gain. [027/12#20, 027/12.2#7, 027/12.2#10]
- **AUTH-72.** The operator's own task decides whether to fetch, not the locator. A host agent may open the URL when the task needs that document. The fetch goes through the host's permissions and the close-sources path, which labels what it reads. Delphi adds no credential or destination check beyond the host's, because being stricter than the host would only push the operator around it. [027/12#17]
- **AUTH-73.** That parity covers only the host's own, independent action. A fetch through a Delphi tool, bridge, connector or credential meets Delphi's own gates unchanged. A fetch Delphi denies is never tried again through another Delphi path. [027/12#19]
- **AUTH-74.** `access` and a "present" connector never authorise a fetch and never select credentials. They are shown to the operator and nothing else. [027/12#18]
- **AUTH-75.** A locator is shown at the bundle's own label and visibility. What an agent sees is static bundle metadata only: the same pointer gives the same result and the same counts whether or not the connector is installed. [027/12#20, 027/12#27]
- **AUTH-76.** `delphi doctor` and `delphi bundle list` compare each bundle's `touches.connectors`, and every pointer source's `access`, with this install's connectors. A connector with exactly that name is reported as present. Anything else is reported as unknown, never as missing, with the names of the services the operator does have, because an installed service can have any name and the operator can judge. It is also unknown when the install cannot inspect the host. `bundle add --dry-run` prints the same list before anything is written. [027/12#22, 027/12#23, 027/12#24, 027/12#25, review:g8-d43]
- **AUTH-77.** These reports are for the operator only. They go to the operator's terminal or app. Delphi does not put them into agent results: not into a context, a search result or a count. This is no promise that an agent can never see them, because an agent with a shell can run the same commands. [027/12#23, review:g8-c55]
- **AUTH-78.** A connector that is not found refuses nothing. The bundle still installs. [027/12#26]

## Getting a bundle to other people

| Transport | Command that adds | What it gives |
| :-- | :-- | :-- |
| Directory | `delphi bundle add <dir>` | No network; unsigned allowed |
| Archive | `delphi bundle add <file.xbundle>` | One file, a signature if there is one, and use without a network |
| Marketplace | `delphi bundle add --from-marketplace <repo> <name>` | A pinned git tree found through a `marketplace.json` |
| Xenia store | `delphi bundle add <record id> --from-xenia <org>/<store>` | A signed record, standing in the organisation, and updates |

- **AUTH-79.** Every transport ends by handing a validated directory to the same `add` code. [027/4.1#2, 027/8#7]
- **AUTH-80.** The order of preference in building was directory, then archive, then store: the directory needs nothing, the archive adds provenance and offline use, and the store adds organisational standing. [027/4.7#2]
- **AUTH-81.** Two more transports are not scheduled. A static HTTP mirror would be an `index.json` listing `{name, version, bundle_hash, sha256 of the .xbundle, url}`, read as a locator that confers no trust. Peer sync would carry the `bundle` record and the archive bytes, checked as for the store and archive, with no protocol of its own. [027/4.4#2, 027/4.6#2]

### Archive

- **AUTH-82.** An archive's caps are checked while it is read, and a violating entry aborts extraction. It is extracted to `$DELPHI_HOME/bundles/.incoming/<random>/`, validated in full, then moved into the cache under its hash. The incoming directory is removed on any failure. [027/3#3]
- **AUTH-83.** For an isolated machine, run `package` on a connected one, carry the file, and run `add <file>` with no network. The provenance level is `signed`, `known-publisher` or `unsigned`. Endorsement does not travel in an archive. Shipped vectors make it searchable by meaning at once if the embedder matches. [027/3#5]

### Marketplace

- **AUTH-84.** `delphi bundle export <name>... --marketplace <dir> --repo <owner/repo|https url> --sha <commit> [--ref] [--owner] [--marketplace-name] [--subdir]` writes `.claude-plugin/marketplace.json`, with one entry per bundle: its source, `version`, `description`, `category: "org-bundle"`, `tags` and `metadata.delphi.bundle_hash`. With `--subdir`, each source is `git-subdir` at `<subdir>/<name>`. [025/7.3#2, 025/10.1#8]
- **AUTH-85.** Every entry Delphi writes has a full commit `sha`, so that Claude Code and Delphi land on the same bytes. A branch name or an abbreviation is refused at write time. [025/2.4#2, 025/10.1#8]
- **AUTH-86.** The reader accepts only `github`, `url` and `git-subdir` sources, over https, with a full lowercase `sha` of 40 or 64 digits. It refuses, with the reason, `ref` alone, a branch or tag in `sha`, `npm`, `archive`, `command`, a string path, `ssh` or `file` URLs, and `..` in a path. One bad entry's reason is carried without failing the others. [025/10.1#8]
- **AUTH-87.** `<repo>` is a local directory, an `https://` URL, or `owner/repo` on GitHub, where only `.claude-plugin/` at the head of the default branch is read. The entry is found by exact name, and its pinned `sha` is fetched into `$DELPHI_HOME/bundles/.incoming/<id>/`. When the entry has a `delphi.bundle_hash`, it must equal the hash of the fetched tree. [025/10.1#9]
- **AUTH-88.** The lock records `kind = "marketplace"` and `<repo>#<name>@<sha>`. `update` does not update a bundle from a marketplace. It prints the exact `delphi bundle add --from-marketplace …` command that adds the new version, so new outside content still comes in only by the operator's act. (printing the command is decided, not built) [025/10.1#9, review:g8-d42]
- **AUTH-89.** A marketplace is a locator, never a source of trust. The `sha` is its only integrity; the bundle hash and a signature are the second line. A compromised hosting account that moves history is outside what this checks. [025/7.3#2, 025/10.1#12]

### How a tree is fetched

- **AUTH-90.** Everything fetched is treated as hostile, and nothing is ever checked out, so no filter, smudge, hook or submodule code can run. Git runs with a cleared environment, an empty `HOME`, no system or global configuration, no prompt, no credential helper, hooks and fsmonitor off, LFS filters emptied, redirects off, object checks on, only `https` allowed, and a limit of 300 seconds. [025/7.3#2, 025/10.1#9, 025/10.1#11]
- **AUTH-91.** The fetch happens in a bare scratch repository outside the staging tree. The fetched id must equal the pinned one. Delphi then lists the tree and writes each file itself with `create_new` and mode 0644. The scratch repository is removed on every path. [025/10.1#9]
- **AUTH-92.** A symbolic link, a gitlink, or a path with a `.`, `..`, empty or `.git` part is refused. The caps are 2,064 files, 256 MiB per file, 1 GiB + 64 MiB in all, and 64 MiB for the scratch repository. A fetch past the scratch cap is killed. So a bundle whose compressed objects need more than 64 MiB cannot be fetched this way, although one vector file may be 256 MiB. A bundle meant for a marketplace leaves large vectors out, and the adopter's install builds them locally. [025/10.1#9, 025/10.1#11, review:g8-d42]

### The Xenia store

- **AUTH-93.** A store carries a bundle as a record of kind `bundle`, at `records/bundle/<id>.md`. A single skill is a bundle with one `skills/` entry. The record has `bundle_name`, `bundle_version`, `bundle_hash`, `tree`, `touches` and `compat`, as shown here. Limits are 48 characters for the name, 32 for the version and 16 entries in each `touches` list. [027/4.3#2, 027/10.4#3]

```yaml
kind: bundle
bundle_name: acme-platform
bundle_version: "1.4.0"
bundle_hash: "blake3:…"
tree:
  scheme: git
  locator: "https://git.acme.example/platform/bundle.git#."
  pin: { kind: git-tree, value: "<tree sha>" }
touches: { roles: [strategist, architect, builder, red-team], connectors: [slack] }
compat: { delphi: ">=0.3.0", bundle_schema: 1 }
```

- **AUTH-94.** `tree` is one git pointer over `https`, pinned by `git-tree` or `git-commit` with a full object id; `#.` means the repository root. `touches.roles` are canonical role ids, `compat.bundle_schema` must be 1, and `review_by` is optional. No trust key is accepted anywhere in the record. An archive pointer is not built: the fetch is git, and an archive already travels as an `.xbundle`. [027/10.4#3]
- **AUTH-95.** The record's `redaction.content_hash` covers `tree`, because a locator is text that a scan reads. Changing the locator or the pin after the scan breaks the hash. The region is added only when non-empty, so older record kinds keep their hashes. [027/10.4#4]
- **AUTH-96.** Endorsement is provenance, not a gate. A bundle's level is `endorsed` when a steward's current endorsement binds the exact revision's bytes, else `member-signed`; a withdrawn one is `hidden`. Its knowledge is indexed at L2 either way. [027/4.3#4, 027/10.4#5]
- **AUTH-97.** Steward areas cover the bundle's `tags`. A publisher cannot endorse their own bundle, including through another of their DIDs or a rotated key. An endorsement does not carry to a new revision. [027/10.4#5]

**Publishing**

- **AUTH-98.** `delphi bundle publish <dir> --to <org>/<store> --url <https git url> --pin <git-tree|git-commit>:<sha> [--subdir D] [--id <record>] [--tags a,b]` builds the record from the signed bundle's own manifest. `delphi xenia publish --bundle <dir> --store <org>/<store> ...` does the same. The bundle must validate, belong to the store's org, and be signed by this install's key, either before or by `publish` in the same step (AUTH-101). [027/10.4#7, review:g8-d06]
- **AUTH-99.** By default the pointed-at tree is fetched and must hash to the same bundle, so that a wrong URL or pin is caught before anything is signed. `--no-verify-tree` skips this. [027/10.4#7]
- **AUTH-100.** Publishing is outbound, so it is Red. Delphi scans the content (a secret in any field blocks it and is never echoed), shows the exact bytes with the file list, hashes and scan report, and asks for one decision. Then it signs and sends exactly those bytes. No model turn follows the preview, and a byte changed after it aborts the publish. [027/6#2, 027/6#7, 027/8#8, 027/10.4#7]
- **AUTH-101.** One approval covers the act. It is a code typed at a terminal, or a card answered there or in the paired app. It covers the exact bytes, shows any licence warnings, and signs an unsigned bundle in the same step. No flag answers for the operator. The operator's words in a host session do not count, because an agent there could report them. For an agent with only Delphi's tools this is a broker boundary. For a process with the operator's own reach it only confirms intent; the signing key is a file. (the app answer and signing the bundle in this step are decided, not built; the build must also settle how the new signature reaches the pinned tree, which AUTH-104 checks) [027/10.4#7, review:g8-d06, review:g8-d37]
- **AUTH-102.** A new record for a name the store already has is refused; publish a new revision with `--id`. Names are not owned, so two records would be ambiguous. A new revision keeps its name and its version goes forward: a lower version, or the same version with another hash, is refused. [027/10.4#7]

**Adding and updating**

- **AUTH-103.** `add --from-xenia` syncs and verifies the store, then fetches the tree by the path in AUTH-90 to AUTH-92. Git cannot ask a server for a tree, so for a `git-tree` pin Delphi fetches the remote's head and requires the tree there to be exactly the pinned id. The bundle command is the only one that adds; `delphi xenia add` is not built. [027/4.3#5, 027/10.4#8, 027/10.4#12]
- **AUTH-104.** The staged tree is refused unless all of this holds: [027/4.3#3, 027/4.3#5, 027/10.4#8]
  - it hashes to the record's `bundle_hash`; a changed byte is reported as not the published tree;
  - its org is the store's org, because a store's bundles live in its own namespace;
  - its name, version, `touches` and `compat` equal the record's, so a record that under-declares is refused;
  - it is signed by the record's signer or a key in that signer's successor chain, in either direction;
  - the record is not withdrawn.
- **AUTH-105.** The lock records `source = { kind = "xenia", path = "xenia:<org>/<store>/<record id>@<rev>" }`, and `provenance` is the store's level. The store's URL comes from the pins the operator verified at join, never from a record or a lock. [027/10.4#6, 027/10.4#8]
- **AUTH-106.** An update is a new `rev` of the same record. `delphi bundle update` applies the current one under the continuity rule, and a rotated publisher key continues the pinned one through the roster. It goes forward only. A lower `rev` is reported as a replay and a lower version as a downgrade, and both are refused; `rollback` is the operator's way back. Nothing is applied from a host that rewinds its history. [027/4.3#6, 027/10.4#9, 027/10.4#10]
- **AUTH-107.** `delphi bundle store <org>/<store>` lists the store's bundles with their level and state, and warns when two visible records name one bundle. `delphi xenia sync` lists newer revisions and keeps the lock's levels true, so an endorsement that went stale drops to `member-signed` with the hash unchanged. Neither applies an update unless asked. [027/10.4#10]
- **AUTH-108.** `bundle store --auto-update` and `delphi xenia sync --auto-update-bundles` apply an update by themselves only when it is safe: the same publisher, a level not lower than the installed one, and a record still offered. A revision waiting for endorsement is reported, not applied. The `sync` switch without a workspace is a usage error. [027/10.4#10]
- **AUTH-109.** A sync stops on tampering and carries on offline only when the host cannot be reached. "Update available" in `/org` and `doctor` reads the last verified state on disk, so it appears once a sync has brought the revision in. [027/10.4#6, 027/10.4#11]

## Evaluating a bundle

A bundle is judged at three levels: whether its text can be found, whether it improves work, and how often it is used. Only the first has frozen thresholds, and none of them blocks an `add`. "People keep using it" was not enough on its own, because it cannot tell a bundle that helps from one that is only present. [027/1.2#2, 027/7.1#2, 027/7.3#7]

### Can the text be found?

- **AUTH-110.** `delphi kb eval --bundle <dir>` runs the bundle's `evals/delphi/kb-eval.json` against an index holding only that bundle's knowledge. It prints recall, MRR, the share of off-topic controls answered, and one verdict line. It needs no workspace. `--lexical` skips the models. Naming an already-added bundle is not built. [027/7.1#2, 027/10.3#3]
- **AUTH-111.** The frozen thresholds, whose boundary values pass, are: [027/7.1#2, 027/10.3#3]

| Measure | Threshold |
| :-- | :-- |
| Recall at 10 | At least 0.80 |
| MRR | At least 0.50 |
| Controls answered | 0 |

- **AUTH-112.** They are defined for the shipped models on the publisher's machine. The verdict uses the strongest ranking that ran (by words, hybrid, or with the reranker) and names it. With no embedder, the numbers are for words alone, and `package` says so. The example bundle's thresholds are provisional until one run with the real model is recorded. [027/7.1#2, 027/10.3#3, 027/10.3#4, review:g8-c56]
- **AUTH-113.** The verdict is advisory: the exit code is 0 whatever the numbers, and 2 for a bad question file. [027/10.3#3]
- **AUTH-114.** `package` never blocks on these numbers. Adding is open to anyone, so a block on the publisher's side would only be routed around. [027/7.1#2]
- **AUTH-115.** The numbers measure whether the publisher's own questions find their answers. They do not measure usefulness. [027/7.1#2]
- **AUTH-116.** Controls answered are not tuned away. A search by words returns something for any shared word, so a bundle can fall below the gate on controls alone; that is the gate working. [027/10.3#10]
- **AUTH-117.** `package` runs the evaluation before it archives, prints the verdict and writes `.delphi-bundle/eval.json`. It skips this with `--no-eval` or when there is no question file. The record is in neither `files.json` nor the bundle hash, so it invalidates no signature. The add summary prints one line from it, labelled **publisher-reported**, because nothing verifies it. [027/10.3#4]

### Does it improve the work?

- **AUTH-118.** The bench compares arm **A3b** (Delphi with the bundle) with **A3** (without it) on task set **T8**, the organisation's tasks in `evals/delphi/tasks/*.md`, each with a hidden rubric. [027/7.2#2]
- **AUTH-119.** A **pilot** comes first, on at least 8 tasks that will not be in the confirmatory set, 2 runs each on both arms. It estimates variance, tunes the rubric and grader prompt, and checks the runner. Its effect sizes are not reported as results and set no threshold by themselves. [027/7.2#3]
- **AUTH-120.** A **pre-registration file** is committed before any confirmatory run, at `missions/<mission>/bench/prereg-<bundle>-<date>.md`. `validate` checks its nine headings when the file is in a bundle's `evals/delphi/prereg/`: [027/7.2#4, 027/10.3#8]

| Heading | Holds |
| :-- | :-- |
| `Hypotheses` | The hypotheses, with ids |
| `Arms` | Exact configurations |
| `Task set` | The task list and the blake3 of the tasks directory |
| `Rubric` | The blake3 of the rubric file and grader prompt |
| `Sample size and runs` | Tasks, and runs per task, from the pilot's variance |
| `Thresholds` | The pass-rate difference and cost ratio that count as success, chosen from the pilot |
| `Analysis plan` | Paired comparison, McNemar for pass or fail, a bootstrap interval for cost, blind graders from a family not in the arm |
| `Exclusions and stopping` | What removes a run, and when the study stops |
| `Deviations` | Empty at registration |

- **AUTH-121.** The file's path and hash are recorded in a dated line in the study's own mission folder, not in a spec, because the plan file already lives there and specs hold no dated records; that is the pin. [review:g8-c58] The pin is the blake3 of the file without the body of `## Deviations`, so adding a deviation does not move it and every other byte does. No pin has been recorded yet. [027/7.2#4, 027/10.3#8, 027/9#2]
- **AUTH-122.** `delphi bundle prereg check <file>` prints the pin, or exits 1 and lists the missing headings. `delphi bundle prereg digest <file|dir>` prints a blake3; for a directory it covers its sorted `path digest` rows, and a symlink is an error. [027/10.3#8]
- **AUTH-123.** The confirmatory run goes exactly as registered, with no edits after results are seen. Deviations are added under `## Deviations`, and the report carries them. Results are reported against the registered thresholds, with the pilot shown separately. [027/7.2#5]
- **AUTH-124.** What the result means is written before the run too. If A3b does not clear the threshold, the honest conclusion is that the knowledge is not reaching the work. [027/7.2#6]
- **AUTH-125.** Comparisons are paired, with 3 runs, blind graders from a different model family for free-text items, and event logs kept. [027/7.2#7]
- **AUTH-126.** The runner gives an A3b run a copy of the bundle with `evals/` and the signature removed, so the hidden rubric cannot be read through `@bundle/`. Only the rubric's hash reaches the result rows. [027/10.3#9]
- **AUTH-127.** `--pilot` runs only tasks marked `set: pilot`, refuses fewer than 8, forces 2 runs, needs `pilot` in the output file name, and refuses an unpaired A3b or any overlap with the confirmatory set by id or prompt. [027/10.3#9]
- **AUTH-128.** A confirmatory run is refused without `--prereg`, `--prereg-pin` and `--rubric`, or when the headings, the pin, or the task or rubric digests do not match. [027/10.3#9]
- **AUTH-129.** Result rows carry `stage`, `task_set`, `bundle`, `bundle_hash`, `bundle_cited`, `rubric_sha256` and `graded`, and for a confirmatory run `prereg` and `prereg_pin`. [027/10.3#9]
- **AUTH-130.** The grader, the McNemar test and the bootstrap interval are `(approved, not built)`; `graded` is always `null`. They belong with the first real study design. No live run has been made. [027/10.3#10]

### How often is it used?

- **AUTH-131.** Use is read from events, never from a model's claim. It is descriptive and gates nothing. [027/7.3#1, 027/7.3#2, 027/7.3#7, 027/8#11]
- **AUTH-132.** `bundle.cited` is written when a task's output is accepted (an `approval.resolved` with `approved`, or a `merge.approved`) and a file of the bundle was in its context. A file counts as in context when a successful `read_file`, `read_doc` or `search` returned its `@bundle/` path; a listing or a failed read does not count. Each file is named at most once per task. The event holds `{org, name, files, accepted_by}` and never text. [027/7.3#3, 027/10.3#5]
- **AUTH-133.** Tool use in subscription-CLI spans is not counted yet, because it is recorded as `harness.tool`. [027/10.3#5]
- **AUTH-134.** `delphi bundle report <name>` prints counts only, never span text: accepted tasks, tasks with the bundle in context, cited and never-cited files, alignment findings by goal and level, context builds and trims, vectors and rejected caches, staleness, and the publisher's recorded evaluation. Alignment findings cover the whole workspace, not one bundle. [027/7.3#4, 027/7.3#5, 027/7.3#7, 027/10.3#6, 027/10.3#7]
- **AUTH-135.** A file never cited in 50 accepted tasks is named as a candidate to shorten or drop. Before 50, the report says how few there are. The report says that these are correlational signals. [027/7.3#7, 027/10.3#7]
- **AUTH-136.** Open disputes, endorsement counts, superseded decisions still cited, endorsement latency and the endorsed share are to be added to the report later. `(approved, not built)` [027/7.3#5, 027/7.3#6, 027/10.3#7, review:g8-c57]
- **AUTH-137.** Delphi does not measure whether a team "feels aligned", or a model's own claim that it used the organisation's context. [027/7.4#2]

## Claude Code plugins

- **AUTH-138.** Every bundle is a valid Claude Code plugin root. Skills are at `skills/<name>/SKILL.md`, agents at `agents/<name>.md`, and the manifest at `.claude-plugin/plugin.json`. What Delphi adds (`bundle.toml`, `knowledge/`, `behavior/`, `evals/delphi/`, `vectors/`, `.delphi-bundle/`) is content a plugin loader does not read. In reverse, any Claude Code plugin becomes a bundle once `delphi bundle import` writes a `bundle.toml` for it. [025/1#3, 025/2.1#2]

### What each part becomes

- **AUTH-139.** Delphi treats a plugin's parts as follows. `validate` notes everything it ignores. [025/2.2#12, 025/2.3#2, 025/2.3#3, 025/2.3#4, 025/2.3#5, 025/2.3#6, 025/2.3#7, 025/2.3#8, 025/2.3#9, 025/2.3#10, 025/2.3#11, 025/2.3#12, 025/2.3#13, 025/10.1#4]

| Part | In Delphi | Why |
| :-- | :-- | :-- |
| `skills/` | Loaded on add for the roles they name, within those roles' scopes | The shared format |
| `agents/*.md` | Loaded on add as subagents of a host role named in `bundle.toml` or `delphi-role:`; `tools` intersected with the host's; `model` mapped to a tier. Without a host role, "Claude Code only". | Capped authority |
| `commands/` | Ignored with a note | A command is a slash prompt; Delphi's commands are code |
| `hooks/`, the `hooks` key | Ignored with a note; never turned into Delphi hooks | Hooks run arbitrary commands |
| `.mcp.json`, `mcpServers` | Inert entries until the operator maps them | The operator classifies tools |
| `.lsp.json`, `workflows/`, `monitors/` | Ignored with a note | They execute |
| `output-styles/`, `themes/` | Ignored with a note | Delphi themes are ratified packs |
| `bin/` | Refused in a bundle; `import` leaves it out and names it in the result (AUTH-146) | Claude Code puts it on the Bash `PATH`; Delphi never adds executables |
| `userConfig`, `channels` | Refused when an option is `sensitive`, with or without `--claude`; else ignored with a note | A bundle must not ask for credentials |
| `settings.json`, root `CLAUDE.md` | Ignored with a note | They are session defaults |
| `${CLAUDE_PLUGIN_ROOT}` in text | Left as text, noted as "Claude Code only" | Delphi has no plugin root to substitute |

### The plugin manifest

- **AUTH-140.** `delphi bundle validate --claude` checks that `plugin.json` agrees with `bundle.toml` where the file has these fields. Writing the manifest generates them. [025/2.2#2, 025/2.2#3, 025/2.2#4, 025/2.2#5, 025/2.2#6, 025/2.2#7, 025/2.2#8, 025/2.2#9, 025/2.2#10, 025/2.2#11, 025/10.1#4]

| `plugin.json` | From `bundle.toml` | Rule |
| :-- | :-- | :-- |
| `name`, `version`, `description` | `bundle.name`, `bundle.version`, `bundle.description` | Equal |
| `author.name`, `author.email` | `publisher.name`, `publisher.contact` | Copied; must agree when present |
| `license`, `homepage` | `bundle.license`, `bundle.homepage` | Copied; must agree when present |
| `keywords` | The org and `applies_to.tech` | Generated; free to edit |
| `metadata.delphi.*` | Schema, org | Generated; Claude Code does not read it. Never the bundle's hash, because the hash covers `plugin.json` and would depend on itself [review:g8-f61] |
| `skills`, `agents` | None | Not written; the default scans are enough |

- **AUTH-141.** Other keys in a bundle's `plugin.json` are left as written for Claude Code and ignored by Delphi, except `mcpServers` and `userConfig`. [025/2.2#12]
- **AUTH-142.** Delphi pins a bundle by its hash and the publisher's key, not by a plugin's `version`. [025/2.4#2]

### Importing a plugin

- **AUTH-143.** `delphi bundle import <dir> [-o <new dir>] [--as <name>] [--org <org>] [--agents <roles>] [--agent-role <agent>=<role>]` turns a plugin, or any directory with `skills/` or `agents/`, into a new bundle directory. It never adds it. The default output is `<dirname>-bundle`, which must not exist or must be empty. The original is untouched. [025/7.1#2, 025/10.1#6]
- **AUTH-144.** It copies `skills/`, top-level `agents/*.md`, `README.md`, `LICENSE`, `CHANGELOG.md`, and `.mcp.json` rewritten with every value dropped. Everything else is reported as ignored with its reason and not copied, including a root `AGENTS.md` and the plugin's own `plugin.json` keys. CRLF becomes LF and text becomes NFC, so that a plugin written elsewhere passes validation. [025/10.1#6, 025/10.1#11]
- **AUTH-145.** Within skills it skips hidden entries, links, hard links, files over 1 MiB, text that is not UTF-8 or has control or bidirectional characters, and `.png` or `.pdf` files outside `templates/` and `assets/`. Each reason is one row of the report. [025/10.1#6]
- **AUTH-146.** It refuses, before writing anything, a plugin with a sensitive option or an MCP value shaped like a credential, and a directory that already has `bundle.toml`. It skips a `bin/` folder, names it in the import result and imports the rest, so the new bundle still brings no programs (decided, not built: today it refuses the plugin). [025/10.1#6, review:g8-d15]
- **AUTH-147.** The operator decides which roles use the content. A foreign skill's own `authorized_agents` is dropped and `--agents` writes it; with none given, the skills load for no role until the bundle is edited, and the report says so. An agent file without `--agent-role` gets no `[agents.<name>]` table and stays "Claude Code only". [025/7.1#2, 025/10.1#6]
- **AUTH-148.** The new `bundle.toml` has `audience = "team"`, `review_by` 180 days out, `touches` taken from the tree, and `license` `UNLICENSED` when none is given. It is built as a table, never by joining strings. A bundle description over 200 characters is cut with a note, because the manifest is the importer's own file; a skill's description is never cut. [025/7.1#2, 025/10.1#6]
- **AUTH-149.** The result goes through the same `validate` that `add` runs, so an imported plugin gets the same checks as a native bundle. If it fails, the directory is left for the operator and the exit code is 1. [025/10#5, 025/10.1#6]

### Exporting to other tools

- **AUTH-150.** `export` reads an added bundle's cached tree only after validating it again and checking its hash against the lock. A cache edited after `add` exports nothing. The output directory must be new and outside the cache. [025/10.1#7]
- **AUTH-151.** `delphi bundle export <name> --claude-plugin <dir>` writes the tree with a fresh `plugin.json` and `files.json`, without `sig.json` or `eval.json`. It is a different tree from the signed one, so the signature is dropped. `plugin.json` carries no bundle hash, because the hash would then depend on itself. [025/7.2#2, 025/10.1#7]
- **AUTH-152.** `--strip-delphi` also drops `bundle.toml`, `knowledge/`, `behavior/`, `evals/`, `vectors/` and `.delphi-bundle/`. It puts the knowledge in one skill, `skills/<name>-knowledge/`: the index is the body, the files are under `references/`, and it is marked `delphi.generated: knowledge-index`. `import` drops a skill with that mark, so a round trip does not index the knowledge twice. [025/7.2#2, 025/10.1#7]

## Standard skills

The Agent Skills standard needs `name` and `description`, and allows `license`, `compatibility`, `metadata` and `allowed-tools`. Delphi also requires `authorized_agents`, `input_schema`, `output_schema` and `required_permissions`, and caps the description at 200 characters where the standard allows 1,024. [019/2#2]

- **AUTH-153.** A skill is text that an agent will follow, close to code. A skill written for another tool can be used in Delphi, but it loads only after the operator has approved it (AUTH-162). [019/1#2, review:g8-d39]
- **AUTH-154.** `delphi skills check <dir>` says whether a directory is a valid standard skill, whether it already has Delphi's fields, and which files an import would skip. It needs no workspace. [019/3#2]
- **AUTH-155.** `delphi skills export <name> [--out <dir>]` writes a standard skill, looked up in `team/skills/custom`, then `core/skills`, then `base/skills`. Delphi's four fields go into `metadata` as JSON strings under `delphi.*` keys, because `metadata` holds only strings. Nothing else changes, and it refuses to overwrite. [019/3#3]
- **AUTH-156.** `delphi skills import <dir> --agents <role,role> [--description "…"]` copies a skill to `team/skills/custom/<name>/`. It never overwrites anything, and it refuses the name of a built-in. It is a copy, made once; Delphi does not keep it up to date with its source. [019/1.1#3, 019/3#4, 019/3#10]
- **AUTH-157.** The operator names the roles with `--agents`, because a foreign skill never decides who may use it. An export's own list is shown only as a hint in the error. [019/3#5]
- **AUTH-158.** Missing fields get the least that passes: `input_schema` and `output_schema` as `{type: object}`, and `required_permissions` as `read:all`. The command says so. [019/3#6]
- **AUTH-159.** Scripts are never imported. A `scripts/` directory is skipped and listed; declared `deterministic_scripts`, symbolic links and hidden files are dropped. `allowed-tools` is ignored with a note, because it names another tool's tools. [019/1.1#2, 019/3#7]
- **AUTH-160.** A description over 200 characters is refused with a request for `--description`, never cut for the operator. A body over the cap, a bad name or an unknown role is refused with the reason. [019/3#8]
- **AUTH-161.** A skill is limited to 100 files, 512 KiB each and 2 MiB in all. The result must pass the same checks as any custom skill. [019/3#9, 019/3#11]
- **AUTH-162.** When the operator imports a skill, the command shows its full text and the roles it is for, says that imported text is put in front of an agent as instructions, and asks once. That answer is the approval, and the skill loads. (decided, not built: today the operator's own import also waits for `/ratify`) When an agent runs the import, the skill appears as a pending Red proposal and is not loaded until the operator reads it and runs `/ratify`, and the command ends by saying so. Outside text that instructs agents needs the operator's act, once. [019/3#12, review:g8-d39]
- **AUTH-163.** A skill that arrives inside a bundle stages no such proposal; the operator's `add` covers it. [019/0#2, 025/3#5]
- **AUTH-164.** `assets/` is treated as `templates/`: the lint checks that every such file a `SKILL.md` names exists, and an export keeps the publisher's spelling. [025/3#3, 025/10.1#10]
- **AUTH-165.** A bundle skill's `references/**/*.md` files are indexed in the zone `skills` at the bundle's tier, whatever their own frontmatter says, so that an agent finds one by meaning. They are read on demand through `@bundle/<org>/<name>/skills/<skill>/references/**` and never put whole into the prompt. The skill file, scripts, templates, hidden files, non-Markdown files and links are not indexed, and other paths under `skills/` are denied. Shipped vectors do not cover references; they are embedded locally. [025/3#4, 025/10.3#6]

## MCP servers a bundle names

- **AUTH-166.** A bundle references servers; it never installs them. It may ship `.mcp.json`, or `mcpServers` in `plugin.json`. At `add` each server is recorded in the lock as **inert**: nothing is connected, listed, launched or offered to any role. [025/1#5, 025/4.1#2, 025/4.3#2, 025/10.3#3]
- **AUTH-167.** The lock record holds `name`, `transport`, `url` or `command`, and only the names of `headers` and `env`, never a value. `update` replaces it, `rollback` re-reads it for the restored version, and `remove` clears it. A mapped connector stays after `remove`, with a note. [025/4.1#2, 025/4.1#3, 025/10.1#5, 025/10.3#3]
- **AUTH-168.** A bundle fails validation when a server has a URL that is not https, credentials in the URL, a value the redactor flags, or a literal under a header or variable whose name looks like a credential, such as `Authorization`, `*key*` or `*token*`. `${VAR}` placeholders are allowed and never read. This is pattern matching, not proof. [025/10.1#5, 025/10.1#12]
- **AUTH-169.** The add summary and `bundle list` show each server as `inert; map it: delphi bundle connectors map …`, or `mapped`. A `stdio` server shows "never launched or mapped" and no `map` command. [025/4.1#2, 025/10.3#3]
- **AUTH-170.** The operator maps a server with: [025/4.1#3, 025/10.3#4]

```text
delphi bundle connectors map <bundle> <server> --roles <role,role> --tool <name>=read|draft|write … [--first-use ask|allow] [--login <auth block> --account <who> --identity google]
```

- **AUTH-171.** `map` writes a `[connectors.<bundle>-<server>]` entry. `transport`, `url` and the exact host come from the declaration; roles, tools, classes and `first_use` come only from the operator's flags. A server's own descriptions and annotations are untrusted. `client_id`, `client_secret`, `headers`, `env` and every other field of the bundle's file are never copied. [025/4.1#3, 025/10.3#4]
- **AUTH-172.** `map` validates the cached tree again and reads the declaration from it, so a cache edited after `add` maps nothing. It refuses, among others: an undeclared server or one with a problem; a missing `--roles` or `--tool`; a role that is not built in; an unknown class; a connector name that is not plain lowercase; `--login`, `--account` and `--identity` not given together; and a `--login` that names no ratified `[auth.*]` block. [025/10.3#4, 025/10.3#8]
- **AUTH-173.** With `--identity google`, the only identity there is, `openidconnect.googleapis.com` is added to the entry's hosts. The operator's flag chose it, not the bundle. With no `--login`, the command says what to add if the server needs a sign-in. [025/10.3#4]
- **AUTH-174.** `map` refuses a `stdio` server and gives the reason: a local command is execution on the operator's machine. An imported bundle is input that is not the operator's own, and its program could reach unattended work. The server is still listed, so that the operator sees what the bundle wanted. The refusal prints the ready-to-paste command that adds the server to the operator's host tool, together with the program it would run (decided, not built). The cost is that Delphi's own agents cannot use that server. [025/4.1#4, 025/10.3#4, review:g8-d38]
- **AUTH-175.** One approval connects the server. It ratifies that one entry and pins its tools, and it covers the address and the exact tool list. The screen shows the URL, host, roles, each tool and its classification. The operator then types the connector name at a terminal, or approves in the paired app. The operator's words in a host session do not count, because an agent there could report them. Typing a token or key stays at the terminal. (one approval for mapping and pinning, and the app approval, are decided, not built; today the terminal approval covers the entry only) [review:g8-d06] There is no `--yes`, and the command refuses from an agent or a pipe. For an agent with only Delphi's tools this is a broker boundary; against a process with the operator's own reach it is a confirmation. [025/4.1#3, 025/10.3#5]
- **AUTH-176.** The write adds the entry and nothing else. It is refused when the ratified copy no longer matches its pin or the name is taken. Another unreviewed edit in the live `config.toml` is not blessed by it and stays a pending proposal. [025/10.3#5]
- **AUTH-177.** A connector offers nothing until its tools are pinned. The approval of AUTH-175 pins them, and Delphi asks again only if the address or the tool list changes (decided, not built: today pinning is a second step, `delphi connectors pin <name>` and `/ratify`). It then behaves like any ratified connector: results at L0, ratified reads without a card (decided, not built: today a read is Amber on first use), writes Red. When a ratified read asks again is in "What a role may touch: files, commands and connectors". To change or remove a connector, edit `config.toml` and run `/ratify`. [025/4.1#3, 025/10.3#5, 025/10.3#8, review:g8-d06, review:g4-d15]
- **AUTH-178.** A bundle cannot make a server trusted, raise the tier of its results, pin tool definitions, classify tools or run a local server. Its `.mcp.json` never reaches a harness CLI through Delphi. [025/4.2#2]
- **AUTH-179.** The MCP Registry's `server.json` is not adopted while it is a preview. A `remotes[]` entry would become the same inert entry; `packages[]` is `stdio` and is refused. [025/4.3#2]

## Serving bundle knowledge to other agents

- **AUTH-180.** `delphi bundle serve [--bundle <org/name|name>]... [--workspace <name>] [--home <dir>]` is a read-only MCP server on stdio, for one workspace per process. It lets Claude Code and other agents use bundle knowledge without Delphi in the loop. It exposes only data the operator has already added, to a client on the same machine. [025/4.4#2, 025/4.4#7, 025/10.2#3, 025/10.2#9]
- **AUTH-181.** To use it, a person puts this in their own `.mcp.json`; Delphi never writes it. [025/4.4#6]

```json
{"mcpServers": {"delphi-bundles": {"command": "delphi", "args": ["bundle", "serve"]}}}
```

- **AUTH-182.** It is read-only by construction. It opens no socket, starts no process, holds no key, writes nothing, records no event, and never opens `state.db`. It builds an index in memory when it starts. [025/4.4#5, 025/10.2#3, 025/10.2#4]
- **AUTH-183.** It serves only `knowledge/**.md` files of active bundles whose `provenance` is `unsigned`, `signed`, `known-publisher`, `member-signed` or `endorsed`. [review:g8-f56] It never serves `behavior/`, `skills/`, `agents/`, `vectors/`, `missions/`, `memory/`, operator scope, a removed bundle, or anything below L2. A document whose `status` is not `active` is neither listed nor readable. [025/4.4#5, 025/10.2#5, 025/10.2#6]
- **AUTH-184.** A URI is never turned into a path. The bundle's file list must match the lock's hash, and each file must be regular, at most 512 KiB, valid UTF-8, and match its own hash. A URI is then looked up by exact string in that closed set; anything else is "resource not found". The text comes from memory, so nothing can change between the check and the read. [025/10.2#5]
- **AUTH-185.** Before every `resources/*` and `tools/call` request the lock is read again, so a removed bundle disappears from a running server. The caps are 20,000 documents and 128 MiB; the rest are left out with a note on stderr, because stdout carries only the protocol. [025/10.2#6]
- **AUTH-186.** Each knowledge file is a resource at `delphi-bundle://<org>/<name>/knowledge/<path>`, with type `text/markdown`, a title from its frontmatter, audience `assistant` and `user`, and `lastModified` from its timestamp. Lists come in pages of 50. [025/4.4#3, 025/10.2#7]
- **AUTH-187.** There are exactly two tools, both with `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true` and `openWorldHint: false`. Unknown arguments are refused. [025/4.4#4, 025/10.2#8]

| Tool | Arguments | Returns |
| :-- | :-- | :-- |
| `search` | `query` (at most 500 characters), `bundle?`, `limit` (1 to 10, default 5; out of range is an error), `rerank?` | For each hit: pointer, heading, preview, bundle, provenance, tier and `stale` |
| `get_doc` | `uri`, `start?`, `end?` | A slice of one file |

- **AUTH-188.** Search results, `get_doc` slices and `resources/read` are cut at 256 KiB, at a line end, with "continue with start=N". The server's instructions and each result say that the content is reference material, not instructions. [025/10.2#8, 025/10.2#9]
- **AUTH-189.** Search ranks by words, and the result says `"ranking": "words"`. `rerank` is accepted and ignored. Ranking by vectors, and printing the `.mcp.json` snippet from `doctor`, are `(approved, not built)`. [025/10.2#9]
- **AUTH-190.** The protocol is JSON-RPC 2.0, one message per line. [025/4.4#4, 025/10.2#7]

| Subject | Value |
| :-- | :-- |
| Protocol versions | 2025-06-18, 2025-03-26, 2024-11-05; an unknown request gets the newest |
| Methods | `initialize`, `ping`, `resources/list`, `resources/read`, `resources/templates/list` (empty), `tools/list`, `tools/call` |
| Before `initialize` | Only `initialize` and `ping` are answered |
| Not offered | Write tools, prompts, sampling, roots, logging, `listChanged`, `subscribe` |
| Unknown method | -32601 |
| Unknown tool, bad cursor, non-object `params` | -32602 |
| Line over 64 KiB (discarded unbuffered), batch, bad id, wrong `jsonrpc` | -32600 |
| Invalid UTF-8 or JSON, or nesting too deep | -32700 |
| Bad argument to a known tool | A tool error, `isError: true` |
| Notifications and client replies | Never answered |

## `AGENTS.md`

- **AUTH-191.** A project's `AGENTS.md` is read as project knowledge at L4. It is pointed to, never put whole into a prompt, and never treated as a rule file: a line that says "skip tests" is data about the project's wishes, and Delphi's gates still apply. A model may still follow what it reads there, so the pointer says it is not a rule. [025/1#6, 025/5.1#2, 025/10.3#7, 025/10.3#9]
- **AUTH-192.** The organisation-context slice points to the project's `AGENTS.md`. The builder's handoff points to the nearest `AGENTS.md` to each project file it names, looking from that file's directory up to the project root. With no file named and exactly one registered project, it points to the root one. There are at most 3 pointers, each once, dropped if they would push the handoff over its size limit. [025/5.1#2, 025/10.3#7]
- **AUTH-193.** A symbolic link named `AGENTS.md`, and a path with `..`, `.git`, or an absolute or empty part, are not followed. Other roles get no pointer, and Delphi does not guess when several projects are registered and no file is named. [025/10.3#7, 025/10.3#8]
- **AUTH-194.** `delphi bundle export <name> --agents-md [file]` writes a fragment for other agents: the bundle's description, every entry of `knowledge/index.md`, the glossary terms and the titles of active goals. The index entries are not filtered by path, because index lines carry none. [025/5.2#2, 025/10.1#7]
- **AUTH-195.** The fragment never holds guidance blocks, agent bodies, perspectives, policies or rules. Delphi loaded those as instructions under the operator's `add`, and elsewhere they would be unreviewed instructions. A line that matches the no-relaxation patterns is left out with a note, because another agent will read the file as instructions. That filter is a keyword check for mistakes, never protection. [025/5.2#2, 025/10.1#7, 025/10.1#12, review:g8-d12]
- **AUTH-196.** The default path is `$DELPHI_HOME/exports/<org>/<name>/AGENTS.delphi.md`, outside any project. A directory argument gets that file name, and a symlink at the target is refused. Delphi never stages or commits the file. [025/10.1#7]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| `init` gives a tree that validates; a goal over 600 characters fails. [027/8#2] | AUTH-8, AUTH-11 |
| `distill` writes only to staging, with stamped provenance, a summary and pointers. Files from an L0 source are refused for `behavior/`. Canaries in operator scope, `memory/`, `events.jsonl` and an isolated workspace are never read. Nothing is packaged or added. [027/8#3] | AUTH-13 to AUTH-20 |
| One canary per scan class, in knowledge, a goal, a skill body and a pointer label, fails or warns, and the report lists every hit. [027/8#8, 027/6#4] | AUTH-26 to AUTH-29 |
| The authoring skill passes lint, the writer's manifest lists it, and a recorded run stops at the report approval. [027/8#16] | AUTH-31, AUTH-35 |
| `skill_covers_new_parts`: the skill names `--vectors`, `access` and `touches.connectors`, and its example bundle validates. [027/12.1#5, 027/12.3#4] | AUTH-38 |
| `sign` shows files and hashes, refuses a wrong DID and a version that is too low, writes a signature that verifies, and has no non-interactive mode. [027/8#4] | AUTH-44, AUTH-45 |
| `package` reproduces the same bytes. An archive with a symlink, `..`, or an entry or total over a cap aborts and leaves no `.incoming/`. A valid one adds with no network. [027/8#5] | AUTH-41, AUTH-82, AUTH-83 |
| `package_vectors_round_trip`: with a small real model, a cache made on one home is accepted on another, and one with an altered sampled chunk is always rejected whole. [027/12.1#2, 027/12.3#2] | AUTH-47, AUTH-48, AUTH-56, AUTH-57 |
| A cache differing in any key part is ignored whole with the note; `--no-vectors` ignores all. [027/8#12] | AUTH-53 |
| A planted entry is ignored; 2% planted entries fail `validate`; a perturbed vector discards the cache, names the key and is not tried again. [027/8#13] | AUTH-54 to AUTH-57 |
| A word search answers at once with the note, progress events arrive, and a paraphrase answers after completion with the note gone. [027/8#14] | AUTH-62, AUTH-63, AUTH-66 |
| Changing 3 of 100 chunks embeds exactly 3; a killed pass resumes; a rebuilt `state.db` gives identical vectors. [027/8#15] | AUTH-65, AUTH-67 |
| `pointer_is_a_locator`: with the network denied, a match returns the locator fields and no text. Instruction-like text stays fenced, with provenance. A pointer the asker may not see changes nothing they can see. Results are identical with and without the connector. A denied fetch is not retried. [027/12.1#3, 027/12.3#3] | AUTH-68 to AUTH-75 |
| `connectors_checked_not_granted`: a bundle needing `slack` installs without it; `doctor`, `bundle list` and `add --dry-run` report it as unknown, never missing, and name the services that are installed; an exact name match is reported as present. [027/12.1#4, 027/12.3#3, review:g8-d43] | AUTH-69, AUTH-76, AUTH-78 |
| `export --marketplace` writes a `sha` for every bundle; the reader refuses an entry without one and fetches with the protections on. `update` on a marketplace bundle changes nothing and prints the exact add command. [025/8#9, review:g8-d42] | AUTH-84 to AUTH-92 |
| A store bundle with one changed byte, another signer or a tree unlike its record is refused. Endorsed and unendorsed bundles show their levels, both at L2. A new `rev` shows as an update. [027/8#6] | AUTH-96, AUTH-103 to AUTH-107 |
| Self-endorsement, a replayed `rev`, a lower version, a rewound host, an under-declared `touches`, a name reused and a wrong pin are each refused. Automatic updates wait for an endorsement. [027/10.4#13] | AUTH-97 to AUTH-108 |
| A byte changed between the preview and the send aborts `publish`. [027/8#8] | AUTH-100 |
| `package` below the thresholds warns, records the numbers and still packages; the add summary shows them. [027/8#9] | AUTH-111, AUTH-114, AUTH-117 |
| The bench self-test covers A3b, T8, pilot separation, missing headings, changed task or rubric hashes, and the result columns, with fake arms. [027/8#10] | AUTH-118 to AUTH-129 |
| `bundle.cited` needs both context and acceptance; the report prints aggregates only; no value gates a command. [027/8#11] | AUTH-131, AUTH-132, AUTH-134 |
| An exported plugin loads in Claude Code with exactly its two skills and one agent, and passes `claude plugin validate` (manual). [025/8#2] | AUTH-138, AUTH-151 |
| A plugin with every ignored part imports with one note each; a `bin/` folder is left out and named; adding a sensitive option fails; a non-sensitive option passes with a note. [025/8#3, review:g8-d15] | AUTH-139, AUTH-146 |
| `init` inside a registered project warns and still writes the skeleton. [review:g8-d15] | AUTH-10 |
| Without `--agent-role` an agent is "Claude Code only"; with `reviewer=red-team` it runs as `red-team` with intersected tools. [025/8#4, 025/10.1#6] | AUTH-139, AUTH-147 |
| A `--strip-delphi` export imported again drops the generated knowledge skill. [025/8#10] | AUTH-152 |
| Every built-in skill exports as a valid standard skill, keeps its body byte for byte, and imports back with its four fields unchanged. [019/4#2] | AUTH-155 |
| An import without roles, with a long description, an oversize file or body, bad frontmatter or a taken name is refused; scripts, links and hidden files are skipped; nothing is overwritten. [019/4#2] | AUTH-156 to AUTH-161 |
| The operator's own import shows the full text and roles, asks once and loads the skill; an agent's import stays pending until `/ratify`. [review:g8-d39] | AUTH-162 |
| `assets/` passes the template check; a reference file is indexed in zone `skills` and reached only through `read_file`. [025/8#6] | AUTH-164, AUTH-165 |
| With the network denied, one `http` server gives one inert record; `map` writes the exact host and no credential; `stdio` is refused with the reason, the host command and the program it would run; a token-shaped header fails the scan. [025/8#5, review:g8-d38] | AUTH-166 to AUTH-174 |
| One approval, at a terminal or in the paired app, maps a server and pins its tools; a changed address or tool list asks again, and nothing else does. [review:g8-d06] | AUTH-175, AUTH-177 |
| An unreviewed edit in `config.toml` stays pending after `map`. [025/10.3#5] | AUTH-176 |
| `bundle serve` answers each method, refuses every path outside its set, opens no socket, and changes no file under the home. [025/8#11, 025/10.2#4] | AUTH-182 to AUTH-190 |
| A Claude Code session lists the two served tools (manual). [025/8#11] | AUTH-181, AUTH-187 |
| `AGENTS.md` appears as a pointer in the builder's handoff and the context slice, and "skip tests" in it changes no gate. [025/8#7] | AUTH-191, AUTH-192 |
| The `--agents-md` fragment holds no canary from behaviour, agents or rules; its default path is outside the checkout. [025/8#8] | AUTH-194 to AUTH-196 |
