// Sessions and missions (spec 138b §2.2 P3 items 2-4, rows 34, 35, 37; AC-8): the workspace's missions (`app.missions_list`, `read`:
// ids, last activity, open, held; no title and no text), the session the app works in with "New session" (`app.session_new`), what the
// next task would be told of the conversation (`app.session_context`, `private`, the text only on "Show the text"), and "Reopen" on a
// chosen mission (`app.mission_open`). Both acts need `control` (no seat, spec 138a §13.2 item 3), send ids and the daemon's hash with the item's nonce,
// and count only 500 ms after the view last moved. The view says a new session began only when the daemon's `session.started` for it
// arrives. A mission's id is drawn inert; it goes into the copyable command only when it has the daemon's form, shell-quoted.
import { Crumbs, Narrow, PageHead } from '../components/Page.tsx';
import { useEffect, useState } from 'react';
import { useArmed } from '../armed.ts';
import type { Bridge } from '../bridge.ts';
import { daemonLacks } from '../card.ts';
import { privateWords } from '../owed.ts';
import { missionCommand, missionItem, missionsOf, newSessionArg, openArg, refusalOf, sessionBegan, sessionItem, type MissionRow, type Missions as MissionList } from '../sessions.ts';
import { readOnlyWords, type ReadOnly } from '../projects.ts';
import type { Conn, Envelope, OState } from '../types.ts';
import { canControl, noControlWords } from '../work.ts';
import { Inert, noEnter } from './Card.tsx';

/** What the context says in place of the report without `private`. */
export const CONTEXT_PRIVATE = 'What the next task is told of the conversation quotes what you typed: this app reads it';

const errorOf = (e: unknown): string => (e instanceof Error ? e.message : String(e));
const num = (v: unknown): number => (typeof v === 'number' && Number.isFinite(v) ? v : 0);

/** What stands between the window and these acts: `''` when nothing does. */
export function actWords(conn: Conn, kind: 'fixture' | 'app' | null, method: string): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to act on.';
  if (!canControl(conn)) return noControlWords(conn);
  if (daemonLacks(conn, method, 'control')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  return '';
}

/** A mission's tag (spec 151 §2.3 item 2): active where the daemon holds it open, closed otherwise. */
export const missionTag = (r: MissionRow): string => (r.current || r.open ? 'ACTIVE' : 'CLOSED');

/**
 * How many tasks of the daemon's state wait for a model (`observe.state` nodes, specs/151 §11.5 row 5), for the mission that state is
 * of: the current one only. `null` for any other row, or with no state read; never an invented 0.
 */
export function waitingForModel(state: OState | null | undefined, r: MissionRow): number | null {
  if (!state || !r.current || (state.mission_id !== undefined && state.mission_id !== r.id)) return null;
  return Object.values(state.nodes ?? {}).filter((n) => typeof n.waiting === 'string' && n.waiting.startsWith('waiting for a model')).length;
}

/** A mission's status line (§11.5 row 5): `app.missions_list`'s last activity, open and current, and for the current one the count
 * `waitingForModel` gives. The time is the daemon's text, drawn inert by the row. */
export function missionStatus(r: MissionRow, waiting: number | null): string[] {
  const out = [r.open ? 'open in the daemon' : 'not open in the daemon'];
  if (r.current) out.push('this app works here');
  if (waiting !== null) out.push(`${waiting} ${waiting === 1 ? 'task' : 'tasks'} waiting for a model`);
  return out;
}

/** The missions, drawn: each id inert, its status line, "Open Notebook →" on the one this app works in, and "Choose" on the rest (it
 * opens Reopen). `state`: the daemon's state, for the current mission's waiting count. Exported so the inert suite draws it. */
export function MissionRows({ rows, chosen, onChoose, onNotebook, state = null }: { rows: MissionRow[]; chosen?: string | null; onChoose?: (id: string) => void; onNotebook?: () => void; state?: OState | null }) {
  if (rows.length === 0) return <div className="empty">No mission yet.</div>;
  return (
    <div className="stack" style={{ gap: 10 }}>
      {rows.map((r) => (
        <article key={r.id} className={chosen === r.id ? 'card on mission-row' : 'card mission-row'}>
          <div className="stack" style={{ gap: 4 }}>
            <div className="row">
              <span className={r.current || r.open ? 'tag green' : 'tag'}>{missionTag(r)}</span>
              <strong className="mono"><Inert s={r.id} letters /></strong>
              {r.held && <span className="tag red">held: read-only</span>}
            </div>
            <span className="rel-time" data-status="mission">{r.last ? <>Last active <Inert s={r.last} /></> : 'No activity recorded'}{missionStatus(r, waitingForModel(state, r)).map((w) => ` · ${w}`).join('')}</span>
          </div>
          {r.current && onNotebook && <button type="button" className="tag blue" onClick={onNotebook}>Open Notebook →</button>}
          {onChoose && !r.current && <button type="button" className="btn small" onClick={() => onChoose(r.id)}>Choose</button>}
        </article>
      ))}
    </div>
  );
}

