// Showing that a turn was taken (spec 138a §13.4, slice D4): "Delivered" under the operator's bubble once `turn.accepted` arrives, then,
// after the routed target is known and a short presentation delay (`motion.ts`), a working bubble under the target's badge; at 30 seconds
// that bubble is completed with one line built here, in code, from the task's own step events, and a second working bubble waits for the
// answer. Pure: events, state and a clock in, bubbles out. The line is never a model's words and never agent-written prose: it holds
// counts and file names that pass a strict shape, so it is inert text however hostile the step events are (AC-5, AC-20). An approval
// card is a stream entry of its own and is never held back by anything here (§13.4 item 4).
import { PROGRESS_EVERY_MS, SEE_WORK_AFTER_MS } from './motion.ts';
import type { Envelope, OState } from './types.ts';

const TASK_ID = /^t_\d{1,22}$/;
const ROLE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
/** A file name the line may show: a plain name of letters, digits, `.`, `_` and `-`, at most 60 characters. Anything else is left out. */
const FILE = /^[A-Za-z0-9._-]{1,60}$/;
const ENDED = new Set(['done', 'failed', 'cancelled', 'escalated']);

const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const timeOf = (e: Envelope): number => Date.parse(e.timestamp) || 0;

/** The tasks whose `turn.accepted` the window has drawn: their operator bubble says "Delivered". */
export function deliveredTasks(events: readonly Envelope[]): Set<string> {
  const out = new Set<string>();
  for (const e of events) {
    const t = e.type === 'turn.accepted' ? str(e.payload?.task_id) || str(e.task_id) : '';
    if (TASK_ID.test(t)) out.add(t);
  }
  return out;
}

/** A turn routed to a role: its task, the role, and when the daemon routed it. */
export type Routed = { task: string; role: string; routedAt: number };

/** Each routed turn, once, as its last `turn.routed` says. A role or a task id of another shape is left out. */
export function routedTurns(events: readonly Envelope[]): Routed[] {
  const by = new Map<string, Routed>();
  for (const e of events) {
    if (e.type !== 'turn.routed') continue;
    const task = str(e.payload?.task_id) || str(e.task_id);
    const role = str(e.payload?.role);
    const at = timeOf(e);
    if (TASK_ID.test(task) && ROLE.test(role) && role.length <= 64 && at > 0) by.set(task, { task, role, routedAt: at });
  }
  return [...by.values()];
}

/** When the task's answer came: its first reply or failure, else when the state says it ended; `null` while it is still at work. */
export function answeredAt(events: readonly Envelope[], state: OState | null, task: string): number | null {
  for (const e of events) {
    if (e.task_id !== task) continue;
    if ((e.type === 'task.output' && str(e.payload?.text)) || e.type === 'task.failed') return timeOf(e) || 0;
  }
  const t = state?.tasks?.[task];
  if (t && (ENDED.has(t.status) || t.ended_ms)) return t.ended_ms || 0;
  return null;
}

/** The file a tool call names, as a plain file name, or `''`. Only `path` and `file_path` are read; nothing else of the arguments. */
function fileOf(args: unknown): string {
  let o: unknown = args;
  if (typeof args === 'string') { try { o = JSON.parse(args); } catch { return ''; } }
  const rec = (o ?? {}) as Record<string, unknown>;
  const p = str(rec.file_path) || str(rec.path);
  const name = p.split('/').filter(Boolean).pop() ?? '';
  return FILE.test(name) ? name : '';
}

const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

/**
 * The progress line (§13.4 item 3), from the task's step events up to `until`: the last two files its tool calls named, how many tool
 * calls and recorded changes there were, and "see Work view" once `elapsed` passes five minutes. Built only from step events.
 */
export function progressLine(events: readonly Envelope[], task: string, until: number, elapsed: number): string {
  let calls = 0;
  let changes = 0;
  const files: string[] = [];
  for (const e of events) {
    if (e.task_id !== task || timeOf(e) > until) continue;
    if (e.type === 'agent.block.complete') {
      const b = (e.payload?.block ?? {}) as Record<string, unknown>;
      if (b.type !== 'tool_call') continue;
      calls += 1;
      const f = fileOf(b.arguments);
      if (f) { const i = files.indexOf(f); if (i >= 0) files.splice(i, 1); files.push(f); }
    } else if (e.type === 'change.recorded') changes += 1;
  }
  const last = files.slice(-2);
  const parts = [
    last.length === 0 ? (calls === 0 ? 'Working; no tool calls yet' : `Working; ${plural(calls, 'tool call', 'tool calls')} so far`) : `Working on ${last.join(' and ')}; ${plural(calls, 'tool call', 'tool calls')} so far`,
  ];
  if (changes > 0) parts.push(plural(changes, 'change recorded', 'changes recorded'));
  if (elapsed >= SEE_WORK_AFTER_MS) parts.push('see Work view');
  return parts.join('; ');
}

/** A bubble the chat draws for a routed turn: the completed progress line, or the working dots. */
export type EngageItem = { key: string; task: string; role: string; kind: 'progress' | 'dots'; at_ms: number; text: string };

/**
 * The bubbles for every routed turn at `now`. `delayOf` gives each task's presentation delay (`engageDelay`, chosen once per task by the
 * caller; 0 under reduce motion). Before the delay ends nothing is drawn; then the dots; from 30 seconds on, the progress line (built
 * again at each 30-second mark) and the dots under it. The answer takes the dots away; a progress line already shown stays, as of its
 * last mark before the answer.
 */
export function engagement(events: readonly Envelope[], state: OState | null, now: number, delayOf: (task: string) => number): EngageItem[] {
  const out: EngageItem[] = [];
  for (const r of routedTurns(events)) {
    const answer = answeredAt(events, state, r.task);
    // Answered at a time nobody said: nothing is drawn for it, rather than a line built against the wrong clock.
    if (answer === 0) continue;
    const end = answer === null ? now : Math.min(now, answer);
    const elapsed = end - r.routedAt;
    if (elapsed >= PROGRESS_EVERY_MS) {
      const marks = Math.floor(elapsed / PROGRESS_EVERY_MS);
      const at = r.routedAt + marks * PROGRESS_EVERY_MS;
      out.push({ key: `progress-${r.task}`, task: r.task, role: r.role, kind: 'progress', at_ms: r.routedAt + PROGRESS_EVERY_MS, text: progressLine(events, r.task, at, at - r.routedAt) });
    }
    if (answer !== null) continue;
    if (elapsed < delayOf(r.task)) continue;
    out.push({ key: `dots-${r.task}`, task: r.task, role: r.role, kind: 'dots', at_ms: elapsed >= PROGRESS_EVERY_MS ? r.routedAt + PROGRESS_EVERY_MS + 1 : r.routedAt + delayOf(r.task), text: '' });
  }
  return out;
}

/** The turns still waiting on an answer, for `nextRedraw`: each with its delay. */
export function pendingTurns(events: readonly Envelope[], state: OState | null, delayOf: (task: string) => number): { routedAt: number; delay: number }[] {
  return routedTurns(events).filter((r) => answeredAt(events, state, r.task) === null).map((r) => ({ routedAt: r.routedAt, delay: delayOf(r.task) }));
}
