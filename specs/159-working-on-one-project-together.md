---
id: spec-159
title: "159: Working on one project together: join a shared project, see what teammates added, and use the org bundle in the coding tool"
author: architect
timestamp: "2026-12-23T00:00:00Z"
status: draft
release: "0.7.8"
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [collaboration, projects, bundles, onboarding, host-tools, 0.7.8]
---

# Spec 159: Working on one project together

> **Release:** `0.7.8`. **Author:** `architect`. **Status:** draft, a proposal and not permission to build. It needs its cross-family review (`specs/153`) before approval.

## 1. Scope

A small group of close colleagues works on one real project from January 4, 2027. They share it through git. Each person has their own Delphi install and works mostly in their coding tool.

What goes wrong for the second person today, in their words:

1. "I cloned the project and Delphi will not let me register it. It says the marker is not in my registry."
2. "I pulled. What did the others add? My agent does not know either."
3. "Our bundle has a skill and our goals. My coding tool cannot find the skill, and the strategist does not know the goals."
4. "The bundle in our repository changed. `update` refuses and tells me to add it again, and I cannot see what changed."

This spec fixes those four, and one small claim defect.

**Decided by the operator, 2026-12-23, and not open here:** syncing through git is fine; pointers over full research; no agent-to-agent channel; terminal-only add and edit is fine; the coding-tool plugin may be the main surface; one project is what the operator sees, never a daemon; no Xenia in this test; onboarding must not be a poor experience.

### Non-goals

- No sync, fetch, pull, commit or push by Delphi. People use git.
- No messages between agents of different people, and no Xenia.
- No app or console screen. The app is a later slice (§8).
- **No change to which project the app works in.** Today work started in the app carries no project (`crates/delphi-engine/src/app_requests.rs`). The companion amendment to `specs/138b` that gives work in the app a project fixes it (§4.1 item 8).
- No signing requirement and no change to what a signature means.
- No import of a teammate's claims or sources into the reader's library.
- No notice of work on branches other than the upstream of the current one.

## 2. Premises

Checked by reading the files on 2026-12-23, unless marked **unverified**. Each slice confirms its premises at its own base. A premise that fails comes back in the pull request body.

1. `register` refuses a marker whose id this workspace does not hold (`crates/delphi/src/home.rs:291-299`). It suggests `relink` or `project clone`, and neither helps: both need the id registered (`home.rs:354-367`; `specs/058` §23.3.2).
2. `workspace_for_registration` runs before that refusal and can create a workspace (`crates/delphi/src/project.rs:77-102`, `159-168`). A refused `register` can leave a workspace that names a project it does not hold.
3. `init` on a folder with the whole scaffold prints "already present; no files will be changed" and does not register it (`project.rs:273-288`).
4. A marker id registered nowhere is ignored in silence (`crates/delphi-engine/src/scope.rs:230-231`; `specs/058` §23.3.1 row 2). The host is told to run `delphi project init` (`crates/delphi-engine/src/mcp_project.rs:467-496`), which premise 3 makes useless.
5. The host tools list and read `_index.md` and the Markdown under `specs/`, `plans/`, `context/` and `research/` (`mcp_project.rs:18`, `94-107`). Mission findings are written to the workspace, not the project (`crates/delphi-engine/src/finding_record.rs:424-441`).
6. A project's research is written to `<project>/research/topics/<id>/`. The record's `claims` list holds ids (`crates/delphi-engine/src/research_record.rs:649-655`), and the claims live in the library of the install that ran it.
7. A topic is hidden from host tools when a source it read cannot be read here (`research_index.rs:353-371`; `evidence_pack.rs:9-14`, `255-292`). A teammate's sources are not in the reader's library, so the teammate's topics should be hidden. **Read from the code; not run.**
8. A private topic is written in the same project folder with `private: true`. Nothing found keeps it out of a commit.
9. `get_agent` packs already carry a bundle's guidance, rules and skills for the role (`crates/delphi-engine/src/mcp_packs.rs:743-746`; `specs/024` §10.2). Skill bodies over 3 KiB, or past 6 KiB in all, are named only (`bundle_load.rs`).
10. `list_skills` and `get_skill` read the release's skills only (`mcp_packs.rs:496-532`). A bundle skill that is only named in the pack therefore cannot be opened.
11. The org-context slice reaches Delphi's own spans only (`specs/026` §11.1). `org_context::build` is public, deterministic and needs no daemon (`org_context.rs:163`).
12. The pack fingerprint behind `list_roles` does not include `local/bundles.lock` (`mcp_packs.rs:300-325`), so its hashes can be stale after a bundle change.
13. An unsigned bundle has no publisher to continue, so `update` refuses a later version and `add` accepts it (`bundle_add.rs:324-328`; `specs/024` §2.3). A re-add keeps the order and the skill-role narrowing, and resets a one-off trust raise (`bundle_add.rs:461-475`). `apply` can already be bound to one expected hash.
14. A remote claim is renewed when `by` matches, and released on the same test (`crates/delphi/src/claim_refs.rs:323`, `380`). `by` defaults to the branch name (`:355`). `machine` is stored but not compared.
15. **Unverified:** the `repo_*` tools of `specs/157` §4 are not built. No tracker file for slice R2 was found.
16. **Unverified:** whether seats of a host-run Council (`specs/123`) call `get_agent` themselves.

