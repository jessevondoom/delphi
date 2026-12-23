// After a daemon restart (spec 138b §2.2 P6 item 1; row 8; AC-2, AC-10, AC-18, AC-24): the restart banner, drawn in the slot the Work
// view and the Chat stream keep for it. What a restart left waiting (tasks, each with its planned action) from `session.snapshot`'s
// `recovery`. "Resume" (`app.recovery_resume`, `control`, bound by the daemon's hash of what is drawn with its nonce, 500 ms after the
// banner last moved; every task listed or none, all of them on the screen) and "Leave paused" (`app.recovery_pause`, for the mission
// drawn). It never acts on its own: nothing is sent on mount, on a read or on an event; only a click sends.
//
// No row moves under the pointer (AC-18; red-team read of #1129, P0-2): the slot keeps a fixed height from before its first read while
// it could show a banner, and the variable parts (the task list, what was said) scroll inside bounded areas of it. The slot's own size
// changes (reserved to empty, empty to reserved) wait, as the steady rows do (`rows.ts`), for 1 s after a click in the view the slot
// sits in, and while the pointer is over it unless the view says no row of it would move (`steady`: Chat, whose thread keeps its
// place). A slot with nothing to show keeps no space, so it never covers the view (the operator, 2026-12-23); the task list itself is held by `useSteadyRows`, and Resume is armed only while the list
// drawn is the list read. A change of mission, connection or workspace, or a failed read, disarms both answers at once.
//
// Every role, id and action is drawn inert. Nothing here moves on its own: no spinner, no countdown. Timers set from the app are out
// by the operator's decision of 2026-12-11.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type RefObject } from 'react';
import { useArmed } from '../armed.ts';
import type { Bridge } from '../bridge.ts';
import { daemonLacks } from '../card.ts';
import { bannerCursor, bannerItem, bannerOf, CUT, pauseArg, refusalOf, RESUME_MAX, resumeArg, resumeBlocked, rowCut, type Banner, type BannerTask } from '../restart.ts';
import { HOLD_MS, useSteadyRows } from '../rows.ts';
import type { Conn, Envelope } from '../types.ts';
import { canControl, noControlWords } from '../work.ts';
import { Inert, noEnter } from './Card.tsx';

/** The height the slot keeps while it could show a banner, before its first read and after (AC-18): the card's padding, its gaps, and
 * the heading, list, answers and said areas whole (`dev/chat-check.mjs` measures it in a browser). */
export const BANNER_HEIGHT = 240;
/** The bounded area the task list scrolls in. */
export const LIST_HEIGHT = 92;
/** The bounded area what was said scrolls in. */
export const SAID_HEIGHT = 40;
/** The heading's one line: it never wraps, so the answers below it keep their place whatever it says. */
export const HEAD_HEIGHT = 20;

