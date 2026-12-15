// Councils (spec 138b-A8 §19.6, slice V3): the pure parts of the front page, the start sheet, the live seats and the ruling card.
//
// - The front page's rows come from the daemon's `app.councils_list` (`read`): every Council across the missions that are not held. A
//   window that cannot read it (sample data, an older daemon, no paired key) lists the open mission's Councils from `observe.state`.
// - The sheet's estimate is the daemon's `app.council_estimate`: a range of input tokens, never a price (tokens, not money).
// - A seat's progress note is built in code from its own step events (as spec 138a §13.4 item 3 builds the chat's): never the seat's
//   words, which stay sealed while the round is blind.
// - "If you choose <option>" comes from the ruling's recorded next steps; "Chosen in <where> at <time>" from the record's first choice.
// Every string here that came from the daemon or an agent is drawn as text by the screen; nothing here becomes a control.
import type { Council, Envelope, OState } from './types.ts';
import { clock, isDecided } from './view.ts';

/** A Council's state on the front page (§19.6 item 1), in the daemon's words: `running`, `awaiting` your choice, `ruled`, `stopped`. */
export type CouncilState = 'running' | 'awaiting' | 'ruled' | 'stopped';
export type Chosen = { by: 'console' | 'app' | 'host'; option: string; at_ms: number };
/** One row of the front page. `current`: the Council is in the mission this window shows, so it can be opened and chosen here. */
export type CouncilRow = {
  mission_id: string; current: boolean; task_id: string; proposition: string; state: CouncilState; phase: string; seats: string[];
  started_ms: number; ruling: string | null; minority: number; options: number; chosen: Chosen | null;
};

const STATES: readonly CouncilState[] = ['running', 'awaiting', 'ruled', 'stopped'];
const str = (v: unknown, most: number): string | null => (typeof v === 'string' && v.length <= most ? v : null);
const nat = (v: unknown): number | null => (typeof v === 'number' && Number.isInteger(v) && v >= 0 ? v : null);

/** A `chosen` as the daemon sends it, or `null`. */
export function chosenOf(v: unknown): Chosen | null {
  const c = (v ?? null) as Record<string, unknown> | null;
  if (!c || typeof c !== 'object') return null;
  const by = c.by === 'console' || c.by === 'app' || c.by === 'host' ? c.by : null;
  const option = str(c.option, 200);
  const at = nat(c.at_ms);
  return by && option !== null && at !== null ? { by, option, at_ms: at } : null;
}

/** `app.councils_list`'s reply as rows, each checked for its shape; a row of another shape is left out. `null` when the reply is not a list. */
export function councilsOf(raw: unknown): CouncilRow[] | null {
  const list = (raw as { councils?: unknown } | null)?.councils;
  if (!Array.isArray(list)) return null;
  const out: CouncilRow[] = [];
  for (const r of list.slice(0, 200) as Record<string, unknown>[]) {
    const mission = str(r?.mission_id, 64);
    const task = str(r?.task_id, 24);
    const q = str(r?.proposition, 4000);
    const state = STATES.includes(r?.state as CouncilState) ? (r.state as CouncilState) : null;
    const seats = Array.isArray(r?.seats) ? (r.seats as unknown[]).map((s) => str(s, 40)).filter((s): s is string => !!s).slice(0, 5) : [];
    if (!mission || !task || q === null || !state) continue;
    out.push({
      mission_id: mission, current: r.current === true, task_id: task, proposition: q, state, phase: str(r.phase, 20) ?? '', seats,
      started_ms: nat(r.started_ms) ?? 0, ruling: str(r.ruling, 600), minority: nat(r.minority) ?? 0, options: nat(r.options) ?? 0, chosen: chosenOf(r.chosen),
    });
  }
  return out;
}

