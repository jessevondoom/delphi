---
section: Added
---
- **Copilot Council seats can read through Delphi's tool bridge** (spec 132 C8): a Council or Panel seat on Copilot is launched with `--additional-mcp-config` and only Delphi's reading tools (`delphi-read_file`, `delphi-list_dir`, …); native shell, write, URL and memory tools are denied, a seat that lists or calls a native tool is tainted, and the receipt records the tools the stream listed. Tested against a fake CLI only: no live Copilot run was made, and the seat's output stays untrusted until a probe records a Met L1 row for the installed version.
