---
section: Added
---
- **Copilot Council seats can read through Delphi's tool bridge** (spec 132 C8): a Council or Panel seat on Copilot is launched with `--additional-mcp-config` and only Delphi's reading tools (`delphi-read_file`, `delphi-list_dir`, …); native shell, write, URL and memory tools are denied, a seat that lists or calls a native tool is tainted, and the receipt records the tools the stream listed. `delphi endpoints test --probe` now makes one extra Copilot call at L1 (a read through the bridge, a write and a shell command asked for) and records its C6 row; a Council seat's output stays untrusted until that row is Met for the installed version. Tested against a fake CLI only: no live Copilot run was made.
