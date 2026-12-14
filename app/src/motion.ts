// The app's motion helpers (spec 138a §13.4 item 2, AC-9, AC-20; slice D4): every presentation timer the chat uses takes its answer from
// `stillMotion` (the bridge's `DELPHI_REDUCE_MOTION=1` or `NO_COLOR`, the workspace's `/reduce-motion`, the system's setting), here and
// nowhere else. These are presentation timers only (§13.4 item 5): none of them schedules work, a model call or a task.
export { REDUCE_QUERY, stillMotion, watchMotion } from './card.ts';

/** The shortest and longest wait between `turn.routed` and the working bubble (§13.4 item 2). */
export const ENGAGE_MIN_MS = 300;
export const ENGAGE_MAX_MS = 1800;
/** How often the progress line is built again from the task's step events (§13.4 item 3), and its first completion. */
export const PROGRESS_EVERY_MS = 30_000;
/** Past this the progress line adds "see Work view" (§13.4 item 3). */
export const SEE_WORK_AFTER_MS = 5 * 60_000;

/**
 * The wait before the working bubble opens: a random 300 to 1,800 ms, and none at all under reduce motion. `random` is `Math.random`
 * unless a test gives its own; anything it returns outside [0, 1) is held to the range.
 */
export function engageDelay(still: boolean, random: () => number = Math.random): number {
  if (still) return 0;
  const r = random();
  const x = Number.isFinite(r) ? Math.min(Math.max(r, 0), 0.999999) : 0;
  return ENGAGE_MIN_MS + Math.floor(x * (ENGAGE_MAX_MS - ENGAGE_MIN_MS + 1));
}

/** The working bubble's accessible label: working, not typing (§13.4 item 2). */
export const workingLabel = (name: string): string => `${name} is working`;

/** The dots as text: the same three characters whether they pulse or not, so a still bubble reads "•••". */
export const DOTS = '•••';

/**
 * When the chat must be drawn again, after `now`, for the working bubbles it holds: the next end of a pending delay or the next 30-second
 * mark of a task still at work. `null` when nothing will change on its own. A timer is set for that moment only, never a running clock.
 */
export function nextRedraw(now: number, pending: readonly { routedAt: number; delay: number }[]): number | null {
  let next: number | null = null;
  for (const p of pending) {
    const opens = p.routedAt + p.delay;
    const at = now < opens ? opens : p.routedAt + PROGRESS_EVERY_MS * (Math.floor((now - p.routedAt) / PROGRESS_EVERY_MS) + 1);
    if (next === null || at < next) next = at;
  }
  return next;
}
