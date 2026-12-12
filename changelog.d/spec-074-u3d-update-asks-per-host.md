---
section: Added
---
- **`delphi update` offers to update a host's Delphi plugin** (spec 074 §12.4): at your own terminal, after naming a host whose Delphi plugin is older than the program (Claude Code, Copilot CLI or Codex), it asks `update the Delphi plugin in <host> now? [y/N]`. The default is no. A yes runs `delphi connect <host> --update`, which still shows its plan and asks for its typed phrase before anything runs. It never asks under `--check`, in a script, or when the app or an agent runs the update. The first update to this release from an older one does not ask yet; the last lines still name the command.
