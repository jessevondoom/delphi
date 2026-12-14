---
id: spec-146-operator-test-script
title: "Spec 146 R1 gate: the operator's hands-on test script"
author: writer
timestamp: 2026-12-13T00:00:00Z
source_type: internal_generated
confidence: medium
status: active
source_mission: 2026-12-03-app-control-plane-138a
tags: [spec-146, parity, ledger, retirement, live-check, rehearsal]
---

# Spec 146 R1 gate: the operator's test script

This script closes the open rows of [the parity ledger](146-parity-ledger.md). Run it on the next release after 0.7.3: it carries 154, 146 G1-G4 (#1207) and 138a D4 (#1206). Part G needs that release; a step marked **needs the release with 146 G1-G4 (#1207)** cannot pass on an earlier one. When every row passes and the day trial is done, R1 can go for approval. R1 deletes the Ink console in `ui/`.

**How the results reach the ledger.**

- You fill in the blanks here. A session copies them into the ledger.
- Each section ends with a **Say:** line. Write there, in your own words, whether you accept the result. The session copies those words verbatim into `operator-said:`. It never writes them itself.
- Live-check rows close as a pass with its date. Rehearsal rows close only with the full line given in their section, `private: yes` included.
- A fail or a skipped step leaves the row open. Write what happened in **Notes**. That is still useful.

The names of buttons and views below come from `app/src` on `main` at 16206ba8, which carries 138a D3 (#1196) and D4 (#1206). The terminal commands and messages of Part G come from pull request #1207 at 13697668, which is not merged yet; recheck them if it changes before merge. Part U and Part G are run in your own Terminal, not in the app. If a name on screen differs from the one here, note it.

**The app has no driver seat** (138a-A2, D3 and D4). There is no "Drive here", "Release the seat" or "Take over" any more, and nothing in the app waits for a seat. A console still keeps its seat against other consoles.

## 0. Setup

1. Update to the next release after 0.7.3 (it carries 154, 146 G1-G4 and 138a D4). Release: ____________
   ```sh
   delphi update
   ```
   On macOS this also updates `~/Applications/Delphi.app`. Part U was written for the update from 0.7.2 to 0.7.3; if you have not run it yet, read Part U before you update.
2. Write down the versions:
   - `delphi --version`: ____________
   - The app: menu bar **Delphi > About Delphi**. If there is no About item, use Finder: select `Delphi.app`, then **File > Get Info**. App version: ____________
   - In the app, **Settings > Connectors & CLIs**, under **Connection**, the **Delphi** line shows the daemon's version: ____________
   - Release: ____________ Date: ____________
3. Use your normal workspace for the live checks and rehearsals, because they need agents that answer. Run `delphi workspaces` to see its name.
4. Use a scratch home for any step marked **scratch**:
   ```sh
   export SCRATCH=$(mktemp -d)
   delphi --home "$SCRATCH"            # guided setup, once
   delphi app --home "$SCRATCH"        # opens and pairs the app with the scratch home
   ```
   Never run a bare `delphi init` for this. It writes to `~/.delphi`.
5. Pair the app and give it `private`:
   - Run `delphi app` in a terminal. Approve the pairing, and accept the **`private`** grant when it is offered.
   - If you declined it, run `delphi app grant <name> private`. `<name>` is the key's name from `delphi app list`.
   - Run `delphi app list` and check that the key holds `answer`, `control` and `private`. Row 19 also needs `review`; give it with `delphi app grant <name> review` if it is missing.
   - **What "private" means here.** `private` is the grant that lets the app read your private records: decision bodies, the export, History, a handoff's body, the notebook and a Council's choice. Each rehearsal line records `private: yes (<how>)`. Write `<how>` as `the pairing offer` or `delphi app grant <name> private`. A run with `private: no` does not close the row.
6. Do not start `delphi-ui` (the full-screen console) anywhere during this script.

How I got `private`: ____________ Key name: ____________ Holds `review`: yes / no

---

## Part A: live checks (138a rows 1, 2, 4, 5, 6, 14, 18, 42, 57)

Each row closes with a ledger live-check cell of this form:

```
pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>
```

### A1. Row 1: type a prompt to the team

**Proves:** a prompt typed in the app's composer, and one typed in `delphi chat`, each start a task, and the app shows that its turn was taken (138a §13.4).

**Steps:**
1. In the app, open **Chat** (sidebar, NOW). The composer is one text box ("Message the team. Type @ to name an agent.") and a **Send** button. There is no To field and no seat button.
2. Type a short prompt with no `@` (for example "list the open missions") and press **Send**. Watch the stream.
3. Send a prompt that takes a while (for example a research question), and leave it running for more than 30 seconds. If you can, leave one running for more than 5 minutes.
4. Close the app. In a terminal, run `delphi chat`, type a short prompt and press Enter. Then `/quit` and reopen the app.
5. **A stale view (only if you can arrange it).** Have two app windows on the same mission at once. Send a turn from the first. In the second, without waiting for it to redraw, type some text and press **Send**. (How to open a second window on one mission is not checked here; skip this step if you cannot, and say so in Notes.)

**Expected:**
- Each send creates a task. The text box clears only once the daemon took the turn.
- With no `@`, the reply comes from the orchestrator (its badge).
- Under your message, **Delivered** appears once the daemon took the turn.
- Between 0.3 and 1.8 seconds later, a small bubble with three dots opens under the badge of the role that took it. A screen reader reads it as "<name> is working".
- At 30 seconds with no answer, that bubble becomes one line built from the task's own steps (for example "Working on Work.tsx and engage.ts; 4 tool calls so far"), and a new bubble with dots opens under it for the answer. The line is updated in place every 30 seconds. Past 5 minutes it adds "see Work view".
- The answer replaces the dots. A card the task raises shows at once.
- The reply to the chat prompt appears in the terminal. `delphi chat` prints plain lines and never moves the cursor or redraws the screen.
- Step 5: the second window is not sent. It says "The thread moved on since this was drawn. It has been redrawn and your text is kept, unsent: read it, then send again." The thread redraws, and your text is still in the box.

**Failure looks like:** step 5 sends the stale turn, or clears your text; Send stays disabled with the daemon attached; no **Delivered**; the dots never open; the 30-second line reads like an agent's prose rather than counts and file names; the task never appears; `delphi chat` draws a full screen or colour.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Step 5 run: yes / no (why): ____________
Notes: ____________

**Say:** ____________

### A2. Row 2: address one role with `@role`

**Proves:** a turn goes to the role named with `@`, and to the orchestrator without one (138a §13.3).

**Steps:**
1. In Chat's composer, type `@` and pick a role from the list that opens (for example the scout). The pick writes `@<name> ` into the text. Type a short question after it and press **Send**.
2. Send a turn that names two different roles, for example `@<scout's name> and @<writer's name>, which of you should take this?`.

**Expected:** step 1's reply comes from that role only: its badge is on the reply. Nothing else on screen says where the turn went; the badge does. Step 2 goes to the orchestrator, who may pass it on.

**Known, not a failure:** until a small 138a follow-up lands, your own message bubble may still show "asked <role>" under it. That label is a leftover the follow-up removes; judge the step by the reply's badge only.

**Failure looks like:** no role list after `@`; another role answers step 1; step 2 goes to one of the two named roles.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

**Say:** ____________

### A3. Row 4: a turn sent from the app while a terminal holds the session

**Proves:** the app never takes or waits for the seat, and a console that holds it sees the app's turn as one line (138a §13.2 items 1 and 4, AC-10).

**Steps:**
1. In a terminal, run `delphi chat`. Leave it open. It holds the session.
2. In the app's composer, send a short prompt.
3. Look at the terminal.
4. In a second terminal, run `delphi chat`. Note the exit code with `echo $?`.

**Expected:**
- Step 2 sends at once. The app asks for no seat and shows **Delivered**, as in A1.
- Step 3: the terminal prints one line, "app sent a turn to <role>", with the name of the role that took the turn. Your prompt's text is not printed there.
- Step 4: the second console is refused while the first holds the seat (consoles still keep the seat against each other). Write down what it said and the exit code.

**Failure looks like:** the app is refused or asks for a seat while the terminal holds it; the terminal shows nothing for the app's turn, or shows the prompt's text; the app's send makes the terminal lose the seat.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Exit code at step 4: ____
Notes: ____________

**Say:** ____________

### A4. Row 5: stop a task, and Stop all, in the attached workspace

**Proves:** cancel one task and cancel all, from the Work view of the workspace the window is attached to (138a AC-7).

**Steps:**
1. Start three tasks that take a while (for example three research questions).
2. In Chat, press **Work view** (above the composer). On one task's row press **Stop**.
3. Press **Stop all**. Read the confirmation, press **Keep them running** once, then **Stop all** again and confirm with the button that names the count ("Stop all 2 running tasks").
4. With nothing running, check whether **Stop all** is offered.

**Expected:**
- Stop on one task stops only that task and never asks.
- Stop all asks once, naming the running count, and only when tasks run. After the confirmation, every task of this workspace is stopped.
- With nothing running, Stop all is not offered.

**Failure looks like:** a task keeps running after its Stop; Stop on one task asks; Stop all asks when nothing runs, or never asks; a stopped task shows as running.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

**Say:** ____________

### A4b. Stop a workspace the window is not attached to (138b H4; part of row 5's live check)

**Proves:** a workspace other than the attached one can be stopped from the app, with one confirmation when it has tasks running (138b OD-5).

**Steps:**
1. Have a second workspace running with one task in progress (`delphi workspaces` lists it as working).
2. Open the workspace switcher (the workspace name in the title bar). Next to that second workspace, press **Stop**.
3. Read the confirmation and press **Keep it running**. Then press **Stop** again and confirm with the button that names the count.
4. Repeat on a running workspace with no task running.

**Expected:** with tasks running, the first press asks once, with a button that names the count and **Keep it running**. After the confirmation, that workspace's daemon stops (`delphi workspaces` shows it stopped). With no task running, one press stops it. The attached workspace is not touched.

**Failure looks like:** no confirmation while tasks run; a confirmation with no count; the wrong workspace stops.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

**Say:** ____________

### A5. Row 6: every task and its state, why a task stopped

**Proves:** the Work view lists every task with its role, state, elapsed time, tokens and the card it waits on.

**Steps:**
1. With two or three tasks in different states (one running, one finished, one stopped from A4, one waiting on a card if you can arrange it), open **Chat > Work view**.

**Expected:** one row per task, each with its role, its state, the elapsed time and its tokens. A task waiting on a card shows **Open the card** or "Waiting on card <id>". A stopped task says it was stopped.

**Failure looks like:** a task missing; a finished task shown as running; no tokens or no time.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

**Say:** ____________

### A6. Row 14: reattach after a daemon restart

**Proves:** the app reconnects by itself and rebuilds what it shows.

**Steps:**
1. With the app open on the Work view and one task running, run `delphi daemon restart` in a terminal.
2. Wait for the app to reconnect, without touching it.
3. Also run `delphi chat` before the restart and leave it open; check it reattaches.

**Expected:** the app shows it is not connected for a moment, then attaches again by itself. The Work view is rebuilt: no task the daemon reports ended is shown as running. `delphi chat` says it reattached.

**Failure looks like:** the app stays disconnected until it is reopened; a stale task still shows as running.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

**Say:** ____________

### A7. Row 18: every waiting card in one list, a Red card answered from the app

**Proves:** waiting cards are listed together and a real Red card is answered from the app.

**Steps:**
1. Start a task that will need a Red card (for example ask the builder to run a command that needs approval, in the **scratch** home if you prefer).
2. Open **Decisions** (sidebar, NOW). Use the **Approvals** pill. Open the card from the list.
3. Read the action, then answer it.
4. Go back to **Chat > Work view** and check the task's row.

**Expected:** the card is in the Decisions list and on the task's row (**Open the card**). Its hashed fields are drawn whole; a cut one shows its head, its tail and **Show all**. Your answer is taken once, and the task goes on (or stops, if you denied it).

**Failure looks like:** the card is only in one place; the answer is not taken; the card stays listed after the answer.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Card kind and answer: ____________
Notes: ____________

**Say:** ____________

### A8. Row 42: reduce motion

**Proves:** nothing moves in the app under reduce motion; `delphi chat` never animates.

**Steps:**
1. Turn on **System Settings > Accessibility > Display > Reduce motion**.
2. In the app, with a task running and a card waiting, look at the Work view, the card's deadline, the title row and the **Councils** item in the sidebar (if a Council runs).
3. Still with Reduce motion on, send a turn from Chat's composer and watch the bubble under the role's badge.
4. Turn Reduce motion off again.
5. In a terminal, run `DELPHI_REDUCE_MOTION=1 delphi chat`, send a prompt, then run it again without the variable. Compare.

**Expected:** no spinner or animation in the Work view; the deadline is a fixed time, not a countdown; nothing in the title row moves; the Councils live dot is solid. Step 3: the working bubble opens at once, with no 0.3-1.8 second wait, and shows a still "•••" that does not pulse. The 30-second line still appears, as plain text. `delphi chat` prints the same plain lines with or without the variable.

**Failure looks like:** any spinner, pulse or countdown under Reduce motion; dots that pulse, or a wait before they open.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

**Say:** ____________

### A9. Row 57: window title and Dock badge

**Proves:** the title and the Dock badge show how many cards wait, as a number only.

**Steps:**
1. Have one or two cards waiting (as in A7).
2. Hide the app with Cmd+H. Look at the Dock icon.
3. Show the app again and read the window title.
4. Answer every waiting card. Look at the badge and the title again.

**Expected:** the badge shows the count as a number only. The title reads "Delphi (N)". With no waiting card the badge is gone and the title reads "Delphi". No role, task or tool text ever appears in either.

**Failure looks like:** a stale count after answering; any text other than the number.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

**Say:** ____________

### A10. Row 8: the restart banner (done)

Row 8 is closed in the ledger (P6, #1129). No step is owed here. The banner still appears after a restart with tasks running; if you see it during the day trial, note anything wrong in Part D.

---

## Part B: rehearsals (rows 19, 33, 36, 39, 46, 51; no fallback)

These six workflows have no terminal fallback after R1. Each one is done **in the app only**, end to end, with the key holding `private`. If one fails, it blocks R1 until it passes on a later run.

The ledger's `rehearsal` cell takes one line. Keep `operator-said:` last and do not put a `|` in your words; the cell is part of a table.

### B1. Row 19: everything you owe, answered

**Proves:** the needs-you list in the app (the owed list, 138b P1) shows every raised decision and the digest's current item, and each is answered on the app's decision card (138b P2).

**How the digest works (read from the code):** no timer builds it. The daemon works out the digest's current item when the app asks, from the library and the mission's events. It offers **one item at a time**, in a fixed order: claim reviews first, then an acquisition batch, then a staged note, then a consolidation proposal, then provisional notes. The accept-all card is separate. At most 10 items a day are offered unless `[memory] digest_daily` says otherwise. So to see one item of each kind, answer the first and the next one appears.

**Setup (the orchestrator session prepares this for you before the rehearsal):**
1. **A claim review** (answered with keep or dismiss). Two claims that nearly agree make a pair that may disagree:
   ```sh
   delphi claims add "the retry limit for the billing service is three attempts" --home "$SCRATCH"
   delphi claims add "the retry limit for the billing service is five attempts" --home "$SCRATCH"
   delphi claims review --home "$SCRATCH"    # reading only: the pair should be listed
   ```
   Claims are kept once per install, so use the scratch home unless you want these two in your real library.
2. **A digest item that needs `review`.** The simplest is a **provisional note**: from a Claude Code session using the Delphi plugin on the same home, the session calls `propose_note` with a short note. A note is offered after any claim review, so it shows once the pair is answered. Other kinds also count: an acquisition batch needs `[library.acquire] enabled = true` and a day's run; the accept-all card needs accept-all turned on (`delphi validation accept-all --list`). **Not verified:** that a note proposed this way is offered on the same day. If none appears, the session says so and finds another kind before the rehearsal.
3. **A non-Council raised decision.** In the app's Chat, ask the orchestrator to raise a `question` decision for you to answer (`raise_decision`).
4. The app's key holds `private` and `review` (`delphi app list`).

**Steps (in the app only):**
1. Open **Decisions** and use the **All** pill. The raised decision and the digest's current item are both in the list.
2. Open the raised decision. Read the card ("A decision waiting on you", "Raised by …"). Pick an answer.
3. Open the digest item (the claim review). Answer **keep** or **dismiss**.
4. Wait for the next digest item (the provisional note, or the kind the session prepared). Open it and answer it.
5. Check that each one leaves the list (or is marked answered).

**Expected:** each card shows its title, summary and choices, drawn inert. Each answer is taken once. The claim review offers only keep and dismiss in the app. Step 4 is refused if the key lacks `review`; it never asks for a seat.

**Failure looks like:** an item is missing from the list; an answer is refused with `private` and `review` held; an answered item stays.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

Ledger line (copy, fill in, leave `operator-said:` for your words):

```
outcome: pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; private: yes (<how>); raised: <kind and what it asked>; digest_answer: <claim review or staged note>; digest_review: <provisional note, acquisition, consolidation or accept-all>; review: yes; operator-said:
```

**Say:** ____________

### B2. Row 33: a Council's choice, and Follow

**Proves:** a Council that asks you to choose is answered from the app's decision card, and Follow starts its next steps.

**Prepare:** a Council that ends by asking you to choose. Start one in **Councils > New Council** (or **Start a Council**) on a real question with two clear options.

**Steps:**
1. When it finishes, open **Decisions**. The Council's choice is in the list as a raised decision. Open it there: it opens on the same decision card as row 19. **Open in Councils** only takes you to the Council's page; it is not where you answer.
2. Read the options on the card and pick one. Write down the option.
3. In **Councils**, on that Council, press **Follow the next steps**.

**Expected:** the card opens with your key's `private`. The choice is taken once and the item leaves the list. Follow starts work once, and it shows in Chat's Work view.

**Failure looks like:** the card is refused; the choice is taken twice or not at all; Follow starts twice or not at all.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

```
outcome: pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; private: yes (<how>); choose: <the option chosen on the card>; operator-said:
```

**Say:** ____________

### B3. Row 36: export a mission across a reconnect

**Proves:** the export holds every session of the mission, across a reconnect and a restart.

**Steps:**
1. In a mission, send one prompt. In **Missions**, press **New session** and send another prompt.
2. Run `delphi daemon restart` and let the app reconnect.
3. Open **Chat > Work view**. Press **Export mission**. Then press **Export session**.
4. Open the files in your Downloads folder.

**Expected:** the mission file holds both sessions' prompts and replies. The session file holds the current session only. The view says the file went into Downloads, readable by you only (`ls -l` shows `-rw-------`). No History records and no private-scope items are in it.

**Failure looks like:** a session missing after the restart; the file readable by others; the export refused with `private` held.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

```
outcome: pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; private: yes (<how>); operator-said:
```

**Say:** ____________

### B4. Row 39: History, read only

**Proves:** the project history is readable in the app and nothing in it changes anything.

**Steps:**
1. Open **History** (sidebar, ARCHIVE).
2. Open two or three records, including the **Project report**.

**Expected:** records are listed and open, marked "READ-ONLY · PRIVATE GRANT". No button changes anything.

**Failure looks like:** the view is empty while `delphi history` holds records; any record can be edited.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

```
outcome: pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; private: yes (<how>); operator-said:
```

**Say:** ____________

### B5. Row 46: a host handoff opened and resumed

**Proves:** a coding tool's handoff is carried into the mission as a task from the app.

**Prepare:** a handoff from a host. In Claude Code with the Delphi plugin, ask it to write a handoff (`handoff_put`) for a small task.

**Steps (in the app only):**
1. Open **Handoffs** (sidebar, ARCHIVE). The handoff is in the list. Open it.
2. Read **Written by**, **Bound to**, **Runs as**, **Taint** and the body.
3. Press **Resume in this mission**. It needs `control` and no seat.

**Expected:** the body shows under "BODY · PRIVATE GRANT". Resume starts one task in this mission, run by the role it names, with the handoff's taint kept. No folder is asked for.

**Failure looks like:** the body is hidden with `private` held; Resume starts work in another mission or twice.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

```
outcome: pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; private: yes (<how>); operator-said:
```

**Say:** ____________

### B6. Row 51: the notebook, read and pinned

**Proves:** the mission notebook is read in the app, and a reply and a document are pinned to it.

**Steps:**
1. In **Chat**, on a finished reply, open it whole (**Show all** if it is folded), then press **Pin to the notebook**.
2. Open **Research**, search, and open a knowledge-base document. Press **Pin to the notebook**.
3. Open **Missions**, then **Open Notebook →**.

**Expected:** both pins are in the **Notebook**, each with who wrote it, its taint and "selected by" you. Text is drawn inert.

**Failure looks like:** a pin missing; a pin shown as written by you; the notebook refused with `private` held.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

```
outcome: pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; private: yes (<how>); operator-said:
```

**Say:** ____________

---

## Part C: rows built by 138b P4b (and the closed rows 40 and 53)

P4b is merged. The ledger owner's bar for rows 49 and 52 is this live check (138b H6), not the merge. Each result goes in the row's live-check cell or its note, as free text. A pass here does not close the row by itself; the session that owns the ledger closes it.

### C1. Row 52: save a reply, and a file dropped from Finder (138b P4b)

P4b is pull request #1137, merged. Use the **scratch** home for the drops if you prefer not to add test pages to your knowledge base.

**Steps:**
1. **A reply.** In **Chat**, open a finished reply whole and press **Save to the knowledge base**.
2. **A reply that quotes you.** Send a prompt of at least 40 characters, ask the agent to repeat it word for word, and try to save that reply.
3. **A file from an ordinary folder.** Make `~/Desktop/drop-test.md` (or one in `~/Documents`) with a line of text. Drag it from Finder onto the app window. Open **Research**, search for anything, and find **Dropped files** on the Knowledge page. Press its **Save to the knowledge base**.
4. **A file under `/tmp` (an expected refusal).** Run `echo "# tmp drop" > /tmp/drop-test.md`. In Finder press Cmd+Shift+G, type `/tmp`, and drag `drop-test.md` onto the window.
5. **Not Markdown.** Drop a `.txt` or a folder.

**Expected:**
- Step 1 says "Saved to the knowledge base. It is untrusted and not validated, and keeps who wrote it; you are recorded as the one who chose it."
- Step 2 is refused, and nothing is saved.
- Step 3 saves the file. The page is untrusted and attributed to "a file dropped on the app".
- Step 4 is refused: the row says "reached through a linked folder: drop the file from where it is" and offers no Save. On macOS `/tmp` is a link to `/private/tmp`, and P4b refuses a path that is not canonical. If it saves instead, write down what you saw: Finder may have handed the app the `/private/tmp` path.
- Step 5 says why it was not taken ("not a Markdown file (`.md`)" or "a folder or a special file: drop one Markdown file").
- Nothing is saved by the drop alone, only by Save.

**Failure looks like:** a save without pressing Save; a quoting reply saved; a page shown as written by you or as trusted; the Desktop or Documents file refused.

Live-check result (free text, for the row's live-check cell or note): `pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; <what was run>`
Result: pass / fail  Date: ______  delphi: ______  app: ______
`/tmp` drop: refused as linked folder (expected) / saved / other: ____________
Notes: ____________

**Say:** ____________

### C2. Row 49: cite a document into the composer (138b P4b)

**Steps:**
1. Open **Research**, search, and open a knowledge-base document. Press **Cite in prompt**.
2. Go to **Chat**. Check the chip beside the composer.
3. Type "summarise the cited document in two lines" and press **Send**.
4. Cite nine different documents in a row.

**Expected:**
- Step 1 says "Cited: it goes with your next turn in Chat."
- The chip shows the document's pointer and can be removed.
- The reply shows the agent read that document. Your message shows the pointer as `@<pointer>` on its own line.
- Step 4: the ninth says "Not cited: a turn carries at most 8 cites. …"

**Failure looks like:** the pointer is pasted into the text box as text; the agent does not see the document; more than 8 go with one turn.

Live-check result (free text, for the row's live-check cell or note): `pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; <what was run>`
Result: pass / fail  Date: ______  delphi: ______  app: ______
Notes: ____________

**Say:** ____________

### C3. Row 40: Settings shows each role's settings (done)

Row 40 is closed in the ledger as a 138b row (P8, #1164). No step is owed here. If **Settings > Routing & Quotas** shows a value that differs from `/settings` in `delphi chat` during the day trial, note it in Part D.

### C4. Row 53: Research this, and cancel (done)

Row 53 is closed in the ledger as a 138b row (P9, #1165). No step is owed here. Since 138a D3, **Research this** needs no seat. If you start or cancel a run under **Running research** during the day trial and something goes wrong, note it in Part D.

---

## Part S: spec 151 and 138a T1 (the app's look and its new controls)

These steps close the 138a T1 manual check (`tracker/138a/T1.md`), the hands-on part of 151 S8 and S9, and the `conformance: owed` line of 151 S1-fix to S10c (`tracker/151/*.md`, spec 151 §10.3). Run them on the same release as Part A. A2 already covers sending to a role picked with `@`; S2 covers only what A2 does not.

### S1. 138a T1: the title bar drags the window (macOS)

**Proves:** the bar moves the window, its buttons still work, and a double click does nothing.

**Steps:**
1. Drag the window by an empty part of the title bar, then by the Delphi wordmark.
2. Click the sidebar toggle, then the workspace switcher (its icon and its label). With the switcher open, click a row, select some of its text, and press on its padding and its scrollbar.
3. Double-click an empty part of the title bar.
4. Look at the traffic lights (the red, yellow and green window buttons).
5. Open a waiting card in Decisions. Drag the window by the bar, release, then click Allow or Deny at once.

**Expected:**
1. The window follows the drag both times.
2. Each button works. The switcher's menu opens under its button. Rows click, text selects, and a press on the padding or scrollbar does not move the window.
3. Nothing happens: no zoom, no full screen.
4. They sit clear of the sidebar toggle and the role dots.
5. The card's buttons wait a moment before a click counts, as they do when a card first opens.

**Failure looks like:** the window does not move; a button or switcher row moves the window instead of clicking; a double click zooms; the traffic lights overlap a control; a click right after the drag answers the card at once.

Result: pass / fail  Date: ______  macOS: ______  app: ______
Notes: ____________

**Say:** ____________

### S2. 151 S8: `@` autocomplete details

**Proves:** the list only helps you pick a role. It never sends anything and never edits text you typed.

**Steps:**
1. In Chat's composer, type `@s`. Move through the list with the arrow keys, then press Esc.
2. Clear the box. Type `@sc` and pick the scout with Enter, then press Cmd+Z.
3. Clear the box and type `red flags in the plan`. Move the cursor to the very start, type `@`, then pick any role with Tab.
4. Clear the box and type `please ask @sc`. Pick the scout from the list, then type ` about it`.
5. Clear the box and type `ops@builder.dev`.

**Expected:**
1. The list opens, filters to roles whose name or role ID has "s" in it (those starting with it first), follows the arrows, and closes on Esc. Nothing is sent.
2. The text becomes `@<scout's name> ` (the theme's name, or the role ID where the name is not one word). Nothing is sent. Write down what Cmd+Z does: it may bring back `@sc`, or do nothing. Either is acceptable if it never sends and never deletes other text.
3. The `@` becomes `@<name> ` in front of the text, and `red flags in the plan` is still there, whole.
4. The list opens after the space, and the pick writes `@<scout's name> ` in place. The rest of the text is kept. Sent, it goes to the scout (A2).
5. No list opens: an `@` inside a word is not a mention.

**Failure looks like:** a pick sends the message; any text you typed is deleted; the list opens for an `@` inside a word; it animates while reduce motion is on.

Result: pass / fail  Date: ______  app: ______
Cmd+Z did: ____________
Notes: ____________

**Say:** ____________

### S3. 151 S9: Teach Lesson

**Proves:** a lesson from the agent page goes to the orchestrator as a request, never as a lesson already learned.

**Steps:**
1. Open **Agents & Skills**, then one agent (for example the builder), and press **Teach Lesson**.
2. Read the box. Type a short lesson, for example `Run the gates before you push.` Tick one sibling.
3. Read the prompt preview, then press **Send to <orchestrator's name>**.
4. Open the task with **Open in Chat** and read the orchestrator's answer.

**Expected:**
1. A box opens under the breadcrumbs. It shows the orchestrator's chip, a blue "Routes via …" tag, and a line saying teaching prompts go to the orchestrator first.
2. This agent's box is ticked. Two sibling boxes are unticked.
3. The preview shows a code-written first line naming the ticked role IDs, then `----- lesson as typed by the operator -----`, then your text exactly. **Send** needs no seat. After the press, the tag turns green, says "Sent to … for review", and shows a task id.
4. The orchestrator writes no lesson itself. It proposes a rule (shown read-only in Decisions) or gives you a `delphi teach …` command to type. Nowhere does the app say the lesson was learned.

**Failure looks like:** Send asks for a seat; the tag turns green without a task id; the prompt differs from the preview; anything says "learned"; the orchestrator writes the lesson itself.

Result: pass / fail  Date: ______  app: ______
What the orchestrator did: ____________
Notes: ____________

**Say:** ____________

### S4. 151 S1-fix to S10c: compare each screen with the prototype

**Proves:** the app looks like the approved prototype against a real daemon, not only with sample data. This turns each slice's `conformance: owed` into `conformance: met`.

**What it needs from you:**
- **Captures.** One screenshot per screen below, from the app connected to a real daemon. Either take them yourself, or allow a session to take them: **System Settings > Privacy & Security > Screen Recording**, turn on your terminal app, and say so.
- **The prototype.** Open `specs/assets/151-app-control-evolution/app-evolution-prototype.html` in a browser, beside the app.
- **One note per screen**, in your own words: "matches", or what differs and whether that is acceptable.

**Steps:** for each screen, open it in the app and in the prototype, look at both, and write the note.

| Screen | Slices | Note |
| :-- | :-- | :-- |
| Title bar, sidebar (four groups, icons) | S1-fix | ____ |
| Chat (no right rail, your bubbles on the right, no roster copy) | S2-fix, S6-fix | ____ |
| Decisions, Councils front page and detail (record path by the crumbs, one stance line per seat) | S2-fix, S3-fix, S10c | ____ |
| Missions (status line per row, waiting count on the current mission only) | S3-fix, S10b | ____ |
| Research, Work Output (under ARCHIVE, grid first) | S4-fix, S7-fix | ____ |
| Agents & Skills, and one agent's page (facts, lessons, skills, Teach Lesson) | S5-fix, S10a, S9 | ____ |
| Settings (opens on Connectors & CLIs, values read-only, tokens not dollars) | S5-fix, S7-fix | ____ |
| History, Handoffs (split view) | S5-fix, S10c | ____ |

**Expected:** every row matches, or differs only where spec 151 §9.3, §11 or §12 says a part is not served or was changed on purpose.

**Failure looks like:** a panel shows a number or a status with no daemon behind it; a control that does nothing is drawn as enabled; a screen's layout is far from the prototype.

Result: pass / fail  Date: ______  app: ______  Captures by: me / a session
Notes: ____________

**Say:** ____________

---

## Part G: the rows 146-A6 added (rows 67, 68, 70, 71)

Every step here **needs the release with 146 G1-G4 (#1207)**. On an earlier release the commands do not have these flags, and the row stays open. Row 69 (bulk allow of amber cards) is dropped by 146-A6; there is no step for it.

Each row's result goes in its ledger row as a recorded check: `check: <YYYY-MM-DD>, delphi <version>, <what was run>, <what it did>`. G1, G2 and G4 are run in your own Terminal app, typed by you; G3 is run in the app.

### G1. Row 67: `delphi mcp --enable on` and `off` (needs the release with 146 G1-G4 (#1207))

**Proves:** the host-tools switch the console's `/mcp on|off` set is set from the terminal, through the daemon only, and fails closed without one.

**Steps:**
1. With the daemon running, run `delphi mcp --enable off`, then `delphi mcp --enable on`. Each time, look at `[mcp] enabled` in the workspace's `config.toml` (`~/.delphi/workspaces/<workspace>/config.toml`).
2. Run `delphi mcp --enable maybe`. Note the exit code with `echo $?`.
3. Stop the daemon with `delphi daemon stop`. Copy the file aside: `cp ~/.delphi/workspaces/<workspace>/config.toml /tmp/config-before.toml`. Run `delphi mcp --enable off` and note the exit code. Then run `cmp ~/.delphi/workspaces/<workspace>/config.toml /tmp/config-before.toml`.
4. Start the daemon again with `delphi daemon start`.

**Expected:**
- Step 1 prints "host tools are off ([mcp] enabled = false, as the daemon reports it)", then the same with "on" and `true`. `config.toml` follows each time.
- Step 2 is refused (exit 2) and nothing is asked.
- Step 3 prints "Nothing was changed. Start the daemon with `delphi daemon start` and run this again, or set `[mcp] enabled` in <path> by hand." It exits 1, starts no daemon, and `cmp` prints nothing (the file is byte for byte the same).
- Inside an agent seat it is refused before the daemon is asked. You do not need to test that here; the message would say "turning host tools on or off is the operator's, and this process was started by an agent seat".

**Failure looks like:** step 3 changes `config.toml` or starts a daemon; the printed state differs from the file; step 2 changes anything.

Result: pass / fail  Date: ______  delphi: ______
Exit codes: step 2 ____  step 3 ____
Notes: ____________

**Say:** ____________

### G2. Row 68: `delphi pages search <q> --refresh` (needs the release with 146 G1-G4 (#1207))

**Proves:** a cached search page is refreshed from the terminal through the daemon's `pages.refresh`, and the output says "refreshed" only when the daemon confirms it. A refresh writes a page, so it spends tokens.

**Steps:**
1. Run `delphi pages search <a topic you searched before>` (no flag). Note the label at the end of the output.
2. Run `delphi pages search <the same topic> --refresh`. Note the label.
3. If a refresh is refused (for example a budget or the outbound policy stops it), run step 1 again afterwards.

**Expected:**
- Step 1 serves the cached page, as before.
- Step 2: "refreshed" appears only when the daemon says the page was written now. Otherwise the label says why not: "cached (not refreshed)", "not refreshed (claims only)" or "not confirmed refreshed (the daemon's answer did not say)".
- A refused refresh prints "delphi pages search --refresh: not refreshed: <why>", shows no page and exits 1. Step 3 then shows the same cached page as step 1: the refusal left the cache as it was.

**Failure looks like:** "refreshed" on a page the daemon served from its cache; a refused refresh that shows a page or changes the cached one.

Result: pass / fail  Date: ______  delphi: ______
Label at step 2: ____________
Notes: ____________

**Say:** ____________

### G3. Row 70: pin and export record the learning signal once (needs the release with 146 G1-G4 (#1207))

**Proves:** the app's pin and export of a reply record `answer.accepted`, the signal role learning reads, once per answer (146-A6 §17.1 item 5). The app's key needs `control` (Section 0).

**Steps:**
1. Run `delphi workspaces` and `delphi missions`. Write down the workspace name and the current mission's id.
2. In the app's **Chat**, send a short prompt and wait for the reply.
3. Count the signals so far:
   ```sh
   cat ~/.delphi/workspaces/<workspace>/local/missions/<mission>/events/*.jsonl | grep -c '"type":"answer.accepted"'
   ```
4. Open the reply whole (**Show all** if it is folded) and press **Pin to the notebook**. Run the count again.
5. Open **Chat > Work view** and press **Export mission**. Run the count again.
6. Press **Pin to the notebook** on the same reply again, if it is offered. Run the count again.

**Expected:**
- Step 4 adds one. The new line has `"how":"pin"` and the reply's task id, and nothing else of the reply.
- Steps 5 and 6 add nothing: that answer is already recorded.
- A pin of a knowledge-base document records nothing.

**Failure looks like:** no new line after the pin; a second line for the same answer; the line holds the reply's text.

Result: pass / fail  Date: ______  delphi: ______  app: ______
Counts: before ____  after pin ____  after export ____  after second pin ____
Notes: ____________

**Say:** ____________

### G4. Row 71: the history notice on the first `delphi chat` attach (needs the release with 146 G1-G4 (#1207))

**Proves:** spec 102's first-run history notice, which the old console showed, is shown once by `delphi chat`, and not again.

The notice is shown once per workspace. If your normal workspace already showed it in the old console, it will not show again there, so use a new scratch home.

**Steps:**
1. Make a new scratch home and answer **yes** to the history question in its guided setup:
   ```sh
   export SCRATCH2=$(mktemp -d)
   delphi --home "$SCRATCH2"
   ```
2. Run `delphi chat --home "$SCRATCH2"` in your own Terminal. Read what it prints before the prompt. Then `/quit`.
3. Run `delphi chat --home "$SCRATCH2"` again. Then `/quit`.
4. Run `echo hi | delphi chat --home "$SCRATCH2"` and check that it prints no notice.

**Expected:**
- Step 2 prints the notice once: "Delphi is keeping a history of your prompts and what came of them on this machine only (redacted, never sent anywhere). Turn it off with `delphi history off`; …".
- Step 3 prints no notice.
- Step 4 prints no notice either (a pipe is not your terminal).
- If step 1 already showed the notice, or step 2 shows none, write down where it appeared. It may have been shown during setup; that is not a fail of this row, but say so.

**Failure looks like:** the notice on both attaches; no notice ever on a home that answered yes; the notice through a pipe.

Result: pass / fail  Date: ______  delphi: ______
Where the notice first appeared: ____________
Notes: ____________

**Say:** ____________

---

## Part U: the plugin and file-host refresh (spec 074 U3b–U3d)

These steps are the terminal proof of spec 074's U3b, U3c and U3d (`tracker/074/U3b.md`, `U3c.md`, `U3d.md`). They are not ledger rows: the results go to the session that owns those slices.

**Run every step in your own Terminal app**, typed by you. Not in an agent's shell or a Claude Code Bash tool, and not piped, unless a step says so: the questions and the refresh only happen at your own terminal, and a step checks that they do not happen elsewhere. Install the release with `install.sh` or `delphi update` first (Section 0). U2 and U3 were written for the update from 0.7.2. If you are already on 0.7.3, the first `delphi update` to this release may ask U2's question at once; write down which update asked.

### U1. U3b: `delphi connect <host> --update` (Codex shown)

**Proves:** a stale host plugin is upgraded only after you type the exact phrase, and only Delphi's marketplace is touched. Codex is shown; Claude Code (`claude-code`) and Copilot (`copilot`) take the same shape.

**Steps:**
1. Run `delphi mcp --check codex`.
2. Run `delphi connect codex --update`. Read the plan. At the prompt, type a wrong phrase first.
3. Run `delphi connect codex --update` again, and this time type the exact phrase the plan asks for.
4. Run `delphi mcp --check codex` again.

**Expected:**
- Step 1 shows the Delphi plugin stale.
- Step 2: the plan shows `codex plugin marketplace upgrade delphi`, a `CODEX_HOME` line, and "Codex's other marketplaces are not upgraded". The wrong phrase gets "not confirmed; nothing was run".
- Step 3 runs the upgrade.
- Step 4 shows the plugin current. Any other Codex marketplace is unchanged.

**Failure looks like:** the upgrade runs on a wrong phrase; another Codex marketplace is upgraded; `--check` still shows stale after the upgrade.

Result: pass / fail  Date: ______  delphi: ______  Host tried: codex / claude-code / copilot
Notes: ____________

**Say:** ____________

### U2. U3d: the y/N question in `delphi update`

**Proves:** `delphi update` offers to update a stale host plugin with a y/N question, only at your own terminal, and a plain Enter runs nothing.

**Important:** the question appears only on the **second** `delphi update` after you install from 0.7.2. The first update asks nothing, because the old 0.7.2 program does not pass the flag. Run `delphi update` again: it says you are already on the newest release, and this time the new program asks.

**Steps:**
1. Have a stale Claude Code, Copilot or Codex plugin (for example, do this before U1, or on a host U1 did not upgrade).
2. Run `delphi update` a second time after installing 0.7.3. Read past the host lines.
3. At the question, press Enter.
4. Run `delphi update` again and answer `y`.
5. Run each of these, and check that none of them asks: `delphi update --check`, `delphi update --no-hosts`, `delphi update | cat`. If you can, also have an agent run `delphi update` from its Bash tool.

**Expected:**
- Step 2: after the host lines, `update the Delphi plugin in <host> now? [y/N]`.
- Step 3: nothing runs; it goes on to the next host.
- Step 4: connect's plan and its typed phrase appear, as in U1.
- Step 5: no question in any of them.

**Failure looks like:** a question on the first update from 0.7.2 (write it down: it is not a fail of U3d, but it is unexpected); no question on the second; Enter runs something; a question under `--check`, `--no-hosts`, a pipe or an agent's shell.

Result: pass / fail  Date: ______  delphi: ______  Updated from: ______
First update asked: yes / no
Notes: ____________

**Say:** ____________

### U3. U3c: file-host refresh (Gemini CLI or Antigravity)

**Proves:** Delphi keeps its record of a file host's install in its own home, refreshes its own files on update, leaves files you changed alone, and rewrites nothing unless the update runs at your own terminal. Gemini CLI is shown; Antigravity connected by `delphi connect` takes the same shape.

Steps 1 and 2 run on 0.7.3. Steps 3 to 5 need the release after it, because there must be newer files to refresh.

**Steps:**
1. With a Gemini install made before 0.7.3, run `delphi update`.
2. Run `delphi connect gemini`. Check whether `~/.delphi/operator/gemini-installed.json` exists, and whether `installed.json` is still in the host folder (`~/.gemini/extensions/delphi/`).
3. On the next release, run `delphi update` at your terminal. Then read the end of `~/.delphi/operator/connect-audit.jsonl`.
4. Before the update after that one (or on a second machine or home), edit `~/.gemini/extensions/delphi/DELPHI.md`, then run `delphi update`.
5. Run `delphi update --check`, then `delphi update | cat`.

**Expected:**
- Step 1: "no record of this install in Delphi's home … `delphi connect gemini` writes one".
- Step 2: the record is `~/.delphi/operator/gemini-installed.json`, and the in-folder `installed.json` is gone.
- Step 3: "gemini: refreshed N of Delphi's files to release X". The audit file gains `update.refresh.start` and `update.refresh` lines.
- Step 4: the edited file is "left as they are (changed since Delphi wrote them)".
- Step 5: `--check` only lists "would refresh" and changes nothing. The piped run says "not rewritten, because this update is not running at your own terminal".

**Failure looks like:** the record stays in the host folder after `connect`; an edited file is overwritten; anything is rewritten under `--check` or a pipe; no audit lines after a refresh.

Result: pass / fail  Date: ______  delphi: ______  Host: gemini / antigravity
Steps 3 to 5 run on release: ______
Notes: ____________

**Say:** ____________

## Part D: the day trial

**What it is:** one normal working day driven from the app and `delphi chat` only, with no `delphi-ui` and no `delphi --full-screen` or `--inline`. It is a hard gate for R1 (§12.3 item 6).

**The day must cover:**
- sending prompts and addressing roles, from the app and from `delphi chat`;
- answering every card and decision that comes up, from the app (Decisions) or `delphi chat`;
- stopping work, and a daemon restart if one happens;
- reading what agents did: Chat, the Work view, Work Output, History;
- research and the knowledge base: Research, a pin, a save, a cite if P4b has shipped;
- a Council if you need one that day;
- settings changes at the terminal (`/settings`, `/pace`, `/budget`, `/permissions`);
- the end of the day: an export of the mission.

**How to record it.** Keep a short list as you go. Each time you reach for something and it is missing, or you have to go back to the old console, write it down. Each such item becomes a new ledger row and must be closed before R1.

Date: ______  delphi: ______  app: ______
Result: pass / fail
Things I reached for and did not find:
1. ____________
2. ____________

Ledger line:

```
day-trial: pass; date: <YYYY-MM-DD>; delphi: <version>; app: <version>; rows added: <none, or the list>; operator-said:
```

**Say:** ____________

---

## After you finish

1. Send this filled script to the orchestrator session that owns the 146 ledger.
2. That session copies each result into [the ledger](146-parity-ledger.md): the live-check cells, the rehearsal lines, Part G's recorded checks (rows 67, 68, 70, 71) and the `day-trial:` line. Part U's results are not ledger rows: they go to the spec 074 U3b, U3c and U3d tracker entries.
3. Into `operator-said:` it copies only your words from the **Say:** lines, verbatim. Where a **Say:** line is empty, the row stays open.
4. Anything that failed stays open with your notes, and is run again on the next release.
