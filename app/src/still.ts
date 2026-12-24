// One answer to "may anything move" for the whole window (spec 138a AC-9). The window works it out (`App.tsx`: the bridge's word, the
// workspace's `/reduce-motion`, the system's setting) and hands it down with `StillProvider`; whatever keeps a clock asks `useStill`, so
// a change of any source reaches it at once. Drawn outside the window, a part follows the system's setting alone, live.
import { createContext, useContext, useSyncExternalStore } from 'react';
import { stillMotion, watchMotion } from './card.ts';

const Still = createContext<boolean | null>(null);
export const StillProvider = Still.Provider;

const media = () => (typeof window !== 'undefined' && window.matchMedia ? (q: string) => window.matchMedia(q) : undefined);
const listen = (changed: () => void): (() => void) => watchMotion(media(), changed);
const system = (): boolean => stillMotion(false, media());
const noListen = () => () => {};

export function useStill(): boolean {
  const given = useContext(Still);
  const own = useSyncExternalStore(given === null ? listen : noListen, system, system);
  return given ?? own;
}
