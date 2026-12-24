// Provisional decisions and held research from the window (spec 138b §2.3 C3; rows 22 and 28; AC-13).
//
// A provisional decision of an optimistic build is kept (`ratified`) or reverted (`rejected`) by its id, bound to its payload hash with
// the item's nonce, with a note the operator types. Held research is read through `app.pending_list` (`private`) by the word `held`: each
// entry by its id (`he-` and 24 hex digits, never a path), its source, its taint, a summary and the daemon's hash, drawn inert. Ratify
// sends the id and the hash drawn with the entry's nonce and makes the entry noted, not validated; Discard sends the id; "Run the
// validator's pass" names nothing but the project.
import type { Conn } from './types.ts';
import type { NonceItem } from './card.ts';
import { holdsPrivate } from './owed.ts';
import { daemonLacks, grantCommand } from './card.ts';

const HASH = /^[0-9a-f]{64}$/;
const DECISION = /^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/;
const ENTRY = /^he-[0-9a-f]{24}$/;
/** The longest note on a review (the daemon keeps 500 characters). */
export const NOTE_MAX = 500;

export type HeldEntry = { id: string; host: string; url: string; cls: string; retrieved: string; taint: string; summary: string; hash: string };

const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});

/** The daemon's list of held research, as this window draws it: an entry whose id or hash is not of the daemon's form is left out. */
export function heldOf(v: unknown): HeldEntry[] {
  const items = rec(v).items;
  if (!Array.isArray(items)) return [];
  return items.flatMap((x): HeldEntry[] => {
    const o = rec(x);
    const id = str(o.entry_id), hash = str(o.content_blake3);
    if (!ENTRY.test(id) || !HASH.test(hash)) return [];
    const s = rec(o.source);
    return [{ id, hash, host: str(s.host), url: str(s.url), cls: str(s.class), retrieved: str(s.retrieved), taint: str(o.taint), summary: str(o.summary) }];
  });
}

/** A change an agent staged for `/ratify` (spec 138b §19.9 item 6), as `app.pending_list` lists it under `staged`: its own id (`sp-` and
 * 24 hex digits, never a path), the governed file it changes, the daemon's summary and whole diff, whether it is Red, whether it holds a
 * secret, whether the daemon would ratify it here, and the daemon's hash of all of it. Every string is the daemon's or an agent's: drawn
 * inert. */
export type StagedEntry = { id: string; kind: string; proposal: string; target: string; summary: string; diff: string; red: boolean; secret: boolean; apply: boolean; hash: string };

const STAGED = /^sp-[0-9a-f]{24}$/;

/** The daemon's staged changes, as this window draws them: one whose id or hash is not of the daemon's form, or whose diff is not text,
 * is left out. A daemon that predates them sends no `staged`: none. */
export function stagedOf(v: unknown): StagedEntry[] {
  const items = rec(v).staged;
  if (!Array.isArray(items)) return [];
  return items.flatMap((x): StagedEntry[] => {
    const o = rec(x);
    const id = str(o.entry_id), hash = str(o.content_blake3);
    if (!STAGED.test(id) || !HASH.test(hash) || typeof o.diff !== 'string') return [];
    return [{ id, hash, kind: str(o.kind), proposal: str(o.proposal), target: str(o.target), summary: str(o.summary), diff: o.diff, red: o.red !== false, secret: o.secret === true, apply: o.apply === true && o.secret !== true }];
  });
}

/** A staged change's nonce item: the bridge vouches for it from `app.pending_list`'s `staged` rows (the `held:` read). */
export const stagedItem = (e: StagedEntry): NonceItem => ({ id: `held:${e.id}`, hash: e.hash });
export const stagedRatifyArg = (e: StagedEntry, nonce: string): C3Act | null => (STAGED.test(e.id) && HASH.test(e.hash) && e.apply && nonce ? { act: 'pending_ratify', entry_id: e.id, content_blake3: e.hash, nonce } : null);
export const stagedRejectArg = (e: StagedEntry): C3Act | null => (STAGED.test(e.id) ? { act: 'pending_discard', entry_id: e.id } : null);

/** The provisional decision's id without the owed list's `provisional:` prefix; `null` for one not of the daemon's form. */
export const decisionIdOf = (owedId: string): string | null => {
  const id = owedId.startsWith('provisional:') ? owedId.slice('provisional:'.length) : '';
  return DECISION.test(id) ? id : null;
};
export const provisionalItem = (id: string, hash: string): NonceItem => ({ id: `provisional:${id}`, hash });
export const heldItem = (e: HeldEntry): NonceItem => ({ id: `held:${e.id}`, hash: e.hash });

export type C3Act =
  | { act: 'decisions_review'; /** The mission the decision was drawn in (§21.2 item 1); `inMission` in `bridge.ts` adds it. */ mission_id?: string; decision_id: string; payload_blake3: string; resolution: 'ratified' | 'rejected'; note?: string; nonce: string }
  | { act: 'pending_ratify'; entry_id: string; content_blake3: string; nonce: string }
  | { act: 'pending_discard'; entry_id: string }
  | { act: 'pending_pass' };

/** Keep (`ratified`) or Revert (`rejected`) a provisional decision, with the note typed (none when empty). */
export function reviewArg(id: string, hash: string, resolution: 'ratified' | 'rejected', note: string, nonce: string): C3Act | null {
  if (!DECISION.test(id) || !HASH.test(hash) || !nonce || Array.from(note).length > NOTE_MAX) return null;
  const n = note.trim();
  return { act: 'decisions_review', decision_id: id, payload_blake3: hash, resolution, ...(n ? { note: n } : {}), nonce };
}
export const ratifyArg = (e: HeldEntry, nonce: string): C3Act | null => (ENTRY.test(e.id) && HASH.test(e.hash) && nonce ? { act: 'pending_ratify', entry_id: e.id, content_blake3: e.hash, nonce } : null);
export const discardArg = (e: HeldEntry): C3Act | null => (ENTRY.test(e.id) ? { act: 'pending_discard', entry_id: e.id } : null);
export const PASS: C3Act = { act: 'pending_pass' };

/** What stands between the window and the held research: `''` when nothing does. */
export function heldWords(conn: Conn, kind: 'fixture' | 'app' | null): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to read held research from.';
  if (!conn.connected) return 'Not connected to the daemon.';
  if (!conn.paired) return 'This window only reads what any paired key may: it has no paired key. `delphi app` in a terminal pairs it.';
  if (daemonLacks(conn, 'pending.list', 'private')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  if (!holdsPrivate(conn)) return `Held research carries the topic you typed: this app reads it only with the \`private\` grant, which this key does not hold. ${grantCommand(conn.paired, 'private')}`;
  return '';
}
