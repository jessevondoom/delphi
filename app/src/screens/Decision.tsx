// The generic decision card (spec 138b §2.2 P2 items 1-2, rows 19 answer and 33): one open raised decision (a spec, a question, a
// Council's choice, a release, a budget) or the digest's current pick, opened from what the operator owes. It is the only place in the
// window that answers a decision (`bridge.decide`; `test/call-sites.test.ts` finds every call).
//
// The rules it keeps: the body is read with `app.decision_get` under `private`, which starts no brief; every field an agent or the daemon
// wrote is drawn whole, as text with its hidden characters marked (`Inert`), under a label saying who wrote it, and nothing is cut, so the
// act binds what was drawn (AC-24). The buttons are "Choose 1", "Choose 2"…, with the choice's id beside them: no button takes its words
// from the decision. A click counts only with the bridge's nonce for this decision and hash in hand, 500 ms after the card's layout last
// changed; Enter never answers. The card offers only the choices the daemon says the app may send, and says where the rest are answered.
import { Fragment, useEffect, useRef, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import {
  ClickGuard, DECISION_KIND, GUARD_MS, NOTE_MAX, NonceQueue, SNOOZES, choiceForKey, decideArg, decideRefusedOf, decideWords, decidedWords, decisionNonceItem, decisionOf,
  snoozeArg, snoozeWords, snoozedWords, watchMoves, type DecideArg, type DecisionView, type Outcome, type SnoozeArg, type Until,
} from '../card.ts';
import { DECISION_PRIVATE, privateWords } from '../owed.ts';
import type { Conn } from '../types.ts';
import { Inert, noEnter } from './Card.tsx';

export type DecisionBodyProps = {
  d: DecisionView;
  /** What stands between the window and answering (`decideWords`): `''` when nothing does. */
  cannot: string;
  outcome: Outcome | null;
  /** The note the operator typed, for a raised decision. */
  note: string;
  armed: boolean;
  /** The bridge would not issue the decision's nonce: the daemon no longer holds it as drawn, or could not be read. */
  stale?: boolean;
  onNote: (typed: string) => void;
  onChoose: (choice: string) => void;
  /** Spec 138b §19.5 item 4: why this decision cannot be snoozed from here (`snoozeWords`), `''` when it can; whether the menu is open. */
  unsnoozable?: string; menu?: boolean;
  onMenu?: () => void; onSnooze?: (until: Until) => void;
};

/** One field an agent or the daemon wrote, whole, under its label. */
function Written({ label, s }: { label: string; s: string }) {
  if (!s) return null;
  return (
    <div className="arg">
      <div className="arg-name">{label}</div>
      <div className="arg-value said"><Inert s={s} /></div>
    </div>
  );
}

/** The card as drawn: pure, from its props. Every word that is not inside an `Inert` is this app's. Spec 138b §19.5 item 2: the
 * proposer's one line first, then "If you accept" and "If you don't", then the controls, then what happened; ids, the hash and times
 * behind Details. */
export function DecisionBody(p: DecisionBodyProps) {
  const { d } = p;
  const ended = p.outcome?.kind === 'committed' || p.outcome?.kind === 'refused';
  const sending = p.outcome?.kind === 'sending';
  const buttons = !p.cannot && !ended;
  const guard = { 'aria-disabled': !p.armed || sending ? true : undefined, 'data-guard': p.armed ? undefined : 'wait' } as const;
  const by = d.source === 'raised' ? 'written by the agent that raised it' : 'built by the daemon from the digest';
  const line = d.summary || d.title;
  const effects = !!(d.ifAccept || d.ifDecline);
  return (
    <article className={`card answer-card tier-${d.tier === 'red' ? 'red' : 'amber'}`} aria-label="A decision waiting on you">
      <div className="row">
        <span className="chip">{DECISION_KIND[d.kind] ?? 'a decision'}</span>
        {d.tier === 'red' && <span className="chip warn">Red</span>}
      </div>
      <section className="stack" aria-label="The decision">
        <div className="muted">{d.source === 'raised' ? <>Proposed by <Inert s={d.requester || 'an agent'} letters /> ({by}):</> : <>Proposed by the daemon ({by}):</>}</div>
        {line && <h2 className="detail-title said"><Inert s={line} /></h2>}
        {effects && (
          <div className="card effects" aria-label="What each answer does">
            {d.says && <div className="caps">{d.says} (not checked)</div>}
            {d.ifAccept && <div><strong>If you accept:</strong> {d.says ? <span className="said"><Inert s={d.ifAccept} /></span> : d.ifAccept}</div>}
            {d.ifDecline && <div><strong>If you don&apos;t:</strong> {d.says ? <span className="said"><Inert s={d.ifDecline} /></span> : d.ifDecline}</div>}
          </div>
        )}
        <div className="args">
          {d.summary && d.title !== d.summary && <Written label="Title" s={d.title} />}
          {d.changes.map((c, i) => <Written key={i} label={`Change ${i + 1}`} s={c} />)}
          <Written label="Related" s={d.related} />
          <Written label="Items" s={d.items} />
          <Written label="Counts" s={d.evidence} />
        </div>
        {d.recommendation && (
          <div className="stack agent-said" aria-label="The recommendation">
            <div className="caps">Recommended ({by}, not checked): choice {d.choices.findIndex((c) => c.id === d.recommendation!.choice_id) + 1 || '?'}</div>
            {d.recommendation.why && <blockquote className="quoted"><Inert s={d.recommendation.why} /></blockquote>}
          </div>
        )}
      </section>

      <section className="stack" aria-label="The choices">
        <h2 className="caps">The choices ({by})</h2>
        <dl className="card-facts">
          {d.choices.map((c, i) => (
            <Fragment key={c.id}>
              <dt>Choice {i + 1}</dt>
              <dd>
                <Inert s={c.label} />
                {c.reversible ? ' (can be undone)' : ' (cannot be undone)'}
                {!d.offered.includes(c.id) && <span className="muted"> · answered in the console only</span>}
              </dd>
            </Fragment>
          ))}
        </dl>
      </section>

      {p.outcome && p.outcome.kind !== 'sending' && p.outcome.kind !== 'old-daemon' && <div className="outcome" role="status" data-kind={p.outcome.kind}><Inert s={p.outcome.words} /></div>}
      {sending && <div className="outcome" role="status">Sending.</div>}
      {!ended && p.cannot && <div className="empty cannot" role="note">{p.cannot}</div>}
      {buttons && p.stale && <div className="outcome" role="status" data-kind="stale">This decision could not be confirmed with the daemon: it was answered or changed, or the daemon could not be read. Nothing was sent. Go back and open it again.</div>}
      {buttons && (
        <div className="answers" role="group" aria-label="Answer">
          {d.act === 'resolve' && (
            <label className="reason">
              <span className="caps">Your note (optional, sent with the choice; at most {NOTE_MAX} characters)</span>
              <input type="text" maxLength={NOTE_MAX} value={p.note} onChange={(e) => p.onNote(e.target.value)} onKeyDown={noEnter} disabled={sending} />
            </label>
          )}
          {d.choices.map((c, i) => d.offered.includes(c.id) && (
            <div key={c.id} className="answer">
              <button type="button" className="btn" {...guard} disabled={sending} onKeyDown={noEnter} onClick={() => p.onChoose(c.id)} aria-keyshortcuts={i < 9 ? String(i + 1) : undefined}>Choose {i + 1}</button>
              {i < 9 && <span className="kbd-hint">{i + 1}</span>}
            </div>
          ))}
          {!p.unsnoozable && p.onSnooze && (
            <div className="answer snooze">
              <button type="button" className="btn" {...guard} disabled={sending} aria-expanded={!!p.menu} aria-keyshortcuts="z" onKeyDown={noEnter} onClick={p.onMenu}>Snooze</button>
              <span className="kbd-hint">z</span>
              {p.menu && (
                <div className="snooze-menu" role="menu" aria-label="Snooze until">
                  {SNOOZES.map(([u, label, key]) => (
                    <button key={u} type="button" role="menuitem" className="btn small" {...guard} disabled={sending} aria-keyshortcuts={key} onKeyDown={noEnter} onClick={() => p.onSnooze?.(u)}>{label} <span className="kbd-hint">{key}</span></button>
                  ))}
                </div>
              )}
            </div>
          )}
          {!p.armed && <span className="sr-only">The buttons take a click in a moment.</span>}
        </div>
      )}
      {!ended && p.unsnoozable && d.tier === 'red' && <div className="time" role="note">{p.unsnoozable}</div>}

      <details className="details">
        <summary>Details</summary>
        <dl className="card-facts">
          <dt>Id</dt><dd className="mono"><Inert s={d.id} letters /></dd>
          {d.requester && <><dt>Raised by</dt><dd className="mono"><Inert s={d.requester} letters /></dd></>}
          {d.raised_at && <><dt>Raised at</dt><dd className="mono"><Inert s={d.raised_at} letters /></dd></>}
          <dt>Bound by hash</dt><dd className="mono hash">{d.payload_blake3}</dd>
          {d.choices.map((c, i) => <Fragment key={c.id}><dt>Choice {i + 1} id</dt><dd className="mono covers"><Inert s={c.id} letters /></dd></Fragment>)}
          {buttons && p.unsnoozable && d.tier !== 'red' ? <><dt>Snooze</dt><dd>{p.unsnoozable}</dd></> : null}
        </dl>
      </details>
    </article>
  );
}

type Props = {
  bridge: Bridge | null; conn: Conn;
  /** The decision the operator opened, and the mission the window shows. */
  id: string; mission: string;
  onClose: () => void;
  /** Spec 138b §19.5 item 1: this window answered or snoozed the decision; the inbox opens the next item. `words`: what happened. */
  onDone?: (id: string, words: string) => void;
};

/** Whether a key press came from a text field, where a key is typing and never an answer or a move. */
export const fromField = (t: EventTarget | null): boolean => {
  const el = t as { tagName?: string; isContentEditable?: boolean } | null;
  return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable === true);
};

