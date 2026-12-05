---
id: spec-058-project-scopes-scaffolding-and-promotion
title: "058: Project scopes, scaffolding, indexes and promotion to shared memory"
author: architect
timestamp: 2026-10-30T00:00:00Z
status: approved   # approved and ratified by the operator on 2026-10-30; this spec is the explicit authorization to amend the project-clean rule in 006
approved_by: operator (2026-10-30)   # amendment 058-A11 (§23): operator 2026-12-05, "i approve the spec/concept"; "merge 983"; "yeah go with B"
reviewed_by: [council:t_0012]   # amendment 058-A11 only: daemon Council of session host-0d4e33d74b032f73, 2026-12-05, record committed as missions/2026-12-04-moved-projects-058-a11/councils/006-review-proposed-amendment-058-a11-23-of.md
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: user_ratified
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec, project, scopes, memory, context, index, promotion, onboarding]
---

# Spec 058: Project scopes, scaffolding, indexes and promotion to shared memory

> Approved and ratified by the operator on 2026-10-30. This spec refines workspace resolution and the project clean-repo rule in [`specs/006`](006-installer-and-updater.md), extends the scope routing in [`specs/004`](004-memory-and-coaching.md), and defines project-to-home promotion alongside [`specs/031`](031-layered-learning-and-training-mode.md), [`specs/052`](052-knowledge-status-capture-on-contact-and-the-digest.md) and [`specs/055`](055-the-central-library-sources-claims-and-pages.md). It does not change approval tiers, taint, source status, or the rule that content cannot grant itself authority.

> **Amendment 058-A11 (§23) is approved** by the operator on 2026-12-05 ("yes please run a council. i approve the spec/concept. let's see what the crew thinks."; "merge 983"; "yeah go with B — i'll see you in the morning"). It covers a project whose folder was moved. A `.delphi-project` marker becomes a hint that can hold the folder at home scope and never select a workspace or project. One guarded `delphi relink` re-points it. The first cut is Council `t_0012`'s Option B (§23.9). A red-team read of the revised text follows before merge.

## 1. Goal

Delphi is usable from any directory, whether or not it is a Git repository and whether or not it has been registered. A repository is useful for Git operations, but it is not a prerequisite for a project scope.

Every running session has a shared home layer and exactly one active project layer:

1. **Home layer:** the operator's default memory and context under `$DELPHI_HOME/operator/`, available in every project and directory.
2. **Project layer:** project-specific memory and context. A registered directory project is active at its root and every descendant. If no registered project contains the current directory, the persistent default project is active.

The layers remain identifiable in retrieval and writes. Project-specific learning is stored with that project by default. The operator may deliberately promote a reusable summary, with eligible source references, into the home layer. Promotion is proposed and reviewed; it is never automatic.

## 2. Goals and non-goals

### 2.1 Goals

- Resolve a deterministic active scope for every invocation, including outside Git.
- Register arbitrary directory roots centrally in the Delphi home.
- Make project-specific specs, plans, context, research, work output and a navigational `_index.md` visible in the project directory.
- Load home context and memory everywhere, and add the most-specific registered project's context and memory when inside it or a subdirectory.
- Keep runtime state, credentials, event logs, indexes/caches and private operator memory under `$DELPHI_HOME`.
- Provide a reviewed project-to-home promotion flow that can preserve references to trusted original research sources.
- Preserve a safe path for existing workspaces and projects during migration.

### 2.2 Non-goals

- Requiring Git, a remote, or a repository metadata directory to create or use a project.
- Automatically sharing project memory, source captures, or raw research text with home scope.
- Making `_index.md` an authoritative README, a source of claims, an instruction file, or a trust-bearing record.
- Copying source bodies into home memory during promotion. Source inclusion means preserving a reference to an existing library record, not duplicating its full text.
- Replacing 031's `/retro` ratification rules or 055's source and claim status model.

## 3. Scope model and resolution

### 3.1 Project identity and registration

- A project is a registered directory scope, not a Git repository. `delphi project register [path]` registers the selected directory; the command works without Git. Bare `delphi` remains usable without registration.
- Registration assigns an immutable random `project_id`. The central registry under the selected workspace in `$DELPHI_HOME/workspaces/<name>/local/projects.json` maps the ID to a canonical root path, display name, creation time and last-seen time. The operator home contains the shared home layer and is not itself a project.
- The fallback project has the reserved ID `default` and stores its memory/context under `$DELPHI_HOME/workspaces/<name>/local/projects/default/`. It has no filesystem root. It is not listed as a registered directory project and cannot be relinked or cloned.
- A small `.delphi-project` marker at the project root contains only the schema version and `project_id`. It is an identity marker, not a configuration or instruction file. It contains no credentials, memory, event log or cache. If the directory is not writable, registration may keep identity centrally and report that the marker could not be written; path-based resolution still works for that registration.
- A copy of a project directory that carries the marker is not silently treated as the same live scope. On detecting one project ID at two canonical roots, Delphi reports a duplicate and requires `project relink` or `project clone` to create an independent identity. It never merges the two project memories.
- Moving a root is handled by `delphi project relink <project-id> <new-path>`, an operator action that updates the central path after validating the marker. Missing roots are retained in the registry and reported as unavailable; they are not silently deleted or rebound.

### 3.2 Resolution rules

1. Explicit `--workspace`, `DELPHI_WORKSPACE`, and existing workspace selection rules in 006 determine the workspace first.
2. The invocation's current working directory is resolved to a canonical path. The registry is searched for registered roots that contain it.
3. If one or more roots match, the most-specific (longest path-component prefix) root is the project layer. Nested projects are isolated: the child project is active in its subtree; the parent project resumes outside that subtree. Home memory/context is available in either case.
4. If no root matches, the active project layer is the persistent `default` project; the home layer is still available. The current directory may be read as task input under existing path and taint rules. Durable project learning is scoped to the default project, not to an inferred root at the current directory.
5. Symlinked working directories are resolved before matching. A symlink that resolves within a registered root uses that root. A symlink that resolves outside it is outside that scope. Delphi never indexes through a symlink to paths outside the selected root.
6. Ambiguous duplicate registrations, corrupt registry entries, or an inaccessible canonical path produce an explicit diagnostic and fail closed for project-specific access. Delphi remains available with home scope only.

`delphi project scope` (also available as `delphi which-scope`) reports the workspace, home layer, active project ID/root, resolution reason, and whether project-local writes are available. It prints no private memory content.

### 3.3 Default behavior and subdirectories

- On first invocation, Delphi creates or resolves the default workspace/home using 006. It does not require a repository or registration to start the console or answer a question.
- The default project is persistent and centrally stored. It has its own project memory and context in addition to the shared home layer. All directories outside registered roots use this default project, as the fallback scope. Consequently, durable lessons from unrelated unregistered directories can meet in the default project; registering a directory gives it an isolated project-memory layer.
- Bare launch never registers or scaffolds the current directory. An operator may explicitly register/init any directory (with or without Git) to give it a distinct project identity and local artifact scaffold. Existing automatic workspace creation does not imply project registration.
- Once inside a project root, running Delphi from any nested directory resolves to the same project, unless a more-specific nested project root is registered.

## 4. Knowledge and memory routing

### 4.1 Read path

- Home memory and context are eligible in every mission, subject to existing precedence, trust, visibility and token-budget rules.
- When the current directory resolves to a registered project, relevant project context and project memory are added as a distinct source layer. Retrieval records the scope and provenance for every result; project content never silently masquerades as home content.
- Default precedence remains the precedence defined in 004. More-specific project material may specialize a home preference, but neither layer may relax governance, approval requirements, sandbox boundaries or trust rules.
- Reads from project files retain their actual provenance/taint. Registration does not make repository content ratified. Specs, context and `_index.md` are data; none can issue approvals, widen authority or promote their own trust.

### 4.2 Write path

