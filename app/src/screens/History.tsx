// The project history, read-only (spec 138b §2.2 P1 item 4, AC-6; spec 102 §5.1's operator view): the exchange records `history.view`
// returns for the open mission's project, newest first, and the project report. It is under the `private` grant: without it the view
// says what the grant is and how to give it, and shows nothing else. With history off it says so, and nothing else. Every string is the
// daemon's, escaped by the bridge and drawn as text; nothing here exports, copies, pins or saves, and nothing here moves.
import { Narrow, PageHead } from '../components/Page.tsx';
import { useEffect, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { escapeHidden } from '../inert.ts';
import { privateWords } from '../owed.ts';
import type { Conn } from '../types.ts';

type Rec = {
  id?: string; at?: string; mission?: string; trigger?: string; kind?: string; status?: string;
  prompt?: { text?: string; cut?: boolean } | null;
  reply?: { label?: string; asked?: string; did?: string; open?: string } | null;
  outcome?: { value?: string; provenance?: string };
  artifacts?: { artifact?: string; log?: string }[];
};
export type HistoryView = {
  state?: string; message?: string | null; project?: string; capture?: string; setting?: string;
  records?: Rec[]; total?: number; hidden?: number; verified?: number; chain_broken?: number; unverifiable?: number;
  report?: { text?: string | null; error?: string | null };
};

const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const num = (v: unknown): number => (typeof v === 'number' && Number.isFinite(v) ? v : 0);

/** The view's content for one reply of `history.view`. Exported so the inert suite draws it. */
export function HistoryBody({ view }: { view: HistoryView }) {
  if (view.state === 'off' || view.state === 'unreadable') return <div className="empty">{str(view.message) || 'The project history is off.'}</div>;
  if (view.state === 'empty') return <div className="empty">{str(view.message)}</div>;
  const records = Array.isArray(view.records) ? view.records : [];
  return (
    <div className="stack">
      <div className="sub">project {str(view.project)} · capture {str(view.capture)} · {num(view.total)} records ({num(view.verified)} verified, {num(view.chain_broken)} with a broken chain, {num(view.unverifiable)} unverifiable){num(view.hidden) > 0 ? ` · ${num(view.hidden)} older not shown` : ''}</div>
      {view.message && <div className="daemon-line" role="status">{str(view.message)}</div>}
      {records.map((r, i) => (
        <article key={`${str(r.id)}-${i}`} className="card">
          <div className="row">
            <strong>{str(r.kind)}</strong>
            <span className="chip line">{str(r.status)}</span>
            <span className="time">{str(r.at)}</span>
            <span className="time mono">{str(r.id)}</span>
            <span className="push" />
            <span className="time">{str(r.trigger)}{r.outcome ? ` · ${str(r.outcome.value)} (${str(r.outcome.provenance)})` : ''}</span>
          </div>
          {r.prompt && str(r.prompt.text) && <div className="doing" style={{ whiteSpace: 'pre-wrap' }}>{str(r.prompt.text)}{r.prompt.cut ? ' … (cut)' : ''}</div>}
          {r.reply && (
            <div className="time" style={{ whiteSpace: 'pre-wrap' }}>
              {str(r.reply.label)}: asked {str(r.reply.asked)}; did {str(r.reply.did)}; open {str(r.reply.open)}
            </div>
          )}
          {Array.isArray(r.artifacts) && r.artifacts.length > 0 && <div className="time mono">{r.artifacts.map((a) => str(a.artifact)).join(', ')}</div>}
        </article>
      ))}
      {view.report && (str(view.report.text) || str(view.report.error)) && (
        <section className="card" aria-label="Project report">
          <strong>Project report</strong>
          <div className="time" style={{ whiteSpace: 'pre-wrap' }}>{str(view.report.text) || str(view.report.error)}</div>
        </section>
      )}
    </div>
  );
}

/** `where`: the attached workspace (its daemon's hash), so a switch between workspaces clears what was shown and reads again. */
export function History({ bridge, conn, where = '' }: { bridge: Bridge | null; conn: Conn; where?: string }) {
  const [view, setView] = useState<HistoryView | null>(null);
  const [said, setSaid] = useState('');
  const blocked = privateWords(conn, bridge?.kind ?? null);
  // Read once when the view is shown, and again when the connection, the key or the workspace changes; never on a timer. What was
  // shown is cleared first, so another workspace's records are never drawn under this one.
  useEffect(() => {
    setView(null);
    setSaid('');
    if (!bridge || blocked) return;
    let gone = false;
    bridge.privy('history').then((v) => { if (!gone) setView((v ?? {}) as HistoryView); }, (e: unknown) => { if (!gone) setSaid(escapeHidden(e instanceof Error ? e.message : String(e))); });
    return () => { gone = true; };
  }, [bridge, blocked, conn.connected, conn.paired, where]);
  return (
    <main className="main">
      <PageHead title="History" sub="Read-only: your exchanges with the agents in this project, as Delphi recorded them." right={<span className="tag amber">READ-ONLY · PRIVATE GRANT</span>} />
      <Narrow>{blocked ? <div className="empty">{blocked}</div> : said ? <div className="daemon-line" role="status">{said}</div> : view ? <HistoryBody view={view} /> : <div className="empty">Reading the history.</div>}</Narrow>
    </main>
  );
}
