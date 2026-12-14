// Ratification in Settings (spec 138b §19.9 to §19.11, erratum §19.16; slice R2): a setting edited in place, the daemon's diff and "What
// changes if you apply this", Red shown whole with the same single Apply, a secret with no Apply, and the terminal command where this
// key may not ratify. The daemon computes everything here (`app.ratify_preview`); the window draws it as text and sends back only the
// preview's id and hash with the drawn preview's nonce (`app.ratify_apply`, H2). The grant, the preview, the hash, the nonce and the
// 500 ms guard are confirmations against a mistaken click, never a boundary (§19.10 item 2).
import { daemonLacks, grantCommand } from './card.ts';
import type { Conn } from './types.ts';

export type RatifyPreview = {
  id: string;
  hash: string;
  target: string;
  red: boolean;
  /** `false` for a secret (masked) or a change the daemon could not load: no Apply. */
  apply: boolean;
  /** The whole diff, as the daemon wrote it (Red is never shortened, §19.9 item 3). */
  diff: string;
  lines: string[];
};

/** The settings Settings offers to edit in place: keys of config.toml's ratified blocks (R1 previews only those). */
export const RATIFY_ROWS: { target: string; label: string }[] = [
  { target: 'routing.max_cost_class', label: 'The most a model may cost, as a multiple ([routing] max_cost_class)' },
  { target: 'seats.spread', label: 'How many model families a Council seats ([seats] spread)' },
];

const ID = /^rp_[0-9a-f]{24}$/;
const HASH = /^[0-9a-f]{64}$/;
const SETTING = /^[A-Za-z0-9_-]+(\.[A-Za-z0-9_-]+){0,7}$/;

/** A setting's name that holds a secret, whatever its value (the daemon's and the bridge's `secret_key`): it is set at a terminal. */
export function secretTarget(target: string): boolean {
  return target.split('.').some((s) => {
    const k = s.toLowerCase();
    return ['api_key', 'token', 'secret', 'password'].includes(k) || ['_key', '_token', '_secret', '_password'].some((e) => k.endsWith(e));
  });
}

/** Whether `target` is a setting the window may ask a preview for: a dotted key of its form, no secret, never a `specs/` path. */
export function editable(target: string): boolean {
  return target.length <= 128 && SETTING.test(target) && !secretTarget(target);
}

/** `app.ratify_preview`'s reply as Settings draws it, or `null` when it is not of the daemon's shape. Nothing is guessed: a reply whose
 * Red flag cannot be read is not drawn at all, never drawn as not Red. */
export function previewOf(reply: unknown): RatifyPreview | null {
  if (!reply || typeof reply !== 'object') return null;
  const r = reply as Record<string, unknown>;
  if (typeof r.preview_id !== 'string' || !ID.test(r.preview_id) || typeof r.hash !== 'string' || !HASH.test(r.hash)) return null;
  if (typeof r.red !== 'boolean' || typeof r.apply !== 'boolean' || typeof r.diff !== 'string' || typeof r.target !== 'string') return null;
  if (!Array.isArray(r.what_changes) || !r.what_changes.every((l) => typeof l === 'string')) return null;
  return { id: r.preview_id, hash: r.hash, target: r.target, red: r.red, apply: r.apply, diff: r.diff, lines: r.what_changes as string[] };
}

/** The diff's lines, each with its sign: `-` removed, `+` added, ` ` unchanged or an elision the daemon wrote. All of them, in order. */
export function diffLines(diff: string): { sign: '-' | '+' | ' '; text: string }[] {
  return diff.split('\n').filter((l, i, a) => !(l === '' && i === a.length - 1)).map((l) => ({ sign: l.startsWith('- ') ? '-' : l.startsWith('+ ') ? '+' : ' ', text: l }));
}

/** Why this window cannot ratify here, or `''` when it can: no paired key, a key without `ratify`, or a daemon that predates R1. */
export function ratifyCannot(kind: string | null, conn: Conn): string {
  if (kind !== 'app') return 'Settings are changed at a terminal here: edit config.toml, then `/ratify` in `delphi chat`.';
  if (!conn.connected) return 'Shown when a daemon is connected.';
  if (!conn.paired) return 'This window has no paired key: `delphi app` in a terminal pairs it.';
  if (!(conn.grants ?? []).includes('ratify')) return `This app's key does not hold \`ratify\`, so it cannot change settings. ${grantCommand(conn.paired, 'ratify')}`;
  if (daemonLacks(conn, 'ratify.preview', 'ratify')) return 'This daemon must be updated to change settings from the app: `delphi update`, then restart it.';
  return '';
}

/** The terminal command that gives `ratify` to this key, as one copyable line. */
export function grantLine(conn: Conn): string {
  return conn.paired && /^app-[0-9a-f]{6}$/.test(conn.paired) ? `delphi app grant '${conn.paired}' ratify` : 'delphi app grant <name> ratify';
}

/** A refusal, by the daemon's reason (the bridge puts it first, `ratify::said`): what to say, and whether to preview again. */
export function refusalOf(e: unknown): { reason: string; words: string; again: boolean } {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  const reason = /^(ratify_[a-z_]+):/.exec(raw)?.[1] ?? '';
  const words: Record<string, string> = {
    ratify_stale: 'The setting, config.toml or ratified.lock changed since this preview. Here is the new one.',
    ratify_expired: 'The preview is more than ten minutes old. Here is a new one.',
    ratify_unknown: 'The preview was already used. Here is a new one.',
    ratify_hash: 'The daemon did not recognise this preview. Here is a new one.',
    ratify_secret: 'A secret is set at a terminal, never through the app.',
    ratify_invalid: 'config.toml would not load with this change, so it was not applied.',
    ratify_pending: 'Another change is waiting for /ratify at a terminal: answer it there first.',
    ratify_denied: 'One of your deny hooks refused this change.',
    ratify_refused: 'specs/ files are not edited in the app; they follow the spec flow.',
    ratify_unsupported: 'The app cannot change this setting; change it at a terminal.',
    ratify_not_local: 'Settings are changed only from this machine, as your own user.',
  };
  const again = ['ratify_stale', 'ratify_expired', 'ratify_unknown', 'ratify_hash'].includes(reason);
  return { reason, words: words[reason] ?? `Not applied: ${raw.slice(0, 200)}`, again };
}
