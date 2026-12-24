// The card view (spec 138a §2.2, slice A2): one card waiting on the operator, drawn from the daemon's fields, answered with one
// click. It is the only place in the window that sends an answer (`bridge.answer`; `test/call-sites.test.ts` finds every call).
//
// The rules it keeps (AC-5): every string on it that the operator did not type is a text node, with its whitespace, line ends and
// hidden characters drawn as marks; an argument the hash covers is never shortened silently; the agent's own words sit under the
// daemon-built action, labelled. The answer buttons ignore input for 500 ms after the card is drawn and after its layout changes;
// the card never opens itself (the operator opens it) and nothing has the keyboard focus when it opens. Against a daemon without
// `app.approval_resolve` it says the daemon must be updated and shows no buttons. Under reduce motion its deadline is a time alone.
import { Fragment, useEffect, useMemo, useRef, useState } from 'react';
import { Agent } from '../Badge.tsx';
import type { Bridge } from '../bridge.ts';
import {
  ClickGuard, DECISION_LABEL, GUARD_MS, REASON_MAX, ability, abilityWords, answerArg, answeredElsewhere, cardFields, cardsOf, coversWords, deadlineOf, launchShown, sourceLabel,
  deadlineWords, NonceQueue, nonceItem, offered, outcomeOf, projectWords, raisedAt, raisedWords, refusedOf, watchMoves, type Ability, type Card, type Decision, type Outcome,
  SOURCE_CHOICES, SOURCE_COUNTS, SOURCE_LABEL, SOURCE_SCOPE, sourceAnswerArg, sourceCardsOf, sourceConfirm, sourceNonceItem, sourceOutcomeOf, sourceRefusedOf,
  type SourceCard, type SourceChoice, type SourceKind, type SourceOutcome,
  FETCH_CHOICES, FETCH_LABEL, FETCH_MARK_WORDS, FETCH_SUMMARY, FETCH_TYPE_WORDS, fetchAnswerArg, fetchConfirm, fetchNonceItem, fetchOutcomeOf, fetchRefusedOf,
  fetchRequestListed, fetchRequestsOf, sameCard, tickedOf, type FetchCard, type FetchChoice, type FetchOutcome,
  CLAIM_TEXT_MAX, CLAIMS_SHOWN_MAX, claimStatusWords, claimsOf, claimsRefusedOf, type ClaimsPage,
} from '../card.ts';
import type { BlockedList } from '../blocked.ts';
import { MarkFor, NoticeFor, useBlocked } from '../BlockedMark.tsx';
import { SUMMARY_HEAD, SUMMARY_MAX, SUMMARY_TAIL, addressShown, cut, hiddenWords, hostShown, visible } from '../inert.ts';
import { useStill } from '../still.ts';
import type { Conn, Envelope, Info, OState, Placed } from '../types.ts';
import { clock } from '../view.ts';

/**
 * Text the operator did not type: its pieces as text nodes, its marks drawn apart so no text can pass for one. A whitespace mark
 * is drawn by the style sheet from `data-mark` while the real whitespace stays in the page unseen, so a copy holds the field as
 * it is. `letters`: mark every letter or digit outside ASCII with its code point (the tool, the pattern, the arguments).
 */
/** The project a card is of, in every card's facts (spec 138b §21.2 item 5); nothing from a daemon that does not say. */
function ProjectFact({ project }: Placed) {
  return project === undefined ? null : <><dt>Project</dt><dd><Inert s={projectWords(project)} letters /></dd></>;
}

export function Inert({ s, letters, host }: { s: string; letters?: boolean; host?: boolean }) {
  return (
    <>
      {visible(s, { letters, host }).map((p, i) => {
        switch (p.t) {
          case 'text': return <span key={i}>{p.s}</span>;
          case 'ws': return <span key={i} className="ws-mark" data-mark={p.mark} title={p.title}><span className="ws-real">{p.real}</span></span>;
          case 'esc': return <span key={i} className="esc-mark" title={p.title}>{p.s}</span>;
          default: return <span key={i} className="letter-mark" data-code={p.code} title={p.title}>{p.s}</span>;
        }
      })}
    </>
  );
}

/** Text cut for length: its head, "[… N characters hidden …]", its tail and "Show all"; whole when short or opened. */
function Cuttable({ value, open, onShowAll, letters, max, head, tail }: { value: string; open: boolean; onShowAll: () => void; letters?: boolean; max?: number; head?: number; tail?: number }) {
  const c = cut(value, max, head, tail);
  if (!c || open) return <Inert s={value} letters={letters} />;
  return (
    <>
      <Inert s={c.head} letters={letters} />
      <span className="arg-cut" role="note">[… {hiddenWords(c.hidden)} …]</span>
      <Inert s={c.tail} letters={letters} />
      <button type="button" className="btn small" onClick={onShowAll}>Show all ({Array.from(value).length.toLocaleString('en')} characters)</button>
    </>
  );
}

