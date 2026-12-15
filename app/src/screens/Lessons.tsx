// `/retro` and the accepted lessons in the window (spec 138b §2.3 C2; rows 29 and 30; §19.5 item 3; §19.16 item 2; AC-13).
//
// A proposed rule opened from the Decisions inbox is drawn whole and inert (its text, why it was proposed, who proposed it, its taint
// and what blocks it) with Keep, into its proposed scope or `workspace`, bound to the hash of the rule drawn by the rule's nonce, and
// Drop. "Keep all" sends every listed rule that nothing blocks as one batch: it asks for each rule's nonce first and is pressed once
// they are all in hand and the list has stood still; the daemon applies the batch whole or not at all. A role's page lists its
// accepted lessons, each with its history and Unteach, and a form to teach one: empty when opened and never filled in for the
// operator, sent with the form's nonce. Every string the daemon sent is drawn inside an `Inert`; every other word is this app's.
import { useEffect, useRef, useState } from 'react';
import { useArmed } from '../armed.ts';
import type { Bridge } from '../bridge.ts';
import { GUARD_MS } from '../card.ts';
import { keepAllArg, keepArg, keepable, dropArg, LESSON_FORM, reviewWords, ruleItem, rulesOf, rulesWords, teachArg, TEACH_MAX, unteachArg, type Lesson, type ReviewAct, type Rule, type Rules, type Scope } from '../lessons.ts';
import type { Conn } from '../types.ts';
import { Inert, noEnter } from './Card.tsx';

const errorOf = (e: unknown): string => (e instanceof Error ? e.message : String(e));
const kindOf = (bridge: Bridge | null): 'fixture' | 'app' | null => (bridge?.kind === 'fixture' ? 'fixture' : bridge?.kind === 'app' ? 'app' : null);

/** Read the rules and lessons once the view is shown, and again after `again` changes. */
function useRules(bridge: Bridge | null, conn: Conn, again: number): { rules: Rules | null; said: string; cannot: string } {
  const [rules, setRules] = useState<Rules | null>(null);
  const [said, setSaid] = useState('');
  const cannot = rulesWords(conn, kindOf(bridge));
  useEffect(() => {
    setSaid('');
    if (!bridge || cannot) { setRules(null); return; }
    let gone = false;
    bridge.workRead('rules').then((v) => { if (!gone) setRules(rulesOf(v)); }, (e: unknown) => { if (!gone) setSaid(errorOf(e)); });
    return () => { gone = true; };
  }, [bridge, cannot, conn.connected, conn.paired, again]);
  return { rules, said, cannot };
}

const send = (bridge: Bridge, arg: ReviewAct): Promise<unknown> => bridge.workAct(arg);

/** One proposed rule, whole and inert. Exported so the inert suite draws it. */
export function RuleFacts({ r }: { r: Rule }) {
  return (
    <>
      <dl className="card-facts">
        <dt>Proposed by</dt><dd><span className="mono"><Inert s={r.by} letters /></span> in mission <span className="mono"><Inert s={r.mission} letters /></span></dd>
        <dt>Change</dt><dd><span className="mono"><Inert s={r.op} letters /></span>{r.target && <> of <span className="mono"><Inert s={r.target} letters /></span></>}, for the <span className="mono"><Inert s={r.scope} letters /></span> scope</dd>
        <dt>Taint</dt><dd><span className="mono"><Inert s={r.taint} letters /></span></dd>
      </dl>
      <section className="stack" aria-label="The rule">
        <h2 className="caps">The rule, as proposed (an agent wrote it)</h2>
        <div className="arg-value said" style={{ whiteSpace: 'pre-wrap' }}><Inert s={r.text} /></div>
        {r.rationale && <><div className="caps">Why it was proposed</div><div className="said" style={{ whiteSpace: 'pre-wrap' }}><Inert s={r.rationale} /></div></>}
        <div className="muted hash">bound by hash <span className="mono">{r.hash}</span></div>
      </section>
      {r.blocked.length > 0 && <div className="empty cannot" role="note">It cannot be kept yet: {r.blocked.map((b, i) => <div key={i}><Inert s={b} /></div>)}</div>}
    </>
  );
}

