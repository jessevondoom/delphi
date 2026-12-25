# The desktop app

A window on what your Delphi team is doing: who is working, a council as it deliberates, the knowledge base and its pages, and what was produced. On a Mac, running `delphi` in a terminal starts the daemon and opens the app already paired with that terminal. An app opened any other way only reads until you pair it ([below](#pairing-it-with-a-terminal)). What a paired app may do depends on the grants its key holds: ask for research and page rebuilds, answer approval cards and decisions, start and stop work. It cannot change a setting or edit an agent or a skill; for those, use `delphi chat` or the commands in a terminal. The design and its rules are in the [specifications](../specifications.md).

## Install it

The one-line installer is the way to get the app. It writes files that macOS puts no quarantine flag on, so the app opens without a warning:

```sh
gh release download --repo jessevondoom/delphi --pattern install.sh --output - | sh
```

It needs the `gh` CLI signed in to check who built the download; see [Getting started](../getting-started.md#1-install) for the checksum-only option.

On macOS a release carries the app (releases before 0.6.4 do not). It is in the same archive as `delphi`, so it passes the same checksum and attestation:

- **`install.sh`** puts it at `~/Applications/Delphi.app` (`--no-app`, or `DELPHI_NO_APP=1`, leaves it out).
- **`delphi update`** replaces it there with the release's, keeps the one it replaced as `~/Applications/.delphi-app.prev`, and `delphi update --rollback` puts that back. It installs the app there if it is missing; `DELPHI_NO_APP=1` leaves the app alone. A running window keeps running; the next start is the new build.
- **Homebrew** keeps it inside the formula; `brew info delphi` gives the one line that links it into `~/Applications`. `install.sh` and `delphi update` leave such a link alone.

Nothing installs or updates it on Linux yet: build it yourself (below). If `/Applications/Delphi.app` is also there, `delphi app` starts that one first; remove it, or set `DELPHI_APP`.

### Not wanting it: the opt-out

`DELPHI_NO_APP=1` has to be set each time. To keep the app off for good, run:

```sh
delphi app opt-out     # writes <home>/app/opt-out, an empty file (mode 0600) in a folder of mode 0700
delphi app opt-in      # removes it
```

While the file exists (`$DELPHI_HOME/app/opt-out`, `~/.delphi/app/opt-out` by default), `install.sh` and `delphi update` leave the app alone and say so in one line. An app that is already installed is not removed. Neither command needs a terminal; both are refused inside an agent seat. `delphi doctor` (check `24 app`, macOS only) reports the opt-out.

### The program inside the app

The app carries its own copy of `delphi` in `Delphi.app/Contents/Resources/delphi`, so it is never a dead end. The app looks for your installed `delphi` first and uses its own copy only when it finds none. With none installed, its empty state says "Install the delphi command" and shows a command to paste into a terminal:

```sh
"/Applications/Delphi.app/Contents/Resources/delphi" self-install
```

`delphi self-install` copies the program that runs it to `~/.local/bin/delphi` (or `$DELPHI_INSTALL_DIR/delphi`), as `install.sh` does: it writes under a temporary name, sets mode 0755 and moves the file into place, so a reader sees the old program or the new one. It never writes over a symbolic link, or over a file that is not a `delphi` (it reads the file and starts nothing, so it takes a regular program that holds Delphi's own text for one; move anything else away first). It prints what it did and, if the folder is not on your `PATH`, the line to add. It needs no terminal and is refused inside an agent seat. The app copies nothing itself, and `delphi update` replaces the whole bundle, so the bundled copy always matches the app.

### The disk image (arrives with the disk image)

A later release adds a disk image, `Delphi-vX-<target>.dmg`, as a fallback for a machine where you do not want to run the installer. This section describes it ahead of that release; until then there is no image to download.

There is no Apple Developer ID for Delphi yet, so the image is not notarized. A disk image downloaded in a browser, and the app in it, carry macOS's quarantine flag, and macOS will not open the app the first time:

1. Open the image and drag `Delphi.app` onto the `Applications` link.
2. Try to open `Delphi.app`; macOS says it cannot verify it. Close that message.
3. Open **System Settings**, then **Privacy & Security**, scroll to the message about Delphi and choose **Open Anyway**.

Or remove the flag in a terminal:

```sh
xattr -dr com.apple.quarantine /Applications/Delphi.app
```

`install.sh` and `delphi update` never read the image. `delphi doctor` says when the app carries the flag.

## Build it

To build it yourself, you need Node 22.12 or newer, Rust with `cargo` on your `PATH`, `python3`, and Chrome or Chromium (for the diagram check; `CHROME=<path>` names one). macOS only for now.

```sh
app/dev/build.sh
```

That installs the window's pinned dependencies without running their install scripts, runs every check (the dependency gate, the type check, the tests of the window and of the bridge, a check in headless Chrome that hostile Mermaid diagrams run nothing, clippy), builds `Delphi.app`, and then starts the built app once against a stand-in daemon to confirm that it attaches read-only and that its window asks for its data. A window opens for a few seconds during that last step; `app/dev/build.sh --no-smoke` skips it.

The app is at `target/app/release/bundle/macos/Delphi.app`. Copy it where you keep applications.

It is not signed with a developer certificate. An app you build yourself, or one `install.sh` or `delphi update` wrote, opens normally. One downloaded in a browser or copied from another machine is stopped by macOS the first time (see the disk image section above for how to open it).

## What it needs

- **A running daemon.** `delphi` starts it, and so does `delphi daemon start`; picking a project in the app starts it for you, as `delphi daemon start` would (in a Delphi home the app holds a paired key for). The app attaches again if the daemon restarts.
- **Your `delphi`.** The app runs it to start a project's daemon, and to find the daemon that gave it a pairing ticket (`delphi daemon where`). It looks in `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`, then in its own bundle; set `DELPHI_EXE` to the full path if yours is elsewhere. `DELPHI_HOME` says which Delphi home the app shows (`~/.delphi` otherwise). `DELPHI_WORKSPACE` matters only when `delphi app` pairs the app: it says which workspace's daemon gave the pairing ticket.

## What it shows

| Screen | What is there |
| :-- | :-- |
| Activity | What agents said, read and recorded, newest first, each in its role's colour; the agents and what each is doing; what is waiting on you |
| Councils | The question, the stages, each seat's lens, position and critique; the council's activity while it runs; the verdict and what was left unresolved once it is in. In the blind round a seat's words are not shown |
| Encyclopedia | A page for each topic the workspace knows about, generated from cited records and marked as such: topics by letter or by project, what is new or changed since you read it, what is due for a rebuild, what has open questions. On a page a citation marker opens a panel with the claim, its status and its anchors, and an anchor opens the source at the quoted passage, highlighted. Under the page: its bibliography, where to start, related pages, what links to it, open questions and earlier versions. Also a page for a source, for a claim and for a research topic, and a dated list of changes. Needs a paired app (below) |
| Knowledge base | Search, the collections and their sizes, what changed last; results with their labels; a reader with a document's provenance |
| Agent memory | For each role: its ratified lessons, its notes not yet reviewed (with how often each was used and when it expires), its findings, its recent episodes, and "learned lately", one dated list of all four; and the same for every role by date. You are shown all of it. Needs a paired app |
| Work output | What the team produced, grouped by what is there: mission documents, research, context, recorded changes, builds |
| Agents and skills | Each role's manifest and each skill |
| Settings | The window's theme and menu; the daemon's approval mode and budget, to read |

An agent is always written the same way: its chip, its name in bold in its colour, then its role in grey. Names and colours are the ones your `delphi` sends, so they follow your theme; a `delphi` older than this app sends role ids as names, and the role is then written once. Documents and replies are drawn as Markdown, with tables, task lists and pictures; a picture or a link to a deck opens outside the window.

**The Status column** on the first page of Settings says whether Delphi's tools are set up in each command-line program on this computer. It does not say whether you are signed in there or have quota left. It needs a paired app, writes nothing and starts none of the programs.

| Status | What it means |
| :-- | :-- |
| Connected | Everything the program needs from Delphi is there and current |
| Out of date | It is all there, and a part is from another release. **Connect…** brings it up to date |
| Partly set up | One part is there and another is not |
| Not connected | Nothing of Delphi's is set up there, or its plugin is turned off |
| Not compatible | The Delphi plugin there is newer than this Delphi. Update Delphi |
| Not known | The app could not tell. `delphi connect <program> --status` at a terminal gives the details |

Rest the pointer on a status to see which part is missing or old. It is read when you open the page or come back to the window, after a new connection, when a Connect run ends, and with **Refresh**; never on a timer.

## What it can and cannot reach

- It attaches to the daemon's read-only socket (the narrator scope). Once you have paired it (below), it attaches to the daemon's app socket instead, proving its key each time. It attaches to no other socket and is never given a console token.
- It can call nine of the daemon's read methods, and six reads of the knowledge base through one of them. A paired app can also call the encyclopedia's eleven reads (`pages.list`, `pages.get`, `pages.versions`, `pages.links`, `topics.list`, `topics.get`, `library.source`, `library.claim`, `memory.roles`, `memory.role`, `changes.since`), each proved by a test of the daemon to write nothing. Those eleven are never sent on the read-only socket, because one of them returns the text of your private sources: the app refuses them itself until it has proved its key. The list is fixed in the app and checked against the daemon's own lists by a test.
- It opens no network port and loads nothing from the network.
- It writes nothing under your projects, and under your Delphi home only its own folder, `app/`, readable by you alone: its key (`app/key.json`) once paired; your marks on the encyclopedia (`app/marks.json`), written when you read a page to its end, pin a topic or write a note; and a page you export (`app/exports/<topic>.md`); and the project you picked last (`app/last-pick.json`: its id and its name). None of these is sent to the daemon and no agent is given them. Its theme and menu choices are kept by the window.
- A page offers "Ask a follow-up", "Research this section further", "Rebuild now" and "Dispute this statement". In a window whose key holds `request` each is a button that asks the daemon, and the line under it says where the request stands: queued, running, done, refused and why, and that a decision is waiting on you in the console when one is. In a window that is not paired, or whose key holds only `read`, each composes the command instead (`delphi research continue …`, `delphi pages rebuild …`, `delphi pages dispute …`), puts it on your clipboard and says how to pair; what you type is quoted so that a shell reads it as one argument.
- The top of the window says whether it is connected, and `read-only` when it is not paired. Settings, Workspace & Theme, lists what the app may do. When the app has a key the daemon would not take, the connection's popover says why.
- Outside its window it does three things, each on your click: **Show in Finder**, **Open** a deck or page, a document, a picture or a recording in your browser or viewer (never a program or a script), and open a web link in your browser. A file must be inside the workspace or one of your registered projects.

## Pairing it with a terminal

An app that is not paired reads, as described above. A paired app holds a key of its own, proves it to the daemon on every connection, and may then call the methods of the grants its key holds, and no others.

```sh
delphi app                               # start the app from a terminal; that is what vouches for it
delphi app list                          # the paired keys, their grants and when each was last used
delphi app grant <name> <grant>          # give a key a grant
delphi app grant <name> --remove <grant> # take one away; the key's open sessions are closed
delphi app revoke <name>                 # remove a key; its open sessions are closed at once
delphi app log                           # what paired, what was refused, what was revoked or granted
delphi app opt-out | opt-in              # keep install.sh and delphi update from installing the app, or undo that
delphi app approve [--grant request]     # approve an app that shows a code, or an update it asked for: you type the code the app shows
delphi app grant <name> update [--auto]  # let a key ask for an update; --auto lets it update without asking you each time
```

- Every one of these is run by you, in a terminal (`opt-out` and `opt-in` need none). They refuse when their input is not a terminal and inside an agent seat, and the daemon holds the same line: it gives a pairing ticket, revokes and grants only for a client attached to a terminal.
- `delphi app` asks the daemon for a ticket (good once, for 60 seconds) and starts the app with it on a pipe. Where the carrier sandbox guards the key (below), it first asks whether to give the key `private`; Enter gives it, `n` declines. Nothing else is asked of you. It prints the key's short name (`app-1a2b3c`) and its grants. It starts the app named by `DELPHI_APP` (the executable, or a `Delphi.app`); otherwise the build beside your `delphi` in a source checkout (`target/app/release/…`), then `/Applications/Delphi.app`, then `~/Applications/Delphi.app`. It never starts a program found under the folder you happen to be in.
- **Pairing by a code.** An app opened on its own, with no key, makes one, asks the daemon to approve it and shows a code such as `K7Q-4M2` with "Waiting for you to approve this at your terminal"; it keeps reading meanwhile. At a terminal, `delphi app approve` lists the requests that wait (the key's fingerprint, the app's version, how long ago) and asks you to type the code shown in the app's window. Only the code approves: pressing Enter alone approves nothing, and a process that filed a request and waits cannot make you approve it. A key approved this way holds `read` only; add `--grant request` at the same command, or run `delphi app grant <name> request` later, to give `request`. At most 3 requests wait at once, each for 2 minutes and one approval; at most 6 are made in an hour; 3 wrong codes cancel a request; each refusal is in `delphi app log`. The command refuses inside an agent seat and when its input is not a terminal, and the daemon refuses an approval from a client with no controlling terminal. There is no card in the console for it: the typed code at a terminal is the approval.
- A key is recorded in `operator/app-keys.json` under your Delphi home, which no agent can read or write. A key unused for 180 days is removed.
- The grants are `read` (what the app reads today), `request`, `answer` (answer an approval card or a raised decision), `control` (start and stop work, and start and follow a Council), `private` (your private records: below), `review` (digest items whose answer acts: below) and `update`. A key paired by a ticket (`delphi app`) gets `read` and `request`, plus `answer`, `control` and `review` where Claude Code's own sandbox keeps unattended seats from the app's key: on macOS or Linux, when every subscription seat is a Claude seat whose `native_sandbox` is not `never` (a live run proved that sandbox on Claude Code 2.1.337). Elsewhere, for example with an agy seat, it gets `read` and `request`, and `delphi app grant` gives the other two. A key approved by a code gets `read` alone, and `update` is never given at pairing: a key gets it only when you give it, and an update of the app or of Delphi never adds a grant to a key paired earlier.
- **`private`: your history and notebook.** The app's History view (the project history, read-only) and Notebook view (the mission notebook, each entry with where it came from) read your private records, and later the bodies that can quote what you typed. They need the `private` grant. `delphi app` offers it, defaulting to yes, only where `answer` and `control` come with pairing; a key approved by a code, or paired earlier, never gets it that way; `delphi app grant <name> private` gives it to any key. Without it the two views say so and show nothing. History offers no export, copy, pin or save.
- **What else waits on you.** The Work view lists, beside the tasks and their cards, what you owe that is not a card: decisions agents raised, the digest's items, a build's provisional decisions, proposals waiting for `/ratify`, proposed rules and staged learn notes. Each row is a kind, an id, an age and a count, with the command that acts on it; no row carries its text (that is under `private`). A decision an agent raised in another conversation is listed too, with its project, and is answered there; the other kinds are this conversation's and the workspace's. The Dock badge and the window title count every card that waits (approvals, sources, pages to fetch and raised decisions), once each, in every project of every running workspace; each card names its project, or says that its project cannot be read. A daemon from before that count is `not checked`, never 0, until it is updated.
- **Stop all** stops the running tasks of the project the conversation is in, in all its conversations, and leaves other projects' tasks running. In a workspace with no project it stops every task. In a conversation with no project, in a workspace that has some, there is no Stop all: each task has its own Stop. A task that starts while it is stopping is stopped as well, and a followed Council starts no further step. If a stop could not be written down, the tasks are stopped all the same and it says which. It also says when a task runs in a conversation whose project cannot be read, because it leaves that one running. An older daemon cannot stop one project alone, so there the button says that it stops everything Delphi is running.
- **Answering decisions and Councils.** A raised decision or the digest's current item opens, with "Open", on a decision card. Its body is read under `private`, drawn as the agent or the daemon wrote it with hidden characters marked, and nothing on it is cut; the buttons are "Choose 1", "Choose 2"… and the answer carries the decision's id, the daemon's hash of what was drawn, the choice's id and, for a raised decision, a note you type. A raised decision and a digest item that only records a reading (a claim review or a staged note: keep or dismiss) need `answer`. A digest item whose answer acts (sources to acquire, a consolidation proposal, a provisional memory note, the accept-all card's reject) needs `review` and the driver seat; terminal pairing gives `review` where it gives `answer` and `control`, and `delphi app grant <name> review` gives it otherwise. Accepting all vetted claims stays `delphi validation accept-all` at a terminal, and the choices the app does not offer (a claim's confirm or check, a note's promote) stay the console's. The Councils view starts a Council on a proposition you type, with the console's tier choice, and follows its verdict (an option by its number, bound to the verdict drawn); both need `control` and the seat.
- **Host handoffs, sessions and missions.** The Host handoffs view lists what a coding tool left with `handoff_put` for the mission's project (an id, the host, when and how big; no text) and opens one under `private`: its body as the host wrote it, its host, its taint and the role it is bound to, drawn whole with hidden characters marked. Only an opened handoff offers "Resume": there is no "latest". The daemon uses the mission's own project, never a folder from the app, checks the handoff against its host's envelope as `/resume-host` does, and starts the task for the bound role (or the orchestrator, which the view says beforehand) at the handoff's taint, `external_untrusted`, with the host as its author; it is not recorded as something you typed. The Sessions and missions view starts a new session (the view clears when the daemon says it began), shows what the next task is told of the conversation (under `private`; the text on "Show the text"), and reopens an earlier mission: from then on the app's turns, Councils and reads use that mission until another is reopened or the daemon restarts. A held mission is not reopened. Resume, New session and Reopen need `control` and the driver seat.

### What a paired app may ask for

A key that holds `request` may ask the daemon to start four things, each of which you could start at a terminal without being asked anything:

| The app asks | The same as | It sends |
| :-- | :-- | :-- |
| `app.research_continue` | `delphi research continue <topic> [--note …]` | the topic's id; a section's anchor; a note you typed |
| `app.research_ask` | `/research <question>` in the full-screen console | the question you typed; the id of the topic it follows |
| `app.page_rebuild` | `delphi pages rebuild <slug>` | the page's slug |
| `app.page_dispute` | `delphi pages dispute <claim> --note …` | the claim's id; a note you typed |

- **In the window:** "Ask a follow-up" sends your question and the topic it follows; "Research this section further" sends the topic, the section's anchor and what you typed, never the section's heading or text; "Rebuild now" sends the page's slug; "Dispute this statement" sends the claim's id and your words.
- **Ids and what you typed, nothing else.** A request that carries any other parameter is refused. The daemon looks up what an id names; text from a page, a source or an agent cannot be put in a request. A section is named by its heading's anchor (lowercase letters, digits and hyphens), and only when a page that follows the topic has that heading.
- **The daemon's own rules still hold.** A request runs as yours, under the same budgets and limits as the command it stands for: one research run from the console or the app at a time, a note of at most 120 characters, a question of at most 200. Anything that needs your approval asks you in the console; no request answers it, and the app cannot.
- **Limits.** 30 requests an hour for a key and 4 running at once; past either the request is refused and says which. The hour's count is kept in the daemon's memory and starts again when the daemon does.
- **The record.** Each request is an `app.request` event with the key's name, the method, the ids and where it stands (queued, running, done, failed, cancelled, refused and why). What you typed is not in it. `delphi app log` prints them.
- **Revoking.** `delphi app revoke <name>` closes the key's sessions at once. A request that was already being started is not cut halfway: it finishes starting, and its work runs under the daemon's usual limits.

### Updating Delphi from the app: the `update` grant

Off by default. `delphi app grant <name> update` gives a key one method, `app.update_apply`, which takes **no parameters**: the app cannot name a version, a web address, a channel or a path. The daemon applies only what `delphi update` would apply on its own: a newer release on the stable channel, never an older one (`--rollback` and `--allow-downgrade` stay at your terminal).

- **How the app learns of a release.** At start and every 6 hours the daemon runs `delphi update --check` (read-only) and writes the answer into its presence file as `update_available`. The start screen and the line under the title bar then say "Update to v0.6.6 available" with a copy button for `delphi update`. A key that holds `update` also sees an "Update now" button. The window starts nothing itself.
- **You approve it at a terminal, by typing a code.** "Update now" does not update anything yet: the daemon keeps one pending request for 10 minutes and the app's window shows a short code such as `K7Q-4M2` with "Waiting for you to approve this at your terminal". `delphi app approve` lists what waits (the key's name and the release **the daemon** found, never the code) and asks you to type the code shown in the window. Enter alone, a typed version or any other text approves nothing, and 3 wrong codes cancel the request (so a program on your machine can cancel a request by guessing: a nuisance, and no more). The proof is the two things together: the command runs only at a terminal, and the code is shown only in the app's window and given only to the app's own connection. There is no card in the console for it, for the same reason as pairing: a card needs a task, and an update request has none. The command refuses inside an agent seat and when its input is not a terminal, and the daemon refuses an approval from a client with no controlling terminal. A program running as you that holds the app's key file and can open a terminal is not stopped by any of this, as the section on the key file says.
- **`--auto`, a standing authorization.** `delphi app grant <name> update --auto` records that this key's update requests go ahead without that approval. `delphi app list` shows `update (auto)`; `delphi app log` shows who was given it; `--remove` or `delphi app revoke` ends it. It never covers anything but `app.update_apply`.
- **Limits.** One update an hour for a key; for any key, none until 10 minutes after a failed update or an hour after an installed one; none while one is running; none that is not newer than the one installed. A request that is refused says which limit. Time is counted on a clock that cannot be set back. Any program on your machine can use up a key's 30 requests an hour, and pairing's 6 requests an hour: known, and bounded by those limits.
- **How the daemon does it.** It starts the program it is running as, `delphi update --no-restart --review --only-newer --version v<release> --workspace <name> --home <dir>`, as a child with no terminal, nothing inherited above standard error, a private temporary folder and an environment of `HOME`, `PATH`, `DELPHI_HOME` and `TMPDIR` only, and ends everything the child started when it is done or out of time. It does so only when that program is the installed `delphi`: its real path is owned by you and so is every folder above it, none of them writable by others. `<release>` is the version the daemon found and you approved; if anything else gets installed, the daemon says so loudly (`delphi app log`: `update refused: installed_different_release`) and still marks itself for a restart. Nothing in the command comes from the app. There is no lock against a `delphi update` you run at the same time: `delphi update` takes none. What stands in its place is the daemon's own flag, the limits above, and `--only-newer`: the program refuses to install a release that is not newer than the one installed when it runs, so an update you made by hand after the daemon looked is not put back (`delphi app log`: `update refused: not_newer`). If the daemon stops while an update runs, it ends the update first; a marker file beside the presence file lets a new daemon see one that outlived it and wait.
- **What `--review` means for you.** An update the app applies does not ratify the release's changes to the built-in agents and skills. They wait as pending proposals: run `delphi chat` and `/ratify` to look at them and accept them. Until you do, agents keep running the ratified copies. A `delphi update` you run yourself, without `--review`, ratifies them as it always did.
- **After it.** The daemon does not restart itself, so it keeps running the old code. The line under the title bar says "Updated: restart when idle" with a command to copy, `delphi daemon restart --workspace <name>`; there is no button that restarts. `delphi app log` shows the request, then `updated Delphi 0.6.5 -> 0.6.6` or `update refused` with the reason.
- **What it checks.** The same as `delphi update` at a terminal and no more: the SHA-256 of the download against the one the release publishes, and a run of the new program's `--version`. **Nothing checks the release's attestation** (`gh attestation verify` is documented, not run), so an update from the app is exactly as authentic as one at a terminal: a compromised release would reach the machine either way.
- **Do not give `update` (or `--auto`) to a key on a machine where agents run shell commands as you.** The approval is "a terminal, and the code the app shows". A program running as you that asks for an update is handed its own code, can open a pseudo-terminal (`script` does) and approve its own request, or set `--auto` the same way. That is no worse than pairing by ticket, and it is a case the design does not defend against; it is why the grant is off by default.
- **What a stolen key can do with this grant.** Ask the daemon to install the latest stable release, once an hour, and wait for you to approve it at a terminal (or, with `--auto`, without waiting); nothing else. That is churn and, if a release were compromised, a faster path to it. It is why the grant is off by default and the approval at your terminal is on by default. A program running as you can read the key file (below); `--auto` makes that matter more, so give it to a key only if you accept that.

Known limits of the update grant, left as they are: a process id could in theory be signalled after its group was reaped; descriptors are closed for the child only up to 8192; the presence file can be written again after a clean shutdown removed it; the app can show "waiting" a moment after a request ended; a local program can use the request budgets and cancel a request by guessing codes (nuisances only); the daemon's check for a release reads GitHub with no `gh` login (the child's PATH is `/usr/bin:/bin`), so a private repository is not reachable from the daemon.

### Starting the bridged jobs by hand: the `jobs` grant

Off by default: pairing never gives it. `delphi app grant <name> jobs` gives a key four methods: `bridge.preflight` and three jobs, each the same as its command at a terminal: rebuilding the due topic pages (`delphi pages rebuild --due`; from the app the due pages only), a consolidation pass (`delphi memory consolidate`) and checking up to 20 claims that wait for the validator (`delphi kb validate --pending`).

- **Where.** The knowledge view's "Jobs you can start": one card per job, with its `[bridge.jobs]` mode (`auto`, `manual`, `off`, or not served through the bridge) and what was spent today on the subscription that would serve it, against the daily cap. After a job ran, the card says what it did.
- **As your command.** A job started here has the origin `command`: it waits for no idle pause and is not held to the idle share, but it yields to seats and spans, runs with tools off, and `off` refuses it with its key.
- **Past today's limit only by a word you type.** When the window or the daily cap is reached, the button opens a dialog with a word chosen at random; the job starts past the limit only once you type it back. Nothing passes the ceiling. The daemon cannot tell that dialog from any other client that holds the grant, which is why the grant is off by default.

## Projects: the switcher and the start screen

The name in the title bar is a button that lists your projects, one line each, whichever workspace holds them. Pick one and that is what the window shows; its daemon is started first when it does not run. The list closes at once, and a strip under the title bar says "Opening delphi…" until the project is there, or why it could not be opened, with "Try again".

- **A line** has a dot (green: open now; amber: something waits on you there, or it stopped unexpectedly; a grey ring: at rest), the name, the number waiting on you and, for the first nine, a shortcut (Command and 1 to 9; Control elsewhere). Two projects of one name show the folder that tells them apart. The button shows the number waiting everywhere, with `?` when a daemon could not be asked.
- **A project that cannot be opened** stays in the list and says why: `on hold`, `folder not found`, `can't be read`, `not paired`. Picking it starts nothing and says what to do.
- **A workspace with no project** is a line under its own name. One that has projects gets such a line only while an approval waits that belongs to none of them; it opens Decisions, and no new work can be started there.
- **The start screen** is the same list. The app opens the project you picked last, if its daemon runs. Otherwise it starts here, with that project's line selected, and starts nothing until you pick.
- **What you typed and did not send** stays with its project while the window is open: come back to the project and it is in the box again. It is kept in memory only.
- **Once the open list has been read its lines stay where they are**, and a number opens the line it is drawn on. A project added or removed after that shows the next time you open the list.
- **The list is the same however you open the app**, from a terminal, the Finder or the Dock. The app opens the project you picked last, also when you open it from another project's terminal; the title bar names it.
- **One Delphi home shows all its projects by name**, some with a folder's name. Projects that must not be seen together, on a shared screen for example, need a home of their own (`DELPHI_HOME`).
- **If the daemon stops or crashes**, the strip says which, with "Open". The app starts nothing by itself.
- **A daemon older than the app** cannot open a project: the strip says to run `delphi update`. "Stop all" there stops everything that daemon runs, in every project, and asks first.
- **Stopping a workspace's daemon** is done in a terminal: `delphi daemon stop`.

The list is read from the files of your Delphi home. What waits comes from a short-lived connection to each running daemon, at most once every five seconds and only while the list is showing. In a browser, `npm run dev` shows sample projects: `?projects=1`, `3`, `40`, `300`, `odd` (long and equal names, and one of each status) or `none`, with `&start=1` for the start screen.

## Your marks on the encyclopedia

- **Read.** A page version is marked read when you scroll to its end. The home page lists a page as *new* until then and as *changed* when the daemon has rebuilt it since.
- **Notes.** "Add a note" beside a passage keeps a note in the margin. A note stays with its passage through later versions of the page for as long as the passage's words are kept (the citations beside them may change); when the passage is gone the note is listed under the page as orphaned, with the words it was attached to.
- **Pins.** A pinned topic is listed first on the home page.
- **Export.** "Export as Markdown" writes the page as the daemon stored it, banner first and bibliography last, to `app/exports/` under your Delphi home and shows it in the Finder. "Print or save as PDF" opens the system's print dialog. A page with no "Generated page. Not authoritative." banner is not exported.

A source the library keeps privately for retrieval is shown in the window only as the passage a claim cites; any other source, a private one included, is shown whole, labelled private.

### Where the app keeps its key

The app's private key never leaves your machine and the daemon never sees it. It is the file named above, `app/key.json` under your Delphi home (mode 0600, in a folder of mode 0700), on every system.

The keychain is not used while the app is unsigned. macOS knows an unsigned program by its exact code, so every rebuild or update of the app would be a stranger to its own keychain item and would need you to allow it in a system dialog, or to pair it again. This was checked on macOS 27.0.1 with two builds of one program; the details are in [`app/README.md`](../../app/README.md). Once the app is signed with a stable identity, the keychain will be used again.

- **What the file costs:** any program running as you can read the key and use it with its grants, `read` and `request`. A request only asks; anything that needs your approval still asks you. The keychain would have stopped such a program; nothing in this design defends against software already running as you, which can also type at your terminal.
- **Moving from the keychain:** a key an earlier build kept in your login keychain (`dev.delphi.desktop.app-key`) is moved to the file the first time the app starts, and the keychain item is removed. If macOS will not let the new build read it, the app reads without its key and says so; run `delphi app` again to pair it.

If a key is lost or you no longer trust it, `delphi app revoke <name>` removes it on the daemon's side, which is the side that counts.

## Looking at it without the app

The window is a web page. `npm run dev` in `app/` serves it with sample data at `http://localhost:5199`; add `#council` (or any screen's name) to open that screen, and `?q=some+words#knowledge` to run a search. To look at your own daemon's data in a browser, `cargo run --example probe -- --json > dist/real.json` in `app/src-tauri` and open `?data=./real.json` on a preview of the built page. That file holds your agents' text; delete it afterwards, and never leave it in `dist/` when you build the app.

## When something is wrong

| You see | Do this |
| :-- | :-- |
| "was stopped", "stopped unexpectedly" or "Reconnecting to Delphi…" | Press Open in the strip, pick the project again, or run `delphi` (or `delphi daemon start`) in a terminal |
| "No Delphi home was found" | Run `delphi` once to set it up, or set `DELPHI_HOME` |
| Role ids where you expect your theme's names | Your `delphi` predates the names in `daemon where`; update it |
| A screen says the knowledge base answered an error | `delphi doctor` in a terminal says whether the index is healthy |