const now = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

/** The decision the operator opened, read with `app.decision_get`, and its answer. Keyed by the workspace by its parent, so a switch
 * draws a new card and keeps nothing of the last one. */
export function DecisionCard({ bridge, conn, id, mission, onClose, onDone }: Props) {
  const [d, setD] = useState<DecisionView | null | 'gone'>(null);
  const [readError, setReadError] = useState('');
  const [note, setNote] = useState('');
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const [menu, setMenu] = useState(false);
  const [, tick] = useState(0);
  const guard = useRef<ClickGuard | null>(null);
  guard.current ??= new ClickGuard(now);
  const inFlight = useRef(false);
  const words = bridge ? privateWords(conn, bridge.kind, 'decision.get', DECISION_PRIVATE) : 'Not connected to the daemon.';

  // Read once when the card is opened, and again only when what it is of changes; what was shown before is cleared first.
  useEffect(() => {
    setD(null); setReadError(''); setOutcome(null); setNote(''); setMenu(false);
    if (!bridge || words) return;
    let gone = false;
    bridge.decision(id, mission || undefined).then(
      (r) => { if (!gone) setD(decisionOf(r) ?? 'gone'); },
      (e: unknown) => { if (!gone) setReadError(e instanceof Error ? e.message : String(e)); },
    );
    return () => { gone = true; };
  }, [bridge, id, mission, words, conn.paired]);

  const cannot = d && d !== 'gone' ? decideWords(d, conn, bridge?.kind, conn.paired) : '';
  const unsnoozable = d && d !== 'gone' ? snoozeWords(d, conn, bridge?.kind) : '';
  // The menu's opening is a layout change: the guard waits again, so a key or click that opens it cannot also pick a snooze.
  const layout = d && d !== 'gone' ? JSON.stringify([d.id, d.payload_blake3, cannot, outcome?.kind ?? '', menu]) : String(d);
  guard.current.relayout(layout);
  const [nonce, setNonce] = useState<string | null>(null);
  const [stale, setStale] = useState(false);
  const [shift, setShift] = useState(0);
  const issued = useRef<string | null>(null);
  const queue = useRef<NonceQueue | null>(null);
  queue.current ??= new NonceQueue();
  const actable = !!bridge && !!d && d !== 'gone' && !cannot && outcome?.kind !== 'committed' && outcome?.kind !== 'refused' && outcome?.kind !== 'sending';
  useEffect(() => {
    const q = queue.current;
    if (!actable || !bridge || !d || !q) return;
    const item = decisionNonceItem(d);
    setNonce(null);
    const ask = () => (issued.current !== d.id ? bridge.nonce(item) : bridge.guardRearm(item).catch(() => bridge.nonce(item)));
    q.ask(ask, (n) => {
      if (n) { issued.current = d.id; guard.current?.moved(); }
      setNonce(n);
      setStale(!n);
    });
    return () => q.cancel();
  }, [layout, actable, shift]);
  const armed = guard.current.accepts() && !!nonce;
  useEffect(() => {
    if (armed) return;
    const t = setTimeout(() => tick((n) => n + 1), Math.max(GUARD_MS, guard.current?.wait() ?? GUARD_MS));
    return () => clearTimeout(t);
  }, [layout, armed, nonce, shift]);
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const moved = () => { guard.current?.moved(); setShift((n) => n + 1); };
    return watchMoves(moved, { win: window, doc: document, onMove: bridge?.onMove ? (f) => bridge.onMove!(f) : undefined });
  }, [bridge]);

  // The one place the decision is sent: an answer or a snooze, each built after the guard and the nonce were checked.
  const act = (arg: DecideArg | SnoozeArg, words: string) => {
    if (!bridge || !d || d === 'gone') return;
    inFlight.current = true;
    setOutcome({ kind: 'sending', decision: 'allow' });
    setNonce(null);
    setMenu(false);
    bridge.decide(arg).then(
      () => { inFlight.current = false; setOutcome({ kind: 'committed', words }); onDone?.(d.id, words); },
      (e: unknown) => { inFlight.current = false; setOutcome(decideRefusedOf(e)); },
    );
  };
  const choose = (choice: string) => {
    if (!bridge || !d || d === 'gone' || !guard.current?.accepts() || !nonce || inFlight.current || outcome?.kind === 'sending') return;
    const arg = decideArg(d, choice, note, nonce);
    if (!arg) return;
    act(arg, decidedWords(d, choice));
  };

  // Spec 138b §19.5 item 4: a snooze, on the same terms as an answer (the guard, the decision's nonce, one in flight).
  const snooze = (until: Until) => {
    if (!bridge || !d || d === 'gone' || unsnoozable || !guard.current?.accepts() || !nonce || inFlight.current || outcome?.kind === 'sending') return;
    const arg = snoozeArg(d, until, nonce);
    if (!arg) return;
    act(arg, snoozedWords(until));
  };

  // Spec 138b §19.5 item 1: one key per answer. `1`-`9` choose, `z` opens the snooze menu, and in it `l`, `t` or `b` picks; Escape
  // closes it. A key counts on the same terms as a click (`choose` and `snooze` check the guard and the nonce); Enter never answers,
  // and nothing typed in a text field is a key.
  const keys = useRef<(e: KeyboardEvent) => void>(() => {});
  keys.current = (e: KeyboardEvent) => {
    if (fromField(e.target) || !d || d === 'gone' || cannot) return;
    if (menu) {
      if (e.key === 'Escape') { setMenu(false); return; }
      const pick = SNOOZES.find(([, , k]) => k === e.key);
      if (pick && !e.metaKey && !e.ctrlKey && !e.altKey && !e.repeat) { e.preventDefault(); snooze(pick[0]); }
      return;
    }
    if (e.key === 'z' && !unsnoozable && !e.metaKey && !e.ctrlKey && !e.altKey && !e.repeat) { e.preventDefault(); setMenu(true); return; }
    const choice = choiceForKey(d, e);
    if (choice) { e.preventDefault(); choose(choice); }
  };
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const on = (e: KeyboardEvent) => keys.current(e);
    window.addEventListener('keydown', on);
    return () => window.removeEventListener('keydown', on);
  }, []);

  return <DecisionFrame words={words} readError={readError} d={d} cannot={cannot} outcome={outcome} note={note} armed={armed} stale={stale} onNote={setNote} onChoose={choose} onClose={onClose}
    unsnoozable={unsnoozable} menu={menu} onMenu={() => setMenu((m) => !m)} onSnooze={snooze} />;
}

