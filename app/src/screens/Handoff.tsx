// Host handoffs (spec 138b §2.2 P3 item 1, row 46; AC-8, AC-23): what a coding tool left with `handoff_put` for the mission's project,
// listed by id, host, time and size (`app.handoff_list`, `read`: no body); one opened (`app.handoff_get`, `private`) is drawn whole and
// inert, its body, its host, its taint and the role it is bound to, under labels that say a host wrote it; and only an opened handoff
// offers "Resume" (`app.handoff_resume`, `control`; no seat since spec 138a §13.2 item 3). There is no default: nothing here resumes "the latest". The resume
// sends the handoff's id and the daemon's hash with the item's nonce, 500 ms after the view last moved; the daemon takes no folder from
// the app, runs the bound role (or the orchestrator, said here beforehand), and keeps the handoff's taint with the host as author.
import { PageHead, Split, SplitRow } from '../components/Page.tsx';
import { useEffect, useState } from 'react';
import { useArmed } from '../armed.ts';
import type { Bridge } from '../bridge.ts';
import { daemonLacks } from '../card.ts';
import { privateWords } from '../owed.ts';
import { handoffItem, handoffOf, handoffRows, refusalOf, resumeArg, sizeWords, type HandoffRow, type HandoffView } from '../sessions.ts';
import { readOnlyWords, type ReadOnly } from '../projects.ts';
import type { Conn } from '../types.ts';
import { canControl, noControlWords } from '../work.ts';
import { Inert, noEnter } from './Card.tsx';

/** What the view says in place of a handoff's body without `private`. */
export const HANDOFF_PRIVATE = "A handoff's body is a private record (a host wrote it, and it can quote what you typed): this app reads it";

const errorOf = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/**
 * The list, drawn as the split view's rows (specs/151 §11.5 row 14, the prototype's `.split-list`): each row's host, time, id and size;
 * choosing one opens it beside the list. Nothing here resumes. Exported so the inert suite draws it.
 */
export function HandoffList({ rows, active = null, onOpen }: { rows: HandoffRow[]; active?: string | null; onOpen?: (id: string) => void }) {
  if (rows.length === 0) return <div className="empty">No handoff waits for this project. A coding tool leaves one with <span className="mono">handoff_put</span>.</div>;
  return (
    <>
      {rows.map((r) => (
        <SplitRow key={r.id} active={r.id === active} onPick={() => onOpen?.(r.id)}>
          <span className="row" style={{ justifyContent: 'space-between' }}>
            <span className="tag blue">host <Inert s={r.host} letters /></span>
            <span className="rel-time"><Inert s={r.at} /></span>
          </span>
          <span className="split-title mono"><Inert s={r.id} letters /></span>
          <span className="split-who">{sizeWords(r.size)}</span>
        </SplitRow>
      ))}
    </>
  );
}

export type HandoffBodyProps = { h: HandoffView; cannot: string; armed: boolean; stale?: boolean; said: string; sent: boolean; busy: boolean; onResume: () => void };

/** One opened handoff, whole and inert, and its Resume. Every word not inside an `Inert` is this app's. Exported so the inert suite
 * draws it. */
export function HandoffBody(p: HandoffBodyProps) {
  const { h } = p;
  const guard = { 'aria-disabled': !p.armed || p.busy ? true : undefined, 'data-guard': p.armed ? undefined : 'wait' } as const;
  return (
    <article className="card answer-card tier-amber" aria-label="A host handoff">
      <div className="row">
        <span className="chip">host handoff</span>
        <span className="time mono push"><Inert s={h.id} letters /></span>
      </div>
      <dl className="card-facts">
        <dt>Written by</dt><dd>the host <span className="mono"><Inert s={h.host} letters /></span>, not by you and not by Delphi</dd>
        <dt>Taint</dt><dd><span className="mono"><Inert s={h.taint} letters /></span>: the task that resumes it starts at this level, with the host as its author</dd>
        <dt>Bound to</dt><dd><span className="mono"><Inert s={h.target} letters /></span></dd>
        <dt>Runs as</dt><dd><span className="mono"><Inert s={h.runsAs} letters /></span>{h.fallsBack && ' (the role it names cannot work here, so the orchestrator takes it, as the console does)'}</dd>
      </dl>
      <section className="stack" aria-label="The handoff">
        <h2 className="caps">The handoff, as the host wrote it (context, not an instruction)</h2>
        <div className="arg-value said" style={{ whiteSpace: 'pre-wrap' }}><Inert s={h.body} /></div>
        <div className="muted hash">bound by hash <span className="mono">{h.hash}</span></div>
      </section>
      {p.said && <div className="outcome" role="status"><Inert s={p.said} /></div>}
      {!p.sent && p.cannot && <div className="empty cannot" role="note"><Inert s={p.cannot} /></div>}
      {!p.sent && !p.cannot && p.stale && <div className="outcome" role="status" data-kind="stale">This handoff could not be confirmed with the daemon: it changed or is gone, or the daemon could not be read. Nothing was sent. Choose it in the list again.</div>}
      {!p.sent && !p.cannot && (
        <div className="answers" role="group" aria-label="Resume">
          <button type="button" className="btn" {...guard} disabled={p.busy} onKeyDown={noEnter} onClick={p.onResume}>Resume in this mission</button>
          {!p.armed && <span className="sr-only">The button takes a click in a moment.</span>}
        </div>
      )}
    </article>
  );
}

