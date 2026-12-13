// Research from the front page (spec 138b §18.2 P9; spec 146 row 53, `/research`): a new question, the running research and its
// Cancel. A question is what the operator typed in the front page's search, and nothing else; a cancel is a run's id as the daemon
// made it. The running list carries ids, ages, states and the daemon's fixed labels, never a topic.
import { canAsk, QUESTION_MAX, typedLine, type Request } from './requests.ts';
import type { Conn } from './types.ts';

/** The feature a daemon names when it takes a new question from the app, fenced by the seat (§18.2 P9 item 3). */
export const ASK_FEATURE = 'research_ask.topic';
/** The window's names for the two methods P9 adds (`app/src-tauri/src/bridge.rs`, `window_names`). */
export const RUNNING = 'research.running';
export const CANCEL = 'research.cancel';
/** How many running rows the front page draws: the daemon runs one console research at a time. */
export const RUN_ROWS = 1;

const RUN_ID = /^r-c[0-9a-f]+-[0-9]+$/;
export type Run = { runId: string; ageS: number; state: 'queued' | 'running'; label: string };
const LABELS = ['Research in a project', 'Research in the workspace'];

/** `app.research_running`'s reply, or `null` when any part is not of the daemon's shape (nothing is guessed). */
export function runsOf(reply: unknown): Run[] | null {
  const r = (reply ?? {}) as Record<string, unknown>;
  if (!Array.isArray(r.runs)) return null;
  const out: Run[] = [];
  for (const x of r.runs) {
    const o = (x ?? {}) as Record<string, unknown>;
    if (typeof o.run_id !== 'string' || o.run_id.length > 40 || !RUN_ID.test(o.run_id)) return null;
    if (typeof o.age_s !== 'number' || !Number.isSafeInteger(o.age_s) || o.age_s < 0) return null;
    if (o.state !== 'queued' && o.state !== 'running') return null;
    if (typeof o.label !== 'string' || !LABELS.includes(o.label)) return null;
    out.push({ runId: o.run_id, ageS: o.age_s, state: o.state, label: o.label });
  }
  return out;
}

/** A run's age, in words: `started 12 s ago`, `started 3 min ago`, `started 2 h ago`. */
export function ageWords(s: number): string {
  if (s < 60) return `started ${s} s ago`;
  if (s < 3600) return `started ${Math.floor(s / 60)} min ago`;
  return `started ${Math.floor(s / 3600)} h ago`;
}

/** "Research this": the question the operator typed in the search, alone (no `follows`: it is a new question). */
export function askRequest(typed: string): Request | null {
  const question = typedLine(typed, QUESTION_MAX);
  return question ? { what: 'research.ask', arg: { topic: question } } : null;
}

/** "Cancel": the run's id as the daemon made it, alone. */
export const cancelRequest = (runId: string): Request | null => (RUN_ID.test(runId) && runId.length <= 40 ? { what: 'research.cancel', arg: { run_id: runId } } : null);

/**
 * Why the research controls cannot be offered here: `''` when they can. A daemon that does not name the feature, or either new
 * method, gets the "update the daemon" notice (H3): a method's name alone is no proof of the form the app sends.
 */
export function researchCannot(conn: Conn | null, fixture: boolean): string {
  if (fixture) return 'Sample data: there is no daemon to research with.';
  if (!conn?.connected) return 'Not attached to a daemon.';
  if (!conn.paired) return 'Read-only: run `delphi app` in a terminal to pair this window; until then, use /research in `delphi chat`.';
  if (!canAsk(conn)) return `This app's key does not hold \`request\`: \`delphi app grant ${conn.paired} request\` gives it. Until then, use /research in \`delphi chat\`.`;
  const m = conn.methods;
  if (!Array.isArray(m) || !m.includes(ASK_FEATURE) || !m.includes(RUNNING) || !m.includes(CANCEL)) return 'This daemon must be updated to research from the app: `delphi update`, then restart it. Until then, use /research in `delphi chat`.';
  return '';
}

/** What stands between the operator and a new question once the controls are offered: the seat (a question starts a run). */
export const askSeatWords = (conn: Conn | null): string => (conn?.seat?.state === 'driving' ? '' : 'A new question starts a research run, so it needs the driver seat: press Drive here in the Work view, then come back.');

/** A refusal of a question or a cancel, in this app's words; only fixed shapes of the daemon's text are recognised. */
export function researchRefused(e: unknown): string {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  if (/driver seat|driver_seat/.test(raw)) return 'Refused: a new question needs the driver seat. Press Drive here in the Work view, then try again.';
  if (/already running/.test(raw)) return 'Refused: a research run is already going. Cancel it, or wait for it to end.';
  if (/another mission/.test(raw)) return 'Refused: that run belongs to another mission.';
  if (/not running|no research run is running/.test(raw)) return 'Refused: that run is not running any more.';
  if (/does not hold `request`|no longer holds `request`|`request` grant/.test(raw)) return "Refused: this app's key does not hold `request`.";
  if (/unknown method|is listed under no grant/.test(raw)) return 'Refused: this daemon must be updated to research from the app.';
  return 'Refused: the daemon did not take it.';
}
