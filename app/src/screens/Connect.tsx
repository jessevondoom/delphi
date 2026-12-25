import { useEffect, useRef, useState } from 'react';
import { useArmed } from '../armed.ts';
import type { Bridge, ConnectAction } from '../bridge.ts';
import { connectCommand, plainError, planOf, ranOf, updatesByConnect, type ConnectPlan, type Ran } from '../connect.ts';
import { unanswered } from '../ended.ts';
import type { Conn } from '../types.ts';

/** A run sent and not answered, or answered with nothing that says how it ended (`unsure`); `''` otherwise. */
export type RunState = '' | 'running' | 'unsure';
const CHOICES: { action: ConnectAction; label: string }[] = [{ action: 'connect', label: 'Connect' }, { action: 'update', label: 'Update' }];

/** How a run ended, and what it left to do: in its card, and under the title bar when its project was left before it ended. */
export function RanSays({ ran }: { ran: Ran }) {
  return (
    <>
      <div className="rel-time" role="status">{ran.words}{ran.command && !ran.left.length && <> <code className="settings-command">{ran.command}</code></>}</div>
      {ran.left.length > 0 && (
        <ul className="rel-time settings-left" aria-label="Still to do">
          {ran.left.map((l, i) => <li key={i}>{l.words}{l.command && <> <code className="settings-command">{l.command}</code></>}</li>)}
          {ran.command && <li>It printed more than this app knows. Check at a terminal: <code className="settings-command">{ran.command}</code></li>}
        </ul>
      )}
    </>
  );
}

/**
 * Connect a host tool (spec 152; spec 151 §17.2 item 6): the plan, as Delphi worked it out, with Connect or Update chosen here, and the
 * phrase typed before it runs. Opening the card or changing the choice drops the old plan and the typed phrase and asks for a new plan;
 * an answer for an earlier choice is not drawn. Running it needs `control` and spends the settings form's nonce, 500 ms after the last
 * change. Drawn once for each opening (its `key`); it keeps no clock of its own.
 */
export function ConnectCard({ bridge, conn, host, name, onClose, onRun }: { bridge: Bridge; conn: Conn; host: string; name: string; onClose: () => void; onRun?: (state: RunState) => void }) {
  const [action, setAction] = useState<ConnectAction>('connect');
  const [plan, setPlan] = useState<ConnectPlan | null>(null);
  const [phrase, setPhrase] = useState('');
  const [failed, setFailed] = useState('');
  const [running, setRunning] = useState(false);
  const [ran, setRan] = useState<Ran | null>(null);
  const asked = useRef(0);
  const ask = (next: ConnectAction) => {
    const mine = ++asked.current;
    setAction(next);
    setPlan(null);
    setPhrase('');
    setFailed('');
    setRan(null);
    onRun?.('');
    if (next === 'update' && updatesByConnect(host)) return;
    bridge.connectPlan!(host, next).then(
      (r) => { if (mine !== asked.current) return; const p = planOf(r, host, next); setPlan(p); if (!p) setFailed('Delphi did not answer with a plan for this. Nothing was run.'); },
      (e: unknown) => { if (mine === asked.current) setFailed(plainError(e)); },
    );
  };
  useEffect(() => { ask('connect'); return () => { asked.current += 1; }; }, []);

  const again = action === 'update' && updatesByConnect(host);
  const first = useRef<HTMLButtonElement | null>(null);

  const can = !!conn.grants?.includes('control') && !!bridge.connectRun;
  const typed = !!plan && phrase.trim() === plan.phrase;
  const armed = useArmed(bridge, { form: 'settings' }, can && typed && !running, JSON.stringify([host, action, plan?.plan_blake3 ?? '', typed, running]));
  const run = () => {
    if (!plan || !can || !typed) return;
    const nonce = armed.take();
    if (!nonce) return;
    const p = plan;
    setRunning(true);
    onRun?.('running');
    // A plan runs once, whatever the answer: another run asks for another plan.
    const done = (r: Ran) => { setRan(r); setPlan(null); setPhrase(''); setRunning(false); onRun?.(r.unsure ? 'unsure' : ''); };
    bridge.connectRun!({ host: p.host, action: p.action, plan_blake3: p.plan_blake3, phrase: p.phrase, nonce }).then(
      (r) => done(ranOf(r, p)),
      (e: unknown) => done(unanswered(e, p.host)),
    );
  };

  return (
    <section className="card settings-top" aria-label={`Connect ${name}`}>
      <div className="settings-card-head">
        <span className="settings-card-title">Connect {name}</span>
        <div className="segmented" role="group" aria-label="What to do">
          {CHOICES.map((c) => <button key={c.action} ref={c.action === 'connect' ? first : undefined} type="button" className="seg-btn" aria-pressed={action === c.action} disabled={running} onClick={() => ask(c.action)}>{c.label}</button>)}
        </div>
      </div>
      {again && (
        <div className="settings-again">
          <span className="rel-time" role="status">{name} has no separate update. Connect also brings Delphi's files for it up to date.</span>
          <button type="button" className="btn small" onClick={() => { ask('connect'); first.current?.focus?.(); }}>Show the Connect plan</button>
        </div>
      )}
      {!ran && !plan && !again && <div className="rel-time" role="status">{failed ? `There is no plan for this: ${failed}` : 'Asking Delphi what this would do…'}</div>}
      {ran && (
        <>
          <RanSays ran={ran} />
          {ran.output && <div className="diff-box settings-plan" tabIndex={0} aria-label="What it printed">{ran.output}</div>}
        </>
      )}
      {plan && (
        <>
          <div className="rel-time" role="status">Nothing has run yet. This is what <code>{plan.command}</code> would do:</div>
          <div className="diff-box settings-plan" tabIndex={0} aria-label="The plan">{plan.plan}</div>
          {can ? (
            <label className="settings-confirm">
              <span className="rel-time">To run it, type <code>{plan.phrase}</code></span>
              <input className="settings-field" type="text" value={phrase} autoComplete="off" spellCheck={false} disabled={running} onChange={(e) => setPhrase(e.target.value)} />
            </label>
          ) : <div className="rel-time">This app may not start work, so it cannot run this. Run it at a terminal: <code className="settings-command">{connectCommand(host, action)}</code></div>}
        </>
      )}
      <div className="settings-card-foot">
        <span className="rel-time" role="status">{running ? 'Running…' : armed.stale && typed ? 'This cannot be run now. Close this card and open it again.' : ''}</span>
        <button type="button" className="btn small" disabled={running} onClick={onClose}>Close</button>
        {!ran && !again && <button type="button" className="btn small primary" disabled={!can || !typed || running || !armed.armed} onClick={run}>Run</button>}
      </div>
    </section>
  );
}