/** One argument the hash covers: whole, or cut with its head, its tail and how much is hidden, and "Show all". */
export function Field({ name, value, approx, open, onShowAll }: { name: string; value: string; approx?: boolean; open: boolean; onShowAll: () => void }) {
  return (
    <div className="arg">
      <div className="arg-name"><Inert s={name} letters /></div>
      <div className="arg-value"><Cuttable value={value} open={open} onShowAll={onShowAll} letters /></div>
      {approx && <div className="arg-cut" role="note">holds a number this window may not show to the last digit: the hash covers the daemon's digits</div>}
    </div>
  );
}

/** The `open` key of the agent's description, beside the argument names. */
const SUMMARY_KEY = '\u0000summary';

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
  /** `trusted`: the click's `isTrusted`; a press the page made up is not one (spec 058 §24.14 E3-6 item 3). */
  onAnswer: (d: Decision, trusted: boolean) => void;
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
          <dt>Tool</dt><dd className="mono"><Inert s={card.tool} letters /></dd>
          <dt>Task</dt><dd className="mono"><Inert s={card.task_id} letters /></dd>
          <dt>Card</dt><dd className="mono"><Inert s={card.approval_id} letters /></dd>
          <ProjectFact project={card.project} />
        </dl>
        <div className="caps">The exact arguments the answer is bound to</div>
        <div className="args code">
          {cardFields(card).map((f) => <Field key={f.name} name={f.name} value={f.value} approx={f.approx} open={!!p.open[f.name]} onShowAll={() => p.onShowAll(f.name)} />)}
        </div>
        <div className="muted hash">bound by hash <span className="mono">{card.payload_blake3}</span></div>
      </section>

      {/* A launch card's grants and sources, before the answer (spec 058 §24.20.2 item 4): Delphi's labels, the source's words inert inside them. */}
      {(() => {
        const shown = launchShown(card);
        if (!shown) return null;
        return (
          <section className="stack launch-shown" aria-label="What this launch needs and read">
            {shown.grants.length > 0 && (
              <div>
                <h2 className="caps">Grants that need this card</h2>
                <ul className="launch-grants">
                  {shown.grants.map((g, i) => <li key={i}><span className="mono"><Inert s={g.grant} letters /></span> — <Inert s={g.why} /></li>)}
                </ul>
              </div>
            )}
            {shown.sources.length > 0 && (
              <div>
                <h2 className="caps">Read below the acting threshold (untrusted: the source's own words, shown to you only)</h2>
                <ul className="launch-sources">
                  {shown.sources.map((s, i) => (
                    <li key={i}>{s.name === null ? <span className="muted">(no readable name)</span> : <>‹<Inert s={sourceLabel(s.name)} />›</>} <span className="chip">untrusted · <Inert s={s.tier} /></span> <span className="mono"><Inert s={s.id} letters /></span></li>
                  ))}
                </ul>
              </div>
            )}
          </section>
        );
      })()}

      {/* Under the daemon-built action (§2.2 item 1), cut short so the action stays beside the buttons. */}
      {card.summary && (
        <section className="stack agent-said" aria-label="The agent's description">
          <div className="caps">Agent's description (written by the agent, not checked)</div>
          <blockquote className="quoted">
            <Cuttable value={card.summary} open={!!p.open[SUMMARY_KEY]} onShowAll={() => p.onShowAll(SUMMARY_KEY)} max={SUMMARY_MAX} head={SUMMARY_HEAD} tail={SUMMARY_TAIL} />
          </blockquote>
        </section>
      )}

      {p.elsewhere && <div className="outcome" role="status">Answered elsewhere: <Inert s={p.elsewhere.resolution} />, by <Inert s={p.elsewhere.by} />.</div>}
      {p.outcome && p.outcome.kind !== 'sending' && p.outcome.kind !== 'old-daemon' && <div className="outcome" role="status" data-kind={p.outcome.kind}><Inert s={p.outcome.words} /></div>}
      {sending && <div className="outcome" role="status">Sending {DECISION_LABEL[(p.outcome as { decision: Decision }).decision]}.</div>}

      {!ended && !buttons && <div className="empty cannot" role="note">{abilityWords(can, p.keyName)}</div>}
      {buttons && (
        <div className="answers" role="group" aria-label="Answer">
          {answers.filter((d) => d !== 'deny').map((d) => {
            const covers = d === 'allow' ? null : coversWords(card, d);
            return (
              <div key={d} className="answer">
                <button type="button" className="btn" {...guard} disabled={sending} onClick={(e) => p.onAnswer(d, e.isTrusted)}>{DECISION_LABEL[d]}</button>
                {covers && <span className="covers">{covers.lead}<span className="mono"><Inert s={card.pattern} letters /></span>{covers.tail}</span>}
              </div>
            );
          })}
          <div className="answer deny">
            <label className="reason">
              <span className="caps">Reason (optional, sent with Deny)</span>
              <input type="text" maxLength={REASON_MAX} value={p.reason} onChange={(e) => p.onReason(e.target.value)} disabled={sending} />
            </label>
            <button type="button" className="btn" {...guard} disabled={sending} onClick={(e) => p.onAnswer('deny', e.isTrusted)}>{DECISION_LABEL.deny}</button>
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
  // One answer at a time: set before the call, so a second click in the same frame sends nothing.
  const inFlight = useRef(false);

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
  // The window's own value (`still.ts`): it can change while the card is open, and the card follows it.
  const still = useStill();
  const can = ability(conn, bridge?.kind, oldDaemon);

  // What the card's layout is: when it changes, the buttons wait again (AC-5).
  const layout = card && card !== 'gone' ? JSON.stringify([card.approval_id, card.payload_blake3, offered(card), can, outcome?.kind ?? '', !!elsewhere, Object.keys(open).filter((k) => open[k]).sort()]) : String(card);
  guard.current.relayout(layout);
  // The card's nonce (spec 138b §2.5 H2): asked for when the card is drawn with its buttons, and re-armed (`guardRearm`) on every
  // layout change and every move, so the bridge's own 500 ms starts again where this view cannot shorten it. Never while an answer
  // is on its way: that answer spends the nonce it carries. A click counts only with a nonce in hand. The requests go one at a time
  // through `NonceQueue`, and only the newest one's nonce is kept.
  const [nonce, setNonce] = useState<string | null>(null);
  const [shift, setShift] = useState(0);
  const issued = useRef<string | null>(null);
  const queue = useRef<NonceQueue | null>(null);
  queue.current ??= new NonceQueue();
  const actable = !!bridge && !!card && card !== 'gone' && can === 'answer' && !elsewhere && outcome?.kind !== 'committed' && outcome?.kind !== 'refused' && outcome?.kind !== 'sending';
  useEffect(() => {
    const q = queue.current;
    if (!actable || !bridge || !card || !q) return;
    const item = nonceItem(card);
    setNonce(null);
    const ask = () => (issued.current !== card.approval_id ? bridge.nonce(item) : bridge.guardRearm(item).catch(() => bridge.nonce(item)));
    q.ask(ask, (n) => {
      if (n) { issued.current = card.approval_id; guard.current?.moved(); }
      setNonce(n);
    });
    return () => q.cancel();
  }, [layout, actable, shift]);
  const armed = guard.current.accepts() && !!nonce;
  useEffect(() => {
    if (armed) return;
    const t = setTimeout(() => tick((n) => n + 1), Math.max(GUARD_MS, guard.current?.wait() ?? GUARD_MS));
    return () => clearTimeout(t);
  }, [layout, armed, nonce, shift]);
  // The window resized, came back into focus or into view, or moved (a drag from the title bar, spec 138a-A1): what is under the
  // pointer may have moved, so the buttons wait again.
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const moved = () => { guard.current?.moved(); setShift((n) => n + 1); };
    return watchMoves(moved, { win: window, doc: document, onMove: bridge?.onMove ? (f) => bridge.onMove!(f) : undefined });
  }, [bridge]);
  // The time left, once a second, only when motion is allowed (AC-9).
  useEffect(() => {
    if (still) return;
    const t = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(t);
  }, [still]);

  const send = (d: Decision, trusted = false) => {
    if (!bridge || !card || card === 'gone' || !guard.current?.accepts() || !nonce || inFlight.current || outcome?.kind === 'sending') return;
    inFlight.current = true;
    setOutcome({ kind: 'sending', decision: d });
    setNonce(null);
    bridge.answer(answerArg(card, d, reason, nonce, trusted)).then(
      (reply) => { inFlight.current = false; setOutcome(outcomeOf(reply, d)); },
      (e: unknown) => { inFlight.current = false; const o = refusedOf(e); if (o.kind === 'old-daemon') onOldDaemon(); setOutcome(o); },
    );
  };

  return (
    <div className="card-view">
      <div className="head-row">
        <h1 className="title">A card waiting on you</h1>
        <button type="button" className="btn back" onClick={onClose}>Back</button>
      </div>
      {readError ? <div className="empty" role="alert"><Inert s={readError} /></div>
        : card === null ? <div className="empty" role="status">Reading the card.</div>
        : card === 'gone' ? <div className="empty" role="status">{elsewhere ? <>This card was answered elsewhere: <Inert s={elsewhere.resolution} />, by <Inert s={elsewhere.by} />.</> : 'This card is no longer waiting: it expired or was answered.'}</div>
        : (
          <CardBody card={card} info={info} light={light} deadline={deadlineOf(raisedAt(id, state, events) || card.since_ms, card)} now={Date.now()} still={still} can={can} keyName={conn.paired}
            outcome={outcome} elsewhere={elsewhere} open={open} reason={reason} armed={armed}
            onShowAll={(f) => setOpen((o) => ({ ...o, [f]: true }))} onReason={setReason} onAnswer={send} />
        )}
    </div>
  );
}

// ── Spec 138b §2.4 K1: the `source` card. ────────────────────────────────────────────────────────────────────────────────────────

/** Enter never answers (spec 138b K1 item 3): a button that has the focus is pressed with Space or a click, not Enter. */
export const noEnter = (e: { key: string; preventDefault(): void }) => { if (e.key === 'Enter') e.preventDefault(); };

export type SourceBodyProps = {
  card: SourceCard; can: Ability; keyName?: string | null;
  outcome: SourceOutcome | null;
  /** The answer this window sent, for the confirmation drawn by the app. */
  sent: { choice: SourceChoice; kind: SourceKind | null } | null;
  /** The kind the operator picked; `null` until one is: nothing is preselected. */
  kind: SourceKind | null;
  armed: boolean;
  /** The bridge would not issue the card's nonce: the daemon no longer holds it as drawn (answered, changed) or could not be read. */
  stale?: boolean;
  onKind: (k: SourceKind) => void;
  onAnswer: (c: SourceChoice) => void;
  /** Opens the card's claims in a view of their own (spec 138b K1b); absent where they cannot be read. A read: no guard, no nonce. */
  onShowClaims?: () => void;
};

/** The source card as drawn: pure, from its props. The host and the counts are the daemon's; every other word is this app's. */
export function SourceCardBody(p: SourceBodyProps) {
  const { card } = p;
  const ended = p.outcome?.kind === 'committed' || p.outcome?.kind === 'refused';
  const can = p.outcome?.kind === 'old-daemon' ? 'old-daemon' : p.can;
  const sending = p.outcome?.kind === 'sending';
  const buttons = can === 'answer' && !ended;
  const guard = { 'aria-disabled': !p.armed || sending ? true : undefined, 'data-guard': p.armed ? undefined : 'wait' } as const;
  return (
    <article className="card answer-card source-card tier-amber" aria-label="A source asking for your trust">
      <section className="stack" aria-label="The host">
        <h2 className="caps">The host, as the daemon names it (the answer is bound to this form)</h2>
        <div className="mono host-ascii"><Inert s={card.host} host /></div>
        {card.host_unicode !== null && (
          <div className="host-unicode">
            <div className="caps">Its Unicode form (an internationalized name): every character outside ASCII is marked with its code point</div>
            <div className="mono"><Inert s={card.host_unicode} host /></div>
          </div>
        )}
      </section>
      <section className="stack" aria-label="What research found">
        <h2 className="caps">What research found, counted by the daemon</h2>
        <dl className="card-facts">
          <ProjectFact project={card.project} />
          {SOURCE_COUNTS.map(([k, label]) => (
            <Fragment key={k}>
              <dt>{label}</dt>
              <dd className="mono">{card.counts[k].toLocaleString('en')}{card.inexact.includes(k) && <span className="arg-cut" role="note"> (a number this window may not show to the last digit)</span>}</dd>
            </Fragment>
          ))}
        </dl>
        <div className="muted">No page text is shown here. The counts and the host are what the answer is bound to.</div>
        {p.onShowClaims && !ended && (
          <div className="row">
            <button type="button" className="btn small" onKeyDown={noEnter} onClick={p.onShowClaims}>Show claims</button>
            <span className="muted">in a view of their own: untrusted text research took from this host, not part of the answer</span>
          </div>
        )}
        <div className="muted hash">bound by hash <span className="mono">{card.payload_blake3}</span></div>
      </section>

      {/* Only for an answer the daemon took (red-team read of #1047, P2 c): never for one refused, held or still to be sent again. */}
      {p.sent && p.outcome?.kind === 'committed' && (
        <section className="stack confirm" aria-label="Your answer">
          <div className="caps">Your answer, as this app sent it</div>
          <div>{sourceConfirm(card, p.sent.choice, p.sent.kind)}</div>
        </section>
      )}
      {p.outcome && p.outcome.kind !== 'sending' && p.outcome.kind !== 'old-daemon' && <div className="outcome" role="status" data-kind={p.outcome.kind}><Inert s={p.outcome.words} /></div>}
      {sending && <div className="outcome" role="status">Sending.</div>}

      {!ended && !buttons && <div className="empty cannot" role="note">{abilityWords(can, p.keyName)}</div>}
      {buttons && p.stale && <div className="outcome" role="status" data-kind="stale">This card could not be confirmed with the daemon: it was answered or changed, or the daemon could not be read. Nothing was sent. Go back and open it again.</div>}
      {buttons && (
        <div className="answers" role="group" aria-label="Answer">
          <fieldset className="kinds" disabled={sending}>
            <legend className="caps">Trust it as (needed to trust; none is picked for you)</legend>
            {card.kinds.map((k) => (
              <label key={k} className="kind">
                <input type="radio" name={`kind-${card.id}`} value={k} checked={p.kind === k} onChange={() => p.onKind(k)} onKeyDown={noEnter} /> {k}
              </label>
            ))}
          </fieldset>
          {SOURCE_CHOICES.map((c) => {
            const off = sending || (c === 'trust' && !p.kind);
            return (
              <div key={c} className="answer">
                <button type="button" className="btn" {...guard} disabled={off} onKeyDown={noEnter} onClick={() => p.onAnswer(c)}>{SOURCE_LABEL[c]}</button>
                <span className="covers">{SOURCE_SCOPE[c]}{c === 'trust' && !p.kind ? ' (pick a kind first)' : ''}</span>
              </div>
            );
          })}
          {!p.armed && <span className="sr-only">The buttons take a click in a moment.</span>}
        </div>
      )}
    </article>
  );
}

type SourceProps = {
  bridge: Bridge | null; conn: Conn; id: string;
  /** The card's mission: its id is one of that mission's. */
  mission?: string;
  oldDaemon: boolean; onOldDaemon: () => void;
  onClose: () => void;
  /** The attached workspace (its daemon's hash): a switch closes the claims view and drops what it read (spec 138b K1b). */
  where?: string;
};

/** The source card the operator opened, read from `sources.cards`, and its answer. "Show claims" swaps the card for its claims view
 * (spec 138b K1b); the card's buttons are not drawn meanwhile, and they wait again when it comes back. */
export function SourceCardView({ bridge, conn, id, mission, oldDaemon, onOldDaemon, onClose, where = '' }: SourceProps) {
  const [card, setCard] = useState<SourceCard | null | 'gone'>(null);
  const [claims, setClaims] = useState(false);
  useEffect(() => { setClaims(false); }, [where]);
  // Coming back from the claims view reads the card again (red-team read of #1069, P2): one answered meanwhile is drawn as gone.
  const [reread, setReread] = useState(0);
  const [readError, setReadError] = useState('');
  const [kind, setKind] = useState<SourceKind | null>(null);
  const [outcome, setOutcome] = useState<SourceOutcome | null>(null);
  const [sent, setSent] = useState<{ choice: SourceChoice; kind: SourceKind | null } | null>(null);
  const [, tick] = useState(0);
  const guard = useRef<ClickGuard | null>(null);
  guard.current ??= new ClickGuard(now);
  const inFlight = useRef(false);

  useEffect(() => {
    if (!bridge) return;
    let gone = false;
    if (!bridge.sourceCards) { setReadError('This window cannot read source cards.'); return; }
    bridge.sourceCards().then(
      (r) => { if (!gone) setCard(sourceCardsOf(r).find((c) => sameCard({ id: c.id, mission: c.mission_id }, { id, mission })) ?? 'gone'); },
      (e: unknown) => { if (!gone) setReadError(e instanceof Error ? e.message : String(e)); },
    );
    return () => { gone = true; };
  }, [bridge, id, mission, reread]);

  const can = ability(conn, bridge?.kind, oldDaemon);
  // A kind picked, an outcome shown: the layout changed, so the buttons wait again and the nonce is re-armed.
  const layout = card && card !== 'gone' ? JSON.stringify([card.id, card.payload_blake3, can, kind, outcome?.kind ?? '', claims]) : String(card);
  guard.current.relayout(layout);
  const [nonce, setNonce] = useState<string | null>(null);
  // The bridge refused the newest nonce request (a failed re-arm, then a failed issue): the card is drawn as stale, not left waiting.
  const [stale, setStale] = useState(false);
  const [shift, setShift] = useState(0);
  const issued = useRef<string | null>(null);
  const queue = useRef<NonceQueue | null>(null);
  queue.current ??= new NonceQueue();
  const actable = !!bridge && !!card && card !== 'gone' && can === 'answer' && outcome?.kind !== 'committed' && outcome?.kind !== 'refused' && outcome?.kind !== 'sending';
  useEffect(() => {
    const q = queue.current;
    if (!actable || !bridge || !card || !q) return;
    const item = sourceNonceItem(card);
    setNonce(null);
    const ask = () => (issued.current !== card.id ? bridge.nonce(item) : bridge.guardRearm(item).catch(() => bridge.nonce(item)));
    q.ask(ask, (n) => {
      if (n) { issued.current = card.id; guard.current?.moved(); }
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

  const sendSource = (choice: SourceChoice) => {
    if (!bridge || !card || card === 'gone' || !guard.current?.accepts() || !nonce || inFlight.current || outcome?.kind === 'sending') return;
    const arg = sourceAnswerArg(card, choice, kind, nonce);
    if (!arg) return;
    inFlight.current = true;
    const picked = choice === 'trust' ? kind : null;
    setSent({ choice, kind: picked });
    setOutcome({ kind: 'sending' });
    setNonce(null);
    bridge.answer(arg).then(
      (reply) => { inFlight.current = false; setOutcome(sourceOutcomeOf(reply, card, choice, picked)); },
      (e: unknown) => { inFlight.current = false; const o = sourceRefusedOf(e); if (o.kind === 'old-daemon') onOldDaemon(); setOutcome(o); },
    );
  };

  if (claims && card && card !== 'gone') {
    return (
      <div className="card-view">
        <div className="head-row">
          <h1 className="title">Claims citing <span className="mono">{card.host}</span></h1>
          <button type="button" className="btn back" onClick={() => { setClaims(false); setReread((n) => n + 1); }}>Back to the card</button>
        </div>
        <SourceClaims key={`${card.host}:${where}`} bridge={bridge} host={card.host} where={where} connected={conn.connected} paired={conn.paired ?? null} />
      </div>
    );
  }
  return (
    <div className="card-view">
      <div className="head-row">
        <h1 className="title">Trust this source?</h1>
        <button type="button" className="btn back" onClick={onClose}>Back</button>
      </div>
      {readError ? <div className="empty" role="alert"><Inert s={readError} /></div>
        : card === null ? <div className="empty" role="status">Reading the card.</div>
        : card === 'gone' ? <div className="empty" role="status">This card is no longer waiting: it was answered.</div>
        : <SourceCardBody card={card} can={can} keyName={conn.paired} outcome={outcome} sent={sent} kind={kind} armed={armed} stale={stale} onKind={setKind} onAnswer={sendSource} onShowClaims={bridge?.sourceClaims ? () => setClaims(true) : undefined} />}
    </div>
  );
}

// ── Spec 138b §2.4 K2: the `fetch_request` card. ─────────────────────────────────────────────────────────────────────────────────

export type FetchBodyProps = {
  card: FetchCard; can: Ability; keyName?: string | null;
  outcome: FetchOutcome | null;
  /** The answer this window sent, for the confirmation drawn by the app. */
  sent: { choice: FetchChoice; selected: number[] } | null;
  /** The items the operator ticked, by index; none at first (AC-15). */
  ticked: number[];
  armed: boolean;
  /** The bridge would not issue the card's nonce: the daemon no longer holds it as drawn (answered, changed) or could not be read. */
  stale?: boolean;
  onTick: (index: number) => void;
  onAnswer: (c: FetchChoice) => void;
  /** The hosts the operator rejected (spec 138b K3): a web address to one is drawn with the "rejected source" mark. The daemon leaves
   * rejected hosts off the card when it raises it; a host rejected since is marked here. */
  blocked?: BlockedList;
};

/** The fetch card as drawn: pure, from its props. Every item is drawn whole and inert, as text (never a link), with what it is said in
 * words; the summary, the labels and the confirmation are this app's words. */
export function FetchRequestBody(p: FetchBodyProps) {
  const { card } = p;
  const ended = p.outcome?.kind === 'committed' || p.outcome?.kind === 'refused' || p.outcome?.kind === 'spent';
  const can = p.outcome?.kind === 'old-daemon' ? 'old-daemon' : p.can;
  const sending = p.outcome?.kind === 'sending';
  const buttons = can === 'answer' && !ended;
  const ticked = tickedOf(card, p.ticked);
  const guard = { 'aria-disabled': !p.armed || sending ? true : undefined, 'data-guard': p.armed ? undefined : 'wait' } as const;
  return (
    <article className="card answer-card fetch-card tier-amber" aria-label="Pages asking to be fetched">
      <section className="stack" aria-label="Where this list came from">
        <div>{FETCH_SUMMARY}</div>
        {card.project !== undefined && <dl className="card-facts"><ProjectFact project={card.project} /></dl>}
        <div className="muted">Each item is shown in full, as it would be fetched or sent. Nothing here is a link.</div>
      </section>
      <ol className="fetch-items stack" aria-label="The items">
        {card.items.map((it) => (
          <li key={it.index} className="fetch-item stack">
            <label className="tick">
              <input type="checkbox" checked={ticked.includes(it.index)} disabled={!buttons || sending} onChange={() => p.onTick(it.index)} onKeyDown={noEnter} />
              {' '}Item {it.index + 1}, a {FETCH_TYPE_WORDS[it.type]}: {ticked.includes(it.index) ? 'ticked, to be fetched once' : 'not ticked'}
            </label>
            {it.type === 'url' ? (
              <dl className="card-facts">
                {/* Never the domain alone (red-team read of #1076, P1 2): the daemon's list of suffixes is short, so `evil.github.io`
                    names `github.io` as its site. The whole host is drawn beside it, as large. */}
                <dt>Site and host (the host is what is fetched)</dt>
                <dd className="mono registrable">site <strong><Inert s={it.registrable} host /></strong> · host <strong><Inert s={it.host} host /></strong></dd>
                {it.host_unicode !== null && (
                  <>
                    <dt>Its Unicode form (an internationalized name): every character outside ASCII is marked with its code point</dt>
                    <dd className="mono"><Inert s={it.host_unicode} host /></dd>
                  </>
                )}
                <dt>The web address, in full</dt>
                <dd className="mono fetch-url"><Inert s={it.url} letters /> <MarkFor url={it.url} list={p.blocked ?? { kind: 'unread' }} /></dd>
              </dl>
            ) : (
              <dl className="card-facts">
                <dt>The search query, exactly as it would be sent</dt>
                <dd className="mono"><Inert s={it.query} letters /></dd>
                <dt>Search provider (its name, as the daemon gives it)</dt>
                <dd className="mono"><Inert s={it.provider} letters /></dd>
              </dl>
            )}
            {it.type === 'url' && it.marks.length > 0 && (
              <ul className="fetch-marks">
                {it.marks.map((m) => <li key={m} className="arg-cut" role="note">{FETCH_MARK_WORDS[m]}</li>)}
              </ul>
            )}
          </li>
        ))}
      </ol>
      {card.items.some((it) => it.type === 'url') && <NoticeFor list={p.blocked ?? { kind: 'unread' }} />}
      <div className="muted hash">bound by hash <span className="mono">{card.payload_blake3}</span></div>

      {/* Only for an answer the daemon took: never for one refused, held, spent or still to be sent again. */}
      {p.sent && p.outcome?.kind === 'committed' && (
        <section className="stack confirm" aria-label="Your answer">
          <div className="caps">Your answer, as this app sent it</div>
          <div>{fetchConfirm(p.sent.choice, p.sent.selected)}</div>
        </section>
      )}
      {p.outcome && p.outcome.kind !== 'sending' && p.outcome.kind !== 'old-daemon' && <div className="outcome" role="status" data-kind={p.outcome.kind}><Inert s={p.outcome.words} /></div>}
      {sending && <div className="outcome" role="status">Sending.</div>}

      {!ended && !buttons && <div className="empty cannot" role="note">{abilityWords(can, p.keyName)}</div>}
      {buttons && p.stale && <div className="outcome" role="status" data-kind="stale">This card could not be confirmed with the daemon: it was answered or changed, or the daemon could not be read. Nothing was sent. Go back and open it again.</div>}
      {buttons && (
        <div className="answers" role="group" aria-label="Answer">
          {FETCH_CHOICES.map((c) => {
            const off = sending || (c === 'approve' && ticked.length === 0);
            return (
              <div key={c} className="answer">
                <button type="button" className="btn" {...guard} disabled={off} onKeyDown={noEnter} onClick={() => p.onAnswer(c)}>{FETCH_LABEL[c]}</button>
                <span className="covers">
                  {c === 'decline' ? 'nothing is fetched, and the card is closed' : ticked.length === 0 ? 'tick at least one item first; to fetch nothing, use Fetch none' : `${ticked.length} ticked (number ${ticked.map((i) => i + 1).join(', ')}), each fetched or sent once`}
                </span>
              </div>
            );
          })}
          {!p.armed && <span className="sr-only">The buttons take a click in a moment.</span>}
        </div>
      )}
    </article>
  );
}

type FetchProps = { bridge: Bridge | null; conn: Conn; id: string; /** The card's mission, as a source card's. */ mission?: string; oldDaemon: boolean; onOldDaemon: () => void; onClose: () => void };

/** The fetch card the operator opened, read from `sources.cards`, and its answer. Each tick changes the layout: the buttons wait their
 * 500 ms again and the bridge's `guard_rearm` voids the card's nonce and issues a new one (AC-15). The view is keyed on the attached
 * workspace (`App.tsx`), so a switch drops the card, its ticks and its outcome. */
export function FetchRequestView({ bridge, conn, id, mission, oldDaemon, onOldDaemon, onClose }: FetchProps) {
  const [card, setCard] = useState<FetchCard | null | 'gone' | 'unreadable'>(null);
  const [readError, setReadError] = useState('');
  const [ticked, setTicked] = useState<number[]>([]);
  const [outcome, setOutcome] = useState<FetchOutcome | null>(null);
  const [sent, setSent] = useState<{ choice: FetchChoice; selected: number[] } | null>(null);
  const [, tick] = useState(0);
  const guard = useRef<ClickGuard | null>(null);
  guard.current ??= new ClickGuard(now);
  const inFlight = useRef(false);

  useEffect(() => {
    if (!bridge) return;
    let gone = false;
    if (!bridge.sourceCards) { setReadError('This window cannot read the cards that ask for pages to be fetched.'); return; }
    bridge.sourceCards().then(
      (r) => { if (!gone) setCard(fetchRequestsOf(r).find((c) => sameCard({ id: c.id, mission: c.mission_id }, { id, mission })) ?? (fetchRequestListed(r, { id, mission }) ? 'unreadable' : 'gone')); },
      (e: unknown) => { if (!gone) setReadError(e instanceof Error ? e.message : String(e)); },
    );
    return () => { gone = true; };
  }, [bridge, id]);

  const can = ability(conn, bridge?.kind, oldDaemon);
  // A tick, an outcome shown: the layout changed, so the buttons wait again and the nonce is re-armed (AC-15).
  const layout = card && typeof card === 'object' ? JSON.stringify([card.id, card.payload_blake3, can, [...ticked].sort((a, b) => a - b), outcome?.kind ?? '']) : String(card);
  guard.current.relayout(layout);
  const [nonce, setNonce] = useState<string | null>(null);
  const [stale, setStale] = useState(false);
  const [shift, setShift] = useState(0);
  const issued = useRef<string | null>(null);
  const queue = useRef<NonceQueue | null>(null);
  queue.current ??= new NonceQueue();
  const actable = !!bridge && !!card && typeof card === 'object' && can === 'answer' && outcome?.kind !== 'committed' && outcome?.kind !== 'refused' && outcome?.kind !== 'spent' && outcome?.kind !== 'sending';
  useEffect(() => {
    const q = queue.current;
    if (!actable || !bridge || !card || typeof card !== 'object' || !q) return;
    // Bound to the ticks as they stand: a tick asks again for the new set (red-team read of #1076, P1 1).
    const item = fetchNonceItem(card, ticked);
    setNonce(null);
    // Issued is marked when the bridge answers, not when the answer is applied: a tick before the first nonce is applied still re-arms.
    const ask = () => (issued.current !== card.id ? bridge.nonce(item) : bridge.guardRearm(item).catch(() => bridge.nonce(item))).then((n) => { issued.current = card.id; return n; });
    q.ask(ask, (n) => {
      if (n) guard.current?.moved();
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

  const blocked = useBlocked();
  const toggle = (i: number) => { if (outcome?.kind !== 'sending') setTicked((t) => (t.includes(i) ? t.filter((x) => x !== i) : [...t, i])); };
  const sendFetch = (choice: FetchChoice) => {
    if (!bridge || !card || typeof card !== 'object' || !guard.current?.accepts() || !nonce || inFlight.current || outcome?.kind === 'sending') return;
    const arg = fetchAnswerArg(card, choice, ticked, nonce);
    if (!arg) return;
    inFlight.current = true;
    const selected = arg.selected ?? [];
    setSent({ choice, selected });
    setOutcome({ kind: 'sending' });
    setNonce(null);
    bridge.answer(arg).then(
      () => { inFlight.current = false; setOutcome(fetchOutcomeOf(choice, selected)); },
      (e: unknown) => { inFlight.current = false; const o = fetchRefusedOf(e); if (o.kind === 'old-daemon') onOldDaemon(); setOutcome(o); },
    );
  };

  return (
    <div className="card-view">
      <div className="head-row">
        <h1 className="title">Fetch or search what research proposed?</h1>
        <button type="button" className="btn back" onClick={onClose}>Back</button>
      </div>
      {readError ? <div className="empty" role="alert"><Inert s={readError} /></div>
        : card === null ? <div className="empty" role="status">Reading the card.</div>
        : card === 'gone' ? <div className="empty" role="status">This card is no longer waiting: it was answered, or a later research run replaced it.</div>
        : card === 'unreadable' ? <div className="empty" role="note">This card holds an item this app cannot draw whole, so nothing on it can be ticked here. Decline it in the console (`delphi chat`, the decisions pane); nothing is fetched.</div>
        : <FetchRequestBody blocked={blocked} card={card} can={can} keyName={conn.paired} outcome={outcome} sent={sent} ticked={ticked} armed={armed} stale={stale} onTick={toggle} onAnswer={sendFetch} />}
    </div>
  );
}

// ── Spec 138b §14.2 K1b: a source card's claims, in a view of their own. ───────────────────────────────────────────────────────────

/** A notice on the claims view: the answered card (a plain notice) or another refusal, in words. */
export type ClaimsNotice = { kind: 'answered' | 'refused'; words: string };

export type ClaimsBodyProps = {
  host: string;
  view: ClaimsPage | null;
  notice: ClaimsNotice | null;
  loading: boolean;
  /** Opens an address in the system's browser (`open_url`); absent where none can be opened, and only the host is drawn. */
  onOpen?: (url: string) => void;
  onMore: () => void;
  /** The hosts the operator rejected (spec 138b K3): a claim's address on one is marked; a failed read is said at the foot. */
  blocked?: BlockedList;
};

/**
 * The claims as drawn: pure, from its props. Every claim's text is a text node, escaped (`escapeHidden`, in `claimsOf`), under a label
 * that says it is untrusted; its status is a word from the app's closed list. A web address is a button that opens it in the browser
 * through `open_url`, with its host and whole address beside it (`hostShown`, `addressShown`); any other address is text and never a
 * link. Nothing here answers the card.
 */
export function SourceClaimsBody({ host, view, notice, loading, onOpen, onMore, blocked = { kind: 'unread' } }: ClaimsBodyProps) {
  const total = view?.total ?? null;
  return (
    <section className="stack claims" aria-label="Claims research took from this host">
      <div className="caps">Untrusted: what research took from pages on this host, shown as text. Nothing here is acted on, and none of it is part of the card's answer.</div>
      {notice && <div className={notice.kind === 'answered' ? 'empty' : 'outcome'} role="status" data-kind={notice.kind}>{notice.words}</div>}
      {!view && !notice && loading && <div className="empty" role="status">Reading the claims.</div>}
      {view && (
        <>
          <div className="muted">
            {view.claims.length.toLocaleString('en')} of {total === null ? 'a number of claims this window cannot show' : `${total.toLocaleString('en')} claim${total === 1 ? '' : 's'}`} citing <span className="mono">{host}</span>, newest first.
          </div>
          {view.claims.length === 0 && <div className="empty">No claim cites this host.</div>}
          <ol className="stack claim-list">
            {view.claims.map((c, i) => (
              <li key={i} className="card claim">
                <div className="row">
                  <span className="chip line">{claimStatusWords(c.status)}</span>
                  <span className="push" />
                  <span className="muted mono">{c.id}</span>
                </div>
                <div className="claim-text" style={{ whiteSpace: 'pre-wrap' }}>{c.text}</div>
                {c.cut && <div className="arg-cut" role="note">cut at {CLAIM_TEXT_MAX.toLocaleString('en')} characters</div>}
                {c.url && (
                  <div className="claim-source">
                    <span className="caps">Source </span>
                    {onOpen && hostShown(c.url)
                      ? <button type="button" className="md-link" title={`opens in your browser: ${addressShown(c.url)}`} onClick={() => onOpen(c.url!)}>{hostShown(c.url)}</button>
                      : <span className="mono">{hostShown(c.url)}</span>}
                    <span className="md-addr"> (address: {addressShown(c.url)})</span>
                    <MarkFor url={c.url} list={blocked} />
                  </div>
                )}
                {c.urlText && (
                  <div className="claim-source muted">
                    <span className="caps">Source, as text (not a web address, not a link) </span>
                    <span className="mono">{addressShown(c.urlText)}</span>
                  </div>
                )}
              </li>
            ))}
          </ol>
          {view.claims.length >= CLAIMS_SHOWN_MAX && <div className="muted" role="note">This window shows at most {CLAIMS_SHOWN_MAX.toLocaleString('en')} claims.</div>}
          {view.next && <button type="button" className="btn small" disabled={loading} onClick={onMore}>{loading ? 'Reading more.' : 'Load more'}</button>}
          {view.claims.some((c) => c.url) && <NoticeFor list={blocked} />}
        </>
      )}
    </section>
  );
}

type ClaimsProps = { bridge: Bridge | null; host: string; where: string; connected: boolean; paired: string | null };

const NOT_CLAIMS: ClaimsNotice = { kind: 'refused', words: "The daemon's reply was not a list of claims for this host; nothing is shown." };

/**
 * A source card's claims (`sources.claims`), read when the view opens and a page at a time on "Load more". What was drawn is cleared
 * before every first read, and when the workspace, the connection or the key changes; a reply that comes back after such a change is
 * dropped, so another workspace's claims are never drawn here. A read: no guard and no nonce.
 */
export function SourceClaims({ bridge, host, where, connected, paired }: ClaimsProps) {
  const [view, setView] = useState<ClaimsPage | null>(null);
  const [notice, setNotice] = useState<ClaimsNotice | null>(null);
  const [loading, setLoading] = useState(false);
  const gen = useRef(0);
  const failed = (e: unknown) => { const n = claimsRefusedOf(e); setNotice(n); if (n.kind === 'answered') setView(null); };
  useEffect(() => {
    const g = ++gen.current;
    setView(null);
    setNotice(null);
    setLoading(false);
    if (!bridge?.sourceClaims) { setNotice({ kind: 'refused', words: "This window cannot read a source card's claims." }); return; }
    setLoading(true);
    bridge.sourceClaims(host, null).then(
      (r) => { if (gen.current !== g) return; setLoading(false); const p = claimsOf(r, host); if (p) setView(p.claims.length ? p : { ...p, next: null }); else setNotice(NOT_CLAIMS); },
      (e: unknown) => { if (gen.current !== g) return; setLoading(false); failed(e); },
    );
    return () => { gen.current++; };
  }, [bridge, host, where, connected, paired]);
  const more = () => {
    const cursor = view?.next;
    if (!cursor || loading || !bridge?.sourceClaims) return;
    const g = gen.current;
    setLoading(true);
    setNotice(null);
    bridge.sourceClaims(host, cursor).then(
      (r) => {
        if (gen.current !== g) return;
        setLoading(false);
        const p = claimsOf(r, host);
        // A reply not of the daemon's shape, or an empty page, ends the paging: no cursor is followed in a loop (#1069, P2).
        if (!p) { setNotice(NOT_CLAIMS); setView((v) => (v ? { ...v, next: null } : v)); return; }
        setView((v) => {
          const claims = [...(v?.claims ?? []), ...p.claims].slice(0, CLAIMS_SHOWN_MAX);
          return { host, claims, total: p.total, next: claims.length >= CLAIMS_SHOWN_MAX || p.claims.length === 0 ? null : p.next };
        });
      },
      (e: unknown) => { if (gen.current !== g) return; setLoading(false); failed(e); },
    );
  };
  const open = bridge?.openUrl;
  const blocked = useBlocked();
  return <SourceClaimsBody blocked={blocked} host={host} view={view} notice={notice} loading={loading} onOpen={open ? (url) => { void open(url).catch(() => {}); } : undefined} onMore={more} />;
}
