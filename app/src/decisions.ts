// The Decisions inbox (spec 151 §2.2 item 2, §9.2 item 2): every card kind that waits on the operator, as one list of rows. Pure: what
// the window already reads in (`observe.state`, `approval.list`, `sources.cards`, `app.owed_list`), rows and a count out. No read of its
// own and no title it makes up: a row's words are the daemon's (a card's summary, a source's host, an owed row's label) or a count.
import type { OwedRow } from './owed.ts';
import { isFetchRow, isSourceRow } from './owed.ts';
import type { OState } from './types.ts';
import type { CardRef, FetchRef, SourceRef } from './work.ts';

/** `approval`: a card of `approval.list` (or the state's own approvals); `source` / `fetch`: the cards of `sources.cards`; `owed`: a row of
 * `app.owed_list` not drawn as one of those; `council`: a Council that escalated to the operator. */
export type InboxKind = 'approval' | 'source' | 'fetch' | 'owed' | 'council';
export type InboxRow = {
  key: string; kind: InboxKind; id: string;
  /** What the row says: the daemon's own words, drawn as plain text. */
  title: string;
  /** The role the row is from, when the daemon names one. */
  role: string;
  /** The tag's words and colour. */
  tag: string; tone: 'red' | 'amber' | 'blue' | '';
  red: boolean;
  /** When it was raised (ms), and for a Red card when it expires (ms); 0 when not known. */
  since: number; expires: number;
  /** Which filter pill holds it. */
  group: 'approvals' | 'lessons' | 'sources';
  owed?: OwedRow;
};

/** Which owed kinds are lessons to ratify (the prototype's `Lessons` pill). */
const LESSONS = ['proposal', 'rule', 'provisional', 'notes'];

export type InboxInput = { state: OState | null; cards: CardRef[]; sources: SourceRef[]; fetches: FetchRef[]; owed: OwedRow[] | null };

/** Every waiting item, oldest first within each kind, approvals first. Nothing is listed twice: an owed row whose id is a source or fetch
 * card already listed is left out. */
export function inboxRows({ state, cards, sources, fetches, owed }: InboxInput): InboxRow[] {
  const out: InboxRow[] = [];
  const approvals = state?.approvals ?? {};
  const byId = new Map(cards.map((c) => [c.approval_id, c]));
  const ids = [...Object.keys(approvals), ...cards.map((c) => c.approval_id).filter((id) => !(id in approvals))];
  for (const id of ids) {
    const w = approvals[id];
    const c = byId.get(id);
    const red = c?.tier === 'red';
    // Until `approval.list` gives the tier, a card is neither Red nor Amber here: never shown as the milder of the two.
    const known = c?.tier === 'red' || c?.tier === 'amber';
    const since = w?.since_ms ?? 0;
    out.push({
      key: `approval:${id}`, kind: 'approval', id, title: w?.summary || c?.summary || 'A card waiting on you', role: w?.role || c?.role || '',
      tag: red ? 'RED · CANNOT BE UNDONE' : known ? 'APPROVAL' : 'TIER UNKNOWN', tone: red ? 'red' : known ? 'amber' : '', red, since,
      expires: red && since > 0 && c?.timeout_secs ? since + c.timeout_secs * 1000 : 0, group: 'approvals',
    });
  }
  // Red cards above the other approvals; within each, in the order they came, a card whose time is not known last, so a new card never
  // lands at the top of its group.
  const at = (r: InboxRow) => (r.since > 0 ? r.since : Number.MAX_SAFE_INTEGER);
  out.sort((a, b) => Number(b.red) - Number(a.red) || at(a) - at(b));
  const listed = new Set<string>();
  for (const s of sources) { listed.add(s.id); out.push({ key: `source:${s.id}`, kind: 'source', id: s.id, title: s.host, role: '', tag: 'SOURCE · TRUST', tone: 'blue', red: false, since: 0, expires: 0, group: 'sources' }); }
  for (const f of fetches) {
    listed.add(f.id);
    out.push({ key: `fetch:${f.id}`, kind: 'fetch', id: f.id, title: f.items === null ? 'A fetch card this app cannot draw' : `${f.items} ${f.items === 1 ? 'item' : 'items'} to fetch`, role: '', tag: 'FETCH · APPROVE', tone: 'blue', red: false, since: 0, expires: 0, group: 'sources' });
  }
  for (const r of owed ?? []) {
    if (listed.has(r.id)) continue;
    const lesson = LESSONS.includes(r.kind);
    const group = isSourceRow(r) || isFetchRow(r) ? 'sources' : lesson ? 'lessons' : 'approvals';
    out.push({ key: `owed:${r.kind}:${r.id}`, kind: 'owed', id: r.id, title: r.label, role: '', tag: lesson ? 'LESSON · REVERSIBLE' : r.kind.toUpperCase(), tone: lesson ? 'amber' : '', red: false, since: 0, expires: 0, group, owed: r });
  }
  for (const c of state?.councils ?? []) {
    if (c.phase !== 'escalated') continue;
    out.push({ key: `council:${c.task_id}`, kind: 'council', id: c.task_id, title: c.proposition, role: 'orchestrator', tag: 'COUNCIL · YOUR DECISION', tone: 'amber', red: false, since: 0, expires: 0, group: 'approvals' });
  }
  return out;
}

/**
 * The sidebar's count (§9.2 item 2): every waiting row of every kind. `unknown` when a part the daemon could not give is missing (the
 * state not read yet, or the owed list not readable); then the badge says `?`, never `0`. Nothing to draw: `undefined`.
 */
export function inboxCount(rows: InboxRow[], unknown: boolean): string | undefined {
  if (unknown) return rows.length > 0 ? `${rows.length}+?` : '?';
  return rows.length > 0 ? String(rows.length) : undefined;
}

/** The row a Decisions view selects when it is entered with nothing selected (advocate A1): the first, a Red card if any. Only on entry:
 * an update of the list never changes the selection. */
export const entryPick = (rows: InboxRow[]): InboxRow | null => rows.find((r) => r.red) ?? rows[0] ?? null;

/** "3 new: show", or "3 new, 1 Red: show" when any of the new rows is a Red card. */
export const newWords = (n: number, red: number): string => (n <= 0 ? '' : red > 0 ? `${n} new, ${red} Red: show` : `${n} new: show`);

/** The rows in the operator's own order: deferred rows go to the end, in the order they were deferred. Defer moves a row down this list
 * only; it never touches the daemon's expiry (a card that times out is denied, GOVERNANCE.md §5.4). */
export function ordered(rows: InboxRow[], deferred: string[]): InboxRow[] {
  const rank = (r: InboxRow) => deferred.indexOf(r.key);
  return [...rows.filter((r) => rank(r) < 0), ...rows.filter((r) => rank(r) >= 0).sort((a, b) => rank(a) - rank(b))];
}

/** The index of the Council a Decisions row opened, by its task id; `fallback` (the default Council) when none was opened or it is gone. */
export const councilAt = (state: OState | null, id: string | null, fallback: number): number => {
  const at = id && state ? state.councils.findIndex((c) => c.task_id === id) : -1;
  return at >= 0 ? at : fallback;
};
