// "What this app may do" (spec 151 §14.7 item 1, §16.1): the one list Settings shows of what the app's key may do, in plain words. It is
// drawn from the grants the bridge already hands the window with the connection; it asks the daemon for nothing and changes nothing.
import type { Conn } from './types.ts';

/** §14.7's table, in its order: the words, then the grant. `test/permissions_151_s13a.test.tsx` holds it equal to the spec's table and to
 * the code's own list (`GRANTS` in crates/delphi-core/src/app_keys.rs). */
export const PERMISSIONS = [
  ['See your work', 'read'],
  ['Ask for research and correct pages', 'request'],
  ['Answer cards', 'answer'],
  ['Send, pause and stop work', 'control'],
  ['Read private records', 'private'],
  ['Decide what agents learned and researched', 'review'],
  ['Ratify rule and access changes', 'ratify'],
  ['Install updates', 'update'],
  ['Run upkeep jobs', 'jobs'],
] as const;

/** `on` is `null` where neither on nor off can be said: with no connection, and in a window that holds no key. */
export type Permission = { words: string; on: boolean | null };

export function permissionsOf(conn: Conn): { state: 'paired' | 'read-only' | 'not connected'; lines: Permission[] } {
  const state = !conn.connected ? 'not connected' : conn.paired ? 'paired' : 'read-only';
  const held = conn.grants ?? [];
  return { state, lines: PERMISSIONS.map(([words, grant]) => ({ words, on: state === 'paired' ? held.includes(grant) : null })) };
}
