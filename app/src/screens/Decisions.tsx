// Decisions (spec 151 §2.2 item 2, §9.2 item 2): a split inbox of every card kind that waits on the operator. The list holds a row per
// waiting approval, source card, fetch card, owed item and escalated Council; the detail holds the card view that already answers that
// kind (drawn by the frame, App.tsx, so every answering path is the one it was), or for an owed item where it is answered. The rows keep
// still under the pointer and after a click (spec 138b AC-18): new ones wait behind "N new: show", an answered one stays marked. Defer
// moves a row down this list only; the daemon's expiry is untouched and a card that times out is denied (GOVERNANCE.md §5.4).
import { ProvisionalReview } from './Review.tsx';
import { RuleReview } from './Lessons.tsx';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Plate } from '../Badge.tsx';
import { PageHead, Split, SplitRow } from '../components/Page.tsx';
import { entryPick, inboxRows, moveForKey, newWords, nextAfter, ordered, stepFrom, type InboxRow } from '../decisions.ts';
import { escapeHidden } from '../inert.ts';
import { opensHere, isFetchRow, isSourceRow, owedWhere, type OwedRow } from '../owed.ts';
import type { Asked, Request } from '../requests.ts';
import { useSteadyRows } from '../rows.ts';
import type { Bridge } from '../bridge.ts';
import type { Conn, Info, OState } from '../types.ts';
import { clock } from '../view.ts';
import type { CardRef, FetchRef, SourceRef } from '../work.ts';
import { CouncilFollow } from './Council.tsx';
import { fromField } from './Decision.tsx';
import { Inert } from './Card.tsx';
import { NOTHING_YET } from '../cached.ts';

const PILLS = [['all', 'All'], ['approvals', 'Approvals'], ['lessons', 'Lessons'], ['sources', 'Sources']] as const;
type Pill = (typeof PILLS)[number][0];

/** What the frame holds open: a card, a fetch card or a decision, each set by a click on its row only. */
export type Opened = { card: string | null; fetchCard: string | null; decision: string | null };

type Props = {
  state: OState | null; info: Info | null; light: boolean; cards: CardRef[]; sources: SourceRef[]; fetches: FetchRef[];
  /** `null`: the owed list could not be read; `owedNote` says why. */
  owed: OwedRow[] | null; owedNote?: string;
  opened: Opened; detail: ReactNode;
  openCard?: (id: string) => void; openFetch?: (id: string) => void; openDecision?: (id: string) => void;
  /** A row the frame does not open (an owed item answered elsewhere, a Council) was picked: the frame lets go of its card. */
  onClear?: () => void; onOpenCouncil?: (id: string) => void;
  bridge?: Bridge | null; conn?: Conn; send?: (r: Request) => Promise<Asked>; fixture?: boolean;
  /** Spec 138b §19.5 item 4: how many items a snooze hides now (the owed list's `snoozed`). */
  snoozed?: number;
  /** Spec 138b §19.5 item 1: the last item this window answered or snoozed, and what happened; a new one opens the next item. */
  done?: { id: string; words: string; n: number } | null;
};

/** What an empty inbox says (§19.5 item 1). */
export const NOTHING_NEEDS_YOU = 'Nothing needs you';

/** Which key the frame's open card has in the list. */
export function openedKey(o: Opened, rows: InboxRow[]): string | null {
  if (o.decision) return rows.find((r) => r.kind === 'owed' && r.id === o.decision)?.key ?? `owed:decision:${o.decision}`;
  if (o.fetchCard) return `fetch:${o.fetchCard}`;
  if (o.card) return o.card.startsWith('raised:') ? rows.find((r) => r.id === o.card)?.key ?? `source:${o.card}` : `approval:${o.card}`;
  return null;
}

/** How a row opens: on one of the frame's card views, or here. */
export function opensWith(r: InboxRow): 'card' | 'fetch' | 'decision' | 'here' {
  if (r.kind === 'approval' || r.kind === 'source') return 'card';
  if (r.kind === 'fetch') return 'fetch';
  if (r.kind === 'owed' && r.owed) return isSourceRow(r.owed) ? 'card' : isFetchRow(r.owed) ? 'fetch' : opensHere(r.owed) ? 'decision' : 'here';
  return 'here';
}

/** "expires 14:02": the daemon's deadline as a time, which nothing here changes. */
const expiry = (r: InboxRow): string => (r.red ? (r.expires ? `expires ${clock(r.expires)}` : 'expiry not known; unanswered, it is denied') : '');

