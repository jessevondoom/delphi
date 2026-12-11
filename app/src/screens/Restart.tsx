// After a daemon restart, and timers (spec 138b §2.2 P6; rows 8, 9; AC-2, AC-10, AC-18). Two pieces, drawn in the slots the Work view
// and the Chat stream keep for them:
// - **The restart banner**: what a restart left waiting (tasks, and timers the app set, which a restart holds) from `session.snapshot`'s
//   `recovery`. "Resume" (`app.recovery_resume`, the seat, bound by the daemon's hash of what is drawn with its nonce, 500 ms after the
//   banner last moved) and "Leave paused" (`app.recovery_pause`, no seat). It never acts on its own: nothing is sent on mount, on a read
//   or on an event; only a click sends. Once shown it keeps its place until the window leaves the workspace, saying what was done, so
//   nothing below it moves when it is answered.
// - **Timers**: `timer.list` (`read`): each timer's role, id and time, no prompt; "Show prompt" reads it with `app.timer_get` (`private`);
//   "Cancel" (`app.timer_cancel`, no seat); a form sets one (`app.timer_set`, the seat, the timer form's nonce): a role of the daemon's,
//   the note the operator types, whole minutes, repeating or not. A timer set from the app runs only while this app's seat stands, and
//   after a restart it waits in the banner.
// Every role, id and time is drawn inert. Nothing here moves on its own: no spinner, no countdown; times are the daemon's words.
import { useEffect, useRef, useState } from 'react';
import { useArmed } from '../armed.ts';
import type { Bridge } from '../bridge.ts';
import { daemonLacks } from '../card.ts';
import { bannerItem, bannerOf, cancelArg, NOTE_MAX, PAUSE_ARG, promptOf, refusalOf, resumeArg, setArg, TIMER_FORM, timerRows, touchesTimers, type Banner, type TimerRow } from '../restart.ts';
import type { Conn, Envelope } from '../types.ts';
import { canControl, noControlWords } from '../work.ts';
import { Inert, noEnter } from './Card.tsx';

/** The height the banner keeps once shown (AC-18: what is below it does not move when it is answered). */
export const BANNER_MIN_HEIGHT = 96;

const errorOf = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/** What stands between the window and an act: `''` when nothing does. `seat`: the act needs the driver seat. */
export function restartWords(conn: Conn, kind: 'fixture' | 'app' | null, method: string, seat: boolean): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to act on.';
  if (!canControl(conn)) return noControlWords(conn);
  if (daemonLacks(conn, method, 'control')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  if (seat && conn.seat?.state !== 'driving') return 'This starts work, so it needs the driver seat: press Drive here in the Work view first.';
  return '';
}

/** How many events of the kinds that change these views have arrived: a read is made again when it moves. */
const touched = (events: Envelope[] | undefined): number => (events ?? []).filter((e) => touchesTimers(e.type)).length;

/** The banner's lists, drawn: each role and id inert; only what the daemon's hash covers (a task's id and role; a timer's id, role and
 * due time), so Resume is bound to what is drawn. Exported so the inert suite draws it. */
export function BannerBody({ b }: { b: Banner }) {
  return (
    <div className="stack" style={{ gap: 4 }}>
      {b.tasks.map((t) => (
        <div key={t.id} className="row"><span className="tag">task</span><strong><Inert s={t.role} letters /></strong><span className="time mono"><Inert s={t.id} letters /></span></div>
      ))}
      {b.timers.map((t) => (
        <div key={t.id} className="row"><span className="tag">timer</span><strong><Inert s={t.target} letters /></strong><span className="time mono"><Inert s={t.id} letters /></span><span className="time">was due <Inert s={t.due} /></span></div>
      ))}
    </div>
  );
}

/**
 * The restart banner (`data-slot="restart-banner"`). `mission`: the mission the frame shows, so a read of another is dropped. Draws
 * nothing until the daemon says a restart left something waiting; then keeps its place (min-height) until it is unmounted.
 */
