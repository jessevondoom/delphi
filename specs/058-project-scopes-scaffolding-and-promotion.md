---
id: spec-058-project-scopes-scaffolding-and-promotion
title: "058: Project scopes, scaffolding, indexes and promotion to shared memory"
author: architect
timestamp: 2026-10-30T00:00:00Z
status: approved   # approved and ratified by the operator on 2026-10-30; this spec is the explicit authorization to amend the project-clean rule in 006
approved_by: operator (2026-10-30)   # amendment 058-A11 (§23): operator 2026-12-05, "i approve the spec/concept"; "merge 983"; "yeah go with B"; amendment 058-A12 (§24, revision 3b): operator 2026-12-15, "yes to both of your recommendations and 058-A12 is approved now. S1 can ship first."
reviewed_by: [council:t_0012, council:t_0001]   # 058-A12: daemon Council t_0001 of session host-7c197921d47b8a0f on revision 1, record committed as missions/host-7c197921d47b8a0f/councils/001-follow-daedalus-project-layer-recommenda.md; plus the cross-family red-team read ask_family t_0002 (gemini-4-carbon-medium) on revision 2, folded in §24.8 (no committed record: specs/153 R1). Amendment 058-A11 only: daemon Council of session host-0d4e33d74b032f73, 2026-12-05, record committed as missions/2026-12-04-moved-projects-058-a11/councils/006-review-proposed-amendment-058-a11-23-of.md
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: user_ratified
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec, project, scopes, memory, context, index, promotion, onboarding]
---

# Spec 058: Project scopes, scaffolding, indexes and promotion to shared memory

> Approved and ratified by the operator on 2026-10-30. This spec refines workspace resolution and the project clean-repo rule in [`specs/006`](006-installer-and-updater.md), extends the scope routing in [`specs/004`](004-memory-and-coaching.md), and defines project-to-home promotion alongside [`specs/031`](031-layered-learning-and-training-mode.md), [`specs/052`](052-knowledge-status-capture-on-contact-and-the-digest.md) and [`specs/055`](055-the-central-library-sources-claims-and-pages.md). It does not change approval tiers, taint, source status, or the rule that content cannot grant itself authority.

> **Amendment 058-A11 (§23) is approved** by the operator on 2026-12-05 ("yes please run a council. i approve the spec/concept. let's see what the crew thinks."; "merge 983"; "yeah go with B — i'll see you in the morning"). It covers a project whose folder was moved. A `.delphi-project` marker becomes a hint that can hold the folder at home scope and never select a workspace or project. One guarded `delphi relink` re-points it. The first cut is Council `t_0012`'s Option B, with the red-team read's edits folded in (§23.9).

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

- **Decision:** the console-only compare-and-swap acceptance stays the control; no Red card is added. It was verified before being kept: (a) `delphi retro show`/`accept` print the full summary that would land in `local/promoted/` and then ask for a typed yes at a terminal, and `retro.promotions` returns the same summary with the `version` that `retro.accept` requires; (b) `retro.accept` is console-scope only (a relay or narrator seat is refused), and acceptance is bound to a hash of the summary, the records' hashes and the home version, so a changed proposal is `stale_proposal`. Had either failed, acceptance would need a Red card whose payload is the summary text. *Note (`specs/137` §2, slice W):* the typed yes and console scope are a **broker boundary** for an agent that has only Delphi's tools (no Delphi tool accepts a promotion) and a **confirmation** against a process with the operator's own reach, which can open a terminal or a console as the operator does. The hash binding and the source floor guard against a mistake and a changed proposal; they are not a defence against such a process (GOVERNANCE §5.13).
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
2. **Console commands.** `/validate` lists them; `/validate ratify <n…>` and `/validate discard <n…>` decide; `project=<name>` selects a project's own research. `/retro research …` is the same command. The daemon methods are `pending.list`, `pending.ratify` and `pending.discard`: console scope only, and absent from the relay. *Note (`specs/137` §2, slice W):* console scope is a **broker boundary** for agents with only Delphi's tools and a **confirmation** against a process with the operator's own reach (GOVERNANCE §5.13).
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

Option B is the Council's narrower revision (`t_0012`, §23.9). This section is that revision, with the red-team read's P1, P2 and P3 edits folded in (§23.9). Spec 058 stays approved, with its original `approved_by`.

**Provenance.** Written by a builder agent on 2026-12-04 from the operator's request below. The operator answered OD-1 to OD-4 the same day (§23.8). It was revised on 2026-12-05 after Council `t_0012`, and again after the red-team read of head `abfc1f01`.

**The operator's request (2026-12-04, verbatim):** "yes please plan 1&2 for now, and simplify the relink command. if you're in a registered workspace created with delphi project init it should be simple to type "delphi relink" in that folder after it's been moved"

### 23.1 What is true on `main` today (7e869025)

1. **Registration is two unguarded steps.**
   - `home::register_project` (`crates/delphi/src/home.rs`) writes `.delphi-project` and the record in `<ws>/local/projects.json`. It does not touch `config.toml`.
   - `project::register` (`crates/delphi/src/project.rs`) then calls `home::add_project_path` to add the path to `config.toml` `[workspace] projects`. That second step is not rolled back when it fails: the same partial-write problem the relink has.
   - `project init` calls the same `register` (and returns before it when the scaffold is already complete).
   - No writer of either file takes a lock: `set_project_private`, `register_project`, `relink_project`, `clone_project` and `add_project_path` all read, change and write.
2. **Not every registration has a marker.**
   - A new registration writes one, and a marker that cannot be written fails it.
   - Registering a root that already has a record but no marker returns that record early, without writing a marker.
   - Entries made before markers existed, and paths added to `config.toml` by hand, have none.
   - So the marker-only resolution of §3.1 ("path-based resolution still works for that registration") remains the rule for markerless projects.
3. **Marker reads and writes follow links.**
   - `register_project` checks `marker.exists()` and writes with `fs::write`, which follows a symbolic link: a dangling `.delphi-project` link is written through.
   - `clone_project` rewrites the marker in place with `fs::write`, so a hardlinked marker also changes the original project's marker.
4. **A move goes silent.**
   - Workspace selection (`home::resolve_workspace`) and `scope::resolve` (`crates/delphi-engine/src/scope.rs`) match by path prefix only. The folder therefore opens the `default` workspace and the `default` project, and durable learning lands in the default project's layer (§3.3).
   - `mcp_project::Project::describe()` prints a scope diagnostic as "no project scope: …", or "no registered project contains this folder (home layer only)".
   - `boot::project_roots` drops the path without a word.
   - Doctor check 8 (`crates/delphi/src/doctor.rs`) already warns "registered project path does not exist" for a missing `config.toml` path. It does not read `projects.json`, and it names no fix.
5. **A mission's stamp outranks its folder.**
   - `host_noted::host_scope` returns the mission's stamped scope (`scope::mission_scope`) whenever the mission directory exists, so a session stamped with project X before a move keeps reading and writing X's layer from anywhere.
   - `mission_scope` parses the stamp with `ProjectId::parse` and returns `None` for anything it cannot parse or that is not registered. A `None` scope's host notes are projected under the shared `staged/host-`.
6. **The long relink trusts path text.**
   - `delphi project relink <project-id> <new-path>` does not check whether the old root still holds the marker, so it would relink a copy.
   - `update_project_path` canonicalizes `config.toml` entries and compares them with the old root; an entry written as `~/…`, or one whose path no longer exists, can match nothing and is written back unchanged.
   - It writes the two files in two steps with no journal, and it runs without a terminal.

### 23.2 Rules (hard; each with its criteria)

They come from Council `t_0012` and the red-team read. Each binds every slice, deferred ones included.

- **R1 (P0): a marker is only a hint.** A `.delphi-project` marker never selects a workspace, and it never activates or substitutes a project.
  - Explicit selection (`--workspace`, `DELPHI_WORKSPACE`) and registered-path precedence (§3.2) stay exactly as they are.
  - A marker may do two things and nothing more: produce a diagnostic, or drop the project layer the path rule chose to home-only (the held state, R4).
  - This covers a deeper marker under a registered parent: the parent's layer is dropped, and the claimed project is not substituted.
  - (AC-1, AC-2.)
- **R2 (P0): one guarded relink commit path.** One function, `relink_commit`, is the only code that changes a record's root. That includes a spelling-only rewrite and finishing a journal (R6), and it stores canonical paths only.
  - **Operator only.** No MCP tool, seat tool, daemon method or relay route reaches it in this cut. The deferred console `/relink` (D4) would add one console-only caller, after its own red-team read.
  - **Revalidated at commit.** It takes a binding (the workspace, the id, the canonical old root as recorded, and the canonical new root with its directory identity, device and inode). Under the locks of R6, it checks every part again before it writes, and it refuses destination conflicts (R9).
  - **Terminal, no prompt.** The typed `delphi relink` stays prompt-free (OD-3) but requires a terminal on stdin and stdout.
  - **Host wording.** Host-facing text says "ask the operator to run `delphi relink`", never "run".
  - (AC-9 to AC-12.)
- **R3: copy versus move by identity, not path text.** Roots are compared by directory identity, never by spelling. A case-only rename, or a symbolic link left at the old path to the same folder, is the same folder.
  - **Copy.** A live root holding a marker with the same id, in any workspace of the home, at a different identity: refused. `--workspace` cannot override it.
  - **Ambiguous.** An old root that cannot be judged: refused, saying why. That is a root that:
    - is unreadable;
    - has a missing parent;
    - is itself a mount location that is absent (an unmounted `/Volumes/Ext`, or the same under `/mnt` and `/media`);
    - is present with its marker missing or naming another id.
  - **One workspace.** Only one named workspace is ever changed.
  - (AC-7, AC-8, AC-13.)
