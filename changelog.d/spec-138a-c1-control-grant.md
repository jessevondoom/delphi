---
section: Added
---
- **The desktop app's `control` grant, stop side** (spec 138a C1): a key given `control` with `delphi app grant <name> control` may cancel one running task or all of them (`app.task_cancel`; each `task.cancelled` says `by: app:<key name>`) and stop the daemon as `delphi daemon stop` does (`app.daemon_stop`), each recorded in `app.request`. `delphi app log --stats [--days N]` prints, per day, cards raised by tier, answers by channel, cards denied on timeout, time to answer and the app's refused answers, counts only. The app has no Stop buttons yet (slices L1 and W1).
