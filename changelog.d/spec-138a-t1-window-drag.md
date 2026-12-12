---
section: Changed
---
- **The app's title bar moves the window on macOS** (spec 138a T1, #1128): the app now draws its own title bar over the window (no separate system bar) and you drag the window by it; its buttons and the workspace switcher's menu still click and do not move the window, and a double click does nothing. A card's answer buttons wait again after the window moves, as they already did after a resize. Linux and Windows keep their system title bar. Not verified: the drag has not been checked by hand in a built `Delphi.app`.
