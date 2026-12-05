// The card view (spec 138a §2.2, slice A2): one card waiting on the operator, drawn from the daemon's fields, answered with one
// click. It is the only place in the window that sends an answer (`bridge.answer`; `test/call-sites.test.ts` finds every call).
//
// The rules it keeps (AC-5): every string on it that the operator did not type is a text node, with its whitespace, line ends and
// hidden characters drawn as marks; an argument the hash covers is never shortened silently; the agent's own words sit under the
// daemon-built action, labelled. The answer buttons ignore input for 500 ms after the card is drawn and after its layout changes;
// the card never opens itself (the operator opens it) and nothing has the keyboard focus when it opens. Against a daemon without
// `app.approval_resolve` it says the daemon must be updated and shows no buttons. Under reduce motion its deadline is a time alone.
import { useEffect, useMemo, useRef, useState } from 'react';
import { Agent } from '../Badge.tsx';
import type { Bridge } from '../bridge.ts';
import {
  ClickGuard, DECISION_LABEL, GUARD_MS, REASON_MAX, ability, abilityWords, answerArg, answeredElsewhere, cardsOf, deadlineOf, deadlineWords, fieldsOf,
  offered, outcomeOf, raisedAt, raisedWords, refusedOf, stillMotion, type Ability, type Card, type Decision, type Outcome,
} from '../card.ts';
import { cut, hiddenWords, visible } from '../inert.ts';
import type { Conn, Envelope, Info, OState } from '../types.ts';
import { clock } from '../view.ts';

/** Text the operator did not type: its pieces as text nodes, its marks drawn apart so no text can pass for one. */
export function Inert({ s }: { s: string }) {
  return <>{visible(s).map((p, i) => (p.t === 'text' ? <span key={i}>{p.s}</span> : <span key={i} className="ws-mark" title={p.title}>{p.s}</span>))}</>;
}

/** One argument the hash covers: whole, or cut with its head, its tail and how much is hidden, and "Show all". */
export function Field({ name, value, open, onShowAll }: { name: string; value: string; open: boolean; onShowAll: () => void }) {
  const c = cut(value);
  return (
    <div className="arg">
      <div className="arg-name"><Inert s={name} /></div>
      {!c || open ? (
        <div className="arg-value"><Inert s={value} /></div>
      ) : (
        <div className="arg-value">
          <Inert s={c.head} />
          <span className="arg-cut" role="note">[… {hiddenWords(c.hidden)} …]</span>
          <Inert s={c.tail} />
          <button type="button" className="btn small" onClick={onShowAll}>Show all ({Array.from(value).length.toLocaleString('en')} characters)</button>
        </div>
      )}
    </div>
  );
}

export type BodyProps = {
  card: Card; info: Info | null; light: boolean;
  /** When the card's deadline is, and now; under `still` the deadline is a time alone. */
  deadline: number; now: number; still: boolean;
  can: Ability; keyName?: string | null;
  outcome: Outcome | null;
  /** Answered elsewhere (an `approval.resolved` the window saw), when it was. */
  elsewhere: { by: string; resolution: string } | null;
  open: Record<string, boolean>;
  reason: string;
  /** Whether a click counts yet (the guard). The buttons say so while it does not. */
  armed: boolean;
  onShowAll: (field: string) => void;
  onReason: (typed: string) => void;
  onAnswer: (d: Decision) => void;
};

