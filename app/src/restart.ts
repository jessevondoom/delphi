// After a daemon restart, and timers (spec 138b §2.2 P6; rows 8, 9). Pure: the daemon's replies in, checked rows and the acts' arguments
// out. The restart banner is read from `session.snapshot`'s `recovery` (`read`): the tasks a restart left, the timers the app set that it
// holds (no prompt), "left paused", and the daemon's hash of what it lists. Timers come from `timer.list` (`read`, each prompt stripped by
// the daemon); a timer's prompt only from `app.timer_get` (`private`). Every role, id and time is text the daemon or an agent wrote: the
// views draw it inert, never as a label, a link or a command. An act sends ids, the daemon's hash and what the operator typed, never a
// string the view drew.
import type { NonceItem } from './card.ts';
import { MISSION_ID } from './sessions.ts';

const HASH = /^[0-9a-f]{64}$/;
/** A timer's id as the daemon makes one. */
export const TIMER_ID = /^tm_[0-9]{4,9}$/;
/** A task's id as the daemon makes one. */
export const TASK_ID = /^t_[A-Za-z0-9_-]{1,62}$/;
/** A role's id as the daemon names one. */
export const ROLE = /^[a-z][a-z0-9_-]{0,63}$/;
/** The daemon's limits on a timer: the note's length, how far ahead, the shortest repeat. */
export const NOTE_MAX = 500;
export const HORIZON_SECS = 30 * 86_400;
export const EVERY_MIN = 60;

const str = (v: unknown): string => (typeof v === 'string' ? v : '');

export type BannerTask = { id: string; role: string };
export type TimerRow = { id: string; target: string; creator: string; due: string; relative: string; every: number | null; fromApp: boolean; held: boolean };
export type Banner = { mission: string; tasks: BannerTask[]; timers: TimerRow[]; paused: boolean; hash: string };

function timerRow(x: unknown): TimerRow | null {
  const o = (x ?? {}) as Record<string, unknown>;
  if (!TIMER_ID.test(str(o.id)) || !ROLE.test(str(o.target))) return null;
  const every = typeof o.every_secs === 'number' && Number.isFinite(o.every_secs) ? o.every_secs : null;
  return { id: str(o.id), target: str(o.target), creator: str(o.creator), due: str(o.due_at), relative: str(o.relative), every, fromApp: o.from_app === true, held: o.held === true };
}

/**
 * The restart banner of a `session.snapshot` reply, or `null` when there is nothing to say (no task waiting and no timer held) or the
 * reply is not of the daemon's shape. Every task and timer the daemon's hash covers is kept as sent: one not of its form makes the whole
 * banner undrawable, so Resume is never armed on a list the view did not draw whole (§2.1 rule 6).
 */
export function bannerOf(snapshot: unknown): Banner | null {
  const s = (snapshot ?? {}) as Record<string, unknown>;
  const r = (s.recovery ?? null) as Record<string, unknown> | null;
  if (!r || !MISSION_ID.test(str(s.mission_id)) || !HASH.test(str(r.recovery_blake3))) return null;
  const rawTasks = Array.isArray(r.tasks) ? r.tasks : [];
  const rawTimers = Array.isArray(r.held_timers) ? r.held_timers : [];
  if (rawTasks.length === 0 && rawTimers.length === 0) return null;
  const tasks: BannerTask[] = [];
  for (const x of rawTasks) {
    const o = (x ?? {}) as Record<string, unknown>;
    if (!TASK_ID.test(str(o.task_id)) || !ROLE.test(str(o.role))) return null;
    tasks.push({ id: str(o.task_id), role: str(o.role) });
  }
  const timers: TimerRow[] = [];
  for (const x of rawTimers) {
    const t = timerRow(x);
    if (!t) return null;
    timers.push(t);
  }
  return { mission: str(s.mission_id), tasks, timers, paused: r.paused === true, hash: str(r.recovery_blake3) };
}

/** The rows of a `timer.list` reply, pending first as the daemon orders them; a row not of its form is left out. No prompt is read. */
export function timerRows(reply: unknown): { pending: TimerRow[]; finished: number } {
  const list = (reply as { timers?: unknown } | null)?.timers;
  if (!Array.isArray(list)) return { pending: [], finished: 0 };
  let finished = 0;
  const pending: TimerRow[] = [];
  for (const x of list) {
    if ((x as { state?: unknown } | null)?.state !== 'pending') { finished += 1; continue; }
    const t = timerRow(x);
    if (t) pending.push(t);
  }
  return { pending, finished };
}