/** The detail of a proposed rule opened in the Decisions inbox: the rule, Keep, Drop and Keep all. */
export function RuleReview({ reference, bridge, conn }: { reference: string; bridge: Bridge | null; conn: Conn }) {
  const [again, setAgain] = useState(0);
  const { rules, said: readSaid, cannot: noRead } = useRules(bridge, conn, again);
  const [scope, setScope] = useState<Scope | null>(null);
  const [said, setSaid] = useState('');
  const [done, setDone] = useState(false);
  const [busy, setBusy] = useState(false);
  const r = rules?.rules.find((x) => x.ref === reference) ?? null;
  const chosen = r ? (scope && r.scopes.includes(scope) ? scope : r.scopes[0]!) : 'workspace';
  const cannot = reviewWords(conn, 'retro.accept');
  const actable = !!r && !cannot && !done && !busy && r.blocked.length === 0;
  const armed = useArmed(bridge, r ? ruleItem(r) : null, actable, JSON.stringify([r?.ref ?? '', r?.hash ?? '', chosen, cannot, done, said]));
  const after = (p: Promise<unknown>, words: string) => {
    setBusy(true);
    p.then(() => { setSaid(words); setDone(true); setBusy(false); }, (e: unknown) => { setSaid(errorOf(e)); setBusy(false); setAgain((n) => n + 1); });
  };
  const keep = () => {
    if (!bridge || !r || busy || done) return;
    const nonce = armed.take();
    if (!nonce) return;
    const arg = keepArg(r, chosen, nonce);
    if (!arg) return;
    after(send(bridge, arg), `Kept: the rule joins the ${chosen} scope's lessons and is loaded from the next task.`);
  };
  const drop = () => {
    if (!bridge || !r || busy || done || reviewWords(conn, 'retro.reject')) return;
    const arg = dropArg(r);
    if (arg) after(send(bridge, arg), 'Dropped: the proposed rule is rejected; nothing changes.');
  };
  if (noRead) return <div className="empty" role="note"><Inert s={noRead} /></div>;
  if (readSaid) return <div className="empty" role="alert"><Inert s={readSaid} /></div>;
  if (!rules) return <div className="empty" role="status">Reading the proposed rules.</div>;
  const guard = { 'aria-disabled': !armed.armed || busy ? true : undefined, 'data-guard': armed.armed ? undefined : 'wait' } as const;
  return (
    <>
      {r ? (
        <article className="card answer-card tier-amber" aria-label="A proposed rule">
          <RuleFacts r={r} />
          {said && <div className="outcome" role="status"><Inert s={said} /></div>}
          {!done && cannot && <div className="empty cannot" role="note"><Inert s={cannot} /></div>}
          {!done && !cannot && armed.stale && <div className="outcome" role="status" data-kind="stale">This rule could not be confirmed with the daemon: it changed or was answered. Nothing was sent.</div>}
          {!done && !cannot && r.blocked.length === 0 && (
            <div className="answers" role="group" aria-label="Keep or drop the rule">
              {r.scopes.length > 1 && (
                <select aria-label="The scope it joins" value={chosen} onChange={(e) => setScope(e.target.value as Scope)}>
                  {r.scopes.map((s) => <option key={s} value={s}>{s === 'operator' ? 'Your own lessons (operator)' : 'This workspace'}</option>)}
                </select>
              )}
              <button type="button" className="btn" {...guard} disabled={busy} onKeyDown={noEnter} onClick={keep}>Keep</button>
              <button type="button" className="btn" disabled={busy} onKeyDown={noEnter} onClick={drop}>Drop</button>
              {!armed.armed && <span className="sr-only">Keep takes a click in a moment.</span>}
            </div>
          )}
          {!done && !cannot && r.blocked.length > 0 && (
            <div className="answers" role="group" aria-label="Drop the rule"><button type="button" className="btn" disabled={busy} onKeyDown={noEnter} onClick={drop}>Drop</button></div>
          )}
        </article>
      ) : <div className="empty" role="status">This rule is no longer proposed, or this app cannot draw it.</div>}
      {rules.promotions > 0 && <div className="muted">{rules.promotions === 1 ? 'One proposal promotes a lesson' : `${rules.promotions} proposals promote lessons`} to the shared roles: that is answered at a terminal, <span className="mono">delphi retro show</span>.</div>}
      {bridge && <KeepAll rules={keepable(rules.rules)} bridge={bridge} conn={conn} onDone={() => setAgain((n) => n + 1)} />}
    </>
  );
}