/** The card as drawn: pure, from its props. */
export function CardBody(p: BodyProps) {
  const { card } = p;
  const answers = offered(card);
  const ended = p.outcome?.kind === 'committed' || (p.outcome?.kind === 'refused') || !!p.elsewhere;
  const can = p.outcome?.kind === 'old-daemon' ? 'old-daemon' : p.can;
  const buttons = can === 'answer' && !ended;
  const sending = p.outcome?.kind === 'sending';
  const guard = { 'aria-disabled': !p.armed || sending ? true : undefined, 'data-guard': p.armed ? undefined : 'wait' } as const;
  return (
    <article className={`card answer-card tier-${card.tier === 'red' ? 'red' : 'amber'}`} aria-label="A card waiting on you">
      <div className="row">
        <Agent info={p.info} role={card.role} light={p.light} activity="waiting_approval" />
        <span className={card.tier === 'red' ? 'chip warn' : 'chip'}>{card.tier === 'red' ? 'Red' : card.tier === 'amber' ? 'Amber' : <Inert s={card.tier} />}</span>
        <span className="time push" data-still={p.still ? 'yes' : undefined}>{deadlineWords(p.deadline, p.now, p.still, (ms) => clock(ms))}</span>
      </div>
      <div className="muted card-why">{raisedWords(card)}</div>

      <section className="stack" aria-label="The action">
        <h2 className="caps">The action, as the daemon built it</h2>
        <dl className="card-facts">
          <dt>Tool</dt><dd className="mono"><Inert s={card.tool} /></dd>
          <dt>Task</dt><dd className="mono"><Inert s={card.task_id} /></dd>
          <dt>Card</dt><dd className="mono"><Inert s={card.approval_id} /></dd>
        </dl>
        <div className="caps">The exact arguments the answer is bound to</div>
        <div className="args code">
          {fieldsOf(card.payload).map((f) => <Field key={f.name} name={f.name} value={f.value} open={!!p.open[f.name]} onShowAll={() => p.onShowAll(f.name)} />)}
        </div>
        <div className="muted hash">bound by hash <span className="mono">{card.payload_blake3}</span></div>
      </section>

      {card.summary && (
        <section className="stack agent-said" aria-label="The agent's description">
          <div className="caps">Agent's description (written by the agent, not checked)</div>
          <blockquote className="quoted"><Inert s={card.summary} /></blockquote>
        </section>
      )}

      {p.elsewhere && <div className="outcome" role="status">Answered elsewhere: <Inert s={p.elsewhere.resolution} />, by <Inert s={p.elsewhere.by} />.</div>}
      {p.outcome && p.outcome.kind !== 'sending' && p.outcome.kind !== 'old-daemon' && <div className="outcome" role="status" data-kind={p.outcome.kind}><Inert s={p.outcome.words} /></div>}
      {sending && <div className="outcome" role="status">Sending {DECISION_LABEL[(p.outcome as { decision: Decision }).decision]}.</div>}

      {!ended && !buttons && <div className="empty cannot" role="note">{abilityWords(can, p.keyName)}</div>}
      {buttons && (
        <div className="answers" role="group" aria-label="Answer">
          {answers.filter((d) => d !== 'deny').map((d) => (
            <div key={d} className="answer">
              <button type="button" className="btn" {...guard} disabled={sending} onClick={() => p.onAnswer(d)}>{DECISION_LABEL[d]}</button>
              {d !== 'allow' && <span className="covers">{d === 'allow_similar' ? 'for the rest of this task, it allows: ' : 'until the daemon stops, it allows: '}<span className="mono"><Inert s={card.pattern} /></span></span>}
            </div>
          ))}
          <div className="answer deny">
            <label className="reason">
              <span className="caps">Reason (optional, sent with Deny)</span>
              <input type="text" maxLength={REASON_MAX} value={p.reason} onChange={(e) => p.onReason(e.target.value)} disabled={sending} />
            </label>
            <button type="button" className="btn" {...guard} disabled={sending} onClick={() => p.onAnswer('deny')}>{DECISION_LABEL.deny}</button>
          </div>
          {!p.armed && <span className="sr-only">The buttons take a click in a moment.</span>}
        </div>
      )}
    </article>
  );
}

type Props = {
  bridge: Bridge | null; info: Info | null; conn: Conn; state: OState | null; events: Envelope[]; light: boolean;
  /** The card the operator opened. */
  id: string;
  /** The daemon answered an answer as a daemon without `app.approval_resolve` would: every card says so from then on. */
  oldDaemon: boolean; onOldDaemon: () => void;
  onClose: () => void;
};

const now = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

