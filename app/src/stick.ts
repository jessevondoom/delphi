// Chat opens at its newest message and stays there as messages arrive, grow or the stream changes height (prototype v2 scrolls its
// stream to the end after every message). Someone who has scrolled up to read is left where they are. No motion: the place is set,
// never animated.
//
// The box also keeps its rows where they are when its own top edge moves (the restart banner above it opening or going), so nothing
// slides under the pointer (spec 138b AC-18).
import { useLayoutEffect, useRef, type RefObject } from 'react';

/** Within this many pixels of the end counts as being at the end. */
export const NEAR_END = 40;

type Box = { scrollTop: number; scrollHeight: number; clientHeight: number };

export const atEnd = (b: Box): boolean => b.scrollHeight - b.clientHeight - b.scrollTop <= NEAR_END;

/**
 * Keeps `box` at its end. `view`: what is shown (mission and filter); a change of it goes to the end. `mine`: the key of the operator's
 * latest message; a new one goes to the end, wherever they had scrolled to. `steady`, when given, is told how to ask whether `px` can go
 * from above the box with no row moving: yes at the end, and yes when that much is scrolled out of sight above.
 */
export function useStickToEnd(box: RefObject<HTMLElement | null>, view: string, mine: string, steady?: { current: ((px: number) => boolean) | null }): void {
  const follow = useRef(true);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    follow.current = true;
    let top = el.getBoundingClientRect?.().top ?? 0;
    const end = () => {
      const now = el.getBoundingClientRect?.().top ?? 0;
      if (follow.current) el.scrollTop = el.scrollHeight;
      else if (now !== top) el.scrollTop += now - top;
      top = now;
    };
    end();
    if (steady) steady.current = (px) => follow.current || el.scrollTop >= px;
    const moved = () => { follow.current = atEnd(el); };
    el.addEventListener('scroll', moved, { passive: true });
    const off = () => { el.removeEventListener('scroll', moved); if (steady) steady.current = null; };
    if (typeof ResizeObserver === 'undefined') return off;
    const sizes = new ResizeObserver(end);
    sizes.observe(el);
    if (el.firstElementChild) sizes.observe(el.firstElementChild);
    return () => { sizes.disconnect(); off(); };
  }, [box, view, mine, steady]);
}
