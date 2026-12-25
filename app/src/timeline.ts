// The History timeline (spec 138b-A8 §19.7, slice V5). Pure: the daemon's replies in, the timeline's periods, chapters and moments out.
//
// - Milestones come from `app.history_timeline` (`read`): a kind, a time, a chapter and a title the daemon chose from a fixed list. No
//   body and no operator text, so a key without `private` sees them and nothing else.
// - Session moments come from `history.view` (`private`): each exchange's three lines, Asked, Did and Left open, with the operator's
//   prompt folded inside it. They can quote the operator, so they are read only with `private`.
// - Handoffs come from `app.handoff_list` (`read`: an id, a host word, a time and a size): moments pinned at the top of the app's
//   chapter, each opening the handoff to read before it is resumed.
// - Missions and host sessions are the chapters. A zoom (Day, Week, Month) groups the moments into periods of local time.
//
// Every string here is drawn by the view as text (`Inert`); nothing becomes a label, a link or a command. A plain chat turn never carries
// a merge or done tag: only a milestone has a tag, and its tag is this file's word for its kind.
import { handoffRows, type HandoffRow } from './sessions.ts';

export type Zoom = 'day' | 'week' | 'month';
export const ZOOMS: readonly { key: Zoom; label: string }[] = [
  { key: 'day', label: 'Day' },
  { key: 'week', label: 'Week' },
  { key: 'month', label: 'Month' },
];

/** A chapter's id as the daemon sends one: a mission's or a host session's (`host-…`). */
const CHAPTER_ID = /^[a-z0-9][a-z0-9-]{0,63}$/;
const TASK_ID = /^t_[0-9]{1,12}$/;

export type Milestone = { kind: string; at: string; ms: number; chapter: string; title: string; seq: number; task: string | null };
export type Chapter = { id: string; host: boolean; started: number | null; current: boolean; open: boolean;
  /** Its project, `null` for none; absent where History was not asked for by project (spec 138b §21.2 item 6). */ project?: string | null };
export type TimelinePage = { milestones: Milestone[]; chapters: Chapter[]; more: boolean; nextBefore: string | null };

/** The tag a milestone shows, by its kind; a kind this list does not know shows "MILESTONE". */
export const MILESTONE_TAGS: Readonly<Record<string, string>> = {
  merge: 'MERGED',
  pull_request: 'PULL REQUEST',
  council_ruling: 'COUNCIL RULING',
  decision_answered: 'DECISION ANSWERED',
  lesson_accepted: 'LESSON ACCEPTED',
  research_completed: 'RESEARCH COMPLETED',
  ratified: 'RATIFIED',
};
export const tagOf = (kind: string): string => MILESTONE_TAGS[kind] ?? 'MILESTONE';

const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const msOf = (t: string): number => {
  const n = Date.parse(t);
  return Number.isFinite(n) ? n : NaN;
};

/** An `app.history_timeline` reply, or `null` when it is not of the daemon's shape. A row not of its form is left out. */
export function timelineOf(reply: unknown): TimelinePage | null {
  const r = (reply ?? {}) as Record<string, unknown>;
  if (!Array.isArray(r.milestones) || !Array.isArray(r.chapters)) return null;
  const milestones = (r.milestones as unknown[]).flatMap((x): Milestone[] => {
    const o = (x ?? {}) as Record<string, unknown>;
    const chapter = str(o.chapter);
    const ms = msOf(str(o.at));
    if (!CHAPTER_ID.test(chapter) || !Number.isFinite(ms) || typeof o.seq !== 'number') return [];
    const task = str(o.task_id);
    return [{ kind: str(o.kind), at: str(o.at), ms, chapter, title: str(o.title), seq: o.seq, task: TASK_ID.test(task) ? task : null }];
  });
  const chapters = (r.chapters as unknown[]).flatMap((x): Chapter[] => {
    const o = (x ?? {}) as Record<string, unknown>;
    const id = str(o.id);
    if (!CHAPTER_ID.test(id)) return [];
    const started = msOf(str(o.started));
    return [{ id, host: o.kind === 'host_session', started: Number.isFinite(started) ? started : null, current: o.current === true, open: o.open === true, ...(o.project_id === undefined ? {} : { project: str(o.project_id) || null }) }];
  });
  const next = str(r.next_before);
  return { milestones, chapters, more: r.more === true, nextBefore: r.more === true && Number.isFinite(msOf(next)) ? next : null };
}

