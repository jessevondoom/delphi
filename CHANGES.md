# What changed in Delphi

Newest first. Each version says what is different for the person using it.

## 0.11.0

Enterprise trust, auditability, and planning primitives built cleanly over Delphi's existing plain-file mechanisms — plus quota-aware routing caps and the `W-10` pre-release Ares review gate.

**Enterprise & decision trust (`D-130`, `D-131`)**
- **`decisions.rs` + `cli.rs`:** added optional `reopen_trigger` and `falsification_gate` fields (parsed/preserved across saves, chunk boundaries, and listings; forwarded as `--reopen-trigger` and `--falsification-gate` on `delphi decision save`).
- **`skills/due-diligence/SKILL.md`:** dual-use research provenance skill supporting both vendor due-diligence (legal, procurement, security, compliance) and sales scouting / prospect intelligence (recent history, claims, verified sources), reusing `capture`, `library search`, `check`, source-reading depth labels, and `D-120` opt-in sharing.
- **`skills/retro/SKILL.md`:** opt-in, off-by-default blameless retrospective skill usable for any major inflection point (launches, feature releases, campaigns, or operator-called incidents — never auto-triggered).
- **`audit_report.rs`:** opt-in CI compliance receipt aggregator emitting a deterministic Markdown + JSON summary with SHA-256 fingerprint (filtering drift JSONL rows by `project_id` and reopening files by raw `OsStr` path).
- **`ext.rs` (`O-161`):** git-pinned org-bundle extension pointers (HTTPS-only, 40-char `commit_sha`, 64-char `manifest_sha256`, corporate GitHub org allowlist, inert staging, locked vetted activation, zero auto-execution).
- **`handoff.rs` (`O-163`):** Spec Handoff packager combining a working demo, spec, standalone `spec-review` HTML, optional `plan.toml`, and optional `audit_report` JSON with a SHA-256 `HANDOFF-MANIFEST.json` (ancestor symlink check + `O_NOFOLLOW`, rejects secrets/symlinks).

**Routing & release hygiene (`W-10`)**
- **`routing.rs`:** added `QuotaCaps` (`85%` soft / `92%` hard defaults), `[quota]` parsing, `apply_quota_headroom`, and `resolve_all_with_headroom` (preserving explicit `[pin]` overrides without copying a hard-capped primary into the `SameFamilyOnly` peer slot).
- **`ask.rs`:** added `project_id` to all routing drift ledger events (`effort_capped`, `model_mismatch`, `cache_read_breaker`).
- **`scripts/release.sh`:** enforced the `W-10` pre-release Ares review gate (`--ares-receipt <path>` / `ARES_RECEIPT` requiring an Ares/red-team marker + current short `HEAD` SHA, or explicit `--waive-ares "<reason>"` rejecting empty/flag-like reasons).

## 0.10.0

Plug-and-play cross-CLI routing with guardrails and drift logging, build plan slice manifest (`delphi plan`), `self-review` skill, hardened role-badge header rules, default post-landing worktree cleanup, and `docs/PHILOSOPHY.md`.

**Cross-CLI routing & guardrails (`D-124`–`D-129`)**
- Added 3-layer routing resolver (shipped defaults, auto-detected local inventory, optional overrides), pluggable `CarrierDescriptor` contract (ready for future `codex`, `ollama`, and gateway carriers), and read-only `delphi setup --show`.
- Wired `verify_canonical_model` (strips `[200k]`/`[1m]` and date suffixes), `clamp_effort` / `apply_effort_cap`, `check_cache_read_breaker`, and compact JSONL drift-ledger logging (`.local/routing-drift.jsonl`) into `delphi ask`.
- Committed locked `spec/routing-010.toml` (`v0.2`) defaults backed by 26-config Stage 1 (`bug-hunt`), 598 + 128 tool-enabled Stage 2 (`recall-4` `held-3`, `D-129` 3-family dual judges, `36/36` exact anchors, `85.2%` Copilot agreement: `gpt-6.2-sol` `71.9%` / `93.8%` rules, `claude-sonnet-5.5` `51.6%`, `gpt-6.1-terra` `41.4%`), and `B2` Rule Card tuning (`claude-opus-5-6` `100.0%` / `24/24`, `claude-sonnet-5-6` `+16.7 pts` `pass^2`).