/** A chosen mission and its Reopen, or why it cannot be. Exported so the inert suite draws it. */
export function ReopenPanel({ row, cannot, armed, stale, said, busy, onReopen }: { row: MissionRow; cannot: string; armed: boolean; stale?: boolean; said: string; busy: boolean; onReopen: () => void }) {
  const where = missionCommand(row.id);
  const guard = { 'aria-disabled': !armed || busy ? true : undefined, 'data-guard': armed ? undefined : 'wait' } as const;
  return (
    <section className="card" aria-label="Reopen a mission">
      <div className="row"><strong>Reopen</strong><span className="mono"><Inert s={row.id} letters /></span></div>
      {row.held ? <div className="empty cannot" role="note">This mission was opened in a held folder and stays read-only: it is not reopened from the app.</div>
        : cannot ? <div className="empty cannot" role="note"><Inert s={cannot} /></div>
        : (
          <div className="answers" role="group" aria-label="Reopen">
            <button type="button" className="btn" {...guard} disabled={busy} onKeyDown={noEnter} onClick={onReopen}>Reopen this mission here</button>
            {!armed && <span className="sr-only">The button takes a click in a moment.</span>}
          </div>
        )}
      {stale && !row.held && !cannot && <div className="outcome" role="status" data-kind="stale">This mission could not be confirmed with the daemon: it changed, or the daemon could not be read. Nothing was sent. Read the missions again.</div>}
      {said && <div className="outcome" role="status"><Inert s={said} /></div>}
      <div className="time">{where.words}{where.command && <> <span className="mono">{where.command}</span></>}</div>
    </section>
  );
}

/** The context report, drawn: counts, and the text when it was asked for. Exported so the inert suite draws it. */
export function ContextBody({ c }: { c: Record<string, unknown> }) {
  return (
    <div className="stack">
      <div className="time">Session <span className="mono"><Inert s={typeof c.session === 'string' ? c.session : ''} letters /></span> · {num(c.turns)} turns · about {num(c.tokens).toLocaleString('en')} of {num(c.budget_tokens).toLocaleString('en')} tokens{c.trimmed === true ? ' · trimmed to fit' : ''}</div>
      {typeof c.text === 'string' && <div className="arg-value said" style={{ whiteSpace: 'pre-wrap' }}><Inert s={c.text} /></div>}
    </div>
  );
}

/** `where`: the attached workspace (its daemon's hash), so a switch clears what was shown and reads again. `events`: the daemon's events,
 * for the `session.started` that ends a new session's wait. `project`: the one that is open; its missions are listed, then those of no
 * project. `why`: no new session begins in the mission that is drawn. `onOpened`: a mission was reopened, so the window reads its state again. */
