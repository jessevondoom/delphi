---
section: Fixed
---
- **A replaced embedding model is used without a restart** (spec 027 §12, slice A1 fix): the local embedding and reranker models are now cached by the model file's identity, not once per process, so a daemon that had loaded a model before it was replaced no longer keeps serving the old one, and a model installed after start is used at once. Failed loads are never cached; at most 4 models are held. Checked by unit tests only, not against a live daemon.
