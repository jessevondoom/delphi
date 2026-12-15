import { useState, type KeyboardEvent } from 'react';
import type { Bridge } from '../bridge.ts';
import { escapeHidden } from '../inert.ts';
import { refusalWords } from '../requests.ts';
import type { Conn } from '../types.ts';
import { canStopElsewhere, footerWords, rows, shortcuts, stateDot, stopElsewhereConfirm, type Row, type WorkspaceList } from '../workspaces.ts';
import { CopyButton, StartButton, StopWorkspaceButton } from './Start.tsx';

/** What Stop on another workspace shows: the button, or its one confirmation, and what the last Stop came back with. */
export type StopElsewhereState = { confirming: boolean; busy: boolean; said: string };

/**
 * Stop on a running workspace this window is not attached to, as drawn (spec 138b §2.5 H4). With `ask` (running tasks, OD-5) the
 * first click opens one confirmation whose button names the count; without, one click stops it. Every word is fixed or built from the
 * count; what the bridge said back is a text node.
 */
export function StopElsewhereView({ ask, s, onStop, onAsk, onKeep }: { ask: string | null; s: StopElsewhereState; onStop: () => void; onAsk: () => void; onKeep: () => void }) {
  return (
    <span className="copy-line" role="group" aria-label="Stop this workspace">
      {ask && s.confirming ? (
        <>
          <button type="button" className="btn small" disabled={s.busy} onClick={onStop}>{ask}</button>
          <button type="button" className="btn small" onClick={onKeep}>Keep it running</button>
        </>
      ) : <button type="button" className="btn small" disabled={s.busy} onClick={ask ? onAsk : onStop}>Stop</button>}
      {s.said && <span className="muted" role="status">{s.said}</span>}
    </span>
  );
}

/** A refusal as Stop shows it: one line, its hidden characters shown as marks (it can carry the other daemon's words). */
export const stopRefusal = (e: unknown): string => escapeHidden(refusalWords(e));

/** [`StopElsewhereView`] with its state: the click sends the row's hash to the bridge and nothing else. */
function StopElsewhereButton({ bridge, hash, running }: { bridge: Bridge; hash: string; running: number | null }) {
  const [s, set] = useState<StopElsewhereState>({ confirming: false, busy: false, said: '' });
  const stopElsewhere = bridge.stopElsewhere;
  if (!stopElsewhere) return null;
  const onStop = () => {
    set({ confirming: false, busy: true, said: '' });
    stopElsewhere(hash).then(
      () => set({ confirming: false, busy: true, said: 'Stopping.' }),
      (e: unknown) => set({ confirming: false, busy: false, said: stopRefusal(e) }),
    );
  };
  return <StopElsewhereView ask={stopElsewhereConfirm(running)} s={s} onStop={onStop} onAsk={() => set({ ...s, confirming: true, said: '' })} onKeep={() => set({ ...s, confirming: false })} />;
}

/** `n`: the shortcut's number (⌘1 to ⌘9, spec 138b-A8 §19.3 item 2), for a running workspace among the first nine. */
function Body({ r, n, mac }: { r: Row; n?: number; mac: boolean }) {
  return (
    <>
      <span className="daemon-head">
        <span className={`live-dot ${stateDot(r.state)}`} aria-hidden="true" />
        <b>{r.name}</b>
        <span className="daemon-state" data-state={r.state}>{r.state}</span>
        {n !== undefined && <span className="kbd-hint" aria-label={`shortcut ${mac ? 'Command' : 'Control'} ${n}`}>{mac ? '⌘' : 'Ctrl+'}{n}</span>}
      </span>
      {r.path && <span className="muted mono daemon-path">{r.path}</span>}
      {r.lines.map((l) => <span key={l} className="daemon-line">{l}</span>)}
      {r.needsYou && <span className="daemon-needs">{r.needsYou}</span>}
    </>
  );
}

/** Up and down move between the rows' buttons; Enter on one attaches (it is a button); Escape is the dialog's. */
function arrows(e: KeyboardEvent<HTMLDivElement>) {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
  const all = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('button.ws-row')];
  if (!all.length) return;
  e.preventDefault();
  const at = all.indexOf(document.activeElement as HTMLButtonElement);
  all[(at + (e.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length]?.focus();
}

/** Stop workspace is offered on the attached workspace's row only, when this window's key holds `control` (spec 138a §2.3 item 3). */
const canStop = (r: Row, conn: Conn | null): boolean => r.attachable && r.current && !!conn?.connected && !!conn.paired && (conn.grants ?? []).includes('control');

/**
 * The list the workspace name opens (spec 136 §3.6): one row per workspace of the home, running or not, in the order of
 * `workspaces.ts`. A running one is a button that attaches, and nothing more: a row that needs you says where to answer. The one
 * this window is attached to also has Stop workspace, when its key holds `control` (spec 138a §2.3); every other running one has
 * Stop, on a short-lived connection of its own, confirmed once when tasks run there (spec 138b H4). One with no daemon shows the
 * command that starts it, with a copy button, and, in a home this app holds a paired key for, Start (spec 138a §2.6), which
 * attaches once the daemon is ready. Nothing in it moves.
 */
export function Workspaces({ list, current, conn, onChoose, bridge = null, mac = true }: { list: WorkspaceList; current: string | null; conn: Conn | null; onChoose: (hash: string) => void; bridge?: Bridge | null; mac?: boolean }) {
  const footer = footerWords(conn);
  const keys = shortcuts(list);
  return (
    <div className="ws-list" onKeyDown={arrows}>
      {list.workspaces.length === 0 && <div className="daemon-line">No workspace in {list.home}.</div>}
      {rows(list, current).map((r) => r.attachable ? (
        <div key={r.hash} className="ws-item">
          <button type="button" className={r.current ? 'card link daemon ws-row on' : 'card link daemon ws-row'} data-state={r.state} aria-current={r.current ? 'true' : undefined} onClick={() => onChoose(r.hash)}>
            <Body r={r} n={keys.get(r.hash)} mac={mac} />
          </button>
          {bridge && canStop(r, conn) && <StopWorkspaceButton bridge={bridge} />}
          {bridge && canStopElsewhere(r, conn) && <StopElsewhereButton bridge={bridge} hash={r.hash} running={r.running} />}
        </div>
      ) : (
        <div key={r.hash} className="card daemon" data-state={r.state}>
          <Body r={r} mac={mac} />
          {bridge && r.startable && <StartButton bridge={bridge} hash={r.hash} onStarted={onChoose} />}
          {r.command ? <><span className="daemon-line">{r.startable && bridge?.startWorkspace ? 'Or run this in a terminal:' : 'To start it, run this in a terminal:'}</span><CopyButton command={r.command} /></> : <span className="daemon-line">Start it in a terminal.</span>}
        </div>
      ))}
      {list.overflow && <div className="daemon-line ws-overflow">{list.overflow}</div>}
      {footer && <div className="muted ws-footer">{footer}</div>}
    </div>
  );
}
