---
section: Security
---
- **Scripted HTML, SVG and PDF files are classed as software** (spec 070 AC-8, §2.1 item 3): an event handler written straight after `/`, a quote, a tab or a newline (`<svg/onclick=…>`) was missed, so the file passed as an artifact that needs no spec; it is now caught, in any case. A PDF whose bytes hold `/JavaScript`, `/JS`, `/Launch`, `/OpenAction` or `/AA` is software too. Names written with `#xx` escapes or inside compressed object streams are still not caught, and body text such as ` one= two` in HTML can be classed as software by mistake.
