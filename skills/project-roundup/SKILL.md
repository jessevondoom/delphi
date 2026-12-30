---
name: project-roundup
description: "Round up where a project stands: progress, what was decided, what is stuck and what is needed, each with its source. Use to catch up after time away, bring someone up to speed, or write a recap or status update for a board."
authorized_agents:
  - administrator
  - writer
  - orchestrator
required_permissions:
  - read:all
---
# Project Round-up

A short, honest account of where a project stands, for someone who has not followed it.

## When to use
- Someone returns to a project and asks where things are.
- A weekly, monthly or closing status is due.
- Work is spread over notes, messages and files, and nobody has the whole picture.
- In everyday words: catch me up, bring me up to speed, where are we, status update, progress report, what happened since, recap, summary of the project, summarise progress.
- Not for one meeting's notes (`transcript-action-extraction`) or lessons after the end (`retrospective-facilitation`).

## Steps
1. **Set the reader and the period.** Who reads it, what they must decide or do, and since when. If not said, use the time since the last round-up and say so.
2. **Collect.** Read the project's plan, recorded decisions, findings, and the files changed in the period. Look at mail or chat only where the operator has connected them.
3. **Sort each item into one place:** done, decided, in progress, stuck, or still open. "Done" needs something you can point at. Someone saying it is nearly done is in progress.
4. **Compare with the last plan.** Say what was planned and did not happen. This is what readers most often find missing.
5. **Write the top first:** two or three sentences with the state, the biggest change and what is needed from the reader.
6. **Put a source beside each item:** a file, a decision, a message and its date.
7. **Cut** what does not help this reader. For readers outside the project, leave out internal notes, decision ids and private remarks.

## Output format
```markdown
**In short:** <state, biggest change, what is needed>

**Needed from you**
- <decision or action>, by <date, or "no date given">

**Done** / **Decided** / **In progress** / **Stuck** / **Open questions**
- <item> (<source>)

**Planned but not done**
- <item>: <reason, or "reason not recorded">
```
Leave out an empty heading, except **Stuck**: write "nothing known to be stuck".

## Example
A town's oral history project, round-up for its funder:
- **In short:** eleven of twenty interviews are recorded. Transcription is behind because the volunteer left. We need your answer on paying a transcriber.
- **Done:** eleven interviews (recordings folder, 14 March).
- **Planned but not done:** the February listening evening; the hall was closed.

## When facts are missing
- Two sources disagree: show both with their dates, and say which is newer.
- Nothing shows whether an item is done: list it under open questions.
- A reason, a number or an owner nobody recorded is written as not recorded. Never fill it in.
- Say which places you could not look in.

## Done when
A reader who missed the period can say what changed and what is needed from them; every item has a source; and what slipped is on the page.

## Pitfalls
- A list of activity in place of a state.
- Softening bad news, or leaving it for the last line.
- Repeating the last round-up with new dates.
