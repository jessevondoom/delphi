---
section: Changed
---
- **The app's sidebar, title bar and Chat follow prototype v2** (spec 138b-A8 §19.3 and §19.4, slice V7): the sidebar reads Chat, Decisions, Councils; Library, Work Output; History, Agents & Skills; Settings ("Research" is now "Library"). The workspace switcher shows a status dot per workspace and attaches with ⌘1-⌘9 (Ctrl elsewhere); the connection is a dot and one word, and a click opens a popover with the pairing id, grants, daemon version and workspace. In Chat a long reply is clamped with "Show more (N characters)", Pin, Save and Copy move to a ⋯ menu (Pin and Save only for a whole finished output), and links and pictures in an agent's reply are shown but no longer followed. Checked with tests and headless Chrome only, not in the live app.
