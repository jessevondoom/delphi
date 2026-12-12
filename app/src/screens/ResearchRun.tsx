// Spec 138b §18.2 P9 (row 53, `/research`): on the Research front page, "Research this" beside the search, and the running research
// with a Cancel on each row (spec 151 §2.3 item 1, the prototype's front page). The question is the search's typed text; a cancel names
// the run's id. One layout in every state (AC-18, H3): the control's slot and the running rows keep their size whether they show a
// button, a notice, a run or nothing. Every daemon string is a text node, and the labels are the daemon's fixed words.
import { useCallback, useEffect, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { escapeHidden } from '../inert.ts';
import { ageWords, askRequest, askSeatWords, cancelRequest, researchCannot, researchRefused, RUN_ROWS, runsOf, type Run } from '../research.ts';
import type { Request } from '../requests.ts';
import type { Conn } from '../types.ts';

export type ResearchState = {
  cannot: string;
  runs: Run[] | null;
  said: string;
  busy: string;
  ask: (typed: string) => void;
  cancel: (runId: string) => void;
};

/** The front page's research state: the running list, read when shown, at each new attachment and after a question or a cancel. */
/** `send` is the app frame's request (App.tsx, the one place that asks); none in a window that may not ask. */
export function useResearch(bridge: Bridge | null, conn: Conn | null, send?: (r: Request) => Promise<unknown>): ResearchState {
  const cannot = researchCannot(conn, bridge?.kind === 'fixture') || (send ? '' : 'This window cannot ask the daemon.');
  const [runs, setRuns] = useState<Run[] | null>(null);
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState('');
  const [tick, setTick] = useState(0);
  const epoch = conn?.epoch;
  useEffect(() => {
    if (!bridge || cannot) return;
    let gone = false;
    bridge.researchRunning().then(
      (r) => { if (gone) return; const v = runsOf(r); if (v) setRuns(v); else setSaid('The daemon sent a running list this app does not read.'); },
      (e: unknown) => { if (!gone) { setRuns(null); setSaid(researchRefused(e)); } },
    );
    return () => { gone = true; };
  }, [bridge, cannot, epoch, tick]);
  const act = useCallback((req: Request | null, doing: string, done: string) => {
    if (!send || !req || busy) return;
    setBusy(doing);
    send(req).then(
      () => { setBusy(''); setSaid(done); setTick((t) => t + 1); },
      (e: unknown) => { setBusy(''); setSaid(researchRefused(e)); setTick((t) => t + 1); },
    );
  }, [send, busy]);
  return {
    cannot,
    runs,
    said,
    busy,
    ask: (typed) => act(askRequest(typed), 'ask', 'Asked: the run appears under Running research.'),
    cancel: (runId) => act(cancelRequest(runId), runId, 'Cancelled.'),
  };
}

/** "Research this", beside the search: a button, or in its place a notice of the same size (H3). */
export function ResearchThis({ r, conn, typed }: { r: ResearchState; conn: Conn | null; typed: string }) {
  const seat = askSeatWords(conn);
  const why = r.cannot || seat;
  return (
    <span className="research-this">
      {r.cannot ? <span className="notice research-hold" role="status" title={escapeHidden(r.cannot)}>{escapeHidden(r.cannot)}</span>
        : <button type="button" className="btn" disabled={!!seat || !askRequest(typed) || !!r.busy} title={why || undefined} onClick={() => r.ask(typed)}>{r.busy === 'ask' ? 'Asking…' : 'Research this'}</button>}
    </span>
  );
}

/** The running research: `RUN_ROWS` rows always, each a run with its Cancel, or a placeholder; then one status line. */
export function RunningResearch({ r, conn }: { r: ResearchState; conn: Conn | null }) {
  const seat = r.cannot ? '' : askSeatWords(conn);
  const rows = Array.from({ length: RUN_ROWS }, (_, i) => r.runs?.[i] ?? null);
  const empty = r.cannot ? '—' : r.runs === null ? '…' : r.runs.length === 0 ? 'No research is running.' : '';
  const status = escapeHidden(r.cannot || r.said || seat);
  return (
    <section className="stack" style={{ gap: 8 }} aria-label="Running research">
      <div className="head-row"><h2 className="caps">Running research</h2><span className="rel-time">a new question needs the driver seat; a Cancel does not</span></div>
      <div className="card running-research">
        {rows.map((run, i) => (
          <div key={i} className="setting-row run-row">
            {run ? (
              <>
                <span><strong>{escapeHidden(run.label)}</strong> <span className="rel-time">{run.state} · {ageWords(run.ageS)} · <span className="mono">{escapeHidden(run.runId)}</span></span></span>
                <button type="button" className="btn push" disabled={!!r.busy} onClick={() => r.cancel(run.runId)}>{r.busy === run.runId ? 'Cancelling…' : 'Cancel'}</button>
              </>
            ) : <span className="muted">{i === 0 ? empty : ''}</span>}
          </div>
        ))}
        <div className="rel-time research-note" role="status" title={status || undefined}>{status || ' '}</div>
      </div>
    </section>
  );
}