export function RestartBanner({ bridge, conn, events, mission }: { bridge: Bridge | null; conn: Conn; events?: Envelope[]; mission: string }) {
  const [banner, setBanner] = useState<Banner | null>(null);
  const [shown, setShown] = useState(false);
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const [reads, setReads] = useState(0);
  const seq = useRef(0);
  const kind = bridge?.kind ?? null;
  const moved = touched(events);

  // Read only: never an act. A reply for an older read, another mission or an unmounted view is dropped.
  useEffect(() => {
    if (!bridge || kind !== 'app' || !conn.connected) return;
    let gone = false;
    const mine = ++seq.current;
    bridge.session().then((s) => {
      if (gone || mine !== seq.current) return;
      const b = bannerOf(s);
      if (b && mission && b.mission !== mission) return;
      setBanner(b);
      if (b) setShown(true);
    }, () => {});
    return () => { gone = true; };
  }, [bridge, kind, conn.connected, mission, moved, reads]);

  const resumeCannot = restartWords(conn, kind, 'app.recovery_resume', true);
  const pauseCannot = restartWords(conn, kind, 'app.recovery_pause', false);
  const armed = useArmed(bridge, banner ? bannerItem(banner) : null, !!banner && !resumeCannot && !busy, JSON.stringify([banner?.hash ?? '', resumeCannot, busy, said]));

  if (!shown) return <div className="restart-slot" data-slot="restart-banner" />;
  const run = (p: Promise<unknown>, done: string) => {
    setBusy(true);
    setSaid('');
    p.then(() => { setSaid(done); setReads((n) => n + 1); }, (e: unknown) => { setSaid(refusalOf(e)); setReads((n) => n + 1); }).finally(() => setBusy(false));
  };
  const resume = () => {
    if (!bridge || !banner || busy) return;
    const nonce = armed.take();
    if (!nonce) return;
    const arg = resumeArg(banner, nonce);
    if (!arg) return;
    run(bridge.workAct(arg), 'Resumed: the tasks continue and the timers run again under this app\'s seat.');
  };
  const pause = () => {
    if (!bridge || busy) return;
    run(bridge.workAct(PAUSE_ARG), 'Left paused. Nothing runs until you resume it here or at a terminal (`/resume`).');
  };
  const guard = { 'aria-disabled': !armed.armed || busy ? true : undefined, 'data-guard': armed.armed ? undefined : 'wait' } as const;
  return (
    <div className="restart-slot" data-slot="restart-banner" style={{ minHeight: BANNER_MIN_HEIGHT }}>
      <section className="card gold stack" role="region" aria-label="After a restart">
        <strong>The daemon restarted. This work waits for you{banner?.paused ? ' (left paused)' : ''}.</strong>
        {banner ? <BannerBody b={banner} /> : <div className="time">Nothing waits any more.</div>}
        {banner && banner.timers.length > 0 && <div className="time">A timer set from this app never fires on its own after a restart: resume it here, or cancel it under Timers.</div>}
        {banner && (resumeCannot ? <div className="empty cannot" role="note"><Inert s={resumeCannot} /></div> : (
          <div className="answers" role="group" aria-label="After a restart">
            <button type="button" className="btn" {...guard} disabled={busy} onKeyDown={noEnter} onClick={resume}>Resume</button>
            {!pauseCannot && !banner.paused && <button type="button" className="btn small" disabled={busy} onKeyDown={noEnter} onClick={pause}>Leave paused</button>}
            {!armed.armed && <span className="sr-only">Resume takes a click in a moment.</span>}
          </div>
        ))}
        {banner && !resumeCannot && armed.stale && <div className="outcome" role="status" data-kind="stale">What waits could not be confirmed with the daemon. Nothing was sent.</div>}
        {said && <div className="outcome" role="status"><Inert s={said} /></div>}
      </section>
    </div>
  );
}

/** The timers' rows, drawn: role, id and time inert; Show prompt and Cancel by the operator's click. Exported so the inert suite draws it. */
export function TimerRows({ rows, prompts, onShow, onCancel }: { rows: TimerRow[]; prompts?: Record<string, string>; onShow?: (id: string) => void; onCancel?: (id: string) => void }) {
  if (rows.length === 0) return <div className="empty">No timer is pending.</div>;
  return (
    <div className="stack" style={{ gap: 6 }}>
      {rows.map((t) => (
        <article key={t.id} className="card work-row">
          <div className="row">
            <strong><Inert s={t.target} letters /></strong>
            <span className="time mono"><Inert s={t.id} letters /></span>
            <span className="time"><Inert s={t.relative || t.due} /></span>
            {t.every !== null && <span className="tag">repeats</span>}
            {t.held && <span className="tag red">held after a restart</span>}
            {t.fromApp && !t.held && <span className="tag">set from this app</span>}
            <span className="push" />
            {onShow && prompts?.[t.id] === undefined && <button type="button" className="btn small" onClick={() => onShow(t.id)}>Show prompt</button>}
            {onCancel && <button type="button" className="btn small" onKeyDown={noEnter} onClick={() => onCancel(t.id)}>Cancel</button>}
          </div>
          {prompts?.[t.id] !== undefined && <div className="doing"><span className="time">What was typed when it was set: </span><Inert s={prompts[t.id]!} /></div>}
        </article>
      ))}
    </div>
  );
}

