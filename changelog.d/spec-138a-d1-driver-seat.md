---
section: Added
---
- **The desktop app may hold the driver seat** (spec 138a D1): a key holding `control` may claim the workspace's driver seat in its `app.hello`, through the same admission as a console, as a holder named `app:<key name>`; a key without `control` that asks is refused `driver_not_allowed`. With the seat it may send a turn (`app.task_submit`, the console's checks, `by: app:<key name>` on `task.created`, fenced by the seat's generation) and give the seat back without disconnecting (`app.seat_release`). A console started while the app drives says so and how to take it over (`--take`). The app's composer and "Take over" button come in slice D2.