## 3. What this amends

| Approved text | Change |
| :-- | :-- |
| `specs/058` §23.3.1 row 2 | An id registered nowhere is still not a project and still not held. When §4.1's conditions hold, the folder is also reported as joinable. |
| `specs/058` §23.3.2 | Adds `project join`. `relink_commit` stays the only code that changes an existing record's root (R2). |
| `specs/058` §23.5 D6 and AC-30 | **Withdrawn.** Keeping the marker out of git would stop every teammate from joining. The marker is committed on purpose. R3 still catches a second live copy in one home. |
| `specs/105` §3 | Adds at most one collaboration line to the brief (§4.6). |
| `specs/062` §4.1 | Adds one read-only tool, `project_news`. `list_skills` and `get_skill` cover added bundles. |
| `specs/106` §3 item 4 | The pack fingerprint includes the bundle lock. |
| `specs/026` §3.1 | The same roles get the slice through `get_agent` too. |
| `specs/024` §2.3, §4.3, AC-2 | Adds `bundle review`. `update` still refuses an unsigned later version, and its message names `review`. |
| `specs/024` §6 row 9 | Unchanged in effect: a bundle found in a folder is named, never added. |
| `specs/112` §2 | Adds the shared research note, and an ignore file for private topics. |
| `specs/135` §14.11 items 4 and 6 | The holder is `by` and `machine` together. |

## 4. Design

### 4.1 Join a shared project

`delphi project join [path]` joins a clone under the project's own id.

1. **Conditions, all checked before anything is written:**
   - the folder is the top of a git work tree;
   - `.delphi-project` is well formed, read by the one reader (`project_marker.rs`), and its id is the one in the file committed at `HEAD`;
   - the id is in no registry of this Delphi home, in any workspace;
   - the folder is not held, and is inside the bounds of `specs/058` §23.2 R9.
2. **One question, at a terminal:** `Join this shared project? Folder: <path>. Shared from: <origin address, credentials removed>. [y/N]`. The project id is shown below it. A session without a terminal, or a seat (`DELPHI_SEAT=1`), is refused with the command to run. There is no `--yes`.
3. **On yes:** the workspace is chosen, or created only now. Both registries are written by `register_and_list` under the existing locks, and all conditions are checked again under the lock. The workspace is the one `workspace_for_registration` picks today. The marker and the project's files are not changed.
4. **One route in.** `project register` and `project init` in a joinable folder ask the same question. No refusal of `register`, for any reason, leaves a new workspace.
5. **What stays held or refused.** Moved, Copy, Ambiguous and malformed cases behave as today. An untracked marker with an unknown id is refused, and the message says why.
6. **What it prints next**, in this order: that the project is joined; for each committed `bundle.toml`, the exact `delphi bundle add <folder>` command (nothing is added, at most five are named); how to connect the coding tool if it is not connected; and the project's name as the app shows it.
7. **In the coding tool**, a joinable folder is reported in fixed words: `This folder is a shared Delphi project that is not joined on this machine. Ask the operator to run delphi project join.` No text from the marker or the repository is included. This replaces the wrong `project init` advice.
8. **Where joining ends.** The teammate's coding tool and app both work in the joined project. The coding tool does so by its folder. The app does so through the companion amendment to `specs/138b` that gives work in the app a project, a dependency that this spec does not build. Until it is on `main`, work started in the app has no project when the workspace holds several, and the guide says so.

