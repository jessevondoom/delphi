// The Decisions inbox (spec 151 §2.2 item 2, §9.2 item 2): every card kind that waits on the operator, as one list of rows. Pure: what
// the window already reads in (`observe.state`, `approval.list`, `sources.cards`, `app.owed_list`), rows and a count out. No read of its
// own and no title it makes up: a row's words are the daemon's (a card's summary, a source's host, an owed row's label) or a count.
import { cardKey, noticeOf, placedOf, sameCard, type CardAt, type Notice } from './card.ts';
import type { OwedRow } from './owed.ts';
import type { HeldEntry, StagedEntry } from './review.ts';
import { isFetchRow, isSourceRow } from './owed.ts';
import type { OState, Placed } from './types.ts';
import type { CardRef, FetchRef, SourceRef } from './work.ts';

/** `approval`: a card of `approval.list` (or the state's own approvals); `source` / `fetch`: the cards of `sources.cards`; `owed`: a row of
 * `app.owed_list` not drawn as one of those; `council`: a Council that escalated to the operator; `held`: an entry of the research held
 * back from the knowledge base (`app.pending_list`, `private`), ratified with `app.pending_ratify` (spec 138b §2.3 C3); `staged`: a change an
 * agent staged for `/ratify`, listed beside it (`staged`) and answered with the same methods (spec 138b §19.9 item 6). */
export type InboxKind = 'approval' | 'source' | 'fetch' | 'owed' | 'council' | 'held' | 'staged';
export type InboxRow = {
  key: string; kind: InboxKind; id: string;
  /** The mission of a raised card or decision, which its id alone does not name. */
  mission?: string;
  /** What the row says: the daemon's own words, drawn as plain text. */
  title: string;
  /** The role the row is from, when the daemon names one. */
  role: string;
  /** The tag's words and colour. */
  tag: string; tone: 'red' | 'amber' | 'blue' | 'green' | '';
  red: boolean;
  /** When it was raised (ms), and for a Red card when it expires (ms); 0 when not known. */
  since: number; expires: number;
  /** Which of v2's tabs holds it (prototype v2's Decisions: All, Approvals, Ratify, Digest, Lessons; spec 151 §1). */
  group: InboxGroup;
  owed?: OwedRow;
  held?: HeldEntry;
  staged?: StagedEntry;
} & Placed;

/** v2's tabs after All, in v2's order. A source or fetch card is an approval (v2 has no Sources tab): it asks the operator to allow a
 * source or a fetch, and it stays in All and Approvals. */
export type InboxGroup = 'approvals' | 'ratify' | 'digest' | 'lessons';

/** Which owed kinds wait for ratification (v2's `Ratify` tab): a change staged for `/ratify` and a provisional decision of a build, kept
 * (`ratified`) or reverted. Held research joins them (`held`). */
const RATIFY = ['proposal', 'provisional'];
/** Which owed kinds are lessons (v2's `Lessons` tab): a proposed rule and the staged learn notes. */
const LESSONS = ['rule', 'notes'];

/** The group of an owed row. */
export function owedGroup(r: OwedRow): InboxGroup {
  if (isSourceRow(r) || isFetchRow(r)) return 'approvals';
  if (r.kind === 'digest') return 'digest';
  if (RATIFY.includes(r.kind)) return 'ratify';
  if (LESSONS.includes(r.kind)) return 'lessons';
  return 'approvals';
}

export type InboxInput = { state: OState | null; cards: CardRef[]; sources: SourceRef[]; fetches: FetchRef[]; owed: OwedRow[] | null; held?: HeldEntry[] | null; staged?: StagedEntry[] | null };

/** Every waiting item, oldest first within each kind, approvals first. Nothing is listed twice: an owed row that is a source or fetch card
 * already listed (its id and mission) is left out. */