- **R4: a typed held state, read-only by allowlist.** `placement` returns `Held { kind: Moved | Copy | Ambiguous, id, workspace }`, carried in its own field (R10), never `project: None`.
  - **The folder wins over the mission stamp.** The folder's held state outranks any mission stamp. A session stamped with X before the move and continued from the held folder gets no X layer, for reads or writes. `host_scope`, `mission_scope`'s callers and the daemon's project-layer reads in `crates/delphi-engine/src/service.rs` ask `placement` for the mission's folder first.
  - **Held missions stay held.** A mission opened in a held folder is stamped `held:<id>`. A `held:` stamp is its own scope value (`Scope::Held`), never parsed into `None`. It refuses writes for as long as the mission lives. Only a new session, after the operator's relink, gets a project scope; missions are never re-stamped in place.
  - **Read-only allowlist.** In a held folder the host and seat tools are allowed only if they read:
    - `search_kb`, `list_roles`, `delphi_roster`, `session_brief`, `get_agent`, `list_skills`, `get_skill`;
    - `specs_status`, `specs_show`, `specs_list`, `scaffold_status`, `search_project` (these answer with the held line);
    - `search_memory`, `query_memory`, `kb_retrieve` (home layer only);
    - `recall_sessions` (home only), `handoff_get`;
    - and the read-backs `help_result`, `council_status`, `council_result`, `research_status`, `research_result`, `ask_result`.
  - **Everything else is refused** with the held line. That includes `propose_note`, `record_session_summary`, `record_finding`, `flag_wrong`, `handoff_put`, `propose_kb_entry`, `propose_council_record`, `request_council`, `request_review`, `request_research`, `record_research`, `capture_source` and every other write, plus home `memory/agents/` and `sessions/` writes, project memory and context writes, notes to shared staging, and research falling to the default or shared scope. A tool added later is refused until it is added to the allowlist.
  - **Allowed reads:** the home layer and the shared knowledge base as a home-only session reads them. Never the held project's layer or any project's private research.
  - **An accident guard, not a defence.** It keeps a moved project's work out of the wrong layer. It does not stop an agent with a shell from writing files, which is consistent with the parity posture (`specs/137` §2).
  - **Checked by S1:** the investigator's check of note, research and mission routing is part of the first slice, and its file and line pointers go into that pull request. The files:
    - `crates/delphi-engine/src/host_noted.rs` (`host_scope`, `staged/host-`);
    - `crates/delphi-engine/src/shared_research.rs` (`host_hits_in`);
    - `crates/delphi-engine/src/scope.rs` (`mission_scope`);
    - `crates/delphi-engine/src/research.rs`;
    - `crates/delphi-engine/src/service.rs` (`research.start`, `mission_at`, the project-layer reads).
  - (AC-3 to AC-5.)
