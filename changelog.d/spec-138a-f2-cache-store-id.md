---
section: Fixed
---
- **The app wipes its offline cache when the daemon's forget store changes** (spec 138a, erratum 138a-E2, fix F2): each forget-epoch counter now carries a random store id, which `observe.state` serves as `forget_epoch_store`, and the app clears a workspace's cache when that id differs or cannot be read, as it already did for the epoch. A cache kept by an earlier app is wiped once. The offline age limit is not built. Not run against a live app and daemon.