export function inboxRows({ state, cards, sources, fetches, owed, held, staged }: InboxInput): InboxRow[] {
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
    // The state times the shown mission's cards; a card of another says when it was raised itself.
    const since = w?.since_ms ?? c?.since_ms ?? 0;
    out.push({
      key: `approval:${id}`, kind: 'approval', id, title: w?.summary || c?.summary || 'A card waiting on you', role: w?.role || c?.role || '',
      tag: red ? 'RED · CANNOT BE UNDONE' : known ? 'APPROVAL' : 'TIER UNKNOWN', tone: red ? 'red' : known ? 'amber' : '', red, since,
      expires: red && since > 0 && c?.timeout_secs ? since + c.timeout_secs * 1000 : 0, group: 'approvals', ...placedOf(c),
    });
  }
  // Red cards above the other approvals; within each, in the order they came, a card whose time is not known last, so a new card never
  // lands at the top of its group.
  const at = (r: InboxRow) => (r.since > 0 ? r.since : Number.MAX_SAFE_INTEGER);
  out.sort((a, b) => Number(b.red) - Number(a.red) || at(a) - at(b));
  const listed: CardAt[] = [];
  const at_ = (c: CardAt) => (c.mission ? { mission: c.mission } : {});
  for (const s of sources) { listed.push(s); out.push({ key: `source:${cardKey(s)}`, kind: 'source', id: s.id, ...at_(s), title: s.host, role: '', tag: 'SOURCE · TRUST', tone: 'blue', red: false, since: 0, expires: 0, group: 'approvals', ...placedOf(s) }); }
  for (const f of fetches) {
    listed.push(f);
    out.push({ key: `fetch:${cardKey(f)}`, kind: 'fetch', id: f.id, ...at_(f), title: f.items === null ? 'A fetch card this app cannot draw' : `${f.items} ${f.items === 1 ? 'item' : 'items'} to fetch`, role: '', tag: 'FETCH · APPROVE', tone: 'blue', red: false, since: 0, expires: 0, group: 'approvals', ...placedOf(f) });
  }
  // A staged change read whole (`staged`) is drawn as itself; its owed `proposal` row, which names it by the console's id, is not drawn twice.
  for (const e of staged ?? []) listed.push({ id: e.proposal });
  for (const r of owed ?? []) {
    if (listed.some((c) => sameCard(c, r))) continue;
    const group = owedGroup(r);
    const [tag, tone]: [string, InboxRow['tone']] = group === 'lessons' ? ['LESSON · REVERSIBLE', 'amber'] : group === 'ratify' ? ['RATIFY', 'green'] : group === 'digest' ? ['DIGEST', 'blue'] : [r.kind.toUpperCase(), ''];
    out.push({ key: `owed:${r.kind}:${cardKey(r)}`, kind: 'owed', id: r.id, ...at_(r), title: r.label, role: '', tag, tone, red: false, since: 0, expires: 0, group, owed: r, ...(r.project === undefined ? {} : { project: r.project }) });
  }
  // Research held back from the knowledge base: its summary is a web page's words, drawn inert as every row's title is.
  for (const e of held ?? []) {
    out.push({ key: `held:${e.id}`, kind: 'held', id: e.id, title: e.summary || 'Held research', role: '', tag: 'RATIFY · HELD RESEARCH', tone: 'green', red: false, since: 0, expires: 0, group: 'ratify', held: e });
  }
  // A change staged for `/ratify`: its target is a governed file's name, drawn inert; a Red one says so.
  for (const e of staged ?? []) {
    out.push({ key: `staged:${e.id}`, kind: 'staged', id: e.id, title: e.summary || e.target || 'A staged change', role: '', tag: e.red ? 'RATIFY · RED · STAGED CHANGE' : 'RATIFY · STAGED CHANGE', tone: e.red ? 'red' : 'green', red: e.red, since: 0, expires: 0, group: 'ratify', staged: e });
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

// ── Spec 138b §19.5 (V2): the keyboard inbox and the notices. ────────────────────────────────────────────────────────────────────────

/** The move a key makes in the list (§19.5 item 1): ↓ or `j` down, ↑ or `k` up. Never from a text field, never with a modifier. */
export function moveForKey(e: { key: string; metaKey?: boolean; ctrlKey?: boolean; altKey?: boolean }, inField: boolean): 1 | -1 | 0 {
  if (inField || e.metaKey || e.ctrlKey || e.altKey) return 0;
  return e.key === 'ArrowDown' || e.key === 'j' ? 1 : e.key === 'ArrowUp' || e.key === 'k' ? -1 : 0;
}

/** The row `dir` steps from `key` in `rows`, skipping rows no longer waiting; the first row when nothing is selected; `null` at an end. */
export function stepFrom(rows: InboxRow[], key: string | null, dir: 1 | -1, gone: ReadonlySet<string>): InboxRow | null {
  const live = rows.filter((r) => !gone.has(r.key) || r.key === key);
  const at = key ? live.findIndex((r) => r.key === key) : -1;
  if (at < 0) return live.find((r) => !gone.has(r.key)) ?? null;
  for (let i = at + dir; i >= 0 && i < live.length; i += dir) if (!gone.has(live[i]!.key)) return live[i]!;
  return null;
}

/** The row that opens after the operator answered `key` in this window (§19.5 item 1): the next one still waiting, else the one before. */
export const nextAfter = (rows: InboxRow[], key: string, gone: ReadonlySet<string>): InboxRow | null => {
  const g = new Set(gone).add(key);
  return stepFrom(rows, key, 1, g) ?? stepFrom(rows, key, -1, g);
};

/** The system notices the rows raise (§19.5 item 6), each once: a Red card (its kind `approval` and the role the daemon names) and an
 * owed item whose `notify` the daemon set. Only the kind and the role, never a title. `sent` holds the keys already noticed. */
export function noticesFor(rows: InboxRow[], sent: ReadonlySet<string>): { key: string; notice: Notice }[] {
  return rows.flatMap((r) => {
    if (sent.has(r.key)) return [];
    const notice = r.kind === 'approval' && r.red ? noticeOf({ kind: 'approval', role: r.role }) ?? { kind: 'approval', role: 'agent' } : r.owed?.notify ?? null;
    return notice ? [{ key: r.key, notice }] : [];
  });
}