/** Two pages as one: the older page's milestones after the newer's, each milestone once; a chapter's newest facts win. */
export function mergePages(newer: TimelinePage, older: TimelinePage): TimelinePage {
  const seen = new Set(newer.milestones.map((m) => `${m.chapter}#${m.seq}`));
  const ids = new Set(newer.chapters.map((c) => c.id));
  return {
    milestones: [...newer.milestones, ...older.milestones.filter((m) => !seen.has(`${m.chapter}#${m.seq}`))],
    chapters: [...newer.chapters, ...older.chapters.filter((c) => !ids.has(c.id))],
    more: older.more,
    nextBefore: older.nextBefore,
  };
}

/** One exchange of `history.view`, as the timeline draws it: its three lines and the prompt it started from. */
export type Session = { id: string; at: string; ms: number; chapter: string; asked: string; did: string; open: string; prompt: string; cut: boolean };

/** The integrity mark and the session moments of a `history.view` reply (§19.7 items 3 and 6). Records whose time does not read are
 * left out; a record with no mission is filed under no chapter (`''`). */
export function sessionsOf(view: unknown): { sessions: Session[]; mark: string; off: string } {
  const v = (view ?? {}) as Record<string, unknown>;
  if (v.state === 'off' || v.state === 'unreadable') return { sessions: [], mark: '', off: str(v.message) || 'The project history is off.' };
  const recs = Array.isArray(v.records) ? (v.records as unknown[]) : [];
  const sessions = recs.flatMap((x): Session[] => {
    const o = (x ?? {}) as Record<string, unknown>;
    const ms = msOf(str(o.at));
    if (!Number.isFinite(ms)) return [];
    const reply = (o.reply ?? null) as Record<string, unknown> | null;
    const prompt = (o.prompt ?? null) as Record<string, unknown> | null;
    const mission = str(o.mission);
    return [{
      id: str(o.id), at: str(o.at), ms, chapter: CHAPTER_ID.test(mission) ? mission : '',
      asked: str(reply?.asked), did: str(reply?.did), open: str(reply?.open), prompt: str(prompt?.text), cut: prompt?.cut === true,
    }];
  });
  return { sessions, mark: markOf(v), off: '' };
}

const count = (v: unknown): number => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? Math.floor(v) : 0);

/** The one quiet header mark (§19.7 item 6), from the history's own integrity check: "All 7 records verified", or what fell short. */
export function markOf(v: Record<string, unknown>): string {
  const total = count(v.total);
  if (total === 0) return '';
  const verified = count(v.verified);
  const broken = count(v.chain_broken);
  const unverifiable = count(v.unverifiable);
  if (verified === total && broken === 0 && unverifiable === 0) return `All ${total} ${total === 1 ? 'record' : 'records'} verified`;
  const parts = [`${verified} of ${total} records verified`];
  if (broken > 0) parts.push(`${broken} with a broken chain`);
  if (unverifiable > 0) parts.push(`${unverifiable} unverifiable`);
  return parts.join(' · ');
}

/** The handoffs of an `app.handoff_list` reply, as moments (`sessions.ts` checks each id and host word). */
export const handoffsOf = (reply: unknown): HandoffRow[] => handoffRows(reply);

export type Moment =
  | { type: 'milestone'; key: string; ms: number; m: Milestone }
  | { type: 'session'; key: string; ms: number; s: Session };
export type Period = { key: string; label: string; moments: Moment[] };
export type ChapterGroup = { chapter: Chapter; periods: Period[] };

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const pad = (n: number) => String(n).padStart(2, '0');
const dayKey = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
const startOfDay = (ms: number) => { const d = new Date(ms); d.setHours(0, 0, 0, 0); return d; };
/** Monday of the week `ms` is in, local time. */
const startOfWeek = (ms: number) => { const d = startOfDay(ms); d.setDate(d.getDate() - ((d.getDay() + 6) % 7)); return d; };
const short = (d: Date) => `${d.getDate()} ${MONTHS[d.getMonth()]!.slice(0, 3)}`;

