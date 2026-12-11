// The Work view and the needs-you total (spec 138a §2.4, slice L1): what the daemon's `observe.state` and `approval.list` say,
// made into rows. Pure: state in, rows out. Every string here came from the daemon or an agent, never from the operator: it is
// shown as text and never sent anywhere. What a Stop sends is built from a task id the daemon made and nothing else. The composer's
// part (slice D2) is the one exception: a turn's prompt is what the operator typed, sent as typed, to a role the daemon listed.
import { fetchRequestsOf, grantCommand, sourceCardsOf } from './card.ts';
import type { DaemonList } from './daemons.ts';
import type { Conn, Envelope, OState, Tokens } from './types.ts';
import { clock } from './view.ts';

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

/** A waiting card as the Work view needs it from `approval.list`: its id and the task it holds up; and, for the Decisions list (spec 151
 * §9.2 item 2), its tier, timeout, role and summary when the reply carries them. */
export type CardRef = { approval_id: string; task_id: string; tier?: string; timeout_secs?: number; role?: string; summary?: string };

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
    };
    return [{ approval_id: o.approval_id, task_id: o.task_id, ...extra }];
  });
}

/** An open `source` card as the Work view lists it (spec 138b K1): its id and its ASCII host, from `sources.cards` as the card view
 * checks it (`card.ts`, `sourceCardsOf`), so a card the view would refuse is not listed. */
export type SourceRef = { id: string; host: string };
export const sourceRefsOf = (reply: unknown): SourceRef[] => sourceCardsOf(reply).map((c) => ({ id: c.id, host: c.host }));

/** An open `fetch_request` card as the Work view lists it (spec 138b K2): its id and how many items it holds, counted by this app;
 * no item's text. From `sources.cards` as the card view checks it (`card.ts`, `fetchRequestsOf`). `items: null`: a card the daemon
 * lists that this app cannot draw whole; it is listed, not hidden, and declined in the console (red-team read of #1076, P2). */
