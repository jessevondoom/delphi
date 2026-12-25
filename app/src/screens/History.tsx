// History (spec 138b-A8 §19.7, slice V5): one vertical timeline of the workspace, zoomed by Day, Week or Month and grouped into chapters
// (its missions and host sessions). Milestones are its backbone (`app.history_timeline`, `read`: a kind, a time, a chapter and a fixed
// title; no body, no operator text). Session moments, three lines each (Asked, Did, Left open) with the operator's prompt folded inside,
// come from `history.view` under `private`: a key without it sees the milestones only, and the view says what the grant is. Handoffs
// waiting are moments pinned at the top of the app's chapter; "Open to resume" opens one to be read before it is resumed (P3: only an
// opened handoff offers Resume). A mission's chapter opens its details (the Missions view: reopen, new session, context).
//
// Every string the daemon sent is drawn inert; ids, sequence numbers and exact times sit behind Details (§19.3 item 4). Nothing here
// exports, copies, pins or saves, and nothing moves: the zoom changes the grouping, never an animation.
import { Narrow, PageHead } from '../components/Page.tsx';
import { Segmented } from '../components/Segmented.tsx';
import { useEffect, useState, type ReactNode } from 'react';
import type { Bridge } from '../bridge.ts';
import { daemonLacks } from '../card.ts';
import { escapeHidden } from '../inert.ts';
import { privateWords } from '../owed.ts';
import { type ReadOnly } from '../projects.ts';
import type { HandoffRow } from '../sessions.ts';
import { ZOOMS, byProject, chaptersOf, currentChapter, handoffsOf, mergePages, pageOfProject, relTime, sessionsOf, tagOf, timelineOf, type Chapter, type ChapterGroup, type Milestone, type Session, type TimelinePage, type Zoom } from '../timeline.ts';
import type { Conn } from '../types.ts';
import { Inert } from './Card.tsx';

/** What the view says in place of the session moments without `private`. */
export const SESSIONS_PRIVATE = 'Session summaries and your prompts are private records (they can quote what you typed): this app reads them';

/** A project's History from a Delphi that cannot list one project's. */
export const NOT_BY_PROJECT = 'This daemon must be updated to show one project’s history: `delphi update`, then restart it.';
/** Where no conversation is open, which the session summaries are read in. */
export const SESSIONS_NEED_OPEN = 'Session summaries are shown once this app may open the project’s conversation.';

const errorOf = (e: unknown): string => escapeHidden(e instanceof Error ? e.message : String(e));

function ChapterHead({ chapter, now, onMission }: { chapter: Chapter; now: number; onMission?: () => void }) {
  const what = chapter.host ? 'HOST SESSION' : 'MISSION';
  return (
    <div className="chapter-head">
      <div className="row" style={{ gap: 8 }}>
        <span className={chapter.current ? 'tag green' : 'tag'}>{chapter.current ? `ACTIVE CHAPTER · ${what}` : `CHAPTER · ${what}`}</span>
        <strong className="chapter-title">{chapter.id ? <Inert s={chapter.id} letters /> : 'Not filed under a mission'}</strong>
      </div>
      <div className="row" style={{ gap: 8 }}>
        {chapter.started !== null && <span className="rel-time">Started {relTime(chapter.started, now)}</span>}
        {!chapter.host && chapter.id && onMission && <button type="button" className="btn sm" onClick={onMission}>Mission details</button>}
      </div>
    </div>
  );
}

function SessionMoment({ s, now }: { s: Session; now: number }) {
  const lines: [string, string][] = [['Asked', s.asked], ['Did', s.did], ['Left open', s.open]];
  return (
    <article className="card moment">
      <div className="row" style={{ justifyContent: 'space-between' }}>
        <strong>Session</strong>
        <span className="rel-time">{relTime(s.ms, now)}</span>
      </div>
      {lines.some(([, t]) => t) ? (
        <div className="moment-lines">
          {lines.map(([k, t]) => <div key={k}><strong>{k}:</strong> {t ? <Inert s={t} /> : '—'}</div>)}
        </div>
      ) : <div className="muted">No summary was recorded for this exchange.</div>}
      {s.prompt && (
        <details className="item-details">
          <summary>Your prompt</summary>
          <div className="moment-prompt"><Inert s={s.prompt} />{s.cut ? ' … (cut)' : ''}</div>
        </details>
      )}
      <details className="item-details"><summary>Details</summary><span className="time mono"><Inert s={s.id} letters /> · <Inert s={s.at} /></span></details>
    </article>
  );
}

function MilestoneMoment({ m, now }: { m: Milestone; now: number }) {
  return (
    <article className="card moment milestone">
      <div className="row" style={{ justifyContent: 'space-between' }}>
        <div className="row" style={{ gap: 8 }}><span className="tag green">{tagOf(m.kind)}</span> <strong><Inert s={m.title} /></strong></div>
        <span className="rel-time">{relTime(m.ms, now)}</span>
      </div>
      <details className="item-details">
        <summary>Details</summary>
        <span className="time mono">event {m.seq}{m.task ? <> · task <Inert s={m.task} letters /></> : null} · <Inert s={m.at} /></span>
      </details>
    </article>
  );
}