**Build plan manifest & `self-review` skill**
- Added `build_plan.rs` (`plan.toml` slice DAG with operator-only approvals and automatic `status.md` sync via `delphi summary`) and `delphi plan` CLI subcommands (`show`, `propose`, `status`, `approve`).
- Added `skills/self-review/SKILL.md` for consolidated internal second-family self-review under one role badge header, checking unchallenged premises, softened verbs / unproven leaps, convergent cliché, and missing falsification / reopen triggers.

**Ergonomics, hygiene & docs**
- Updated `ROLE-10` and `Names::team()` / `Names::section()` so role badges always head role content (never footers) and never repeat on consecutive continuation turns (`W-6`, `W-7`, `W-8`).
- Flipped `scripts/land.sh` safe post-landing worktree/branch cleanup to default-on (`LAND_REMOVE_WORKTREE=0` opts out), keeping active session worktrees, dirty worktrees, unmerged branches, and `main` protected.
- Added `docs/PHILOSOPHY.md` (including §6 on non-coding work having no compiler), linked from `README.md` and `spec/CORE.md`, and updated the Field Guide (`docs/index.html`) with grouped Section 08 benchmarks and tool-enabled Copilot Stage 2 scores.

## 0.9.1

Security and reliability fixes across bundle, guard, layers, xenia, fetch, and docs crates, hardened role badges, and a refreshed README with vanilla-CLI benchmarks.

**Security & reliability fixes**
- **`delphi-bundle`:** capped `dim` and `count` with checked arithmetic in `vectors.rs`, replaced the `files.json` bytewise key-order regex with a strict duplicate-rejecting raw-JSON scanner, propagated staging errors in `import.rs` while cleaning up scratch, and refused exporting bundles that fail validation.
- **`delphi-guard`:** rejected empty, `.`, `..`, and backslash path segments before checking `projects/` origin so `//` or `/./` cannot bypass `GUARD-4`.
- **`delphi-layers` & `delphi-xenia`:** matched longest known `Source::label` prefix for multi-team skip reasons, validated `accepted_head` as a commit ID, replaced PID-only temp files with `write_atomic`, refused symlinks / opened team locks with `O_NOFOLLOW`, and validated real calendar dates in `is_utc_timestamp`.
- **`delphi-fetch`:** guarded open-link truncation before `block()` in HTML extraction, parsed operator-block URLs with `reqwest::Url::parse` (failing closed on unparseable `http(s)` hosts or `\t`/`\r`/`\n` host tricks), added `.no_proxy()` + public-IP DNS pinning (with explicit `.allow_private(bool)` opt-in for self-hosted services), trimmed trailing dots in `trusted.rs`, reused `vet()` on redirects, and propagated snapshot serialization errors.
- **`delphi-docs`:** bounded predictor rowlen and PNG `need` allocations, added checked arithmetic in `read_xref_section`, capped LZW tables at `4096`, recomputed `padded`/`next` after pax `size` overrides, propagated SQLite `set_db_config` errors and tracked `truncated`, and re-capped output after prepending archive/gzip header lines.

**Role badge hardening**
- Added a parity test verifying all 13 role badges in `delphi-core/src/research.rs` match `roles/NAMES.toml`.
- Included the `messenger` relay badge and verbatim-copy instruction in the `SessionStart` team badge line.
- Added a deterministic `delphi check` guard flagging any `⟦...⟧` badge not defined in `roles/NAMES.toml` (skipping fenced code blocks).

**Documentation & CI**
- Refreshed `README.md` with field guide branding, Benefits, streamlined Install/Update + FAQ, and measured Delphi-vs-vanilla-CLI benchmarks; added missing `docs/logo.svg` and mobile-only vertical layout for Section 07.
- Updated CI to skip the full Rust gate matrix for docs and markdown-only changes.

## 0.9.0

Adds multi-team Xenia updates, a library-root operator overview page, anti-surveillance sharing controls, and interactive model/carrier setup (`setup --settings`).

