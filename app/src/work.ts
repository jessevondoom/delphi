// The Work view and the needs-you total (spec 138a §2.4, slice L1): what the daemon's `observe.state` and `approval.list` say,
// made into rows. Pure: state in, rows out. Every string here came from the daemon or an agent, never from the operator: it is
// shown as text and never sent anywhere. What a Stop sends is built from a task id the daemon made and nothing else. The composer's
// part (slices D2, D4) is the one exception: a turn's prompt is what the operator typed, sent as typed; the daemon routes it.
import { cardKey, fetchRequestsOf, grantCommand, missionOf, placedOf, sourceCardsOf, type CardAt } from './card.ts';
import type { DaemonList } from './daemons.ts';
import type { Conn, OState, Placed, Tokens } from './types.ts';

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

/** A waiting card as the Work view needs it from `approval.list`: its id and the task it holds up, with the mission that task is of (ids
 * repeat across missions); and, for the Decisions list (spec 151 §9.2 item 2), its tier, timeout, role, summary, when it was raised and its
 * project (spec 138b §21.2 item 5) when the reply carries them. */
export type CardRef = { approval_id: string; task_id: string; tier?: string; timeout_secs?: number; role?: string; summary?: string; mission_id?: string; since_ms?: number } & Placed;

const TASK_ID = /^t_\d{1,22}$/;

/** The cards out of an `approval.list` reply; anything not of the daemon's shape is left out. */
export function cardsOf(list: unknown): CardRef[] {
  if (!Array.isArray(list)) return [];
  return list.flatMap((c) => {
    const o = (c ?? {}) as Record<string, unknown>;
    if (typeof o.approval_id !== 'string' || typeof o.task_id !== 'string') return [];
    const extra = {
      ...(typeof o.tier === 'string' ? { tier: o.tier } : {}), ...(typeof o.role === 'string' ? { role: o.role } : {}), ...(typeof o.summary === 'string' ? { summary: o.summary } : {}),
      ...(typeof o.timeout_secs === 'number' && Number.isFinite(o.timeout_secs) && o.timeout_secs > 0 ? { timeout_secs: o.timeout_secs } : {}),
      ...(typeof o.mission_id === 'string' ? { mission_id: o.mission_id } : {}), ...(typeof o.since_ms === 'number' && o.since_ms > 0 ? { since_ms: o.since_ms } : {}), ...placedOf(o),
    };
    return [{ approval_id: o.approval_id, task_id: o.task_id, ...extra }];
  });
}

/** An open `source` card as the Work view lists it (spec 138b K1): its id and mission and its ASCII host, from `sources.cards` as the card view
 * checks it (`card.ts`, `sourceCardsOf`), so a card the view would refuse is not listed. */
export type SourceRef = CardAt & { host: string } & Placed;
export const sourceRefsOf = (reply: unknown): SourceRef[] => sourceCardsOf(reply).map((c) => ({ id: c.id, mission: c.mission_id, host: c.host, ...placedOf(c) }));

/** An open `fetch_request` card as the Work view lists it (spec 138b K2): its id and mission and how many items it holds, counted by this app;
 * no item's text. From `sources.cards` as the card view checks it (`card.ts`, `fetchRequestsOf`). `items: null`: a card the daemon
 * lists that this app cannot draw whole; it is listed, not hidden, and declined in the console (red-team read of #1076, P2). */
