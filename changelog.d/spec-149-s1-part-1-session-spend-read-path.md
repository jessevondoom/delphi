---
section: Added
---
- **The engine can now read what one Copilot session has spent** (spec 149 §10, slice S1 part 1): a read-only reader of Copilot's own session store that sums the session's user-initiated usage rows per worker and model, says plainly when a figure is missing rather than showing zero, and refuses a store that is a symlink, owned by someone else or group-writable. It never writes or creates a file in Copilot's folder. Nothing calls it yet; the command, the tool and the doctor line follow in parts 2 and 3.