**R1 holds.** A marker never joins, selects or activates anything. The operator's answer does.

**Files:** `crates/delphi/src/project.rs`, `crates/delphi/src/home.rs`, `crates/delphi/src/main.rs` (`CMDS`), `crates/delphi-engine/src/scope.rs`, `crates/delphi-engine/src/mcp_project.rs`, `docs/guides/joining-a-shared-project.md` (new).

### 4.2 The bundle's skills and goals in the coding tool

1. **`list_skills`** also lists the skills of active bundles, each as `bundle:<org>/<bundle>/<skill>`, with its description, version, provenance and roles.
   - The prefix means a bundle skill can never replace a release skill of the same name.
   - The rules of `bundle_load::skills` decide what is listed: operator narrowing, team shadowing, higher order wins. A skill narrowed to no role is not listed.
2. **`get_skill`** takes that name and serves the body after the same verified read and no-relaxation check, with one provenance line. The existing size limit and `section` argument apply. Scripts are never served.
3. **Goals.** For a role whose manifest lists `org-context`, `get_agent` ends with the slice from `org_context::build`, for the active project only.
   - It keeps its own 4 KiB cap and its fixed sentence that it informs and authorizes nothing. It is fenced as data.
   - It is outside the pack: it does not count toward the pack's size limits and does not change `pack_hash`.
   - An `unchanged` answer still carries it, because goals can change while the role does not.
   - It is added in the tool's answer, not in `Packs::pack_for`, so prompts built from packs do not change. Council and Panel Round 1 stays blind. If premise 16 is true, the slice adds a way for such a seat to be left out, and tests it.
4. **Fingerprint.** `sources_fingerprint` includes `local/bundles.lock`.

**Files:** `crates/delphi-engine/src/mcp_packs.rs`, `mcp_host.rs`, `bundle_load.rs`, `org_context.rs`.

### 4.3 Review a bundle that changed after a pull

`delphi bundle review [name]` is for an unsigned bundle whose recorded source is a folder.

1. It compares the added copy in the cache with the folder, offline. If nothing changed, it says so and exits 0.
2. It shows the version, the files added, removed and changed, and the changelog. For everything that reaches an agent's instructions (guidance, rules, skills, roles, deny lists) it shows the full text difference, with control characters removed. Knowledge files are listed by name.
3. It asks once, at a terminal: `Use this version? [y/N]`. There is no `--yes`. A seat is refused.
4. On yes, it re-adds through the existing `apply`, bound to the hash it showed. If the folder changed in between, nothing is added.
5. Order and skill-role narrowing are kept. A one-off trust raise ends, as today.
6. It accepts only unsigned to unsigned, from the same recorded folder and with the same org and name. A signed bundle, or a change between signed and unsigned, is sent to `update` or `add` with today's rules.
7. If the bundle's file list does not match its files, it refuses, and says the author must rebuild the bundle's manifest and commit it.

**Files:** `crates/delphi/src/bundle_cmd.rs`, `bundle_life.rs`, `bundle_add.rs`, `main.rs`.

### 4.4 What teammates added

One read, three places: `delphi project news`, the read-only tool `project_news`, and one brief line.

