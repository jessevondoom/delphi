// Export, pin and save in the window (spec 138b §2.2 P4a and P4b; rows 36, 51 pin and 52). The only places that call the bridge's
// `exportMission`, `pin` and `kbSave` (`test/call-sites.test.ts` finds every call). P4b's cite (row 49) is `CiteButton`: it puts a checked
// pointer beside the composer and sends nothing.
//
// The rules they keep: the export sends a fixed word and the mission's id, and the daemon builds the file's text; the window never holds
// it. A pin sends a task id or a pointer and the daemon's hash of what was drawn: a reply is drawn whole (the text the hash covers) before
// "Pin to the notebook" is offered. Each act needs the bridge's nonce for the item and that hash (or the export's form) in hand, 500 ms
// after the item last moved; Enter never acts. Every label here is this app's own words; what the daemon or an agent wrote is drawn
// inert. A workspace switch draws them anew, holding nothing of the last one.
import { useEffect, useRef, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { ClickGuard, GUARD_MS, NonceQueue, daemonLacks, grantCommand, type NonceItem } from '../card.ts';
import { CITES_MAX, citeOk, type CiteResult } from '../compose.ts';
import { DROPS_MAX, sizeWords, type DropItem } from '../drop.ts';
import { privateWords } from '../owed.ts';
import { useSteadyRows, waitingWords } from '../rows.ts';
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

/** What stands between the window and saving to the knowledge base (spec 138b P4b; `app.kb_save` under `control`): `''` when nothing does. */
export function saveWords(conn: Conn, kind: 'fixture' | 'app' | null): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to save to.';
  if (!conn.connected) return 'Not connected to the daemon.';
  if (!conn.paired) return 'This window only reads: it has no paired key. `delphi app` in a terminal pairs it.';
  if (daemonLacks(conn, 'kb.save', 'control')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  if (!(conn.grants ?? []).includes('control')) return `This app's key does not hold \`control\`, which a save needs. ${grantCommand(conn.paired, 'control')}`;
  return '';
}

/** What the window says once the daemon saved: this app's words, from the daemon's fixed outcome word only. */
export function savedLine(v: unknown): string {
  const o = v && typeof v === 'object' ? (v as Record<string, unknown>).outcome : undefined;
  const what = o === 'unchanged' ? 'Already in the knowledge base, unchanged.' : o === 'new version' ? 'Saved as a new version of a page already in the knowledge base.' : 'Saved to the knowledge base.';
  return `${what} It is untrusted and not validated, and keeps who wrote it; you are recorded as the one who chose it.`;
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
  // Spec 138b P4b (row 52): the same reply, shown whole, saved to the knowledge base with its own nonce (`save:`, never a pin's).
  const cannotSave = saveWords(conn, bridge?.kind ?? null);
  const saveItem: NonceItem | null = open && !cannotSave && hash && mission ? { of: 'save', from: 'reply', mission, task_id: task, hash } : null;
  const saving = useBound(bridge, saveItem, `${line}|${busy}`);
  const save = () => {
    if (!bridge || busy || !open || !mission) return;
    const nonce = saving.spend();
    if (!nonce) return;
    setBusy(true);
    setLine('');
    bridge.kbSave({ from: 'reply', task_id: task, content_blake3: hash, mission, nonce }).then(
      (v) => setLine(savedLine(v)),
      (e: unknown) => setLine(said(e)),
    ).finally(() => setBusy(false));
  };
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
          {hash && mission && (cannotSave ? <div className="time"><Inert s={cannotSave} /></div>
            : <div className="row"><button type="button" className="btn small" {...guarded(saving.armed, busy)} onClick={save}>Save to the knowledge base</button>{saving.stale && <span className="time">This reply could not be confirmed with the daemon. Nothing was sent.</span>}</div>)}
        </>
      )}
      {line && <div className="daemon-line" role="status"><Inert s={line} /></div>}
    </div>
  );
}

/**
 * The ⋯ menu on a reply in Chat (spec 138b-A8 §19.4 item 1): Pin to notebook, Save and Copy, the reply's actions in one place. The
 * reply itself is drawn once, by Chat; opening the menu draws it whole first (`onOpenMenu`), so Pin and Save are offered only for what
 * the operator can see in full, as `ReplyPin` required. Pin and Save are the same bound acts as before (`app.notes_pin`, `app.kb_save`):
 * each its own nonce, asked for once the menu is open and the reply whole, and armed 500 ms after it last moved; Enter never acts.
 * `pinnable`: the drawn text is exactly the finished output the daemon's hash covers; otherwise only Copy is offered. Copy puts the
 * reply's text on the clipboard and sends nothing. The task id and the hash sit behind Details (§19.3 item 4).
 */
