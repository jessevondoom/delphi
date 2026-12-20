---
section: Changed
---
- **A seat that could not write keeps its answer** (spec 089-A1, as erratum E1 narrows it): a span offered no tool at all, or an agy forge reader whose gate allowed only read-list calls, now keeps its answer as `no_writes` instead of losing it to the own-writes guard. Every other seat, any allowed call off the read list, any counted write and incomplete evidence (no gate, or a missing watchdog acknowledgement) still discard it. New `forge.watchdog` events record the watchdog's `armed` and `final` acknowledgements. Not verified against live agy.
