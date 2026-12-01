import { useEffect, useState, type FormEvent } from 'react';
import type { Request, Asked } from './requests.ts';
import { confirmWord, JOB_WORDS, JOBS, modeWords, parsePreflight, preflightRequest, resultWords, spentWords, startRequest, typedBack, whatCanRun, type Job, type Preflight } from './jobs.ts';

/** `send` is the frame's one way to ask the bridge (`App.tsx`); `app`: a window inside the app, not sample data in a browser. */
type Send = (r: Request) => Promise<Asked>;
type Props = { send: Send; app: boolean; /** The window's key holds `jobs` (`canRunJobs`). */ can: boolean };

/** One job: its mode, what was spent today, its button, and the dialog that passes today's limit. */
function JobCard({ send, job, can }: { send: Send; job: Job; can: boolean }) {
  const words = JOB_WORDS[job];
  const [pf, setPf] = useState<Preflight | null>(null);
  const [state, setState] = useState<'idle' | 'running' | 'asking'>('idle');
  const [said, setSaid] = useState('');
  const [word, setWord] = useState('');
  const [typed, setTyped] = useState('');
  const look = () => send(preflightRequest(job)).then((b: unknown) => setPf(parsePreflight(b))).catch((e: unknown) => setSaid(e instanceof Error ? e.message : String(e)));
  useEffect(() => { if (can) void look(); }, [can]); // eslint-disable-line react-hooks/exhaustive-deps

  const start = (confirmed: boolean) => {
    setState('running');
    setSaid('');
    send(startRequest(job, confirmed))
      .then((reply) => setSaid(resultWords(job, reply)))
      .catch((e: unknown) => setSaid(e instanceof Error ? e.message : String(e)))
      .finally(() => { setState('idle'); setTyped(''); void look(); });
  };
  const ask = () => { setWord(confirmWord()); setTyped(''); setState('asking'); };
  const submit = (e: FormEvent) => { e.preventDefault(); if (typedBack(typed, word)) start(true); };

  const now = pf ? whatCanRun(pf) : null;
  return (
    <div className="card stack" style={{ gap: 6 }}>
      <strong>{words.title}</strong>
      <span style={{ fontSize: 13, color: 'var(--text2)' }}>{words.does}</span>
      {pf && modeWords(pf) && <span style={{ fontSize: 12 }}>Mode: {modeWords(pf)}</span>}
      {pf?.usage && <span className="muted" style={{ fontSize: 12 }}>Spent {spentWords(pf.usage)}</span>}
      {now?.why && <span style={{ fontSize: 12 }}>{now.why}</span>}
      {state === 'asking' ? (
        <form onSubmit={submit} className="stack" style={{ gap: 6 }} role="dialog" aria-label="Confirm past today's limit">
          <label htmlFor={`confirm-${job}`} style={{ fontSize: 13 }}>To go past today’s limit, type <strong>{word}</strong>.</label>
          <input id={`confirm-${job}`} className="field" value={typed} autoComplete="off" onChange={(e) => setTyped(e.target.value)} />
          <span className="row" style={{ gap: 8 }}>
            <button type="submit" className="btn" disabled={!typedBack(typed, word)}>Start past the limit</button>
            <button type="button" className="btn" onClick={() => setState('idle')}>Cancel</button>
          </span>
        </form>
      ) : (
        <span className="row" style={{ gap: 8 }}>
          <button type="button" className="btn" disabled={!can || state === 'running' || !now || now.can === 'none'} onClick={() => (now?.can === 'confirm' ? ask() : start(false))}>
            {state === 'running' ? 'Running' : now?.can === 'confirm' ? 'Start past the limit…' : 'Start now'}
          </button>
          <span className="time">{words.command}</span>
        </span>
      )}
      {said && <span role="status" style={{ fontSize: 13 }}>{said}</span>}
    </div>
  );
}

/**
 * The jobs the operator can start from the app (spec 143 §2.8 item 2): beside the knowledge base, a button for each job the bridge
 * can serve. Only a window whose key holds `jobs` shows working buttons; any other is told the command that gives it.
 */
export function Jobs({ send, app, can }: Props) {
  if (!app) return null;
  return (
    <section className="stack" aria-labelledby="jobs">
      <h2 id="jobs" className="caps">Jobs you can start</h2>
      {!can && <div className="muted" style={{ fontSize: 13 }}>Starting a job from this window needs the `jobs` grant: {'`delphi app grant <name> jobs` in a terminal gives it.'}</div>}
      <div className="tiles" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(260px, 1fr))' }}>
        {JOBS.map((j) => <JobCard key={j} send={send} job={j} can={can} />)}
      </div>
    </section>
  );
}