/** The open mission's Councils as rows, newest first: what the front page lists when the daemon's list cannot be read. */
export function rowsFromState(state: OState | null): CouncilRow[] {
  if (!state) return [];
  return state.councils.map((c): CouncilRow => {
    const chosen = c.chosen ?? null;
    const st: CouncilState = !isDecided(c) ? 'running' : c.phase === 'escalated' && !chosen ? 'awaiting' : 'ruled';
    return {
      mission_id: state.mission_id ?? '', current: true, task_id: c.task_id, proposition: c.proposition, state: st, phase: c.phase, seats: c.seats.map((s) => s.role),
      started_ms: c.started_ms ?? 0, ruling: rulingLine(c), minority: c.unresolved.length, options: c.options.length, chosen,
    };
  }).reverse();
}

/** The ruling in one line (§19.6 item 1): the arbiter's decision, else the first line of its text, else why it escalated. */
export function rulingLine(c: Pick<Council, 'decision' | 'synthesis' | 'escalation'>): string | null {
  const first = (c.synthesis ?? '').split('\n').map((l) => l.trim()).find((l) => l.length > 0) ?? '';
  return c.decision || first || c.escalation || null;
}

/** The front page's tag for a state, in plain words. */
export const STATE_WORDS: Readonly<Record<CouncilState, string>> = { running: 'running', awaiting: 'awaiting your choice', ruled: 'ruled', stopped: 'stopped' };

/** Where a choice was made, in plain words. */
export function chosenWhere(by: Chosen['by']): string {
  return by === 'app' ? 'the app' : by === 'host' ? 'a host session' : 'the console';
}

/** "Chosen in <where> at <time>" (§19.6 item 4), naming the option when the ruling offered options. */
export function chosenLine(c: Chosen, timeZone?: string): string {
  const at = c.at_ms ? ` at ${clock(c.at_ms, timeZone)}` : '';
  return c.option ? `Chosen in ${chosenWhere(c.by)}${at}: ${c.option}` : `Next steps started in ${chosenWhere(c.by)}${at}`;
}

/** "If you choose <option>: …" for each option (§19.6 item 4), from the ruling's recorded next steps: each option's steps, in order. */
export function ifYouChoose(c: Pick<Council, 'options' | 'next'>): { label: string; then: string }[] {
  const next = c.next ?? [];
  return c.options.map(([label]) => {
    const steps = next.filter(([o]) => o === label).map(([, role, objective]) => `${role}: ${objective}`);
    return { label, then: steps.length ? steps.join('; ') : 'the ruling recorded no next steps for this option' };
  });
}

/** The verdict's own next steps when it did not escalate (no options). */
export function nextSteps(c: Pick<Council, 'next'>): string[] {
  return (c.next ?? []).filter(([o]) => !o).map(([, role, objective]) => `${role}: ${objective}`);
}

/** How many seats have answered each round, and which round is on. */
export function roundsOf(c: Council): { r1: number; r2: number; of: number; on: 1 | 2 | 0 } {
  const of = c.seats.length;
  const r1 = c.stances.filter((s) => s.answered).length;
  const r2 = c.critiques.length;
  return { r1, r2, of, on: c.phase === 'round 1' ? 1 : c.phase === 'round 2' ? 2 : 0 };
}

/** Whether a seat has handed in the round now on. */
export function seatDone(c: Council, role: string): boolean {
  if (c.phase === 'round 1') return c.stances.some((s) => s.role === role && s.answered);
  if (c.phase === 'round 2') return c.critiques.some((s) => s.role === role);
  return true;
}

const FILE = /^[\w.-]{1,80}\.[a-z0-9]{1,8}$/i;
const fileOf = (args: unknown): string => {
  const a = (args ?? {}) as Record<string, unknown>;
  const p = typeof a.file_path === 'string' ? a.file_path : typeof a.path === 'string' ? a.path : '';
  const name = p.split('/').filter(Boolean).pop() ?? '';
  return FILE.test(name) ? name : '';
};
const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

/**
 * A seat's one-line progress note (§19.6 item 3), from its own step events in this Council: the last two files its tool calls named and
 * how many calls it made, or that it handed its round in. Built only from step events (spec 138a §13.4 item 3), never the seat's words.
 */