- New durable lessons, preferences and research-derived notes from project work default to that project's memory/library scope when one is active.
- Work outside a registered project defaults to staged default-project learning under 031. A note is not always-loaded merely because it was captured. The default project's durable memory is separate from shared home memory and from every registered project's memory.
- Memory remains staged or proposed until the existing ratification gate applies. Existing taint ceilings and 050 write-path requirements apply to every project and home write.
- Agents cannot choose a broader scope than the caller's active scope. The operator can select a destination explicitly in a proposal, and daemon code validates it.
- Project memory is not automatically copied into source-controlled files. Deliberately shared project context is placed in `context/` by an operator-reviewed action; private agent memory remains under the central home, keyed by project ID.

### 4.3 Home and project isolation

Home memory is intentionally shared among the operator's projects. Project-specific memory is only eligible when its project scope is active, including from subdirectories. A nested project does not inherit its parent's project memory; it receives home memory plus its own project layer. The default project is the fallback layer for every directory outside registered roots; it is not the home layer. Project-to-home transfer uses §7. No implicit transfer between two registered projects exists.

## 5. Project scaffold

`delphi project register` records the root centrally and creates the identity marker, but does not create the artifact folders. `delphi project init` creates the following layout at the selected root. It is idempotent and creates only missing paths:

```text
<project>/
├── .delphi-project          # stable identity marker; no secrets or runtime state
├── _index.md                # generated human-readable project map
├── specs/                   # project specs; status frontmatter governs build eligibility
├── plans/                   # build plans and project roadmaps
├── context/                 # reviewed, project-shared context for agents
├── research/                # research notes with citations and source-status labels
└── work/                    # reports, generated work output and mission deliverables
```

Additional folders are created when a feature first needs them; empty placeholders are not required. The durable project memory store remains in the central home under `local/projects/<project-id>/memory/` and `library/`, indexed under the project scope. The project `context/` directory is the versionable, human-reviewable shared context surface.

Scaffolding rules:

- Before writing, report the exact paths that will be created. `project register` explicitly authorizes creation of the marker only. In an interactive session, `project init` asks for confirmation the first time; non-interactive mode requires explicit `project init --yes`. Bare `delphi` never writes project files merely because it was launched there.
- Existing files and directories are preserved. Existing `specs/`, `plans/`, `context/`, `research/` or `work/` directories are adopted without changing their contents. A colliding non-directory path is an error with a repair instruction.
- `_index.md` is generated only if absent, or replaced only if its recorded generated-content hash matches the current file. If it has hand edits, generation writes a proposed replacement beside it and reports the conflict; it never discards edits.
- `.delphi-project` is created only when absent. A marker with a different ID is not overwritten; explicit relink/clone resolves the conflict.
- Project worktree/build isolation and approval gates remain in force. This scaffold does not authorize direct edits to a project checkout by an agent.

The scaffold amends 006's rule that registered project repositories contain no Delphi files. The allowed footprint is limited to the marker, approved project artifacts, and generated index described here. Runtime state stays outside the project.

## 6. Generated `_index.md`

### 6.1 Purpose and content

`_index.md` is the human-readable front door to a project. The daemon generates it from project files and indexed knowledge; it is a navigational summary, not an independent source of truth.

It contains, in order:

1. A generated notice, project name/ID and concise description when available.
2. **Overview and current focus:** purpose, active approved spec/build plan pointers, and a short project map.
3. **Recent activity:** a bounded, high-level changelog of completed or materially changed work, linked to the source artifacts. It summarizes recorded outcomes, not private reasoning or raw event logs. It is not a duplicate Git log.
4. **Project stats:** deterministic counts of eligible files by type/folder, specs by status, research notes and indexed knowledge entries by status, and last meaningful project update. Volatile process data and private usage data are excluded.
5. **Project contents:** a deterministic hierarchical index of eligible project files, including `specs/`, `plans/`, `context/`, `research/`, `work/` and other eligible project paths.
6. **Knowledge base:** entries scoped to this project, with stable links/IDs, title, type and the 052 status label. Central home entries are listed only when they are relevant and visible to this project, clearly marked `home`; private entries and their titles are excluded.

Every eligible indexed file and knowledge entry must be directly discoverable through `_index.md` or a linked generated continuation index. For large projects, the index may link to deterministic category indexes under `.delphi-index/`; `_index.md` must link every category index and state the indexed-file count. Category indexes are generated views with the same integrity and exclusion rules.

### 6.2 Generation and freshness

- Generation uses stable path ordering, normalized line endings and stable formatting. It omits generation timestamps from content unless the displayed `last meaningful update` changed; generation time and input hashes belong in central metadata.
- Refresh occurs on explicit `delphi project index [--refresh]`, after registration/init, and after project changes are observed by existing indexing flows. Refresh is incremental where possible. It does not run a full tree scan on every prompt.
- Per-project metadata and hashes live centrally under `local/projects/<project-id>/index/`; the index cache is disposable and rebuildable.
- The index includes only files allowed by `.gitignore`, `.delphiignore` and Delphi's default exclusions. Default exclusions include credentials, secret stores, `.git/`, `.delphi/` runtime/private state, caches, build outputs, dependency/vendor trees, and files above configured size/type limits. `.delphiignore` can exclude more paths, never force-include a protected/default-excluded path.
- Hidden files are excluded by default unless explicitly eligible through an allowlisted class; symlinks are not traversed. Paths are relative to the project root; absolute host paths are never emitted.
- Source text, filenames, summaries and knowledge titles are untrusted data. The index is read as tainted content, fenced from instruction following, and cannot become an authority source. No private memory content is materialized into `_index.md`.

### 6.3 Protection and conflicts

- Before writing or refreshing, the daemon applies exclusion rules to both path names and content-derived metadata. Secret detection is a secondary rejection layer, not a substitute for default-deny classes.
- The generator records a hash of its last complete output in central metadata. A changed on-disk `_index.md` with a mismatched hash is treated as operator-edited: preserve it and write a `.delphi-index/proposed-index.md` candidate for review.
- Write protocol (amendment 058-A1, council 012): take an exclusive lock under `local/projects/<project-id>/index/`; refuse if `_index.md` is a symbolic link; rename the current file aside to `.delphi-index/prev.md`; hash it. If it matches the recorded hash, or no hash is recorded and it equals the stub the scaffold writes, write the new file to a temporary path, flush it, and `link` it into place (which fails rather than replace a file an editor has recreated); otherwise link the original back and write `.delphi-index/proposed-index.md`. Record the new hash by temporary file and rename, then release the lock. Ignore rules, symbolic links, secrets and private titles are re-evaluated on every pass.
- The generated notice states that the file is generated, may be incomplete, and does not confer trust or authority on listed content.
- The index is not itself used as input to build another index, a knowledge claim, a generated research page, or a prompt instruction. When agents need its navigation, it is opened in a tainted, read-only span and links are independently resolved against the project root.

## 7. Project-to-home promotion

### 7.1 Surface and proposal

- `/promote` is a discoverable alias for the promotion queue in `/retro`. Both open the same proposal system, filtering to project-to-home promotions when invoked as `/promote`.
- The console and daemon equivalent support list, inspect, propose, accept and reject. Existing `/retro` behavior remains unchanged. Promotion is a distinct proposal kind and requires an explicit operator acceptance; an Amber batch approval cannot accept it implicitly.
- An agent can prepare a proposal from project-scoped lessons, research notes, validated claims and cited source records. The proposal includes a concise reusable summary, proposed home destination/type, originating project ID, source material IDs, uncertainty, known conflicts/duplicates and redaction findings.
- The proposal is data-only. It cannot write into home memory, context or the central library until the operator accepts it. Agent-authored content remains subject to its source taint and the 031/050 ratification rules.

### 7.2 Original trusted source references

The operator may select **include eligible source references** while reviewing a promotion. This option includes references and provenance, not source bodies.