/** The timers panel (`data-slot="timers"`): the list, each prompt on request, Cancel, and the form. */
export function Timers({ bridge, conn, events, mission }: { bridge: Bridge | null; conn: Conn; events?: Envelope[]; mission: string }) {
  const [rows, setRows] = useState<TimerRow[] | null>(null);
  const [listSaid, setListSaid] = useState('');
  const [prompts, setPrompts] = useState<Record<string, string>>({});
  const [roles, setRoles] = useState<string[]>([]);
  const [role, setRole] = useState('');
  const [note, setNote] = useState('');
  const [minutes, setMinutes] = useState('');
  const [repeat, setRepeat] = useState(false);
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const [reads, setReads] = useState(0);
  const seq = useRef(0);
  const kind = bridge?.kind ?? null;
  const moved = touched(events);
  const lacks = kind === 'app' && daemonLacks(conn, 'app.timer_cancel', 'control');

  useEffect(() => {
    if (!bridge || kind !== 'app' || !conn.connected || !conn.paired) return;
    let gone = false;
    const mine = ++seq.current;
    bridge.workRead('timers').then((v) => { if (!gone && mine === seq.current) { setRows(timerRows(v).pending); setListSaid(''); } }, (e: unknown) => { if (!gone && mine === seq.current) setListSaid(errorOf(e)); });
    bridge.session().then((s) => {
      if (gone || mine !== seq.current) return;
      const list = (s as { enabled_agents?: unknown } | null)?.enabled_agents;
      const r = Array.isArray(list) ? list.filter((x): x is string => typeof x === 'string' && /^[a-z][a-z0-9_-]{0,63}$/.test(x)) : [];
      setRoles(r);
      setRole((cur) => (r.includes(cur) ? cur : r.includes('orchestrator') ? 'orchestrator' : r[0] ?? ''));
    }, () => {});
    return () => { gone = true; };
  }, [bridge, kind, conn.connected, conn.paired, mission, moved, reads]);

  const setCannot = restartWords(conn, kind, 'app.timer_set', true);
  const cancelCannot = restartWords(conn, kind, 'app.timer_cancel', false);
  const ready = !busy && !setCannot && !!setArg(roles, role, note, minutes, repeat, 'x');
  const form = useArmed(bridge, TIMER_FORM, !setCannot && !busy, JSON.stringify([setCannot, busy, said]));

  if (kind === 'fixture') return <div className="empty">Sample data: there is no daemon to list timers from.</div>;
  if (!conn.connected || !conn.paired) return <div className="empty"><Inert s={noControlWords(conn)} /></div>;
  if (lacks) return <div className="empty">This daemon must be updated for this: `delphi update`, then restart it.</div>;

  const show = (id: string) => {
    if (!bridge) return;
    bridge.workRead('timer', { id }).then((v) => { const p = promptOf(v, id); if (p !== null) setPrompts((m) => ({ ...m, [id]: p })); }, (e: unknown) => setSaid(errorOf(e)));
  };
  const cancel = (id: string) => {
    if (!bridge || busy) return;
    const arg = cancelArg(id);
    if (!arg) return;
    setBusy(true);
    setSaid('');
    bridge.workAct(arg).then(() => setSaid(`Cancelled ${id}.`), (e: unknown) => setSaid(refusalOf(e))).finally(() => { setBusy(false); setReads((n) => n + 1); });
  };
  const submit = () => {
    if (!bridge || !ready) return;
    const nonce = form.take();
    if (!nonce) return;
    const arg = setArg(roles, role, note, minutes, repeat, nonce);
    if (!arg) return;
    setBusy(true);
    setSaid('');
    bridge.workAct(arg).then((v) => { const id = (v as { id?: unknown } | null)?.id; setSaid(typeof id === 'string' ? `Set ${id}.` : 'Set.'); setNote(''); setMinutes(''); }, (e: unknown) => setSaid(refusalOf(e))).finally(() => { setBusy(false); setReads((n) => n + 1); });
  };
  const guard = { 'aria-disabled': !form.armed || !ready ? true : undefined, 'data-guard': form.armed ? undefined : 'wait' } as const;
  return (
    <div className="stack">
      {listSaid ? <div className="daemon-line" role="status"><Inert s={listSaid} /></div> : rows === null ? <div className="empty">Reading the timers.</div> : (
        <TimerRows rows={rows} prompts={prompts} onShow={show} onCancel={cancelCannot ? undefined : cancel} />
      )}
      {setCannot ? <div className="empty cannot" role="note"><Inert s={setCannot} /></div> : (
        <form className="stack" aria-label="Set a timer" onSubmit={(e) => { e.preventDefault(); }}>
          <div className="row">
            <label>Wake <select value={role} onChange={(e) => setRole(e.target.value)}>{roles.map((r) => <option key={r} value={r}>{r}</option>)}</select></label>
            <label>in <input className="field" inputMode="numeric" size={6} value={minutes} onChange={(e) => setMinutes(e.target.value)} aria-label="Minutes from now" /> minutes</label>
            <label><input type="checkbox" checked={repeat} onChange={(e) => setRepeat(e.target.checked)} /> repeat</label>
          </div>
          <textarea className="field" aria-label="What the role is told" maxLength={NOTE_MAX} value={note} onChange={(e) => setNote(e.target.value)} placeholder="What the role should look at when it wakes" />
          <div className="row">
            <button type="button" className="btn" {...guard} disabled={!ready} onKeyDown={noEnter} onClick={submit}>Set timer</button>
            <span className="time">It runs only while this app holds the driver seat; after a restart it waits for you.</span>
          </div>
        </form>
      )}
      {said && <div className="outcome" role="status"><Inert s={said} /></div>}
    </div>
  );
}