/** The period a time falls in at a zoom, in local time: its key and the words its heading shows. `now` is the caller's. */
export function periodOf(ms: number, zoom: Zoom, now: number): { key: string; label: string } {
  if (zoom === 'month') {
    const d = new Date(ms);
    return { key: `${d.getFullYear()}-${pad(d.getMonth() + 1)}`, label: `${MONTHS[d.getMonth()]} ${d.getFullYear()}` };
  }
  if (zoom === 'week') {
    const w = startOfWeek(ms);
    const label = dayKey(w) === dayKey(startOfWeek(now)) ? 'This week' : `Week of ${short(w)}${w.getFullYear() === new Date(now).getFullYear() ? '' : ` ${w.getFullYear()}`}`;
    return { key: `w${dayKey(w)}`, label };
  }
  const d = startOfDay(ms);
  const today = startOfDay(now);
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  const label = dayKey(d) === dayKey(today) ? 'Today' : dayKey(d) === dayKey(yesterday) ? 'Yesterday' : `${DAYS[d.getDay()]} ${short(d)}${d.getFullYear() === today.getFullYear() ? '' : ` ${d.getFullYear()}`}`;
  return { key: dayKey(d), label };
}

/** A local, relative time (§19.7 item 6): "just now", "5 min ago", "3 h ago", "yesterday", "4 days ago", else the day. */
export function relTime(ms: number, now: number): string {
  const s = Math.round((now - ms) / 1000);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  const days = Math.round((startOfDay(now).getTime() - startOfDay(ms).getTime()) / 86_400_000);
  if (days <= 0) return `${Math.floor(s / 3600)} h ago`;
  if (days === 1) return 'yesterday';
  if (days < 7) return `${days} days ago`;
  const d = new Date(ms);
  return `${short(d)}${d.getFullYear() === new Date(now).getFullYear() ? '' : ` ${d.getFullYear()}`}`;
}

/** Whether a page is one project's, as it was asked for: every chapter says whose it is. A daemon that does not know the question answers for
 * every project, and that is not drawn under one project's name. */
export const pageOfProject = (page: TimelinePage, project: string): boolean => page.chapters.every((c) => c.project === null || c.project === project) && page.milestones.every((m) => page.chapters.some((c) => c.id === m.chapter));

/** The project's chapters, then those of no project, each part in its own order. */
export const byProject = (groups: ChapterGroup[]): { own: ChapterGroup[]; none: ChapterGroup[] } => ({ own: groups.filter((g) => g.chapter.project !== null), none: groups.filter((g) => g.chapter.project === null) });

/** A chapter the daemon did not list (a session's mission it did not read): a mission chapter with nothing known about it. */
const bare = (id: string): Chapter => ({ id, host: id.startsWith('host-'), started: null, current: false, open: false });

/**
 * The timeline (§19.7 item 1): its chapters, the one with the newest moment first; in each, its moments newest first under the headings
 * of the zoom's periods (Today, Week of 7 Dec, December 2026). Milestones and session moments share one rail. With `pinned`, the app's
 * chapter comes first even with no moment, so the handoffs waiting can sit at its top.
 */
export function chaptersOf(page: TimelinePage, sessions: Session[], zoom: Zoom, now: number, pinned: Chapter | null = null): ChapterGroup[] {
  const chapters = new Map(page.chapters.map((c) => [c.id, c] as const));
  const moments: { chapter: string; m: Moment }[] = [
    ...page.milestones.map((m) => ({ chapter: m.chapter, m: { type: 'milestone' as const, key: `m:${m.chapter}#${m.seq}`, ms: m.ms, m } })),
    ...sessions.map((s, i) => ({ chapter: s.chapter, m: { type: 'session' as const, key: `s:${s.id}:${i}`, ms: s.ms, s } })),
  ].sort((a, b) => b.m.ms - a.m.ms);
  const groups: ChapterGroup[] = pinned ? [{ chapter: pinned, periods: [] }] : [];
  for (const { chapter, m } of moments) {
    let group = groups.find((g) => g.chapter.id === chapter);
    if (!group) { group = { chapter: chapters.get(chapter) ?? bare(chapter), periods: [] }; groups.push(group); }
    const p = periodOf(m.ms, zoom, now);
    let period = group.periods.find((x) => x.key === p.key);
    if (!period) { period = { ...p, moments: [] }; group.periods.push(period); }
    period.moments.push(m);
  }
  return groups;
}

/** The app's own chapter: the one the daemon marks current, where the handoffs waiting are pinned. */
export const currentChapter = (page: TimelinePage | null): Chapter | null => page?.chapters.find((c) => c.current) ?? null;
