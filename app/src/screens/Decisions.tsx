// Decisions (spec 151 §2.2 item 2, §9.2 item 2): a split inbox of every card kind that waits on the operator, in prototype v2's tabs
// (All, Approvals, Ratify, Digest, Lessons; spec 151 §1, 138b-A8 §19.5). Ratify holds what waits for ratification: a change staged for
// `/ratify`, a provisional decision of a build and the research held back from the knowledge base (`app.pending_ratify`), and opens the
// in-place change of a setting (`app.ratify_preview` / `app.ratify_apply`, the `ratify` grant; 138b §19.9). The list holds a row per
// waiting approval, source card, fetch card, owed item and escalated Council; the detail holds the card view that already answers that
// kind (drawn by the frame, App.tsx, so every answering path is the one it was), or for an owed item where it is answered. The rows keep
// still under the pointer and after a click (spec 138b AC-18): new ones wait behind "N new: show", an answered one stays marked. Defer
// moves a row down this list only; the daemon's expiry is untouched and a card that times out is denied (GOVERNANCE.md §5.4).
import { HeldRow, ProvisionalReview, StagedRow } from './Review.tsx';
import { RatifySettings } from './Ratify.tsx';
import { grantLine, ratifyCannot } from '../ratify.ts';
import { heldOf, heldWords, stagedOf, type HeldEntry, type StagedEntry } from '../review.ts';
import { RuleReview } from './Lessons.tsx';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Plate } from '../Badge.tsx';
import { PageHead, Split, SplitRow } from '../components/Page.tsx';
import { entryPick, inboxRows, moveForKey, newWords, nextAfter, ordered, stepFrom, type InboxRow } from '../decisions.ts';
import { cardKey, projectWords, sameCard } from '../card.ts';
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

/** Prototype v2's tabs, in its order. Source and fetch cards are in All and Approvals (v2 has no Sources tab). */
export const PILLS = [['all', 'All'], ['approvals', 'Approvals'], ['ratify', 'Ratify'], ['digest', 'Digest'], ['lessons', 'Lessons']] as const;
type Pill = (typeof PILLS)[number][0];

/** What the frame holds open: a card, a fetch card or a decision, each set by a click on its row only. */
/** `mission`: which mission's, for a raised card or decision. */
export type Opened = { card: string | null; fetchCard: string | null; decision: string | null; mission?: string };

type Props = {
  state: OState | null; info: Info | null; light: boolean; cards: CardRef[]; sources: SourceRef[]; fetches: FetchRef[];
  /** `null`: the owed list could not be read; `owedNote` says why. */
  owed: OwedRow[] | null; owedNote?: string;
  opened: Opened; detail: ReactNode;
  openCard?: (id: string, mission?: string) => void; openFetch?: (id: string, mission?: string) => void; openDecision?: (id: string, mission?: string) => void;
  /** A row the frame does not open (an owed item answered elsewhere, a Council) was picked: the frame lets go of its card. */
  onClear?: () => void; onOpenCouncil?: (id: string) => void;
  bridge?: Bridge | null; conn?: Conn; send?: (r: Request) => Promise<Asked>; fixture?: boolean;
  /** Spec 138b §19.5 item 4: how many items a snooze hides now (the owed list's `snoozed`). */
  snoozed?: number;
  /** Spec 138b §19.5 item 1: the last item this window answered or snoozed, and what happened; a new one opens the next item. */
  done?: { id: string; mission?: string; words: string; n: number } | null;
};

/** The Ratify tab's own entry: the in-place change of a setting, drawn in the detail. Not a waiting item, so never counted. */
export const CHANGE_SETTING = 'ratify:change-a-setting';

/** What the Ratify tab says when this window cannot ratify in place, and the one terminal line that grants it (§19.5 item 8: a grant is
 * a terminal command, shown as one copyable line). `null` when it can. */