**Xenia team updates (`SHARE-14`, `SHARE-15`, `SHARE-16`)**
- Join more than one team repository under `[teams.<id>]` in `.local/layers.toml` (with `team:<team-id>:<name>` qualification and `off = ["team"]` / `off = ["team:<team-id>"]` support).
- Opt projects in per team with `share_teams`, `share_mode = "sweep" | "manual"`, and explicit `share_docs` paths in `.delphi-project` (preserved across rewrites).
- Project updates into `updates/<operator-slug>/<project-id>/` (`status.md`, `summaries/`, `pointers.md`, `docs/`) with anti-surveillance filtering (no `prompt_epoch`, local host, `normal` digest entries, or `session-end` receipts) and strict data-only `[unchecked team note]` provenance for `docs/` and `pointers.md`.
- `delphi share pull --all` fetches, verifies snapshot signatures, tree blob hashes, and `accepted_head` ancestry *before* fast-forwarding, continuing across healthy teams on failure.
- `delphi share publish --all` / `--team <id>` runs a fetch preflight, skips `manual` and `separate` projects, applies `.local/share-holdback.toml` exclusions, validates `--remove <project>` ids, prints per-project outbound manifests with git-history reminders, and requires terminal confirmation per team.
- New `team-updates` skill for outbound `"update the team"` preparation and quiet conditional session-start / `"catch me up"` digests.

**Operator overview (`REV-8`) & role voice (`ROLE-10`)**
- `delphi overview [--mark-seen] [--text]` builds `<library>/index.html` offline above per-project dashboards, with Pulse, Projects & Teams tables (`[! N unpushed]` vs `[· N new]`), calm zero-team state, default-omit `separate` projects, `.local/overview-seen.toml` (`0600`) read cursors, HTML/JS escaping, safe URL scheme allowlisting, and a Python-free `--text` fallback.
- Roles speak in first person (`I`) when writing under their header (`ROLE-10`, `W-4`).

**Setup & GitHub page**
- `delphi setup --settings` detects installed CLIs and API key env vars (without storing keys in `config.toml`) and interactively updates `author_family` and `carriers`, keeping `greek` as the default `theme` (`D-121`). Fails closed on unreadable or invalid `config.toml`.
- Added mobile-only (`<= 720px`) layouts for Sections 02 and 05 in `docs/index.html` without changing desktop.

## 0.8.1

Easier to install, update, share and read every day, with plain HTTPS support end to end and a clearer Status page.

**Install, update and bundles over HTTPS**
- `scripts/install.sh` installs Delphi from GitHub Releases over plain HTTPS and checks its SHA-256 against `LATEST.json`. Pass `--repo <owner/repo>` (or set `DELPHI_REPO`) to install from a fork; a local folder still works as before.
- `delphi update` tracks the GitHub Releases source or fork you installed from, and can still update from a local folder when you give one.
- `delphi bundle add` now accepts an HTTPS address as well as a local file. Bundles carry `org/name` identity, full semver versions, and a `compat.delphi` compatibility check.
- `delphi setup` now offers an interactive three-option read-only permission prompt, so you can choose what Delphi is allowed to read up front.
- `scripts/release.sh` handles cutting releases with zero-config defaults for Delphi, or an optional `spec/release.toml` for semver, calver or custom schemes. `scripts/pack.sh` now matches `CHANGES.md` headings literally.

**Direct HTTPS API carriers for second-family reads**
- `delphi ask` can now call the Anthropic and Gemini APIs directly over HTTPS (`anthropic-api` and `gemini-api`), reading API keys from environment variables only (`ANTHROPIC_API_KEY` / `GEMINI_API_KEY`) and sending credentials in headers rather than URLs or files.

**Status page and review clarity**
- `delphi summary` and the redesigned Status page now show a checkpoint headline, tables of work in progress and planned work, a digest of what changed since your last prompt (keeping the last 3 major items), and an expandable Project log with **Show more**.
- The Status page is now checked as part of `site-check` under Hades ownership, and a reusable visual review card template (`dashboard/visual_card_template.html`) is available for clearer visual reviews.

