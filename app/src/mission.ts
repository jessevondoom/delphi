// The mission the window shows (spec 138b §21.2 item 1): the one it drew, from the daemon's own state. The window holds it, names it in
// every read and act that concerns a mission (`inMission` in `bridge.ts`), and leaves out the events of any other. The daemon's open
// mission may change at any time, from another window or the console; what is on the screen does not follow it.
import type { Envelope } from './types.ts';

/**
 * Whether the window shows an event of `mission`. Before the first read of the state there is no mission to compare. The daemon writes
 * the app's own records (`app.*`: a request and where it stands) to the mission it started in, whatever mission the request named, so
 * those are kept from every mission; no screen draws them as a mission's work.
 */
export const showsEvent = (e: Pick<Envelope, 'type' | 'mission_id'>, mission: string | null): boolean => !mission || e.mission_id === mission || e.type.startsWith('app.');

/** What the window holds after it read `mission`'s log again: that log, with the app's own records it already held from another. */
export const heldEvents = (old: readonly Envelope[], read: readonly Envelope[], mission: string | null): Envelope[] =>
  [...old.filter((e) => mission && e.mission_id !== mission && e.type.startsWith('app.')), ...read.filter((e) => showsEvent(e, mission))];

/** Whether the daemon refused a read because it holds no mission of the name the window gave. */
export const missionGone = (e: unknown): boolean => /: no mission has that id$/.test(e instanceof Error ? e.message : String(e));