1. **Range.** From the commit last looked at to the newest commit of the current branch's upstream (`origin/HEAD` if there is none, then `HEAD`). It never fetches, and every answer says `as last fetched <time>`, or `fetch time unknown`. An item not yet in the reader's own branch is marked `not pulled yet`.
2. **First look, or a last-looked commit that is gone:** the last 14 days, and the answer says so.
3. **Whose.** Commits by the reader's own configured `user.email` and merge commits are left out. With no email set, all are shown and the answer says so.
4. **What.** Added and changed files, grouped as specs, plans, context, research, and added bundles that live in this project. All other files are one number. At most 30 items, then `and N more`.
5. **An item** is a path, `added` or `changed`, the short commit, the date and the author name. A file `mcp_project` already serves also has a one-line title. A topic it hides stays hidden, title included. No file body, difference or commit message is returned. The agent opens the file with the tools it has.
6. **Last looked** is kept in the workspace's private layer for the project (`local/projects/<id>/`), never in the repository. The previous value is kept, and `--previous` shows that list again. The brief never moves it (OD-1 says what does).
7. **Git policy.** `specs/157` §4 item 2 applies as written: fixed arguments, `GIT_*` cleared, no hooks, helpers or fetch, bounded output, a 10 s limit. The launcher is one shared module, so slice R2 of 157 and this slice do not write two.
8. **Who is offered it:** a host session whose folder resolves to the active project. A guest or a narrower key gets `not_offered`.

**Files:** `crates/delphi-engine/src/repo_git.rs` (new, the launcher), `project_news.rs` (new), `mcp_host.rs`, `crates/delphi/src/project.rs`, `crates/delphi/tests/spawn_sites.toml`. **The last one is gate-changing, so the operator merges S4 at a terminal.**

### 4.5 Share claims and links, not the full research

1. When a project's run ends `done` or `partial`, code writes `research/shared/<topic-id>.md`: the question, then for each claim its text (at most 300 characters), its status word, and the `https` address of each source it rests on. A source id is added for the person who ran it.
2. **Never in it:** quotes, passages, the answer, queries, or a claim with no public address.
3. **All or nothing on privacy.** If anything the topic's runs read carries `library_private`, `personal`, `internal` or `confidential`, or cannot be read, no note is written. One claim may paraphrase a private source without naming it, so claims are not sorted one by one. If a topic gains such a mark later, the note is removed, and Delphi says when git already tracks it.
4. **Private topics stay out of git.** When a project topic becomes `library_private`, `personal` or `confidential`, Delphi writes a `.gitignore` holding `*` inside that topic's folder. If git already tracks files there, Delphi says so and changes nothing.
5. `delphi research share <topic-id>` writes the note for a topic that already exists, under the same rules.
6. **For the reader** it is an ordinary project Markdown file, so search, reading and `project_news` work with no new code. It is `external_untrusted`, whatever its status words say. Nothing enters the reader's library.
7. Delphi never commits. The person decides.

**Files:** `crates/delphi-engine/src/research_share.rs` (new), `research_record.rs`, `evidence_pack.rs` (the call after a run), `crates/delphi/src/main.rs`.

### 4.6 The brief line

At most one line, from fixed words and numbers, first match wins:

1. joinable: the sentence of §4.1 item 7;
2. an added bundle in this project changed: `An org bundle in this project changed. Ask the operator to run delphi bundle review.`;
3. news: `Teammates added 3 specs and 1 plan since you last looked (as last fetched). Call project_news.`

It has 500 ms of the hook's 2 s. Past that, or on any error, it is left out. The 1,500 character limit does not change. Each slice adds its own case.

**Files:** `crates/delphi-engine/src/host_hooks.rs`.

### 4.7 Two people, one slice

A remote claim is renewed or released only when `by` and `machine` both match. Otherwise it is refused, and the message names the machine. `--take` works as today. One person with two machines, or two Delphi homes, uses `--take`; the message says so.

**Files:** `crates/delphi/src/claim_refs.rs`, `claim_refs_tests.rs`.

## 5. Security and trust rules