- **R5: a bounded walk, and one marker reader.**
  - **The walk** climbs from the canonical working directory. It stops at 32 levels, before `/`, and before the user's home directory and anything above it. It does not run inside the Delphi home.
  - **Any marker holds the folder.** Every marker on the walk is classified (§23.3.1). The folder is held if **any** of them is Moved, Copy, Ambiguous or malformed, not only the nearest. A nested foreign marker (a vendored repository, an archive, an agent's `echo`) therefore cannot drop a subtree back to the `default` path rule.
  - **One reader.** `project_marker::read` in `delphi_core` is the only code that reads a marker:
    - the walk, both relink forms, `relink_commit`'s re-read, register, clone and `--write-marker` all use it;
    - it opens without following links (`O_NOFOLLOW`), and requires a regular file with one link, owned by the current user, at most 4 KiB, with `schema` 1 and a 32-hex-character id;
    - anything else is malformed and reported, never skipped.
  - **One writer.** `project_marker::write` writes a temporary file in the same folder, created exclusively and without following links, and renames it over `.delphi-project`. A link or a hardlinked marker is replaced, never written through.
  - (AC-6, AC-20.)
- **R6: relink verifies both registries, under locks, through a checked journal.**
  - **Workspace lock.** Every writer of `projects.json` or `config.toml` takes `<ws>/local/projects.lock`. That covers `register_project`, `add_project_path`, `set_project_private` (`private on|off`), `clone_project` and `relink_commit`.
  - **Cross-workspace lock.** The copy check and the commit also take a home-level lock (`<home>/workspaces/.projects.lock`) first, always in that order, so no workspace's registry changes during the check.
  - **Matching `config.toml` for a move.** Identity cannot be used, since the old path is gone. Each entry is normalized: expand `~/`, canonicalize the deepest existing ancestor, append the remaining components, then compare the text with the recorded old root. A matching entry is rewritten to the new root. When none matched, the new root is added. An entry that matches no record is left as it is, and the output names it as stale.
  - **The journal.** The commit writes a journal (`<ws>/local/relink.journal.json`) holding the full binding, directory identity included, and the step reached. Both files are replaced by atomic rename. Afterwards both are re-read; if they disagree, the commit fails and keeps the journal.
  - **Finishing a journal.** Only a relink of the same id finishes one, and only by re-running every `relink_commit` check against the journal's binding. If any check fails, it rolls the `projects.json` step back to the old root. While a journal is pending, every other registry writer refuses, naming it.
  - (AC-14, AC-15, AC-21.)
- **R7: markerless registrations keep working.** A record or `config.toml` path with no marker keeps resolving at its current path by the path rule. Nothing writes a marker behind the operator's back. Recovery after a move is the deferred `delphi project relink <id> <new path> --write-marker` (D5). Until it exists, the operator moves the folder back or registers the new path as a new project. (AC-16.)
- **R8 (P2): host text names no private project, no foreign project and no path.**
  - Anything a host model sees omits absolute paths and private projects (`specs/115` §2).
  - A Copy line to a host says "a copy of a project registered elsewhere" and never names it.
  - The Moved line for the session's own folder names the project only when it is in this workspace and not private.
  - Operator-facing text (the CLI, the console) shows full paths and names.
  - (AC-17, AC-18.)
- **R9: destination bounds.** A new root is refused when it is:
  - `/`;
  - the user's home directory or one of its ancestors;
  - the Delphi home, one of its ancestors, or anything inside it;
  - a root registered in another workspace;
  - another project's root in this workspace.

  The deferred `--write-marker` obeys the same bounds. (AC-12.)
- **R10: held and malformed travel in their own fields.** `Active` gains `held` and `marker_problem`. `Active.diagnostic` stays for registry errors. `describe()` prints the held line from `held` (never "no project scope: …"), and a malformed marker as "a .delphi-project file here is malformed; Delphi uses home scope: ask the operator". Neither carries an absolute path to a host. (AC-17.)
- **R11: seats cannot write a marker, and the boundary is stated.**
  - `.delphi-project`, as any path's last component, joins `never_writable` in `crates/delphi-core/src/pathguard.rs`.
  - **The real boundary against a seat** is not the terminal check. With `[exec] sandbox` on, it is the carrier's sandbox (`specs/137` §4.3) plus pathguard on the workspace's `local/` and `config.toml`: a sandboxed seat that runs `script -q /dev/null delphi relink` gets a terminal and still writes nothing. With it off (the default), it is the approval card each unsandboxed command needs.
  - **The seat marker** (red-team read of #1004, P2-2). Every command Delphi's own seats run, and every harness CLI it starts, carries `DELPHI_SEAT=1`, set after `[exec] env`; `delphi relink` refuses with it set. A command can unset it, so it is a confirmation under the parity posture, not a boundary.
  - (AC-22, AC-23.)

### 23.3 Design of the cut

#### 23.3.1 `placement` and the held state (slice A11-S1)

`scope::placement(home, ws_dir, cwd)` in `crates/delphi-engine/src/scope.rs` walks as R5 says, reading each marker with the one reader. It classifies each marker by these rows, **in this order**; the first row that applies decides that marker:

| # | Marker | Classification |
| --: | :-- | :-- |
| 1 | malformed (R5) | malformed: holds the folder (Ambiguous, `marker_problem` set) |
| 2 | names an id registered nowhere in this home | ignored |
| 3 | names a project whose recorded root **is** this marker's folder (same identity) | consistent ("leaves" that project); a marker at a parent P's root naming P leaves P before any Copy check |
| 4 | as row 3, but the path rule did not choose that project for the working directory (spelling differs) | Ambiguous, diagnostic "registered spelling differs: ask the operator to run `delphi relink` here" |
| 5 | names an id with a live root of another identity holding the same marker, in any workspace | Copy |
| 6 | names an id whose recorded root is gone (its parent is a readable directory, and the root is not an absent mount location) | Moved |
| 7 | anything else (R3's Ambiguous cases) | Ambiguous |

**The folder.** It is held if any marker on the walk is malformed, Copy, Moved or Ambiguous. The held kind shown is the nearest such marker's. Otherwise the path rule decides, unchanged.

**`scope::resolve`.** It keeps the path rule and then asks `placement`. A held result drops the chosen layer (the `default` project included) to home-only and sets `held`. Nothing in `placement` selects a workspace (R1); `home::resolve_workspace` is unchanged.

**The held allowlist and the mission rules of R4** are enforced in `crates/delphi-engine/src/mcp_host.rs` (tool dispatch), `crates/delphi-engine/src/service.rs` (`mission_at`, `research.start`, the host and seat write methods) and `crates/delphi-engine/src/host_noted.rs`. `ProjectId` stays as it is; a held stamp is read through a new `scope::MissionScope { Project(id), Held(id), None }`.

**pathguard.** `.delphi-project` is added to `never_writable` in this slice (R11).

#### 23.3.2 The guarded relink and `delphi relink` (slice A11-S2)

```
delphi relink [folder] [--workspace <name>] [--home <dir>]
delphi project relink <project-id> <new-path> [--home <dir>]
```

`delphi relink`:

1. Refuses without a terminal on stdin and stdout: "run `delphi relink` yourself, at a terminal".
2. Reads the marker **in the working folder itself**, or in `folder` when it is named. It never uses a marker found above the folder.
   - No marker there: ``no .delphi-project marker in <folder>``. If the walk found one above, the message names that folder: ``the marker is in <that folder>: run `delphi relink <that folder>` ``.
   - A malformed marker: named, with what is wrong.
3. Finds the workspaces whose registry holds the id.
   - None: `project <id> is not registered in any workspace of <home>`.
   - Several and no `--workspace`: lists them. `--workspace` picks the one to update and never bypasses the copy check.
4. Same identity as the recorded root: nothing to do, exit 0. A spelling difference is rewritten to the canonical path through `relink_commit`.
5. Refuses with the reason when the folder is:
   - a Copy: pointed to `delphi project clone`;
   - Ambiguous: what could not be seen is named, with the long form as the explicit recovery;
   - outside the destination bounds of R9.
6. Otherwise calls `relink_commit` and prints `relinked project <name> (<id>) in workspace <ws>: <old path> -> <new path>`.
   - When the folder is a git repository, a second line shows its `origin` remote. It is read as text from `.git/config`; git is not run.
   - When that workspace's daemon is running (from its presence file), a further line says its `@project/<name>` zone appears at the next start.
   - Stale `config.toml` entries (R6) are listed.
7. Exit 0 when relinked or there is nothing to do; exit 2 when refused (as `delphi project`).

The long form runs through the same `relink_commit`, with the same terminal rule, reader, bounds and copy refusal. Naming the id is its explicit act for an Ambiguous old root (a missing parent, an absent mount, or a changed marker), which the short form refuses. Both forms cover projects made by `project init` and by `project register`.

`relink_commit` takes the locks of R6, re-reads the record, the marker at the new root (through the one reader) and every workspace's live roots for the id. It refuses with "changed since you ran it; run it again" when any part of the binding differs. Only then does it write, through the journal.

This slice also moves `register_project`, `add_project_path`, `set_project_private` and `clone_project` onto the lock, the one reader and the one writer. `project::register` then does both of its steps under one lock, and a failed second step undoes the first.

#### 23.3.3 One missing-root diagnostic (slice A11-S3)

One line, from `held`, wherever the scope diagnostic already flows: `delphi project scope`, the CLI start notes, and `describe()`.

| For | Moved | Copy | Ambiguous |
| :-- | :-- | :-- | :-- |
| the operator (CLI) | ``project <name> isn't at <old path>: run `delphi relink` in its new folder`` | ``this folder is a copy of project <name> (still at <path>): run `delphi project clone` here`` | what could not be seen, and the long form |
| a host (`describe()`) | ``project <name> was moved from its registered folder; Delphi uses home scope here: ask the operator to run `delphi relink` in this folder`` (the name only under R8) | ``this folder is a copy of a project registered elsewhere; Delphi uses home scope here: ask the operator`` | ``Delphi cannot tell whether this folder's project moved; it uses home scope here: ask the operator`` |

**Ordering.** S1 ships the held state with neutral lines that name no command. S3 names `delphi relink` only after S2 has merged, so nothing advertises the command before it exists and is guarded.

### 23.4 Authority

058-A11 adds no authority. It narrows three things:
- **A marker narrows scope; it never widens it.** It can drop a project layer to home-only and print a diagnostic. It never selects a workspace or grants a project's layer (R1).
- **A held folder is read-only by allowlist,** whatever its mission's stamp (R4).
- **Seats cannot write a marker** (R11).

**`relink_commit`.** It has CLI callers only. It requires a terminal, revalidates at commit, refuses a copy in every workspace, and changes one workspace (R2, R3). No agent tool reaches it.

**The terminal.** A terminal is not proof of the operator's intent: a same-user process can allocate one. The boundary against seats is the sandbox and pathguard when `[exec] sandbox` is on, and the approval card when it is off (the default) (R11); against a same-user process there is none, by the parity posture (`specs/137` §2).

**Accepted risks**, stated plainly:
- A planted or vendored marker can hold a subtree at home scope (R5).
- A missing old root does not prove the new folder is the real one. A relink is the operator's assertion, not proof of continuity.
- R4 guards against accidents, not against an agent with a shell.

**Marker contents.** They are read as data and shown only as the cleaned id.

### 23.5 Slices

**In this cut**, in order:

| Slice | Criteria closed | Files | Lines (est.) | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| A11-S0 | (this amendment, the Council record) | this file, `compiled/`, `missions/2026-12-04-moved-projects-058-a11/councils/` | (docs) | done | none | none |
| A11-S1 | AC-1 to AC-6, AC-17, AC-18, AC-19, AC-22 | `crates/delphi-core/src/project_marker.rs` (new: the one reader and writer), `crates/delphi-core/src/pathguard.rs`, `crates/delphi-engine/src/scope.rs` (`placement`, `Held`, `MissionScope`), `crates/delphi-engine/src/mcp_project.rs`, `crates/delphi-engine/src/mcp_host.rs` (allowlist), `crates/delphi-engine/src/host_noted.rs`, `crates/delphi-engine/src/shared_research.rs`, `crates/delphi-engine/src/research.rs`, `crates/delphi-engine/src/service.rs`, `crates/delphi/src/project.rs` (`scope`); the investigator's pointers in the pull request | 420-520 | 5 | A11-S0 | none |
| A11-S2 | AC-7 to AC-16, AC-20, AC-21, AC-23 | `crates/delphi/src/home.rs` (`relink_commit`, the locks, the journal, every registry writer), `crates/delphi/src/project.rs` (both forms, register under one lock), `crates/delphi/src/main.rs` (`CMDS`), `docs/reference/cli.md`, `docs/reference/delphi.1`, `crates/delphi/tests/cli.rs`, `crates/delphi/tests/home_isolation.rs` | 450-550 | 5 | A11-S1 | none |
| A11-S3 | AC-24 | `crates/delphi-engine/src/scope.rs` (the lines), `crates/delphi/src/project.rs`, `crates/delphi/src/start.rs` | 40-70 | 1 | A11-S2 | none |

**In-cut total: about 11 hours. The 8-hour cap is raised to 11, stated here.** The red-team's P1s add work that cannot be deferred, because each is a safety rule: the allowlist, mission precedence, any-marker holding, the one reader and writer, locks on every writer, and the checked journal. To make room, two non-safety items moved out of the cut: `--write-marker` (D5) and the git exclusion (D6). The relink's git-remote line stayed, as the smaller of the two git items.

S1 and S2 are each about 5 hours and carry the risk (the architect seat estimated 10 to 11 hours before these edits). If either runs a full hour past its estimate, the builder stops and reports rather than cutting a rule. A11-S2 is a candidate for splitting into S2a (locks, the one writer, every registry writer) and S2b (`relink_commit`, the commands) if it runs long.

**Deferred** (written so they can start without a new amendment once the operator calls them in; not in the 11 hours):

| Slice | What | Hours (est.) | Depends on |
| :-- | :-- | --: | :-- |
| D1 | the startup "relink? [y/N]" prompt (OD-1) | 1.5 | A11-S3 |
| D2 | the diagnostic fan-out: the held line in every host tool, `missing_projects` under R8, `boot::project_roots` reporting and logging a missing root, doctor check 8 reading both registries and naming the fix, `project init` and `project register` saying the line | 2.5 | A11-S3 |
| D3 | the app's workspace list and the `/projects` picker marking a missing project | 1.5 | D2 |
| D4 | the console `/relink` through a console-only daemon method `projects.relink` (OD-4): refused on every other scope, never an MCP or seat tool, the same `relink_commit`, restarts into the project as `/projects` does (§15), no clock (`stillMotion`, `ui/test/reduce-motion.test.ts`); **needs its own red-team read first** | 2.5 | A11-S2 |
| D5 | `delphi project relink <id> <new path> --write-marker`: R7's recovery for a markerless project, through `relink_commit`, the one writer and the bounds of R9, only when the old root is gone and no live root holds the id | 1 | A11-S2 |
| D6 | the git exclusion: `project init` and `project register` add `.delphi-project` to `.git/info/exclude` when the folder is a git repository, so a committed marker does not spread the id. Deferred because the in-cut git-remote line already shows which repository was relinked, and the exclusion writes inside the repository's `.git/`, which needs its own check against the clean-repo rule (§9) | 0.5 | A11-S2 |

**Deferred total: about 9.5 hours.** Same-spec slices; each is its own commit, trailer and tracker file (`missions/2026-10-23-foundational-design/tracker/058/A11-S<n>.md`), written when its state changes. No gate-changing path.

### 23.6 Deferred design notes

- **D1, startup prompt.** When `delphi` or `delphi chat` starts in a `Held { Moved }` folder with a terminal, it prints one line naming the workspace, id, old path and new path: `Project <name> was at <old path>; it is now here (<new path>, workspace <ws>). Relink it? [y/N]`.
  - It is offered only when the marker is in the working folder itself.
  - If the old root could not be seen, the prompt says so instead of offering y.
  - y calls `relink_commit` with the binding the line showed; a binding that changed is refused (stale consent).
  - N is recorded in `<ws>/local/relink-declined.json` by id and folder identity and is not asked again.
  - Without a terminal it neither asks nor writes. A copy is never offered y.
- **D2, fan-out.** Each surface uses the lines of §23.3.3 and obeys R8 and R10.
- **D3, app and picker.** The app reads each workspace's `local/projects.json` with a bounded read (1 MiB) and one identity check per record; an unreadable registry adds nothing.
- **D4, D5, D6.** As listed in the slice table. Until D4 is built, the console shows only the line naming `delphi relink`.

### 23.7 Acceptance criteria

In this cut:

1. **AC-1 (R1).** From a Moved, Copy, planted or malformed-marker folder, `home::resolve_workspace` returns exactly what it returns with the marker removed (explicit, environment, path, default).
2. **AC-2 (R1, nested).** `scope::resolve` never returns a project id the path rule did not choose.
   - A Moved or Copy marker under a registered parent P drops to home-only: not P, and not the claimed project.
   - A marker at P's root naming P leaves P.
   - A marker naming an id registered nowhere leaves the path rule.
3. **AC-3 (R4, R5).** From a Moved folder and its subfolders, `resolve` returns `Held { Moved }` and never the `default` project. A copy returns `Held { Copy }`. An unreadable, absent-mount (`/Volumes/Ext`) or marker-changed old root returns `Held { Ambiguous }`. A folder below a **nested foreign marker** (a vendored or archived tree holding another registered project's marker) is held, even when the nearest marker is consistent or unknown.
4. **AC-4 (R4, mission precedence).**
   - A mission stamped with project X **before** the move, continued from X's moved folder, gets no X layer: X's memory and context are neither read nor written, and its notes are refused.
   - A mission opened in a held folder is stamped `held:<id>`, and `mission_scope` returns `Held`, never `None`.
   - Notes from a `held:` mission continued **after** a relink write nothing to `local/staged/` or any shared place.
   - Project memory and context writes are refused.
5. **AC-5 (R4, allowlist, private, nested).** For every tool in the `mcp_host` tool list, a call from a held folder either is on the allowlist and writes nothing, or is refused with the held line. The test iterates the whole list, so a new tool fails it until classified.
   - A moved **private** project, and a folder below a nested foreign marker, each running a note, a finding, a session summary, a handoff, a KB proposal, a Council request, a review request and a research request, leave `local/staged/`, `knowledge/`, `local/pending/`, `memory/agents/`, `sessions/` and every project's folders byte-identical.
6. **AC-6 (R5).** The walk:
   - stops at 32 levels, before `/` and the user's home, and does not run inside the Delphi home;
   - reports, never skips, a marker that is a symbolic link, not a regular file, hardlinked, owned by another user, over 4 KiB, or malformed;
   - holds the folder for a malformed marker anywhere on the walk.
7. **AC-7 (R3, copied).** A live root holding the same id at another identity, in this workspace or another, makes `delphi relink` and the long form refuse as a copy, with or without `--workspace`. A case-only rename, and a link at the old path to the same folder, are not copies.
8. **AC-8 (R3, ambiguous).** An unreadable old root, a missing parent, an absent mount location and a changed marker make `delphi relink` refuse and say which. The long form with the id relinks the missing-parent, absent-mount and changed-marker cases, and still refuses a copy.
9. **AC-9 (R2).** `relink_commit` is the only writer of a record's root: a source test lists its call sites, which are the two CLI forms only. No relay route, MCP tool, seat tool or daemon method names relink, and the method lists and tool list are asserted.
10. **AC-10 (R2, headless).** Without a terminal on stdin or stdout, both forms refuse with exit 2 and write nothing. With one, `delphi relink` does not prompt. `delphi`, `delphi chat` and `delphi mcp` started headless in a held folder write nothing to either registry.
11. **AC-11 (R2, stale consent).** Changing the record's root, the marker's id, the new root's identity, or adding a destination conflict between the binding and the commit makes `relink_commit` refuse with "changed since you ran it", with no write. It is tested with a hook between bind and commit.
12. **AC-12 (R9, destination).** A new root that is `/`, the user's home or an ancestor, the Delphi home, an ancestor or a descendant of it, a root registered in another workspace, or another project's root in this workspace is refused.
13. **AC-13 (R3, duplicate id).** An id in two workspaces is refused without `--workspace`. With it, only the named workspace's `projects.json` and `config.toml` change; the other workspace's files are byte-identical.
14. **AC-14 (R6, both registries).**
    - `config.toml` entries written as `~/…`, through a symbolic link, and with a missing tail are matched by normalized text and rewritten.
    - A missing entry is added, and a stale unmatched entry is left and named.
    - Both files are re-read after the commit. If they are made to disagree (a fault hook), the commit fails and keeps the journal.
15. **AC-15 (R6, partial write).**
    - A crash injected after the `projects.json` step leaves a journal holding the full binding.
    - The next relink of the same id re-runs every check and finishes it, saying so, with both registries agreeing.
    - A journal whose first step never landed is rolled back.
    - Other registry writers refuse while a journal is pending.
16. **AC-16 (R7, markerless).** A markerless registration keeps resolving at its current path. `delphi relink` there says there is no marker, and nothing writes one.
17. **AC-17 (R8, R10).** The host-facing held lines carry no absolute path and say "ask the operator". `describe()` prints them from `held` and never as "no project scope: …". The malformed-marker host line follows the same rules.
18. **AC-18 (R8, Copy).** The Copy line a host sees says "a project registered elsewhere" and never names the project, whether it is private, in another workspace, or neither.
19. **AC-19 (planted).** A planted marker naming a registered id:
    - if the root is present, it is a Copy, and the folder is home-only;
    - if the root is gone, it is Moved, the folder is home-only, and only a typed relink at a terminal re-points it.
    - In neither case is a workspace switched or a project's layer read.
20. **AC-20 (R5, one reader and writer).**
    - A dangling `.delphi-project` symbolic link makes `project register` refuse and write nothing through it.
    - A marker hardlinked to another project's marker makes the reader report it. `project clone` replaces it by rename and leaves the original project's marker byte-identical.
    - The long form, `relink_commit`'s re-read, register and clone all use the one reader (a source test).
21. **AC-21 (R6, locks).** A concurrent `delphi project private <name> on`, run during a relink of another project in the same workspace, keeps its private flag. A concurrent register keeps both records, and the copy check sees a consistent view across workspaces.
22. **AC-22 (R11, pathguard).** A seat's write to `.delphi-project`, at any depth, is refused by `never_writable`.
23. **AC-23 (R11, seat boundary).** A sandboxed seat that runs `script -q /dev/null delphi relink` in a moved folder changes neither registry nor the marker. Run on macOS; on a machine without the sandbox it is recorded as not run, not pass.
24. **AC-24 (diagnostic).** In a held folder, `delphi project scope`, the start notes and `describe()` show the §23.3.3 line for Moved, Copy and Ambiguous. Operator text carries the paths. The relink output shows the `origin` remote of a git folder, read without running git.

Deferred, binding when their slice is built:

25. **AC-25 (D1, decline).** The prompt is asked only with a terminal, for a marker in the working folder, and shows the binding.
    - y relinks through `relink_commit`, and a changed binding is refused.
    - N is recorded and not asked again for that id and folder.
    - Headless, nothing is asked or written. A copy is never offered y.
26. **AC-26 (D2).** Every host tool's `project` field carries the held line. `missing_projects` omits private projects and paths. Boot logs `project.missing`. Doctor check 8 reads both registries and names the fix.
27. **AC-27 (D3).** The app list and `/projects` mark a missing project, bounded, and without failing the listing.
28. **AC-28 (D4).** `projects.relink` is refused on the narrator, relay, host and app scopes and is absent from the MCP tool list. It gives the CLI's results and refusals through `relink_commit`. `/relink` adds no clock.
29. **AC-29 (D5).** `--write-marker` writes through the one writer, inside the bounds of R9, only when the old root is gone and no live root holds the id.
30. **AC-30 (D6).** `init` and `register` in a git folder add `.delphi-project` to `.git/info/exclude` once, and write nothing else in `.git/`.

Every test names its criterion (`specs/058 A11 AC-n`, per `specs/133` §2.1), and every CLI test runs with `--home <tmpdir>`.

### 23.8 Decisions for the operator

None open. The operator answered on 2026-12-04, verbatim: "1. yes please. 2. 2. your recommendations is correct. 3. no if it's typed just do it. 4. YES", and then "though we can defer the console relink for a minute".

- **OD-1: ask first.** Ask once at a terminal; y relinks; N is remembered for that folder; never without a terminal; never a copy. The decision stands. Option B builds it after the core, as D1.
- **OD-2: fail closed.** Home scope only until relinked. Built in S1 as the held state (R4).
- **OD-3: a typed `delphi relink` just does it.** No prompt. Council `t_0012` adds, within that answer, that it requires a terminal (R2). It still never asks.
- **OD-4: yes in principle, deferred.** The console `/relink` is D4.

**Raised for the operator to note, not to decide:** the cut's cap rose from 8 to 11 hours (§23.5).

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

**The operator's choice:** "yeah go with B — i'll see you in the morning". R1 to R8 take every safety change the two seats share, and §23.5 takes Option B's narrower cut.

**Red-team read** (2026-12-05, of head `abfc1f01`; run by the coordinating session; the record is in that session, not committed here).
- **Verdict:** "approve with these P1 edits"; no P0.
- **All nine P1s are folded in:**
  1. the folder outranks the mission stamp (R4, AC-4);
  2. a `held:` stamp never falls to `None` (R4, AC-4);
  3. any marker on the walk holds the folder (R5, AC-3, AC-5);
  4. held is a read-only allowlist (R4, AC-5);
  5. finishing a journal re-runs the checks (R6, AC-15);
  6. every registry writer takes the lock (R6, AC-21);
  7. `config.toml` is matched by normalized text (R6, AC-14);
  8. one marker reader and writer (R5, AC-20);
  9. held and malformed get their own fields (R10, AC-17).
- **The P2s taken:**
  - the Copy line names no project (R8, AC-18);
  - the placement row for a folder that is its own recorded root, and the row order (§23.3.1);
  - the short form reads only the working folder's marker (§23.3.2);
  - destination bounds (R9, AC-12);
  - pathguard on `.delphi-project` (R11, AC-22);
  - the stated seat boundary (R11, AC-23);
  - the spelling rewrite through `relink_commit` (R2);
  - git: the remote line is in the cut and the exclusion is D6.
- **The P3s taken:**
  - the missing criteria (AC-9, AC-14, AC-4);
  - the 32-level cap;
  - an absent mount at the old root is Ambiguous;
  - R4 guards accidents, not an agent with a shell.
- **§23.1 corrections:** three statements about today's code were corrected (items 1, 2 and 4).

**Still to come.** D4 needs its own red-team read before it is built. The investigator's check of note, research and mission routing is part of S1 (R4).

## 24. Amendment 058-A12: wider context by retrieval, trust from Delphi's records, and an orchestrator that reads widely but acts only by dispatch (approved 2026-12-15, revision 3b)

**Status: approved, revision 3b** (operator, 2026-12-15, verbatim: "yes to both of your recommendations and 058-A12 is approved now. S1 can ship first."). The two recommendations are OD-4 and OD-5 of §24.10, both adopted. Where §24.2 to §24.10 differ, the later section wins. It is not approved, and nothing in it may be built until the operator approves it.

**Provenance.** Revision 1 (2026-12-14) went to Council `t_0001` (record: `missions/host-7c197921d47b8a0f/councils/001-follow-daedalus-project-layer-recommenda.md`). The Council returned PROCEED-WITH-CHANGES with 6 P0s and proposed a separate reader lane. The operator rejected the reader lane as trading capability for security. This revision follows independent reviews by the architect and the strategist (2026-12-15), and the operator's proposal for the orchestrator.

**The operator's words (2026-12-14 to 15, verbatim, in order; a role's theme name is replaced by its role id in square brackets, as the lint requires):**
1. "work on fixing the cat in every project even when paired. we should only pull in files if an gent uses them for context don't inject them into the chat"
2. "stop. explain the ammendment and the change. i don't want to lose project context but explain pulling every file into chat that seems excessive. @[architect] please explain"
3. "follow [the architect's] project layer recommendation and convene a council on it given the importance. the goal should be to improve context but also look for ways to separate the chat — it shouldn't get in the way of a chat interface since it's model processing"
4. "the separate reader lane sounds like security at the expense of capability. the interaction would get dumber, context gets worse, and the output would suffer. @[architect] explain what i'm wrong about"
5. "i want @[architect] and @[strategist] to review the new approach posed by @[architect] with two goals in mind: make context and memory better and more expansive via RAG/retrieval than it is today, and separate the chat window experience from the prompting experience so simple replies and communication don't violate trust models any more than a claude code session would operate"
6. "@[strategist] wouldn't the talk-only turn be somewhat aligned to [the orchestrator's] role? if she had greater wisdom than the other agents but had to work by dispatching them and couldn't directly force untrusted sources on them we get wisdom and orchestration with additional context but no taint in execution. no?"
7. "i agree with 2 and 3, as long as explicit approval from the terminal would also count as the card does. a \"Proceed Y/n?\" style prompt on the dispatch plan, for example. or words like with a merge." (Here 2 and 3 are the strategist's options: the dispatch card, and per-turn tiers in the history, R5 and R6.)

**The two goals**, from words 5:
- **G1:** context and memory that are better and wider, through retrieval, than they are today.
- **G2:** a chat in which simple replies and communication carry no more trust risk than a Claude Code session.

### 24.1 What is true on `main` today

1. **The project layer is pasted whole and labelled untrusted by folder.** `scope::prompt_layer` (`crates/delphi-engine/src/scope.rs` ~L642-662) pastes the project layer (`memory/agents/<role>/`, `knowledge/`, `context/`; not `staged/`) in folder order, up to 12,000 bytes, and cuts the rest silently. Every file is labelled `external_untrusted` by its folder (`PROJECT_DIRS`, ~L511-516). The paste lowers the span to `L0` (`engine.rs` block 5), and a Claude harness that is not read-only is refused at `L1` or lower (`harness_run.rs` ~L757).
2. **The notes the agent cannot see are elsewhere.** In the operator's `delphi` workspace, those three folders are empty. About 120 project notes sit in `memory/provisional/` and `staged/`, which this path does not load at all. Of 40 sampled, 32 carry `source_type: internal_generated` and 8 `external_untrusted` in their frontmatter.
3. **A note's frontmatter proves nothing.** It is text in a file. Whether Delphi keeps its own record of each project note's writing span (a ledger or index entry with a hash) is **unverified**.
4. **Retrieval runs only at the start of a span.** Start passages run only on a span's first turn and never for a span without tools (`engine.rs` ~L1337-1354; `retrieval.rs`; spec 064 §3, spec 116 §4). Untrusted text is never retrieved automatically.
5. **One untrusted read lowers the rest of the session.** The lowest `span.taint` ceiling of a session becomes the starting ceiling of the next task, until `/new` (spec 030 §5; `session.rs` ~L233-247).
6. **Library claims are already fixed.** Since #1235, a read-write span gets claim pointers, never claim text (spec 055 §5).

### 24.2 Rules (proposed)

- **R1. Stop pasting.** The project layer is no longer pasted into any span. What replaces it is R2 and R3. Nothing is ever cut silently: a turn is told what matched and was not included, and how to pull it.
- **R2. Retrieval on every turn, across every store (G1).**
  - Each turn retrieves, ranked by the existing hybrid search with its keyword fallback inside the 800 ms deadline, from:
    - ratified home and project memory;
    - project notes, including `memory/provisional/` and `staged/` (at most 2 provisional passages a turn, spec 116 §4, item 3);
    - library claims;
    - digests of earlier sessions and handoffs.
  - At most two passages per document, and a passage budget (about 8,000 characters, configurable).
  - The rest is named by a count, with `kb_search` to pull more. On demand, `kb_search` returns passage text.
  - No sync, reranker or model call is added in front of the turn: retrieval failing or timing out gives a turn without passages and a notice, never a refused or delayed turn.
- **R3. Trust from Delphi's records, never a note's claim.**
  - A passage's tier is the tier Delphi recorded for the span that wrote it, or the operator's ratification.
  - A note with no Delphi record is treated as `external_untrusted`.
  - Passages at or above the acting threshold (`L2`) may go into any turn as labelled text.
  - Passages below it go into an acting turn only as pointers. A pointer's label is written by Delphi (store, id, tier, date, size), never the note's own title or text.
  - Prerequisite: §24.1 item 3 is established, or the record is added.
- **R4. The orchestrator reads widely and acts only by dispatch (G2; the operator's words 6).**
  - In chat, the `orchestrator` role's turn is **talk-only**. Delphi decides this before launch:
    - no native harness tools, no connectors, no auto-approval, no durable writes;
    - output goes only to the transcript and to dispatches.
  - A talk-only turn may receive every relevant passage as labelled data, whatever its tier. It acts only by dispatching other roles.
  - Each talk-only turn runs in a new harness process with no tools. A harness that holds tools never receives `L0` bytes.
  - This narrows the refusal of specs 009 and 020 and spec 062 §6.3 from "a span at L1 or lower that is not read-only" to "a span at L1 or lower that is offered any tool or auto-approval". **It changes authority:** this rule needs its amendments to those specs and the red-team read before approval.
- **R5. The crossing from orchestrator to an acting role.**
  - A dispatch carries: the role, Delphi-written pointers, the operator's own words, and an objective written by the orchestrator.
  - If the orchestrator's turn read nothing below the acting threshold, the child starts at the operator's trust, as today.
  - If it did, the dispatch is shown to the operator for approval. The operator's yes starts the child at the operator's trust; the operator's no sends nothing. **Any of three forms counts, and each is equal** (the operator's words 7):
    - a card in the app ("dispatch <role>: <objective>, pointers …");
    - a `Proceed? [Y/n]` prompt on the dispatch plan in `delphi chat` at a terminal, where the plan shows the same fields as the card;
    - the operator's own words in an attended chat turn, naming the dispatch, recorded verbatim with the dispatch, as merge words are (`specs/094`).
  - Every form binds the approval to the exact dispatch it showed (role, objective, pointers). Text the operator did not type, such as a pasted block, a relayed message or a model's output, is never an approval. A prompt answered from a pipe is refused, as `delphi chat` already refuses widening acts from a pipe.
  - Only the operator raises trust (charter §4.3), and this is the Claude Code pattern: the model proposes, the person approves.
  - The child reads for itself what it needs; its reads are tainted when they happen.
- **R6. Trust is recorded per turn, not carried for the whole session.**
  - Each turn in a session's history carries its own tier.
  - An acting turn receives earlier turns below the acting threshold only as quoted data or a pointer, never as conversation it continues from. Talk-only turns may receive them.
  - This replaces the session-wide lowest-ceiling carry of spec 030 §5 for chat sessions. It needs an amendment to spec 030 §5.
- **R7. Nothing widens beyond the above.** The refusal stays for every span offered a tool. Outbound actions stay gated (spec 145). Durable writes stay taint-marked. No file declares its own trust.

### 24.3 Simpler alternatives considered

- **A separate reader lane whose answers never reach chat** (Council `t_0001`). Rejected by the operator: chat would get dumber and context worse.
- **Every chat turn talk-only.** Rejected by the strategist: a chat moves from "explain this" to "fix it" mid-thread, and a talk-only turn cannot act. R4 limits it to the orchestrator, whose role is to judge and route, not to act.
- **Relabelling notes by their frontmatter.** Rejected: a file cannot declare its own trust. R3 uses Delphi's records.
- **Only R1 with an "omitted N" line.** Cheapest, and it touches no authority. But it gives this operator nothing visible, because the loaded folders are empty. It is kept as slice S1.

### 24.4 Acceptance criteria (proposed)

- **AC-1.** A chat turn in a project-scoped session whose layer holds untrusted notes launches on a Claude seat. Its first request contains no layer text and names what matched. Tests run in the app and the CLI, with retrieval on.
- **AC-2.** A provisional or staged note relevant to the prompt appears in the turn: as text when Delphi's record puts it at `L2` or above, as a Delphi-written pointer otherwise. A note whose frontmatter claims `internal_generated` but has no Delphi record is a pointer.
- **AC-3.** Retrieval that times out or fails yields a turn with no passages and a notice, never a refusal or a delay past the deadline.
- **AC-4.** The orchestrator's talk-only turn receives an `L0` passage as labelled data, runs with no tools, and is not refused. A harness offered any tool is still refused at `L1` or lower.
- **AC-5.** A dispatch from an orchestrator turn that read `L0` text waits for approval in any of the three forms of R5 (app card, `Proceed? [Y/n]` at a terminal, the operator's attended words naming it). A piped answer, a relayed message or a model's text approves nothing. The child starts only on yes, at the operator's trust, and on no nothing starts. A dispatch from a turn that read no `L0` text starts as today.
- **AC-6.** After a turn that read `L0` text, the next acting turn launches, and receives that turn only as quoted data or a pointer. Tests cover a read followed by the next turn, app and CLI, and a reconnect.
- **AC-7.** No silent cut anywhere: every budget prints what it left out.

### 24.5 Slices (estimate)

| Slice | What | Rules | Hours (est.) |
| :-- | :-- | :-- | --: |
| A12-S0 | this amendment; the red-team read | | done |
| A12-S1 | stop pasting; the "matched, not included" line | R1, AC-1, AC-7 | 2-3 |
| A12-S2 | investigator: does Delphi record each project note's writing span? | §24.1 item 3 | 1 |
| A12-S3 | retrieval on every turn over every store, with Delphi-written pointers and tiers from Delphi's record | R2, R3, AC-2, AC-3 | 4-6 |
| A12-S4 | per-turn tiers in the session history | R6, AC-6; spec 030 §5 amendment | 3-4 |
| A12-S5 | the orchestrator's talk-only turn and the dispatch card | R4, R5, AC-4, AC-5; amendments to specs 009, 020 and 062 §6.3 | 5-8 |

S1 ships alone first. S3 depends on S2. S5 depends on S3 and S4.

### 24.6 Decisions for the operator

- **OD-1.** R5 and R6: **agreed in principle** by the operator (words 7), on the condition that terminal approval counts as the card does, which R5 now says. R4, the orchestrator as a talk-only role, is still to approve. This is not an approval of the amendment, which waits on the red-team read.
- **OD-2.** The acting threshold: `L2` (`federated_verified`) as proposed, or `L3`.
- **OD-3.** Whether A12-S1 may ship before the rest is approved. The strategist and the architect both advise yes.

### 24.7 Review

- **Council `t_0001`, 2026-12-14, on revision 1.** Seats: architect (claude) and red-team (openai), both PROCEED-WITH-CHANGES; strategist (gemini) abstained with an empty finish. Escalated with 6 P0s. How revision 2 answers them:
  - "Index names and descriptions are untrusted prose": R3, pointer labels are written by Delphi.
  - "A read in chat leaves the session L0": R6.
  - "A launch check does not stop a live harness that has tools": R4, a new process with no tools for every talk-only turn.
  - "A separate UI lane does not separate model history": R6 and R5, since there is no lane.
  - "AC-3 does not show a harness loses authority after a read": R4 and AC-4, a talk-only harness has no authority to lose.
  - "R2 reads in chat refuse later turns": R6 and AC-6.
- **Independent reviews, 2026-12-15:** the architect (retrieval on every turn, tiers from Delphi's records, talk-only turns in a new process) and the strategist (stop pasting first, retrieval is the lever, talk-only belongs to the orchestrator and not to every turn, the dispatch card).
- **Red-team read of revision 2** (2026-12-15, `ask_family` `t_0002`, gemini-4-carbon-medium, read-only and toolless, cross-family; verdict `changes`): 4 P0s, 3 P1s and 1 P2, all taken in §24.8.

### 24.8 Revision 3: the red-team's findings, taken (normative; where this section and §24.2 to §24.6 differ, this section wins)

**P0-1. A live harness that already holds tools receives untrusted text mid-span.**
- The finding: the refusal is checked only at launch. A Claude builder that opens an `L0` pointer, or gets `L0` text from `kb_search`, keeps its native tools.
- Taken: a span that holds any tool, or runs in a harness with tools, is refused passage text below the acting threshold at the moment of reading (`read_pointer`, `kb_search`, and every Delphi read tool). It gets the Delphi-written pointer and the instruction to ask the orchestrator, whose talk-only turn may read it.
- An acting harness never goes from at or above the threshold to below it mid-process.
- This is already the gap today for Delphi's own read tools, and R7 now closes it. A harness's own native file reads, outside Delphi's tools, are spec 137's parity territory and are not changed here.

**P0-2. The dispatch objective carries taint, and there is a gap at `L1`.**
- (a) Every trigger in R5, AC-4 and AC-5 that says "read `L0`" now reads "read anything below the acting threshold".
- (b) A dispatch from a turn below the threshold separates the operator's own verbatim words, which are trusted, from the orchestrator's note, which is shown fenced and labelled untrusted.
- (c) The approval in any form of R5 shows the exact objective the child will receive, the child's capability scope (read-only, or worktree write and shell), and the Delphi-written ids of the below-threshold sources that turn read. The operator may edit the objective before approving.
- (d) The child's durable writes carry the computed tier of what it read, as today (charter §4.3). Approval raises the trust of the dispatch, not of the child's outputs.

**P0-3. "Toolless" must be enforced, not assumed.**
- (a) Talk-only turns run only where a zero-tool mode is deterministic and covered by a canary test: preferably a direct provider API call with no harness; otherwise `claude -p` in an empty temporary folder outside any repository, with no session persistence, built-in tools empty, an empty strict MCP configuration, and no hooks or setting sources.
- (b) On `codex`, `copilot` and `agy`, which have no such mode, a below-threshold talk-only turn is refused, and the orchestrator answers from at-or-above-threshold context only.
- (c) The dispatch leaves the talk-only process as structured output that Delphi parses after the process exits (role, objective, pointer ids), never as a tool call. Pointer ids are checked against Delphi's records. Text echoed from a passage cannot forge a dispatch, because a dispatch block is accepted only in Delphi's structured-output field.
- (d) The refusal check moves above the `match cli` in `harness_run.rs`, so it governs every harness the same way.

**P0-4. "Quoted data" is still prompt text.**
- (a) An acting turn receives an earlier turn below the threshold only as a Delphi-written pointer (turn number, role, tier, length), never as text, quoted or otherwise. The operator's own verbatim turns are always included.
- (b) Every turn's output event records `(span_id, tier)` when it is committed. A missing or unparseable tier reads as `L0`: fail closed, replacing `session.rs`'s default of `L5`.
- (c) Session and handoff digests carry the lowest tier of any turn they summarise, and R2 retrieves them at that tier.

**P1-1. Habituation to the card, and Red-tier rules.**
- (a) Retrieval gives the orchestrator below-threshold matches as pointers. The orchestrator pulls their text only when it decides it needs it, so a turn that used nothing below the threshold dispatches without a card.
- (b) The dispatch approval is Red: never eligible for provisional (optimistic) approval (charter §5.9), and an answer by relay needs its step-up (charter §5.10).
- (c) The forecast (strategist, `forecast` 2026-12-31) still stands: fewer than 1 in 5 dispatches need approval. The tripwire: more than that.

**P1-2. Records must bind the bytes; and the threshold.**
- (a) R3's record lives in daemon-owned storage outside any project checkout or worktree, and binds `(store, note_id, sha256 of the exact bytes) -> (writing span_id, computed tier)`. A hash mismatch, or a note with no record, reads as `L0` until ratified.
- (b) No backfill from frontmatter.
- (c) **OD-2 is resolved to `L3`**: the acting threshold is `internal_generated`. `L2` (`federated_verified`) is pointer-only in acting spans.

**P1-3. Retrieval on every turn must not starve the daemon.**
- (a) A bounded concurrency permit: when it is saturated, retrieval is skipped at once, with a notice.
- (b) A SQLite busy timeout well under the deadline, and cancellation between phases.
- (c) The query is built only from the operator's own words in this turn, never from tainted earlier output. Very short acknowledgements ("ok", "yes") skip retrieval, or reuse the last untainted query.

**P2-1. "Names what matched" contradicts R3.**
- (a) AC-1 and AC-7 report what was left out below the threshold by count, store, tier and Delphi id only, never by filename or title.
- (b) A12-S1 adds a test that files in a non-empty `memory/agents/`, `knowledge/` or `context/` stay findable through `kb_search` once the paste is removed.

**Slices.** A12-S5 grows to about 7 to 10 hours (P0-3 canary tests, P0-2 approval fields). A12-S3 takes P0-1 and P1-3, at about 5 to 7 hours. A12-S4 takes P0-4. The total is about 19 to 27 hours. A12-S1 is unchanged.


### 24.9 Scope: Delphi-launched turns only; carriers; host sessions (revision 3a, 2026-12-15)

The operator asked (2026-12-15, verbatim): "i worry the concern over tool access in copilot, agy, and other CLIs renders [the orchestrator] nearly worthless in those host environments, no? what's to stop her using tools when acting as the primary voice in the host?"

1. **§24.2 to §24.8 govern only turns that Delphi's daemon launches**, that is, chat in the app and in `delphi chat`, and spans the daemon runs. They do not govern a host session in which the host's own model speaks as the `orchestrator` (Claude Code, Copilot CLI, agy, Codex), where Delphi only serves tools over MCP. There the host's permissions govern, as spec 137 §2 (parity) says. Delphi's read tools label each passage's tier; a host-raised task the host sends into Delphi runs read-only (spec 062 §6.3). Nothing in this amendment narrows a host session.
2. **A daemon-launched talk-only turn on a carrier without a proven zero-tool mode is not refused.** It runs with at-or-above-threshold passages as text and below-threshold matches as Delphi-written pointers (§24.8 P0-3(b)), and dispatches as usual. That is more context than today, when the whole turn is refused. Only the raw below-threshold text is withheld.
3. **Preferred path for talk-only turns: a direct provider call with no harness**, whatever carrier the operator uses for acting roles, when a provider key is configured. A carrier gains full talk-only reading once a canary test proves its zero-tool mode. Until then, Copilot (temp-folder reads not asked, 2026-11-21 probe), agy (native tools present when Delphi offers none) and Codex (its own tools cannot be turned off) stay on item 2.

### 24.10 The operator's experience (advocate's review, 2026-12-15; revision 3b)

The operator asked (2026-12-15, verbatim): "last request on 058-A12 — @[advocate] could you look at the design to ensure it doesn't introduce undue friction in the operator user experience?"

The `advocate` walked through §24.2 to §24.9 as the operator. Every finding below is **simulated, not observed**: it was read from this section, not from a running build. Items 1 and 2 touch authority, so they are **OD-4** and **OD-5**; the rest are presentation only.

1. **(OD-4) Approval only where the child could do what a tainted span may not.** As written, Delphi's core workflow, research followed by a draft, asks for approval every time: scout output is `external_untrusted`, so the orchestrator reads it, then dispatches the `writer`. Proposed: a dispatch from a below-threshold turn needs approval only when the child's scope reaches past what a tainted span may already do, that is, shell, a worktree write, a host-run file or an outbound action (charter §4.3; spec 145). A read-only child, or one whose only writes are taint-marked local notes and drafts, starts without approval, at the tier the orchestrator's turn read, never higher. This keeps P0-2 (the child does not gain trust) and removes the approval from research, review and drafting.
2. **(OD-5) The approval names sources in words the operator can read.** Delphi ids alone ("note 7f3a") cannot be judged. The approval shows the operator each below-threshold source's title, host or file name, marked untrusted. These labels are shown only to the operator, never put into a model's prompt (R3 is about prompts).
3. **One key, editing optional.** The approval's default action is to approve as shown: Enter or `y` at a terminal, a single button in the app. Editing the objective is a secondary action. When exactly one dispatch is waiting, the words "yes" or "go" in an attended turn name it; with more than one, the approval asks which.
4. **Waiting is visible, never a silent denial.** A dispatch that waits for approval shows in Chat as a line in the stream ("waiting for your OK to dispatch <role>") and in the Work view. If it times out, the line says so, with a one-click retry. Chat never goes quiet.
5. **Notices go to the model and to a quiet "context" line, not to chat.** "N more matched", a skipped retrieval and a carrier's reading limit are told to the model. For the operator they appear in an expandable "context used" line under the reply (sources used, sources left out, by count), never as chat messages or errors.
6. **A carrier's limit is explained once, where it can be fixed.** A carrier without a proven zero-tool mode (§24.9 item 3) is marked in Settings › Connectors & CLIs: "the orchestrator reads untrusted sources as pointers on this carrier", with the fix (a provider key for talk-only turns). It is not repeated on every turn.
7. **"Do what you just said" works.** A follow-up in chat goes to the orchestrator, which can read every earlier turn (R4). It turns the follow-up into a dispatch under item 1. An acting role never has to answer "what did you just say" from a pointer.
8. **No chat turn ends in a refusal banner.** Every case in §24.2 to §24.9 has an answer path: pointers, a dispatch, or an approval. An acceptance test, **AC-8**, checks that no case shows a refusal or an error in place of a reply, in the app and in `delphi chat`.

**Estimate.** Items 3 to 8 add about 3 to 4 hours, mostly to A12-S5, plus a Settings line under spec 151. Items 1 and 2 add about 1 hour if approved.

### 24.11 Decisions (2026-12-15)

Decided by the operator on 2026-12-15 ("yes to both of your recommendations and 058-A12 is approved now. S1 can ship first."):
- **OD-1:** R4 and R5 approved, as revised in §24.8 to §24.10.
- **OD-2:** the acting threshold is `L3` (§24.8 P1-2(c)).
- **OD-3:** yes. A12-S1 ships first, alone.
- **OD-4:** yes, as §24.10 item 1 says.
- **OD-5:** yes, as §24.10 item 2 says.


### 24.12 Erratum 058-A12-E1: S1 stops the paste only where it causes refusals (2026-12-15)

**Approved by the operator, 2026-12-15, verbatim:** "follow your S1 recommendation but leave open the idea of expansion a la S3 as a later option."

**What the build found.** The builder of A12-S1 read the code before writing any and stopped. §24.8 P2-1(b) asks that layer files "stay findable through `kb_search`", but they never were:
- `memory/agents/<role>/` is not indexed (`kb::project_sources`);
- the layer's `context/` and `knowledge/` are indexed at `external_untrusted`, but `kb_search` filters them out (`allowed_sql`).

The paste is the only way they reach an agent today. Removing it from every span would take that context away from read-only spans, which receive it now without being refused.

**Changed rule for A12-S1 (replaces R1 for this slice):**
1. A span that holds any tool, or runs a harness with tools, gets no layer text and is not lowered on the layer's account. It gets one Delphi-written line giving how many project files exist, by store and tier only (§24.8 P2-1(a)).
2. A read-only span keeps the layer as today, as labelled data at its folder's tier. This is the pattern of the claim fix in #1235 and of R4.
3. §24.8 P2-1(b) is narrowed: the test shows that the layer's `context/` and `knowledge/` are still indexed, and that the count line is present whenever files exist. Findability by pointer, and indexing of `memory/agents/<role>/`, move to A12-S3.

**Left open (the operator's words):** expansion in the manner of S3, where ranked, pointer-based retrieval replaces the paste for read-only spans as well. That is a later option, decided when S3 is built. It is not part of S1.

### 24.13 Erratum 058-A12-E2: the chat turn goes talk-only when it needs untrusted text; read-time refusal only where Delphi cannot see (2026-12-15)

**Approved by the operator, 2026-12-15, verbatim:** "B is approved for chat, and your recommendation aobut tool use is directionally correct but i'd want to ensure access to delphi-owned tools even in native CLIs. if we see all we don't lose trust. that allows us to make alternative tools for specific actions if we run into friction"

**What the build found.** S5's builder stopped twice before pushing:
- R4 as written would take the orchestrator's own chat tools away: settings by prompt, timers, system inspection, raised decisions, research requests, and opening a Council. No other role holds them.
- P0-1 as written (read-time refusal in "a span that holds any tool") would end spec 145's tainted-span model. It would also remove reading untrusted project files, held research text, the strategist's citation checks, the distill step and host-raised spec 062 tasks.

**Changed rule 1 (replaces R4's "the orchestrator's turn is talk-only"):**
1. The orchestrator's attended chat turn runs as an acting span with its own tools, as before A12. Text below the acting threshold reaches it only as Delphi-written pointers (R3, S4).
2. When the turn needs that text, Delphi starts the talk-only process of R4: fresh, with no tools, under §24.9's carrier rules. That process reads the passages. What it wants done becomes a dispatch under R5 (card, `Proceed? [Y/n]`, or the operator's verbatim words).
3. The process that holds tools never receives text below the threshold.

**Changed rule 2 (replaces P0-1's scope):**
1. **Delphi-owned tools stay available in every span, native CLIs included.** A read through a Delphi tool is seen by Delphi. When it returns text below the threshold, it does not refuse: it taints the span as spec 145 says (lower ceiling, marked writes, network cut, cards for what the lowered ceiling does not allow).
2. **A native CLI's own tools in a tainted span** are gated by Delphi's `PreToolUse` hook (`bridge.rs`, spec 020 §8.3). From the taint onward, the hook answers each native call at the span's lowered ceiling: a write, a shell command or network access above that ceiling is denied or carded.
3. **Read-time refusal (pointers, not text) applies only where Delphi cannot see or gate:**
   - a native CLI read of text below the threshold on a carrier whose hook is not installed or not proven;
   - text arriving by any path that bypasses Delphi's tools and hook.
4. Where an action causes friction under these rules, the remedy is a Delphi-owned tool for that action, which Delphi can see and gate. Not an exemption.

**Unchanged:** R3, R5, R6, R7, §24.9 and §24.10 still hold. AC-A12-n tests for R4 and P0-1 follow these rules instead.

### 24.14 Erratum 058-A12-E3 (PROPOSED): the card follows the grants a child would hold; the reader's note is display only; claude's zero-tool mode is checked before sensitive input; a stale or replaced card cannot be approved (2026-12-15)

**Status: proposed. Not approved.** It changes authority (OD-4's criterion, P0-2(b), P0-3(a), R5's approval forms). It needs the cross-family red-team read before approval. The red-team read the first, second and third drafts, and its findings are taken below. **This revision (v4) has not been re-read, and a re-read is required.** Nothing here may be built before the operator approves it.

**Who decided what.** One point, E3-1 item 4 (the architect's spec drafts), was decided by the operator on 2026-12-15, verbatim: "go with [the architect] on this one". The conditions that narrow it are the architect's, taken from the red-team's findings, and the operator has not seen them. Every other choice below was made by the coordinating agent on the architect's recommendations while the operator was unavailable. They are not the operator's words, and the operator may overrule any of them.

**The constraint these items keep.** None of them takes a capability away from what `main` has, and none adds a step to what the operator does on `main`, and no gate is weakened to get that. Where a proof or check cannot be made, the turn or span runs as `main` runs it (refused, or on pointers). Parity for a turn that `main` does not have (the `claude` talk-only turn) is **not proven** until the builder has verified it; E3-3 says what is verified.

**E3-1. The card follows the grants of one evaluated launch plan, and the child is launched from that plan (replaces the example and the test in §24.10 item 1).**
1. The criterion is unchanged: a dispatch from a turn that read below the acting threshold needs approval only when the child's scope reaches past what a tainted span may already do (charter §4.3; spec 145).
2. **One evaluated plan.** The function that builds a child's launch produces a **plan object**, once: the role, the tier the child starts at, the exact native tools, the exact Delphi tools, delegation (`dispatch_agent`, `spawn_agent_pack`), timers, privileged settings, connectors, auto-approval, host-run files, outbound network, every write glob, the environment and the command line. The plan's **grant set** is derived from the plan object and from nothing else. The card shows the grant set, and a hash of the plan is part of the card.
3. **The same explicit check on both paths.** A plan needs no card only when every grant in it is on this closed list:
   - Delphi's read tools and capture tools (`worker_tools` for the role);
   - taint-marked local notes and drafts under the role's manifest globs, which never overlap the governed globs of spec 126 §15 A2 rule 7;
   - for the `architect` only, `propose_spec` (spec 126 §15 A2), as item 4 narrows.
   Any other grant (a shell, a worktree write, a host-run file, an outbound action, timers, delegation, privileged settings, a connector, auto-approval) needs a card, whatever the role is called. The check runs on the plan object on the no-card path exactly as on the card path, so a no-card launch is never checked less than a card launch. Research and review dispatches (scout, red-team, strategist, validator, advocate) hold only the first two entries and so need no card.
4. **The architect's spec drafts need no card, and only those.** *Decided by the operator, 2026-12-15, verbatim: "go with [the architect] on this one".* This is not a general exception for governed writes. A dispatch to the `architect` after a below-threshold read starts without a card only when all of these hold:
   - its plan's grant set is exactly the first two entries of item 3, plus `propose_spec`;
   - the plan's capability for `propose_spec` is bound to this invocation, workspace, project and mission (spec 126 §15 A2 rule 4);
   - `propose_spec` writes only what spec 126 §15 A2 rules 5 to 7 allow: a new file with the exact parsed status `draft`, created and never replaced, or a staged amendment or revision, never an edit to an existing file;
   - everything it writes is recorded as `external_untrusted` in daemon-owned storage before it is published (spec 126 §15 A2 rule 9).
   The operator-only rule for approval records (`specs/135` §20.3, GOVERNANCE §1.3 and §1.4, AGENTS.md), the cross-family red-team read every spec needs before approval, and the operator's own approval all stand. The residual risk is stated, not removed: a draft written from untrusted text reaches the operator without a card, and only that review and approval stand between it and an approved spec.
5. **Launched from the plan as evaluated, never resolved again.** When no card is needed, and after a yes when one is, Delphi launches the child **from the plan object that was evaluated and, on the card path, hashed into the card**. The launcher takes that object and no other input about tools, tiers or grants: it does not look up the role, the tools or the grants in any table after the evaluation. A card computed for the tier the child will start at **if the operator says yes** shows the powers that tier restores (timers, delegation, privileged settings and the rest); after the yes the child is launched from that same plan. If the plan cannot be launched as evaluated (a tool is missing, a host has changed), the dispatch fails with a visible line and a new card, and the plan is never rebuilt from tables.
6. The forecast of P1-1(c) (fewer than 1 in 5 dispatches need approval) is **untested** and may be low for work that writes to the worktree. The tripwire stands: more than 1 in 5 is reported. The strategist re-forecasts once A12-S5 has run on real chats.
7. **Tests:** a no-card plan holding any grant outside the list of item 3 is carded; a table or role change made after the evaluation does not change the grants of the child that is launched; a launch that cannot proceed as evaluated shows a line and re-cards; a research dispatch and a review dispatch start with no card and no click; the `architect`'s plan with `propose_spec` and nothing else starts with no card, and one with a shell or a worktree write is carded.
8. **The builder verifies the grant computation in code before the slice is built** (the role scopes read by `harness_decide`, the dispatch plan and the launch builders). This erratum is corrected to copy it if the code differs. This erratum does not read the code.

**E3-2. The reader's note is display data; it never enters the child's payload (replaces §24.8 P0-2(b)'s "shown fenced and labelled untrusted").**
1. A dispatch is two separate structures:
   - **Display:** the reader's note, the readable source names (OD-5), the tiers and the grant set. They are shown to the operator and to nobody else.
   - **Payload:** the operator's own verbatim words, the objective as approved, Delphi-written pointer ids, and the role. Only the payload is ever put into a child's launch.
2. No field of the display structure may be serialised into a child's prompt, objective, pointers, environment or files. The two are different types, and a test asserts that the payload builder cannot take a display field.
3. **What the reader returns.** The talk-only reader returns a note, pointer ids and **one constrained `role` field**: a value from Delphi's closed list of servable roles, checked against Delphi's role table. The role field is a suggestion. Delphi computes the grant set from its own role table, never from anything the reader wrote. A `role` outside the list, or any other free text in that field, drops the dispatch to "no role chosen" and asks the orchestrator. The objective is the orchestrator's draft, built from the operator's own words and the pointers, and not from the reader's note.
4. An operator who wants the reader's text used may choose "use this in the objective" on the card (the terminal's edit action does the same). The text then sits, in full, in the editable objective field and becomes the operator's text when they approve it. **This step is never required for an ordinary dispatch.** A dispatch approved or started without it carries the orchestrator's objective as shown.
5. The child reads the pointed sources itself (R5), and its reads taint it when they happen.
6. **Tests:**
   - a dispatch whose note contains a marker string starts a child whose launch contains no copy of the marker, in prompt, objective, pointers, environment or files; the same holds when the marker was in a source's text, and after an edit that removes the marker;
   - after "use this in the objective" the marker is present exactly as the operator saw it;
   - a reader turn that returns `role: scout`, then `role: red-team`, each with pointer ids, produces a dispatch that starts with no card and no click, as E3-1 item 3 allows;
   - a reader turn that returns a role not in the list, or free text, in the field produces no dispatch.

**E3-3. Claude's zero-tool mode is validated on an immutable, measured copy before any sensitive input is sent (replaces §24.8 P0-3(a)'s "covered by a canary test" for `claude`, and the third draft of this item).**
1. **One command line.** The talk-only command is built by one function. A test asserts that it is exactly the set of §24.8 P0-3(a): built-in tools empty, an empty strict MCP configuration, no hooks or setting sources, no session persistence, an empty temporary folder outside any repository.
2. **An immutable measured copy, with its dependencies pinned.**
   - Delphi runs `claude` only from a **private copy** that it made and measured: the executable and every file of the install that the executable loads at run time (for a script, the interpreter and the packages it loads), listed in a manifest of paths and hashes. The copy sits in a directory that only Delphi's user can enter (mode `0700`, files `0500`), that is outside every worktree and every folder a span may write, and that the path guard of every span denies.
   - Delphi keeps an open read-only descriptor on the executable for the life of the process, and **hashes it again from that descriptor after it has read the init event and before it writes any sensitive input**. A difference kills the process.
   - It starts the process with a clean environment: no `DYLD_*`, `LD_*` or `NODE_OPTIONS`, and no variable that names a library, a loader or a configuration folder outside the copy.
   - The operating system's own libraries are outside the manifest and are trusted as the operating system.
   - If the install cannot be copied whole, a manifest cannot be made, or the copy does not run (a signed or resource-dependent executable may not), `claude` talk-only runs on pointers.
3. **Positive validation, before sensitive input.** Delphi starts the process in its stream-JSON input mode and reads its init event **before it writes the operator's prompt, or any text below the acting threshold, to the process.** The event must be present and parse, and it must show **empty** `tools` and `mcp_servers`, and an empty value for every other field on a closed list of capability fields (for example `agents`, `plugins`, `skills`). A missing field, an unparseable event, a field not on the closed list that carries a non-empty capability list, or no event within a short timeout, is a failure, not a pass. A failure kills the process, and the turn runs on pointers.
4. **No handshake means pointers, and the prewarm does not replace it.** Where the pinned version emits its init event only after it has received a first user message, nothing can be validated before sensitive input, so the turn runs on pointers. There is no fallback to an earlier probe, no version floor, and nothing a background step records can stand in for the check of item 3. An isolation enforced outside the carrier (an operating-system or container sandbox that Delphi builds and tests) could replace the handshake only under its own amendment, which this erratum does not give.
5. **A prewarm that does the copy and the measuring, not the proving.** At daemon start, after an install or update of `claude`, and from `delphi doctor`, Delphi makes the private copy, its manifest and its descriptor, and notes whether the pinned version has a handshake. The copy is reused until its source's manifest changes. The prewarm is preparation. Item 3 runs on every turn, on its own process.
6. **What is and is not verified about parity.** `main` has no `claude` talk-only turn, so parity with `main` for this turn **is not proven** until the builder has measured, on a real `claude`, the turn's start time with the prewarm, whether the init event precedes the first user message, and whether the private copy runs. The erratum claims only this: every failure of items 2 to 4 runs the turn as `main` runs a turn that cannot be done safely (on pointers, with no error shown).
7. A refusal in any of these checks is never an error in chat. The turn runs on pointers, and the "context used" line says so (§24.10 item 5; AC-8).
8. `codex`, `copilot` and `agy` are unchanged (§24.9 item 3): pointers until a canary proves a zero-tool mode.
9. **Tests:** a changed byte in the executable, in a loaded dependency, or in the manifest, between the prewarm and the launch, refuses the launch; a changed byte after the init event and before the input kills the process; an environment variable that names a library path is dropped; a missing field, an unparseable event, an event with a tool, a server or an unlisted non-empty capability field, and a timeout, each run the turn on pointers.

**E3-4. Routing for the talk-only caller** follows spec 143 amendment 143-C2: eligibility first, then a keyed API endpoint, then a harness.

**E3-5. The operator's edit travels with the resolution (replaces the edit map).** There is no separate store of edits. An edit of the objective is part of the approval's resolution record, which carries the card id, the card's hash, the grant-set hash, the edited objective, and the operator's words if any. The child receives the objective in the resolution that approved it. A resolution without an edit uses the objective the card showed. The edit is applied to the dispatch that was resolved, and to no other. Test: two missions with identical payload hashes, an edit on one is not seen by the other.

**E3-6. A yes binds to the card the operator saw when they acted, and is accepted only from an input whose origin the client can show (replaces the third draft of this item; applies to every form of R5).**
1. **Capture at input.** At the moment the operator acts (a click, the first keystroke of a line, Enter at a prompt), the client captures a tuple from what it **has rendered**: the workspace id, the card id, the card's hash, and the card's deadline. It does not take them from what is pending later.
2. **The tuple proves which card was shown. It does not prove who typed.** So the form of the answer is decided by what the client can tell about the input's origin:
   - **The bound card action** (the button in the app, and a single keypress at `Proceed? [Y/n]` in a terminal on a real TTY) is accepted wherever the client can show it came from a user event: in the app the event must be a real user event (`isTrusted`) on the card's own button, and in the terminal the answer must be one key (`y`, `n` or Enter) read from the TTY in raw mode, never several bytes that arrived together, which is how a paste arrives.
   - **The words form** (a "yes" or "go" typed as chat text) is accepted only where the client can show that the line was typed: in the app, key events from the composer and no paste, drop or programmatic insertion contributed to the line; in a terminal, a TTY line with no bracketed-paste marker and no burst of bytes. **Where the client cannot tell typed from pasted or relayed input** (a pipe, a host session, a relay, a terminal that does not report paste, an app build without the event signal), **the words form is disabled** and the operator answers by the bound card action, which is always available.
   - An edit of the objective carries the same tuple and the same origin test as the answer it accompanies.
3. **Where the origin can be shown, the operator's friction is unchanged.** One key or one button, as §24.10 item 3 says, and the words form where it was already allowed. Where it cannot be shown, the card action is one key or one click, so no step is added over a terminal or a window that can show it.
4. **The daemon verifies, and rejects what does not verify.** It approves only when the card named by the tuple is the pending card, its hash matches, its deadline has not passed, the workspace matches and the origin flag from the client says "user event". It rejects a stale tuple, a missing tuple, a missing origin flag, and any form that cannot supply them (pasted text, a relayed message, a model's output, a pipe). A rejection shows a quiet line ("that card changed" or "answer the card with its button or key") with the card, and the operator answers again. It is never silently applied to another card.
5. **The terminal.** For `Proceed? [Y/n]` the prompt binds the card it printed, with its short hash, and one key resolves that tuple synchronously. For a "yes" typed at the ordinary chat prompt while a card is pending, the reader stamps the line with the card version rendered when its first keystroke arrived, checks that version again at Enter, and applies item 2's origin test. With more than one card waiting, "yes" asks which.
6. **Tests:** a yes typed against card X and processed after card Y replaced it approves neither and re-asks; a pasted "yes", a programmatic insertion, a piped answer and a relayed message are rejected, and the card's button or key still works; on a client that cannot report origin the words form is off and the card action works; a card past its deadline is rejected; two bytes arriving together at the prompt are not accepted as a key.

**Slices.** This erratum adds no slice. The work lands in A12-S5 parts 3 and 4. The added estimate is 9 to 13 hours (the evaluated plan and its launcher, the private copy and handshake, the resolution record, the tuple and the origin test).

**Unchanged:** R3, R5, R6, R7, §24.9, §24.10 (except as E3-1 corrects), §24.13 (E2).
