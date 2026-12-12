---
section: Added
---
- **`@` autocomplete in the app's composer** (spec 151 S8, #1133): typing `@` at the start of a message lists the interactive roles by their theme name and role ID; type to filter, use the arrow keys, and pick with Enter, Tab or a click. A pick sets the To field and removes the `@word`, keeping the rest of your text. An `@` later in the message stays plain text. Not verified: run in tests only, not in the built app against a live daemon.
