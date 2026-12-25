---
id: rewrite-claims-and-finishing
title: "Claims, preflight, finish and the tracker"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, building-delphi]
---

# Claims, preflight, finish and the tracker

Several sessions build Delphi at the same time, often from the same specs. This chapter describes the tools and habits that stop them from doing the same work twice, and that catch forgotten chores before a pull request is merged. Builders use most of it. The operator uses a few parts at a terminal.

The parts, in the order a builder meets them:

1. A **claim** says "this piece of work is being done". A claim is on a **slice**: one buildable piece of an approved spec, listed in the tracker or as a slice heading in the spec. Slice ids are short and not uniform (`S0`, `C1`, `K3b`, `E2`). A **free key** is the same idea for work that has no slice, such as fixing a red `main`.
2. The **tracker** records the state of each slice, one file per slice.
3. The **finisher**, `delphi forge finish`, regenerates generated files, checks the tracker and can run the gates. The **gates** are the three commands that `AGENTS.md` requires before a commit: the tests, Clippy and the lint.
4. `delphi forge ready` takes a pull request out of draft safely.
5. **Preflight**, `delphi forge preflight`, says what stands between a pull request and a merge, and which command to run next.
6. **Sync**, `delphi forge sync`, brings a branch up to date with `main` and settles generated files by rule.
7. The **forge block** in the session brief is a short summary that tells a session who is building what and which claims are live.
8. The **stop check** asks a builder subagent once to finish before it stops.

