---
section: Added
---
- **Save to the knowledge base, and cite into a turn, from the app** (spec 138b P4b). An agent's reply, once shown whole, has "Save to the knowledge base" beside "Pin to the notebook". A Markdown file dropped on the window is listed in Knowledge with its own Save button. Both are stored untrusted and not validated, under their source's author (the agent's role, or "a file dropped on the app"), with the key that chose them and their source's most-tainted level; never as the operator's. A reply that quotes any of your own words in the mission (a prompt, a typed reason, a note) is refused, as is one with private content: save it at a terminal with `delphi kb import`. The drop has limits:
  - A dropped file's path is taken only from a local client of your own user (the app's Unix socket, checked by user id) and is never shown to the window, which gets a single-use token.
  - The file is bound to its bytes: the bridge hashes it at the drop, and the daemon saves it only if what it reads, from a descriptor it opened one folder at a time without following a link, has that hash.
  - Only a plain `.md` file you own with one name, at most 2 MB, is read, at most 32 waiting at once.
  
  "Cite in prompt" on an open document puts its pointer beside the composer as a chip, sent as `@<pointer>` with your next turn, at most 8. Needs a key with `control` (the new `app.kb_save`). Not verified in a running app: a real drop from the Finder, a save, a cite sent with a turn.