/** The whole card as drawn, pure, from what the view holds: what stands in place of the body (`words`, without `private`), a read that
 * failed (`readError`, the bridge's or the daemon's words, drawn inert), the decision being read, gone, or drawn. */
export function DecisionFrame(p: Omit<DecisionBodyProps, 'd'> & { words: string; readError: string; d: DecisionView | null | 'gone'; onClose: () => void }) {
  const { words, readError, d } = p;
  return (
    <div className="card-view">
      <div className="head-row">
        <h1 className="title">A decision waiting on you</h1>
        <button type="button" className="btn back" onClick={p.onClose}>Back</button>
      </div>
      {words ? <div className="empty" role="note"><Inert s={words} /></div>
        : readError ? <div className="empty" role="alert"><Inert s={readError} /></div>
        : d === null ? <div className="empty" role="status">Reading the decision.</div>
        : d === 'gone' ? <div className="empty" role="status">This decision is no longer waiting, or this app cannot draw it.</div>
        : <DecisionBody d={d} cannot={p.cannot} outcome={p.outcome} note={p.note} armed={p.armed} stale={p.stale} onNote={p.onNote} onChoose={p.onChoose}
          unsnoozable={p.unsnoozable} menu={p.menu} onMenu={p.onMenu} onSnooze={p.onSnooze} />}
    </div>
  );
}