export function Decisions(p: Props) {
  const { state, info, light, opened } = p;
  const [pill, setPill] = useState<Pill>('all');
  const [deferred, setDeferred] = useState<string[]>([]);
  const [pick, setPick] = useState<string | null>(null);
  const latest = ordered(inboxRows({ state, cards: p.cards, sources: p.sources, fetches: p.fetches, owed: p.owed }), deferred);
  const steady = useSteadyRows(latest, (r) => r.key);
  const drawn = new Set(steady.rows.map((r) => r.key));
  const redNew = latest.filter((r) => !drawn.has(r.key) && r.red).length;
  const active = openedKey(opened, steady.rows) ?? pick;
  const shown = steady.rows.filter((r) => pill === 'all' || r.group === pill);
  const sel = steady.rows.find((r) => r.key === active) ?? null;
  const n = (g: Pill) => steady.rows.filter((r) => g === 'all' || r.group === g).length;

  const open = (r: InboxRow) => {
    // A row that is no longer waiting (answered or expired while the list was held) opens nothing.
    if (steady.gone.has(r.key)) return;
    const how = opensWith(r);
    if (how === 'here') { p.onClear?.(); setPick(r.key); return; }
    setPick(null);
    p.onClear?.();
    if (how === 'card') p.openCard?.(r.id);
    else if (how === 'fetch') p.openFetch?.(r.id);
    else p.openDecision?.(r.id);
  };

  // Entering Decisions with nothing selected selects the first row, a Red card first (A1); once only, so a card that arrives later never
  // changes the selection. The card view's own guard arms as on any mount, so this selection answers nothing.
  const entered = useRef(false);
  useEffect(() => {
    if (entered.current || !state) return;
    entered.current = true;
    const first = active ? null : entryPick(steady.rows);
    if (first) open(first);
  }, [state]);

  // Spec 138b §19.5 item 1: ↑/↓ and j/k move through the rows shown and open the one moved to (opening arms the card's guard again, so
  // a move never answers). Never from a text field or with a modifier.
  const keys = useRef<(e: KeyboardEvent) => void>(() => {});
  keys.current = (e: KeyboardEvent) => {
    const dir = moveForKey(e, fromField(e.target));
    if (!dir) return;
    const to = stepFrom(shown, active, dir, steady.gone);
    if (!to) return;
    e.preventDefault();
    open(to);
    // By its place in the list, never its id (an id is the daemon's text and never goes into an attribute or a selector).
    if (typeof document !== 'undefined') document.querySelector(`[data-row="${shown.indexOf(to)}"]`)?.scrollIntoView({ block: 'nearest' });
  };
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const on = (e: KeyboardEvent) => keys.current(e);
    window.addEventListener('keydown', on);
    return () => window.removeEventListener('keydown', on);
  }, []);
  // After this window answered or snoozed the open item, the next one still waiting opens; only on the operator's own act, never when
  // an item goes for another reason (spec 138a §2.1: a card never opens on its own).
  const lastDone = useRef(p.done?.n ?? 0);
  useEffect(() => {
    if (!p.done || p.done.n === lastDone.current) return;
    lastDone.current = p.done.n;
    const from = steady.rows.find((r) => r.id === p.done!.id && r.kind !== 'approval')?.key;
    const next = from ? nextAfter(shown, from, steady.gone) : null;
    if (next) open(next);
    else { p.onClear?.(); setPick(null); }
  }, [p.done?.n]);

  if (!state) return <main className="main"><PageHead title="Decisions" /><div className="empty">{NOTHING_YET}</div></main>;
  const list = (
    <div className="stack" role="none" style={{ gap: 6 }} {...steady.listProps}>
      {steady.waiting > 0 && <button type="button" className="btn small" onClick={steady.show}>{newWords(steady.waiting, redNew)}</button>}
      {shown.length === 0 && <div className="empty">{steady.rows.length === 0 ? `${NOTHING_NEEDS_YOU}.` : 'Nothing of this kind is waiting.'}</div>}
      {p.done && <div className="time" role="status"><Inert s={p.done.words} /></div>}
      {shown.map((r, i) => (
        <SplitRow key={r.key} active={r.key === active} disabled={steady.gone.has(r.key)} onPick={() => open(r)} row={String(i)}>
          <span className="row" style={{ justifyContent: 'space-between' }} data-gone={steady.gone.has(r.key) ? 'yes' : undefined}>
            <span className={`tag ${r.tone}`}>{r.tag}</span>
            <span className="rel-time">{r.red ? expiry(r) : r.owed?.age ? `${r.owed.age} ago` : r.since ? clock(r.since) : ''}</span>
          </span>
          <span className="split-title">{escapeHidden(r.title)}</span>
          {r.role && <span className="split-who"><Plate info={info} role={r.role} light={light} activity="waiting_approval" size={11} /> {info?.roles[r.role]?.name || r.role} ({r.role})</span>}
          {steady.gone.has(r.key) && <span className="time">No longer waiting: answered or expired.</span>}
          {deferred.includes(r.key) && <span className="time">Deferred</span>}
        </SplitRow>
      ))}
      {p.owedNote && <div className="time">{p.owedNote}</div>}
    </div>
  );

  const detail = !sel ? <div className="empty">Choose an item to see what it asks and answer it.</div> : (
    <div className="stack">
      {!p.conn?.paired && <div className="time" role="note">Read-only: pair a key from a terminal to answer.</div>}
      <div className="row">
        <span className={`tag ${sel.tone}`}>{sel.red ? 'RED ACTION · CANNOT BE UNDONE' : sel.tag}</span>
        {sel.red && <span className="rel-time">{expiry(sel)}</span>}
        <span className="push" />
        {!deferred.includes(sel.key) && opensWith(sel) !== 'decision' && <button type="button" className="btn small" title="Moves it to the end of this list; its expiry does not change" onClick={() => setDeferred((d) => [...d, sel.key])}>Defer</button>}
      </div>
      {opensWith(sel) === 'here' ? <HereDetail row={sel} {...p} /> : p.detail}
      {/* Below the card, so its answer buttons never move when it is deferred. */}
      {deferred.includes(sel.key) && <div className="time">Deferred to the end of your list. {sel.red ? (sel.expires ? `It still ${expiry(sel)}; unanswered, it is denied.` : 'Its expiry is not known; unanswered, it is denied.') : ''}</div>}
    </div>
  );

  return (
    <main className="main inbox">
      <PageHead title="Decisions" sub={`Action owed: approvals, lessons to ratify, and sources. ↑ ↓ or j k to move; on a decision, 1-9 to choose and z to snooze.${p.snoozed ? ` ${p.snoozed} snoozed.` : ''}`} right={(
        <div className="segmented" role="group" aria-label="Show">
          {PILLS.map(([k, label]) => <button key={k} type="button" className="seg-btn" aria-pressed={pill === k} onClick={() => setPill(k)}>{label} ({n(k)})</button>)}
        </div>
      )} />
      <Split label="Waiting on you" list={list} detail={detail} />
    </main>
  );
}