/**
 * "Keep all" (§19.5 item 3, §19.16 item 2): the rules nothing blocks, kept as one batch into their proposed scopes. The first press
 * opens the list and asks for each rule's nonce; the second keeps them, once every nonce is in hand and the list has stood still for
 * [`GUARD_MS`]. A rule that changed since it was drawn makes the daemon keep none.
 */
export function KeepAll({ rules, bridge, conn, onDone }: { rules: Rule[]; bridge: Bridge; conn: Conn; onDone: () => void }) {
  const [open, setOpen] = useState(false);
  const [nonces, setNonces] = useState<Record<string, string> | null>(null);
  const [ready, setReady] = useState(false);
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const layout = JSON.stringify(rules.map((r) => [r.ref, r.hash]));
  const seen = useRef(layout);
  const cannot = reviewWords(conn, 'retro.accept');
  useEffect(() => {
    if (seen.current !== layout) { seen.current = layout; setOpen(false); }
  }, [layout]);
  useEffect(() => {
    setNonces(null); setReady(false);
    if (!open || cannot || rules.length === 0) return;
    let gone = false;
    (async () => {
      const got: Record<string, string> = {};
      for (const r of rules) got[r.key] = await bridge.nonce(ruleItem(r));
      return got;
    })().then((got) => {
      if (gone) return;
      setNonces(got);
      setTimeout(() => { if (!gone) setReady(true); }, GUARD_MS);
    }, (e: unknown) => { if (!gone) setSaid(errorOf(e)); });
    return () => { gone = true; };
  }, [open, layout, cannot]);
  if (rules.length < 2) return null;
  const keepAll = () => {
    if (!ready || !nonces || busy) return;
    const arg = keepAllArg(rules, nonces);
    if (!arg) return;
    setBusy(true); setNonces(null); setReady(false);
    send(bridge, arg).then(
      () => { setSaid(`Kept ${rules.length} rules.`); setBusy(false); setOpen(false); onDone(); },
      (e: unknown) => { setSaid(errorOf(e)); setBusy(false); setOpen(false); onDone(); },
    );
  };
  return (
    <section className="card stack" aria-label="Keep all">
      {said && <div className="outcome" role="status"><Inert s={said} /></div>}
      {cannot ? <div className="empty cannot" role="note"><Inert s={cannot} /></div> : !open ? (
        <div className="row"><button type="button" className="btn small" onKeyDown={noEnter} onClick={() => { setSaid(''); setOpen(true); }}>Keep all {rules.length} rules…</button></div>
      ) : (
        <>
          <div>Keep these {rules.length} rules, each into the scope it was proposed for. If one changed since it was drawn, none is kept.</div>
          <ul className="stack">{rules.map((r) => <li key={r.ref}><span className="mono"><Inert s={r.ref} letters /></span>: <Inert s={r.text} /></li>)}</ul>
          <div className="answers" role="group" aria-label="Confirm keep all">
            <button type="button" className="btn" aria-disabled={!ready || busy ? true : undefined} data-guard={ready ? undefined : 'wait'} disabled={busy} onKeyDown={noEnter} onClick={keepAll}>Keep all {rules.length}</button>
            <button type="button" className="btn" disabled={busy} onClick={() => setOpen(false)}>Cancel</button>
          </div>
        </>
      )}
    </section>
  );
}

