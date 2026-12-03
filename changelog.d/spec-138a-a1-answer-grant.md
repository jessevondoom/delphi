---
section: Added
---
- **The desktop app's `answer` grant** (spec 138a A1): a paired key given `answer` with `delphi app grant <name> answer` may answer an approval card on the app socket (`app.approval_resolve`), Red, merge, tainted and withheld cards included, through the same bound check as the console's answer, with `by: app:<key name>`. Every answer writes an `app.request` record (no typed text) that `delphi app log` prints; a revoke or a removed grant applies at the next call. The `control` grant exists and holds no method yet. Pairing still gives `read` and `request` only, until spec 137 S3's carrier sandbox is on. A bundle export never carries an `app/key.json`. The app's card view is slice A2; no live card was answered from the app.