**Roles, plugin naming and reliability**
- The MCP server key has been renamed from `delphi_delphi` to `delphi_tools` (`delphi:tools`), and all 36 plugin worker files have been regenerated. Run `delphi setup` and reload open sessions so hosts pick up the new name.
- Tightened the orchestrator's role boundary and quieted intermediate chatter in favor of small summary updates when warranted.
- `delphi-guard` now rejects absolute paths in `origin()`, the field guide benchmark numbers were updated for `0.8.0`, and several test portability issues are fixed.

## 0.8.0

Delphi made again: commands and plugins over plain files, with no background service, terminal interface or app. It replaces 0.7.

- In a project that keeps its rules in `spec/CORE.md`, each session and `delphi decision list` end with one line saying where that file is (or that it cannot be read), and grant it no permission. In a repository inside the project's folder, that repository's own file comes first.
- When a request would go against a project rule, a decision or something ruled out, the advice is now to leave only that part undone, name it, offer an allowed way, do the rest and ask — and to ask nothing when you say you are changing it or setting it aside.
- Twelve roles and their skills, for Claude Code, Copilot CLI and Antigravity.
- A library of plain files: decisions, findings, sources and pages, searched before the web.
- Checks of citations, quotes and numbers that call no model.
- `delphi library read <source>` hands out a saved source whole, in parts, and the record keeps how far it was read: unread, as an abstract, in part or in full.
- A saved workbook, PDF, Word file or slide deck of which rows, pages or other parts were left out is marked as cut, and counts at most as read in part.
- A saved source keeps what its page states of itself: the day, the publisher, the paper's id and version, keywords and the licence. `capture --original <address>` notes what it goes back to. `capture --summary-only` marks a source of which only an abstract could be read; the mark stays until a capture with `--full-text`.
- A finding is saved as `confirmed` only when each source under it was read as far as it matters, in the text saved now: all of a source it would fall without (`--evidence`), the passage of one that only backs it up (`--corroborates`), the rows used of a data file, and never a summary alone. Of a text over 300,000 characters the passage is enough, and the finding then says "read in part". Name a passage as `s-…#L10-L20` or by a quote beside it. A title is no passage, and a line that cannot be found again in the saved text makes the source count as not read far enough. When a source is captured again, `check` says of a finding that it names lines of the earlier text. When nothing but `--corroborates` names an outside source, the output says so. Otherwise the finding is saved as `likely`, and the output names what lacks and the command that reads it. The third finding on one source nobody read in full asks for a full read, and stops nothing. Findings you have already stay as they are; `check` and `library search` say when one is a lead now. Our own notes alone prove nothing, and are named. Your own words do count: a decision (`D-2`, `W-1`) or an answer you filed (`O-1 given 1`) shows what you decided, not that it is right. A finding names it by that id, and `check` says when it was replaced since.
- A document in your project is a source like any other: cite it by its path. So is a mail, a data file or any other file that is not code. A read by Claude Code or Copilot counts by itself; `delphi library read <path>` does it anywhere.
- `delphi library made <path> --as <research|planning|work-output>` keeps a list of the files sessions made for you, with what each is for and rests on. The index note and `library search` show them. A new document that Claude Code or Copilot writes with its own file tool is noted without a tag. `--not-ours` takes a file out, such as an interview someone else wrote, and names each file it takes out; nothing else does, so ask for it only when you know who wrote it. While the list, or a line of it, cannot be read, no document that may be yours counts as an outside source, and the output names what to mend.
- `delphi check sources`, and the question before work goes out, count a project document that was not read far enough, or that changed since. They also say what the files and findings of ours that a text cites lack themselves.
- `delphi library map` shows which sources hold some words, what rests on a source, what a work rests on, and what is cited and not read in full.
- A citation is called verified only when the quote was found, the source was read far enough and a reader who names the text said that it holds; where one is missing, that one is named.
- `delphi library search` and `delphi check sources` show how far each source was read, and the question before work goes out counts those that were not read far enough. What two sessions read of a source adds up in its record.
- With `--json`, `next` is the one line every command ends with. `delphi open list --json` gives the list's own next steps as `next_steps`.
- `delphi lookup <file>` asks arXiv, PubMed and Crossref whether the papers a file names were corrected, withdrawn or replaced. It sends their ids and nothing else, asks each only for what it is relied on for (`RELIED-ON.md`, or your own `relied-on.md` in the library), and keeps the answers with their day.
- `delphi check sources` calls an arXiv paper a preprint and counts Wikipedia as a page that points to sources, so a statement that rests on Wikipedia alone is named. A file on github.com that counts as original is so for facts about that project only.
- `delphi library relied-on` shows who you rely on and for what: the short list Delphi ships and your own, what is past its day, and what is never opened. `delphi check sources` says beside a source what it is relied on for and what not. With the line `purpose: own documents` in your list, a statement on what a body itself says needs no second source.
- The Decisions page offers the sites your recent work cited most, with how often, how many of their sources were read, and what the registries said of their papers. Pick what you rely on each for, use your own words, or refuse it; nothing is on your list until you do. `delphi library relied-on --offered` shows the same.
- `delphi spec review <document> --text` prints the changes and their explanations for a session with no browser; `--out <file>` puts the page where you want it.
- Spec review notes can now ask structured questions with `choices` (two to four options each, one suggested if wanted, at least one marked as what the new words already hold, and a box for own words); picking marked options with no own words approves the item's new words, any other answer asks for new words, and changing a question, option, mark or explanation empties the answer on the page and the dashboard and refuses Submit from the old page.
- Spec reviews and the operator dashboard can carry your organisation's name, logo, typefaces and colours: a folder with `brand.toml`, for one page with `--brand` or for all with `review_brand` in `config.toml`.
- A site under the heading `Never opened` in your `relied-on.md` is opened by neither `delphi capture` nor `delphi lookup`.
- `delphi bundle` puts what an organisation knows into one file a colleague can add.
- What a team or a bundle brings says whose signature it carries. It grants no permission and approves nothing.
- Your organisation, your team and you can each add guidance for a role. Where two parts stand under one heading, the more specific one is given: yours over the team's, the team's over the organisation's. Your own and your team's need no measurement first. A worker gets the added part too, and is told in one line when a file or a whole level that was meant for its role could not be used, and why.
- `delphi settings show` says what applies here: the project, its organisation, every setting, what other levels add, and what is not used, why, and what to do; a `library` setting that is not text is now named, and commands that need the library stop until it is mended or `--library` is given. With the name of a skill or a role it shows each level's file. It replaces `delphi layers list`.
- Workers that start at the same moment all get the team's guidance. Before, only the first might.
- A skill of the same name from your organisation, your team or your own folder now takes the shipped one's place, whole. That includes one that was there before this version. `delphi skill <name>` says whose text it is and what it replaces, `delphi skill core:<name>` prints the shipped one, and `delphi settings show` lists them all.
- Your team is called `team` in every name, such as `team:deploy`. What you switched off under its old name stays off and is renamed the next time a command changes your team or bundles. A version from before this one does not know the new name, so look at `off` in `.local/layers.toml` after `delphi update --back`.
- Before a bundle, a package or a team share goes out, each text in it needs a final check: `delphi check`, and a reader who did not write it and says it is ready. A plain yes does not send what has had none; you can override, with a reason that stays in your own log. Whoever gets a bundle, a package or a team share is told how many texts went out that way. A code block is no failure any more: `check` names the places code did not read, for the reader.
- `delphi ask --family <other> --final <work>` has a model of another family do that final check and files its answer. It starts only when every source the text cites is saved and can be handed over; a text that cites one of your project files by its path is not sent. `ask` names the text and each source it handed over, also when the read fails, and hands over the ones named as `[source: s-<id>#L1]` or at the top of the text. A source cited at the top of a text, as in a saved finding, now counts as cited before a bundle, a package or a team share goes out too.
- `delphi package` turns findings into a page anyone can open and a file for another library.
- Asks before a job likely to use much of your weekly allowance, and offers a skill when you have described the same way of working three times.
- A command that takes more than a second says what it is doing and how long it may take.
- `delphi setup` installs it, checks it and can take it out again; `delphi update` changes to a newer version or back.
- `delphi import <old folder> --dry-run` shows what an old 0.7 library would bring: notes, findings, sources and pages, each with its own day and marked "imported, not checked here", and names what stays behind. It can be run again: what is here already is left as it is. `--project <old name>=<project id or unfiled>` puts an old project's records into one you have now.
- Coming from 0.7: close or reload the sessions you have open. Their old hooks do nothing here, and block nothing.
- `delphi open` keeps one plain list for each project: what is owed to you, what waits on you, and the next step. A decision you save stays in it until it is acted on.
- `delphi spec review <document> --notes <file>` makes a web page on which you go through the changes to a document one by one: what each means, the old and the new words, and approve, ask for a change or say you are not sure. The operator dashboard lists every such review of a project and how far it is. Submit sends your answers to the session that waits for them, on this computer only; copying them works everywhere. It needs Python 3.9 or later; everything else works without it.
- `delphi project start` makes the project's operator dashboard too, for a new project and for one that is joined, and prints its path; it opens no browser. Without Python 3.9 or later, or if the page cannot be made, it says in one line that there is no dashboard yet and the project starts all the same: `delphi spec review --dashboard` makes it later.
- `delphi open add --ask <file>` puts questions that can wait on the dashboard's Decisions page, each with its reason, two to four answers and what they mean. You pick one, write your own words, or both, and submit each by itself. The questions and your answers are kept in `open.md`; when a question changes, its answer no longer counts and it asks again.
- `delphi --version` says which version this is and when it was made.
- Bundle validation now catches literal credentials across MCP `headers`, `env`, `args`, `url`, and `command` (including `${VAR:-fallback}` defaults under secret names, `Bearer`/`Basic` where a header stands, and `user:pass@`, while allowing `true`/`false`, relative paths, `$NAME`/`${NAME}`, non-secret numeric values such as `MAX_TOKENS`/`--max-tokens`, passwordless URLs and plain words under bare `auth` outside headers, and `--tokenizer`), refuses numeric values and defaults under `authorization`, `password`, `passwd`, whole-part `pass`, `secret`, `api_key`/`api-key`, and `credential` names, refuses `${...}` nested past 20 levels with a plain reason, checks duplicate server entries within one file and across `plugin.json` or `mcpServers` lists, refuses unparseable `plugin.json`, allows `Bearer ${VAR}` placeholders, and catches local home folder paths without a trailing slash as well as Windows forward/escaped slashes, `-Users-<name>-` folders, and non-ASCII usernames while staying quiet on web addresses, Markdown/HTML links, and HTTP methods.
- `delphi check` now catches uncited sentences ending in a lowercase letter (without splitting forms like `Roe v. Wade`, `c. 1850`, `b. 1815`, or `s. 12`) or followed by backticks or single quotes, stops false alarms on `(J. Smith)` and `Adelphi` (while catching `Delphi.` and `Delphi's` under `--finished`), keeps each item's unit in mixed-unit lists, and reads empty, EOF-closed, quoted-list and colon-bearing frontmatter cleanly.
- `delphi quote <url> "<words>"` replaces `delphi check quote` so nothing called `check` goes online; `delphi check quote` prints the new command and exits 2 without opening any address (to check a file named `quote`, run `delphi check ./quote`), and a command mistyped by one letter names the one you may have meant.
- `delphi quote` and `delphi capture` no longer crash on non-breaking spaces before a period and now emit the arXiv version note on `.pdf` links; `delphi check council` accepts bold or backtick point headings, ignores non-bullet prose like `Q4:` in round 2 while still accepting unbulleted replies to known points, and notes consensus claims over `unsure` replies.
- `delphi check change` now notes merge drops even when a merge kept `main`'s copy and catches broken titleless reference links under `--staged`; `delphi package` preserves ordinary `[c-…]`/`[s-…]` prose while rendering `#L` and multi-name citation markers, keeps numbered finding lists from hijacking `#source-N` links even under renamed Sources headings, and stops falsely warning on mid-line citations in `Ruled out`.