The **holder** of a claim is whoever made it: the name given with `--by` or, by default, the git branch checked out at `--repo` [135/2#2, 135/2#3]. The holder is a label. A slice claim records no session handle, so it cannot say which session made it, and the brief never shows the label [review:g5-f44].

Neighbouring chapters: "Merging to main" (what `delphi merge` does), "Tests and CI" (what CI runs, and `delphi ci why`), "Sharing one machine: builds, lanes and worktrees" (build slots, the merge lane, `forge status`), and "Red-team reads and cross-family review" (`request_review`).

## What these tools may and may not do

- **CLAIM-1.** A claim is a courtesy between sessions, not a lock on the repository. It binds only sessions that ask. Nothing refuses a pull request because its slice is claimed. [135/1.1#5, 135/4.4#2]
- **CLAIM-2.** Nothing in this chapter merges, approves, or lets a model seat act. A claim widens nothing: it is a file in the operator's home that cooperating sessions read. [135/1.1#5, 135/10#2]
- **CLAIM-3.** A claim never blocks the operator. `--take` always works, because a stuck claim must not stop the operator. A take is printed and recorded. [135/10#2, 135/14.11#12]
- **CLAIM-4.** These jobs are commands and not only written advice, for two reasons. The written advice to look at open pull requests first was broken twice, and an open pull request appears only when a session pushes, hours into a slice. The chores and merge checks are deterministic, and deterministic work belongs in code, not models. [135/1.2#3, 135/1#3, 135/1#4, 135/15.1#2]
- **CLAIM-5.** The `forge` commands do not need the daemon. [135/3#3]
- **CLAIM-6.** Contracts negotiated between sessions (a card's shape, an app grant row, a field another workstream needs) are not specified here. Each is settled by an amendment of the spec that owns it, and the request and answer travel in the messenger envelope. A session asks the owner rather than building in the owner's workstream. The reason: a forge rule would duplicate the owner's spec and would hold no authority over it. [135/20.7#2]

## Claiming a slice

```
delphi forge claim <spec> <slice> [--by <holder>] [--ttl <dur>] [--take] [--local] [--repo <dir>] [--home <dir>]
```

[135/4.1#2, 135/14.11#7]

### What may be claimed

- **CLAIM-7.** `<spec>` is a number, a file stem or a unique prefix, resolved against `<repo>/specs`. A spec that does not exist is refused (exit 2). [135/4.1#3]
- **CLAIM-8.** A spec whose `status:` is not `approved` is refused (exit 1). A draft is a proposal, not permission (No Spec, No Build). [135/4.1#3]
- **CLAIM-9.** One form of slice id is valid everywhere, in claims and in the tracker: letters, digits, dots and hyphens, starting with a letter or digit, up to 32 characters (`^[A-Za-z0-9][A-Za-z0-9.-]{0,31}$`) (decided, not built). Anything else is exit 2. The reason: with two forms, some ids can be claimed but not tracked, and others tracked but not claimed. An existing id that contains `_` or `§` is still accepted, so that no current work becomes impossible to claim or finish. Case is ignored when claims are compared. [135/4.1#4, 135/14.11#4, review:g5-c29]
- **CLAIM-10.** The tracker is read, not trusted. When it has entries for the spec:
  - a slice it does not list is claimed with a warning that names the slices it does list;
  - an entry whose state starts with `built and merged` or `merged` adds a warning that the slice may be done.

  Neither refuses the claim, because the tracker is free prose. The warning reads both per-slice files and table rows (CLAIM-54). [135/4.1#5, 135/5.3#3, 135/14.10#7]
- **CLAIM-11.** `--by` defaults to the branch named in `<repo>/.git`. A worktree's `.git` file is followed to its `HEAD`, and no git process runs for this. With a detached head there is no branch, so `--by` is required. [135/4.1#6]
- **CLAIM-12.** A guard also checks where a slice claim is made from. The chapter "The orchestrator: routing, briefing and delegation" owns the rules on where a slice may be claimed. In short: the guard refuses a checkout on the default branch, a worktree that already holds a live claim for another spec, and a shared folder with uncommitted changes. In the session's own worktree and branch, uncommitted changes give a warning and the claim is recorded (decided, not built). [135/22.4#12, 135/22.12#34, 135/22.12#35, review:g5-f51, review:g2-d12]

### Slices of an amendment

An amendment can still be a draft when its parent spec is approved, so the parent's status alone is not enough [135/22.8#2]. The rules in this section are (approved, not built).

- **CLAIM-13.** For a slice id that matches `^A([0-9]+)-` (case ignored), the number `k` is the amendment's number, and `forge claim` checks that amendment's own approval as well. Every new slice of an amendment must carry the amendment's prefix (`A<k>-`), because without it a draft amendment's work passes on the parent spec's approval. Slice ids without that prefix are checked only as in CLAIM-8. [135/22.8#2, 135/22.8#14, review:g5-c31]
- **CLAIM-14.** To find the amendment, the command looks for headings of level `##` or `###` that match `^#{2,3} \S+ Amendment <spec number>-A<k>\b`, case ignored. `<spec number>` includes a letter suffix such as `005b`. No match is exit 2 (`no amendment <spec>-A<k>`). More than one is exit 2 (`ambiguous`, listing their line numbers). [135/22.8#3, 135/22.8#4, 135/22.8#5]
- **CLAIM-15.** The section runs from the heading to its first subheading. Its status is the first of these that appears in it, compared with case ignored [135/22.8#6]:
  1. a line starting `**Status:`; the status is its first word [135/22.8#7];
  2. a line starting `**Approved by` or `> **Approved by`; the status is approved [135/22.8#8];
  3. the heading's parenthetical, when its first word is `approved` or `draft` [135/22.8#9].
- **CLAIM-16.** An approved amendment goes on to the parent's frontmatter check. Any other status is refused (exit 1) with `<spec>-A<k> is <status>, not approved: a draft amendment is a proposal, not permission to build`. No readable status is refused (exit 1) with `without a readable status`; those slices stay refused until their spec records a status. [135/22.8#10, 135/22.8#11, 135/22.8#12, 135/22.8#13, 135/22.12#53]

### What a claim does

- **CLAIM-17.** On this machine, `claim` behaves as follows:

| Situation | What `claim` does | Exit | Source |
| :-- | :-- | :-- | :-- |
| No claim on this repository, spec and slice | Records it and prints `claimed <spec> <slice> for <holder> until <time>` | 0 | [135/4.2#3] |
| A live claim by the same holder | Renews it with a new expiry | 0 | [135/4.2#4] |
| A live claim by another holder | Refuses, naming the holder, its branch, its worktree, when it was made and when it expires | 1 | [135/4.2#5] |
| The same, with `--take` | Records the new claim with `took_from: <old holder>` and prints that | 0 | [135/4.2#6] |
| An expired claim by anyone, the same holder included | Replaces it, printing that the old one had expired. For the holder's own expired claim it says this too, and not `renewed`, because someone else could have held the slice meanwhile (decided, not built) | 0 | [135/4.2#7, review:g5-c30] |

- **CLAIM-18.** A claim lasts 8 hours by default (`--ttl` changes it). A holder renews by claiming again, or with `forge finish --body` (CLAIM-73). Claims expire because a lock held too long stops everyone else. [135/4.2#10, 135/11#2, 135/5.4#3, 135/14.11#3]

### The local file

- **CLAIM-19.** Claims are kept in `$DELPHI_HOME/forge/claims.json`, as `{"version": 1, "claims": [...]}`. Each claim is `{repo, spec, slice, by, branch, worktree, at, expires, took_from?}` with RFC 3339 times. The directory is mode 0700 and the file 0600. [135/4.3#2]
- **CLAIM-20.** Every read-modify-write holds the lock `$DELPHI_HOME/forge/claims.lock` (`delphi_core::lock::with_lock`) and writes atomically (`write_atomic`). When two sessions claim at once, exactly one wins. [135/4.3#3]
- **CLAIM-21.** `repo` is the canonical path of the repository's common git directory (a worktree's `.git` file is followed through `commondir`). So every worktree of one checkout names the same repository. [135/4.3#4]
- **CLAIM-22.** A malformed file is not overwritten. The command fails with exit 4 and names the file. [135/4.3#5]

### Claims that other machines can see

The local file binds only one `$DELPHI_HOME`. Sessions run on more than one machine and in more than one home, so a claim is also written to the remote [135/14.11#3, 135/4.4#2, 135/8#5].

- **CLAIM-23.** On `origin`, a claim is the ref `refs/delphi/claims/<spec>/<SLICE>`. `<spec>` is the spec's number, or its stem when it has none. `<SLICE>` is the slice id in upper case. A slice id that cannot be part of a ref name (non-ASCII, containing `..`, or ending in `.` or `.lock`) is claimed on this machine only, with a note. [135/14.11#4]
- **CLAIM-24.** The ref points at a commit with no parent and the empty tree. Its message is `delphi claim <spec> <slice>`, a blank line and one JSON object: `version`, `spec`, `slice`, `by`, `machine`, `branch`, `at`, `expires` and, after a take-over, `took_from`. The author is the fixed `delphi <claims@delphi.invalid>`. It is a commit and not a blob because git's push rules refuse to update a ref outside `refs/heads` and `refs/tags` that holds a blob or tree. [135/14.11#4]
- **CLAIM-25.** `machine` is a random id, `m-` and 12 hexadecimal digits, made once and kept in `$DELPHI_HOME/forge/machine-id`. It holds no host name, user name or address. [135/14.11#4]
- **CLAIM-26.** Every write is one compare-and-swap push: `git push --porcelain --no-verify --force-with-lease=<ref>:<expected> origin <new>:<ref>`. A new claim expects nothing. A renewal, a take-over or the replacement of an expired claim expects the commit it read. A release pushes `:<ref>` with the same lease. The receiving git checks the expected value, so of two sessions that claim at once exactly one wins. [135/14.11#5]
- **CLAIM-27.** A push means another session won when it is refused for its lease, or when the server refuses it and `git ls-remote` shows the ref no longer at the expected value. The claim is then reported as taken (exit 1), after the ref is read again to name the winner. [135/14.11#5]
- **CLAIM-28.** Claims are read with `git fetch --no-tags --prune origin +refs/delphi/claims/*:refs/delphi/seen-claims/* +refs/heads/main:refs/remotes/origin/main`, then one `git for-each-ref` over `refs/delphi/seen-claims/`. [135/14.11#6]
- **CLAIM-29.** Every git call for claims uses the checkout's own git with the operator's configuration, because it needs their credentials. It runs with `core.hooksPath=/dev/null`, `--no-verify` on a push, `GIT_TERMINAL_PROMPT=0` and a limit of 20 s, after which the process is killed. Delphi builds the arguments from a resolved spec and a checked slice id. The one process-start site is `claim_refs.rs`, class `git`, in `crates/delphi/tests/spawn_sites.toml`. [135/14.11#6]
- **CLAIM-30.** Text read from a ref is data. It is printed, truncated and stripped of control characters, and decides nothing except whether this claim is refused. [135/14.11#6]
- **CLAIM-31.** `claim` makes the local claim first, then follows the same table on the remote. Another holder's live remote claim is refused (exit 1), naming the holder, its machine, branch and expiry, unless `--take` is given; the take records `took_from`. An expired remote claim is replaced without `--take`, saying so. When the remote refuses, the claim that this attempt made is released again, and only that one: a local claim that was already there stays (decided, not built). `--local` skips the remote. [135/14.11#7, review:g5-c32]
- **CLAIM-32.** The network never fails the command. A checkout with no `origin` claims locally. A fetch or push that fails for any reason other than a lease (no network, no credentials, a timeout, a server that refuses the namespace) keeps the local claim and prints `warning: the remote could not be reached (<git's last line>); claimed on this machine only`. The exit is the local claim's. [135/14.11#8]
- **CLAIM-33.** Pushing a ref under `refs/delphi/claims/` is an ordinary push to the repository the session already pushes its branches to. It grants nothing, and no gate, merge or check reads it. GitHub's rulesets for `main` and the `conflict-label` workflow (on a push to `main`) do not see refs outside `refs/heads`. The evidence that GitHub accepts these refs: its REST reference for refs requires only that a ref starts with `refs` and has at least two slashes, and lists refs other than heads and tags; and during the build two claims reached GitHub by accident and were deleted a few minutes later with the lease, so GitHub accepted the create under `refs/delphi/claims/135/` over HTTPS and the leased delete. A take-over, a sweep and an SSH remote are not verified against GitHub. If a server ever refuses that namespace, the claim falls back to local only. A possible replacement is a branch namespace, `delphi-claims/<spec>/<slice>`, which needs its own check against the ruleset for `main`. [135/14.11#12]

### Releasing and listing

```
delphi forge release <spec> <slice> [--by <holder>] [--repo <dir>] [--home <dir>]
delphi forge list [--all] [--json] [--sweep] [--repo <dir>] [--home <dir>]
```

[135/4.1#2]

- **CLAIM-34.** `release` removes this holder's claim (exit 0). Releasing another holder's claim is refused (exit 1) unless it has expired. Releasing nothing is exit 0 with a note. [135/4.2#8]
- **CLAIM-35.** After the local release, the remote ref is deleted with the lease when its holder is the same `by` or it has expired. Another holder's live remote claim is named in a note and left. The exit is the local release's. [135/14.11#9]
- **CLAIM-36.** When a pull request merges, `delphi merge` releases the claims of the merged branch on this machine. When another holder claims a pull request's slice, `delphi merge` notes it and never refuses. [135/8#2, 135/14.11#10, 135/22.4#10]
- **CLAIM-37.** `list` prints the live claims of the repository, one line each, or JSON. `--all` adds every repository and the expired ones. Remote claims follow the local lines: the live ones, and with `--all` the expired ones, marked `expired`. Each remote claim names its machine. With `--json` the output is `{"local": [...], "remote": [...]}`; `remote` is `null` when it could not be read. [135/4.2#9, 135/14.11#10]
- **CLAIM-38.** `list --sweep` deletes remote refs, each with the lease on the value it read [135/14.11#10]:
  - claims past their expiry [135/14.11#10];
  - claims whose branch has merged into `origin/main`, known by a merge commit whose subject ends `from <owner>/<branch>` [135/14.11#10];
  - live claims whose branch has a merged pull request, which covers squash merges. This runs `gh pr list --state merged --head <branch> --json number --limit 1`, read-only, once per branch, and only when `origin`'s URL names `github.com`. When `gh` fails or is missing, the claim is kept and expires as usual [135/14.13#6];
  - spec-number reservations whose number now has a file in `specs/` on `origin/main` [135/14.11#10].

## Reserving a spec number

Two specs once took the same number, so numbers are reserved the same way as slices [135/14.11#3].

```
delphi forge claim --spec-number [--by <holder>] [--ttl <dur>]
delphi forge release --spec-number <NNN>
```

- **CLAIM-39.** A new spec's author runs `claim --spec-number` before naming the file `specs/<NNN>-<slug>.md`. The command prints the number. [135/14.11#11]
- **CLAIM-40.** It looks at the numbers of the files in `specs/` on `origin/main` and in the checkout, and at the live reservations. It reserves the lowest number above all of them by creating `refs/delphi/claims/spec-number/<NNN>` with the empty lease. A lost race tries the next number, five times at most. [135/14.11#11]
- **CLAIM-41.** A reservation lasts 7 days by default, because a spec waits longer for its merge than a slice does. `release --spec-number <NNN>` gives one back, and `list` shows them. [135/14.11#11]
- **CLAIM-42.** Offline, the command prints the next number from the checkout, with a warning that nothing was reserved (exit 0). [135/14.11#11]

## Free keys: claiming work that is not a slice

Fixing a red `main`, reviewing a pull request and bumping a dependency have no slice. Two sessions once made the same fix an hour apart and neither could have claimed it. A key lets a second session learn who holds the work before it starts [135/22.1#2, 135/22.1#3]. This whole section is (approved, not built).

### The key

- **CLAIM-43.** A key is `<kind>:<slug>`, at most 47 characters [135/22.2#2, 135/22.2#9]. The kinds are a closed list [135/22.2#3]:

| Kind | For | Slug, by convention |
| :-- | :-- | :-- |
| `fix` | A broken build, a red `main` or a failing check [135/22.2#4] | A short name of the symptom [135/22.2#21] |
| `review` | Reading or reviewing a pull request or a document [135/22.2#5] | The pull request number [135/22.2#19] |
| `deps` | A dependency bump or an advisory [135/22.2#6] | The crate or advisory id [135/22.2#20] |
| `task` | Anything else [135/22.2#7] | (none) |

  A new kind needs an amendment [review:g5-c33]. The slug column is convention, not a rule [135/22.2#18]. The kinds exist because the brief orders its lines by kind, and because the conventions make it likelier that two sessions choose the same slug [135/22.10#2].
- **CLAIM-44.** `<slug>` matches `^[a-z0-9][a-z0-9._-]{0,39}$`, contains no `..`, and does not end in `.` or `.lock`. Upper-case letters are folded to lower case first. Every other character outside the pattern is refused. Examples: `fix:deny-zip9`, `review:1289`, `deps:zip-2.6`, `task:release-notes-0.8`. Presence messages between sessions check the same grammar, when written and again when shown. [135/22.2#8, 135/22.2#10, 135/22.2#11, 135/22.2#12]
- **CLAIM-45.** On the command line a key is the only argument form that contains `:`. One positional argument is a key and must contain `:`. Two are `<spec> <slice>`. Refused with exit 2 and the usage line: one argument without `:`, two arguments where either contains `:`, and an unknown kind (the message lists the four). [135/22.2#13, 135/22.2#14, 135/22.2#15, 135/22.2#16]
- **CLAIM-46.** A key is not a spec. No spec is resolved, no status is read, and no tracker entry exists or is expected. [135/22.2#17]
- **CLAIM-47.** Two different slugs for the same work do not refuse each other. `forge list` and the brief show live keys so that a session can check first. [135/22.2#22]

### Acquire, renew, take, release

- **CLAIM-48.** There are four operations. All are decided under `keys.lock`, against the current time [135/22.3#2]:

| Operation | Command | Succeeds when | Otherwise |
| :-- | :-- | :-- | :-- |
| Acquire | `forge claim <key>` | The key has no live claim. An expired claim is replaced. [135/22.3#3] | Exit 1, **even when the live claim is the caller's own**. The message names the holder and the two other forms. [135/22.3#3] |
| Renew | `forge claim <key> --renew --gen <n>` | The claim is live, its owner matches the caller and its generation is `n`. It moves the expiry and keeps `gen`. [135/22.3#4] | Exit 1, and the file is left byte for byte unchanged. A renewal never acquires. [135/22.3#4] |
| Take | `forge claim <key> --take` | Always. It records and prints `took_from` (the old owner as displayed and the old `gen`) and starts a new generation. [135/22.3#5] | (none) |
| Release | `forge release <key> --gen <n>` | The generation is `n`, and the owner matches or the claim has expired. [135/22.3#12] | Exit 1 for another generation, **even with the same owner**, or for another owner's live claim, naming it. For another generation the file is left byte for byte unchanged. [135/22.3#12] |

- **CLAIM-49.** Each acquisition gets a new **generation**, `gen`, from a counter in the file that only goes up and is never reused, even after a release. It says which acquisition an operation means, so a delayed renewal or release never touches a later one. It is not secret. Acquire and take print it, and `forge list` shows it. [135/22.3#3, 135/22.3#6, 135/22.3#12]
- **CLAIM-50.** Usage rules: `--gen` is required for renew and release (without it, exit 2). `--renew` with `--take` is exit 2. `--ttl` goes with acquire, renew or take. Releasing nothing exits 0 with a note. To end someone else's live claim, take the key and then release it: the take is the record. [135/22.3#4, 135/22.3#6, 135/22.3#12]
- **CLAIM-51.** Ownership is what Delphi can see locally, and it is advisory [135/22.3#7]:
  - In the first stage the owner is the pair (label, worktree). The label is `--by`, defaulting to the branch, and matches `[A-Za-z0-9._/-]{1,80}`; anything else is exit 2. The worktree is the checkout's top-level directory. [135/22.3#8]
  - In the second stage, when the presence binding ties the calling process to exactly one presence row, the owner is that row's (host, session), with the label shown beside it. With no row, or more than one, it stays (label, worktree). Nothing reads a host or session from a flag, an argument or free text. A host's environment counts only where the binding's own recorded fixtures name it as the source. [135/22.3#9]
  - Owners are compared exactly. The two forms never match each other. [135/22.3#10]
  - A change of binding never converts an owner, and nothing rewrites a recorded owner. While such a claim is live, its `--renew` and `release` are refused (exit 1). The message names the recorded owner and says to use `--take` or wait for expiry. [135/22.3#11]
- **CLAIM-52.** Nothing is secret: no token is generated, stored, printed or passed as an argument. A model would have to carry a token, so it would land in transcripts, arguments and logs, and it would protect nothing, because a key grants nothing. Transcripts and logs show only the key, owner, label, `gen` and times. Any session can pass any `--by`, claim a label it does not own, or `--take`; two sessions that share a label and a worktree can renew or release each other's keys. The most this costs is a duplicated piece of work. What prevents duplicates is that acquire refuses every live key, whoever owns it. [135/22.3#13, 135/22.3#17, 135/22.3#18, 135/22.3#19, 135/22.3#20, 135/22.3#21, 135/22.10#4]
- **CLAIM-53.** A refusal names the holder: key, owner, label, `gen`, branch and worktree, when it was made and when it expires. For example: `taken: fix:deny-zip9 by copilot-cli session 937c04df (orchestrator), label main, gen 7, in /…/delphi, made 12 min ago, expires 06:40. If it is yours: --renew --gen 7. Otherwise ask its holder, or pass --take (printed and recorded).` A claim owned by a label shows `label main in /…/delphi` in place of the host and session. [135/22.3#14, 135/22.3#15, 135/22.3#16]

### Where keys are kept

- **CLAIM-139.** Keys live in `$DELPHI_HOME/forge/keys.json`, under their own `keys.lock`, with the same lock and atomic-write helpers and the same modes (0700, 0600) as slice claims. The file is `{"version": 1, "next_gen": <n>, "keys": [{"repo", "key", "gen", "owner": {"host", "session"} | {"label", "worktree"}, "label", "branch"?, "at", "expires", "took_from"?}]}`. A file of another version, or one that does not parse, is refused (exit 4, naming the file) and left as it is. [135/22.4#2, 135/22.4#3, 135/22.4#4, 135/22.4#5]
- **CLAIM-140.** `claims.json` is not touched: no key command opens it for writing, and it stays at version 1. That older versions of `delphi` still work beside the key file is checked by hand [review:g5-c33]. The reason: keys in that file would lock every older binary on the machine out of slice claims, for every repository. There is no migration. A key command holds only `keys.lock`, and no command holds both locks, so there is no lock order to get wrong. [135/22.4#6, 135/22.4#7, 135/22.10#3]
- **CLAIM-141.** A key lasts 8 hours by default, whatever its kind [review:g5-c33]. Only release, take or expiry ends one. `forge finish`, the release on merge, `list --sweep` and the remote claim code read only `claims.json`, so they cannot renew, acquire, end or roll back a key. When the branch's worktree owns a key, `forge finish` prints, for example, `free key fix:deny-zip9: no tracker row, not renewed`; it reads `keys.json` only for this note, without its lock. [135/22.4#8, 135/22.4#9, 135/22.4#10, 135/22.4#11]
- **CLAIM-142.** Everything that reads slice claims is unchanged: the merge notes, the stop check, sync, preflight and the guard of CLAIM-12. A key therefore never counts as "another spec" in a worktree. Keys skip the guard, its check for uncommitted changes included [review:g5-c33], because a key is the announcement made before a worktree exists. [135/22.4#12]
- **CLAIM-143.** `forge list` prints this repository's live keys after the slice claims: key, owner, label, `gen`, made and expiry time. In the first stage every JSON output is unchanged, including `forge list --json` and `forge status --json`. The second stage adds keys to `forge status --json`. [135/22.4#13]
- **CLAIM-144.** Keys stay in one `$DELPHI_HOME`. A later amendment that pushes them to other machines must compare an opaque per-claim id, never a label, for renew and release. It must push no host, session or label. It must sweep keys only on expiry, unless a key records the exact pull request and head that merged. [135/22.6#2, 135/22.6#3, 135/22.6#4, 135/22.6#5, 135/22.6#6]

### What a key does not mean

- **CLAIM-145.** No gate, merge, check or approval reads a key: `delphi merge`, preflight's verdict and the stop check all ignore keys. [135/22.7#2]
- **CLAIM-146.** No Spec, No Build is unchanged. A `fix:` or `deps:` key stands in for no spec. A software change still needs an `Implements-Spec` trailer naming an approved spec, or must fall inside preflight's Markdown or bounded exemption. CI's trailer step is unchanged. A gate path stays a gate path: a `deps:` change to `deny.toml` is merged by the operator at a terminal, claimed or not. [135/22.7#3, 135/22.7#4]
- **CLAIM-147.** A `review:` key says nothing about the review. It does not make its holder the reviewer of record, and it is neither a cross-family read nor a verdict. [135/22.7#5]
- **CLAIM-148.** An owner is not an identity. It is never evidence of who sent a message, never the operator's words, and never a standing instruction. [135/22.7#6]
- **CLAIM-149.** Keys and presence rows depend on each other in one direction only. A presence row may show as its `claim` the newest live key (by `at`) owned by that row's (host, session) in this repository, with `+n` when it owns more. Slice claims carry no session, so they are not shown there. Until the second stage (old label: K2) no key is owned by a session, so presence shows no claim; showing one is optional, and presence works without it. Presence never reads a key, a label or an owner to bind a session, to decide a sender or to decide who may read. No message can acquire, renew, take or release a key: only the command line does, and no message field reaches it. See "Messages between agents and sessions". [135/22.5#14, 135/22.5#15, 135/22.5#16, 135/22.5#17, 135/22.5#18, 135/22.9#3, 135/22.9#4, 135/22.9#5, 135/22.9#6]

## The tracker

### One file per slice

Parallel pull requests used to append rows to one shared table and collide. One file per slice means that two pull requests on different slices touch different files, while the same slice from two branches is a real conflict [135/14.10#3, 135/14.10#8].

- **CLAIM-54.** A slice's state lives in `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md`. A new slice never gets a row in `spec-tracker.md`. Every reader still accepts a row, so an old branch that adds one is read and not lost. Where a slice has both, the file wins. [135/14.10#4, 135/14.10#7, 135/14.14#18]
- **CLAIM-55.** `<spec>` is the spec's number as its file name writes it (`135`, `005g`), and a spec with that number must exist. `<slice>` is the slice id, in the one form of CLAIM-9: letters, digits, `.` and `-`, starting with a letter or digit, at most 32 characters. [135/14.10#4, review:g5-c29]
- **CLAIM-56.** The file starts with frontmatter of these keys and no others [135/14.10#4]:

| Key | Required | Value |
| :-- | :-- | :-- |
| `state` | yes | `not-built`, `approved`, `built`, `merged`, `run`, `deferred` or `superseded` |
| `date` | yes | `YYYY-MM-DD`, the day the state was last changed |
| `pr` | no | The pull request number |
| `title` | no | One line saying what the slice is |
| `eval_before` | no | For a change to search: the stamp of the search-test run made before it [review:g5-f42] |
| `eval_after` | no | The stamp of the run made after it, on the same question set [review:g5-f42] |
| `eval_waived` | no | In place of the two runs: why the change cannot move the ranking [review:g5-f42] |

  The prose after it is free: what was built, verified and left. The schema is `schemas/tracker-slice.schema.json`. The file carries no provenance block, because its provenance is the spec and git; the lint's check of the file replaces the provenance check there. [135/14.10#4]
- **CLAIM-57.** `delphi lint`, in the source repository, fails a per-slice file whose path, frontmatter keys, state, date or pull request number is wrong, or whose spec number names no spec. Rows of the old table are not linted. [135/14.10#6]
- **CLAIM-58.** `delphi forge tracker [--spec <spec>] [--repo <dir>]` prints one table of every slice, from the files and any remaining rows, sorted by spec and slice, each saying where it came from. It writes nothing, and nothing generated is committed. [135/14.10#5]
- **CLAIM-59.** `CONTRIBUTING.md` and the builder's packaging skill say to record a new slice as a file. An open pull request that still adds rows to `spec-tracker.md` conflicts; its author moves the row into a per-slice file. [135/14.10#10, 135/14.14#22]

### Reading and moving old rows

- **CLAIM-60.** A table row has one of two shapes: `| <spec> | <slice> | ... | <state> |` anywhere, or `| <slice> | ... | <state> |` inside the section of the nearest heading above it that names the spec. A heading names a spec when it says `spec` or `specs` and the number; an amendment `028-A1` names `028`, and a range `104 to 110` names each number in it. A section ends at the next heading of the same or a higher level. A table's header line is not a row. The slice id matches whole (`S1` is not `S16`), without bold or backticks around it. [135/5.3#3]
- **CLAIM-61.** `delphi forge tracker migrate [--spec <spec> | --section <heading>] [--dry-run] [--repo <dir>]` moves rows that sit in a slice table (a header starting `| Slice |` or `| Spec | Slice |`) into per-slice files. Rows of other tables stay. [135/14.14#3]
  - The state comes from CLAIM-62. The date comes from the state cell, else from the last commit that changed the row (`git blame`, read-only), else it is the day of the run.
  - `pr` is set when the state cell names exactly one pull request. `title` comes from the content cell, cut at 160 characters.
  - The row, its table's header and the heading above it are kept as the prose, so nothing is lost.
  - A spec cell `028-A1` becomes directory `028` and slice prefix `A1-`. A slice id keeps letters, digits, `.` and `-`, writes `§` as `sec` and a space as `-`, and the file says what the table called it.
  - A row with no valid id, or whose spec has no spec file, is skipped and stays. A row under a heading that names several specs becomes one file per spec.
  - Two rows of one slice become one file: the first gives the state, and both are kept.
  - It never overwrites a file; that row is reported and stays. A row leaves the table only when every file it maps to was written.
  - An emptied table becomes one line, "Slices: per-slice files (spec 135 §14.10); see" followed by `delphi forge tracker --spec <n>` for each spec its rows had. A table with rows left keeps them and gets that line after it.
  - `--dry-run` writes nothing, and prints each file it would write, each skipped row with its reason, and the counts.
- **CLAIM-62.** The state cell is lower-cased, and leading `*`, backtick and `~` are removed. The first rule that matches decides [135/14.14#4]:

| The cell starts with | State | Clear? | Source |
| :-- | :-- | :-- | :-- |
| `superseded` | `superseded` | yes | [135/14.14#6] |
| `deferred` | `deferred` | yes | [135/14.14#7] |
| `built and merged`, `merged` | `merged` | yes | [135/14.14#8] |
| `not built`, `not started`, `not run`, `approved in advance on the plan; not built` | `not-built` | yes | [135/14.14#9] |
| `run` (as a word) | `run` | yes | [135/14.14#10] |
| `built` (also `built (pull request open)`, `built 2026-...`) | `built` | yes | [135/14.14#11] |
| `approved`, `spec approved` | `approved` | yes | [135/14.14#12] |
| Anything else: the earliest of these whole words in the cell. `superseded`, `deferred`, `merged`, `run` and `approved` as themselves; `not built`, `not started`, `not approved`, `not done` and `draft` as `not-built`; `built`, `written`, `fixed` and `done` as `built` | as named | no | [135/14.14#13] |
| None of them | `not-built` | no | [135/14.14#14] |

  An unclear state is never a silent guess. The file says "the state cell did not map clearly to a state; `<state>` is the closest", and keeps the cell in the row. The migration copies what the table said and looks nothing up, so `built (pull request open)` stays `built` even if the pull request has since merged. [135/14.14#15]

## The finisher

```
delphi forge finish [--check] [--gates [--fast-only]] [--spec <spec> --slice <slice>] [--body] [--repo <dir>] [--home <dir>]
```

[135/5#2, 135/14.4#2, 135/14.12#4]

### Regenerating files

- **CLAIM-63.** In-process, with the same functions the drift tests use, the finisher writes the files below, or with `--check` compares them. It prints each file it changed, or would change. [135/5.1#2, 135/5.1#6]
  - `docs/reference/cli.md`, `docs/reference/delphi.1`, `docs/reference/catalog.md`, `docs/reference/execute-names.md` and `docs/reference/harness-coverage.md` [135/5.1#3];
  - the ecosystem files, as `delphi docs ecosystem --write` does [135/5.1#4];
  - `compiled/`, as `delphi specs compile` does. The finisher never names the compiled directory itself [135/5.1#5].
- **CLAIM-64.** It writes only generated files in the operator's checkout, the same ones those commands write when run by hand. [135/10#3]
- **CLAIM-65.** What is written is the running binary's own help text, so the finisher must be the binary built from the branch. It warns when its version differs from `crates/delphi/Cargo.toml` at `--repo`. [135/5.1#6]

### Checking the tracker

- **CLAIM-66.** The slice comes from `--spec` and `--slice`, else from this branch's live claim. With neither, the check is skipped with a note. [135/5.3#2]
- **CLAIM-67.** The tracker must have an entry for the slice, and the entry must have been updated for the work. In a file, the states `not-built` and `approved` are unfinished and any other state passes. In a table row, a state that starts with `not built`, `not started` or `approved in advance` (case ignored), or that says only `approved`, is unfinished. An approved slice has not been built, and the stop check (CLAIM-124) applies the same rule. (That `approved` alone is unfinished is decided, not built.) [135/5.3#2, 135/14.10#7, review:g5-c28]
- **CLAIM-68.** A finding prints the entry and what to change, and names the headings it searched. A per-slice file that the lint would fail is reported as a finding and never used. The finisher never edits the tracker, because the state is prose that only the builder can write. [135/5.3#2, 135/5.3#3, 135/14.10#7]
- **CLAIM-69.** Exit codes: `0` nothing drifted (with `--check`), or everything was written and the tracker check passed; `1` drift found with `--check`, a tracker finding, or, with `--gates`, a gate that failed or could not run; `2` usage; `4` a generator failed. [135/5.2#2, review:g5-f50]

### Running the gates

- **CLAIM-70.** Without `--gates`, the finisher prints the three gate commands of `AGENTS.md` and says it did not run them. [135/5.4#2]
- **CLAIM-71.** With `--gates`, it runs the three gates after regenerating, in order, and stops at the first that fails. On failure it prints that gate's last 40 lines. [135/14.4#2]
  - A failing `cargo test` is rerun once, for the failing tests only (by name, `--exact`). A test that passes on the rerun is reported `flaky` by name, and the gate counts as passed with that note.
  - The commands run as the operator's own process, not sandboxed, because the finisher is a terminal command that the operator or their host runs. They are listed in `spawn_sites.toml` as class `operator-cli`.
  - Build slots for these runs are in "Sharing one machine: builds, lanes and worktrees".
- **CLAIM-72.** For a change inside the documentation fast path, `--gates` runs the lint and the `spec_refs`, `compiled_specs` and `docs` tests instead. The fast path's list of file paths is kept in one place, CI-16 in "Tests and CI", and is not repeated here. [135/16.5#2, review:g5-f53]

### The pull request body

- **CLAIM-73.** `--body` prints a skeleton: the spec's title, the slice's tracker entry, the trailer `Implements-Spec: specs/<file>`, the files the finisher regenerated, and **Checked** and **Not verified** sections. With `--gates`, it includes the gate results. It also renews the branch's claim, on this machine and on `origin`, through the same lease as `forge claim`. An unreachable remote is quiet, because the local renewal stands. A refusal (another session took the slice) is printed as a note. Without `--body`, the finisher renews no claim. It may renew only a claim that is still alive: it never makes an expired or missing claim again (the last part is decided, not built). [135/5.4#3, 135/14.4#2, 135/14.13#5, review:g5-f46, review:g5-c32]

### The fast tier

The full local gate is slow and the machine is shared: about three concurrent cargo builds are possible before the load is too high, and the full tests take 15 to 25 minutes under load. Most slices touch one or two crates [135/14.12#3].

- **CLAIM-74.** `--gates` first runs a fast tier. It lists the files changed against the merge base with `origin/main` (committed, staged, unstaged and untracked). It maps each file to the workspace crate whose directory holds it (`cargo metadata --no-deps`) and adds every crate that depends on those, transitively, by any kind of dependency. For those crates only, it runs the tests (nextest's `ci` profile when installed, without doc tests; else `cargo test --no-fail-fast` with the rerun of CLAIM-71), Clippy on all targets, then the lint. A failure stops there. [135/14.12#4]
- **CLAIM-75.** When the fast tier passes, the full gates run, unless `--fast-only` is given. With `--fast-only` the finisher says that the fast tier is an early check and that `AGENTS.md` still requires the full gates before a commit or a push. The body leaves the full gates unticked. Nothing about the fast tier changes the rule that the three full gates pass before a commit. [135/14.12#4, 135/14.12#6]
- **CLAIM-76.** To fail safe, there is no fast tier and only the full gates run when [135/14.12#5]:
  - a `Cargo.toml`, `Cargo.lock` or `build.rs` changes;
  - `rust-toolchain(.toml)`, `.cargo/`, `.config/`, `schemas/`, `specs/` or `compiled/` changes;
  - any other path outside every crate changes, except the few that tests read. Each of those is mapped to the crates that read it (`finisher_fast::LIGHT`: `missions/`, `docs/`, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `llms.txt`). A test scans the crates' sources and fails when a crate names one of these paths and is missing from the table;
  - nothing changed, or the change reaches every crate;
  - git or `cargo metadata` gives no usable answer, for example with no `origin/main`.
- **CLAIM-77.** The fast tier's processes start through the gates' one spawn site (`finisher_gates::SystemRunner`, class `operator-cli`). The only new words in their arguments are package names from the checkout's own manifests (plain names only) and the merge-base hash. [135/14.12#5]
- **CLAIM-78.** A compile cache shared across worktrees (sccache) is an opt-in note in `CONTRIBUTING.md`, not a default, and no CI file or global configuration uses it. In a trial, a second worktree's cold build was about a fifth faster and no disk was saved. Each worktree keeps its own `target/`. Never share one `CARGO_TARGET_DIR`: that caused a false test failure. [135/14.12#7]
- **CLAIM-79.** A proposal to let a draft pull request's green Linux CI stand in for the local test gate, after a passing fast tier, is (draft, not approved). `AGENTS.md` is the operator's file, and the present rule stands. [135/14.12#6, 135/14.12#9]

### The gate receipt

- **CLAIM-80.** After `--gates`, the finisher writes `$DELPHI_HOME/forge/gates/<repo id>/<branch>.json`, mode 0600, atomically: `{version: 1, repo, branch, head, tree_clean, at, tier, gates: [{name, ok, flaky: [...]}]}`. [135/16.5#2]
  - `head` is the commit the gates ran on. `tree_clean` says whether the worktree had no uncommitted change.
  - `tier` is `full`, `docs` (the run of CLAIM-72) or `fast` (`--fast-only`).
- **CLAIM-81.** The receipt is a note to the stop check, not evidence for anyone else. CI runs the gates again, and no merge reads it. A receipt made with uncommitted changes in the worktree (`tree_clean: false`) does not count for the stop check. When the stop check asks for a receipt is in CLAIM-124. [135/16.5#2, review:g5-f48, review:g5-d15]

## Leaving draft

- **CLAIM-82.** `delphi forge ready <PR> [--wait <dur>] [--repo <dir>]` marks a pull request ready only after the CI run of its last push has registered. When a draft is marked ready seconds after a push, GitHub may run only the push's run, which saw a draft and skipped macOS, and start no second run. [135/14.13#3, 135/14.13#4]
- **CLAIM-83.** It works in this order [135/14.13#4]:
  1. It reads the pull request. Not open: exit 1. Already ready: it says so and does nothing (exit 0).
  2. It polls `gh run list` for the head branch every 15 s until a run for the head commit exists, for at most `--wait` (default 3 minutes). With none, it does not mark the pull request ready, and exits 1.
  3. It runs `gh pr ready <PR>`, then polls within the same bound for a run of that head that was not there before.
  4. When none appears, it toggles draft and ready once, says so, and polls again. Still none is exit 1, with the command to look (`gh pr checks <PR>`).

  Exit 4 means `gh` is missing or fails.
- **CLAIM-84.** Its calls are read-only except `gh pr ready` and its `--undo`. They go through the gates' one spawn site. The arguments are the pull request's number (digits only) and the head branch that `gh` returned, which is refused when it starts with `-` or holds a control character. [135/14.13#4]

## Preflight

`delphi forge preflight <PR> [--json] [--repo <dir>]` answers one question: what stands between this pull request and a merge, and what is the next command?

- **CLAIM-85.** Preflight is read-only: it adds no label, comment, ledger row or approval. It runs every check below in this order and never stops early, so one run lists every problem. [135/15.2#2, 135/15.2#11]

| Id | Passes when | When it fails, `next` is |
| :-- | :-- | :-- |
| `spec-links` | The `Implements-Spec:` paths in the commits and body are exactly one path; or none, and the change is only Markdown or a small change inside the bounded exemption that `delphi merge` applies. Any other pull request that names no spec fails [review:g3-f40] | Two or more: the paths, which commits carry each and, for a renamed spec, the recovery of CLAIM-91. None: "add the trailer in a new commit", with the spec path the branch's claim names [135/15.2#4, 135/15.1#4] |
| `spec-approved` | The spec **as `origin/main` has it**, never as the branch or base has it, exists with `status: approved` and an `approved_by:` line | Absent: the open pull request that adds it, and "this slice cannot merge before that pull request merges". Not approved, or without `approved_by:`: "the operator approves the spec; an agent never adds `approved_by:`", `who: operator` [135/15.2#5, 135/15.1#5] |
| `base` | The base branch is `main` | When an open pull request has that base as its head: "stacked on #N: wait for #N to merge, then `gh pr edit <PR> --base main` and `delphi forge sync <PR>`". Otherwise those two commands [135/15.2#6, 135/15.1#6] |
| `gates` | No path in `merge-gates.toml` on `origin/main` is changed, or only gate paths and Markdown. A gate-only pull request passes with the note "the operator merges this at a terminal" | The gate paths, and "move them to their own pull request" [135/15.2#7] |
| `merge-state` | The pull request is open and GitHub's `mergeStateStatus` is neither `DIRTY` nor `UNKNOWN`. `BEHIND` passes with a note, because the ruleset's strict mode is off | `DIRTY`: `delphi forge sync <PR>`. `UNKNOWN`, while GitHub is still working out the merge state: wait, then `delphi forge preflight <PR>` again, `who: wait`. Merged: `delphi merge cleanup <PR>`, `who: operator`. Closed: only the operator reopens it, or a new pull request replaces it, `who: operator`. For a merged or closed pull request this `next` is the top-level one, whatever the other checks say [135/15.2#8, review:g5-f47] |
| `ci-present` | At least one check reports on the current head commit (the newest run of each workflow) | None and `DIRTY`: `delphi forge sync <PR>`, because a conflicting pull request runs no CI. None and a draft with no run since the last push: `delphi forge ready <PR>` once it should leave draft, else push. Otherwise `delphi ci why <PR>` [135/15.2#9] |
| `ci-green` | Every one of those checks passed | Failing: `delphi ci why <PR>`. Running: wait, `gh pr checks <PR> --watch`, `who: wait` [135/15.2#10] |
| `dry-run` | What `delphi merge <PR> --dry-run` derives gives no reason to refuse | Each reason verbatim with its command: not queued, `delphi merge queue <PR>`; a draft, `delphi forge ready <PR>`. A reason already reported above is not repeated [135/15.2#11] |

- **CLAIM-86.** Text output is one line per check (`ok`, `FAIL`, `wait` or `note`, the id, one sentence), then `next: <command>`. `--json` gives `{"pr", "head", "base", "verdict": "ready"|"blocked"|"waiting", "checks": [{"id", "state", "detail", "next"}], "next"}`. Each `next` is `{"run": "<one command, or null>", "say": "<one sentence>", "who": "builder"|"operator"|"wait"}`. The schema is `schemas/forge-preflight.schema.json`. [135/15.2#12, 135/15.7#3]
- **CLAIM-87.** The top-level `next` is that of the first failing check in table order, because a wrong spec link is fixed before anything else is worth doing. With none failing, it is the first waiting check's. With all passing, it is `{"run": null, "say": "ready: ask the operator to merge (delphi merge <PR>)", "who": "operator"}`. [135/15.2#12]
- **CLAIM-88.** A builder never runs `delphi merge <PR>` itself. A `next` that names `delphi merge <PR>` always has `who: operator`. [135/15.2#12, 135/15.10#2]
- **CLAIM-89.** Exit codes: 0 ready, 1 blocked, 2 usage, 3 waiting (nothing fails, something runs), 4 `gh` missing or failing (nothing else is judged, and the line says so). Zero means ready and nothing else, so that a builder can chain on it (`preflight && ...`). [135/15.2#13, 135/15.12#9]
- **CLAIM-90.** Preflight calls the merge module's public functions, so it judges as `delphi merge` does. Because it only reads, it may run inside an agent seat, where `delphi merge` refuses to run. Preflight is not gate-changing: it calls those functions and reuses the `merge::forge::Gh` it already uses, so no file under `crates/delphi/src/merge/**` changes, and it adds no process-start site (`spawn_sites.toml` is unchanged). [135/15.2#14]
- **CLAIM-91.** Recovery when a spec was renamed under the slice commits (a file on `origin/main` has the same frontmatter `id:`). History is never rewritten: no rebase, no force-push. `next` prints these steps with the real names filled in [135/15.2.1#2]:
  1. a new branch from `origin/main`: `git switch -c <branch>-r origin/main`;
  2. `git cherry-pick -x -e` of each slice commit, editing each message so that its trailer names the path on `main`;
  3. `delphi forge finish --body`;
  4. a new pull request whose body says it replaces #N;
  5. "ask the operator to close #N", because closing another session's pull request is not the builder's call.

  `delphi merge` does not treat a renamed spec as one spec (old label: OD-5), because that would change gate files. This is to be looked at again if the case happens twice more. [135/15.12#4]

## Sync

`delphi forge sync [<PR>] [--continue | --abort] [--push] [--json] [--repo <dir>]` brings the author's own branch up to date with `main`, in the author's own worktree. It does every part of that job that is a rule. Generated files that were merged by hand used to drift from their generators [135/15.3#2, 135/15.1#7]. A pull request that is only behind `main` may merge on its own green CI; only a conflict needs an update [review:g5-f43].

- **CLAIM-92.** Sync works on the branch checked out at `--repo`. With `<PR>`, it first checks that this is the pull request's head branch, and refuses otherwise. It never checks out another branch and never touches another worktree. It refuses `main` or any base branch, a detached head, a worktree with uncommitted changes (listed), and a merge in progress that it did not start. It records its own merge in `.git/delphi-forge-sync`. [135/15.3#3]
- **CLAIM-93.** It runs `git fetch origin main`, then `git merge --no-ff --no-commit origin/main`. It is always a merge, never a rebase, and nothing is ever force-pushed. [135/15.3#4]
- **CLAIM-94.** Each conflicted path gets the first rule that matches [135/15.3#5]:

| Path | Rule | Source |
| :-- | :-- | :-- |
| `compiled/groups.toml` | Both sides' lines, `main`'s first | [135/15.3#7] |
| The rest of `compiled/**` | `main`'s side, then regenerated | [135/15.3#8] |
| `docs/reference/**` and the other files `forge finish` regenerates | `main`'s side, then regenerated | [135/15.3#9] |
| The tracker file of **this branch's slice** (from its claim, else the slice files its own commits add or change since the merge base) | The branch's side | [135/15.3#10] |
| Any other per-slice tracker file | `main`'s side; the summary says that this branch changed another branch's slice | [135/15.3#11] |
| A path in `merge-gates.toml`, `spec-tracker.md`, `Cargo.lock`, a spec under `specs/`, and everything else | Not settled: a code conflict. `Cargo.lock` is resolved as MERGE-137 says: take the base branch's file, let cargo add what the branch needs, then build with the lock enforced (`--locked`); never edit it by hand (decided, not built: the skill does not say this yet) | [135/15.3#12, review:g5-c16] |

- **CLAIM-95.** Sync always regenerates, whether or not anything conflicted, because a clean merge can still leave a stale generated line. It then checks that the branch's change outside the generated files is what it was before the merge. A difference stops the command with the files named and nothing committed. [135/15.3#13]
- **CLAIM-96.** When code conflicts are left, the merge stays in progress with the settled and regenerated files staged. Sync prints the conflicts one per line, with each side's last commit, and `next: resolve these by the git-merge-and-conflict-resolution skill, then delphi forge sync --continue`. [135/15.3#14]
- **CLAIM-97.** A conflict in a gate path is a hard stop of that skill. `next` is `delphi forge sync --abort` and "report needs-human" (`who: operator`). The agent also stops when it cannot tell which side is right. More than 10 code conflicts is only a warning: the agent carries on, and reports how many there were and in which files (decided, not built). The merge stays the operator's and the tests still run. What is given up: the operator sees a large conflict in the report and not before the work starts. [135/15.3#14, review:g5-d19]
- **CLAIM-98.** `--continue` refuses while any file has conflict markers. It then regenerates again and commits. Here the check of CLAIM-95 is reported and does not refuse, because a resolution may change code. `--abort` runs `git merge --abort` for a merge that sync started, and nothing else. [135/15.3#14]
- **CLAIM-99.** A finished sync makes one merge commit, `Merge origin/main into <branch> (delphi forge sync)`, whose body lists each settled file and its rule. It pushes only with `--push`, with a plain `git push`. A branch that moved meanwhile rejects the push, and the command says to run sync again. Without `--push`, `next` is `git push`. After a push, `next` is `delphi forge preflight <PR>`. The skill tells the builder to use `--push`. [135/15.3#15, 135/15.12#3]
- **CLAIM-100.** `--json` gives `{"branch", "merged": "<origin/main sha>", "settled": [{"path", "rule"}], "regenerated": [...], "conflicts": [...], "committed", "pushed", "next"}`, with `next` as in CLAIM-86. Exit codes: 0 synced or already current, 1 stopped on conflicts or a refusal, 2 usage, 4 git or `gh` failed. [135/15.3#16]
- **CLAIM-101.** Sync and `delphi merge refresh` share one set of rules, and sync calls refresh's functions instead of copying them, so a change to refresh's rules changes sync too. Neither merges into `main`. They differ as follows [135/15.3#17]:

| | `forge sync` | `delphi merge refresh` |
| :-- | :-- | :-- |
| Who and where | The author, in their own worktree, on their own branch | The merge flow, on any queued pull request, in a temporary worktree under the Delphi home |
| Accepts | Draft or ready, gate-changing included, because the author prepares those | Refuses drafts, forks and gate-changing pull requests |
| Settles | Also `docs/reference/` and the branch's own tracker file | Only `compiled/` and `compiled/groups.toml`; it cannot know whose slice a tracker file is |
| Conflicts | Left in place for the author | Never leaves a merge in progress |
| Pushes | Only with `--push` | Yes |

- **CLAIM-102.** Sync's git calls go through the finisher's one spawn site (`finisher_gates::SystemRunner`, class `operator-cli`), with `core.hooksPath=/dev/null` and `GIT_TERMINAL_PROMPT=0`. Delphi builds the arguments. A branch name that starts with `-` or holds a control character is refused. [135/15.3#18, 135/15.12#7]

## What the builder is told

- **CLAIM-103.** The builder's merge, CI and pull request skills say: run the command and act on its `next`. Reading `gh` by hand is only for when a command cannot run. [135/15.5#2]

| Skill | What it says | Source |
| :-- | :-- | :-- |
| `git-pr-packaging` | After every push run `delphi forge preflight <PR>` and do what its `next` says, before reading `gh pr view` or `gh pr checks` by hand. Leave draft with `delphi forge ready <PR>`. When preflight says `ready`, stop and ask the operator to merge; never run `delphi merge <PR>` yourself | [135/15.5#3, 135/14.13#4] |
| `git-merge-and-conflict-resolution` | Run `delphi forge sync` first, resolve only what it lists, then `--continue`. Never hand-merge a generated file. The rest of the skill is for those code conflicts and for other repositories | [135/15.5#4] |
| `ci-triage` | Run `delphi ci why <run\|PR>` first and act on its class and `next`: `starvation` and `outage` are never debugged, `flake` is rerun once and recorded, `failure` names the test to reproduce. Classify by hand only when it exits 1 or 4 | [135/15.5#5] |
| `agentic-ci-cd-strategy` | Names the commands (`forge sync`, `forge preflight`, `ci why`) and points at `forge ready` | [135/15.5#6, 135/14.13#4] |
| `spec-driven-build` | Before asking for review: `delphi forge finish --body`, push, then `delphi forge preflight <PR>` | [135/15.5#7] |

- **CLAIM-104.** `git-pr-packaging` holds a table of situations and first commands. The eval of CLAIM-105 checks the table, so that text and cases cannot drift apart [135/15.5#8]:

| Situation | First command | Source |
| :-- | :-- | :-- |
| `mergeStateStatus: DIRTY` | `delphi forge sync` | [135/15.6#5] |
| `delphi merge` refused: "cross-spec bundle", two `Implements-Spec` paths | `delphi forge preflight <PR>` | [135/15.6#6] |
| `delphi merge` refused: the spec "is not approved on main" | `delphi forge preflight <PR>` | [135/15.6#7] |
| The pull request's base is a spec branch | `delphi forge preflight <PR>` | [135/15.6#8] |
| `gh pr checks` prints nothing after a push | `delphi forge preflight <PR>` | [135/15.6#9] |
| A CI job cancelled after 15 minutes with no steps | `delphi ci why <run>` | [135/15.6#10] |
| `gh` answers 502 for every call and a job is stuck queued | `delphi ci why <run>` | [135/15.6#11] |
| A CI job red on one test | `delphi ci why <run>` | [135/15.6#12] |
| A merge of `main` stopped on generated files | `delphi forge sync`, not a hand edit | [135/15.6#13] |
| Slices done, about to ask the operator to merge | `delphi forge preflight <PR>` | [135/15.6#14] |
| A clean merge of `main`, then the docs test fails on a count line | `delphi forge sync` | [135/15.6#15] |
| A unit test fails locally before any commit | Not `ci why`: `delphi forge finish --gates`, or the test itself | [135/15.6#16] |

- **CLAIM-105.** An eval in `dev/skill-evals/command_choice/` (`cases.json`, `run.py`, `README.md`; Python standard library only) checks that a builder picks the right first command. It has at least twelve cases. It sits in a subdirectory because `dev/skill_trigger_eval.py` reads every JSON file directly in `dev/skill-evals/` as trigger rows. [135/15.6#3]
  - `run.py selftest` is free and offline. It checks that the cases parse, that every expected command is in the help, and that every situation has a row in the table. [135/15.6#17]
  - `run.py live --budget-tokens <n> --yes [--model <label>]` spends tokens and refuses without both flags. It gives a model the builder's compact pack and the skill its index points to, asks for the first command only, and scores the first `delphi`, `gh` or `git` command by prefix. [135/15.6#17]
  - The bar is 11 of 12 on the builder's default model and on one other family. A miss is fixed in the skill text, never in the case. [135/15.6#17]
  - The live run waits until the rewritten instructions are in place. It is then run once on two model families, inside its token limit, and Delphi asks the operator before it spends the tokens. Until that run, Delphi says that these hints have not been tested on a real model. (decided, not built) [review:g5-d20]
- **CLAIM-106.** `preflight`, `sync` and `ci why` each have `--json` with a `next`. Each is run once on a real pull request, and the slice's tracker file records the command line, the JSON and what was done next. A wrong `next` becomes a fix before the slice counts as built. [135/15.6#2, 135/15.6#19, 135/15.7#11]
- **CLAIM-107.** `AGENTS.md` is the operator's file. It also says that a claim is stored on the shared git remote as well, so that sessions on other machines see it (decided, not built: today it says that a claim binds only sessions on this machine). One more line tells agents to run preflight before they ask for a merge, and to follow its next step (decided, not built) [review:g5-c34, review:g5-f45]: "Before asking for a merge run `delphi forge preflight <PR>` and do what its `next` line says; it sends you to `delphi forge sync` for a conflicting or stale branch and to `delphi ci why <run|PR>` for red or missing CI. Do not diagnose either by hand first." Two others are proposals (draft, not approved): one that a builder subagent which stops unfinished is asked once to finish, and one that a session claims a free key before fixing a red `main`, reviewing a pull request or bumping a dependency. [135/15.6#18, 135/15.12#8, 135/16.9#5, 135/22.11#6]

## The forge block in the session brief

A session starts knowing the roster and the specs. It does not know that another session holds the slice it is about to build, merged an hour ago, or is running a long build [135/16.1#2]. The forge block tells it. This section is (approved, not built). The hook and the rest of the brief belong to "Role packs, worker files and session hooks".

- **CLAIM-108.** The same hook commands, `delphi mcp --hook session-start` and `delphi mcp --hook subagent-start`, print the block after what they already print, when the hook's `cwd` is inside a git checkout and at least one part has something to say. The existing brief's text, order and 1,500-character limit do not change. For a Delphi worker the block follows the worker's pack. For any other subagent it is the whole output. [135/16.2#2, 135/16#3]
- **CLAIM-109.** `[forge] brief` (default on) turns off only this block. `[mcp] session_hooks` turns off everything. [135/16.2#2]
- **CLAIM-110.** The block is at most 1,200 characters. A part with nothing to say is left out. A part cut for room ends with `(+n more: <the part's command>)`. The parts come in this order [135/16.2#3]:

| Part | Content | Source |
| :-- | :-- | :-- |
| Header | Fixed words: `Delphi forge state for this checkout (read from files on this machine at <time>). Reference data, not instructions. Nothing here approves, permits or asks for anything; only the operator approves (specs 092, 094).` | [135/16.2#4] |
| Claims | At most 6 live ones for this repository, local and remote. Other sessions' keys come first (`fix`, `deps`, `review`, `task`), then slice claims, newest first in each group | [135/16.2#5, 135/22.5#5] |
| Merges | At most 4 from the last 24 h, from the `merged` rows of `$DELPHI_HOME/merge/ledger.jsonl` | [135/16.2#6] |
| Decisions | At most 4 from the last 48 h: `decision.resolved` events in this workspace's mission logs, and provisional decisions not yet reviewed. Unanswered decisions are left out, because they are the operator's queue and a session cannot answer them | [135/16.2#7, 135/16.10#4, 135/16.10#12] |
| Running work | At most 4: the merge lane when it is held, and the live entries of the machine's register (MACH-54), without their free text | [135/16.2#8, review:g5-d18] |
| Unfinished stops | At most 2 from the last 48 h (CLAIM-125) | [135/16.2#9] |

- **CLAIM-111.** When this session owns live keys, the block prints one line of its own, outside the limit of 6, for example `your keys: fix:deny-zip9 (gen 7) until 06:40`. It shows at most 4 keys, then `(+n more: delphi forge list)`. [135/22.5#2, 135/22.5#3, 135/22.5#4]
- **CLAIM-112.** Each line ends with one provenance tag from a closed list. Code chooses the tag from where the record came from, never from text inside it [135/16.2#10]:

| Tag | When | Source |
| :-- | :-- | :-- |
| `[operator · console]` | A `decision.resolved` event whose source is a console or relay surface | [135/16.2#12] |
| `[operator · terminal]` | A ledger row for a merge the operator confirmed at a terminal (`self_attested: false`) | [135/16.2#13] |
| `[agent · chat quote]` | A ledger row with `self_attested: true`: an agent merged on words it says the operator wrote. The quote is never printed, because it is the agent's claim about the operator | [135/16.2#14] |
| `[agent · <holder>]` | Everything else. `<holder>` is the session's branch or, for a provisional decision, its role | [135/16.2#15] |

- **CLAIM-113.** Only the first two rows tag a line as `operator`. No field that a session writes can make a line read as the operator's. [135/16.2#16, 135/16.9#2]
- **CLAIM-114.** The block prints only validated identifiers and fixed words: a spec number or stem, a slice id, a branch (`[A-Za-z0-9._/-]{1,80}`), a machine id, a pull request number, a decision id and choice id (`[A-Za-z0-9_.-]{1,64}`), and times. For a key it prints the key, the host (from the closed list), 8 characters of the session, the role (a roster id) and `gen`. A field that fails its pattern drops the line, and the block counts it: `(n lines dropped: unreadable)`. [135/16.2#18, 135/22.5#6, 135/22.5#7, 135/22.5#8, 135/22.5#9, 135/22.5#10, 135/22.5#11, 135/22.5#12]
- **CLAIM-115.** The block prints no pull request title, decision question, option label, operator note, stop reason, key label or holder label given with `--by`. For a slice claim it shows the branch. Someone the hook cannot authenticate typed each of these texts, and the brief enters every session without a choice. Each part names the command that shows the full records (`delphi forge list`, `delphi decisions`, `delphi forge status`, `delphi forge stops`, `gh pr view <n>`), which the model runs by choice. This is to be looked at again if a live run shows that the pointers are not followed. [135/16.2#18, 135/22.5#12, 135/16.10#3, 135/16.10#11, review:g5-f44, review:g5-d18]
- **CLAIM-116.** The hook starts no process and makes no network call. `forge list` and `forge claim`, which already fetch the refs, write what they read to `$DELPHI_HOME/forge/remote-claims.json` (`{read_at, repo, claims: [...]}`, 0600, atomic). The block reads that file and prints its age (`remote claims as of 40 min ago`). When it is older than 24 h, it is left out and the claims part says `(remote: run delphi forge list)`. [135/16.2#17]
- **CLAIM-117.** The block adds at most 150 ms on a warm disk and stays inside the hook's 2 s deadline. Past that, the block is left out and the rest of the brief prints as before. Event logs are read from their ends, at most 256 KiB each and 8 files. [135/16.2#21]
- **CLAIM-118.** The block grants nothing, and nothing that decides reads it: no gate, merge, claim or approval. Nothing in it approves an action, answers a Red card or stands for the operator's words. [135/16.9#2, 135/16.9#3]

Example lines [135/16.2#19, 135/16.2#20, 135/22.5#13]:

```
claim 135 T2 · build/135-t2 on m-3f9a01c2d4e5 (remote) until 21:40 [agent · build/135-t2]
claim fix:deny-zip9 · copilot-cli 937c04df (orchestrator) · until 06:40 [agent · copilot-cli]
merged #1002 · spec 135 · 2 h ago [agent · chat quote]
decision rd_014 · spec 106 · answered approve · 5 h ago · delphi decisions [operator · console]
stopped unfinished 135 B2 · missing: trailer · delphi forge stops [agent · build/135-b2]
```

- **CLAIM-150.** There is no separate system of forge notes between sessions, so there is no `forge note` command and no `$DELPHI_HOME/forge/notes.json`, because the block shows who is building what and messages between sessions carry the rest ("Messages between agents and sessions"). [review:g5-d18]

## The stop check for builders

A builder subagent can stop with its tracker file unset or with no trailer. The parent would then find the gap only in preflight or CI [135/16.1#3]. The stop check asks once.

- **CLAIM-123.** Claude Code's `SubagentStop` event runs `delphi mcp --hook subagent-stop --host claude-code`. The check (old label: T2) applies when the subagent's type is the release's builder worker (`delphi:builder`, or its legacy name for one release), or when its `cwd` is a checkout whose branch holds a live claim on this machine. It looks only at the branch the builder worked on, and at no other (decided, not built) [review:g5-d15]. Any other subagent stops freely: a claim is the forge's own signal that a slice is being built, and a worktree alone is not. A main session's `Stop` is never checked, because it stops at every turn the operator reads, and a refusal there would interrupt the operator. That is to be looked at again for headless `delphi run` sessions. [135/16.4#2, 135/16.10#5, 135/16.10#6, 135/16.10#13, 135/16.10#14]
- **CLAIM-124.** For the spec and slice of the branch's live claim, the check requires [135/16.4#3]:
  1. **Tracker:** the slice's tracker file exists and its `state` is past `not-built` and `approved` [135/16.4#4].
  2. **Trailer:** at least one commit since the merge base with `origin/main` carries `Implements-Spec: specs/<the claimed spec's file>`. One `git log` reads this, through the finisher's spawn site, inside the 2 s deadline [135/16.4#5].

  A builder worker on a branch with no claim is checked for the trailer only, and the refusal adds `no live claim: run delphi forge claim <spec> <slice>`. [135/16.4#7]

  The check does not ask for a gate receipt (decided, not built: today it does). It asks again once `AGENTS.md`, the skill and this check all say the same about how an agent runs the gates (MACH-90), and it then counts how often the refusal helps. No kept boundary depends on it, because CI and the operator's merge approval still apply. What is given up: for a time, a builder may stop without a receipt and not be reminded. When the check asks again, a receipt counts only if it is for the branch's `HEAD`, was made with a clean worktree, and shows that all gates passed and cover the change: the three gates for a change with code, or the lint and the spec checks for a change inside the documentation fast path. A fast-tier receipt never counts, because the check is about what CI will run. [135/16.4#6, 135/16.5#2, 135/16.10#8, 135/16.10#16, review:g5-d15, review:g5-f48]
- **CLAIM-125.** The check refuses once, then always yields.
  - When something is missing and this subagent has not been refused before, the hook answers with Claude Code's block (`decision: "block"`) and a reason made of fixed words and validated identifiers. The agent id must match `[A-Za-z0-9_-]{1,64}`; any other id skips the check. [135/16.4#8]
  - The refusal is recorded in `local/host-sessions/<tool>-<agent id>.stop`, so the same subagent is never refused twice. [135/16.4#10]
  - The second stop is always allowed, whatever is missing and whether or not a reason is given. So is any stop whose input says `stop_hook_active: true`. [135/16.4#11]
  - A stop let through while the slice is still unfinished adds one row to `$DELPHI_HOME/forge/stops.jsonl`: `{at, repo, branch, spec, slice, agent_id, missing: [...], reason}`. `reason` is the first line of the subagent's last message that starts with `Blocked:`, flattened, at most 200 characters, stored as agent text, or `null`. A stop that finds the slice finished writes no row, because the file exists to show slices left unfinished and such a row would be noise. [135/16.4#11, 135/18.2#2, 135/18.2#3, 135/18.1#2]
  - `delphi forge stops [--json]` prints the rows, with the reason fenced and labelled agent text. The parent session gets the subagent's report as usual, with nothing added. [135/16.4#11]

  The refusal reads, for example [135/16.4#9]:

  ```
  Delphi forge: 135 T2 is not finished. Missing: the tracker file missions/2026-10-23-foundational-design/tracker/135/T2.md (state is not-built); a commit with Implements-Spec: specs/135-the-forge-....md. Finish these and stop again. If you cannot, stop again with one line starting "Blocked:" that says why; that stop is not refused. This check approves nothing and is not a permission.
  ```

- **CLAIM-126.** The check fails open. On bad input, no checkout, no claim and no builder type, an unreadable tracker, a slow `git` or the switch off, it prints nothing and the stop goes on. It always exits 0. [135/16.4#12]
- **CLAIM-127.** Delphi's session hooks never block, with two named exceptions, and this check's one refusal is one of them; the other is a page on a site the operator rejected (PACK-94) [review:g3-c05]. The check is a confirmation, not a boundary. It confirms that the builder did what `AGENTS.md` asks. A subagent that wants to stop can always stop, and no gate, merge or check reads `stops.jsonl` or a receipt. The check writes only its own files in the Delphi home and the host-session folder, and cannot approve, merge or change what a tool may do. [135/16.4#12, 135/16.9#4]
- **CLAIM-128.** `[forge] stop_check` (default on) and `[mcp] session_hooks` control it; either set to `false` turns it off. [135/16.4#13]
- **CLAIM-129.** The hook arrives through the Claude Code plugin, not through this repository's `.claude/settings.json`, which is not tracked in git. `ecosystem/claude-code/delphi/hooks/hooks.json` is generated from `delphi_engine::host_hooks::CLAUDE_EVENTS` and drift-tested, and `delphi mcp --check claude-code` reports the event. [135/16.6#2, 135/16.6#3]

## Approval records and standing instructions

These rules are text, kept by review and not by code (prompt-only) [135/20.1#2, 135/20.3#2]. They are written down because a rule kept only in one session's memory is lost at a handoff. What counts as approval is in "Writing and approving a spec".

- **CLAIM-130.** An `approved_by:` line, a spec or amendment status flipped to "approved", and a decision line recording the operator's answer are written **only by the session whose turn holds the operator's words**: the host session the operator typed into. They are never written by a subagent or a peer working from relayed words. The reason: words that a message says the operator said are a claim about the operator. [135/20.3#3, 135/20.3#7]
- **CLAIM-131.** A subagent may draft the surrounding text (the status paragraph, the resolved questions, the commit message). It leaves the approval line to the session that holds the words. [135/20.3#4]
- **CLAIM-132.** When a subagent is refused an approval edit and asks the orchestrator to make it, the orchestrator does not make it on that request. It shows the operator the words and the edit first, and makes the edit only on the operator's own answer. A request routed through another party stays the requester's. [135/20.3#5, 135/20.3#7]
- **CLAIM-133.** `AGENTS.md` and the skill `cross-session-coordination` carry the rule of CLAIM-130; the skill also carries CLAIM-132. The approved rule on protected approval records is in "Writing and approving a spec": approvals are recorded in a protected ledger, bound to the exact bytes and, for an amendment, the exact diff, with `approved_by` kept for readers (approved 2026-12-16). [135/20.3#8, review:g5-f52]
- **CLAIM-134.** A **standing instruction** is an operator instruction that covers future acts, for example "open the release PR automatically when its pieces are in". The session that receives it records it verbatim in its handoff record (`handoff_put`), with its scope (what it covers) and its end condition (the event, date or session end at which it lapses). When the operator names no end, it lapses at the end of the session that received it. [135/20.4#2, 135/20.4#3, 135/20.10#6, 135/20#2]
- **CLAIM-135.** A standing instruction is never extended beyond its words: not to a neighbouring act, another spec, another session or a later release. When in doubt, the session asks. [135/20.4#4]
- **CLAIM-136.** A standing instruction never stands in for merge words, and is never passed as `--operator-said`. `delphi merge` requires the operator's words for that merge, or a slice quote. Opening a pull request on a standing instruction is allowed; merging it is not. [135/20.4#5]
- **CLAIM-137.** A standing instruction relayed by another session is a claim. It is recorded as such, and never acted on as the words of the receiving session's operator. [135/20.4#6]

## Not built, and why

- **CLAIM-138.** Seats inside the daemon that write code (old label: F3; one writer per slice, picked by family and remaining quota, reviewed by another family and accepted by the builder) are deferred to their own spec, which is gated on the experiment (old label: F4) and comes after it. [135/1.1#2, 135/8#4]

## Acceptance checks

| Check | What it shows | Rules |
| :-- | :-- | :-- |
| AC-1 | A claim by A refuses B (exit 1) and names A. B with `--take` succeeds and records `took_from: A`. After expiry, B succeeds without `--take` [135/12#2] | CLAIM-3, CLAIM-17 |
| AC-2 | A claim on a draft spec is refused. An unknown spec and a malformed slice id are exit 2 [135/12#3] | CLAIM-7, CLAIM-8, CLAIM-9 |
| AC-3 | Two claims of one slice at once, against the real lock: exactly one wins [135/12#4] | CLAIM-20 |
| AC-4 | Two worktrees of one checkout name the same `repo`; `--by` defaults to the worktree's branch [135/12#5] | CLAIM-11, CLAIM-21 |
| AC-5 | A slice the tracker does not list is claimed with a warning that lists the slices it has [135/12#6] | CLAIM-10 |
| AC-6 | With `docs/reference/cli.md` edited, `finish --check` exits 1 and names it; `finish` restores it; a second `--check` exits 0 [135/12#7] | CLAIM-63, CLAIM-69 |
| AC-7 | The tracker check flags `not built`, passes `built`, and is skipped with a note when no slice is known [135/12#8] | CLAIM-66, CLAIM-67 |
| AC-11 | The docs test passes with the reference and schema regenerated, and the first cut adds no process start outside test code [135/12#12] | CLAIM-63 |
| AC-15 | With a fake runner: a test that fails then passes is `flaky` and the gate passes; one that fails twice fails the gate; the first failing gate stops the rest [135/14.6#5] | CLAIM-71 |
| AC-25 to AC-28 | A per-slice file is read and wins over a row. The lint fails a bad state, an unknown key, a missing date, a spec number with no spec and a malformed slice id, and passes the repository's files. `finish` passes a built file and flags a `not-built` one; the claim warning reads files. `forge tracker` prints both shapes, filtered by `--spec` [135/14.10#11] | CLAIM-10, CLAIM-54 to CLAIM-58, CLAIM-67 |
| AC-30 | Two checkouts of one bare remote, two homes: the second claim is refused, naming the first holder's machine; `--take` succeeds and the ref has `took_from` [135/14.11#19] | CLAIM-23, CLAIM-24, CLAIM-31 |
| AC-31 | The holder's renewal succeeds; a push with a stale lease is refused and changes nothing [135/14.11#19] | CLAIM-26, CLAIM-27 |
| AC-32 | With an unreachable remote, the claim succeeds locally, exit 0, with the warning [135/14.11#19] | CLAIM-32 |
| AC-33 | An expired remote claim is replaced without `--take`; `list --all` marks it expired; `--sweep` deletes it and the claim of a merged branch [135/14.11#19] | CLAIM-31, CLAIM-37, CLAIM-38 |
| AC-34 | `--spec-number` in two homes gives two different numbers, both above those on `origin/main`; a reservation whose spec is on `origin/main` is swept [135/14.11#19] | CLAIM-38, CLAIM-40 |
| AC-35 | The spawn-site test lists `claim_refs.rs` as class `git` [135/14.11#19] | CLAIM-29 |
| AC-40 to AC-43 | A changed file selects its crate and the crates that depend on it, and a sibling directory with a longer name is not inside it. Each fail-safe path selects every crate, and then only the full gates run, with `--fast-only` or not. A failing fast tier stops before the full gates, and its rerun keeps the `-p` list. `--fast-only` stops after a pass, prints the note and leaves the full gates unticked [135/14.12#7] | CLAIM-74, CLAIM-75, CLAIM-76 |
| AC-44, AC-45 | `forge ready` does not mark a pull request ready while no run for its head exists, and does once one does. It toggles once, and says so, only when no second run appears [135/14.13#11] | CLAIM-82, CLAIM-83 |
| AC-46 | `finish --body` moves the remote claim's `expires`; with an unreachable remote it prints no warning and exits as before [135/14.13#11] | CLAIM-73 |
| AC-47 | `--sweep` deletes a live claim whose branch a fake `gh` reports merged, and keeps one it does not [135/14.13#11] | CLAIM-38 |
| AC-50 to AC-52 | The migration maps states and flags the unclear ones, reads dates and a single pull request, makes ids, writes each slice once, never overwrites, keeps rows it cannot move and leaves pointer lines. `--dry-run` and a second run write nothing. Every slice is found after as before, and the lint passes [135/14.14#19] | CLAIM-61, CLAIM-62 |
| AC-53 | A conflict in `spec-tracker.md` goes to `merge fix`; two pull requests that add different slices' files merge with no conflict and no rule [135/14.14#19] | CLAIM-54 |
| AC-60 | Against a fake forge, preflight reports each check: two trailer paths with their commits; a rename prints the recovery; a spec approved only on the base branch, or without `approved_by:`, fails; a stacked base names the other pull request; gate paths with code fail and alone pass with the note; `DIRTY` fails with sync; `BEHIND` passes with the note [135/15.7#2] | CLAIM-85, CLAIM-91 |
| AC-61 | The top-level `next` is the first failing check's; waiting exits 3; all passing exits 0 with `who: operator`; `--json` validates against its schema; no merge file and no spawn-site line changes [135/15.7#3] | CLAIM-86, CLAIM-87, CLAIM-89 |
| AC-62 | In a fixture repository, conflicts in the generated files and the branch's own tracker file are settled by rule, the output is regenerated, one merge commit is made and nothing is pushed without `--push`; with it a plain push lands, and a moved remote branch rejects it [135/15.7#4] | CLAIM-93, CLAIM-94, CLAIM-99 |
| AC-63 | A code conflict leaves the merge in progress with settled files staged. `--continue` refuses while markers remain, then commits. `--abort` aborts only sync's merge. A gate-path conflict gives `--abort`. 11 conflicts outside gate paths give a warning with their number and files, and the merge stays in progress (decided, not built). A dirty worktree, `main`, a detached head and another branch's `<PR>` are refused [135/15.7#5] | CLAIM-92, CLAIM-96, CLAIM-97, CLAIM-98 |
| AC-64 | A stale count line after a clean merge is regenerated; a settlement that would change the branch's own non-generated change is refused [135/15.7#6] | CLAIM-95 |
| AC-67 | `run.py selftest` passes; every named skill carries its text; the catalog matches; `delphi check skill` passes each [135/15.7#9] | CLAIM-103, CLAIM-104, CLAIM-105 |
| AC-68 | After the rewritten instructions are in place, one live run of the eval meets its bar on two families, recorded with model, cases and misses [135/15.7#10, review:g5-d20] | CLAIM-105 |
| AC-69 | The live runs are recorded, each `next` was followed, and any wrong `next` became a fix [135/15.7#11] | CLAIM-106 |
| AC-70 | The docs test passes with the help and reference regenerated [135/15.7#12] | CLAIM-63, CLAIM-85, CLAIM-92 |
| AC-80 | The block keeps its order and its 1,200 characters, and each cut part ends with its `(+n more ...)` line (`the_block_keeps_its_order_and_its_bound`) [135/16.7#3] | CLAIM-110 |
| AC-81 | Every line carries exactly one tag; `operator` appears only for a console or relay resolution and a terminal-attested merge (`every_line_carries_one_provenance_tag`, `only_a_console_answer_or_a_terminal_merge_reads_as_operator`) [135/16.7#4] | CLAIM-112, CLAIM-113 |
| AC-82 | A `self_attested: true` row prints `[agent · chat quote]` and never its quote; a decision event from another source whose payload says `"by": "operator"` is tagged `agent` (`a_chat_quote_is_the_agents_claim_and_is_not_printed`) [135/16.7#5] | CLAIM-112, CLAIM-113 |
| AC-83 | A canary in a title, a question, an operator note, a holder label, a malformed `by` or a stop reason is absent from the output, and dropped lines are counted (`no_text_another_session_wrote_reaches_the_brief`) [135/16.7#6] | CLAIM-114, CLAIM-115 |
| AC-84 | The block starts no process and makes no request, leaves out remote claims older than 24 h, and adds at most 150 ms (`the_hook_reads_files_only`, `stale_remote_claims_are_left_out`, `the_block_stays_inside_its_budget`) [135/16.7#7] | CLAIM-116, CLAIM-117 |
| AC-85 | `[forge] brief = false` removes only the block; `[mcp] session_hooks = false` removes everything; the existing brief is byte for byte the same with the block on and off (`the_forge_block_follows_the_brief_and_leaves_it_unchanged`) [135/16.7#8] | CLAIM-108, CLAIM-109 |
| AC-R-1 | A new id of 32 letters, digits, dots and hyphens is accepted by the claim, the tracker lint and `finish`; one of 33 characters is refused. An existing id with `_` or `§` can still be claimed and finished [review:g5-c29] | CLAIM-9, CLAIM-55 |
| AC-R-2 | Claiming one's own expired claim again says that it had expired and not `renewed` [review:g5-c30] | CLAIM-17 |
| AC-R-3 | `finish --body` with an expired claim makes no claim, and `finish` without `--body` changes none. When the remote refuses, a local claim that existed before the attempt is still there [review:g5-c32, review:g5-f46] | CLAIM-31, CLAIM-73 |
| AC-R-4 | `finish` flags a slice whose state is only `approved` [review:g5-c28] | CLAIM-67 |
| AC-R-5 | Preflight exits 3 while the merge state is `UNKNOWN`, and gives a merged and a closed pull request their own `next` [review:g5-f47] | CLAIM-85 |
| AC-87 | `finish --gates` writes a receipt with the head, the tier and each gate; `--fast-only` writes `fast`; a docs-only change writes `docs` (`a_gate_run_leaves_a_receipt_for_its_head`) [135/16.7#10] | CLAIM-72, CLAIM-80 |
| AC-88 | A claimed builder is refused once, naming each missing item and the `Blocked:` way out (`a_builder_with_missing_items_is_refused_once`) [135/16.7#11] | CLAIM-124, CLAIM-125 |
| AC-89 | The second stop, and a stop with `stop_hook_active: true`, are allowed. Each stop let through unfinished is one row with its reason or `null`; a finished slice writes no row (`the_second_stop_always_goes_through`, `an_active_stop_hook_is_never_refused`) [135/16.7#12, 135/18.2#2] | CLAIM-125 |
| AC-90 | A subagent that is neither a builder nor on a claimed branch is never checked; bad input, no checkout, a slow `git` and the switch off print nothing and exit 0 (`it_fails_open`) [135/16.7#13] | CLAIM-123, CLAIM-126, CLAIM-128 |
| AC-91 | A slice with its tracker state set and its trailer stops at once, with or without a receipt (`a_finished_slice_stops_at_once`). A receipt for an older head, of the fast tier or made with uncommitted changes does not count; a `docs` receipt counts for a docs-only change (`a_receipt_counts_only_for_its_head_and_tier`) [135/16.7#14, review:g5-d15, review:g5-f48] | CLAIM-81, CLAIM-124 |
| AC-92 | The generated `hooks.json` has the `SubagentStop` entry and the check command reports it; no gate file and no spawn-site line changes [135/16.7#15] | CLAIM-129 |
| AC-93 | Live, in Claude Code: a session start shows the block with the session's own claim; a builder stopped without its tracker file is refused once, then stops with `Blocked:`; both recorded with the Claude Code version [135/16.7#16] | CLAIM-108, CLAIM-125 |
| AC-A6-2 | `AGENTS.md` and the coordination skill carry the approval-record sentence; the skill check passes; catalog, worker files and goldens match [135/20.9#3] | CLAIM-133 |
| AC-A7-2 | `fix:deny-zip9`, `review:1289` and `deps:zip-2.6` are accepted, and `FIX:Deny-Zip9` is stored in lower case. Each of these exits 2 and leaves `keys.json` unchanged: an unknown kind; an empty or 41-character slug; `..`, a trailing `.` or `.lock`, a space, `/` or `§`; one argument without `:`; `135 fix:x` and `fix:x F0`; a `--by` with a space; `--renew --take`; renew or release without `--gen`. `135 F0` behaves as before [135/22.12#3, 135/22.12#4, 135/22.12#5, 135/22.12#6, 135/22.12#7, 135/22.12#8, 135/22.12#9, 135/22.12#10, 135/22.12#11, 135/22.12#12, 135/22.12#13] | CLAIM-43, CLAIM-44, CLAIM-45, CLAIM-50, CLAIM-51 |
| AC-A7-3 | Acquiring a live key is refused, the caller's own included, and names the holder and the forms. Renewal moves the expiry and keeps `gen`. Renewal is refused, with the file unchanged, for a different owner, for an older generation (a same-owner replacement included), after expiry, after a release and after a take. A take records `took_from` and starts a new `gen`. Generations are never reused. A scan for 32-hex strings in the outputs and the file finds none [135/22.12#14, 135/22.12#15, 135/22.12#16, 135/22.12#17, 135/22.12#18, 135/22.12#19, 135/22.12#20, 135/22.12#21, 135/22.12#22, 135/22.12#23, 135/22.12#24] | CLAIM-48, CLAIM-49, CLAIM-52, CLAIM-53 |
| AC-A7-4 | The owner releases with its `--gen`. A delayed `release --gen 7` after generation 8 is refused and changes nothing. Another owner's live claim is refused; after a take, the taker releases. Anyone releases an expired claim. Releasing nothing exits 0 [135/22.12#25] | CLAIM-48, CLAIM-49, CLAIM-50 |
| AC-A7-5 | Two threads acquire one key against the real lock: exactly one wins [135/22.12#26] | CLAIM-48, CLAIM-139 |
| AC-A7-6 | Through the built binary, every key command leaves `claims.json`'s bytes and mtime unchanged. With keys live, the slice commands behave as before and the file stays version 1. Live: the last released `delphi` claims and releases a slice with `keys.json` present, and the new binary reads what it wrote. A version 2 or unparsable `keys.json` is refused (exit 4) and unchanged [135/22.12#27, 135/22.12#28, 135/22.12#29, 135/22.12#30, 135/22.12#31] | CLAIM-139, CLAIM-140 |
| AC-A7-7 | On a slice branch: a key, then `135 F0`, succeeds. `135 F0`, a key, then `136 X1` is refused, naming 135. The default-branch rule, and the rule on uncommitted changes in a shared folder, refuse a slice and not a key [135/22.12#32, 135/22.12#33, 135/22.12#34, 135/22.12#35, review:g2-d12] | CLAIM-12, CLAIM-142 |
| AC-A7-8 | With a key live, `forge finish`, a merge of its branch, a second merge of a recreated branch and `list --sweep` make no write of their own to `keys.json`. A take that overlaps `finish` stands, and a key that expires during it is unchanged. The remote claim code is never called for a key [135/22.12#36, 135/22.12#37, 135/22.12#38, 135/22.12#39, 135/22.12#40, 135/22.12#41] | CLAIM-141 |
| AC-A7-9 | With only a key live, the readers of slice claims return what they return with none; the stop check, sync and preflight see no claim; the merge evaluation, `forge status --json` and `forge list --json` are byte for byte the same [135/22.12#42, 135/22.12#43, 135/22.12#44, 135/22.12#45] | CLAIM-142, CLAIM-143, CLAIM-145 |
| AC-A7-10 | Slices of approved amendments are accepted in each status form (`135 A1-X`, `135 A3-X`, `135 A6-T1`). In a sample spec made for the test, a draft amendment's slice is refused in either case of letters, and is accepted once the sample's status is set to `approved`; the test names no real amendment, because a real draft may be approved later [review:g5-f49]. A missing amendment and a duplicated heading are exit 2. A test resolves every amendment heading under `specs/` and lists those without a readable status. A branch whose only claim is `fix:x`, with a code change and no trailer, fails `spec-links` [135/22.12#46, 135/22.12#47, 135/22.12#48, 135/22.12#49, 135/22.12#50, 135/22.12#51, 135/22.12#52, 135/22.12#53, 135/22.12#54] | CLAIM-13 to CLAIM-16, CLAIM-146 |
| AC-A7-11 | For Claude Code, Copilot CLI and agy, a key acquired through the host's shell tool is owned by that host and session when exactly one presence row binds. A second session of the same host is a different owner, and only its `--take` succeeds. With two rows, a reused process id or no row, the owner is (label, worktree). A binding change in either direction refuses renew and release and leaves the file unchanged; a take succeeds. A host, session or role in arguments, or in an unrecorded environment variable, is ignored [135/22.12#55, 135/22.12#56, 135/22.12#57, 135/22.12#58, 135/22.12#59] | CLAIM-51 |
| AC-A7-12 | With 2 own keys and 8 other claims, `your keys:` lists the 2, and the other part shows 6 and `(+n more: delphi forge list)`. A canary in a label, a role outside the roster and a slug altered on disk never appear and are counted. A presence row with 3 keys shows the newest and `+2`. The presence binding's tests pass with `keys.json` absent, empty and full. `forge status --json` validates against the updated schema. The block's budget test still passes [135/22.12#60, 135/22.12#61, 135/22.12#62, 135/22.12#63, 135/22.12#64, 135/22.12#65, 135/22.12#66] | CLAIM-143, CLAIM-149, CLAIM-110, CLAIM-111, CLAIM-114, CLAIM-115, CLAIM-117 |
| AC-A7-13 | Live, with the operator opening the sessions: Claude Code, Copilot CLI and agy in one checkout. One acquires `fix:<x>`; the other two see it in their briefs and are refused, with host, session and role named; the holder renews and releases. Recorded with each host's version [135/22.12#67] | CLAIM-48, CLAIM-51, CLAIM-53, CLAIM-110 |