export function seatProgress(events: readonly Envelope[], c: Council, role: string): string {
  if (seatDone(c, role)) return c.phase === 'round 1' ? 'Round 1 stance in; sealed until every seat has answered' : c.phase === 'round 2' ? 'Round 2 critique in' : 'Done';
  let calls = 0;
  const files: string[] = [];
  for (const e of events) {
    if (e.task_id !== c.task_id || e.type !== 'agent.block.complete') continue;
    if ((e.agent ?? (e.payload?.role as string | undefined)) !== role) continue;
    const b = (e.payload?.block ?? {}) as Record<string, unknown>;
    if (b.type !== 'tool_call') continue;
    calls += 1;
    const f = fileOf(b.arguments);
    if (f) { const i = files.indexOf(f); if (i >= 0) files.splice(i, 1); files.push(f); }
  }
  const last = files.slice(-2);
  const round = c.phase === 'round 2' ? 'Round 2' : 'Round 1';
  if (last.length) return `${round}: reading ${last.join(' and ')}; ${plural(calls, 'tool call', 'tool calls')} so far`;
  return calls ? `${round}: ${plural(calls, 'tool call', 'tool calls')} so far` : `${round}: working; no tool calls yet`;
}

// ---- The start sheet (§19.6 item 2) ----

/** The seats a new Council starts with, as the console's default. */
export const DEFAULT_SEATS: readonly string[] = ['architect', 'red-team', 'strategist'];
export const SEATS_MIN = 3;
export const SEATS_MAX = 5;
/** A role id as a seat names it (the daemon's `seat_role_form`). */
export const seatForm = (r: string): boolean => /^[a-z][a-z0-9-]{0,39}$/.test(r);

/** The depth in plain words, and the console's tier each sends: Usual is the roles' own. */
export const DEPTHS = [
  { key: 'quicker', label: 'Quicker', tier: 'fast' },
  { key: 'usual', label: 'Usual', tier: '' },
  { key: 'deeper', label: 'Deeper', tier: 'frontier' },
] as const;
export type Depth = (typeof DEPTHS)[number]['key'];
export const tierOf = (d: Depth): '' | 'fast' | 'frontier' => DEPTHS.find((x) => x.key === d)!.tier;

/** Whether `seats` are the console's default set, in any order: then the start sends none, so an older daemon takes it. */
export function isDefaultSeats(seats: readonly string[]): boolean {
  return seats.length === DEFAULT_SEATS.length && DEFAULT_SEATS.every((s) => seats.includes(s));
}

/** The roles that may be added as a seat: the workspace's roles from `info`, never the `orchestrator` (it rules), not already seated. */
export function addable(roles: readonly string[], seats: readonly string[]): string[] {
  return roles.filter((r) => seatForm(r) && r !== 'orchestrator' && !seats.includes(r)).sort();
}

export type Estimate = { low: number; high: number; cap: number | null; source: string };

/** `app.council_estimate`'s reply, checked, or `null`. */
export function estimateOf(raw: unknown): Estimate | null {
  const r = (raw ?? null) as Record<string, unknown> | null;
  if (!r || typeof r !== 'object') return null;
  const low = nat(r.low);
  const high = nat(r.high);
  if (low === null || high === null || high < low) return null;
  const cap = r.cap === null || r.cap === undefined ? null : nat(r.cap);
  return { low, high, cap, source: str(r.source, 120) ?? '' };
}

/** Tokens as the sheet says them: `18k`, `1.2M`. */
export function tokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(n >= 10_000_000 ? 0 : 1)}M`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k`;
  return String(n);
}

/** The estimate's line on the sheet: a range of input tokens, the rounds it counts and where the figures come from; the ceiling if set. */
export function estimateLine(e: Estimate): string {
  const cap = e.cap ? `; the Council token ceiling is ${tokens(e.cap)}` : '';
  return `Estimated: ~${tokens(e.low)}–${tokens(e.high)} input tokens for two rounds${e.source ? ` (${e.source})` : ''}${cap}`;
}
