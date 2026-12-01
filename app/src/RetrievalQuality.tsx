import { useEffect, useState } from 'react';
import type { Bridge } from './bridge.ts';
import { EVAL_HISTORY, gapWords, latest, metric, millis, newestFirst, parseHistory, qualityRows, signed, VIEW_WORDS, VIEWS, type EvalHistory, type EvalSeries } from './quality.ts';

/** How many runs a series shows before "all runs". */
const SHOWN = 10;

function Runs({ s }: { s: EvalSeries }) {
  const [all, setAll] = useState(false);
  const runs = newestFirst(s, all ? s.runs.length : SHOWN);
  return (
    <div className="stack" style={{ gap: 6 }}>
      <div className="table-wrap">
        <table className="table" style={{ minWidth: 0 }}>
          <thead><tr><th>Run</th><th>Trigger</th><th>recall@10</th><th>recall@20</th><th>nDCG@10</th><th>change</th><th>MRR</th><th>p95 ms</th><th>vector leg</th></tr></thead>
          <tbody>
            {runs.map((r) => (
              <tr key={r.run}>
                <td className="time">{r.run}</td><td>{r.trigger}</td><td>{metric(r.recall10)}</td><td>{metric(r.recall20)}</td><td>{metric(r.ndcg10)}</td>
                <td>{signed(r.change)}</td><td>{metric(r.mrr)}</td><td>{millis(r.p95_ms)}</td><td>{metric(r.vector_leg)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {s.runs.length > SHOWN && <button type="button" className="btn" aria-expanded={all} onClick={() => setAll(!all)}>{all ? `The newest ${SHOWN} runs` : `All ${s.runs.length} runs`}</button>}
      {s.runs_total > s.runs.length && <div className="muted" style={{ fontSize: 12 }}>{s.runs_total - s.runs.length} older runs are in the ledger; `delphi kb eval history` prints them all.</div>}
    </div>
  );
}

/**
 * The knowledge view's "Retrieval quality" panel (spec 140 §2.6 item 6, slice H): the golden set's ledger, both views of every run
 * side by side (spec 140 §10). It reads; nothing here starts a run.
 */
export function RetrievalQuality({ bridge }: { bridge: Bridge | null }) {
  const [h, setH] = useState<EvalHistory | null>(null);
  const [problem, setProblem] = useState('');
  useEffect(() => {
    if (!bridge) return;
    let gone = false;
    bridge.kb(EVAL_HISTORY)
      .then((r) => { if (gone) return; if (r.status === 200) setH(parseHistory(r.body)); else setProblem(`the daemon answered ${r.status}`); })
      .catch((e: unknown) => { if (!gone) setProblem(e instanceof Error ? e.message : String(e)); });
    return () => { gone = true; };
  }, [bridge]);

  const rows = h ? qualityRows(h) : [];
  return (
    <section className="stack" aria-labelledby="rq">
      <h2 id="rq" className="caps">Retrieval quality</h2>
      <p className="muted" style={{ fontSize: 13 }}>How well the knowledge base’s search finds what your golden set expects, run by run, from the daemon’s ledger. Each run is scored in two views.</p>
      {problem ? <div className="empty">The retrieval-quality history could not be read: {problem}.</div>
        : !h ? <div className="empty">Reading the history.</div>
        : rows.length === 0 ? <div className="empty">No run yet. `delphi kb eval run` makes one; the daemon runs one every `[retrieval] eval_every_days` while idle.</div>
        : rows.map((row) => (
          <div key={`${row.set}-${row.path}`} className="card stack" style={{ gap: 12 }}>
            <strong>Set v{row.set}, {row.path} path</strong>
            <div className="tiles" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(260px, 1fr))' }}>
              {VIEWS.map((v) => {
                const s = row.views[v];
                const last = latest(s);
                return (
                  <div key={v} className="stack" style={{ gap: 4 }} aria-label={`${v} view`}>
                    <span className="row" style={{ fontSize: 12 }}><span className="chip line">{v} view</span></span>
                    <span className="muted" style={{ fontSize: 12 }}>{VIEW_WORDS[v]}</span>
                    {last ? (
                      <>
                        <span style={{ fontSize: 15 }}>nDCG@10 <strong>{metric(last.ndcg10)}</strong> · recall@10 <strong>{metric(last.recall10)}</strong></span>
                        <span style={{ fontSize: 13, color: 'var(--text2)' }}>{s!.trend}</span>
                      </>
                    ) : <span className="muted" style={{ fontSize: 13 }}>No run in this view.</span>}
                  </div>
                );
              })}
            </div>
            {gapWords(row.gap) && <div style={{ fontSize: 13 }}>{gapWords(row.gap)}</div>}
            {VIEWS.map((v) => { const s = row.views[v]; return s && s.runs.length ? <details key={v}><summary style={{ cursor: 'pointer', fontSize: 13 }}>{s.name}: every run</summary><Runs s={s} /></details> : null; })}
          </div>
        ))}
      {!!h?.unreadable && <div className="muted" style={{ fontSize: 12 }}>{h.unreadable} line(s) of the ledger could not be read and were skipped.</div>}
    </section>
  );
}