1. **Everything from a teammate is data.** Files, titles, author names, commit dates and shared notes are `external_untrusted`, fenced, cut to one line and stripped of control characters. None is ever an instruction or an approval.
2. **Names can be forged.** Anyone who can push can write any author name. The answer says `author names are as written in git`. No decision reads them.
3. **Joining trusts nothing in the repository.** It ratifies no spec, adds no bundle, raises no tier and runs nothing.
4. **Only a person at a terminal** joins a project or accepts a changed bundle. No host tool, seat, daemon method or relay route does either.
5. **A bundle's skills and goals reach agents only after the operator added that exact content.** A pull changes the folder, not the added copy.
6. **No new outbound path.** Nothing here uses the network.
7. **Stated residual.** A teammate who can push can change a skill that a colleague then accepts in a hurry. The full text difference in §4.3 is the control. A signature would prove who made the change, not that it is good.

## 6. Acceptance criteria and verification

Every slice runs the three repository gates (`AGENTS.md`). All tests use temporary homes and local bare remotes.

| AC | Slice | Criterion | Test |
| :-- | :-- | :-- | :-- |
| AC-1 | S1 | In a clone with an unknown committed id, `join` answered yes registers it under the same id; the work tree has no change | `cargo test -p delphi project_join` |
| AC-2 | S1 | Answered no, without a terminal, or with `DELPHI_SEAT=1`: refused, and the home is byte-for-byte unchanged | same |
| AC-3 | S1 | Untracked marker, id differing from `HEAD`, malformed marker, a folder below the top, and an id live elsewhere in this home are each refused with their own reason; Moved, Copy and Ambiguous tests are unchanged | same, and the `scope` tests |
| AC-4 | S1 | `register` and `init` in a joinable clone ask the same question; no refused `register` leaves a new workspace | same |
| AC-5 | S1 | The host line is the fixed sentence, also when the folder name and marker hold instruction-like text; credentials in the origin address are not printed | `cargo test -p delphi-engine scope` |
| AC-5b | S1, with the 138b amendment | After a join, a mission started in the app and a session in the clone are both stamped with the joined id, without restarting the daemon | `cargo test -p delphi --test shared_project` |
| AC-6 | S2 | `list_skills` shows a bundle skill with its prefix; `get_skill` serves a body over 3 KiB; a changed cache file is refused; a release skill of the same name is unaffected; a script is never served | `cargo test -p delphi-engine mcp_packs` |
| AC-7 | S2 | Each `org-context` role gets the active project's goals from `get_agent`, also with `unchanged`; `builder` does not; `pack_hash` is the same with and without goals; a Round 1 prompt holds none | same, and the Council prompt test |
| AC-8 | S2 | After a bundle is added, `list_roles` in a running server shows the new pack hashes | same |
| AC-9 | S3 | After a folder bundle changes, `review` shows the skill's text difference; yes re-adds and keeps order and narrowing; no changes nothing | `cargo test -p delphi bundle_review` |
| AC-10 | S3 | A folder changed after it was shown, a signed bundle, another org or name, and a stale file list are each refused; a trust raise is reset | same |
| AC-11 | S4 | With two authors, the list has only the other's files, marks unpulled ones, and hides a hidden topic's title; a rewritten history falls back to 14 days | `cargo test -p delphi-engine project_news` |
| AC-12 | S4 | Planted hooks, pagers, filters and helpers never run; nothing is fetched; a file name or author holding control characters or instructions appears only as fenced one-line data | same |
| AC-13 | S4 | The brief has one line of fixed words and numbers, stays under 1,500 characters, and is printed in time when git hangs | `cargo test -p delphi-engine host_hooks` |
| AC-14 | S5 | A public topic gives a note with claim text and addresses, and no quote, query or answer; a topic with one private source gives none; a private topic's folder is ignored by `git status` | `cargo test -p delphi-engine research_share` |
| AC-15 | S6 | Two homes with the same `by`: the second claim and the second release are refused, naming the first machine; `--take` works; a renewal from the same home works | `cargo test -p delphi claim_refs` |
| AC-16 | S1 to S5 | End to end, below | `cargo test -p delphi --test shared_project` |

**AC-16, end to end.** Two throwaway homes, A and B, and one bare git remote.

