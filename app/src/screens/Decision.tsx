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
  ClickGuard, DECISION_KIND, GUARD_MS, NOTE_MAX, NonceQueue, decideArg, decideRefusedOf, decideWords, decidedWords, decisionNonceItem, decisionOf,
  type DecisionView, type Outcome,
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

/** The card as drawn: pure, from its props. Every word that is not inside an `Inert` is this app's. */
export function DecisionBody(p: DecisionBodyProps) {
  const { d } = p;
  const ended = p.outcome?.kind === 'committed' || p.outcome?.kind === 'refused';
  const sending = p.outcome?.kind === 'sending';
  const buttons = !p.cannot && !ended;
  const guard = { 'aria-disabled': !p.armed || sending ? true : undefined, 'data-guard': p.armed ? undefined : 'wait' } as const;
  const by = d.source === 'raised' ? 'written by the agent that raised it' : 'built by the daemon from the digest';
  return (
    <article className={`card answer-card tier-${d.tier === 'red' ? 'red' : 'amber'}`} aria-label="A decision waiting on you">
      <div className="row">
        <span className="chip">{DECISION_KIND[d.kind] ?? 'a decision'}</span>
        {d.tier === 'red' && <span className="chip warn">Red</span>}
        <span className="time mono push"><Inert s={d.id} letters /></span>
      </div>
      <section className="stack" aria-label="The decision">
        <h2 className="caps">The decision, {by}</h2>
        {d.requester && <div className="muted">Raised by <span className="mono"><Inert s={d.requester} letters /></span></div>}
        <div className="args">
          <Written label="Title" s={d.title} />
          <Written label="Summary" s={d.summary} />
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
        <div className="muted hash">bound by hash <span className="mono">{d.payload_blake3}</span></div>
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
              <button type="button" className="btn" {...guard} disabled={sending} onKeyDown={noEnter} onClick={() => p.onChoose(c.id)}>Choose {i + 1}</button>
              <span className="covers mono"><Inert s={c.id} letters /></span>
            </div>
          ))}
          {!p.armed && <span className="sr-only">The buttons take a click in a moment.</span>}
        </div>
      )}
    </article>
  );
}

type Props = {
  bridge: Bridge | null; conn: Conn;
  /** The decision the operator opened, and the mission the window shows. */
  id: string; mission: string;
  onClose: () => void;
};

const now = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

/** The decision the operator opened, read with `app.decision_get`, and its answer. Keyed by the workspace by its parent, so a switch
 * draws a new card and keeps nothing of the last one. */
export function DecisionCard({ bridge, conn, id, mission, onClose }: Props) {
  const [d, setD] = useState<DecisionView | null | 'gone'>(null);
  const [readError, setReadError] = useState('');
  const [note, setNote] = useState('');
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const [, tick] = useState(0);
  const guard = useRef<ClickGuard | null>(null);
  guard.current ??= new ClickGuard(now);
  const inFlight = useRef(false);
  const words = bridge ? privateWords(conn, bridge.kind, 'decision.get', DECISION_PRIVATE) : 'Not connected to the daemon.';

  // Read once when the card is opened, and again only when what it is of changes; what was shown before is cleared first.
  useEffect(() => {
    setD(null); setReadError(''); setOutcome(null); setNote('');
    if (!bridge || words) return;
    let gone = false;
    bridge.decision(id, mission || undefined).then(
      (r) => { if (!gone) setD(decisionOf(r) ?? 'gone'); },
      (e: unknown) => { if (!gone) setReadError(e instanceof Error ? e.message : String(e)); },
    );
    return () => { gone = true; };
  }, [bridge, id, mission, words, conn.paired]);

  const cannot = d && d !== 'gone' ? decideWords(d, conn, bridge?.kind, conn.paired) : '';
  const layout = d && d !== 'gone' ? JSON.stringify([d.id, d.payload_blake3, cannot, outcome?.kind ?? '']) : String(d);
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
    window.addEventListener('resize', moved);
    window.addEventListener('focus', moved);
    document.addEventListener('visibilitychange', moved);
    return () => { window.removeEventListener('resize', moved); window.removeEventListener('focus', moved); document.removeEventListener('visibilitychange', moved); };
  }, []);

  const choose = (choice: string) => {
    if (!bridge || !d || d === 'gone' || !guard.current?.accepts() || !nonce || inFlight.current || outcome?.kind === 'sending') return;
    const arg = decideArg(d, choice, note, nonce);
    if (!arg) return;
    inFlight.current = true;
    setOutcome({ kind: 'sending', decision: 'allow' });
    setNonce(null);
    bridge.decide(arg).then(
      () => { inFlight.current = false; setOutcome({ kind: 'committed', words: decidedWords(d, choice) }); },
      (e: unknown) => { inFlight.current = false; setOutcome(decideRefusedOf(e)); },
    );
  };

  return <DecisionFrame words={words} readError={readError} d={d} cannot={cannot} outcome={outcome} note={note} armed={armed} stale={stale} onNote={setNote} onChoose={choose} onClose={onClose} />;
}

/** The whole card as drawn, pure, from what the view holds: what stands in place of the body (`words`, without `private`), a read that
 * failed (`readError`, the bridge's or the daemon's words, drawn inert), the decision being read, gone, or drawn. */
export function DecisionFrame(p: Omit<DecisionBodyProps, 'd'> & { words: string; readError: string; d: DecisionView | null | 'gone'; onClose: () => void }) {
  const { words, readError, d } = p;
  return (
    <main className="main">
      <div className="head-row">
        <h1 className="title">A decision waiting on you</h1>
        <button type="button" className="btn back" onClick={p.onClose}>Back</button>
      </div>
      {words ? <div className="empty" role="note"><Inert s={words} /></div>
        : readError ? <div className="empty" role="alert"><Inert s={readError} /></div>
        : d === null ? <div className="empty" role="status">Reading the decision.</div>
        : d === 'gone' ? <div className="empty" role="status">This decision is no longer waiting, or this app cannot draw it.</div>
        : <DecisionBody d={d} cannot={p.cannot} outcome={p.outcome} note={p.note} armed={p.armed} stale={p.stale} onNote={p.onNote} onChoose={p.onChoose} />}
    </main>
  );
}