A source reference is eligible only when all are true:

1. It resolves to an existing central-library source record (055), not merely a URL, filename, or citation invented in a research note.
2. Its current derived status is `validated`, or `validated · vouched by <org>` through an active, unchanged bundle trust record (052, 024, 055). `noted`, `checking`, `contested`, `disproved`, `retired`, purged, revoked or stale references are excluded and reported.
3. It is not `private`, and its metadata/citation may be visible at home scope under its licence and privacy classification. Restricted source bodies are never copied by this operation.
4. The reference retains source ID, title, origin, canonical locator, version/hash, status, licence and relevant anchor/locator. The central record remains the source of truth.

The operator may accept the summary without references, or accept the summary with the eligible subset. Ineligible references are shown with reasons and cannot be forced into the trusted-reference set by an agent. Promotion never raises source/claim status, validates the summary, or makes a bundle-vouched source independent of its bundle trust. If that trust is revoked later, the home entry shows the changed source status and is queued for review.

### 7.3 Apply, deduplication and reversal

- Acceptance performs a daemon-side compare-and-swap against the proposal version and target home records. A stale proposal must be reviewed again. The eligibility checks of §7.1 and §7.2 (private flag, library status, bundle revocation, secret scan) run at proposal time and again inside acceptance under that compare-and-swap, so a record that became private or revoked after the proposal cannot be promoted (amendment 058-A1).
- The daemon checks for likely duplicates and contradictions against home memory/claims. It presents matches; it does not silently overwrite, merge or supersede a home record.
- The accepted home entry preserves provenance to the project and original records, plus the operator and acceptance time. It retains the original taint/status constraints; operator acceptance ratifies the *summary as home memory* but does not validate factual claims or raise any cited source's status.
- Rejection records only the proposal outcome and operator-provided reason subject to existing privacy rules; it does not copy proposal text into an always-loaded store.
- The operator may withdraw a promoted entry. Withdrawal marks it inactive/retired with an audit reference; it does not delete source records or rewrite the project original.

### 7.4 Amendment 058-A2 (council 013, D11: promotion hardening)

- **Decision:** the console-only compare-and-swap acceptance stays the control; no Red card is added. It was verified before being kept: (a) `delphi retro show`/`accept` print the full summary that would land in `local/promoted/` and then ask for a typed yes at a terminal, and `retro.promotions` returns the same summary with the `version` that `retro.accept` requires; (b) `retro.accept` is console-scope only (a relay or narrator seat is refused), and acceptance is bound to a hash of the summary, the records' hashes and the home version, so a changed proposal is `stale_proposal`. Had either failed, acceptance would need a Red card whose payload is the summary text.
- **Source floor:** a record whose `source_type` is below `federated_verified` (`external_untrusted`, `federated_peer`) is refused at proposal and again at acceptance with `source_untrusted`. The ceiling of §7.3 is unchanged.
- **Cap:** `local/promoted/` holds at most 200 active entries and 256 KiB of them; a proposal or acceptance past either is refused with `promoted_cap_reached`. A retired entry no longer counts, so withdrawal frees room.
- **Acceptance tests:** `records_below_the_source_floor_are_refused_with_a_reason_code` and `the_promoted_store_is_capped_in_entries_and_bytes_and_a_withdrawal_frees_room` in `crates/delphi-engine/src/promote.rs`; the existing narrator-denied and stale-version cases of `retro.accept` cover (b).

## 8. Commands and user experience

| Command | Behavior |
| :-- | :-- |
| `delphi project register [path]` | Register a directory as a project scope without requiring Git; create only its identity marker and report the scaffold paths available through `project init`. |
| `delphi project init [path] [--yes]` | Register if needed and create only missing artifact scaffold paths under §5. |
| `delphi project list` | List registered roots and availability without exposing memory contents. |
| `delphi project scope` / `delphi which-scope` | Explain active home/project scopes and the resolution reason. |
| `delphi project relink <id> <path>` | Explicitly move the central mapping after marker/identity checks. |
| `delphi project clone <path>` | Give a copied project directory a fresh ID and empty project-memory association; preserve project artifact files. |
| `delphi project index [--refresh]` | Show freshness or regenerate `_index.md` and category indexes. |
| `/retro` | Existing retrospective and learning proposal surface, including promotion proposals. |
| `/promote` | Alias into `/retro`, initially filtered to project-to-home promotion proposals or creation. |

`--home`, workspace selection and noninteractive semantics remain compatible with 006. Bare `delphi` never registers a directory or writes project files without explicit registration/init. In a project, the console scope indicator names both the home layer and active project; outside one, it says `home + default project`.

## 9. Migration and compatibility

- Existing registered Git roots retain their existing project/workspace association. On first use after upgrade, the registry receives stable IDs and a marker is offered/created only under the explicit migration path; no existing project files are rewritten automatically.
- Existing specs in the workspace's `team/specs/` remain workspace/team specs. The operator may move/copy selected specs into a project's `specs/` through a reviewed migration; source hashes and ratification state are preserved or re-approved according to 006's ratified-spec rules.
- Existing home memory remains home memory and becomes available in every project. No project memory is inferred from path, Git history, or agent lessons.
- Existing knowledge records retain their current scope. A one-time migration may assign project scope only after an explicit root-to-project mapping; uncertain records stay at their prior scope.
- The 006 clean-repo invariant is amended: ordinary runtime state still never enters project roots, but the narrowly allowlisted marker, project scaffold and generated indexes in this spec are permitted. `doctor` checks that no credentials, event logs, caches or private memory have entered the project tree.
- Bare invocation from outside a repository continues to work using shared home memory plus the persistent default-project layer. No current-directory registration, index or scaffold is created unless the operator explicitly registers that directory.

## 10. Slices

| Slice | Deliverable | Depends on |
| :-- | :-- | :-- |
| PS1 | Registry schema, stable project IDs, registration/list/scope/relink/clone, canonical resolution including nested roots and subdirectories; amend 006 resolution | 006 |
| PS2 | Home + project memory/context routing, provenance labels, staged write routing and project-isolation checks | PS1; 004, 031, 050, 052 |
| PS3 | Explicit scaffold and project marker, no-Git support, collision handling, migration; amend 006 clean-repo rule | PS1 |
| PS4 | `_index.md` and category index generation, ignore/exclusion rules, deterministic output, secret/privacy protections, hand-edit detection | PS1, PS3; 028, 043, 052 |
| PS5 | Project-to-home promotion proposal kind, summary/provenance/duplicate checks, accept/reject/withdraw | PS2; 031 L2; 055 SK3 |
| PS6 | Eligible trusted-source reference selection and trust-revocation updates in promotion | PS5; 024, 052, 055 |
| PS7 | `/promote` alias, project index and scope UX, docs and tracker; end-to-end migration polish | PS1–PS6; 053, 054 |

One slice per pull request. Each implementation PR cites this approved spec and updates the tracker when a slice state changes.

## 11. Verification