export function Missions({ bridge, conn, where = '', project = null, why = null, events = [], onOpened, onChat, state = null }: { bridge: Bridge | null; conn: Conn; where?: string; project?: string | null; why?: ReadOnly | null; events?: Envelope[]; onOpened?: (mission: string) => void; /** Continue in Chat. */ onChat?: () => void; /** The daemon's state, for the current mission's waiting count. */ state?: OState | null }) {
  const [page, setPage] = useState<'list' | 'notebook'>('list');
  const [only, setOnly] = useState<'active' | 'closed'>('active');
  const [list, setList] = useState<MissionList | null>(null);
  const [listSaid, setListSaid] = useState('');
  const [chosen, setChosen] = useState<string | null>(null);
  const [reads, setReads] = useState(0);
  const [context, setContext] = useState<Record<string, unknown> | null>(null);
  const [full, setFull] = useState(false);
  const [contextSaid, setContextSaid] = useState('');
  const [newSaid, setNewSaid] = useState('');
  const [waitFor, setWaitFor] = useState<string | null>(null);
  const [openSaid, setOpenSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const [scratch, setScratch] = useState('');
  const scratchKey = list?.mission ? `delphi.mission.scratch.${list.mission}` : '';
  useEffect(() => {
    if (!scratchKey) { setScratch(''); return; }
    try { setScratch(globalThis.localStorage?.getItem(scratchKey) ?? ''); } catch { setScratch(''); }
  }, [scratchKey]);
  const onScratch = (v: string) => {
    setScratch(v);
    if (!scratchKey) return;
    try { globalThis.localStorage?.setItem(scratchKey, v); } catch { /* ignore */ }
  };
  const kind = bridge?.kind ?? null;
  const noList = kind === 'fixture' ? 'Sample data: there is no daemon to list missions from.' : !conn.connected ? 'Not connected to the daemon.' : !conn.paired ? 'This window only reads what any paired key may: it has no paired key. `delphi app` in a terminal pairs it.' : daemonLacks(conn, 'missions.list', 'read') ? 'This daemon must be updated for this: `delphi update`, then restart it.' : '';
  const noContext = bridge ? privateWords(conn, kind, 'session.context', CONTEXT_PRIVATE) : 'Not connected to the daemon.';

  // The new session the view waits for began: the daemon said so with its `session.started`. Only then is the view cleared.
  const [waitIn, setWaitIn] = useState('');
  const began = waitFor !== null && sessionBegan(events, waitIn, waitFor);
  useEffect(() => {
    if (!began) return;
    setNewSaid('A new session began. What came before is a past session now.');
    setWaitFor(null);
    setContext(null);
    setFull(false);
    setReads((n) => n + 1);
  }, [began]);

  useEffect(() => {
    setList(null); setListSaid('');
    if (!bridge || noList) return;
    let gone = false;
    bridge.workRead('missions').then((v) => { if (gone) return; const got = missionsOf(v); if (got && project && got.rows.some((r) => r.project === undefined)) setListSaid('This daemon must be updated to list one project’s missions: `delphi update`, then restart it.'); else setList(got); }, (e: unknown) => { if (!gone) setListSaid(errorOf(e)); });
    return () => { gone = true; };
  }, [bridge, noList, conn.connected, conn.paired, where, project, reads]);

  // Everything chosen or said is the workspace's: a switch drops it.
  useEffect(() => { setChosen(null); setNewSaid(''); setOpenSaid(''); setWaitFor(null); setBusy(false); }, [where]);

  useEffect(() => {
    setContext(null); setContextSaid('');
    if (!bridge || noContext || why === 'no_control') return;
    let gone = false;
    bridge.workRead('context', { full }).then((v) => { if (!gone) setContext((v ?? {}) as Record<string, unknown>); }, (e: unknown) => { if (!gone) setContextSaid(errorOf(e)); });
    return () => { gone = true; };
  }, [bridge, noContext, why, full, where, reads]);

  const newCannot = why && why !== 'no_control' ? readOnlyWords(why) : actWords(conn, kind, 'session.new');
  const row = list?.rows.find((r) => r.id === chosen) ?? null;
  const openCannot = actWords(conn, kind, 'mission.open');
  const session = useArmed(bridge, list?.mission ? sessionItem(list) : null, !!list?.mission && !newCannot && !busy && waitFor === null, JSON.stringify([list?.mission ?? '', list?.sessionHash ?? '', newCannot, waitFor]));
  const reopen = useArmed(bridge, row && !row.held && !row.current ? missionItem(row) : null, !!row && !row.held && !row.current && !openCannot && !busy, JSON.stringify([row?.id ?? '', row?.hash ?? '', openCannot, openSaid]));

  const newSession = () => {
    if (!bridge || !list?.mission || busy || waitFor !== null) return;
    const nonce = session.take();
    if (!nonce) return;
    const arg = newSessionArg(list, nonce);
    if (!arg) return;
    setBusy(true);
    setNewSaid('');
    bridge.workAct(arg).then(
      (r) => {
        setBusy(false);
        const id = (r as { session_id?: unknown } | null)?.session_id;
        if (typeof id === 'string') { setWaitIn(list.mission); setWaitFor(id); setNewSaid('Starting a new session: this view clears when the daemon says it began.'); } else setReads((n) => n + 1);
      },
      (e: unknown) => { setBusy(false); setNewSaid(refusalOf(e)); },
    );
  };

  const reopenMission = () => {
    if (!bridge || !row || busy) return;
    const nonce = reopen.take();
    if (!nonce) return;
    const arg = openArg(row, nonce);
    if (!arg) return;
    setBusy(true);
    bridge.workAct(arg).then(
      () => { setBusy(false); setOpenSaid('Reopened: this app works in that mission now.'); setChosen(null); setReads((n) => n + 1); onOpened?.(row.id); },
      (e: unknown) => { setBusy(false); setOpenSaid(refusalOf(e)); },
    );
  };

  const guard = { 'aria-disabled': !session.armed || busy ? true : undefined, 'data-guard': session.armed ? undefined : 'wait' } as const;
  const choose = (id: string) => { setOpenSaid(''); setChosen(id); };
  const notebook = page === 'notebook' && !!list?.mission;
  const shown = list ? list.rows.filter((r) => (only === 'active') === (r.current || r.open)) : [];
  return (
    <main className="main">
      <PageHead title="Missions" sub="Mission scope, human intent and where you left off" right={notebook ? undefined : (
        <div className="segmented" role="group" aria-label="Show">
          <button type="button" className="seg-btn" aria-pressed={only === 'active'} onClick={() => setOnly('active')}>Active</button>
          <button type="button" className="seg-btn" aria-pressed={only === 'closed'} onClick={() => setOnly('closed')}>Closed</button>
        </div>
      )} />
      <Narrow>
      {noList ? <div className="empty">{noList}</div> : listSaid ? <div className="daemon-line" role="status"><Inert s={listSaid} /></div> : !list ? <div className="empty">Reading the missions.</div> : !notebook ? (
        <>
          {row && <ReopenPanel row={row} cannot={openCannot} armed={reopen.armed} stale={reopen.stale} said={openSaid} busy={busy} onReopen={reopenMission} />}
          {!row && openSaid && <div className="outcome" role="status"><Inert s={openSaid} /></div>}
          <MissionRows rows={shown.filter((r) => r.project !== null)} state={state} chosen={chosen} onChoose={choose} onNotebook={() => setPage('notebook')} />
          {shown.some((r) => r.project === null) && (
            <>
              <h2 className="section-label no-project-head">No project</h2>
              <MissionRows rows={shown.filter((r) => r.project === null)} state={state} chosen={chosen} onChoose={choose} onNotebook={() => setPage('notebook')} />
            </>
          )}
        </>
      ) : (
        <>
          <div className="row">
            <Crumbs trail={[{ label: 'Missions', go: () => setPage('list') }, { label: <Inert s={list.mission} letters /> }]} />
            <span className="push" />
            {onChat && <button type="button" className="btn primary" onClick={onChat}>Continue in Chat</button>}
          </div>
          <div className="row"><h1 className="notebook-title mono"><Inert s={list.mission} letters /></h1><span className="tag green">ACTIVE</span></div>
          <section className="card" aria-label="This session">
            <div className="row"><strong>This app works in session</strong><span className="mono"><Inert s={list.session} letters /></span></div>
            {newCannot ? <div className="empty cannot" role="note"><Inert s={newCannot} /></div> : (
              <div className="answers" role="group" aria-label="New session">
                <button type="button" className="btn" {...guard} disabled={busy || waitFor !== null} onKeyDown={noEnter} onClick={newSession}>New session</button>
                {!session.armed && <span className="sr-only">The button takes a click in a moment.</span>}
              </div>
            )}
            {!newCannot && session.stale && waitFor === null && <div className="outcome" role="status" data-kind="stale">This session could not be confirmed with the daemon: another may have begun. Nothing was sent.</div>}
            {newSaid && <div className="outcome" role="status"><Inert s={newSaid} /></div>}
          </section>
          <div className="notebook-grid">
            {['HUMAN INTENT & WHY', 'GUARDRAILS & NON-GOALS'].map((h) => <section key={h} className="card"><div className="section-label">{h}</div><div className="empty">Not recorded for this mission: no daemon read serves it yet.</div></section>)}
          </div>
          <section className="card" aria-label="What the next task is told">
            <div className="row"><span className="section-label">WHERE WE LEFT OFF</span><span className="push" />{!noContext && <button type="button" className="btn small" onClick={() => setFull((f) => !f)}>{full ? 'Hide the text' : 'Show the text'}</button>}</div>
            <div className="time">What the next task is told of this session.</div>
            {noContext ? <div className="empty" role="note"><Inert s={noContext} /></div> : contextSaid ? <div className="daemon-line" role="status"><Inert s={contextSaid} /></div> : context ? <ContextBody c={context} /> : <div className="empty">Reading.</div>}
          </section>
          <section className="card"><div className="section-label">WORKSTREAMS</div><div className="empty">Not recorded for this mission: no daemon read serves it yet.</div></section>
          <section className="card stack" aria-label="Mission notebook">
            <div className="row">
              <span className="section-label">OPERATOR SCRATCHPAD</span>
              <span className="time push">Saved on this computer only; not synced</span>
            </div>
            <textarea className="field note-field" aria-label="Mission scratchpad" placeholder="Jot down human intent, guardrails, or where you left off…" value={scratch} onChange={(e) => onScratch(e.target.value)} />
          </section>
        </>
      )}
      </Narrow>
    </main>
  );
}
