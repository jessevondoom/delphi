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

/** config.toml's ratified blocks and single keys: the only settings the daemon previews (`ACCESS_KEYS` and `PINNED_KEYS` in
 * `crates/delphi-core/src/lock.rs`). `test/settings_151_s12e.test.tsx` compares both lists with that file; `src-tauri/src/ratify.rs`
 * holds them too. */
export const RATIFIED_BLOCKS = ['endpoints', 'access', 'auth', 'harness', 'connectors', 'exec', 'relay', 'hooks', 'update', 'search', 'library', 'grades', 'daemon', 'bridge'];
export const RATIFIED_KEYS = ['seats.spread', 'routing.max_cost_class', 'forge.ask_family_tools'];
/** A connector's name as the config reader takes one. */
const CONNECTOR = /^[a-z0-9][a-z0-9-]{0,31}$/;

/** Whether `target` names a ratified setting. The name goes into the daemon's event log, so a key pasted there must not be sent. A key
 * pasted as a later part of a name, such as an engine's, still passes: no list says what those are. */
function ratifiedName(target: string): boolean {
  const [block, name, ...rest] = target.split('.');
  if (RATIFIED_KEYS.includes(target)) return true;
  return name !== undefined && RATIFIED_BLOCKS.includes(block!) && (block !== 'connectors' || (rest.length > 0 && CONNECTOR.test(name)));
}

/** Whether `target` is a setting the window may ask a preview for: a dotted key of a ratified block, no secret, never a `specs/` path. */
export function editable(target: string): boolean {
  return target.length <= 128 && SETTING.test(target) && ratifiedName(target) && !secretTarget(target);
}

/** Whether `target` names a credential: `credential`, a name that ends in `_credential`, or anything below one, in any letter case. */
export function credentialTarget(target: string): boolean {
  return target.split('.').some((s) => /^(.*_)?credential$/i.test(s));
}