function HandoffMoment({ h, now, onOpen }: { h: HandoffRow; now: number; onOpen?: () => void }) {
  const ms = Date.parse(h.at);
  return (
    <article className="card moment handoff">
      <div className="row" style={{ justifyContent: 'space-between' }}>
        <div className="row" style={{ gap: 8 }}><span className="tag blue">HANDOFF</span> <strong>from <Inert s={h.host} letters /></strong></div>
        <span className="rel-time">{Number.isFinite(ms) ? relTime(ms, now) : <Inert s={h.at} />}</span>
      </div>
      <div className="muted">A coding tool left this for the project. Open it to read it, then resume it there.</div>
      <div className="row" style={{ gap: 8 }}>
        {onOpen && <button type="button" className="btn primary sm" onClick={onOpen}>Open to resume</button>}
        <details className="item-details"><summary>Details</summary><span className="time mono"><Inert s={h.id} letters /></span></details>
      </div>
    </article>
  );
}

export type TimelineBodyProps = {
  groups: ChapterGroup[];
  handoffs: HandoffRow[];
  now: number;
  onMission?: (id: string) => void;
  onHandoff?: (id: string) => void;
};

/** The timeline, drawn: each chapter with its head and its rail, the handoffs waiting pinned at the top of the app's chapter, then the
 * moments under the zoom's period headings. Exported so the inert suite draws it. */
export function TimelineBody({ groups, handoffs, now, onMission, onHandoff }: TimelineBodyProps) {
  if (groups.every((g) => g.periods.length === 0) && handoffs.length === 0) return <div className="empty">Nothing has happened here yet. Merges, Council rulings, decisions answered, lessons accepted and research completed appear here as they happen.</div>;
  // The handoffs are the open project's: never pinned in a conversation of no project.
  const pinnedIn = groups.find((g) => g.chapter.current && g.chapter.project !== null)?.chapter.id ?? null;
  const { own, none } = byProject(groups.filter((g) => g.periods.length > 0 || (g.chapter.id === pinnedIn && handoffs.length > 0)));
  const section = (g: ChapterGroup) => (
    <section key={g.chapter.id || '-'} className="timeline-chapter" aria-label={g.chapter.host ? 'A host session' : 'A mission'}>
      <ChapterHead chapter={g.chapter} now={now} onMission={onMission ? () => onMission(g.chapter.id) : undefined} />
      <div className="timeline-rail">
        {g.chapter.id === pinnedIn && handoffs.map((h) => <HandoffMoment key={h.id} h={h} now={now} onOpen={onHandoff ? () => onHandoff(h.id) : undefined} />)}
        {g.periods.map((p) => (
          <div key={p.key} className="timeline-period">
            <h3 className="caps period-head">{p.label}</h3>
            {p.moments.map((m) => (m.type === 'milestone' ? <MilestoneMoment key={m.key} m={m.m} now={now} /> : <SessionMoment key={m.key} s={m.s} now={now} />))}
          </div>
        ))}
      </div>
    </section>
  );
  return (
    <div className="timeline">
      {handoffs.length > 0 && pinnedIn === null && (
        <section className="timeline-chapter" aria-label="Handoffs waiting">
          <div className="chapter-head"><span className="tag blue">HANDOFFS WAITING</span></div>
          <div className="timeline-rail">{handoffs.map((h) => <HandoffMoment key={h.id} h={h} now={now} onOpen={onHandoff ? () => onHandoff(h.id) : undefined} />)}</div>
        </section>
      )}
      {own.map(section)}
      {none.length > 0 && <h2 className="section-label no-project-head">No project</h2>}
      {none.map(section)}
    </div>
  );
}

/** What stands between the window and the milestones: `''` when nothing does. */
export function timelineWords(conn: Conn, kind: 'fixture' | 'app' | null): string {
  if (kind === 'fixture') return '';
  if (!conn.connected) return 'Not connected to the daemon.';
  if (!conn.paired) return 'This window only reads what any paired key may: it has no paired key. `delphi app` in a terminal pairs it.';
  if (daemonLacks(conn, 'history.timeline', 'read')) return 'This daemon must be updated for the timeline: `delphi update`, then restart it.';
  return '';
}

/**
 * `where`: the attached workspace (its daemon's hash), so a switch clears what was shown and reads again. `onMission` opens a mission's
 * details, `onHandoff` a waiting handoff (to read it before it is resumed). `project`: the one that is open; the lists are its own, then
 * the conversations of no project (spec 138b §21.2 item 6). `why`: nothing new is started in what is drawn, and `note` says so here.
 */
