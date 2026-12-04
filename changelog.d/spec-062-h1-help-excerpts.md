---
section: Changed
---
- **A help request's pointers arrive as excerpts** (spec 062 §6.5, H1): `request_help` now reads each `context_pointers` file of a registered project itself and gives the answering agent its text: the lines a `#L40-L120` suffix names, else the first 200 lines with the file's length; at most 12,000 characters each and 40,000 in all, with a line saying what was cut. A pointer outside every project, through a symbolic link out, or into `.git` is listed as not read and never opened. Not verified with a live model.
