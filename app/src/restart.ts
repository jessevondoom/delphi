// After a daemon restart (spec 138b §2.2 P6 item 1; row 8). Pure: the daemon's replies in, checked rows and the acts' arguments out.
// The restart banner is read from `session.snapshot`'s `recovery` (`read`): the tasks a restart left with each one's planned action,
// "left paused", and the daemon's hash of exactly those rows. Timers set from the app are out by the operator's decision of 2026-12-11.
// Every role, id and action is text the daemon or an agent wrote: the views draw it inert, never as a label, a link or a command. An act
// sends ids and the daemon's hash, never a string the view drew. Resume sends every task the banner drew or none (the daemon refuses a
// subset), so the hash its nonce is bound to covers the exact selection.
import type { NonceItem } from './card.ts';
import { MISSION_ID } from './sessions.ts';

const HASH = /^[0-9a-f]{64}$/;
/** A task's id as the daemon makes one (`t_` and digits); the bridge and the daemon check the same form. */
export const TASK_ID = /^t_[0-9]{1,12}$/;
/** A role's id as the daemon names one. */
export const ROLE = /^[a-z][a-z0-9_-]{0,63}$/;
/** The longest planned action drawn; a longer one makes the banner undrawable, as one not of its form does. */
export const ACTION_MAX = 1000;
/** The most ids one Resume sends (the daemon's `RESUME_MAX`); a banner with more is resumed at a terminal. */
export const RESUME_MAX = 64;
/** The rows drawn before "Show all". */
export const CUT = 4;
/** The longest row (role, id and action) drawn on one line; a longer one is cut with an ellipsis until the list is shown in full. */
export const ROW_CHARS = 72;

/** Whether a row's text (all of which the hash covers) is longer than one line holds, so it is cut while the list is collapsed. */
export const rowCut = (t: BannerTask): boolean => [...`${t.role} ${t.id} ${t.action}`].length > ROW_CHARS;

const str = (v: unknown): string => (typeof v === 'string' ? v : '');

export type BannerTask = { id: string; role: string; action: string };
export type Banner = { mission: string; tasks: BannerTask[]; paused: boolean; hash: string };

/**
 * The restart banner of a `session.snapshot` reply, or `null` when there is nothing to say (no task waiting) or the reply is not of the
 * daemon's shape. Every task the daemon's hash covers is kept as sent, with its planned action: one not of its form makes the whole
 * banner undrawable, so Resume is never armed on a list the view did not draw whole (§2.1 rule 6).
 */
export function bannerOf(snapshot: unknown): Banner | null {
  const s = (snapshot ?? {}) as Record<string, unknown>;
  const r = (s.recovery ?? null) as Record<string, unknown> | null;
  if (!r || !MISSION_ID.test(str(s.mission_id)) || !HASH.test(str(r.recovery_blake3))) return null;
  const raw = Array.isArray(r.tasks) ? r.tasks : [];
  if (raw.length === 0) return null;
  const tasks: BannerTask[] = [];
  for (const x of raw) {
    const o = (x ?? {}) as Record<string, unknown>;
    if (!TASK_ID.test(str(o.task_id)) || !ROLE.test(str(o.role)) || typeof o.action !== 'string' || o.action.length > ACTION_MAX) return null;
    tasks.push({ id: str(o.task_id), role: str(o.role), action: o.action });
  }
  return { mission: str(s.mission_id), tasks, paused: r.paused === true, hash: str(r.recovery_blake3) };
}

/** The nonce item of Resume: the banner of its mission, with the daemon's hash. */
export const bannerItem = (b: Banner): NonceItem => ({ id: `recovery:${b.mission}`, hash: b.hash });

export type RestartAct =
  | { act: 'recovery_resume'; mission_id: string; payload_blake3: string; task_ids: string[]; nonce: string }
  | { act: 'recovery_pause'; mission_id: string };

/** Why Resume cannot be sent from the window as the banner is drawn: `''` when it can. `allDrawn`: every row is on the screen, none of
 * its text cut. */
export function resumeBlocked(b: Banner, allDrawn: boolean): string {
  if (b.tasks.length > RESUME_MAX) return `More than ${RESUME_MAX} tasks wait: resume them at a terminal (\`/resume\`). Nothing was sent.`;
  if (!allDrawn) return 'Resume continues every task listed: press Show all to see each of them in full first. Nothing was sent.';
  return '';
}

/** Resume: every task the banner drew, by id, with its hash. `null` when the banner is not of its form, is cut, or holds too many. */
export function resumeArg(b: Banner, nonce: string, allDrawn: boolean): RestartAct | null {
  if (resumeBlocked(b, allDrawn) || !MISSION_ID.test(b.mission) || !HASH.test(b.hash) || b.tasks.length === 0 || !b.tasks.every((t) => TASK_ID.test(t.id))) return null;
  return { act: 'recovery_resume', mission_id: b.mission, payload_blake3: b.hash, task_ids: b.tasks.map((t) => t.id), nonce };
}

/** Leave paused, for the mission the banner was drawn for (the daemon refuses it once the app's mission has changed). */
export const pauseArg = (b: Banner): RestartAct | null => (MISSION_ID.test(b.mission) ? { act: 'recovery_pause', mission_id: b.mission } : null);

/** The daemon's fixed refusals for these acts, matched whole after the bridge's prefix, and what the views say. Anything else is shown
 * as the bridge gave it, inert. */
const REFUSALS: [RegExp, string][] = [
  [/^the daemon refused \(-?\d+\): the restart banner changed since it was drawn: read it again$/, 'What waits changed since this was drawn. Nothing was resumed: it is read again.'],
  [/^the daemon refused \(-?\d+\): that task is not waiting in the restart banner$/, 'That no longer waits. Nothing was resumed.'],
  [/^the daemon refused \(-?\d+\): the app resumes every task the banner drew, or none: name them all, as drawn$/, 'Resume continues every task listed or none. Nothing was resumed.'],
  [/^the daemon refused \(-?\d+\): the mission changed since the banner was drawn: read it again$/, 'The mission changed since this was drawn. Nothing was done: it is read again.'],
  [/^this app does not hold the driver seat: press Drive here in the Work view first$/, 'This needs the driver seat: press Drive here in the Work view first. Nothing was sent.'],
  [/^the daemon refused \(-?\d+\): (`[a-z._]+` needs the driver seat: claim it with `driver` in `app\.hello`|another client holds the driver seat|another client holds the driver seat now)$/, 'This needs the driver seat, which this app does not hold: press Drive here in the Work view. Nothing was started.'],
];

export function refusalOf(e: unknown): string {
  const said = e instanceof Error ? e.message : String(e);
  for (const [re, words] of REFUSALS) if (re.test(said)) return words;
  return said;
}

/** Whether an event changes what the banner shows, so it is read again: a session's, a task's, or a resume's. */
export const touchesBanner = (type: string): boolean => type === 'session.started' || type === 'task.created' || type === 'task.done' || type === 'task.failed' || type === 'recovery.resumed';

/** Where the event stream stands for the banner: the identity of the last event that changes it (its sequence number where the daemon
 * gave one), so a read is made again when a new one arrives, however many the window keeps. `''` before any. */
export function bannerCursor(events: { type: string; seq?: number; timestamp: string; task_id?: string; mission_id?: string }[] | undefined): string {
  const list = events ?? [];
  for (let i = list.length - 1; i >= 0; i--) {
    const e = list[i]!;
    if (touchesBanner(e.type)) return JSON.stringify([e.seq ?? null, e.mission_id ?? '', e.type, e.timestamp, e.task_id ?? '']);
  }
  return '';
}