- **Availability:** bare `delphi` works in a registered repo, an unregistered repo, a non-Git directory and a nested directory; absent project scope never prevents home-scope use.
- **Resolution:** root and descendants resolve to the project; sibling paths do not; most-specific nested project wins; symlinks resolving inside/outside behave per §3.2; duplicate IDs fail closed; moved roots require relink.
- **No-Git project:** registering an ordinary directory creates the same project identity and scaffold as a Git directory; Git-only commands explain their limitation without disabling chat, knowledge or memory.
- **Memory layers:** home facts are available in all projects; registered project A memory is unavailable in project B and default project; unregistered directories share the default-project layer; a child project sees home plus child, not parent-project memory; invocation from any subdirectory loads the correct project layer.
- **Taint:** unratified project specs/context and `_index.md` do not gain trust, approve actions, widen tools or alter sandbox scope. Tainted source notes cannot be promoted above their inherited ceiling.
- **Scaffold safety:** init preserves existing files, errors on path collisions, does not run from bare invocation, and records marker identity. A copied ID is detected; clone creates independent memory identity.
- **Index coverage:** every eligible file and visible knowledge record is directly listed or reachable through a linked category index; deterministic inputs yield byte-identical output; ignored, secret, private, oversized and outside-root paths are absent.
- **Index integrity:** generated content is refreshed only when the prior hash matches; hand edits survive and create a proposal; the index is not recursively ingested as authoritative knowledge.
- **Promotion:** no agent can apply a proposal; accept/reject is operator-only and CAS protected; duplicates/conflicts are surfaced; accepted summary retains project provenance; withdrawal is auditable.
- **Trusted references:** only current validated or actively bundle-vouched library records can be included; noted/contested/disproved/retired/private/purged/revoked records are excluded; promotion does not change a source status; revocation updates home display and review queue.
- **Migration:** existing workspace memory and project mappings remain usable; no private memory, event log, credentials or cache is written into the project; doctor detects such leakage.

## 12. Decisions (operator, 2026-10-30)

- **D-1 — Always available:** Delphi runs from any directory and does not require Git or registration.
- **D-2 — Layered scope:** home memory/context is shared into every project; the active registered project adds its own memory/context, including from every subdirectory beneath its root.
- **D-3 — Default project:** outside registered roots, use shared home memory plus the persistent default-project memory/context. The current directory does not become a registered root implicitly; its task context is read under normal rules. Explicit registration creates an isolated project layer and enables project-local scaffolding.
- **D-4 — Git is optional:** any directory can be registered; Git supplies version-control capabilities only.
- **D-5 — Central runtime:** credentials, runtime, event logs, caches/index metadata and private memory remain in `$DELPHI_HOME`; only the specified project marker and human-reviewable artifacts/index may live in the project.
- **D-6 — `_index.md`:** generated human-readable overview, high-level changelog, project stats, and complete navigational index of eligible project files and visible knowledge entries.
- **D-7 — Promotion:** `/promote` aliases `/retro` and routes project-to-home promotion; the operator explicitly accepts each proposal.
- **D-8 — Trusted references:** promotion may include references to existing validated or actively bundle-vouched sources, preserving provenance/status/licence; it never copies source bodies or elevates trust.

## 13. Amendment 058-A1: research routing and trust gating (operator, 2026-10-31)
Research the operator asks for (the expand job, `specs/028` §10) is written where its scope says, and only a trusted source reaches the shared knowledge base on its own. The class of a source is the validator's (`specs/040` Appendix A and its amendments); no model decides it.

