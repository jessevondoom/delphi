---
section: Added
---
- **`delphi mcp --check` reports the project** (spec 062 §3.3.3): a `project:` block with the source that wins, its admission, the shadowed sources with their codes, what the host passes and whether the hooks and the server would resolve different projects, in fixed labels and codes with no name or path. The exit code is unchanged. The configuration writers can now start the server through a fail-open `/bin/sh -c` wrapper that passes the host's project folder, but no host is enabled until its probe is recorded, so no configuration changes yet.
