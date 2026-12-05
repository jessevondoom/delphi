// The Work view and the needs-you total (spec 138a §2.4, slice L1): what the daemon's `observe.state` and `approval.list` say,
// made into rows. Pure: state in, rows out. Every string here came from the daemon or an agent, never from the operator: it is
// shown as text and never sent anywhere. What a Stop sends is built from a task id the daemon made and nothing else.
import type { DaemonList } from './daemons.ts';
import type { Conn, OState, Tokens } from './types.ts';

/** A task's state as the view words it (§2.4 item 1). */
export type WorkState = 'queued' | 'running' | 'waiting on a card' | 'blocked' | 'done' | 'failed' | 'cancelled';

/** The states a task is still live in: it has a Stop. Everything else the daemon reports ended, and is never shown as running. */
export const LIVE: WorkState[] = ['queued', 'running', 'waiting on a card'];

export type WorkRow = {
  id: string;
  role: string;
  state: WorkState;
  /** `4m 12s`, from when the task was created to when it ended (or to the last read); empty from a daemon that does not say. */
  elapsed: string;
  tokens: number;
  /** The card a waiting task waits on, by its id. */
  card: string | null;
  prompt: string;
};

/** A waiting card as the Work view needs it from `approval.list`: its id and the task it holds up. */
export type CardRef = { approval_id: string; task_id: string };

const TASK_ID = /^t_\d{1,22}$/;

/** The cards out of an `approval.list` reply; anything not of the daemon's shape is left out. */
export function cardsOf(list: unknown): CardRef[] {
  if (!Array.isArray(list)) return [];
  return list.flatMap((c) => {
    const o = (c ?? {}) as Record<string, unknown>;
    return typeof o.approval_id === 'string' && typeof o.task_id === 'string' ? [{ approval_id: o.approval_id, task_id: o.task_id }] : [];
  });
}

const sum = (t?: Partial<Tokens>): number => (t ? (t.input ?? 0) + (t.cache_read ?? 0) + (t.cache_write ?? 0) + (t.output ?? 0) + (t.thinking ?? 0) : 0);

/** `45s`, `4m 12s`, `2h 05m`. */
export function elapsedWords(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return '';
  const s = Math.floor(ms / 1000);
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m ${String(s % 60).padStart(2, '0')}s`;
  return `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, '0')}m`;
}

const ENDED: Record<string, WorkState> = { done: 'done', failed: 'failed', cancelled: 'cancelled', escalated: 'blocked' };

/**
 * Every task of the mission, live ones first, then the newest. A task the daemon reports ended (`status`, or an end time) is
 * done, failed, cancelled or blocked (escalated to the operator), never running, whatever any event said before. A live task with
 * a card waiting (from `approval.list`, else from the state's own `approvals`) is waiting on it; one none of whose agents has
 * started is queued.
 */
export function workRows(state: OState | null, cards: CardRef[], now: number): WorkRow[] {
  if (!state) return [];
  const cardOf = new Map<string, string>();
  for (const [id, w] of Object.entries(state.approvals ?? {})) if (w.task_id) cardOf.set(w.task_id, id);
  for (const c of cards) cardOf.set(c.task_id, c.approval_id);
  const nodes = Object.values(state.nodes ?? {});
  const rows = Object.values(state.tasks ?? {}).map((t): WorkRow & { at: number } => {
    const ended = ENDED[t.status] ?? (t.ended_ms ? 'done' : null);
    const mine = nodes.filter((n) => n.task_id === t.id);
    const card = ended ? null : cardOf.get(t.id) ?? null;
    const state: WorkState = ended ?? (card ? 'waiting on a card' : mine.length > 0 && mine.every((n) => n.state === 'pending') ? 'queued' : 'running');
    const started = t.started_ms ?? 0;
    const end = ended ? t.ended_ms ?? null : null;
    return { id: t.id, role: t.flow || 'task', state, elapsed: started ? elapsedWords((end ?? now) - started) : '', tokens: sum(t.tokens), card, prompt: t.prompt ?? '', at: started };
  });
  const live = (r: WorkRow) => (LIVE.includes(r.state) ? 0 : 1);
  return rows.sort((a, b) => live(a) - live(b) || b.at - a.at || a.id.localeCompare(b.id)).map(({ at: _at, ...r }) => r);
}

/** How many tasks a Stop all would stop. */
export const liveCount = (rows: WorkRow[]): number => rows.filter((r) => LIVE.includes(r.state)).length;

/**
 * Stop all's one confirmation (OD-7): asked only when a task is running, with one button that names how many. `null`: there is
 * nothing to stop, and Stop all is not offered.
 */
export function stopAllConfirm(running: number): string | null {
  if (running <= 0) return null;
  return running === 1 ? 'Stop the 1 running task' : `Stop all ${running} running tasks`;
}

/** Whether this window may send a Stop: attached with a key that holds `control` (spec 138a §2.1). */
export const canControl = (conn: Conn | null): boolean => !!conn?.connected && !!conn.paired && (conn.grants ?? []).includes('control');

/** What the view says instead of a Stop when the key does not hold `control`. */
export function noControlWords(conn: Conn | null): string {
  if (!conn?.connected) return 'Not attached to a daemon.';
  if (!conn.paired) return 'Read-only: run `delphi app` in a terminal to pair this window, then `delphi app grant <name> control`.';
  return `This app's key does not hold \`control\`: \`delphi app grant ${conn.paired} control\` in a terminal gives it.`;
}

/** A Stop for one task: its id, as the daemon made it, and nothing else. `null` for anything that is not a task id. */
export const stopOne = (taskId: string): { task_id: string } | null => (TASK_ID.test(taskId) ? { task_id: taskId } : null);

// ---- Needs you, across workspaces (§2.4 items 3 and 4) ----

/** The total the bridge reads every 30 seconds and on focus: cards waiting in every running workspace, and those not checked. */
export type Needs = { cards: number; not_checked: number };

const count = (v: unknown): number => (typeof v === 'number' && Number.isInteger(v) && v >= 0 ? v : 0);
/** What the bridge sent, as counts; anything else counts as nothing. */
export const needsOf = (v: unknown): Needs => { const o = (v ?? {}) as Record<string, unknown>; return { cards: count(o.cards), not_checked: count(o.not_checked) }; };

/** The total from a list of daemons (the fixture's, or any list with summaries): a running daemon without one is not checked. */
export function needsFromDaemons(list: DaemonList | null): Needs {
  let cards = 0;
  let notChecked = 0;
  for (const d of list?.daemons ?? []) {
    if (d.state !== 'running') continue;
    if (d.summary) cards += count(d.summary.approvals);
    else notChecked += 1;
  }
  return { cards, not_checked: notChecked };
}

/** The title row's words: `3 waiting on you`, with `1 not checked` beside it; empty when nothing waits and everything was checked. */
export function needsLine(n: Needs | null): string {
  if (!n) return '';
  const parts: string[] = [];
  if (n.cards > 0) parts.push(`${n.cards} waiting on you`);
  if (n.not_checked > 0) parts.push(`${n.not_checked} not checked`);
  return parts.join(' · ');
}

/** The window's title for a total, as the bridge sets it (`src-tauri/src/lib.rs` `title_for`): a number only. */
export const titleFor = (n: Needs | null): string => (n && n.cards > 0 ? `Delphi (${n.cards})` : 'Delphi');
/** The Dock badge for a total, as the bridge sets it: the count, or none. */
export const badgeFor = (n: Needs | null): number | null => (n && n.cards > 0 ? n.cards : null);
