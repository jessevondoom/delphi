---
section: Fixed
---
- **The app's Chat stays at its newest message, and a lost daemon answer reconnects** (spec 138b): Chat opens at its newest message and follows new ones unless you scrolled up. The restart banner takes no space when nothing waits and shows all its text when something does, without moving Chat's rows. When a daemon answer is lost the app says "connecting again" and reattaches, and never resends the lost call. Stop says what it is doing at once and sends once, and a reply's menu wraps long text. Not checked: the installed app on a live daemon.