/** The detail of a row answered here or elsewhere: an owed item's command or where it is answered; an escalated Council's options and
 * its Follow, which already answers it from the app (spec 138b P2). */
export function HereDetail({ row, state, bridge, conn, send, fixture, onOpenCouncil }: { row: InboxRow } & Props) {
  if (row.kind === 'council') {
    const c = state?.councils.find((x) => x.task_id === row.id);
    if (!c) return <div className="empty">This Council is no longer waiting.</div>;
    return (
      <>
        <h2 className="detail-title">{c.proposition}</h2>
        {c.escalation && <div className="card said">{c.escalation}</div>}
        {c.options.map(([label], i) => <div key={i} className="row"><span className="tag">{i + 1}</span><span>{label}</span></div>)}
        <CouncilFollow key={c.task_id} council={c.task_id} verdict={c.verdict_blake3 ?? ''} options={c.options.length} bridge={bridge} conn={conn} send={send} fixture={fixture} />
        {onOpenCouncil && <button type="button" className="btn small" onClick={() => onOpenCouncil(row.id)}>Open in Councils</button>}
      </>
    );
  }
  // Spec 138b §2.3 C2: a proposed rule is kept or dropped here.
  if (row.owed?.kind === 'rule' && conn && bridge?.kind === 'app') return <RuleReview key={row.id} reference={row.id} bridge={bridge} conn={conn} />;
  const where = row.owed ? owedWhere(row.owed) : null;
  // Spec 138b §19.5 item 2: the daemon's one line, then what each answer does (code's words, V1), then Details with the id and where
  // it is answered.
  return (
    <>
      <div className="muted">Proposed by the daemon:</div>
      <h2 className="detail-title">{escapeHidden(row.title)}</h2>
      {(row.owed?.ifAccept || row.owed?.ifDecline) && (
        <div className="card effects" aria-label="What each answer does">
          {row.owed.ifAccept && <div><strong>If you accept:</strong> {escapeHidden(row.owed.ifAccept)}</div>}
          {row.owed.ifDecline && <div><strong>If you don&apos;t:</strong> {escapeHidden(row.owed.ifDecline)}</div>}
        </div>
      )}
      {row.owed?.kind === 'provisional' && row.owed.hash && conn && bridge?.kind === 'app' && <ProvisionalReview key={row.id} owedId={row.id} hash={row.owed.hash} task={row.owed.task ?? ''} bridge={bridge} conn={conn} />}
      <details className="details">
        <summary>Details</summary>
        <div className="time mono">{escapeHidden(row.id)}</div>
        {where && <div className="caps">Where it is answered</div>}
        {where && <div>{where.words}{where.command && <div className="mono-box">{where.command}</div>}</div>}
      </details>
    </>
  );
}