/** One line, cut with an ellipsis: a row or a notice never wraps, so nothing beside or below it moves. */
const ONE_LINE: CSSProperties = { whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' };

/** In place of a control whose method this daemon lacks: the same box as the button, saying to update; nothing to click. */
function UpdateNotice({ act, small }: { act: string; small?: boolean }) {
  return <span className={small ? 'btn small' : 'btn'} data-notice={act} role="note" aria-disabled style={ONE_LINE}>Update the daemon (`delphi update`)</span>;
}

/** What stands between the window and an act: `''` when nothing does (no seat: spec 138a §13.2 item 3). `method`: the act in the
 * window's words (`recovery.resume`). A daemon without the method says "update" before any word about the key's grants. */
export function restartWords(conn: Conn, kind: 'fixture' | 'app' | null, method: string): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to act on.';
  if (!conn.connected || !conn.paired) return noControlWords(conn);
  if (daemonLacks(conn, method, 'control')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  if (!canControl(conn)) return noControlWords(conn);
  return '';
}

/** Shown in full: a row wraps (inside the list's bounded area) and nothing of it is cut. */
const FULL: CSSProperties = { whiteSpace: 'normal', overflowWrap: 'anywhere' };

/** One task row, drawn inert: its role, its id and its planned action, all three of which the daemon's hash covers. `gone`: it was
 * resumed or went while the list was held. `full`: drawn whole, wrapping; otherwise on one line, and `cut` marks one whose text the line
 * cuts (AC-24: Resume waits until it is shown whole). Exported so the inert suite draws it. */
export function TaskRow({ t, gone, full = true, cut = false }: { t: BannerTask; gone?: boolean; full?: boolean; cut?: boolean }) {
  return (
    <div className="row" data-task={t.id} data-gone={gone ? 'true' : undefined} data-cut={!full && cut ? 'true' : undefined} style={full ? FULL : ONE_LINE}>
      {!full && cut && <span className="tag amber" title="Cut: press Show all to read it whole">cut</span>}
      <span className="tag">task</span>
      <strong><Inert s={t.role} letters /></strong>
      <span className="time mono"><Inert s={t.id} letters /></span>
      <span className="time"><Inert s={t.action} /></span>
    </div>
  );
}

/** The banner's list as drawn whole (the inert suite's entry). */
export function BannerBody({ b }: { b: Banner }) {
  return <div className="stack" style={{ gap: 4 }}>{b.tasks.map((t) => <TaskRow key={t.id} t={t} />)}</div>;
}

const clock = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

/** Whether the view around `slot` is held: the pointer is over it, or a click there was less than 1 s ago (the steady rows' rule, for the
 * slot's own size). Draws again when a click's hold runs out. */
function useViewHold(slot: RefObject<HTMLDivElement | null>, steady?: Steady): boolean {
  const [, tick] = useState(0);
  const over = useRef(false);
  const clicked = useRef(-Infinity);
  useEffect(() => {
    const view = slot.current?.parentElement;
    if (!view) return;
    const enter = () => { over.current = true; };
    const leave = (e: Event) => {
      const to = (e as PointerEvent).relatedTarget as Node | null;
      if (to && view.contains(to)) return;
      over.current = false;
      tick((n) => n + 1);
    };
    const down = () => { clicked.current = clock(); tick((n) => n + 1); };
    view.addEventListener('pointerover', enter);
    view.addEventListener('pointerout', leave);
    view.addEventListener('click', down, true);
    return () => { view.removeEventListener('pointerover', enter); view.removeEventListener('pointerout', leave); view.removeEventListener('click', down, true); };
  }, [slot]);
  const left = HOLD_MS - (clock() - clicked.current);
  useEffect(() => {
    if (left <= 0) return;
    const t = setTimeout(() => tick((n) => n + 1), left + 10);
    return () => clearTimeout(t);
  });
  return left > 0 || (over.current && !steady?.current?.(BANNER_HEIGHT));
}

/** Asked of the view around the slot: whether `px` above it can come or go with no row moving. */
type Steady = { current: ((px: number) => boolean) | null };

type Read = { scope: number; banner: Banner | null; failed: string };

/**
 * The restart banner (`data-slot="restart-banner"`). `mission`: the mission the frame shows; a read of another is dropped. `workspace`:
 * names the workspace the window is attached to, so a switch disarms. Reserves its height from before its first read, and while there is a
 * banner to answer; with nothing waiting it gives the space back, and what the last act did, or that a read failed, is one line.
 */
export function RestartBanner({ bridge, conn, events, mission, workspace = '', steady: room }: { bridge: Bridge | null; conn: Conn; events?: Envelope[]; mission: string; workspace?: string; steady?: Steady }) {
  const kind = bridge?.kind ?? null;
  const live = !!bridge && kind === 'app' && conn.connected;
  // The generation of what is read (red-team re-read of #1129, P1 2): a new one for another bridge, a connection lost or regained, or
  // another mission, key or workspace, even one that comes back to the same values. Nothing read or said in one is drawn or armed in
  // another, from the very draw of the change.
  const gens = useRef<{ gen: number; key: unknown[] }>({ gen: 0, key: [] });
  const key = [bridge, conn.connected, conn.epoch ?? 0, mission, conn.paired ?? '', workspace];
  if (key.length !== gens.current.key.length || key.some((k, i) => k !== gens.current.key[i])) gens.current = { gen: gens.current.gen + 1, key };
  const scope = gens.current.gen;
  const [read, setRead] = useState<Read>({ scope: -1, banner: null, failed: '' });
  const [said, setSaid] = useState<{ scope: number; words: string }>({ scope: -1, words: '' });
  const [busy, setBusy] = useState(false);
  // "Show all" opens the DISPLAYED list for this generation, whatever its hash: a refresh never cuts it back under the pointer.
  const [expanded, setExpanded] = useState(-1);
  const [reads, setReads] = useState(0);
  const [everShown, setEverShown] = useState(false);
  const seq = useRef(0);
  const slot = useRef<HTMLDivElement | null>(null);
  const cursor = bannerCursor(events);
  // Everything read or said is for one scope (mission, connection, key, workspace): when it changes, nothing of the old one is drawn
  // or armed, from this very draw.
  const current = read.scope === scope ? read : { scope, banner: null, failed: '' };
  const banner = live ? current.banner : null;

  // Read only: never an act. A reply for an older read, another scope or an unmounted view is dropped; a failed read is shown.
  useEffect(() => {
    if (!live || !bridge) return;
    let gone = false;
    const mine = ++seq.current;
    bridge.session().then((s) => {
      if (gone || mine !== seq.current) return;
      const b = bannerOf(s);
      setRead({ scope, banner: b && (!mission || b.mission === mission) ? b : null, failed: '' });
    }, (e: unknown) => {
      if (gone || mine !== seq.current) return;
      setRead({ scope, banner: null, failed: e instanceof Error ? e.message : String(e) });
    });
    return () => { gone = true; };
  }, [bridge, live, scope, cursor, reads]);

  if (banner && !everShown) setEverShown(true);
  const held = useViewHold(slot, room);
  // Reserved while it could show a banner: before the first read of all, while one waits, and, once one was shown, while a later scope
  // is not read yet or its read failed (the banner may still be there).
  const want = live && (read.scope < 0 || !!banner || (everShown && (read.scope !== scope || !!current.failed)));
  const [reserved, setReserved] = useState(live);
  if (want !== reserved && !held) setReserved(want);

  const steady = useSteadyRows(banner?.tasks ?? [], (t) => t.id);
  // What is DISPLAYED (kept steady through the hover and the 1 s after a click) and what Resume is ELIGIBLE to send are apart: the list
  // is cut only until Show all, for the generation; Resume is eligible only while every row of the latest read is drawn, in its order and
  // as read, and its guard starts again (with a nonce for the new hash) whenever that changes (red-team re-read of #1129, P0).
  // A row whose text one line cuts (longer than `ROW_CHARS`, or measured wider than its line in the window) is a cut item, as a row
  // below the cut is: Resume waits until the list is shown in full (red-team read of d6d12645, AC-24).
  const full = expanded === scope;
  const [measured, setMeasured] = useState<{ scope: number; ids: string[] }>({ scope: -1, ids: [] });
  const cutIds = new Set([...(banner?.tasks ?? []).filter(rowCut).map((t) => t.id), ...(measured.scope === scope ? measured.ids : [])]);
  const allShown = !!banner && (full || (banner.tasks.length <= CUT && !banner.tasks.some((t) => cutIds.has(t.id))));
  useLayoutEffect(() => {
    const list = slot.current?.querySelector?.('[data-area="tasks"]');
    if (!list || full) return;
    const over = [...list.querySelectorAll('[data-task]')].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.getAttribute('data-task') ?? '');
    if (over.join() !== (measured.scope === scope ? measured.ids : []).join()) setMeasured({ scope, ids: over });
  });
  const drawnIsRead = !!banner && steady.waiting === 0 && steady.gone.size === 0 && JSON.stringify(steady.rows) === JSON.stringify(banner.tasks);
  const resumeCannot = restartWords(conn, kind, 'recovery.resume');
  // H3 (red-team re-read of #1129, P1 3): a method this daemon lacks gets no button, only an "update" notice in its place.
  const resumeLacks = kind === 'app' && daemonLacks(conn, 'recovery.resume', 'control');
  const pauseLacks = kind === 'app' && daemonLacks(conn, 'recovery.pause', 'control');
  const pauseCannot = restartWords(conn, kind, 'recovery.pause');
  const blocked = banner ? resumeBlocked(banner, allShown) : '';
  const words = said.scope === scope ? said.words : '';
  const armed = useArmed(bridge, banner ? bannerItem(banner) : null, !!banner && !resumeCannot && !blocked && drawnIsRead && !busy, JSON.stringify([scope, banner?.hash ?? '', steady.rows, allShown, resumeCannot, busy, words]));

  const run = (p: Promise<unknown>, done: string) => {
    const at = scope;
    setBusy(true);
    setSaid({ scope: at, words: '' });
    p.then(() => { setSaid({ scope: at, words: done }); setReads((n) => n + 1); }, (e: unknown) => { setSaid({ scope: at, words: refusalOf(e) }); setReads((n) => n + 1); }).finally(() => setBusy(false));
  };
  const resume = () => {
    if (!bridge || !banner || busy) return;
    if (resumeCannot || blocked) { setSaid({ scope, words: resumeCannot || blocked }); return; }
    if (!drawnIsRead) { setSaid({ scope, words: 'The list changed while you were on it: it is drawn again when you move away. Nothing was sent.' }); return; }
    const nonce = armed.take();
    if (!nonce) return;
    const arg = resumeArg(banner, nonce, allShown);
    if (!arg) return;
    run(bridge.workAct(arg), 'Resumed: the tasks continue.');
  };
  const pause = () => {
    if (!bridge || !banner || busy || banner.paused) return;
    if (pauseCannot) { setSaid({ scope, words: pauseCannot }); return; }
    const arg = pauseArg(banner);
    if (!arg) return;
    run(bridge.workAct(arg), 'Left paused. Nothing runs until you resume it here or at a terminal (`/resume`).');
  };

  const box: CSSProperties = { height: BANNER_HEIGHT, overflow: 'hidden', display: 'flex', flexDirection: 'column' };
  const failedWords = `The banner could not be read: ${current.failed}`;
  if (!reserved) return (
    <div ref={slot} className="restart-slot" data-slot="restart-banner">
      {live && (current.failed || words) && <div className="daemon-line" data-area="said" role="status"><Inert s={current.failed ? failedWords : words} /></div>}
    </div>
  );
  if (!banner && !everShown) return <div ref={slot} className="restart-slot" data-slot="restart-banner" data-state="reserved" style={box} />;
  const resumeOff = !banner || !!resumeCannot || !!blocked || !drawnIsRead || !armed.armed || busy;
  const rows = full || (banner?.tasks.length ?? 0) <= CUT ? steady.rows : steady.rows.slice(0, CUT);
  const note = banner ? resumeCannot || (banner.tasks.length > RESUME_MAX ? blocked : '') : '';
  return (
    <div ref={slot} className="restart-slot" data-slot="restart-banner" data-state="shown" style={box}>
      <section className="card gold stack" role="region" aria-label="After a restart" style={{ height: '100%', boxSizing: 'border-box', display: 'flex', flexDirection: 'column' }}>
        <strong style={{ display: 'block', height: HEAD_HEIGHT, lineHeight: `${HEAD_HEIGHT}px`, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis', flex: 'none' }}>{banner ? `The daemon restarted. This work waits for you${banner.paused ? ' (left paused)' : ''}.` : current.failed ? 'After a restart' : 'The daemon restarted. Nothing waits any more.'}</strong>
        <div className="stack" data-area="tasks" style={{ gap: 4, height: LIST_HEIGHT, overflowY: 'auto', flex: 'none' }} {...steady.listProps}>
          {rows.map((t) => <TaskRow key={t.id} t={t} gone={steady.gone.has(t.id)} full={full} cut={cutIds.has(t.id)} />)}
          {banner && !allShown && <button type="button" className="btn small" data-act="show-all" onKeyDown={noEnter} onClick={() => setExpanded(scope)}>Show all {banner.tasks.length} in full</button>}
          {steady.waiting > 0 && <button type="button" className="btn small" data-act="show-new" onKeyDown={noEnter} onClick={steady.show}>{`${steady.waiting} new: show`}</button>}
        </div>
        <div className="answers" role="group" aria-label="After a restart" style={{ flex: 'none' }}>
          {resumeLacks ? <UpdateNotice act="resume" /> : <button type="button" className="btn" data-act="resume" aria-disabled={resumeOff ? true : undefined} data-guard={armed.armed ? undefined : 'wait'} disabled={!banner || busy} onKeyDown={noEnter} onClick={resume}>Resume</button>}
          {pauseLacks ? <UpdateNotice act="pause" small /> : <button type="button" className="btn small" data-act="pause" aria-disabled={!banner || !!pauseCannot || banner.paused ? true : undefined} disabled={!banner || busy || banner.paused} onKeyDown={noEnter} onClick={pause}>Leave paused</button>}
          {banner && !resumeOff ? null : <span className="sr-only">Resume takes a click in a moment, once every task is drawn.</span>}
        </div>
        <div data-area="said" role="status" style={{ height: SAID_HEIGHT, overflowY: 'auto', flex: 'none' }}>
          {current.failed && <div className="outcome" data-kind="failed"><Inert s={failedWords} /></div>}
          {!current.failed && note && <div className="empty cannot" role="note"><Inert s={note} /></div>}
          {banner && !resumeCannot && armed.stale && <div className="outcome" data-kind="stale">What waits could not be confirmed with the daemon. Nothing was sent.</div>}
          {words && <div className="outcome"><Inert s={words} /></div>}
        </div>
      </section>
    </div>
  );
}
