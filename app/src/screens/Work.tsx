// The Work view (spec 138a §2.4, slice L1): every task of the attached workspace's mission, its role, state, elapsed time, tokens
// and the card it waits on, with Stop on a live task and Stop all. Nothing here moves: no spinner, no pulse, no counter that
// animates (§2.4 item 5), so reduce motion has nothing to still. Every string drawn here came from the daemon or an agent and
// is drawn as plain text; the only things sent are a Stop for a task id the daemon made, and Stop all.
import { useState } from 'react';
import type { Bridge } from '../bridge.ts';
import type { Asked, Request } from '../requests.ts';
import type { Conn, OState } from '../types.ts';
import { canControl, liveCount, LIVE, noControlWords, stopAllConfirm, stopOne, workRows, type CardRef } from '../work.ts';

/** `send`: the frame's one way to the bridge's `request` (App.tsx), which a Stop goes through; absent where nothing can be sent.
 * `openCard`: opens a waiting task's card in the card view (spec 138a §2.2), on the operator's click only; it answers nothing. */
type Props = { bridge: Bridge | null; state: OState | null; cards: CardRef[]; conn: Conn; now: number; send?: (r: Request) => Promise<Asked>; openCard?: (id: string) => void; onStopped?: () => void };

/** Words only: the state is never told by a colour or a motion alone. */
const STATE_CLASS: Record<string, string> = { 'waiting on a card': 'chip warn', running: 'chip strong', queued: 'chip line', blocked: 'chip warn' };

export function Work({ bridge, state, cards, conn, now, send, openCard, onStopped }: Props) {
  // Stop all's one confirmation is open; what the last Stop came back with.
  const [confirming, setConfirming] = useState(false);
  const [said, setSaid] = useState('');
  const rows = workRows(state, cards, now);
  const running = liveCount(rows);
  const may = !!send && !!bridge && bridge.kind === 'app' && canControl(conn);
  const ask = stopAllConfirm(running);

  // Stop on a task: one click, no confirmation (OD-7).
  const stop = (id: string) => {
    const arg = stopOne(id);
    if (!send || !arg) return;
    setSaid('');
    send({ what: 'task.cancel', arg }).then(() => { setSaid(`Stopped ${id}.`); onStopped?.(); }, (e: unknown) => setSaid(e instanceof Error ? e.message : String(e)));
  };
  // Stop all, after its one confirmation.
  const stopAll = () => {
    if (!send) return;
    setConfirming(false);
    setSaid('');
    send({ what: 'task.cancel', arg: { all: true } }).then(() => { setSaid('Stopped every running task.'); onStopped?.(); }, (e: unknown) => setSaid(e instanceof Error ? e.message : String(e)));
  };

  if (!state) return <main className="main"><h1 className="title">Work</h1><div className="empty">Waiting for the daemon's state.</div></main>;
  return (
    <main className="main">
      <div className="head-row">
        <div className="stack" style={{ gap: 6 }}>
          <h1 className="title">Work</h1>
          <div className="sub">{state.mission_id ? `mission ${state.mission_id}` : 'no mission open'} · {running} running · {rows.length} {rows.length === 1 ? 'task' : 'tasks'}</div>
        </div>
        {may && ask && !confirming && <button type="button" className="btn" onClick={() => setConfirming(true)}>Stop all</button>}
      </div>
      {may && ask && confirming && (
        <div className="card gold row" role="group" aria-label="Stop all">
          <button type="button" className="btn" onClick={stopAll}>{ask}</button>
          <button type="button" className="btn small" onClick={() => setConfirming(false)}>Keep them running</button>
        </div>
      )}
      {!may && running > 0 && <div className="empty">{bridge?.kind === 'fixture' ? 'Sample data: there is no daemon to stop.' : noControlWords(conn)}</div>}
      {said && <div className="daemon-line" role="status">{said}</div>}
      <div className="stack">
        {rows.length === 0 && <div className="empty">No task in this mission yet.</div>}
        {rows.map((r) => (
          <article key={r.id} className="card work-row" data-state={r.state}>
            <div className="row">
              <strong>{r.role}</strong>
              <span className={STATE_CLASS[r.state] ?? 'chip'}>{r.state}</span>
              <span className="time mono">{r.id}</span>
              {r.elapsed && <span className="time">{r.elapsed}</span>}
              <span className="time">{r.tokens.toLocaleString('en')} tokens</span>
              <span className="push" />
              {may && LIVE.includes(r.state) && <button type="button" className="btn small" aria-label={`Stop ${r.id}`} onClick={() => stop(r.id)}>Stop</button>}
            </div>
            {r.prompt && <div className="doing">{r.prompt}</div>}
            {r.card && (openCard
              ? <div className="row"><button type="button" className="btn small" onClick={() => openCard(r.card!)}>Open the card</button><span className="time mono">{r.card}</span></div>
              : <div className="time">Waiting on card <span className="mono">{r.card}</span></div>)}
          </article>
        ))}
      </div>
    </main>
  );
}
