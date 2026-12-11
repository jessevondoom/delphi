// The window's own title bar (spec 138a-A1, spec 151 §2.1 item 1). On macOS the system's bar is hidden under it (`titleBarStyle:
// "Overlay"`), the bar is the window's one drag region (the framework's drag script, under `core:window:allow-start-dragging`), and the
// system's traffic lights sit over its left end. Nothing here calls a command.

/** Whether the page runs on macOS, from the user agent: the traffic lights need room there (§12.2 item 5). No command is asked. */
export const isMac = (ua: string): boolean => /\bMacintosh\b|\bMac OS X\b/.test(ua) && !/\b(iPhone|iPad|iPod)\b/.test(ua);

/**
 * A double click on the title bar does nothing (§12.2 item 3, OD-1): the framework's drag script, listening on the whole document,
 * would send `internal_toggle_maximize` for it (at `mousedown` on Linux and Windows, at `mouseup` on macOS), a command the window is
 * not granted. The bar stops `mousedown` and `mouseup` with `detail >= 2` before they reach the document.
 */
export function stopDoubleClick(e: { detail: number; stopPropagation(): void }): void {
  if (e.detail >= 2) e.stopPropagation();
}

/**
 * Where the workspace switcher's menu sits (fixed, outside the title bar): 8px under `button`, its right edge at the button's. Without
 * a button drawn yet, under the bar at the window's right padding.
 */
export function anchorUnder(button: Element | null, width: number): { top: number; right: number } {
  const r = button?.getBoundingClientRect();
  return r ? { top: Math.round(r.bottom + 8), right: Math.max(0, Math.round(width - r.right)) } : { top: 50, right: 16 };
}
