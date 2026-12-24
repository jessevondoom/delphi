// What the operator owes besides the cards (spec 138b §2.2 P1, AC-5): the rows of `app.owed_list`, where each is acted on, and the
// private reads' grant (P1 items 4-6). Pure: the daemon's reply in, rows and words out. A row is a kind, an id, a daemon-built label,
// an age and a count; it carries no title, summary or body, so nothing here can quote the operator or an agent. An id goes into a
// copyable command only when it passes its kind's form check, single-quoted; any other id is never put in a command.
import { daemonLacks, isDecisionId, missionOf, noticeOf, placedOf, type Notice } from './card.ts';
import type { Conn, Placed } from './types.ts';

/** The kinds the daemon lists (`app.owed_list`). */
export type OwedKind = 'decision' | 'digest' | 'provisional' | 'proposal' | 'rule' | 'notes';
export type OwedRow = {
  kind: OwedKind; id: string; label: string; age: string; count: number;
  /** Spec 138b §19.5 item 2 (V1): "If you accept" / "If you don't" from code for a kind whose effects code fixes; empty otherwise. */
  ifAccept?: string; ifDecline?: string;
  /** Spec 138b §19.5 item 6: the notice it raises (only a Red item), else `null`. */
  notify?: Notice | null;
  /** Spec 138b §2.3 C3: a provisional decision's payload hash and its build's task, ids only. */
  hash?: string; task?: string;
  /** A raised decision's mission: its id is one of that mission's, and it is answered there (spec 138b §21.2 item 5). */
  mission?: string;
} & Placed;

const KINDS: OwedKind[] = ['decision', 'digest', 'provisional', 'proposal', 'rule', 'notes'];

/** `45s`, `12m`, `3h`, `2d`: how long an item has waited, from the daemon's own count of seconds. */
export function ageWords(secs: unknown): string {
  if (typeof secs !== 'number' || !Number.isFinite(secs) || secs < 0) return '';
  if (secs < 60) return `${Math.floor(secs)}s`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m`;
  if (secs < 86_400) return `${Math.floor(secs / 3600)}h`;
  return `${Math.floor(secs / 86_400)}d`;
}

/** The rows of an `app.owed_list` reply: the shown mission's `items`, then the decisions raised in every other (`elsewhere`), which only
 * decisions can be and which name their mission. Anything not of the daemon's shape is left out. Only the listed fields are kept. */
export function owedRows(reply: unknown): OwedRow[] {
  const { items, elsewhere } = (reply ?? {}) as { items?: unknown; elsewhere?: unknown };
  if (!Array.isArray(items)) return [];
  const shown = missionOf(reply);
  const far = (Array.isArray(elsewhere) ? elsewhere : []).filter((x) => (x as { kind?: unknown } | null)?.kind === 'decision' && missionOf(x).mission);
  return [...items, ...far].flatMap((x) => {
    const o = (x ?? {}) as Record<string, unknown>;
    if (!KINDS.includes(o.kind as OwedKind) || typeof o.id !== 'string' || typeof o.label !== 'string') return [];
    const count = typeof o.count === 'number' && Number.isFinite(o.count) && o.count > 0 ? Math.floor(o.count) : 1;
    const line = (v: unknown): string => (typeof v === 'string' ? v : '');
    const hash = typeof o.payload_blake3 === 'string' && /^[0-9a-f]{64}$/.test(o.payload_blake3) ? o.payload_blake3 : '';
    const task = typeof o.task === 'string' && /^t_[0-9A-Za-z_]{1,24}$/.test(o.task) ? o.task : '';
    return [{ kind: o.kind as OwedKind, id: o.id, label: o.label, age: ageWords(o.age_secs), count, ifAccept: line(o.if_accept), ifDecline: line(o.if_decline), notify: noticeOf(o.notify), ...(hash ? { hash } : {}), ...(task ? { task } : {}), ...(o.kind === 'decision' ? { ...shown, ...missionOf(x), ...placedOf(x) } : {}) }];
  });
}

/** How many items a snooze hides now (spec 138b §19.5 item 4, the reply's `snoozed`): a whole number, else 0. */
export function owedSnoozed(reply: unknown): number {
  const n = (reply as { snoozed?: unknown } | null)?.snoozed;
  return typeof n === 'number' && Number.isFinite(n) && n > 0 ? Math.floor(n) : 0;
}

/** The form of each kind's id, as the command it goes into takes it. Letters, digits, `.`, `_`, `-`, and `/` or `:` where the form has one. */
const FORMS: Partial<Record<OwedKind, RegExp>> = {
  rule: /^[a-z0-9][a-z0-9-]{0,63}\/[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/,
  provisional: /^provisional:[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/,
};

/** Single-quote a string for a POSIX shell. Only ever given an id that passed its form check, which holds no quote. */
export const shellQuote = (s: string): string => `'${s.replace(/'/g, `'\\''`)}'`;

