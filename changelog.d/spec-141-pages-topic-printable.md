---
section: Security
---
- **`delphi pages topic` meets the page-export check** (spec 141 §2.4): printed to a file or a pipe, plain, `--json` or `--version`, a topic's page now goes through the same label check as `pages show`, `search` and `expand`. A page carrying a private source's text is refused and nothing is written; an internal page asks at the terminal. Before, it was written out unlabelled with exit 0.