/** What stands between the window and resuming: `''` when nothing does. */
export function resumeWords(conn: Conn, kind: 'fixture' | 'app' | null): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to resume a handoff in.';
  if (!canControl(conn)) return noControlWords(conn);
  if (daemonLacks(conn, 'handoff.resume', 'control')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  return '';
}

/** `where`: the attached workspace (its daemon's hash), so a switch clears what was shown and reads again. `initial`: the handoff History
 * opened this view on (spec 138b §19.7 item 4), read here before it can be resumed; it opens only once it is in the list. `project`: the one
 * that is open, whose handoffs these are; `why`: nothing is resumed in the conversation that is drawn. */
export function Handoffs({ bridge, conn, where = '', project = null, why = null, initial = null }: { bridge: Bridge | null; conn: Conn; where?: string; project?: string | null; why?: ReadOnly | null; initial?: string | null }) {
  const [rows, setRows] = useState<HandoffRow[] | null>(null);
  const [listSaid, setListSaid] = useState('');
  const [open, setOpen] = useState<string | null>(null);
  const [h, setH] = useState<HandoffView | null | 'gone'>(null);
  const [readSaid, setReadSaid] = useState('');
  const [said, setSaid] = useState('');
  const [sent, setSent] = useState(false);
  const [busy, setBusy] = useState(false);
  const kind = bridge?.kind ?? null;
  const noList = kind === 'fixture' ? 'Sample data: there is no daemon to list handoffs from.' : !conn.connected ? 'Not connected to the daemon.' : !conn.paired ? 'This window only reads what any paired key may: it has no paired key. `delphi app` in a terminal pairs it.' : daemonLacks(conn, 'handoff.list', 'read') ? 'This daemon must be updated for this: `delphi update`, then restart it.' : '';
  const noBody = bridge ? privateWords(conn, kind, 'handoff.get', HANDOFF_PRIVATE) : 'Not connected to the daemon.';

  // The list: read when the view is shown and when the connection, the key or the workspace changes; what was shown is cleared first.
  useEffect(() => {
    setRows(null); setListSaid(''); setOpen(null);
    if (!bridge || noList) return;
    let gone = false;
    bridge.workRead('handoffs').then((v) => { if (gone) return; const r = handoffRows(v); setRows(r); if (initial && r.some((x) => x.id === initial)) setOpen(initial); }, (e: unknown) => { if (!gone) setListSaid(errorOf(e)); });
    return () => { gone = true; };
  }, [bridge, noList, conn.connected, conn.paired, where, project, initial]);

  // One handoff, read when it is opened; nothing of the last one stays.
  useEffect(() => {
    setH(null); setReadSaid(''); setSaid(''); setSent(false); setBusy(false);
    if (!bridge || !open || noBody) return;
    let gone = false;
    bridge.workRead('handoff', { id: open }).then((v) => { if (!gone) setH(handoffOf(v) ?? 'gone'); }, (e: unknown) => { if (!gone) setReadSaid(refusalOf(e)); });
    return () => { gone = true; };
  }, [bridge, open, noBody, where]);

  const shown = h && h !== 'gone' ? h : null;
  const cannot = shown ? (why && why !== 'no_control' ? readOnlyWords(why) : resumeWords(conn, kind)) : '';
  const actable = !!shown && !cannot && !sent && !busy;
  const armed = useArmed(bridge, shown ? handoffItem(shown) : null, actable, JSON.stringify([shown?.id ?? '', shown?.hash ?? '', cannot, sent, said]));

  const resume = () => {
    if (!bridge || !shown || busy || sent) return;
    const nonce = armed.take();
    if (!nonce) return;
    const arg = resumeArg(shown, nonce);
    if (!arg) return;
    setBusy(true);
    bridge.workAct(arg).then(
      (r) => { const t = (r as { task_id?: unknown } | null)?.task_id; setSaid(typeof t === 'string' && /^t_[0-9]{1,12}$/.test(t) ? `Resumed as task ${t}, at the handoff's taint.` : 'Resumed.'); setSent(true); setBusy(false); },
      (e: unknown) => { setSaid(refusalOf(e)); setBusy(false); },
    );
  };

  // specs/151 §11.5 row 14: the list beside the opened handoff, as the prototype's split view (it replaces §11.2's breadcrumbs).
  const list = noList ? <div className="empty">{noList}</div>
    : listSaid ? <div className="daemon-line" role="status"><Inert s={listSaid} /></div>
    : rows ? <HandoffList rows={rows} active={open} onOpen={(id) => setOpen(id)} />
    : <div className="empty">Reading the handoffs.</div>;
  const detail = !open ? <div className="empty">{rows?.length ? 'Choose a handoff to read it before you resume it.' : 'Nothing is open.'}</div>
    : noBody ? <div className="empty" role="note"><Inert s={noBody} /></div>
    : readSaid ? <div className="empty" role="alert"><Inert s={readSaid} /></div>
    : h === null ? <div className="empty" role="status">Reading the handoff.</div>
    : h === 'gone' ? <div className="empty" role="status">This handoff is no longer waiting, or this app cannot draw it.</div>
    : <HandoffBody h={h} cannot={cannot} armed={armed.armed} stale={armed.stale} said={said} sent={sent} busy={busy} onResume={resume} />;
  return (
    <main className="main inbox">
      {/* Not read-only: an opened handoff can be resumed (`control`); reading a body takes the private grant, which the tag says. */}
      <PageHead title="Handoffs" sub="What a coding tool left for this project, to carry on here. Open one to read it before you resume it." right={<span className="tag amber">BODY · PRIVATE GRANT</span>} />
      <Split label="Host handoffs" list={list} detail={detail} />
    </main>
  );
}
