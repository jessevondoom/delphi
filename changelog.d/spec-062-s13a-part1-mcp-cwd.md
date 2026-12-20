---
section: Added
---
- **`delphi mcp --cwd <dir>` and `DELPHI_PROJECT_DIR` choose the project a host session serves** (spec 062 §3.3.1, S13a part 1): the flag wins over the variable, and either wins over the folder the host started Delphi in. The folder must be absolute, exist and lie in a registered project (a private one included); otherwise the session gets the home layer and a stderr note naming the source and a reason code, never a project or path, and it does not fall back to the launch folder. A held launch folder refuses every candidate. Tested with unit tests only.