/** What a row whose id fails its form check says in place of a command. */
export const UNUSUAL_ID = '(unusual id: copy from `delphi chat`)';

/**
 * Where a row is acted on (P1 item 2): the exact command, as copyable text, or what answers it. Raised and digest decisions are
 * answered from a later slice of this app (P2); the rest have a command. An id is put in a command only when it passes its form check,
 * shell-quoted; otherwise the row says `UNUSUAL_ID` and gives no command.
 */
export function owedWhere(row: OwedRow): { command: string | null; words: string } {
  switch (row.kind) {
    case 'decision':
    case 'digest':
      // Spec 138b P2: opened on the decision card (its "Open" button), or on its own card for a source; the console's pane answers it too.
      return { command: null, words: 'Open it to answer it here, or answer it in the console\'s decisions pane.' };
    case 'provisional': {
      if (!FORMS.provisional!.test(row.id)) return { command: null, words: UNUSUAL_ID };
      return { command: `delphi decisions show ${shellQuote(row.id.slice('provisional:'.length))}`, words: 'Review it at a terminal:' };
    }
    case 'rule': {
      if (!FORMS.rule!.test(row.id)) return { command: null, words: UNUSUAL_ID };
      return { command: `delphi retro show ${shellQuote(row.id)}`, words: 'Review it at a terminal:' };
    }
    case 'proposal':
      return { command: 'delphi chat', words: 'Review it with /ratify in' };
    case 'notes':
      return { command: 'delphi learn list', words: 'Keep, drop or mark them at a terminal:' };
  }
}

/** Whether a row opens on a card in this app (spec 138b P2): a raised decision or a digest pick whose id is of the card's form. A row
 * whose id is not is never opened; it says where else it is answered. */
export const opensHere = (r: OwedRow): boolean => (r.kind === 'decision' || r.kind === 'digest') && isDecisionId(r.id);

/** Whether a row is a source card (spec 138b K1), opened on its own card rather than the decision card: the daemon's fixed label. */
export const isSourceRow = (r: OwedRow): boolean => r.kind === 'decision' && r.label === 'decision: source';

/** Whether a row is a `fetch_request` card (spec 138b K2), opened on its own card: the decision card cannot approve it (the daemon's
 * `decision.resolve` declines only), and approving is ticking items, which only the fetch card draws. The daemon's fixed label. */
export const isFetchRow = (r: OwedRow): boolean => r.kind === 'decision' && r.label === 'decision: fetch_request';

/** A key's name as the daemon makes it: `app-` and six hex digits. */
const KEY_NAME = /^app-[0-9a-f]{6}$/;

/** The command that gives this key `private`: the key's name only when it is of the daemon's form, shell-quoted; otherwise a command
 * with a placeholder and where to find the name. The name came from the daemon and is never put in a command unchecked. */
export function grantPrivateCommand(name: string | null | undefined): string {
  return name && KEY_NAME.test(name)
    ? `\`delphi app grant ${shellQuote(name)} private\` in a terminal gives it.`
    : '`delphi app list` in a terminal names this key, and `delphi app grant <name> private` gives it.';
}

/** Whether the window's key holds `private` (spec 138b §3). */
export const holdsPrivate = (conn: Conn): boolean => !!conn.paired && (conn.grants ?? []).includes('private');

/**
 * What the History, Notebook and decision views say in place of their content (P1 item 6, §2.1 rule 11): nothing (`''`) when the key
 * holds `private` on a daemon that has it; otherwise what the grant is and how to give it, or that the daemon must be updated, or that
 * the window has no paired key.
 */
export function privateWords(conn: Conn, kind: 'fixture' | 'app' | null, method = 'notes.get', what = 'Your project history and the mission notebook are private records: this app reads them'): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to read your private records from.';
  if (!conn.connected) return 'Not connected to the daemon.';
  if (!conn.paired) return 'This window only reads what any paired key may: it has no paired key. `delphi app` in a terminal pairs it.';
  if (daemonLacks(conn, method, 'private')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  if (!holdsPrivate(conn)) {
    return `${what} only with the \`private\` grant, which this key does not hold. ${grantPrivateCommand(conn.paired)}`;
  }
  return '';
}

/** What the decision card says in place of a decision's body without `private` (spec 138b §2.2 P2 item 1; 138b-A1 item 4). */
export const DECISION_PRIVATE = "A decision's body is a private record (an agent wrote it, and it can quote what you typed): this app reads it";
