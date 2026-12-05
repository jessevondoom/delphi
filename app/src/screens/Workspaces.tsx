import type { KeyboardEvent } from 'react';
import type { Bridge } from '../bridge.ts';
import type { Conn } from '../types.ts';
import { footerWords, rows, type Row, type WorkspaceList } from '../workspaces.ts';
import { CopyButton, StartButton, StopWorkspaceButton } from './Start.tsx';

function Body({ r }: { r: Row }) {
  return (
    <>
      <span className="daemon-head">
        <b>{r.name}</b>
        <span className="daemon-state" data-state={r.state}>{r.state}</span>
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
 * this window is attached to also has Stop workspace, when its key holds `control` (spec 138a §2.3). One with no daemon shows the
 * command that starts it, with a copy button, and, in a home this app holds a paired key for, Start (spec 138a §2.6), which
 * attaches once the daemon is ready. Nothing in it moves.
 */
export function Workspaces({ list, current, conn, onChoose, bridge = null }: { list: WorkspaceList; current: string | null; conn: Conn | null; onChoose: (hash: string) => void; bridge?: Bridge | null }) {
  const footer = footerWords(conn);
  return (
    <div className="ws-list" onKeyDown={arrows}>
      {list.workspaces.length === 0 && <div className="daemon-line">No workspace in {list.home}.</div>}
      {rows(list, current).map((r) => r.attachable ? (
        <div key={r.hash} className="ws-item">
          <button type="button" className={r.current ? 'card link daemon ws-row on' : 'card link daemon ws-row'} data-state={r.state} aria-current={r.current ? 'true' : undefined} onClick={() => onChoose(r.hash)}>
            <Body r={r} />
          </button>
          {bridge && canStop(r, conn) && <StopWorkspaceButton bridge={bridge} />}
        </div>
      ) : (
        <div key={r.hash} className="card daemon" data-state={r.state}>
          <Body r={r} />
          {bridge && r.startable && <StartButton bridge={bridge} hash={r.hash} onStarted={onChoose} />}
          {r.command ? <><span className="daemon-line">{r.startable && bridge?.startWorkspace ? 'Or run this in a terminal:' : 'To start it, run this in a terminal:'}</span><CopyButton command={r.command} /></> : <span className="daemon-line">Start it in a terminal.</span>}
        </div>
      ))}
      {list.overflow && <div className="daemon-line ws-overflow">{list.overflow}</div>}
      {footer && <div className="muted ws-footer">{footer}</div>}
    </div>
  );
}