export type FetchRef = { id: string; items: number | null };
const RAISED = /^raised:[A-Za-z0-9_-]{1,64}$/;
export function fetchRefsOf(reply: unknown): FetchRef[] {
  const drawable = new Map(fetchRequestsOf(reply).map((c) => [c.id, c.items.length]));
  const list = (reply as { fetch_requests?: unknown } | null)?.fetch_requests;
  if (!Array.isArray(list)) return [];
  const seen = new Set<string>();
  return list.flatMap((x): FetchRef[] => {
    const id = (x as { id?: unknown } | null)?.id;
    if (typeof id !== 'string' || !RAISED.test(id) || seen.has(id)) return [];
    seen.add(id);
    return [{ id, items: drawable.get(id) ?? null }];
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
  return `This app's key does not hold \`control\`: ${grantCommand(conn.paired, 'control')}`;
}

/** A Stop for one task: its id, as the daemon made it, and nothing else. `null` for anything that is not a task id. */
export const stopOne = (taskId: string): { task_id: string } | null => (TASK_ID.test(taskId) ? { task_id: taskId } : null);

// ---- The composer and the driver seat (§2.5, slice D2) ----

/** Where the composer stands: no `control` (or no daemon), reading (never claimed since it attached), or the seat's own state. */
export type ComposerMode = 'none' | 'reader' | 'driving' | 'held' | 'lost';

export function composerMode(conn: Conn | null): ComposerMode {
  if (!canControl(conn)) return 'none';
  const s = conn?.seat?.state;
  return s === 'driving' || s === 'held' || s === 'lost' ? s : 'reader';
}

/**
 * Who holds the seat, in words, from the name the daemon gave (a console's terminal, or `app:<key name>`). P3-4 of D1's read: the
 * daemon tells two copies of the app apart by their instance only, and names both `app:<key name>`; a holder named with this
 * window's own key is another copy of this app.
 */
export function holderWords(holder: string, paired: string | null | undefined): string {
  if (!holder) return 'another client';
  if (holder.startsWith('app:')) {
    const key = holder.slice(4);
    return paired && key === paired ? 'another copy of this app' : `the desktop app (${key})`;
  }
  return `the console on ${holder}`;
}

/** `since 09:14` from the daemon's RFC 3339 time; empty when it gave none or none that reads. */
export function sinceWords(since: string, timeZone?: string): string {
  const ms = Date.parse(since);
  return since && Number.isFinite(ms) ? `since ${clock(ms, timeZone)}` : '';
}

/** The newest `driver.taken` event that took the seat from this app's key: who took it (`by_tty`). Empty when none says. */
export function takenBy(events: Envelope[], paired: string | null | undefined): string {
  if (!paired) return '';
  for (let i = events.length - 1; i >= 0; i--) {
    const e = events[i]!;
    if (e.type === 'driver.taken' && e.payload?.from_tty === `app:${paired}`) return typeof e.payload.by_tty === 'string' ? e.payload.by_tty : '';
  }
  return '';
}

const cap = (s: string): string => (s ? s[0]!.toUpperCase() + s.slice(1) : s);

/** The composer's one line about the seat (§2.5 App items 1-3). */
export function seatLine(conn: Conn | null, taker = '', timeZone?: string): string {
  const seat = conn?.seat;
  switch (composerMode(conn)) {
    case 'none': return noControlWords(conn);
    case 'driving': return 'This app is driving this workspace. A console attaches with `--take`, or once you release the seat.';
    case 'held': {
      const since = sinceWords(seat?.since ?? '', timeZone);
      return `${cap(holderWords(seat?.holder ?? '', conn?.paired))} is driving this workspace${since ? ` (${since})` : ''}. Take over to send from here.`;
    }
    case 'lost': return `${cap(holderWords(seat?.holder || taker, conn?.paired))} took the driver seat. Take over to drive from here again.`;
    default: return 'Sending a turn claims the driver seat for this app; Drive here claims it now. Nothing is claimed until you do.';
  }
}

/** A role id as the daemon names one. */
const ROLE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
/** The most a turn's prompt holds, in characters: the daemon's bound (`src-tauri/src/ask.rs`, `PROMPT_MAX`). */
export const PROMPT_MAX = 20_000;

/** The roles a turn may go to: the daemon's interactive roles, from `session.snapshot`, and nothing else. */
export function interactiveRoles(session: unknown): string[] {
  const list = (session as { interactive_agents?: unknown } | null)?.interactive_agents;
  return Array.isArray(list) ? list.filter((r): r is string => typeof r === 'string' && r.length <= 64 && ROLE.test(r)) : [];
}

/**
 * A turn: the role and the prompt exactly as the operator typed it (it is the operator's own text, as a console prompt is, and is
 * never trimmed, joined or re-spaced). `null` for a role of another shape, or a prompt that is empty, blank or too long.
 */
export function turnArg(role: string, typed: string): { target: string; prompt: string } | null {
  if (!ROLE.test(role) || role.length > 64) return null;
  if (!typed.trim() || Array.from(typed).length > PROMPT_MAX) return null;
  return { target: role, prompt: typed };
}

/** What the composer's buttons do, given to it by the view: claim the seat (`take` only for "Take over"), send a turn, give the seat back. */
export type SeatActs = { claim(take: boolean): Promise<unknown>; submit(arg: { target: string; prompt: string }): Promise<unknown>; release(): Promise<unknown> };

/**
 * The composer's acts, one at a time (OD-6). Each runs only from a button the operator pressed, and only in the mode that offers it.
 * Nothing here claims on its own: sending a turn without the seat claims it first (the operator sending is the act); a refusal of
 * the turn (`driver_seat_required`, `driver_seat_lost`, `held`) is shown and never answered with a claim; "Take over" claims with
 * `take` once per press, and a press while any act is in flight does nothing.
 */
export function composer(acts: () => SeatActs) {
  let busy = false;
  const one = async <T,>(f: () => Promise<T>): Promise<T | null> => {
    if (busy) return null;
    busy = true;
    try { return await f(); } finally { busy = false; }
  };
  return {
    get busy() { return busy; },
    /** Send a turn. In `reader` the seat is claimed first, without `take`; in `held`, `lost` or `none` nothing is sent. */
    send: (mode: ComposerMode, role: string, typed: string) => {
      const arg = turnArg(role, typed);
      if (!arg || (mode !== 'reader' && mode !== 'driving')) return Promise.resolve(null);
      return one(async () => {
        if (mode === 'reader') await acts().claim(false);
        return acts().submit(arg);
      });
    },
    /** "Drive here": claim the seat without `take`, from `reader` only. */
    driveHere: (mode: ComposerMode) => (mode === 'reader' ? one(() => acts().claim(false)) : Promise.resolve(null)),
    /** "Take over": the one claim with `take`, from `held` or `lost` only. */
    takeOver: (mode: ComposerMode) => (mode === 'held' || mode === 'lost' ? one(() => acts().claim(true)) : Promise.resolve(null)),
    /** Give the seat back, from `driving` only. */
    release: (mode: ComposerMode) => (mode === 'driving' ? one(() => acts().release()) : Promise.resolve(null)),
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