export function ReplyMenu({ bridge, conn, mission, task, text, hash, pinnable, whole, onOpenMenu }: {
  bridge: Bridge | null; conn: Conn; mission: string; task?: string; text: string; hash: string; pinnable: boolean;
  /** The reply is drawn whole (not clamped). */ whole: boolean; /** Draws the reply whole. */ onOpenMenu: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [details, setDetails] = useState(false);
  const [line, setLine] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => { setOpen(false); setDetails(false); setLine(''); }, [mission, task, hash, conn.paired]);
  const bound = pinnable && !!task && !!hash && !!mission;
  const cannot = pinWords(conn, bridge?.kind ?? null);
  const cannotSave = saveWords(conn, bridge?.kind ?? null);
  const ready = open && whole && bound;
  const pinItem: NonceItem | null = ready && !cannot ? { of: 'pin', from: 'reply', mission, task_id: task!, hash } : null;
  const saveItem: NonceItem | null = ready && !cannotSave ? { of: 'save', from: 'reply', mission, task_id: task!, hash } : null;
  const pinning = useBound(bridge, pinItem, `${line}|${busy}`);
  const saving = useBound(bridge, saveItem, `${line}|${busy}`);
  const toggle = () => { if (!open && !whole) onOpenMenu(); setOpen(!open); };
  const pin = () => {
    if (!bridge || busy || !pinItem) return;
    const nonce = pinning.spend();
    if (!nonce) return;
    setBusy(true);
    setLine('');
    bridge.pin({ from: 'reply', task_id: task!, content_blake3: hash, mission, nonce }).then(
      () => setLine('Pinned to the mission notebook, with who wrote it and how far it is trusted.'),
      (e: unknown) => setLine(said(e)),
    ).finally(() => setBusy(false));
  };
  const save = () => {
    if (!bridge || busy || !saveItem) return;
    const nonce = saving.spend();
    if (!nonce) return;
    setBusy(true);
    setLine('');
    bridge.kbSave({ from: 'reply', task_id: task!, content_blake3: hash, mission, nonce }).then(
      (v) => setLine(savedLine(v)),
      (e: unknown) => setLine(said(e)),
    ).finally(() => setBusy(false));
  };
  const copy = () => {
    const clip = typeof navigator !== 'undefined' ? navigator.clipboard : undefined;
    if (!clip?.writeText) { setLine('This window cannot reach the clipboard.'); return; }
    clip.writeText(text).then(() => setLine('Copied.'), () => setLine('Not copied: the clipboard refused.'));
  };
  // Why Pin or Save is not offered, in this app's words (the key's name, when quoted, is drawn inert).
  const why = bridge?.kind !== 'app' ? cannot : !bound ? (!pinnable ? 'Pin and Save take the finished reply: this is part of one.' : !hash ? 'This daemon must be updated to pin a reply: `delphi update`, then restart it.' : 'No mission is open to pin to.')
    : cannot && cannotSave ? cannot : '';
  return (
    <div className="reply-more">
      <button type="button" className="msg-more-btn" aria-haspopup="menu" aria-expanded={open} aria-label="Reply actions" onKeyDown={noEnter} onClick={toggle}>⋯</button>
      {open && (
        <div className="msg-menu" role="menu" aria-label="Reply actions">
          {bound && !cannot && <button type="button" role="menuitem" {...guarded(pinning.armed, busy)} onClick={pin}>Pin to notebook</button>}
          {bound && !cannotSave && <button type="button" role="menuitem" {...guarded(saving.armed, busy)} onClick={save}>Save</button>}
          <button type="button" role="menuitem" onKeyDown={noEnter} onClick={copy}>Copy</button>
          {(task || hash) && <button type="button" role="menuitem" aria-expanded={details} onKeyDown={noEnter} onClick={() => setDetails(!details)}>Details</button>}
          {why && <div className="time"><Inert s={why} /></div>}
          {(pinning.stale || saving.stale) && <div className="time">This reply could not be confirmed with the daemon. Nothing was sent.</div>}
          {details && (
            <div className="muted hash">
              {task && <div>task <span className="mono"><Inert s={task} /></span></div>}
              {hash && <div>bound by hash <span className="mono"><Inert s={hash} /></span></div>}
            </div>
          )}
        </div>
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

/** "Cite in prompt" on an open document (row 49): the document's pointer, checked against the pointer form, put beside the composer as a
 * chip and sent as `@<pointer>` with the next turn. It sends nothing to the daemon; a pointer that fails the check offers no button. */
/** What the operator is told after "Cite in prompt", by what it did. */
export const CITE_WORDS: Record<CiteResult, string> = {
  added: 'Cited: it goes with your next turn in Chat.',
  already: 'Already cited: it goes with your next turn in Chat.',
  full: `Not cited: a turn carries at most ${CITES_MAX} cites. Remove one beside the composer, then cite this again.`,
  refused: 'Not cited: this document has no name a turn can carry.',
};

export function CiteButton({ pointer, onCite }: { pointer: string; onCite: (pointer: string) => CiteResult }) {
  const [line, setLine] = useState('');
  useEffect(() => { setLine(''); }, [pointer]);
  if (!citeOk(pointer)) return null;
  const cite = () => setLine(CITE_WORDS[onCite(pointer)]);
  return (
    <div className="row">
      <button type="button" className="btn" onKeyDown={noEnter} onClick={cite}>Cite in prompt</button>
      {line && <span className="muted" style={{ fontSize: 12 }} role="status">{line}</span>}
    </div>
  );
}

/**
 * Files dropped on the window (row 52, spec 138b §2.2 P4b item 2): each by the name the bridge sent, with "Save to the knowledge base",
 * which sends the token and nothing else; the bridge resolves it to the path it kept. A file the bridge took no token for says why. A
 * token works once: after a save, or a refusal, the row says so and offers nothing more.
 */
export function DropSaves({ bridge, conn, drops, onClear }: { bridge: Bridge | null; conn: Conn; drops: readonly DropItem[]; onClear: () => void }) {
  const [done, setDone] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  useEffect(() => { setDone({}); }, [conn.paired]);
  // AC-18: a drop while the pointer is over the list, or within 1 s of a click there, waits behind "N new: show"; no row moves under it.
  const steady = useSteadyRows([...drops], (d) => d.key);
  if (drops.length === 0 && steady.rows.length === 0) return null;
  const cannot = saveWords(conn, bridge?.kind ?? null);
  const save = (d: DropItem) => {
    if (!bridge || busy || !d.token || done[d.key]) return;
    setBusy(d.key);
    bridge.kbSave({ drop_token: d.token }).then(
      (v) => setDone((m) => ({ ...m, [d.key]: savedLine(v) })),
      (e: unknown) => setDone((m) => ({ ...m, [d.key]: said(e) })),
    ).finally(() => setBusy(null));
  };
  return (
    <section className="card stack" aria-label="Dropped files">
      <div className="row"><strong>Dropped files</strong><span className="push" /><button type="button" className="btn small" onKeyDown={noEnter} onClick={onClear}>Clear</button></div>
      <div className="time">Saved as untrusted and not validated, attributed to a file dropped on the app, whatever the file says. Only a Markdown file you own is read.</div>
      {cannot && <div className="time"><Inert s={cannot} /></div>}
      <div className="stack" data-list="drops" {...steady.listProps}>
        {steady.rows.map((d) => (
          <div key={d.key} className="row" data-drop={d.key}>
            <span className="mono"><Inert s={d.name} /></span>
            {d.token ? <span className="time">{sizeWords(d.size)}</span> : <span className="time">not taken: <Inert s={d.refused ?? ''} /></span>}
            <span className="push" />
            {steady.gone.has(d.key) ? <span className="time">cleared</span>
              : d.token && !cannot && !done[d.key] && <button type="button" className="btn small" disabled={busy !== null} onKeyDown={noEnter} onClick={() => save(d)}>Save to the knowledge base</button>}
            {done[d.key] && <span className="daemon-line" role="status"><Inert s={done[d.key]!} /></span>}
          </div>
        ))}
      </div>
      {drops.length >= DROPS_MAX && <div className="time">The list is full ({DROPS_MAX} files): save what you need, then Clear, before dropping more.</div>}
      {steady.waiting > 0 && <div className="row"><button type="button" className="btn small" onKeyDown={noEnter} onClick={steady.show}>{waitingWords(steady.waiting)}</button></div>}
    </section>
  );
}