export type FetchRef = CardAt & { items: number | null } & Placed;
const RAISED = /^raised:[A-Za-z0-9_-]{1,64}$/;
export function fetchRefsOf(reply: unknown): FetchRef[] {
  const drawable = new Map(fetchRequestsOf(reply).map((c) => [cardKey({ id: c.id, mission: c.mission_id }), c.items.length]));
  const list = (reply as { fetch_requests?: unknown } | null)?.fetch_requests;
  if (!Array.isArray(list)) return [];
  const seen = new Set<string>();
  return list.flatMap((x): FetchRef[] => {
    const id = (x as { id?: unknown } | null)?.id;
    if (typeof id !== 'string' || !RAISED.test(id)) return [];
    const at = { id, ...missionOf(x) };
    if (seen.has(cardKey(at))) return [];
    seen.add(cardKey(at));
    return [{ ...at, items: drawable.get(cardKey(at)) ?? null, ...placedOf(x) }];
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
  // Cards are the workspace's: one of another mission's `t_0001` is not this one's (spec 138b §21.2 item 5).
  for (const c of cards) if (!c.mission_id || !state.mission_id || c.mission_id === state.mission_id) cardOf.set(c.task_id, c.approval_id);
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

/** How many tasks of the mission shown run. */
export const liveCount = (rows: WorkRow[]): number => rows.filter((r) => LIVE.includes(r.state)).length;

/**
 * What Stop all stops from the mission shown, as the daemon says it (`observe.state`'s `stop_all`; spec 138b §21.2 item 5, §22.1 item 4):
 * in a project, that project's tasks in every conversation, and no others; in a workspace with no project, every task. `null`: it is not
 * offered, because the conversation has no project and the workspace has some, so one task at a time is stopped. A daemon from before
 * the field takes `all` alone, as it always did: it stops everything Delphi runs (`every`), and says no number, so none is given.
 * `running` is the shown mission's own count, for a daemon that gives none. `unplaced`: running tasks of conversations whose project
 * cannot be read, which a project's Stop all leaves.
 */
export type StopAll = { arg: { all: true; project_id?: string }; tasks: number; every?: true; unplaced?: number };
export function stopAllOf(state: OState | null, running: number): StopAll | null {
  const s = state?.stop_all;
  if (s === undefined) return { arg: { all: true }, tasks: running, every: true };
  // A project that is not an id stops nothing here, and never every project's tasks in its place.
  if (s === null || typeof s !== 'object' || !(s.project_id === null || PROJECT_ID.test(String(s.project_id)))) return null;
  return { arg: s.project_id === null ? { all: true } : { all: true, project_id: s.project_id }, tasks: Number.isSafeInteger(s.tasks) && s.tasks >= 0 ? s.tasks : running, ...(count(s.unplaced) ? { unplaced: count(s.unplaced) } : {}) };
}
const PROJECT_ID = /^[0-9a-f]{32}$/;

/**
 * Stop all's one confirmation (OD-7): asked only when a task is running, with one button that names how many, and that they are the
 * project's when they are. `null`: there is nothing to stop, and Stop all is not offered.
 */
export function stopAllConfirm(all: StopAll | null): string | null {
  if (!all || all.tasks <= 0) return null;
  if (all.every) return `Stop ${stopAllWhat(all)}`;
  const where = all.arg.project_id ? ' in this project' : '';
  return all.tasks === 1 ? `Stop the 1 running task${where}` : `Stop all ${all.tasks} running tasks${where}`;
}
/** What a Stop all stops, after "Stopping" and "Stopped". */
export const stopAllWhat = (all: StopAll): string => (all.every ? 'everything Delphi is running, in every conversation' : `every running task${all.arg.project_id ? ' in this project' : ''}`);
/** What a confirmation is for: the conversation and what would be stopped. It holds only while this stays the same. */
export const stopAllFor = (state: OState | null, all: StopAll | null): string | null => all && `${state?.mission_id ?? ''} ${all.every ? 'every' : all.arg.project_id ?? 'none'}`;
/** The tasks a project's Stop all leaves because their project cannot be read; `''` for none. */
export const unplacedWords = (all: StopAll | null): string => (!all?.unplaced ? '' : all.unplaced === 1
  ? '1 more running task is in a conversation whose project cannot be read. Stop all leaves it: stop it from that conversation.'
  : `${all.unplaced} more running tasks are in conversations whose project cannot be read. Stop all leaves them: stop them from those conversations.`);

/** Whether this window may send a Stop: attached with a key that holds `control` (spec 138a §2.1). */
export const canControl = (conn: Conn | null): boolean => !!conn?.connected && !!conn.paired && (conn.grants ?? []).includes('control');

/** What the view says instead of a Stop when the key does not hold `control`. */
export function noControlWords(conn: Conn | null): string {
  if (!conn?.connected) return 'Not attached to a daemon.';
  if (!conn.paired) return 'Read-only: run `delphi app` in a terminal to pair this window, then `delphi app grant <name> control`.';
  return `This app's key does not hold \`control\`: ${grantCommand(conn.paired, 'control')}`;
}

/** What Stop all's answer adds when tasks went on starting while it ran: how many still do. '' when none does. */
export function stillRunning(reply: unknown): string {
  const n = (reply as { still_running?: unknown } | null)?.still_running;
  return typeof n === 'number' && Number.isInteger(n) && n > 0 ? ` ${n} started meanwhile and still ${n === 1 ? 'runs' : 'run'}.` : '';
}

/** A Stop for one task: its id, as the daemon made it, and nothing else. `null` for anything that is not a task id. */
export const stopOne = (taskId: string): { task_id: string } | null => (TASK_ID.test(taskId) ? { task_id: taskId } : null);

// ---- The composer (§13.5, slice D4; first §2.5, slice D2) ----
// The app never drives (§13.2 item 1): there is no seat to claim, hold, take or give back, and nothing here names one.

/** A role id as the daemon names one. */
const ROLE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
/** The most a turn's prompt holds, in characters: the daemon's bound (`src-tauri/src/ask.rs`, `PROMPT_MAX`). */
export const PROMPT_MAX = 20_000;

/** The roles a mention may name: the daemon's interactive roles, from `session.snapshot`, and nothing else. */
export function interactiveRoles(session: unknown): string[] {
  const list = (session as { interactive_agents?: unknown } | null)?.interactive_agents;
  return Array.isArray(list) ? list.filter((r): r is string => typeof r === 'string' && r.length <= 64 && ROLE.test(r)) : [];
}

/**
 * A turn: the prompt exactly as the operator typed it (it is the operator's own text, as a console prompt is, and is never trimmed,
 * joined or re-spaced), and no target: the daemon reads a mention in it and routes the turn, the orchestrator by default (§13.3).
 * `null` for a prompt that is empty, blank or too long.
 */
export function turnArg(typed: string): { prompt: string } | null {
  if (!typed.trim() || Array.from(typed).length > PROMPT_MAX) return null;
  return { prompt: typed };
}

/** The bridge's refusal when the mission's thread moved on since this window drew it (`thread_seq_mismatch`, §13.5 item 2). */
/** What Enter does in Chat's composer (spec 151 §13, 151-A5): `send`, `newline` (let the box insert it), `none` (swallow the key) or `pass` (not ours). */
export type EnterKey = { key: string; shiftKey?: boolean; altKey?: boolean; ctrlKey?: boolean; metaKey?: boolean; isComposing?: boolean; keyCode?: number; defaultPrevented?: boolean };
export function enterAction(e: EnterKey, ready: boolean): 'send' | 'newline' | 'none' | 'pass' {
  if (e.key !== 'Enter') return 'pass';
  // An input method's Enter confirms its composition (151-A5 rule 4); the @ list's Enter picks (rule 3).
  if (e.isComposing || e.keyCode === 229 || e.defaultPrevented) return 'pass';
  if (e.shiftKey || e.altKey) return 'newline';
  if (e.ctrlKey || e.metaKey) return 'pass';
  return ready ? 'send' : 'none';
}
export const ENTER_HINT = 'Enter to send · Shift+Enter for a new line';

export const MOVED_ON = /the thread moved on since this window drew it/;
/** What the composer says then: the thread is redrawn and the text stays, unsent. */
export const MOVED_ON_WORDS = 'The thread moved on since this was drawn. It has been redrawn and your text is kept, unsent: read it, then send again.';

/**
 * The composer's send, one at a time: a press while a turn is in flight does nothing. It runs only from the operator's press and sends
 * only what `turnArg` makes of the typed text.
 */
export function composer(submit: () => (arg: { prompt: string }) => Promise<unknown>) {
  let busy = false;
  return {
    get busy() { return busy; },
    send: async (typed: string): Promise<unknown> => {
      const arg = turnArg(typed);
      if (!arg || busy) return null;
      busy = true;
      try { return await submit()(arg); } finally { busy = false; }
    },
  };
}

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
    // One that does not say what waits in all its projects is not checked, never 0 (spec 138b §21.2 item 5).
    if (typeof d.summary?.approvals === 'number') cards += count(d.summary.approvals);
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
