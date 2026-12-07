// Export and pin in the window (spec 138b §2.2 P4a; rows 36 and 51 pin). The only places that call the bridge's `exportMission` and
// `pin` (`test/call-sites.test.ts` finds every call).
//
// The rules they keep: the export sends a fixed word and the mission's id, and the daemon builds the file's text; the window never holds
// it. A pin sends a task id or a pointer and the daemon's hash of what was drawn: a reply is drawn whole (the text the hash covers) before
// "Pin to the notebook" is offered. Each act needs the bridge's nonce for the item and that hash (or the export's form) in hand, 500 ms
// after the item last moved; Enter never acts. Every label here is this app's own words; what the daemon or an agent wrote is drawn
// inert. A workspace switch draws them anew, holding nothing of the last one.
import { useEffect, useRef, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { ClickGuard, GUARD_MS, NonceQueue, daemonLacks, grantCommand, type NonceItem } from '../card.ts';
import { privateWords } from '../owed.ts';
import type { Conn } from '../types.ts';
import { Inert, noEnter } from './Card.tsx';

const now = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

/** What the export buttons say in place of themselves without `private` (spec 138b §2.2 P4a item 1; 138b-A1 item 4). */
export const EXPORT_PRIVATE = 'An export holds your prompts and the replies, a private record: this app makes one';

/** What stands between the window and pinning: `''` when nothing does. */
export function pinWords(conn: Conn, kind: 'fixture' | 'app' | null): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to pin to.';
  if (!conn.connected) return 'Not connected to the daemon.';
  if (!conn.paired) return 'This window only reads: it has no paired key. `delphi app` in a terminal pairs it.';
  if (daemonLacks(conn, 'notes.pin', 'control')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  if (!(conn.grants ?? []).includes('control')) return `This app's key does not hold \`control\`, which a pin needs. ${grantCommand(conn.paired, 'control')}`;
  return '';
}

const said = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/**
 * The nonce of one bound act and the guard over it: asked for when `item` is drawn and again when `layout` changes; the act may go
 * once the item has stood still for 500 ms with a nonce in hand. `spend` hands the nonce over once, or `null` when the act may not go.
 */
function useBound(bridge: Bridge | null, item: NonceItem | null, layout: string) {
  const guard = useRef<ClickGuard | null>(null);
  guard.current ??= new ClickGuard(now);
  const key = item ? JSON.stringify(item) : '';
  guard.current.relayout(`${key}|${layout}`);
  const [nonce, setNonce] = useState<string | null>(null);
  const [stale, setStale] = useState(false);
  const [, tick] = useState(0);
  const issued = useRef<string | null>(null);
  const queue = useRef<NonceQueue | null>(null);
  queue.current ??= new NonceQueue();
  useEffect(() => {
    const q = queue.current;
    setNonce(null);
    setStale(false);
    if (!bridge || !item || !q) return;
    const ask = () => (issued.current !== key ? bridge.nonce(item) : bridge.guardRearm(item).catch(() => bridge.nonce(item)));
    q.ask(ask, (n) => {
      if (n) { issued.current = key; guard.current?.moved(); }
      setNonce(n);
      setStale(!n);
    });
    return () => q.cancel();
  }, [bridge, key, layout]);
  const armed = !!item && guard.current.accepts() && !!nonce;
  useEffect(() => {
    if (armed || !item) return;
    const t = setTimeout(() => tick((n) => n + 1), Math.max(GUARD_MS, guard.current?.wait() ?? GUARD_MS));
    return () => clearTimeout(t);
  }, [armed, nonce, key, layout]);
  const spend = (): string | null => {
    if (!guard.current?.accepts() || !nonce) return null;
    const n = nonce;
    setNonce(null);
    return n;
  };
  return { armed, stale, spend };
}

/** The button attributes of a bound act: it takes a click only when armed; Enter never acts. */
const guarded = (armed: boolean, busy: boolean) => ({ 'aria-disabled': !armed || busy ? true : undefined, 'data-guard': armed ? undefined : 'wait', disabled: busy, onKeyDown: noEnter }) as const;

/** "Export session" and "Export mission" (row 36): the daemon builds the Markdown under `private`, and the bridge writes it into
 * Downloads. Without `private` they say what the grant is and how to give it, and show nothing else. */
export function ExportButtons({ bridge, conn, mission }: { bridge: Bridge | null; conn: Conn; mission: string }) {
  const words = bridge ? privateWords(conn, bridge.kind, 'export', EXPORT_PRIVATE) : 'Not connected to the daemon.';
  const [line, setLine] = useState('');
  const [busy, setBusy] = useState(false);
  // A workspace or mission switch clears what the last export said.
  useEffect(() => { setLine(''); }, [mission, conn.paired]);
  const bound = useBound(words ? null : bridge, words ? null : { form: 'export' }, `${mission}|${line}|${busy}`);
  if (words) return <section className="card" aria-label="Export"><div className="time"><Inert s={words} /></div></section>;
  const run = (scope: 'session' | 'mission') => {
    if (!bridge || busy) return;
    const nonce = bound.spend();
    if (!nonce) return;
    setBusy(true);
    setLine('');
    bridge.exportMission({ scope, mission: mission || undefined, nonce }).then(
      (file) => setLine(`Exported to ${file}. It holds your prompts and the replies, each with who wrote it; its end says what was left out.`),
      (e: unknown) => setLine(said(e)),
    ).finally(() => setBusy(false));
  };
  return (
    <section className="card stack" aria-label="Export">
      <div className="row">
        <button type="button" className="btn small" {...guarded(bound.armed, busy)} onClick={() => run('session')}>Export session</button>
        <button type="button" className="btn small" {...guarded(bound.armed, busy)} onClick={() => run('mission')}>Export mission</button>
        <span className="time">Into your Downloads folder, readable by you only.</span>
      </div>
      {line && <div className="daemon-line" role="status"><Inert s={line} /></div>}
    </section>
  );
}

/** A reply as an agent wrote it, whole (every character the daemon's hash covers), drawn inert, with the hash it is bound by. */
export function ReplyText({ output, hash }: { output: string; hash: string }) {
  return (
    <>
      <div className="said reply-text" aria-label="The reply, as an agent wrote it"><Inert s={output} /></div>
      {hash && <div className="muted hash">bound by hash <span className="mono">{hash}</span></div>}
    </>
  );
}

/** A finished reply, shown whole on the operator's click, with "Pin to the notebook" (row 51 pin): bound by the daemon's hash of the
 * reply as drawn, so a reply that changed is refused. */
export function ReplyPin({ bridge, conn, mission, task, output, hash }: { bridge: Bridge | null; conn: Conn; mission: string; task: string; output: string; hash: string }) {
  const [open, setOpen] = useState(false);
  const [line, setLine] = useState('');
  const [busy, setBusy] = useState(false);
  // Another workspace, mission or reply: closed, and nothing of the last one kept.
  useEffect(() => { setOpen(false); setLine(''); }, [mission, task, hash, conn.paired]);
  const cannot = pinWords(conn, bridge?.kind ?? null);
  const item: NonceItem | null = open && !cannot && hash && mission ? { of: 'pin', from: 'reply', mission, task_id: task, hash } : null;
  const bound = useBound(bridge, item, `${line}|${busy}`);
  const pin = () => {
    if (!bridge || busy || !open || !mission) return;
    const nonce = bound.spend();
    if (!nonce) return;
    setBusy(true);
    setLine('');
    bridge.pin({ from: 'reply', task_id: task, content_blake3: hash, mission, nonce }).then(
      () => setLine('Pinned to the mission notebook, with who wrote it and how far it is trusted.'),
      (e: unknown) => setLine(said(e)),
    ).finally(() => setBusy(false));
  };
  return (
    <div className="stack reply-pin">
      <div className="row"><button type="button" className="btn small" onClick={() => setOpen(!open)}>{open ? 'Hide the reply' : 'Show the reply'}</button></div>
      {open && (
        <>
          <ReplyText output={output} hash={hash} />
          {!hash ? <div className="time">This daemon must be updated to pin a reply: `delphi update`, then restart it.</div>
            : cannot ? <div className="time"><Inert s={cannot} /></div>
            : !mission ? <div className="time">No mission is open to pin to.</div>
            : <div className="row"><button type="button" className="btn small" {...guarded(bound.armed, busy)} onClick={pin}>Pin to the notebook</button>{bound.stale && <span className="time">This reply could not be confirmed with the daemon. Nothing was sent.</span>}</div>}
        </>
      )}
      {line && <div className="daemon-line" role="status"><Inert s={line} /></div>}
    </div>
  );
}

/** "Pin to the notebook" on an open document (row 51 pin): its pointer and the daemon's hash of the text it served; the notebook gets
 * the pointer and the hash, with the document's trust level. */
export function DocPin({ bridge, conn, mission, path, hash }: { bridge: Bridge | null; conn: Conn; mission: string; path: string; hash?: string }) {
  const [line, setLine] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => { setLine(''); }, [mission, path, hash, conn.paired]);
  const cannot = pinWords(conn, bridge?.kind ?? null);
  const item: NonceItem | null = !cannot && hash && mission ? { of: 'pin', from: 'document', mission, pointer: path, hash } : null;
  const bound = useBound(bridge, item, `${line}|${busy}`);
  if (cannot || !hash || !mission) return null;
  const pin = () => {
    if (!bridge || busy) return;
    const nonce = bound.spend();
    if (!nonce) return;
    setBusy(true);
    setLine('');
    bridge.pin({ from: 'document', pointer: path, content_blake3: hash, mission, nonce }).then(
      () => setLine('Pinned to the mission notebook: the pointer and the hash of what was shown.'),
      (e: unknown) => setLine(said(e)),
    ).finally(() => setBusy(false));
  };
  return (
    <div className="row">
      <button type="button" className="btn" {...guarded(bound.armed, busy)} onClick={pin}>Pin to the notebook</button>
      {bound.stale && <span className="time">This document could not be confirmed with the daemon. Nothing was sent.</span>}
      {line && <span className="muted" style={{ fontSize: 12 }} role="status"><Inert s={line} /></span>}
    </div>
  );
}