export function ratifyNote(kind: string | null, conn: Conn | undefined): { words: string; line: string } | null {
  if (!conn || kind !== 'app') return kind === 'fixture' ? { words: 'Sample data: there is no daemon to ratify with.', line: '' } : null;
  if (conn.paired && conn.connected && !(conn.grants ?? []).includes('ratify')) {
    return { words: 'This app\'s key does not hold `ratify`, so settings and governed files are ratified at a terminal. One line there grants it:', line: grantLine(conn) };
  }
  const why = ratifyCannot(kind, conn);
  return why ? { words: why, line: '' } : null;
}

/** What an empty inbox says (§19.5 item 1). */
export const NOTHING_NEEDS_YOU = 'Nothing needs you';

/** Which key the frame's open card has in the list. */
export function openedKey(o: Opened, rows: InboxRow[]): string | null {
  const key = (kinds: InboxRow['kind'][], id: string, or: string) => { const at = { id, mission: o.mission }; return rows.find((r) => kinds.includes(r.kind) && sameCard(r, at))?.key ?? `${or}:${cardKey(at)}`; };
  if (o.decision) return key(['owed'], o.decision, 'owed:decision');
  if (o.fetchCard) return key(['fetch', 'owed'], o.fetchCard, 'fetch');
  if (o.card) return o.card.startsWith('raised:') ? key(['source', 'owed'], o.card, 'source') : `approval:${o.card}`;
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
  // The research held back from the knowledge base (138b §2.3 C3), read here with `private` so its entries wait in Ratify; `null` when
  // the key may not read it (the Knowledge view says why) or it is not read yet.
  const [held, setHeld] = useState<HeldEntry[] | null>(null);
  // The changes agents staged for `/ratify` (138b §19.9 item 6), listed by the same read under `staged`.
  const [staged, setStaged] = useState<StagedEntry[] | null>(null);
  const [heldAgain, setHeldAgain] = useState(0);
  const [heldSaid, setHeldSaid] = useState('');
  const heldBlocked = p.conn ? heldWords(p.conn, p.bridge?.kind === 'fixture' ? 'fixture' : p.bridge?.kind === 'app' ? 'app' : null) : 'no connection';
  useEffect(() => {
    if (!p.bridge || heldBlocked) { setHeld(null); setStaged(null); return; }
    let gone = false;
    p.bridge.workRead('held').then((v) => { if (!gone) { setHeld(heldOf(v)); setStaged(stagedOf(v)); } }, () => { if (!gone) { setHeld(null); setStaged(null); } });
    return () => { gone = true; };
    // Read again whenever the owed list is read again, so held research arrives on the same beat as the rest of the inbox.
  }, [p.bridge, heldBlocked, p.conn?.paired, heldAgain, p.owed]);
  // A card the frame opens (from Chat, a notice or a row) takes the detail from the in-place change.
  useEffect(() => { if (opened.card || opened.fetchCard || opened.decision) setPick((k) => (k === CHANGE_SETTING ? null : k)); }, [opened.card, opened.fetchCard, opened.decision]);
  const latest = ordered(inboxRows({ state, cards: p.cards, sources: p.sources, fetches: p.fetches, owed: p.owed, held, staged }), deferred);
  const steady = useSteadyRows(latest, (r) => r.key);
  const drawn = new Set(steady.rows.map((r) => r.key));
  const redNew = latest.filter((r) => !drawn.has(r.key) && r.red).length;
  const active = pick === CHANGE_SETTING ? pick : openedKey(opened, steady.rows) ?? pick;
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
    if (how === 'card') p.openCard?.(r.id, r.mission);
    else if (how === 'fetch') p.openFetch?.(r.id, r.mission);
    else p.openDecision?.(r.id, r.mission);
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
    const from = steady.rows.find((r) => sameCard(r, p.done!) && r.kind !== 'approval')?.key;
    const next = from ? nextAfter(shown, from, steady.gone) : null;
    if (next) open(next);
    else { p.onClear?.(); setPick(null); }
  }, [p.done?.n]);

  if (!state) return <main className="main"><PageHead title="Decisions" /><div className="empty">{NOTHING_YET}</div></main>;
  const rNote = pill === 'ratify' ? ratifyNote(p.bridge?.kind ?? null, p.conn) : null;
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
          {r.project !== undefined && <span className="time">{escapeHidden(projectWords(r.project))}</span>}
          {r.role && <span className="split-who"><Plate info={info} role={r.role} light={light} activity="waiting_approval" size={11} /> {info?.roles[r.role]?.name || r.role} ({r.role})</span>}
          {steady.gone.has(r.key) && <span className="time">No longer waiting: answered or expired.</span>}
          {deferred.includes(r.key) && <span className="time">Deferred</span>}
        </SplitRow>
      ))}
      {p.owedNote && <div className="time">{p.owedNote}</div>}
      {pill === 'ratify' && (
        <>
          {rNote && <RatifyGrantNote note={rNote} />}
          <SplitRow active={active === CHANGE_SETTING} onPick={() => { p.onClear?.(); setPick(CHANGE_SETTING); }} row="setting">
            <span className="row"><span className="tag">RATIFY IN PLACE</span></span>
            <span className="split-title">Change a setting</span>
            <span className="time">The daemon shows the whole change before anything is written.</span>
          </SplitRow>
        </>
      )}
    </div>
  );

  const detail = active === CHANGE_SETTING && p.conn ? <RatifySettings bridge={p.bridge ?? null} conn={p.conn} /> : !sel ? <div className="empty">Choose an item to see what it asks and answer it.</div> : (
    <div className="stack">
      {!p.conn?.paired && <div className="time" role="note">Read-only: pair a key from a terminal to answer.</div>}
      <div className="row">
        <span className={`tag ${sel.tone}`}>{sel.red ? 'RED ACTION · CANNOT BE UNDONE' : sel.tag}</span>
        {sel.red && <span className="rel-time">{expiry(sel)}</span>}
        <span className="push" />
        {!deferred.includes(sel.key) && opensWith(sel) !== 'decision' && <button type="button" className="btn small" title="Moves it to the end of this list; its expiry does not change" onClick={() => setDeferred((d) => [...d, sel.key])}>Defer</button>}
      </div>
      {opensWith(sel) === 'here' ? <HereDetail row={sel} {...p} heldSaid={heldSaid} onHeldDone={(w) => { setHeldSaid(w); setHeldAgain((x) => x + 1); }} /> : p.detail}
      {/* Below the card, so its answer buttons never move when it is deferred. */}
      {deferred.includes(sel.key) && <div className="time">Deferred to the end of your list. {sel.red ? (sel.expires ? `It still ${expiry(sel)}; unanswered, it is denied.` : 'Its expiry is not known; unanswered, it is denied.') : ''}</div>}
    </div>
  );

  return (
    <main className="main inbox">
      <PageHead title="Decisions" sub={`Keyboard inbox · ↑↓ move, one key per answer · j k also move, z snoozes${p.snoozed ? ` · ${p.snoozed} snoozed` : ''}`} right={(
        <div className="segmented" role="group" aria-label="Show">
          {PILLS.map(([k, label]) => <button key={k} type="button" className="seg-btn" aria-pressed={pill === k} onClick={() => { setPill(k); if (k !== 'ratify' && pick === CHANGE_SETTING) setPick(null); }}>{label} ({n(k)})</button>)}
        </div>
      )} />
      <Split label="Waiting on you" list={list} detail={detail} of={JSON.stringify([opened, pick])} />
    </main>
  );
}

