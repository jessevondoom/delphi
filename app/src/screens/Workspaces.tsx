import type { KeyboardEvent } from 'react';
import type { Conn } from '../types.ts';
import { footerWords, rows, type Row, type WorkspaceList } from '../workspaces.ts';
import { CopyButton } from './Start.tsx';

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

/**
 * The list the workspace name opens (spec 136 §3.6): one row per workspace of the home, running or not, in the order of
 * `workspaces.ts`. A running one is a button that attaches, and nothing more: a row that needs you says where to answer. One with
 * no daemon shows the command that starts it, with a copy button; nothing here starts a process. Nothing in it moves.
 */
export function Workspaces({ list, current, conn, onChoose }: { list: WorkspaceList; current: string | null; conn: Conn | null; onChoose: (hash: string) => void }) {
  const footer = footerWords(conn);
  return (
    <div className="ws-list" onKeyDown={arrows}>
      {list.workspaces.length === 0 && <div className="daemon-line">No workspace in {list.home}.</div>}
      {rows(list, current).map((r) => r.attachable ? (
        <button key={r.hash} type="button" className={r.current ? 'card link daemon ws-row on' : 'card link daemon ws-row'} data-state={r.state} aria-current={r.current ? 'true' : undefined} onClick={() => onChoose(r.hash)}>
          <Body r={r} />
        </button>
      ) : (
        <div key={r.hash} className="card daemon" data-state={r.state}>
          <Body r={r} />
          {r.command ? <><span className="daemon-line">To start it, run this in a terminal:</span><CopyButton command={r.command} /></> : <span className="daemon-line">Start it in a terminal.</span>}
        </div>
      ))}
      {list.overflow && <div className="daemon-line ws-overflow">{list.overflow}</div>}
      {footer && <div className="muted ws-footer">{footer}</div>}
    </div>
  );
}
