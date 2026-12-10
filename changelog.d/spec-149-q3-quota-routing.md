---
section: Added
---
- **`[quota] routing`** (spec 149 Q3): `advise` lets a carrier's remaining headroom break ties when Delphi proposes seats; `avoid` also leaves out a seat whose usage window is nearly spent when another endpoint of the same family has room, and rests a carrier whose meter says its limit is reached until the window resets. Off by default. A meter only lowers a seat's preference: it never changes a family or tier, starts a seat, or overrides your caps.