/** The detail of a row answered here or elsewhere: an owed item's command or where it is answered; an escalated Council's options and
 * its Follow, which already answers it from the app (spec 138b P2). */
export function HereDetail({ row, state, bridge, conn, send, fixture, onOpenCouncil, heldSaid, onHeldDone }: { row: InboxRow; heldSaid?: string; onHeldDone?: (words: string) => void } & Props) {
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
  // Spec 138b §2.3 C3: held research is ratified (noted, not validated) or discarded here, with `app.pending_ratify` under `review`.
  if (row.kind === 'held' && row.held) {
    return (
      <>
        <div className="muted">Held back from the knowledge base:</div>
        <h2 className="detail-title"><Inert s={row.held.summary || 'Held research'} /></h2>
        <div className="card effects" aria-label="What each answer does">
          <div><strong>If you accept:</strong> {HELD_ACCEPT}</div>
          <div><strong>If you don&apos;t:</strong> {HELD_DECLINE}</div>
        </div>
        {heldSaid && <div className="outcome" role="status"><Inert s={heldSaid} /></div>}
        {bridge && conn ? <HeldRow key={`${row.held.id}:${row.held.hash}`} e={row.held} bridge={bridge} conn={conn} onDone={(w) => onHeldDone?.(w)} /> : null}
      </>
    );
  }
  // Spec 138b §19.9 item 6: a change an agent staged for `/ratify`, read whole, ratified (`review` and `ratify`) or rejected here.
  if (row.kind === 'staged' && row.staged) {
    return (
      <>
        <div className="muted">A change waiting for ratification:</div>
        <h2 className="detail-title"><Inert s={row.staged.summary || row.staged.target} /></h2>
        <div className="card effects" aria-label="What each answer does">
          <div><strong>If you accept:</strong> {STAGED_ACCEPT}</div>
          <div><strong>If you don&apos;t:</strong> {STAGED_DECLINE}</div>
        </div>
        {heldSaid && <div className="outcome" role="status"><Inert s={heldSaid} /></div>}
        {bridge && conn ? <StagedRow key={`${row.staged.id}:${row.staged.hash}`} e={row.staged} bridge={bridge} conn={conn} onDone={(w) => onHeldDone?.(w)} /> : null}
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
      {row.owed?.kind === 'proposal' && <div className="time" role="note">{PROPOSAL_ELSEWHERE}</div>}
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

/** What ratifying held research does and what leaving it does (C3: the entry joins the knowledge base noted, never validated). */
export const HELD_ACCEPT = 'The entry joins the knowledge base, noted, not validated.';
export const HELD_DECLINE = 'It stays held, out of the knowledge base; Discard removes it.';
/** What ratifying a staged change does and what rejecting it does (138b §19.9 item 6; `/ratify`'s own path). */
export const STAGED_ACCEPT = 'The change is pinned in ratified.lock: agents read it from their next task.';
export const STAGED_DECLINE = 'Reject puts the file back as last ratified; leaving it, the change waits and has no effect.';
/** A change staged for `/ratify` drawn from `app.owed_list`'s `proposal` row only: this window shows it whole and answers it when it can
 * read it (`app.pending_list`, `private`) from a daemon that lists it (138b §19.9 item 6); `app.ratify_preview` never answers it. */
export const PROPOSAL_ELSEWHERE = 'This window shows and answers a staged change only with the `private` grant, from a daemon that lists it. Until then it is answered where Details says.';

/** The Ratify tab's note when this window cannot ratify in place, with the one copyable terminal line that grants it. */
function RatifyGrantNote({ note }: { note: { words: string; line: string } }) {
  const [said, setSaid] = useState('');
  const copy = () => { void navigator.clipboard?.writeText(note.line).then(() => setSaid('Copied.'), () => setSaid('It could not be copied: select the line.')); };
  return (
    <div className="card stack" role="note" aria-label="Ratify from this window">
      <div className="rel-time">{note.words}</div>
      {note.line && (
        <div className="mono-box row" style={{ justifyContent: 'space-between' }}>
          <code className="mono copy-line">{note.line}</code>
          <button type="button" className="btn small" onClick={copy}>Copy</button>
        </div>
      )}
      {said && <div className="time" role="status">{said}</div>}
    </div>
  );
}