1. A registers a project, adds a spec and an unsigned bundle in a subfolder (one skill over 3 KiB, one goal), commits and pushes.
2. B clones and joins. B's project id is A's.
3. B adds the bundle with the command `join` printed. B's host tools list and open the skill, and `get_agent` for `strategist` shows the goal.
4. A adds a plan and a shared research note, changes the skill, and pushes. B fetches: `project_news` lists A's files as not pulled yet.
5. B pulls. The brief names the changed bundle. The old skill text is still served until B runs `bundle review` and says yes. Then the new text is served.
6. B can read A's note, and B's library holds none of A's claims.
7. With the 138b amendment on `main`: B starts work in the app with no pointer typed. A build uses the joined project's folder, and a handoff left by B's coding tool is listed in B's app.

Each slice adds its own steps to this test.

**By hand, before January 4:** one colleague on their own machine follows the new guide from a fresh install to the first `project_news`. Every place they stop or ask is written down and fixed, or listed.

## 7. Slices

In order of use. Each branches from `origin/main` after this spec merges, and is useful alone.

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| S1 | Join, its brief line, the guide | §4.1, §4.6 | none; AC-5b and AC-16 step 7 wait for the 138b amendment |
| S2 | Bundle skills and goals in the coding tool, the fingerprint fix | §4.2 | none |
| S3 | `bundle review`, its brief line | §4.3, §4.6 | none |
| S4 | `project news`, the tool, its brief line (gate-changing) | §4.4, §4.6 | none; shares the launcher with 157 R2 |
| S5 | Shared research notes, private topics kept out of git | §4.5 | none |
| S6 | The claim holder is `by` and `machine` | §4.7 | none |

## 8. Simpler Alternative Considered

**A guide and no code:** each person runs `project clone` or deletes the marker, reads `git log`, and re-adds the bundle after each pull.

Rejected. `project clone` does not work here (premise 1). Deleting the marker gives every person a different project id and a change to commit by accident. The agents would still not know the team's skills and goals, which is the point of the test.

**Left for later:** a news view in the app, news from other branches, a teammate's claims in the reader's library, and signing for a small team.

## 9. Options considered (`specs/124` §7)

The question is how a second person gets the project, its news and its bundle on their own machine.

1. **Conventional: a shared server** that holds the project registry, an activity feed and the bundles.
   - **Test:** two homes signed in to one server see the same project and feed.
   - **Why not chosen:** it adds accounts, hosting and an outbound path for a handful of people who already share a git remote. The operator decided that git is enough.
2. **Removes a named constraint ("a project id must first be known to this install"): accept any well-formed marker without asking.**
   - **Test:** a clone is active on first use, with no command.
   - **Why not chosen:** a repository's own file would then activate a project. That breaks R1 of `specs/058` §23.2, and any cloned repository could do it. One question costs seconds.
3. **By a named method, local-first design (each install keeps its own state, and the shared medium only carries files): explicit join, a local read of git history, and explicit acceptance of bundle changes.**
   - **Test:** AC-16, with no network beyond a local bare remote.
   - **Chosen.** It uses what people already do, adds no authority, and every shared thing stays data until its reader accepts it.

## 10. Open decisions

1. **OD-1: does reading the news in the coding tool count as "looked"?** Recommendation: yes. A complete list from the tool or the command moves the mark, and `--previous` brings the last list back. Otherwise the brief repeats old news to anyone who never opens a terminal. The cost: an agent may read the list and not mention it.
2. **OD-2: should full research topics stay out of git in new projects?** Recommendation: yes. `project init` writes a `.gitignore` for `research/topics/` when it creates a new scaffold, so people share the short notes of §4.5. Projects that exist today do not change. This fits "pointers over full research", and it keeps copied passages of other people's pages out of the repository. If yes, it is built in S5.
3. **OD-3: what must be in 0.7.8 for January 4?** Recommendation: S1 to S4 and the 138b amendment hold the release. They are the three things the operator named on 2026-12-23: joining, seeing what teammates added, and the bundle in the coding tool. S5 and S6 go in if they are ready and do not delay it. Until S5, people keep private topics out of git by hand, and the guide says so. Until S6, each person uses their own branch name.