/** A timer's prompt from an `app.timer_get` reply, or `null`. Drawn inert, labelled as what was typed when it was set. */
export function promptOf(reply: unknown, id: string): string | null {
  const t = ((reply ?? {}) as { timer?: Record<string, unknown> }).timer;
  return t && t.id === id && typeof t.note === 'string' ? t.note : null;
}

/** The nonce item of Resume: the banner of its mission, with the daemon's hash. */
export const bannerItem = (b: Banner): NonceItem => ({ id: `recovery:${b.mission}`, hash: b.hash });
/** The timer form's nonce item. */
export const TIMER_FORM: NonceItem = { form: 'timer' };

export type RestartAct =
  | { act: 'recovery_resume'; mission_id: string; payload_blake3: string; task_ids: string[]; timer_ids: string[]; nonce: string }
  | { act: 'recovery_pause' }
  | { act: 'timer_set'; target: string; note: string; in_secs: number; every_secs?: number; nonce: string }
  | { act: 'timer_cancel'; id: string };

/** Resume: every task and held timer the banner drew, by id, with its hash. `null` when the banner is not of its form. */
export function resumeArg(b: Banner, nonce: string): RestartAct | null {
  if (!MISSION_ID.test(b.mission) || !HASH.test(b.hash)) return null;
  if (!b.tasks.every((t) => TASK_ID.test(t.id)) || !b.timers.every((t) => TIMER_ID.test(t.id))) return null;
  return { act: 'recovery_resume', mission_id: b.mission, payload_blake3: b.hash, task_ids: b.tasks.map((t) => t.id), timer_ids: b.timers.map((t) => t.id), nonce };
}

export const PAUSE_ARG: RestartAct = { act: 'recovery_pause' };
export const cancelArg = (id: string): RestartAct | null => (TIMER_ID.test(id) ? { act: 'timer_cancel', id } : null);

/** Minutes the form takes, as whole minutes from 1 to the daemon's horizon. */
export function minutesOf(typed: string): number | null {
  if (!/^[0-9]{1,6}$/.test(typed.trim())) return null;
  const n = Number(typed.trim());
  return n >= 1 && n * 60 <= HORIZON_SECS ? n : null;
}

/** Set: a role of the daemon's list, the note as typed (1 to 500 characters), in whole minutes, repeating or not. `null` when a field is
 * not within the daemon's limits, so the button stays off. */
export function setArg(roles: string[], role: string, note: string, minutes: string, repeat: boolean, nonce: string): RestartAct | null {
  const n = note.trim();
  const m = minutesOf(minutes);
  if (!ROLE.test(role) || !roles.includes(role) || !n || [...n].length > NOTE_MAX || m === null) return null;
  const arg: RestartAct = { act: 'timer_set', target: role, note: n, in_secs: m * 60, nonce };
  if (repeat) {
    if (m * 60 < EVERY_MIN) return null;
    arg.every_secs = m * 60;
  }
  return arg;
}

/** The daemon's fixed refusals for these acts, matched whole after the bridge's prefix, and what the views say. Anything else is shown
 * as the bridge gave it, inert. */
const REFUSALS: [RegExp, string][] = [
  [/^the daemon refused \(-?\d+\): the restart banner changed since it was drawn: read it again$/, 'What waits changed since this was drawn. Nothing was resumed: it is read again.'],
  [/^the daemon refused \(-?\d+\): that task or timer is not waiting in the restart banner$/, 'That no longer waits. Nothing was resumed.'],
  [/^the daemon refused \(-?\d+\): this daemon cannot read its driver seat, so a timer from the app could not be fenced: set it at a terminal with \/timer$/, 'This daemon cannot fence a timer from the app: set it at a terminal with /timer.'],
  [/^this app does not hold the driver seat: press Drive here in the Work view first$/, 'This needs the driver seat: press Drive here in the Work view first. Nothing was sent.'],
  [/^the daemon refused \(-?\d+\): (`[a-z._]+` needs the driver seat: claim it with `driver` in `app\.hello`|another client holds the driver seat|another client holds the driver seat now)$/, 'This needs the driver seat, which this app does not hold: press Drive here in the Work view. Nothing was started.'],
];

export function refusalOf(e: unknown): string {
  const said = e instanceof Error ? e.message : String(e);
  for (const [re, words] of REFUSALS) if (re.test(said)) return words;
  return said;
}

/** Whether an event changes what the banner or the timers show, so they are read again: a timer's, a task's, a session's. */
export const touchesTimers = (type: string): boolean => type.startsWith('timer.') || type === 'session.started' || type === 'task.created' || type === 'task.done' || type === 'task.failed';
