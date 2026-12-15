// Provisional decisions and held research in the window (spec 138b §2.3 C3; rows 22 and 28; AC-13).
//
// A provisional decision opened in the Decisions inbox offers Keep and Revert, with a note the operator types, bound to the decision's
// payload hash by its nonce (`review` only; no seat). Held research is listed in the Knowledge view, each entry drawn inert with its
// source and taint, with Ratify (bound to the hash drawn; the entry becomes noted, not validated), Discard and "Run the validator's pass".
// Every string the daemon sent is drawn inside an `Inert`; every other word is this app's.
import { useEffect, useState } from 'react';
import { useArmed } from '../armed.ts';
import type { Bridge } from '../bridge.ts';
import { reviewWords } from '../lessons.ts';
import { decisionIdOf, discardArg, heldItem, heldOf, heldWords, NOTE_MAX, PASS, provisionalItem, ratifyArg, reviewArg, stagedItem, stagedRatifyArg, stagedRejectArg, type C3Act, type HeldEntry, type StagedEntry } from '../review.ts';
import { diffLines, grantLine } from '../ratify.ts';
import type { Conn } from '../types.ts';
import { Inert, noEnter } from './Card.tsx';

const errorOf = (e: unknown): string => (e instanceof Error ? e.message : String(e));
const send = (bridge: Bridge, arg: C3Act): Promise<unknown> => bridge.workAct(arg);

/** Keep or Revert one provisional decision (row 22), from the Decisions inbox's detail. `hash`: the payload hash the owed list gave. */
export function ProvisionalReview({ owedId, hash, task, bridge, conn }: { owedId: string; hash: string; task: string; bridge: Bridge | null; conn: Conn }) {
  const id = decisionIdOf(owedId);
  const [note, setNote] = useState('');
  const [said, setSaid] = useState('');
  const [done, setDone] = useState(false);
  const [busy, setBusy] = useState(false);
  const cannot = reviewWords(conn, 'decisions.review');
  const actable = !!id && !!hash && !cannot && !done && !busy;
  const armed = useArmed(bridge, id ? provisionalItem(id, hash) : null, actable, JSON.stringify([owedId, hash, cannot, done, said]));
  const answer = (resolution: 'ratified' | 'rejected') => {
    if (!bridge || !id || busy || done) return;
    const nonce = armed.take();
    if (!nonce) return;
    const arg = reviewArg(id, hash, resolution, note, nonce);
    if (!arg) return;
    setBusy(true);
    send(bridge, arg).then(
      () => { setSaid(resolution === 'ratified' ? 'Kept: the decision stands as made.' : 'Reverted: the decision is marked rejected; the build is not merged on it.'); setDone(true); setBusy(false); },
      (e: unknown) => { setSaid(errorOf(e)); setBusy(false); },
    );
  };
  if (!id) return null;
  const guard = { 'aria-disabled': !armed.armed || busy ? true : undefined, 'data-guard': armed.armed ? undefined : 'wait' } as const;
  return (
    <section className="card stack" aria-label="Review the provisional decision">
      <div className="muted">A decision an optimistic build made on its own{task && <> in task <span className="mono"><Inert s={task} letters /></span></>}, bound by hash <span className="mono"><Inert s={hash} letters /></span>.</div>
      {said && <div className="outcome" role="status"><Inert s={said} /></div>}
      {!done && cannot && <div className="empty cannot" role="note"><Inert s={cannot} /></div>}
      {!done && !cannot && armed.stale && <div className="outcome" role="status" data-kind="stale">This decision could not be confirmed with the daemon: it changed or was reviewed. Nothing was sent.</div>}
      {!done && !cannot && (
        <>
          <textarea className="field note-field" aria-label="A note on your review (optional)" value={note} maxLength={NOTE_MAX} onChange={(e) => setNote(e.target.value)} />
          <div className="answers" role="group" aria-label="Keep or revert">
            <button type="button" className="btn" {...guard} disabled={busy} onKeyDown={noEnter} onClick={() => answer('ratified')}>Keep</button>
            <button type="button" className="btn" {...guard} disabled={busy} onKeyDown={noEnter} onClick={() => answer('rejected')}>Revert</button>
            {!armed.armed && <span className="sr-only">The buttons take a click in a moment.</span>}
          </div>
        </>
      )}
    </section>
  );
}

