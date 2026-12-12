// After a daemon restart (spec 138b §2.2 P6 item 1; row 8; AC-2, AC-10, AC-18): the restart banner, drawn in the slot the Work view and
// the Chat stream keep for it. What a restart left waiting (tasks) from `session.snapshot`'s `recovery`. "Resume" (`app.recovery_resume`,
// the seat, bound by the daemon's hash of what is drawn with its nonce, 500 ms after the banner last moved) and "Leave paused"
// (`app.recovery_pause`, no seat). It never acts on its own: nothing is sent on mount, on a read or on an event; only a click sends. Once
// shown it keeps its place until the window leaves the workspace, saying what was done, so nothing below it moves when it is answered.
// Every role and id is drawn inert. Nothing here moves on its own: no spinner, no countdown. Timers set from the app are out by the
// operator's decision of 2026-12-11.
import { useEffect, useRef, useState } from 'react';
import { useArmed } from '../armed.ts';
import type { Bridge } from '../bridge.ts';
import { daemonLacks } from '../card.ts';
import { bannerItem, bannerOf, PAUSE_ARG, refusalOf, resumeArg, touchesBanner, type Banner } from '../restart.ts';
import type { Conn, Envelope } from '../types.ts';
import { canControl, noControlWords } from '../work.ts';
import { Inert, noEnter } from './Card.tsx';

/** The height the banner keeps once shown (AC-18: what is below it does not move when it is answered). */
export const BANNER_MIN_HEIGHT = 96;

/** What stands between the window and an act: `''` when nothing does. `seat`: the act needs the driver seat. */
export function restartWords(conn: Conn, kind: 'fixture' | 'app' | null, method: string, seat: boolean): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to act on.';
  if (!canControl(conn)) return noControlWords(conn);
  if (daemonLacks(conn, method, 'control')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  if (seat && conn.seat?.state !== 'driving') return 'This starts work, so it needs the driver seat: press Drive here in the Work view first.';
  return '';
}

/** How many events of the kinds that change the banner have arrived: a read is made again when it moves. */
const touched = (events: Envelope[] | undefined): number => (events ?? []).filter((e) => touchesBanner(e.type)).length;

/** The banner's list, drawn: each role and id inert; only what the daemon's hash covers (a task's id and role), so Resume is bound to
 * what is drawn. Exported so the inert suite draws it. */
export function BannerBody({ b }: { b: Banner }) {
  return (
    <div className="stack" style={{ gap: 4 }}>
      {b.tasks.map((t) => (
        <div key={t.id} className="row"><span className="tag">task</span><strong><Inert s={t.role} letters /></strong><span className="time mono"><Inert s={t.id} letters /></span></div>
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
    run(bridge.workAct(arg), 'Resumed: the tasks continue.');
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