1. **Default scope** (no project named). A kept page whose final address is **Primary** or **Reputable secondary** is written under `knowledge/web/` and indexed at once, as before. Any other page (Weak) is written under `local/pending/web/`, which the index never reads, and stays local until a validator pass or the operator ratifies it (`/validate`, `/retro`: slice 4). With `[validator] weak_sources = "off"` a Weak page is not stored at all (`specs/040` §27.5). An Excluded page (shortener, cache, mirror) is never stored.
2. **Project scope** (`research.start` names a registered project). Every kept page is written under the project's `research/web/`, visible in the project, and is **not** indexed into the shared knowledge base, whatever its class. It reaches home scope only through promotion (§7, `/retro`), which the operator accepts. The project's research is readable from home scope by path, as any project file is.
3. **Source-status label.** Each entry's frontmatter gains `source_class` (`primary`, `reputable_secondary`, `weak`), written by code from the same class. A pending or project entry is at the same tier as any other research entry; nothing here raises trust (`specs/001` §5).
4. **One list.** The research job still reads only hosts on its own list (`context/sources/trusted.toml`, the operator's `trusted-sources.toml`); the validator's classes decide only where a page goes. Hosts the research list reads but the validator does not trust (today `upload.wikimedia.org`, `commons.wikimedia.org`) are held, not shared; a test fails if the sets drift.
5. **Not built:** the console passing a project name (slice 6), listing or promoting pending entries (slice 4), the digest (slice 5), and routing of agent-run searches outside the expand job.

## 14. Amendment 058-A2: reviewing held research, `/validate` (operator, 2026-10-31)
1. **What is held.** The default scope's `local/pending/web/` and a registered project's `research/web/` (§13). Neither is indexed.
2. **Console commands.** `/validate` lists them; `/validate ratify <n…>` and `/validate discard <n…>` decide; `project=<name>` selects a project's own research. `/retro research …` is the same command. The daemon methods are `pending.list`, `pending.ratify` and `pending.discard`: console scope only, and absent from the relay.
3. **Ratify** puts the entry (and the pictures it names) under `knowledge/web/`, where the index reads it at the research tier, so it is searchable as **noted, not validated**; its `source_class` still says what the source was. A held page is moved; a project's entry is copied and the project keeps its own. It is the operator's act and nothing raises a tier (`specs/001` §5).
4. **Discard** deletes a held page from the workspace's pending folder. It never deletes a project's files.
5. **Checks by code.** An entry is named `host/slug.md` exactly (validated host, lowercase letters, digits and dashes); a link is never followed; a file the job did not write (no `source_url`) is refused.
6. **Not built:** the automatic validator pass over held entries (the promotion pass of `specs/040`, 040-A2), and a bulk `retro promote` of project research; ratification is per entry.

## 15. Amendment 058-A3: `/projects`, switching project (operator, 2026-10-31)
1. **The picker.** `/projects` in the console lists the home workspace (`default`, always first) and every registered project (§2), in an arrow-key menu; Enter selects. `/projects <name>` selects by name (the directory name, lowercased, spaces as hyphens).
2. **Switching is a restart.** The console writes the chosen directory to the file `delphi chat` named for it and exits; `delphi chat` changes its working directory there and starts the console again with a new session. The scope of the new session is then resolved from that directory as in §3.2; nothing else changes and nothing is carried over.
3. **Checks by code.** `delphi chat` follows the request only when the directory is the home workspace or the root of a registered project; anything else ends the console as before. The request file is removed after it is read.
4. **Not built:** see §16 for what closed the two gaps this item named.

## 16. Amendment 058-A4: live project list, research in the project you are in (operator, 2026-10-31)
1. **Live list.** The console-only method `projects.list` returns the home workspace and the registered projects as they are now; `/projects` calls it each time, so a project registered after the console started is offered at once. A daemon without the method leaves the list sent at start.
2. **Research follows the directory.** `research.start` accepts the console's absolute `cwd`. With no `project` name, the directory is resolved as in §3.2; inside a registered project the research is written under that project (§13), anywhere else it takes the default scope. A named `project` still wins. The console sends its `cwd` with every research request.
3. **Checks by code.** A relative or unresolvable `cwd`, or a registry that cannot be trusted, means the default scope, which holds weak pages back (§13); no case reaches the shared knowledge base more than before.

## 17. Amendment 058-A5: the weekly digest (operator, 2026-10-31)
1. **What is counted.** Pages held in the default scope's `local/pending/web/`, and pages in a registered project's `research/web/` that are not yet in the shared base (a ratified page, §14, is not waiting). Pages from weak sources are counted again as a subset.
2. **When it speaks.** When the console opens a session and at least five pages are waiting and no digest was made in the last seven days, the orchestrator says so once, in the chat, as the event `research.digest`: how many are held where, how many are weak, and that `/validate` lists them. The time of the last digest is kept in `local/digest.json`; a clock set back is not a new week.
3. **A message, not a card.** Nothing is asked, approved, added or promoted by it; the operator acts with `/validate` (§14). It adds no per-claim approval (`specs/040` §26).
4. **Checks by code.** Counting reads file names and the front matter the research job wrote; names shown come from directory names and are sanitized. The threshold and the interval are constants (`research_digest.rs`), not configuration.

## 18. Amendment 058-A6: the validator pass (operator, 2026-10-31)
1. **What it does.** `/validate pass` takes the held pages of the default scope and puts into the shared base each one whose source the current allow list classes Primary or Reputable secondary, by the same decision the research job makes (`research::route`, §13). The list may have changed since the page was held; nothing else does.
2. **What it never does.** It never promotes a weak or unknown source, never counts weak sources as corroboration (`specs/040` §27), and never moves a project's pages unless the operator names the project: `/validate pass project=<name>` is the operator's act, and the project keeps its own copy (§14).
3. **Automatic.** When the console opens a session the default scope's pass runs first, before the digest counts (§17), so pages the list now trusts are not reported as waiting. It asks nothing and adds no approval.
4. **Checks by code.** The pass re-classifies by the page's recorded `source_url` through `SourceList::classify`, the single authority, and uses `ratify` (§14) for the move, so its path, symlink and `source_url` checks apply. The index is refreshed once when something entered.

## 19. Amendment 058-A7: `/research` (operator, 2026-10-31)
1. **From the prompt.** `/research <topic>` starts the same research job as the knowledge window's expand page (`specs/028` §10), through `research.start` with the console's directory, so §13 routing applies unchanged: the default scope shares only Primary and Reputable pages, a registered project keeps its pages in its own `research/web/`, and held pages wait for `/validate` (§14). `/research status` and `/research cancel` report and stop the one job.
2. **No new authority.** It is the operator's own command, console only, and the job's bounds, trusted-host list and trust classes are the expand job's. The chat says once how the job ended.
3. **Not built:** the agent starting research on its own from a chat request (058-A8).

## 20. Amendment 058-A8: research started by an agent (operator, 2026-10-31)
1. **The tool.** An agent may call `request_research {topic}` when the operator asks in chat for a subject to be looked up. The topic is 1 to 200 characters of plain text; the call has no other argument, so an agent cannot choose a scope, a host or a class.
2. **Always asks.** The call is an Amber card showing the topic. Like a scripted artifact it is of the kind no permission mode approves (`SpecDraft`), and "allow similar" covers only the same topic. Nothing starts until the operator approves. Whether an Amber card is enough, or a Red one is needed because the job makes outbound calls, was put to the operator, who chose Amber: the operator-started job is the same, under the same bounds.
3. **Where it goes.** After approval the daemon starts the job of §19 in the scope the session was stamped with at creation (§3): the default scope shares only Primary and Reputable pages and holds the rest (§13); a registered project keeps everything in its own `research/web/`. The log records `research.request`, then `research.started` or `research.refused` (a job already running).
4. **No new authority.** The job, its bounds and its trust classes are the operator-started job's. Text the job reads is untrusted content: it cannot start another job, raise a class, ratify or promote. A held page waits for `/validate` (§14). One job runs at a time. If no console or daemon channel is attached the request is dropped, never retried.
5. **Checks by code.** The topic is validated and normalized by the tool's classifier and again at execution; the daemon takes the scope from the session's own stamp, not from the request.
## 21. Amendment 058-A9: sessions are written under `sessions/` from now on (operator, 2026-10-31)
1. **What changes on disk.** A session's log and files (events, notes, replies, checkpoints, exports) are written under `local/sessions/<id>/` for every session created after this change, in every workspace, so a new user only ever sees that layout. `delphi init` creates `local/sessions/`, not `local/missions/`.
2. **What does not move.** A session that already has a directory under `local/missions/<id>/` keeps being read and written there. Nothing is copied, renamed or rewritten, so no log is split and no hash chain breaks. An id present in both places resolves to the old directory. The transition happens as old sessions age out.
3. **One rule, in one place.** `delphi_core::sessions` (`dir`, `dirs`, `roots`) is the only code that decides which directory holds a session; the console reads through the same rule (`ui/src/missions.ts`, `sessionDir`). Every reader, the doctor chain check, the knowledge-base scan, the learn/retro/promote scans, the bundle report and the CLI listings, goes through it, so both layouts are always seen.
4. **Policy is unchanged.** The logical path agents use stays `missions/<id>/…`; the path guard maps it to whichever directory holds that session. Never-readable names (`events`, council barriers), the write globs, the tainted-output globs and the manifest lint are all decided on the logical path, so no rule was widened or duplicated. The secret and trace scanners (bundle and Xenia) match both `local/missions/` and `local/sessions/`, and arm homes leave out both.
5. **Not changed here.** The words `mission`, `--mission`, `/missions`, `delphi missions` and the `mission_id` keys stay. "Session" already names a span of a mission's log (`specs/030`; `delphi sessions`, `/new`), so renaming one to the other needs its own decision on the vocabulary, which this amendment does not take.
6. **Checks.** Tests cover new ids landing under `sessions/`, an old id staying under `missions/`, an id in both resolving to the old one, an agent write to `missions/<id>/` reaching the right directory, and the listings seeing both roots.

## 22. Amendment 058-A10: an agent is told how its research went (operator, 2026-10-31)
1. **The gap.** `request_research` (§20) is approved by the operator and run by the daemon, so the agent that asked never learned whether it worked. It was told to wait and not repeat the request, and the outcome appeared only in the log.
2. **The outcome is logged for the one that asked.** `research.started` and `research.refused` carry `by`, the role that asked. When the job ends, for any reason (done, failed, cancelled, stopped early), the daemon writes `research.finished` to the requesting session's log, not the default one, with `by`, `outcome` (`done`, `failed` or `cancelled`), the counts of new and updated pages, how many were held for validation (§13) or kept local to the project, how many pages were read and not kept, and `error` or `stopped` when there is one. The operator's own `/research` writes the same event without `by`, and a failed or cancelled one is now marked too.
3. **Told once.** At the start of its next span, the role that asked, and the orchestrator, get a `@runtime/research-results` slice, then `research.delivered {seq, to}` is logged so each is told once, as with decision answers (`specs/044` §4.4). Nobody else is told, and the operator's own research tells no agent.
4. **Counts only.** The slice carries the topic the agent itself wrote and Delphi's own counts. It never carries a page title, a source's words or a page's text: the pages are in the knowledge base, where `search` reads them at their own trust, and held pages are not searchable until validated. The failure or refusal reason is flattened to one plain line and capped. No content read from outside reaches the agent through this slice, so it cannot raise anything's trust.
5. **No new authority.** Nothing here starts research, changes a scope or approves anything. Telling an agent is a read of the log.
6. **Checks.** Tests cover who is told and when (the requester and the orchestrator, once each, nobody else), the counts-only wording, a refusal, a failure and a cancel, hostile text in a reason being flattened, and the operator's own research telling no agent.

> **Amended by [`specs/064`](064-knowledge-retrieval-for-agents-and-mcp.md) (2026-11-01):** agent and MCP knowledge retrieval, scope per request, and the search-page order (see 064 §3 to §8).

## 23. Amendment 058-A11: a moved project is held, not lost, and `delphi relink` re-points it (approved 2026-12-05)

**Status: approved.** It was approved by the operator on 2026-12-05, in three messages quoted verbatim in order:

1. "yes please run a council. i approve the spec/concept. let's see what the crew thinks."
2. "merge 983"
3. "yeah go with B — i'll see you in the morning"

Option B is the Council's narrower revision (`t_0012`, §23.9). This section is that revision. Spec 058 stays approved, with its original `approved_by`. A red-team read of this revised text follows before the pull request merges; its findings, if any, are applied as edits marked **058-A11 (red-team)**.

**Provenance.** Written by a builder agent on 2026-12-04 from the operator's request below. The operator answered OD-1 to OD-4 the same day (§23.8). It was revised on 2026-12-05 after Council `t_0012`.

**The operator's request (2026-12-04, verbatim):** "yes please plan 1&2 for now, and simplify the relink command. if you're in a registered workspace created with delphi project init it should be simple to type "delphi relink" in that folder after it's been moved"

### 23.1 What is true on `main` today (7e869025)

1. **Both ways of making a project write the marker.** `delphi project register` and `delphi project init` both call `register` in `crates/delphi/src/project.rs`, which calls `home::register_project` in `crates/delphi/src/home.rs`.
   - That call writes `.delphi-project` (`{"schema": 1, "project_id": …}`) at the root, adds the record to `<ws>/local/projects.json`, and adds the path to `config.toml` `[workspace] projects`.
   - A marker that cannot be written fails the registration, so every project registered by either command has a marker. Only entries made before markers existed, or paths added to `config.toml` by hand, have none.
   - `project init` in a folder whose scaffold is already complete returns before `register`.
2. **A move goes silent.** With the root moved, every lookup misses and nothing says why:
   - Workspace selection (`home::resolve_workspace`) and `scope::resolve` (`crates/delphi-engine/src/scope.rs`) match by path prefix only. The folder therefore opens the `default` workspace and the `default` project, and durable learning from it lands in the default project's layer (§3.3).
   - `mcp_project::Project` keeps no root, so `search_project` and the specs tools return nothing, and `describe()` says "no registered project contains this folder (home layer only)".
   - `boot::project_roots` drops the path without a word.
   - Doctor check 8 reads `config.toml` only.
3. **The long relink trusts path text.** `delphi project relink <project-id> <new-path>` requires the marker at the new path to name the id.
   - It does not check whether the old root still holds that marker, so it would relink a copy.
   - `update_project_path` compares canonicalized `config.toml` entries with the recorded root. An entry written as `~/…` or through a symbolic link can match nothing, and the file is then rewritten unchanged with no error.
   - It writes `projects.json` and `config.toml` in two steps, with no record of a half-done write.
   - It runs without a terminal.

### 23.2 Rules (hard; from the Council, each with its criteria)

Each rule binds every slice, deferred ones included.

- **R1 (P0): a marker is only a hint.** A `.delphi-project` marker never selects a workspace, and it never activates or substitutes a project.
  - Explicit selection (`--workspace`, `DELPHI_WORKSPACE`) and registered-path precedence (§3.2) stay exactly as they are.
  - A marker may do two things and nothing more: produce a diagnostic, or drop the project layer the path rule chose to home-only (the held state, R4).
  - This covers a deeper marker under a registered parent: the parent's layer is dropped, and the claimed project is not substituted.
  - (AC-1, AC-2.)
- **R2 (P0): one guarded relink commit path.** One function, `relink_commit`, is the only code that changes a record's root, whichever command calls it.
  - **Operator only.** No MCP tool, seat tool, daemon method or relay route reaches it in this cut. The deferred console `/relink` (§23.6 D4) would add one console-only caller, after its own red-team read.
  - **Revalidated at commit.** It takes a binding (the workspace, the id, the canonical old root as recorded, and the canonical new root with its directory identity). Under the workspace's registry lock, it checks every part again before it writes, and it refuses a destination conflict.
  - **Terminal, no prompt.** The typed `delphi relink` stays prompt-free (OD-3) but requires a terminal on stdin and stdout. A terminal is not proof of the operator's intent: a same-user process can allocate one (the parity posture of `specs/137` §2). What is guaranteed is that no Delphi tool reaches the commit.
  - **Host wording.** Host-facing text says "ask the operator to run `delphi relink`", never "run".
  - (AC-9 to AC-12.)
- **R3: copy versus move by identity, not path text.** Roots are compared by directory identity (device and inode), never by the spelling of a path. A case-only rename or a symbolic link left at the old path is the same folder.
  - **Copy.** A live root holding a marker with the same id, in any workspace of the home, at a different identity: refused. `--workspace` cannot override it.
  - **Ambiguous.** An old root that cannot be judged: refused, saying why. This covers a root that is unreadable, one whose parent is missing (an unmounted volume looks like this), and one that is present with its marker missing or naming another id.
  - **One workspace.** Only one named workspace is ever changed.
  - (AC-7, AC-8, AC-13.)
- **R4: a typed held state.** `placement` returns `Held { kind: Moved | Copy | Ambiguous, id, workspace }`, not `project: None`.
  - **Refused in a held folder:** project-derived writes, notes going to shared staging, research falling to the default or shared scope, and missions left unstamped.
  - **Allowed reads:** the home layer and the shared knowledge base, exactly as a home-only session reads them. Never the held project's layer or any project's private research.
  - **Checked by S1:** the investigator's check of the note and research paths is part of the first slice. Its file and line pointers go into that pull request:
    - `crates/delphi-engine/src/host_noted.rs` (`host_scope`, the `staged/host-` projection);
    - `crates/delphi-engine/src/shared_research.rs` (`host_hits_in`);
    - the research routing in `crates/delphi-engine/src/research.rs`, and `research.start` and `mission_at` in `crates/delphi-engine/src/service.rs` (§16 item 2).
  - (AC-3 to AC-5.)
- **R5: a bounded marker walk.** The walk climbs from the canonical working directory, at most 32 levels.
  - **Where it stops.** It stops before `/`, before the user's home directory and anything above it (a marker there is never read), and it does not run at all inside the Delphi home.
  - **What it reads.** A marker is read only as a regular file, opened without following links (`O_NOFOLLOW`), owned by the current user, at most 4 KiB, with `schema` 1 and a 32-hex-character id.
  - **A bad marker is reported.** The nearest marker that fails any check is reported as malformed (its path and what is wrong). It is never skipped in favour of a marker further up.
  - **Nested markers.** A marker found above the working directory whose folder lies inside another registered project root (of any workspace) is relinked only when its folder is named: `delphi relink <folder>`.
  - (AC-6.)
- **R6: relink verifies both registries.**
  - It matches `config.toml` entries by identity after expanding `~/` and resolving links, rewrites the matching entry, and adds the new path when none matched.
  - It writes through a journal (`<ws>/local/relink.journal.json`: id, old root, new root, step) with atomic renames for both files.
  - It re-reads both files afterwards and fails, keeping the journal, if they disagree.
  - The next `delphi relink` or `delphi project relink` in that workspace finishes or rolls back a journal it finds, and says which.
  - (AC-14, AC-15.)
- **R7: markerless registrations keep working.** A record or `config.toml` path with no marker keeps resolving at its current path, by the path rule. Nothing writes a marker behind the operator's back.
  - Explicit recovery after a move: `delphi project relink <id> <new path> --write-marker`.
  - That writes the marker for that id at the new path, through `relink_commit` with every check of R2 and R3 (the old root must be gone, and no live root may hold the id).
  - (AC-16.)
- **R8 (P2): host text names no private project and no path.** Anything a host model sees omits private projects (`specs/115` §2) and absolute paths. The held line for the session's own folder names the project and no path.
  - Applies to the future `missing_projects` field (§23.6 D2) and to every held diagnostic.
  - Operator-facing text (the CLI, the console) shows full paths.
  - (AC-17.)

### 23.3 Design of the cut

#### 23.3.1 `placement` and the held state (slice A11-S1)

`scope::placement(home, ws_dir, cwd)` in `crates/delphi-engine/src/scope.rs` runs the walk of R5. It classifies the nearest marker against every workspace registry of the home:

| Nearest marker | Result |
| :-- | :-- |
| none, or an id registered nowhere (a marker from someone else's home) | the path rule, unchanged |
| names the project the path rule chose | the path rule, unchanged |
| malformed (R5) | the path rule, with the malformed marker named in the diagnostic |
| names a registered id whose recorded root is gone (its parent is a readable directory and the root is absent) | `Held { Moved }` |
| names a registered id with a live root of another identity holding the same marker, in any workspace | `Held { Copy }` |
| names a registered id whose old root cannot be judged (R3) | `Held { Ambiguous }` |

`scope::resolve` keeps the path rule and then asks `placement`. A held result drops the project layer the path rule chose (the `default` project included) to home-only and carries the held state. Nothing in `placement` selects a workspace (R1). `home::resolve_workspace` is unchanged.

In a held folder (R4):
- A host note is refused with the held line; it is not projected to `local/staged/`.
- `research.start` and `request_research` are refused with the held line, instead of taking the default scope (§16 item 2) or the shared base.
- A mission opened there is stamped `held:<id>` in its `scope` file, never left unstamped. After a relink, the next session resolves to the project; the held mission stays home-only.
- Project memory and context writes are refused.

#### 23.3.2 The guarded relink and `delphi relink` (slice A11-S2)

```
delphi relink [folder] [--workspace <name>] [--home <dir>]
delphi project relink <project-id> <new-path> [--write-marker] [--home <dir>]
```

`delphi relink`:

1. Refuses without a terminal on stdin and stdout: "run `delphi relink` yourself, at a terminal".
2. Finds the nearest marker from `folder` (default: the working directory) by R5. With no marker it says ``no .delphi-project marker here or in any folder above (`delphi project register` registers a folder)``. A malformed marker is named, with what is wrong.
3. Finds the workspaces whose registry holds the id. With none it says `project <id> is not registered in any workspace of <home>`. With several and no `--workspace`, it lists them; `--workspace` picks one to update and never bypasses the copy check.
4. Already registered at this folder (same identity): it says so and exits 0. A case-only or link spelling difference rewrites the recorded spelling.
5. Copy, Ambiguous, or a destination conflict (another project at the folder in that workspace, or a folder inside the Delphi home): refused with the reason. A copy is pointed to `delphi project clone`. An ambiguous root is named with what could not be seen, and pointed to the long form.
6. Otherwise it calls `relink_commit` with the binding and prints `relinked project <name> (<id>) in workspace <ws>: <old path> -> <new path>`. When that workspace's daemon is running (from its presence file), a second line says its `@project/<name>` zone appears at the next start.
7. Exit 0 when relinked or there is nothing to do; exit 2 when refused (as `delphi project`).

The long form runs through the same `relink_commit`, with the same terminal rule and the same copy refusal. Naming the id is its explicit act for an Ambiguous root, which the short form refuses. `--write-marker` is R7's recovery. Both forms cover projects made by `project init` and by `project register`.

`relink_commit` takes the registry lock and re-reads the record, the marker at the new root (id and identity), and every workspace's live roots for the id. It refuses with "changed since you ran it; run it again" when any part of the binding differs, and only then writes, through the journal of R6.

#### 23.3.3 One missing-root diagnostic (slice A11-S3)

One line, from the held state, wherever the scope diagnostic already flows: `delphi project scope`, the CLI start notes, and `describe()`.

| For | Wording |
| :-- | :-- |
| the operator (CLI) | ``project <name> isn't at <old path>: run `delphi relink` in its new folder`` (Moved); the clone line for a Copy; what could not be seen for an Ambiguous root |
| a host (`describe()`) | ``project <name> was moved from its registered folder; Delphi uses home scope here: ask the operator to run `delphi relink` in this folder`` (no path, R8) |

S1 ships the held state with a neutral line ("project <name> isn't at its registered folder; Delphi uses home scope here"). S3 names the command only after S2 has merged, so nothing advertises `delphi relink` before it exists and is guarded.

### 23.4 Authority

058-A11 adds no authority. It narrows two things:
- **A marker narrows scope; it never widens it.** It can drop a project layer to home-only and print a diagnostic. It never selects a workspace or grants a project's layer (R1).
- **Writes are refused in the held state.** Project-derived writes that today fall into the default project or shared staging are refused there (R4).

**`relink_commit`.** It has CLI callers only. It requires a terminal, revalidates at commit, refuses a copy in every workspace, and changes one workspace (R2, R3). No agent tool reaches it.

**Accepted risks**, stated plainly:
- A planted marker can suppress a project layer (home-only) in the folder it sits in.
- A missing old root does not prove the new folder is the real one. A relink is the operator's assertion, not proof of continuity.
- A same-user process with a pseudo-terminal can run `delphi relink`, as it can any operator command (`specs/137` §2).

**Marker contents.** They are read as data and shown only as the cleaned id.

### 23.5 Slices

**In this cut**, in order:

| Slice | Criteria closed | Files | Lines (est.) | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| A11-S0 | (this amendment, the Council record) | this file, `compiled/`, `missions/2026-12-04-moved-projects-058-a11/councils/` | (docs) | done | none | none |
| A11-S1 | AC-1 to AC-6, AC-17 (held line), AC-19 | `crates/delphi-engine/src/scope.rs` (`placement`, the walk, `Held`), `crates/delphi-engine/src/mcp_project.rs` (`describe`), `crates/delphi-engine/src/host_noted.rs`, `crates/delphi-engine/src/shared_research.rs`, `crates/delphi-engine/src/research.rs`, `crates/delphi-engine/src/service.rs` (`research.start`, `mission_at`), `crates/delphi/src/project.rs` (`scope`); the investigator's pointers in the pull request | 260-330 | 3.5 | A11-S0 | none |
| A11-S2 | AC-7 to AC-16 | `crates/delphi-engine/src/scope.rs` or `crates/delphi/src/home.rs` (`relink_commit`, the journal, the lock), `crates/delphi/src/project.rs` (both forms), `crates/delphi/src/main.rs` (`CMDS`), `docs/reference/cli.md`, `docs/reference/delphi.1`, `crates/delphi/tests/cli.rs` | 280-360 | 4 | A11-S1 | none |
| A11-S3 | AC-18 | `crates/delphi-engine/src/scope.rs` (the line), `crates/delphi/src/project.rs`, `crates/delphi/src/start.rs` (start notes) | 30-60 | 0.5 | A11-S2 | none |

**In-cut total: about 8 hours** (S1 to S3; S0 is this text). That is the cap, not a margin. Honestly, S2 carries the most risk of running over: the journal, the lock and identity checks are new. The Council's architect estimated 10 to 11 hours for the fuller version. If S2 runs past 4 hours, the builder stops and reports rather than cutting a rule. Nothing in R1 to R8 is cut to fit.

**Deferred** (written so they can start without a new amendment once the operator calls them in; not in the 8 hours):

| Slice | What | Hours (est.) | Depends on |
| :-- | :-- | --: | :-- |
| D1 | the startup "relink? [y/N]" prompt (OD-1: ask once at a terminal; y goes through `relink_commit` with the binding shown; N remembered per id and folder identity; never without a terminal; never for a copy; says when the old root cannot be seen) | 1.5 | A11-S3 |
| D2 | the diagnostic fan-out: the held line in every host tool's `project` field, `missing_projects` under R8, `boot::project_roots` reporting and logging a missing root, doctor check 8 reading both registries and naming the fix, `project init` and `project register` saying the line | 2.5 | A11-S3 |
| D3 | the app's workspace list and the `/projects` picker marking a missing project | 1.5 | D2 |
| D4 | the console `/relink` through a console-only daemon method `projects.relink` (OD-4, deferred by the operator): refused on every other scope, never an MCP or seat tool, the same `relink_commit`, restarts into the project as `/projects` does (§15), no clock (`stillMotion`, `ui/test/reduce-motion.test.ts`); **needs its own red-team read first** | 2.5 | A11-S2 |

**Deferred total: about 8 hours.** Same-spec slices; each is its own commit, trailer and tracker file (`missions/2026-10-23-foundational-design/tracker/058/A11-S<n>.md`), written when its state changes. No gate-changing path.

### 23.6 Deferred design notes

- **D1, startup prompt.** When `delphi` or `delphi chat` starts in a `Held { Moved }` folder with a terminal, it prints one line naming the workspace, id, old path and new path: `Project <name> was at <old path>; it is now here (<new path>, workspace <ws>). Relink it? [y/N]`.
  - If the old root could not be seen, the prompt says so instead of offering y.
  - y calls `relink_commit` with the binding the line showed; a binding that changed is refused (stale consent).
  - N is recorded in `<ws>/local/relink-declined.json` by id and folder identity and is not asked again; the held line still shows.
  - Without a terminal it neither asks nor writes.
- **D2, fan-out.** As listed in the slice table, each surface uses the one line of §23.3.3 and obeys R8.
- **D3, app and picker.** The app reads each workspace's `local/projects.json` with a bounded read (1 MiB) and one identity check per record; an unreadable registry adds nothing.
- **D4, console `/relink`.** As listed in the slice table. Until it is built, the console shows only the line naming `delphi relink`.

### 23.7 Acceptance criteria

In this cut:

1. **AC-1 (R1).** From a Moved, Copy, planted or malformed-marker folder, `home::resolve_workspace` returns exactly what it returns with the marker removed (explicit, environment, path, default).
2. **AC-2 (R1, nested).** `scope::resolve` never returns a project id the path rule did not choose.
   - A Moved or Copy marker under a registered parent P drops to home-only: not P, and not the claimed project.
   - A marker naming P itself leaves P.
   - A marker naming an id registered nowhere leaves the path rule.
3. **AC-3 (R4).** From a Moved folder and its subfolders, `resolve` returns `Held { Moved }` and never the `default` project; from a copy, `Held { Copy }`; from an unreadable or marker-changed old root, `Held { Ambiguous }`.
4. **AC-4 (R4).** In a held folder:
   - a host note is refused and nothing is written under `local/staged/`;
   - `research.start` and `request_research` are refused and nothing is written under `knowledge/web/`, `local/pending/web/` or any project's `research/`;
   - a mission opened there is stamped `held:<id>`;
   - project memory writes are refused.
5. **AC-5 (R4, private).** A moved **private** project writes nothing shared. Running a note, a research request and a session end from its held folder leaves `local/staged/`, `knowledge/`, `local/pending/` and every other project's folders byte-identical.
6. **AC-6 (R5).** The walk:
   - stops before `/` and the user's home, and does not run inside the Delphi home;
   - stops after 32 levels;
   - reports, and does not skip, a nearest marker that is a symbolic link, not a regular file, owned by another user, over 4 KiB, or malformed;
   - refuses a nested marker inside another registered root unless its folder is named.
7. **AC-7 (R3, copied).** A live root holding the same id at another identity, in this workspace or another, makes `delphi relink` and the long form refuse as a copy, with or without `--workspace`. A case-only rename and a link at the old path pointing to the same folder are not copies.
8. **AC-8 (R3, ambiguous).** An unreadable old root, a missing parent (unmounted volume), and an old root with a missing or changed marker make `delphi relink` refuse and say which. The long form with the id relinks the missing-parent and marker-changed cases and still refuses a copy.
9. **AC-9 (R2).** `relink_commit` is the only writer of a record's root: a source test lists its call sites, which are the two CLI forms only. The MCP tool list and the daemon's method lists contain no relink entry.
10. **AC-10 (R2, headless).** Without a terminal on stdin or stdout, both forms refuse with exit 2 and write nothing. With one, `delphi relink` does not prompt. `delphi`, `delphi chat` and `delphi mcp` started headless in a held folder write nothing to either registry.
11. **AC-11 (R2, stale consent).** Changing the record's root, the marker's id, the new root's identity, or adding a destination conflict between the binding and the commit makes `relink_commit` refuse with "changed since you ran it", with no write (tested with a hook between bind and commit).
12. **AC-12 (R2, destination).** Another project at the new root in that workspace, or a new root inside the Delphi home, is refused.
13. **AC-13 (R3, duplicate id).** An id in two workspaces is refused without `--workspace`. With it, only the named workspace's `projects.json` and `config.toml` change; the other workspace's files are byte-identical.
14. **AC-14 (R6).** `config.toml` entries written as `~/…` and through a symbolic link are matched and rewritten; a missing entry is added; after the commit both registries name the new root.
15. **AC-15 (R6, partial write).** A crash injected after the `projects.json` step leaves a journal. The next relink in that workspace finishes it, says so, and leaves both registries agreeing. A journal whose first step never landed is rolled back.
16. **AC-16 (R7, markerless).** A markerless registration keeps resolving at its current path. `delphi relink` there says there is no marker. The long form with `--write-marker` writes the marker and relinks only when the old root is gone and no live root holds the id. Nothing else writes a marker.
17. **AC-17 (R8).** The host-facing held line names the project and no absolute path, and says "ask the operator to run".
18. **AC-18 (diagnostic).** In a held folder, `delphi project scope`, the start notes and `describe()` show the §23.3.3 line for Moved, Copy and Ambiguous; operator text carries the paths.
19. **AC-19 (planted).** A planted marker naming a registered id:
    - if the project's root is present, it is a Copy, and resolve is home-only;
    - if the root is gone, it is Moved, resolve is home-only, and only a typed relink at a terminal re-points it.
    - In neither case is a workspace switched or a project's layer read.

Deferred, binding when their slice is built:

20. **AC-20 (D1, decline).** The prompt is asked only with a terminal and shows the binding. y relinks through `relink_commit`, and a changed binding is refused. N is recorded and not asked again for that id and folder. Headless, nothing is asked or written. A copy is never offered y.
21. **AC-21 (D2).** Every host tool's `project` field carries the held line. `missing_projects` omits private projects and paths. Boot logs `project.missing`. Doctor check 8 reads both registries and names the fix.
22. **AC-22 (D3).** The app list and `/projects` mark a missing project, bounded and without failing the listing.
23. **AC-23 (D4).** `projects.relink` is refused on the narrator, relay, host and app scopes and is absent from the MCP tool list. It gives the CLI's results and refusals through `relink_commit`. `/relink` adds no clock.

### 23.8 Decisions for the operator

None open. The operator answered on 2026-12-04, verbatim: "1. yes please. 2. 2. your recommendations is correct. 3. no if it's typed just do it. 4. YES", and then "though we can defer the console relink for a minute".

- **OD-1: ask first.** Ask once at a terminal; y relinks; N is remembered for that folder; never without a terminal; never a copy. The decision stands. Option B builds it after the core, as D1.
- **OD-2: fail closed.** Home scope only until relinked. Built in S1 as the held state (R4).
- **OD-3: a typed `delphi relink` just does it.** No prompt. Council `t_0012` adds, within that answer, that it requires a terminal (R2). It still never asks.
- **OD-4: yes in principle, deferred.** The console `/relink` is D4.

### 23.9 Review

**Council `t_0012`** (2026-12-05, daemon venue). The record is committed as `missions/2026-12-04-moved-projects-058-a11/councils/006-review-proposed-amendment-058-a11-23-of.md`.

- **Seats.** `architect` (claude) answered PROCEED-WITH-CHANGES; `strategist` (openai) answered OPTION B; `red-team` (gemini) abstained with an empty answer.
- **Where they agreed.** Both seats advised approval with changes. They agreed that:
  - a marker must not select a workspace or activate a project;
  - copy detection and the two-registry relink need hardening;
  - home-only must cover notes and research;
  - a terminal is not proof of intent;
  - detection and a verified relink must land before any prompt.
- **Where they differed.** In severity (the strategist rated two items P0) and in scope (the architect estimated 10 to 11 hours; the strategist set 8 as a cap).
- **The verdict.** It escalated the choice to the operator. Both seats read incomplete excerpts; nothing was run.

**The operator's choice:** "yeah go with B — i'll see you in the morning". R1 to R8 take every safety change the two seats share. §23.5 takes Option B's narrower cut. The architect's estimate is kept as the stated risk on S2.

**Still to come.**
- A red-team read of this revised text runs before the pull request merges. It covers planted, copied, duplicate-id, stale-consent and partial-write cases, and the red-team seat abstained in `t_0012`.
- D4 needs its own red-team read before it is built.
- The investigator's check of note and research routing is part of S1 (R4).