export function History({ bridge, conn, where = '', project = null, why = null, note, onMission, onHandoff }: { bridge: Bridge | null; conn: Conn; where?: string; project?: string | null; why?: ReadOnly | null; note?: ReactNode; onMission?: (id: string) => void; onHandoff?: (id: string) => void }) {
  const [zoom, setZoom] = useState<Zoom>('day');
  const [page, setPage] = useState<TimelinePage | null>(null);
  const [said, setSaid] = useState('');
  const [older, setOlder] = useState<string>('idle');
  const [handoffs, setHandoffs] = useState<HandoffRow[]>([]);
  const [hist, setHist] = useState<ReturnType<typeof sessionsOf> | null>(null);
  const [histSaid, setHistSaid] = useState('');
  const kind = bridge?.kind ?? null;
  const blocked = bridge ? timelineWords(conn, kind) : 'Not connected to the daemon.';
  const noPrivate = privateWords(conn, kind, 'notes.get', SESSIONS_PRIVATE);

  // With no conversation open there is none whose sessions could be read: the daemon would answer for another project's.
  const unopened = why === 'no_control';

  // The milestones: read when the view is shown, when the zoom changes and when the connection, the key or the workspace changes;
  // never on a timer. What was shown is cleared first, so another workspace's timeline is never drawn under this one.
  useEffect(() => {
    setPage(null); setSaid(''); setOlder('idle');
    if (!bridge || blocked) return;
    let gone = false;
    bridge.workRead('timeline', { zoom }).then(
      (v) => { if (!gone) { const p = timelineOf(v); if (p && project && !pageOfProject(p, project)) setSaid(NOT_BY_PROJECT); else if (p) setPage(p); else setSaid('The daemon answered in a shape this app does not read.'); } },
      (e: unknown) => { if (!gone) setSaid(errorOf(e)); },
    );
    return () => { gone = true; };
  }, [bridge, blocked, zoom, conn.connected, conn.paired, where, project]);

  // The handoffs waiting (`read`): a list with no body. A refusal leaves the list empty; the Handoffs view says why.
  useEffect(() => {
    setHandoffs([]);
    if (!bridge || blocked || kind !== 'app') return;
    let gone = false;
    bridge.workRead('handoffs').then((v) => { if (!gone) setHandoffs(handoffsOf(v)); }, () => {});
    return () => { gone = true; };
  }, [bridge, blocked, kind, conn.connected, conn.paired, where]);

  // The session moments and the integrity mark (`private`).
  useEffect(() => {
    setHist(null); setHistSaid('');
    if (!bridge || noPrivate || unopened) return;
    let gone = false;
    bridge.privy('history').then((v) => { if (!gone) setHist(sessionsOf(v)); }, (e: unknown) => { if (!gone) setHistSaid(errorOf(e)); });
    return () => { gone = true; };
  }, [bridge, noPrivate, unopened, conn.connected, conn.paired, where]);

  const earlier = () => {
    if (!bridge || !page?.nextBefore || older === 'busy') return;
    setOlder('busy');
    bridge.workRead('timeline', { zoom, before: page.nextBefore }).then(
      (v) => { const p = timelineOf(v); if (p && !(project && !pageOfProject(p, project))) { setPage((cur) => (cur ? mergePages(cur, p) : p)); setOlder('idle'); } else setOlder('The daemon answered in a shape this app does not read.'); },
      (e: unknown) => setOlder(errorOf(e)),
    );
  };

  const now = Date.now();
  const current = currentChapter(page);
  // A session of a conversation of no project is of none too, though the daemon lists no chapter for it.
  const groups = (page ? chaptersOf(page, hist?.sessions ?? [], zoom, now, handoffs.length > 0 && current?.project !== null ? current : null) : [])
    .map((g) => (why === 'no_project' && project && g.chapter.project === undefined ? { ...g, chapter: { ...g.chapter, project: null } } : g));
  const sub = [hist?.mark, 'Missions, milestones, sessions and handoffs on one timeline'].filter(Boolean).join(' · ');
  return (
    <main className="main">
      <PageHead title="History" sub={sub} right={<Segmented label="Zoom" segments={ZOOMS} value={zoom} onChange={setZoom} />} />
      <Narrow>
        {note}
        {unopened && !blocked && !noPrivate && <div className="daemon-line" role="note">{SESSIONS_NEED_OPEN}</div>}
        {noPrivate && !blocked && <div className="daemon-line" role="note"><Inert s={noPrivate} /></div>}
        {hist?.off && <div className="daemon-line" role="note"><Inert s={hist.off} /></div>}
        {histSaid && <div className="daemon-line" role="status"><Inert s={histSaid} /></div>}
        {blocked ? <div className="empty">{blocked}</div>
          : said ? <div className="daemon-line" role="status"><Inert s={said} /></div>
          : page ? (
            <>
              <TimelineBody groups={groups} handoffs={handoffs} now={now} onMission={onMission} onHandoff={onHandoff} />
              {page.nextBefore && (
                <div className="row timeline-more">
                  <button type="button" className="btn" disabled={older === 'busy'} onClick={earlier}>{older === 'busy' ? 'Reading…' : 'Earlier'}</button>
                  {older !== 'idle' && older !== 'busy' && <span className="daemon-line" role="status"><Inert s={older} /></span>}
                </div>
              )}
            </>
          ) : <div className="empty">Reading the history.</div>}
      </Narrow>
    </main>
  );
}
