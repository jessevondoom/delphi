// The nonce and the 500 ms guard for one drawn item (spec 138b §2.5 H2, §2.1 rule 8), as the decision card keeps them, for P3's acts:
// a handoff resumed, a new session, a mission reopened. The bridge issues the nonce only for what the daemon names with that hash now,
// and spends it on the act before the act's fields are checked. A click counts only with the nonce in hand, once the item's layout has
// stood still for 500 ms; a resize, focus or a change in what is drawn starts the wait again and re-arms the nonce. Neither proves a
// human clicked (§1.1): it makes an act need a drawn item and a wait.
import { useEffect, useRef, useState } from 'react';
import type { Bridge } from './bridge.ts';
import { ClickGuard, GUARD_MS, NonceQueue, type NonceItem } from './card.ts';

const now = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

export type Armed = {
  /** A click counts now. */
  armed: boolean;
  /** The bridge would not issue the item's nonce: the daemon no longer holds it as drawn, or could not be read. */
  stale: boolean;
  /** Take the nonce for one act: `null` when the click must not count. The nonce is gone from the view after this. */
  take(): string | null;
};

/** `item`: the drawn item, `null` while there is none; `actable`: whether an act is offered at all; `layout`: what is drawn, so a change
 * starts the wait again. */
export function useArmed(bridge: Bridge | null, item: NonceItem | null, actable: boolean, layout: string): Armed {
  const [, tick] = useState(0);
  const [nonce, setNonce] = useState<string | null>(null);
  const [stale, setStale] = useState(false);
  const [shift, setShift] = useState(0);
  const guard = useRef<ClickGuard | null>(null);
  guard.current ??= new ClickGuard(now);
  guard.current.relayout(layout);
  const issued = useRef<string | null>(null);
  const queue = useRef<NonceQueue | null>(null);
  queue.current ??= new NonceQueue();
  const id = item && 'id' in item ? item.id : '';
  useEffect(() => {
    const q = queue.current;
    if (!actable || !bridge || !item || !q) { setNonce(null); setStale(false); return; }
    setNonce(null);
    setStale(false);
    const ask = () => (issued.current !== id ? bridge.nonce(item) : bridge.guardRearm(item).catch(() => bridge.nonce(item)));
    q.ask(ask, (n) => {
      if (n) { issued.current = id; guard.current?.moved(); }
      setNonce(n);
      setStale(!n);
    });
    return () => q.cancel();
  }, [layout, actable, shift, id]);
  const armed = !!guard.current.accepts() && !!nonce;
  useEffect(() => {
    if (armed) return;
    const t = setTimeout(() => tick((n) => n + 1), Math.max(GUARD_MS, guard.current?.wait() ?? GUARD_MS));
    return () => clearTimeout(t);
  }, [layout, armed, nonce, shift]);
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const moved = () => { guard.current?.moved(); setShift((n) => n + 1); };
    window.addEventListener('resize', moved);
    window.addEventListener('focus', moved);
    document.addEventListener('visibilitychange', moved);
    return () => { window.removeEventListener('resize', moved); window.removeEventListener('focus', moved); document.removeEventListener('visibilitychange', moved); };
  }, []);
  return {
    armed,
    stale,
    take: () => {
      if (!guard.current?.accepts() || !nonce) return null;
      const n = nonce;
      setNonce(null);
      return n;
    },
  };
}