/** One held entry, inert. Exported so the inert suite draws it. */
export function HeldFacts({ e }: { e: HeldEntry }) {
  return (
    <>
      <div className="split-title"><Inert s={e.summary} /></div>
      <dl className="card-facts">
        <dt>Source</dt><dd><span className="mono"><Inert s={e.host} letters /></span> (<Inert s={e.cls} letters />), retrieved <Inert s={e.retrieved} /></dd>
        <dt>Address</dt><dd className="mono"><Inert s={e.url} /></dd>
        <dt>Taint</dt><dd><span className="mono"><Inert s={e.taint} letters /></span>: a web page, not checked</dd>
      </dl>
      <div className="muted hash">bound by hash <span className="mono">{e.hash}</span></div>
    </>
  );
}

export function HeldRow({ e, bridge, conn, onDone }: { e: HeldEntry; bridge: Bridge; conn: Conn; onDone: (words: string) => void }) {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState('');
  const cannot = reviewWords(conn, 'pending.ratify');
  const armed = useArmed(bridge, heldItem(e), !cannot && !busy, JSON.stringify([e.id, e.hash, cannot, said]));
  const run = (p: Promise<unknown>, words: string) => {
    setBusy(true);
    p.then(() => { setBusy(false); onDone(words); }, (x: unknown) => { setSaid(errorOf(x)); setBusy(false); });
  };
  const ratify = () => {
    if (busy) return;
    const nonce = armed.take();
    if (!nonce) return;
    const arg = ratifyArg(e, nonce);
    if (!arg) return;
    run(send(bridge, arg), 'Ratified: the entry is in the knowledge base, noted, not validated.');
  };
  const discard = () => {
    if (busy || reviewWords(conn, 'pending.discard')) return;
    const arg = discardArg(e);
    if (arg) run(send(bridge, arg), 'Discarded.');
  };
  const guard = { 'aria-disabled': !armed.armed || busy ? true : undefined, 'data-guard': armed.armed ? undefined : 'wait' } as const;
  return (
    <div className="card stack" aria-label="A held entry">
      <HeldFacts e={e} />
      {said && <div className="outcome" role="status"><Inert s={said} /></div>}
      {cannot && <div className="muted" role="note"><Inert s={cannot} /></div>}
      {!cannot && (
        <div className="answers" role="group" aria-label="Ratify or discard">
          <button type="button" className="btn small" {...guard} disabled={busy} onKeyDown={noEnter} onClick={ratify}>Ratify (noted, not validated)</button>
          <button type="button" className="btn small" disabled={busy} onKeyDown={noEnter} onClick={discard}>Discard</button>
        </div>
      )}
    </div>
  );
}

/** Why this window cannot ratify a staged change, or `''`: `review` for the method (§19.9 item 6) and `ratify` besides (GOVERNANCE §5.7);
 * the terminal line that grants `ratify` when only it is missing. */
export function stagedCannot(conn: Conn): { words: string; line: string } {
  const review = reviewWords(conn, 'pending.ratify');
  if (review) return { words: review, line: '' };
  if (!(conn.grants ?? []).includes('ratify')) return { words: 'Ratifying a staged change from the app needs a key that also holds `ratify` (GOVERNANCE §5.7). One line at a terminal grants it:', line: grantLine(conn) };
  return { words: '', line: '' };
}

/** One change an agent staged for `/ratify` (spec 138b §19.9 item 6): the governed file it changes and the daemon's whole diff, every line
 * drawn as text, a Red one under the banner; Ratify bound to the daemon's hash by the item's nonce (the 500 ms guard; no default focus,
 * no dialog), and Reject, which puts the file back as last ratified. */