/** The card the operator opened, read from `approval.list`, and its answer. */
export function CardView({ bridge, info, conn, state, events, light, id, oldDaemon, onOldDaemon, onClose }: Props) {
  const [card, setCard] = useState<Card | null | 'gone'>(null);
  const [readError, setReadError] = useState('');
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [reason, setReason] = useState('');
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const [, tick] = useState(0);
  const guard = useRef<ClickGuard | null>(null);
  guard.current ??= new ClickGuard(now);

  // Read once when the card is opened. A card that changes or goes is not redrawn as another: the reply to an answer, or the
  // event that it was answered elsewhere, says what happened.
  useEffect(() => {
    if (!bridge) return;
    let gone = false;
    bridge.approvals().then(
      (list) => { if (!gone) setCard(cardsOf(list).find((c) => c.approval_id === id) ?? 'gone'); },
      (e: unknown) => { if (!gone) setReadError(e instanceof Error ? e.message : String(e)); },
    );
    return () => { gone = true; };
  }, [bridge, id]);

  // Answered elsewhere: an `approval.resolved` for this card that is not this window's own answer arriving before its reply.
  const elsewhere = useMemo(() => {
    if (outcome?.kind === 'committed') return null;
    const seen = answeredElsewhere(events, id);
    return seen && outcome?.kind === 'sending' && conn.paired && seen.by === `app:${conn.paired}` ? null : seen;
  }, [events, id, outcome, conn.paired]);
  const still = stillMotion(info?.reduce_motion, typeof window !== 'undefined' ? window.matchMedia?.bind(window) : undefined);
  const can = ability(conn, bridge?.kind, oldDaemon);

  // What the card's layout is: when it changes, the buttons wait again (AC-5).
  const layout = card && card !== 'gone' ? JSON.stringify([card.approval_id, card.payload_blake3, offered(card), can, outcome?.kind ?? '', !!elsewhere, Object.keys(open).filter((k) => open[k]).sort()]) : String(card);
  guard.current.relayout(layout);
  const armed = guard.current.accepts();
  useEffect(() => {
    if (armed) return;
    const t = setTimeout(() => tick((n) => n + 1), Math.max(GUARD_MS, guard.current?.wait() ?? GUARD_MS));
    return () => clearTimeout(t);
  }, [layout, armed]);
  // The window resized: the card moved under the pointer, so the buttons wait again.
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const moved = () => { guard.current?.moved(); tick((n) => n + 1); };
    window.addEventListener('resize', moved);
    return () => window.removeEventListener('resize', moved);
  }, []);
  // The time left, once a second, only when motion is allowed (AC-9).
  useEffect(() => {
    if (still) return;
    const t = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(t);
  }, [still]);

  const send = (d: Decision) => {
    if (!bridge || !card || card === 'gone' || !guard.current?.accepts() || outcome?.kind === 'sending') return;
    setOutcome({ kind: 'sending', decision: d });
    bridge.answer(answerArg(card, d, reason)).then(
      (reply) => setOutcome(outcomeOf(reply, d)),
      (e: unknown) => { const o = refusedOf(e); if (o.kind === 'old-daemon') onOldDaemon(); setOutcome(o); },
    );
  };

  return (
    <main className="main">
      <div className="head-row">
        <h1 className="title">A card waiting on you</h1>
        <button type="button" className="btn back" onClick={onClose}>Back</button>
      </div>
      {readError ? <div className="empty" role="alert"><Inert s={readError} /></div>
        : card === null ? <div className="empty" role="status">Reading the card.</div>
        : card === 'gone' ? <div className="empty" role="status">{elsewhere ? <>This card was answered elsewhere: <Inert s={elsewhere.resolution} />, by <Inert s={elsewhere.by} />.</> : 'This card is no longer waiting: it expired or was answered.'}</div>
        : (
          <CardBody card={card} info={info} light={light} deadline={deadlineOf(raisedAt(id, state, events), card)} now={Date.now()} still={still} can={can} keyName={conn.paired}
            outcome={outcome} elsewhere={elsewhere} open={open} reason={reason} armed={armed}
            onShowAll={(f) => setOpen((o) => ({ ...o, [f]: true }))} onReason={setReason} onAnswer={send} />
        )}
    </main>
  );
}
