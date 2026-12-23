---
section: Added
---
- **A bundle's pointer sources show up in a host's search as locators** (spec 027 §12): when `search_kb` or `kb_retrieve` matches a pointer source's title, summary or keywords, the answer lists it in its own `locators` group with its title, URL, licence, rights holder, the connector or host it needs, and "not read by Delphi". It carries no text, Delphi fetches nothing for it and writes no instruction to fetch it, and it is fenced as bundle data with the bundle's provenance. Whether to open the URL is up to your task and your host's own permissions. A locator is shown only while its bundle is active at the version it came with, and never in `use: "verify"`; it is the same whether or not the connector it names is configured.
