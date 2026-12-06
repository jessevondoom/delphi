// Rows that do not shift under the operator (spec 138b §2.5 H3 item 2, AC-18). A list the operator acts from (needs-you, the owed
// list, the Work view) never moves a row while the pointer is over it or within 1 s of a click there: a row keeps its place and its
// count, rows that came meanwhile wait behind "N new: show", and a row that went stays drawn, marked, until the list is let go. Pure,
// with the clock passed in, as `ClickGuard` is (`card.ts`); the views call it on each draw through `useSteadyRows`. Nothing here
// moves on its own: a hold ends and the list is drawn again as it is, with no animation, so reduce motion has nothing to still.
import { useEffect, useRef, useState } from 'react';

/** How long after a click in the list its rows stay where they are. */
export const HOLD_MS = 1000;

/** What a list draws: its rows in the order they keep, how many new ones wait, and the ids of rows that went while it was held. */
export type Steady<T> = { rows: T[]; waiting: number; gone: Set<string> };

/**
 * Hold a list's rows in place. `pointer` and `click` are told by the list's own events; `show` lets every waiting row in at once
 * ("N new: show"). While it holds, each row drawn keeps its place and is refreshed from the latest read; a row that went is kept
 * (in `gone`) and a row that came is counted, not drawn. When it does not hold, the list is the latest read.
 */
export class SteadyRows<T> {
  private shown: T[] | null = null;
  private over = false;
  private clicked = -Infinity;
  constructor(private readonly idOf: (row: T) => string, private readonly now: () => number) {}
  pointer(over: boolean): void { this.over = over; }
  click(): void { this.clicked = this.now(); }
  /** Let the waiting rows in: the next draw is the latest read, whatever holds the list. */
  show(): void { this.shown = null; this.clicked = -Infinity; }
  holding(): boolean { return this.over || this.now() - this.clicked < HOLD_MS; }
  /** How long until a hold made by a click ends (0 when none is running), so the view can draw again then. */
  wait(): number { return this.over ? 0 : Math.max(0, HOLD_MS - (this.now() - this.clicked)); }

  rows(latest: T[]): Steady<T> {
    if (!this.shown || !this.holding()) {
      this.shown = latest;
      return { rows: latest, waiting: 0, gone: new Set() };
    }
    const now = new Map(latest.map((r) => [this.idOf(r), r]));
    const kept = new Set(this.shown.map(this.idOf));
    const gone = new Set<string>();
    const rows = this.shown.map((r) => {
      const id = this.idOf(r);
      const fresh = now.get(id);
      if (!fresh) gone.add(id);
      return fresh ?? r;
    });
    this.shown = rows;
    return { rows, waiting: latest.filter((r) => !kept.has(this.idOf(r))).length, gone };
  }
}

/** "3 new: show", or nothing while none waits. */
export const waitingWords = (n: number): string => (n > 0 ? `${n} new: show` : '');

const clock = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

/**
 * [`SteadyRows`] in a view: the rows to draw, the props for the list's element (pointer in and out, a click anywhere in it), and
 * `show` for the "N new: show" button. When a click's hold runs out the view is drawn again, so the waiting rows come in on their
 * own once the operator is done; nothing is drawn again while the pointer stays over the list.
 */
export function useSteadyRows<T>(latest: T[], idOf: (row: T) => string): Steady<T> & { show: () => void; listProps: { onPointerEnter: () => void; onPointerLeave: () => void; onClickCapture: () => void } } {
  const steady = useRef<SteadyRows<T> | null>(null);
  steady.current ??= new SteadyRows(idOf, clock);
  const [, tick] = useState(0);
  const s = steady.current;
  const out = s.rows(latest);
  const wait = s.wait();
  useEffect(() => {
    if (wait <= 0) return;
    const t = setTimeout(() => tick((n) => n + 1), wait + 10);
    return () => clearTimeout(t);
  });
  return {
    ...out,
    show: () => { s.show(); tick((n) => n + 1); },
    listProps: {
      onPointerEnter: () => s.pointer(true),
      onPointerLeave: () => { s.pointer(false); tick((n) => n + 1); },
      onClickCapture: () => { s.click(); tick((n) => n + 1); },
    },
  };
}