/** A credential as it is sent (spec 151 §17.2 item 4): one string in quotes, the whole of it a reference. */
const CREDENTIAL = /^(["'])(?:keychain:[A-Za-z0-9._-]+|env:[A-Z0-9_]+)\1$/;
const REFERENCE = /^(?:keychain:[A-Za-z0-9._-]+|env:[A-Z0-9_]+)$/;
/** Lists inside lists deeper than this are no setting's value. */
const DEEPEST = 16;

/** Why what was typed is not sent: `secret`, `name` and `credential` by the setting's name, `table` and `unreadable` by the value alone. */
export type Refused = 'secret' | 'name' | 'credential' | 'table' | 'unreadable';

/** What is said for each. None repeats the value: it may be a key. */
export const REFUSED_WORDS: Record<Refused, string> = {
  secret: 'A secret is set at a terminal, never through the app. Nothing was sent.',
  name: 'Nothing was sent, and both fields were cleared: that is not the name of a setting this app can change. A name starts with its block, such as search.providers.',
  credential: 'Nothing was sent, and the field was cleared: this takes keychain: and the name of a key, or env: and the name of a variable in capitals, and nothing else. It never takes the key itself. Any other kind of reference is set at a terminal.',
  table: 'Nothing was sent, and the field was cleared: this takes one plain value. A value in braces is edited in config.toml at a terminal.',
  unreadable: 'Nothing was sent, and the field was cleared: it could not be read as one value. Put words in quotes, such as "all".',
};

/** The value to send for what was typed: a credential's reference may be typed without its quotes. Everything else goes as it is. */
export function proposedOf(target: string, typed: string): string {
  const v = typed.trim();
  return credentialTarget(target) && REFERENCE.test(v) ? `"${v}"` : v;
}

/** Why `proposed` may not be sent for `target`, or `null` when it may. The native side holds the same rule (`refused` in
 * `src-tauri/src/ratify.rs`); `test/ratify-values.json` is the list both are tested with. */
export function valueRefused(target: string, proposed: string): Refused | null {
  if (secretTarget(target)) return 'secret';
  if (!editable(target)) return 'name';
  const v = proposed.trim();
  if (credentialTarget(target)) return CREDENTIAL.test(v) ? null : 'credential';
  return plainValue(v);
}

/** A bare word TOML reads: true, false, a number, or a date. */
function bare(w: string): boolean {
  if (/^(true|false|[+-]?(inf|nan))$/.test(w)) return true;
  if (/^0(x[0-9A-Fa-f_]+|o[0-7_]+|b[01_]+)$/.test(w)) return true;
  if (/^(\d{4}-|\d{2}:)[\dTZtz:.+-]*$/.test(w)) return true;
  return /^[+-]?\d[\d_]*(\.\d[\d_]*)?([eE][+-]?\d[\d_]*)?$/.test(w);
}

/**
 * Whether `text` is one TOML value with no table in it, at any depth. A table is refused whole, whatever its names are and however they
 * are written: the daemon takes none here, and one could hold a credential or a secret under a name this app would have to find.
 */
function plainValue(text: string): 'table' | 'unreadable' | null {
  let i = 0;
  const string = (): boolean => {
    const q = text[i]!;
    const long = text.startsWith(q.repeat(3), i);
    i += long ? 3 : 1;
    for (; i < text.length; i++) {
      if (q === '"' && text[i] === '\\') { i++; continue; }
      if (!long && text[i] === '\n') return false;
      if (long ? !text.startsWith(q.repeat(3), i) : text[i] !== q) continue;
      i += long ? 3 : 1;
      // A long string may end in one or two quotes of its own.
      for (let n = 0; long && n < 2 && text[i] === q; n++) i++;
      return true;
    }
    return false;
  };
  const space = () => {
    for (; i < text.length; i++) {
      if (text[i] === '#') { while (i < text.length && text[i] !== '\n') i++; if (i >= text.length) return; } else if (!/[ \t\r\n]/.test(text[i]!)) return;
    }
  };
  const value = (depth: number): 'table' | 'unreadable' | null => {
    const c = text[i];
    if (c === '{') return 'table';
    if (c === undefined || depth > DEEPEST) return 'unreadable';
    if (c === '"' || c === "'") return string() ? null : 'unreadable';
    if (c !== '[') {
      const w = /^[A-Za-z0-9+_.:-]*/.exec(text.slice(i))![0];
      i += w.length;
      return bare(w) ? null : 'unreadable';
    }
    i++;
    for (;;) {
      space();
      if (text[i] === ']') { i++; return null; }
      const bad = value(depth + 1);
      if (bad) return bad;
      space();
      if (text[i] === ',') i++;
      else if (text[i] !== ']') return 'unreadable';
    }
  };
  return value(0) ?? (i === text.length ? null : 'unreadable');
}

/** The connector fields the app offers (spec 151 §17.2): each is a plain value of `Connector` in `crates/delphi-adapter/src/config.rs`,
 * in the prototype's order. `tools` is a table, so it is edited at a terminal. */
export const CONNECTOR_FIELDS = ['url', 'hosts', 'roles', 'first_use', 'calls_per_minute', 'max_arg_chars', 'max_result_chars', 'transport', 'login', 'account', 'identity'] as const;

/** The line under the page title of Settings' first page (spec 151 §17.2 item 5): why its ◆ buttons are off and the one command that
 * changes it, or `null` when they work. `able`: this window can ask for a preview and apply one. */
export function ratifyOff(kind: string | null, conn: Conn, able: boolean): { why: string; command: string } | null {
  if (kind !== 'app') return { why: 'Settings marked ◆ are not changed from here. Edit config.toml, then type /ratify in', command: 'delphi chat' };
  if (!conn.connected) return { why: 'Settings marked ◆ can be changed once Delphi answers. To see why it does not, run', command: 'delphi doctor' };
  if (!conn.paired) return { why: 'Settings marked ◆ are off: this app is not paired. To pair it, run', command: 'delphi app' };
  if (!(conn.grants ?? []).includes('ratify')) return { why: 'Settings marked ◆ are off: this app may not ratify rule and access changes. To allow it, run', command: grantLine(conn) };
  if (!able || daemonLacks(conn, 'ratify.preview', 'ratify')) return { why: 'Settings marked ◆ are off: Delphi must be updated, then restarted. Run', command: 'delphi update' };
  return null;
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

/** Errors that say nothing was asked: a nonce the bridge refused (`nonce::Refused::words`), no connection to ask on, no permission, an
 * apply this app does not send. Anything else after an apply went out (a timeout, a closed connection, a failure while writing) leaves it
 * open whether the change was made. */
const NOT_ASKED = /asked the daemon nothing$|^not connected to the daemon$|^asking from this window needs a paired key|^this app's key does not hold `ratify`|^a setting is changed from the main window only$|^that is not (an apply|a ratification) this app/;
/** An answer that says the daemon refused before it began: a permission, or a method it does not have. A cancelled request may have begun. */
const NOT_BEGUN = /^the daemon refused \(-32(001|601)\): (?!.*cancel)/i;

/** The one line kept when an act was sent and its answer never came: it may have been done. */
export const unsureWords = (what: string, check: string): string => `The connection to Delphi was lost before it answered. ${what}. ${check} before you try again.`;
export const unsureApply = (target: string): string => unsureWords(`The change to ${target} may have been made`, 'Check it in config.toml');

/** A refusal, by the daemon's reason (the bridge puts it first, `ratify::said`): what to say, and whether to preview again. `unsure`: an
 * apply that may have been made, so it is never called "Not applied". A preview writes nothing, whatever its error. */
export function refusalOf(e: unknown, asked: 'preview' | 'apply' = 'apply'): { reason: string; words: string; again: boolean; unsure: boolean } {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  // Refused by this app's own native side, before anything was sent (`refused` in `src-tauri/src/ratify.rs`).
  const own = /^ratify_(name|credential|table|unreadable):/.exec(raw)?.[1] as Refused | undefined;
  if (own) return { reason: `ratify_${own}`, words: REFUSED_WORDS[own], again: false, unsure: false };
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
  if (words[reason]) return { reason, words: words[reason]!, again, unsure: false };
  const why = raw.slice(0, 200);
  if (asked === 'preview') return { reason, words: `There is no preview, and nothing was changed: ${why}`, again, unsure: false };
  if (NOT_ASKED.test(raw) || NOT_BEGUN.test(raw)) return { reason, words: `Not applied: ${why}`, again, unsure: false };
  return { reason, words: `It is not known whether this was applied. Check the setting in config.toml before you try again. The reason given: ${why}`, again, unsure: true };
}
