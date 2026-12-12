---
section: Added
---
- **Teach Lesson from an agent's page in the app** (spec 151 S9, #1135): the button opens a box where you write a lesson and tick the agent and up to two sibling roles it should apply to; Send passes it to the orchestrator as a task, which checks it against the Rule of 25 and the roles' current lessons and may only propose it. The full prompt is shown before you send. Send needs this app to hold the driver seat (it never claims the seat itself). Nothing is learned from the app alone: a lesson is still finished at a terminal (`delphi teach`). Not verified: run in tests only, not in the built app against a live daemon.
