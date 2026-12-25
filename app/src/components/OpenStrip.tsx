// The strip that says what the last pick is doing (spec 151 §14.6 items 2 and 6, §17.1 item 5): under the title bar, or in the page on the
// start screen. "Opening delphi…" is a status; why it could not open is an alert with the focus on Try again; a project whose Delphi
// stopped or crashed says so, with Open. The program's own message is behind Details, as text. Nothing here moves.
import { useEffect, useRef, useState } from 'react';
import { PROJECT_REASONS, refusedWords, STOP_EVERYTHING, type Refused } from '../projects.ts';

/** `key`: '' for a list that could not be read, which names no project. `also`: why the project the window was on could not be opened again. */
export type Strip =
  | { kind: 'opening'; name: string }
  | { kind: 'failed'; name: string; key: string; why: Refused; n: number; also?: string }
  | { kind: 'gone'; name: string; key: string; crashed: boolean };

/** One text for the strip, so what is anchored under it is placed again when it changes. */
export const stripText = (s: Strip | null): string => (!s ? '' : s.kind === 'opening' ? `Opening ${s.name}…` : s.kind === 'failed' ? `${s.name} couldn't be opened` : `${s.name} ${s.crashed ? 'stopped unexpectedly' : 'was stopped'}`);

/** A sentence with its commands, written between backquotes, in the monospaced font. */
export const Words = ({ s }: { s: string }) => <>{s.split('`').map((t, i) => (i % 2 ? <code key={i} className="mono">{t}</code> : t))}</>;

function Details({ text }: { text: string }) {
  return text ? <details className="strip-details"><summary>Details</summary><pre className="mono">{text}</pre></details> : null;
}

/** `onList`: shows the list, when the project itself is why. `onStopAll`: only for a Delphi older than the app, which stops everything it runs (spec 138b §22.1 item 4). */
export function OpenStrip({ strip, onOpen, onDismiss, onList, onStopAll }: { strip: Strip; onOpen: (key: string) => void; onDismiss?: () => void; onList?: () => void; onStopAll?: (key: string) => Promise<unknown> }) {
  const again = useRef<HTMLButtonElement>(null);
  const failed = strip.kind === 'failed' ? strip.n : 0;
  const [stop, setStop] = useState<{ n: number; asked: boolean; said: string }>({ n: 0, asked: false, said: '' });
  const mine = stop.n === failed ? stop : { n: failed, asked: false, said: '' };
  useEffect(() => { if (failed) again.current?.focus(); }, [failed]);
  const text = stripText(strip);
  if (strip.kind === 'opening') return <div className="open-strip" role="status"><span>{text}</span></div>;
  if (strip.kind === 'gone') return <div className="open-strip" role="status" data-kind="failed"><b>{text}</b><button type="button" className="btn small" onClick={() => onOpen(strip.key)}>Open</button></div>;
  const key = strip.key;
  const other = strip.why.refused === 'other_project' || !key;
  return (
    <div className="open-strip" role="alert" data-kind="failed">
      <span>{other ? null : <b>{text}. </b>}<Words s={refusedWords(strip.why)} />{strip.also && <> <Words s={strip.also} /></>}</span>
      {!other && <button type="button" ref={again} className="btn small" onClick={() => onOpen(key)}>Try again</button>}
      {onList && (other || PROJECT_REASONS.includes(strip.why.refused)) && <button type="button" ref={other ? again : undefined} className="btn small" onClick={onList}>Show the projects</button>}
      {strip.why.refused === 'older' && onStopAll && (mine.asked
        ? <button type="button" className="btn small" onClick={() => { setStop({ n: failed, asked: false, said: 'Stopping.' }); onStopAll(key).then(() => setStop({ n: failed, asked: false, said: 'Everything was told to stop.' }), (e: unknown) => setStop({ n: failed, asked: false, said: `Not stopped: ${e instanceof Error ? e.message : String(e)}` })); }}>{STOP_EVERYTHING}</button>
        : <button type="button" className="btn small" onClick={() => setStop({ n: failed, asked: true, said: '' })}>Stop all</button>)}
      {onDismiss && <button type="button" className="btn small" onClick={onDismiss}>Dismiss</button>}
      {mine.said && <span role="status">{mine.said}</span>}
      <Details text={strip.why.detail} />
    </div>
  );
}