/** A role's accepted lessons, each with its history and Unteach, and the form to teach one (C2 items 2 and 3). */
export function RoleLessons({ role, bridge, conn }: { role: string; bridge: Bridge | null; conn: Conn }) {
  const [again, setAgain] = useState(0);
  const { rules, said: readSaid, cannot: noRead } = useRules(bridge, conn, again);
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const lessons = rules?.lessons.filter((l) => l.role === role) ?? [];
  const noUnteach = reviewWords(conn, 'lesson.unteach');
  const unteach = (l: Lesson) => {
    if (!bridge || busy || noUnteach) return;
    const arg = unteachArg(l);
    if (!arg) return;
    setBusy(true);
    send(bridge, arg).then(() => { setSaid('Unlearned: the lesson leaves the role from its next task.'); setBusy(false); setAgain((n) => n + 1); }, (e: unknown) => { setSaid(errorOf(e)); setBusy(false); });
  };
  if (noRead) return <section className="card stack" aria-label="Lessons"><div className="caps">Lessons</div><div className="empty" role="note"><Inert s={noRead} /></div></section>;
  return (
    <section className="card stack" aria-label="Lessons">
      <div className="caps">Lessons this role has accepted</div>
      {readSaid && <div className="empty" role="alert"><Inert s={readSaid} /></div>}
      {said && <div className="outcome" role="status"><Inert s={said} /></div>}
      {!rules ? <div className="empty" role="status">Reading the lessons.</div> : lessons.length === 0 ? <div className="empty">No accepted lesson.</div> : lessons.map((l) => (
        <div key={`${l.scope}:${l.id}`} className="stack">
          <div className="row"><span className="mono"><Inert s={l.id} letters /></span><span className="tag"><Inert s={l.scope} letters /></span><span className="push" /><button type="button" className="btn small" disabled={busy || !!noUnteach} onKeyDown={noEnter} onClick={() => unteach(l)}>Unteach</button></div>
          <div className="said" style={{ whiteSpace: 'pre-wrap' }}><Inert s={l.text} /></div>
          {l.history.map((h, i) => <div key={i} className="muted">{h.event === 'unlearned' ? 'Unlearned' : 'Taught'} <Inert s={h.date} /> from <span className="mono"><Inert s={h.channel} letters /></span></div>)}
        </div>
      ))}
      {noUnteach && rules && lessons.length > 0 && <div className="muted"><Inert s={noUnteach} /></div>}
      <TeachForm role={role} bridge={bridge} conn={conn} onTaught={() => setAgain((n) => n + 1)} />
    </section>
  );
}

/** The typed-lesson form: empty when opened, filled in only by the operator, sent with the form's nonce. Exported for its test. */
export function TeachForm({ role, bridge, conn, onTaught }: { role: string; bridge: Bridge | null; conn: Conn; onTaught: () => void }) {
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState('');
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const cannot = reviewWords(conn, 'lesson.teach');
  const armed = useArmed(bridge, open ? LESSON_FORM : null, open && !cannot && !busy, JSON.stringify([open, cannot, said]));
  const teach = () => {
    if (!bridge || busy || !typed.trim()) return;
    const nonce = armed.take();
    if (!nonce) return;
    const arg = teachArg(role, typed, nonce);
    if (!arg) return;
    setBusy(true);
    send(bridge, arg).then(
      () => { setSaid('Taught: the lesson is in this workspace and loads from the role\'s next task.'); setTyped(''); setOpen(false); setBusy(false); onTaught(); },
      (e: unknown) => { setSaid(errorOf(e)); setBusy(false); },
    );
  };
  if (cannot) return <div className="muted" role="note"><Inert s={cannot} /></div>;
  return (
    <div className="stack">
      {said && <div className="outcome" role="status"><Inert s={said} /></div>}
      {!open ? <div className="row"><button type="button" className="btn small" onClick={() => { setSaid(''); setTyped(''); setOpen(true); }}>Type a lesson…</button></div> : (
        <>
          <div className="muted">Write it as <span className="mono">T:</span> when it applies, <span className="mono">D:</span> what to do, and optionally <span className="mono">F:</span> what to avoid and <span className="mono">G:</span> why. It is kept as you type it.</div>
          <textarea className="field note-field" aria-label="The lesson, typed" value={typed} maxLength={TEACH_MAX} onChange={(e) => setTyped(e.target.value)} />
          <div className="answers" role="group" aria-label="Teach">
            <button type="button" className="btn" aria-disabled={!armed.armed || busy || !typed.trim() ? true : undefined} data-guard={armed.armed ? undefined : 'wait'} disabled={busy} onKeyDown={noEnter} onClick={teach}>Teach</button>
            <button type="button" className="btn" disabled={busy} onClick={() => { setTyped(''); setOpen(false); }}>Cancel</button>
          </div>
        </>
      )}
    </div>
  );
}
