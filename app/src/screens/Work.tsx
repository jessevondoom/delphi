// The Work view (spec 138a §2.4, slice L1): every task of the attached workspace's mission, its role, state, elapsed time, tokens
// and the card it waits on, with Stop on a live task and Stop all. Nothing here moves: no spinner, no pulse, no counter that
// animates (§2.4 item 5), so reduce motion has nothing to still. Every string drawn here came from the daemon or an agent and
// is drawn as plain text; the only things sent are a Stop for a task id the daemon made, Stop all, and from the composer (D2, D4) a
// turn the operator typed. There is no driver seat in the app (spec 138a §13.2 item 1): nothing here claims, takes or frees one.
// Spec 138b P7 (row 3, AC-4): a running task's reply as it is written appears under its row, from the live text the frame keeps
// (`live.ts`); this view only draws what it is given, as one text node, and keeps no clock: the frame decides when it is drawn again.
import { PageHead } from '../components/Page.tsx';
import { useEffect, useRef, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { escapeHidden } from '../inert.ts';
import { appended, droppedWords, type Live, type LiveEntry } from '../live.ts';
import { cardKey, daemonLacks, projectWords } from '../card.ts';
import { withCites } from '../compose.ts';
import { isFetchRow, isSourceRow, opensHere, owedRows, owedWhere, type OwedRow } from '../owed.ts';
import { ExportButtons, ReplyPin } from './Pin.tsx';
import { RestartBanner } from './Restart.tsx';
import type { Asked, Request } from '../requests.ts';
import { useSteadyRows, waitingWords } from '../rows.ts';
import type { Conn, Envelope, OState } from '../types.ts';
import { useAtComplete, type AtInfo } from '../components/AtList.tsx';
import { canControl, composer, enterAction, ENTER_HINT, interactiveRoles, liveCount, LIVE, MOVED_ON, MOVED_ON_WORDS, noControlWords, PROMPT_MAX, stopAllConfirm, stopAllFor, stopAllOf, stopAllWhat, stopOne, stillRunning, turnArg, unplacedWords, workRows, type CardRef, type FetchRef, type SourceRef } from '../work.ts';
import { NOTHING_YET } from '../cached.ts';

/** `send`: the frame's one way to the bridge's `request` (App.tsx), which a Stop and a turn go through; absent where nothing can be
 * sent. `openCard`: opens a waiting task's card in the card view (spec 138a §2.2), on the operator's click only; it answers nothing.
 * `events`: the daemon's events (the restart banner reads them). `sources`: the open `source` cards
 * (spec 138b K1), each opened in the card view by `openCard` on the operator's click; the host is drawn as plain text. `fetches`: the
 * open `fetch_request` cards (spec 138b K2), each opened by `openFetch` on the operator's click; only a count of items is drawn. */
type Props = { bridge: Bridge | null; state: OState | null; cards: CardRef[]; sources?: SourceRef[]; fetches?: FetchRef[]; openFetch?: (id: string, mission?: string) => void; conn: Conn; now: number; send?: (r: Request) => Promise<Asked>; openCard?: (id: string, mission?: string) => void; /** Opens a raised decision or digest pick on the decision card (spec 138b P2), on the operator's click only. */ openDecision?: (id: string, mission?: string) => void; onStopped?: () => void; events?: Envelope[]; /** Spec 138b P7: each task's reply as it is written (`live.ts`, kept by the frame). */ live?: ReadonlyMap<string, LiveEntry>;
  /** Spec 151 §9.2 item 2: drawn inside Chat, one click from its strip, which holds the composer; no head and no composer of its own. */ embedded?: boolean };

const errorWords = (e: unknown): string => escapeHidden(e instanceof Error ? e.message : String(e));

/** One project's unsent text, in the window's memory: never written, and sent only by Send. */
export type Draft = { read(): string; keep(text: string): void;
  /** A turn that was refused: kept unless something else is there, and given to the box that is drawn now, with why. */ back(text: string, why: string): void;
  /** The box that is drawn: what `back` tells, until the returned function is called. */ box(put: (text: string, why: string) => void): () => void };

/**
 * The composer (spec 138a §13.5, slice D4): type, send. There is no "To" field: `@` at the start or after a space opens the interactive
 * roles (badge, theme name, role ID) and a pick writes the mention into the text; the daemon routes the turn by it, the orchestrator by
 * default (§13.3). It starts empty and only the operator's typing fills it. Sending needs `control` and nothing else: no seat. When the
 * thread moved on since it was drawn (`thread_seq_mismatch`), the thread is redrawn and the text stays in the box, unsent. "Delivered"
 * and the working bubble are the stream's (`Activity.tsx`). Nothing here moves.
 */
export function Composer({ bridge, conn, send, onSent, info, cites = [], uncite, onCouncil, draft }: { bridge: Bridge | null; conn: Conn;
  /** What the operator typed in this project and did not send: read when the composer is drawn, and told of every change. */ draft?: Draft; send?: (r: Request) => Promise<Asked>;
  /** Spec 138b §19.6 item 2 (V3): open Councils with the start sheet showing. It sends nothing. */ onCouncil?: () => void;
  /** Reads the thread again: after a turn is sent, and when the daemon said the thread moved on. */ onSent?: () => void; info?: AtInfo;
  /** Spec 138b P4b (row 49): the pointers "Cite in prompt" put beside the composer, as chips, sent as `@<pointer>` with the turn; `uncite`
   * removes one, or every one (`null`) once a turn carried them. The only strings not typed here that reach a turn. */
  cites?: readonly string[]; uncite?: (pointer: string | null) => void }) {
  const [roles, setRoles] = useState<string[]>([]);
  // What the operator typed: never set from anything else (a pick from the @ list writes the mention the operator chose; a project shown
  // again has what was typed there).
  const [typed, setTyped] = useState(() => draft?.read() ?? '');
  const taken = useRef(false);
  const latest = useRef(typed);
  latest.current = typed;
  const [line, setLine] = useState('');
  const [busy, setBusy] = useState(false);
  const app = !!bridge && bridge.kind === 'app' && !!send;
  // The send, read at the moment it runs (the frame's `send` changes as events arrive).
  const submit = useRef<((arg: { prompt: string }) => Promise<unknown>) | null>(null);
  submit.current = send ? (arg) => send({ what: 'task.submit', arg }) : null;
  const ctl = useRef(composer(() => submit.current ?? (() => Promise.reject(new Error('not attached')))));
  const may = app && canControl(conn);

  // The roles are a read of the daemon's session, made when the composer is shown; reading sends nothing.
  useEffect(() => {
    if (!may || !bridge) return;
    let gone = false;
    void bridge.session().then((s) => { if (!gone) setRoles(interactiveRoles(s)); }).catch(() => {});
    return () => { gone = true; };
  }, [may, bridge, conn.connected]);
  useEffect(() => { if (!taken.current) draft?.keep(typed); }, [typed]); // eslint-disable-line react-hooks/exhaustive-deps
  // A turn sent before this box was drawn, refused since: its text is put back where it can be seen, never over what was typed.
  useEffect(() => draft?.box((text, why) => { setTyped(text); setLine(why); }), []); // eslint-disable-line react-hooks/exhaustive-deps
  const at = useAtComplete({ info, roles, typed, setTyped });

  if (!app) return <section className="card composer" aria-label="Send a turn"><div className="time">{bridge?.kind === 'fixture' ? 'Sample data: there is no daemon to send a turn to.' : noControlWords(conn)}</div></section>;
  if (!may) return <section className="card composer" aria-label="Send a turn"><div className="time">{noControlWords(conn)}</div></section>;

  // Out of the draft while it is sent: a composer drawn again meanwhile does not offer it a second time.
  const away = () => { taken.current = true; draft?.keep(''); };
  // Send: on the operator's press only. A refusal is shown; the text is cleared only once the daemon took the turn.
  const sendTurn = () => {
    setBusy(true);
    setLine('');
    away();
    ctl.current.send(withCites(typed, cites)).then((v) => {
      taken.current = false;
      if (v === null) { draft?.keep(latest.current); return; }
      setTyped('');
      uncite?.(null);
      onSent?.();
    }, (e: unknown) => {
      const raw = e instanceof Error ? e.message : String(e);
      taken.current = false;
      draft?.back(latest.current, MOVED_ON.test(raw) ? MOVED_ON_WORDS : errorWords(e));
      if (MOVED_ON.test(raw)) { setLine(MOVED_ON_WORDS); onSent?.(); } else setLine(errorWords(e));
    }).finally(() => setBusy(false));
  };
  const ready = !busy && !!turnArg(typed);

  return (
    <section className="card composer" aria-label="Send a turn">
      <textarea className="field note-field" aria-label="Your turn" placeholder="Message the team. Type @ to name an agent." value={typed} maxLength={PROMPT_MAX} onChange={(e) => setTyped(e.target.value)} {...at.input} onKeyDown={(e) => {
        (at.input.onKeyDown as ((ev: typeof e) => void) | undefined)?.(e);
        const act = enterAction({ key: e.key, shiftKey: e.shiftKey, altKey: e.altKey, ctrlKey: e.ctrlKey, metaKey: e.metaKey, isComposing: e.nativeEvent?.isComposing, keyCode: e.keyCode, defaultPrevented: e.defaultPrevented }, ready);
        if (act === 'send') { e.preventDefault(); sendTurn(); } else if (act === 'none') e.preventDefault();
      }} />
      <p className="muted small" aria-hidden="true">{ENTER_HINT}</p>
      {at.list}
      {cites.length > 0 && (
        <div className="row" aria-label="Cited">
          {cites.map((c) => <span key={c} className="chip line mono">@{c}<button type="button" className="btn small" aria-label={`Remove the cite ${c}`} onClick={() => uncite?.(c)}>×</button></span>)}
        </div>
      )}
      <div className="row">
        {onCouncil && <button type="button" className="btn small" onClick={onCouncil}>New Council</button>}
        <span className="push" />
        <button type="button" className="btn" disabled={!ready} onClick={sendTurn}>Send</button>
      </div>
      {line && <div className="daemon-line" role="status">{line}</div>}
    </section>
  );
}

/**
 * What the operator owes besides the cards (spec 138b §2.2 P1, AC-5): each row's daemon-built label, id, age and count, and where it
 * is acted on: a command as copyable text (its id checked and quoted, `owed.ts`), or what answers it. No row carries a body. The rows
 * hold their places under the pointer and after a click (`useSteadyRows`, H3). The badge and the title still count cards only.
 * Exported so the inert suite draws it.
 */
export function OwedList({ rows, note, onOpen }: { rows: OwedRow[]; note?: string; /** Open a raised decision or digest pick on its card (138b P2). */ onOpen?: (r: OwedRow) => void }) {
  const keyOf = (r: OwedRow) => `${r.kind}:${cardKey(r)}`;
  const steady = useSteadyRows(rows, keyOf);
  if (note) return <section className="card" aria-label="Also waiting on you"><div className="time">{note}</div></section>;
  if (rows.length === 0 && steady.rows.length === 0) return null;
  return (
    <section className="stack" aria-label="Also waiting on you" {...steady.listProps}>
      <strong>Also waiting on you</strong>
      {steady.waiting > 0 && <button type="button" className="btn small" onClick={steady.show}>{waitingWords(steady.waiting)}</button>}
      {steady.rows.map((r) => {
        const where = owedWhere(r);
        const gone = steady.gone.has(keyOf(r));
        return (
          <article key={keyOf(r)} className="card owed-row" data-kind={r.kind} data-gone={gone ? 'yes' : undefined}>
            <div className="row">
              <strong>{r.label}</strong>
              {r.count > 1 && <span className="chip line">{r.count}</span>}
              {r.age && <span className="time">{r.age}</span>}
              {r.project !== undefined && <span className="time">{escapeHidden(projectWords(r.project))}</span>}
            </div>
            {/* Spec 138b-A8 §19.3 item 4: the id sits behind Details, never in the row's first lines. */}
            <details className="item-details"><summary>Details</summary><span className="time mono">{r.id}</span></details>
            {gone
              ? <div className="time">No longer waiting.</div>
              : <div className="time">{where.words}{where.command && <> <span className="mono">{where.command}</span></>}</div>}
            {!gone && onOpen && opensHere(r) && <div className="row"><button type="button" className="btn small" onClick={() => onOpen(r)}>Open</button></div>}
          </article>
        );
      })}
    </section>
  );
}

/**
 * A reply as it is written (spec 138b P7, AC-4), or the finished reply that replaced it: an agent's text, drawn as one text node with
 * its hidden characters escaped, never markup or a link, with nothing to press. Only its last characters are kept (`LIVE_MAX`), and a
 * line says how many came before. No caret and nothing that moves. Exported so the inert suite draws it.
 */
export function LiveReply({ live, finished }: { live: Live; finished?: boolean }) {
  return (
    <div className="live-reply" data-live={finished ? 'finished' : 'writing'} aria-label={finished ? 'The finished reply' : 'The reply as it is written'}>
      <div className="time">{finished ? 'The finished reply' : 'Being written'}</div>
      {live.dropped > 0 && <div className="time">{droppedWords(live.dropped)}</div>}
      <div className="said live-text">{escapeHidden(live.text)}</div>
    </div>
  );
}

/** What a row shows under it of its reply: while the task is live, the text as it is written; once it ended, the finished reply in its
 * place (bounded the same way), when it had live text here; a Council's task shows none, as its first round stays blind in the console. */
export function liveOf(entry: LiveEntry | undefined, live: boolean, output: string | undefined, council: boolean): { live: Live; finished: boolean } | null {
  if (!entry || council) return null;
  if (live && !entry.ended) return { live: entry, finished: false };
  if (live) return null;
  return output ? { live: appended(undefined, output), finished: true } : null;
}

/**
 * Chat's running-tasks strip (spec 151 §9.2 item 2): how many tasks run, the Work view one click away, and Stop all with its one
 * confirmation (OD-7), the same request the Work view's own Stop all sends. Nothing here moves.
 */
export function RunStrip({ bridge, state, cards, conn, now, send, onStopped, workOpen, onWork }: { bridge: Bridge | null; state: OState; cards: CardRef[]; conn?: Conn; now: number; send?: (r: Request) => Promise<Asked>; onStopped?: () => void; workOpen: boolean; onWork: () => void }) {
  const [confirming, setConfirming] = useState<string | null>(null);
  const [said, setSaid] = useState('');
  const running = liveCount(workRows(state, cards, now));
  const all = stopAllOf(state, running);
  const ask = stopAllConfirm(all);
  // A confirmation is for the conversation it was opened in and for what it said it would stop: once either changes it is closed, and a
  // press sends nothing else in its place.
  const what = stopAllFor(state, all);
  const confirmed = confirming !== null && confirming === what;
  useEffect(() => setConfirming(null), [what]);
  const may = !!send && !!conn && bridge?.kind === 'app' && canControl(conn);
  const stopAll = () => {
    if (!send || !all || !confirmed) return;
    const every = stopAllWhat(all);
    setConfirming(null);
    setSaid(`Stopping ${every}…`);
    send({ what: 'task.cancel', arg: all.arg }).then((r) => { setSaid(`Stopped ${every}.${stillRunning(r)}`); onStopped?.(); }, (e: unknown) => setSaid(e instanceof Error ? e.message : String(e)));
  };
  return (
    <>
      <div className="run-strip" role="group" aria-label="Running tasks">
        <span className="time">{running} {running === 1 ? 'task' : 'tasks'} running</span>
        <button type="button" className="btn small" aria-pressed={workOpen} onClick={onWork}>{workOpen ? 'Back to the chat' : 'Work view'}</button>
        <span className="push" />
        {/* Spec 138b-A8 §19.4 item 2: Stop all is a plain button; its one confirmation names the count. */}
        {may && ask && !confirmed && <button type="button" className="btn small" onClick={() => setConfirming(what)}>Stop all</button>}
        {may && ask && confirmed && <><button type="button" className="btn small" onClick={stopAll}>{ask}</button><button type="button" className="btn small" onClick={() => setConfirming(null)}>Keep them running</button></>}
      </div>
      {may && all?.unplaced && <div className="time" role="note">{unplacedWords(all)}</div>}
      {said && <div className="daemon-line" role="status">{said}</div>}
    </>
  );
}

/** Words only: the state is never told by a colour or a motion alone. */
const STATE_CLASS: Record<string, string> = { 'waiting on a card': 'chip warn', running: 'chip strong', queued: 'chip line', blocked: 'chip warn' };

export function Work({ bridge, state, cards, sources, fetches, openFetch, conn, now, send, openCard, openDecision, onStopped, events, live, embedded }: Props) {
  // Stop all's one confirmation is open; what the last Stop came back with.
  const [confirming, setConfirming] = useState<string | null>(null);
  const [said, setSaid] = useState('');
  // Spec 138b P1: the owed list, read when the view is shown and again with each read of the state (`now`); a read starts nothing.
  const [owed, setOwed] = useState<OwedRow[]>([]);
  const owedNote = bridge?.kind === 'app' && daemonLacks(conn, 'owed.list', 'read') ? 'This daemon must be updated to list what else waits on you: `delphi update`, then restart it.' : '';
  useEffect(() => {
    if (!bridge || owedNote || (bridge.kind === 'app' && !conn.paired)) return;
    let gone = false;
    bridge.owed().then((v) => { if (!gone) setOwed(owedRows(v)); }, () => {});
    return () => { gone = true; };
  }, [bridge, owedNote, conn.paired, now]);
  const rows = workRows(state, cards, now);
  // Spec 138b AC-18: no row moves under the pointer or within 1 s of a click; new tasks wait behind "N new: show".
  const steady = useSteadyRows(rows, (r) => r.id);
  // The source cards (138b K1) keep still the same way: no button moves under the pointer or within 1 s of a click.
  const steadySources = useSteadyRows(sources ?? [], cardKey);
  // The fetch cards (138b K2) the same way.
  const steadyFetches = useSteadyRows(fetches ?? [], cardKey);
  const running = liveCount(rows);
  const may = !!send && !!bridge && bridge.kind === 'app' && canControl(conn);
  const all = stopAllOf(state, running);
  const ask = stopAllConfirm(all);
  // A confirmation is for the conversation it was opened in and for what it said it would stop: once either changes it is closed, and a
  // press sends nothing else in its place.
  const what = stopAllFor(state, all);
  const confirmed = confirming !== null && confirming === what;
  useEffect(() => setConfirming(null), [what]);

  // The tasks a Stop was sent for and has not come back from: the row's own button says so, since the list may be scrolled.
  const [stopping, setStopping] = useState<ReadonlySet<string>>(new Set());
  // Stop on a task: one click, no confirmation (OD-7).
  const stop = (id: string) => {
    const arg = stopOne(id);
    if (!send || !arg || stopping.has(id)) return;
    setSaid(`Stopping ${id}…`);
    setStopping((s) => new Set(s).add(id));
    send({ what: 'task.cancel', arg }).then(() => { setSaid(`Stopped ${id}.`); onStopped?.(); }, (e: unknown) => setSaid(e instanceof Error ? e.message : String(e)))
      .finally(() => setStopping((s) => { const left = new Set(s); left.delete(id); return left; }));
  };
  // Stop all, after its one confirmation.
  const stopAll = () => {
    if (!send || !all || !confirmed) return;
    const every = stopAllWhat(all);
    setConfirming(null);
    setSaid(`Stopping ${every}…`);
    send({ what: 'task.cancel', arg: all.arg }).then((r) => { setSaid(`Stopped ${every}.${stillRunning(r)}`); onStopped?.(); }, (e: unknown) => setSaid(e instanceof Error ? e.message : String(e)));
  };

  if (!state) return <main className="main"><PageHead title="Work" /><div className="empty">{NOTHING_YET}</div></main>;
  const Wrap = embedded ? 'section' : 'main';
  return (
    <Wrap className={embedded ? 'work-view stack' : 'main'} aria-label={embedded ? 'Work view' : undefined}>
      {/* The "daemon restarted" banner (spec 138b P6). Inside Chat the stream above draws it, so it is drawn here only on its own. */}
      {embedded ? <div className="restart-slot" data-slot="restart-banner" /> : <RestartBanner bridge={bridge} conn={conn} events={events} mission={state.mission_id ?? ''} />}
      <PageHead title="Work" sub={`${state.mission_id ? `mission ${state.mission_id}` : 'no mission open'} · ${running} running · ${rows.length} ${rows.length === 1 ? 'task' : 'tasks'}`}
        right={may && ask && !confirmed ? <button type="button" className="btn" onClick={() => setConfirming(what)}>Stop all</button> : undefined} />
      {may && ask && confirmed && (
        <div className="card gold row" role="group" aria-label="Stop all">
          <button type="button" className="btn" onClick={stopAll}>{ask}</button>
          <button type="button" className="btn small" onClick={() => setConfirming(null)}>Keep them running</button>
        </div>
      )}
      {may && all?.unplaced && <div className="time" role="note">{unplacedWords(all)}</div>}
      {!may && running > 0 && <div className="empty">{bridge?.kind === 'fixture' ? 'Sample data: there is no daemon to stop.' : noControlWords(conn)}</div>}
      {said && <div className="daemon-line" role="status">{said}</div>}
      {!embedded && <Composer bridge={bridge} conn={conn} send={send} onSent={onStopped} />}
      {bridge?.kind === 'app' && <ExportButtons bridge={bridge} conn={conn} mission={state.mission_id ?? ''} />}
      <OwedList rows={owed} note={owedNote} onOpen={openDecision ? (r) => (isSourceRow(r) ? openCard?.(r.id, r.mission) : isFetchRow(r) ? openFetch?.(r.id, r.mission) : openDecision(r.id, r.mission)) : undefined} />
      {(steadyFetches.rows.length > 0 || steadyFetches.waiting > 0) && (
        <section className="stack" aria-label="Pages and searches waiting for your approval" {...steadyFetches.listProps}>
          <h2 className="caps">Pages and searches waiting for your approval</h2>
          {steadyFetches.waiting > 0 && <button type="button" className="btn small" onClick={steadyFetches.show}>{waitingWords(steadyFetches.waiting)}</button>}
          {steadyFetches.rows.map((f) => (
            <article key={cardKey(f)} className="card work-row" data-gone={steadyFetches.gone.has(cardKey(f)) ? 'yes' : undefined}>
              <div className="row">
                {f.items === null
                  ? <span>A card this app could not read: decline it in the console (`delphi chat`, the decisions pane). Nothing is fetched.</span>
                  : <span>{f.items} {f.items === 1 ? 'item' : 'items'} research proposed, none ticked</span>}
                <span className="push" />
                {openFetch && f.items !== null && !steadyFetches.gone.has(cardKey(f)) && <button type="button" className="btn small" onClick={() => openFetch(f.id, f.mission)}>Open the card</button>}
              </div>
            </article>
          ))}
        </section>
      )}
      {(steadySources.rows.length > 0 || steadySources.waiting > 0) && (
        <section className="stack" aria-label="Sources asking for your trust" {...steadySources.listProps}>
          <h2 className="caps">Sources asking for your trust</h2>
          {steadySources.waiting > 0 && <button type="button" className="btn small" onClick={steadySources.show}>{waitingWords(steadySources.waiting)}</button>}
          {steadySources.rows.map((s) => (
            <article key={cardKey(s)} className="card work-row" data-gone={steadySources.gone.has(cardKey(s)) ? 'yes' : undefined}>
              <div className="row">
                <span className="mono">{escapeHidden(s.host)}</span>
                <span className="push" />
                {openCard && !steadySources.gone.has(cardKey(s)) && <button type="button" className="btn small" onClick={() => openCard(s.id, s.mission)}>Open the card</button>}
              </div>
            </article>
          ))}
        </section>
      )}
      <div className="stack" {...steady.listProps}>
        {rows.length === 0 && steady.rows.length === 0 && <div className="empty">No task in this mission yet.</div>}
        {steady.waiting > 0 && <button type="button" className="btn small" onClick={steady.show}>{waitingWords(steady.waiting)}</button>}
        {steady.rows.map((r) => (
          <article key={r.id} className="card work-row" data-state={r.state} data-gone={steady.gone.has(r.id) ? 'yes' : undefined}>
            <div className="row">
              <strong>{r.role}</strong>
              <span className={STATE_CLASS[r.state] ?? 'chip'}>{r.state}</span>
              {r.elapsed && <span className="time">{r.elapsed}</span>}
              <span className="time">{r.tokens.toLocaleString('en')} tokens</span>
              <span className="push" />
              {may && LIVE.includes(r.state) && !steady.gone.has(r.id) && <button type="button" className="btn small" aria-label={`Stop ${r.id}`} aria-disabled={stopping.has(r.id) ? true : undefined} onClick={() => stop(r.id)}>{stopping.has(r.id) ? 'Stopping…' : 'Stop'}</button>}
            </div>
            {r.prompt && <div className="doing">{r.prompt}</div>}
            {(() => {
              const shown = liveOf(live?.get(r.id), LIVE.includes(r.state), state.tasks[r.id]?.output, state.councils.some((c) => c.task_id === r.id));
              return shown && !steady.gone.has(r.id) ? <LiveReply live={shown.live} finished={shown.finished} /> : null;
            })()}
            {bridge?.kind === 'app' && (r.state === 'done' || r.state === 'blocked') && !!state.tasks[r.id]?.output && !steady.gone.has(r.id) && (
              <ReplyPin bridge={bridge} conn={conn} mission={state.mission_id ?? ''} task={r.id} output={state.tasks[r.id]!.output!} hash={state.tasks[r.id]!.output_blake3 ?? ''} />
            )}
            {r.card && (openCard
              ? <div className="row"><button type="button" className="btn small" onClick={() => openCard(r.card!)}>Open the card</button></div>
              : <div className="time">Waiting on a card</div>)}
            {/* Spec 138b-A8 §19.3 item 4: the task's id and its card's sit behind Details. */}
            <details className="item-details"><summary>Details</summary>
              <span className="time">task <span className="mono">{r.id}</span></span>
              {r.card && <span className="time"> · card <span className="mono">{escapeHidden(r.card)}</span></span>}
            </details>
          </article>
        ))}
      </div>
      {/* Timers (spec 138b P6): listed and cancelled here, set from the composer, once a daemon read lists them. */}
      <details className="timers-slot" data-slot="timers">
        <summary className="caps">Timers</summary>
        <div className="empty">Not live yet: no daemon read lists timers.</div>
      </details>
    </Wrap>
  );
}