export function StagedRow({ e, bridge, conn, onDone }: { e: StagedEntry; bridge: Bridge; conn: Conn; onDone: (words: string) => void }) {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState('');
  const cannot = stagedCannot(conn);
  const rejectCannot = reviewWords(conn, 'pending.discard');
  const armed = useArmed(bridge, stagedItem(e), !cannot.words && e.apply && !busy, JSON.stringify([e.id, e.hash, cannot.words, said]));
  const run = (p: Promise<unknown>, words: string) => {
    setBusy(true);
    p.then(() => { setBusy(false); onDone(words); }, (x: unknown) => { setSaid(errorOf(x)); setBusy(false); });
  };
  const ratifyStaged = () => {
    if (busy) return;
    const nonce = armed.take();
    if (!nonce) return;
    const arg = stagedRatifyArg(e, nonce);
    if (!arg) return;
    run(send(bridge, arg), 'Ratified: the change is now what agents read.');
  };
  const reject = () => {
    if (busy || rejectCannot) return;
    const arg = stagedRejectArg(e);
    if (arg) run(send(bridge, arg), 'Rejected: the file is back as last ratified.');
  };
  return (
    <section className="card stack" aria-label="A staged change">
      {e.red && <div className="red-banner" role="note">Widens what agents can reach</div>}
      <div className="muted">Staged for <span className="mono">/ratify</span>: <span className="mono"><Inert s={e.target} /></span></div>
      <div className="diff-box" aria-label="The whole diff">
        {diffLines(e.diff).map((l, i) => <div key={i} className={l.sign === '-' ? 'diff-del' : l.sign === '+' ? 'diff-add' : undefined}><Inert s={l.text} /></div>)}
      </div>
      <div className="muted hash">bound by hash <span className="mono">{e.hash}</span></div>
      {said && <div className="outcome" role="status"><Inert s={said} /></div>}
      {e.secret && <div className="muted" role="note">A secret is changed here: it is shown masked and ratified at a terminal (<span className="mono">/ratify</span>), never through the app.</div>}
      {!e.secret && !e.apply && <div className="muted" role="note">The daemon will not ratify this one from the app; answer it at a terminal with <span className="mono">/ratify</span>.</div>}
      {cannot.words && <div className="muted" role="note">{cannot.words}{cannot.line && <div className="mono-box"><code className="mono copy-line">{cannot.line}</code></div>}</div>}
      <div className="answers" role="group" aria-label="Ratify or reject">
        {!cannot.words && e.apply && (
          <button type="button" className={`btn small ${e.red ? 'danger' : 'primary'}`} disabled={!armed.armed || busy} onKeyDown={noEnter} onClick={ratifyStaged}>Ratify</button>
        )}
        {!rejectCannot && <button type="button" className="btn small" disabled={busy} onKeyDown={noEnter} onClick={reject}>Reject</button>}
      </div>
    </section>
  );
}

/** The research held back from the knowledge base (row 28). */
export function HeldResearch({ bridge, conn }: { bridge: Bridge | null; conn: Conn }) {
  const [items, setItems] = useState<HeldEntry[] | null>(null);
  const [readSaid, setReadSaid] = useState('');
  const [said, setSaid] = useState('');
  const [again, setAgain] = useState(0);
  const [busy, setBusy] = useState(false);
  const noRead = heldWords(conn, bridge?.kind === 'fixture' ? 'fixture' : bridge?.kind === 'app' ? 'app' : null);
  const cannot = reviewWords(conn, 'pending.pass');
  useEffect(() => {
    setReadSaid('');
    if (!bridge || noRead) { setItems(null); return; }
    let gone = false;
    bridge.workRead('held').then((v) => { if (!gone) setItems(heldOf(v)); }, (e: unknown) => { if (!gone) setReadSaid(errorOf(e)); });
    return () => { gone = true; };
  }, [bridge, noRead, conn.connected, conn.paired, again]);
  const pass = () => {
    if (!bridge || busy || cannot) return;
    setBusy(true);
    send(bridge, PASS).then(
      (r) => { const n = Array.isArray((r as { promoted?: unknown } | null)?.promoted) ? (r as { promoted: unknown[] }).promoted.length : 0; setSaid(n ? `The pass moved ${n} ${n === 1 ? 'entry' : 'entries'} from trusted sources into the knowledge base.` : 'The pass moved nothing: no held entry comes from a source your list trusts.'); setBusy(false); setAgain((x) => x + 1); },
      (e: unknown) => { setSaid(errorOf(e)); setBusy(false); },
    );
  };
  return (
    <section className="card stack" aria-label="Held research">
      <div className="caps">Research held back from the knowledge base</div>
      {noRead ? <div className="empty" role="note"><Inert s={noRead} /></div> : readSaid ? <div className="empty" role="alert"><Inert s={readSaid} /></div> : !items ? <div className="empty" role="status">Reading the held research.</div> : (
        <>
          {said && <div className="outcome" role="status"><Inert s={said} /></div>}
          {items.length === 0 ? <div className="empty">Nothing is held.</div> : items.map((e) => bridge && <HeldRow key={`${e.id}:${e.hash}`} e={e} bridge={bridge} conn={conn} onDone={(w) => { setSaid(w); setAgain((x) => x + 1); }} />)}
          {cannot ? <div className="muted" role="note"><Inert s={cannot} /></div> : (
            <div className="row"><button type="button" className="btn small" disabled={busy} onKeyDown={noEnter} onClick={pass}>Run the validator&apos;s pass</button></div>
          )}
        </>
      )}
    </section>
  );
}
