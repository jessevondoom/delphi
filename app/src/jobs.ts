// Starting a job by hand from the app (spec 143 §2.8 items 2 and 3, slice F part 3). Three jobs the bridge can serve have a
// button: rebuilding the due topic pages, a consolidation pass, and checking the claims that wait for the validator. Each button
// first asks the daemon what the job would meet (`bridge.preflight`), shows the job's mode and what was spent today, and starts
// the job as the operator's (origin `command`). Past the daily cap it passes only after the operator types back a word the app
// chose, in a dialog in this window; past the ceiling nothing runs. Pure: the screen draws, the tests are here.
import type { Request } from './requests.ts';
import type { Conn } from './types.ts';

/** The jobs this app can start, by the daemon's job name (`delphi_engine::daemon_notice::Job`). */
export const JOBS = ['pages', 'consolidation', 'validation'] as const;
export type Job = (typeof JOBS)[number];

/** What each button says, and the command at a terminal that does the same. */
export const JOB_WORDS: Record<Job, { title: string; does: string; command: string }> = {
  pages: { title: 'Rebuild the due topic pages', does: 'The writer rebuilds every topic page that is due, one after another, and stops at the first limit.', command: 'delphi pages rebuild --due' },
  consolidation: { title: 'Consolidate memory now', does: 'One consolidation pass over the roles’ notes, whether or not one ran today.', command: 'delphi memory consolidate' },
  validation: { title: 'Check waiting claims', does: 'The validator checks up to 20 claims that wait, one after another, and stops at the first limit.', command: 'delphi kb validate --pending' },
};

/** What the daemon's preflight answers (`Preflight::to_json` with the job's mode). */
export type Usage = { calls_today: number; tokens_today: number; daily_calls: number; daily_tokens: number };
export type Preflight = { admission: string; mode?: string; bridged?: boolean; usage?: Usage };

const num = (x: unknown): number => (typeof x === 'number' && Number.isFinite(x) ? x : 0);

/** The daemon's preflight, read defensively. */
export function parsePreflight(body: unknown): Preflight {
  const b = (body ?? {}) as Record<string, unknown>;
  const u = b.usage as Record<string, unknown> | undefined;
  return {
    admission: typeof b.admission === 'string' ? b.admission : 'unknown',
    mode: typeof b.mode === 'string' ? b.mode : undefined,
    bridged: typeof b.bridged === 'boolean' ? b.bridged : undefined,
    usage: u && typeof u === 'object' ? { calls_today: num(u.calls_today), tokens_today: num(u.tokens_today), daily_calls: num(u.daily_calls), daily_tokens: num(u.daily_tokens) } : undefined,
  };
}

/** The job's mode in words: how it runs by itself (`[bridge.jobs]`), or that the bridge does not serve it. */
export function modeWords(p: Preflight): string {
  if (p.bridged === false || p.admission === 'not_bridged') return 'not through the bridge: its own switches decide';
  switch (p.mode) {
    case 'auto': return 'auto: runs by itself while the daemon is idle, and by hand';
    case 'manual': return 'manual: runs only when you start it';
    case 'off': return 'off: does not run through the bridge';
    default: return '';
  }
}

/** What was spent today on the credential that would serve the job, against the daily cap. */
export const spentWords = (u: Usage | undefined): string => (u ? `today: ${u.calls_today} of ${u.daily_calls} calls, ${u.tokens_today.toLocaleString('en-US')} of ${u.daily_tokens.toLocaleString('en-US')} tokens` : '');

/** What the button can do now. `confirm`: only after the typed word; `none`: it is refused, with the reason. */
export type Can = { can: 'start' | 'confirm' | 'none'; why: string };
export function whatCanRun(p: Preflight): Can {
  switch (p.admission) {
    case 'admit': case 'not_bridged': return { can: 'start', why: '' };
    case 'confirm': return { can: 'confirm', why: 'Today’s limit is reached. Starting it anyway needs you to type the word shown.' };
    case 'ceiling': return { can: 'none', why: 'The ceiling for today is reached. Nothing passes it.' };
    case 'off': return { can: 'none', why: 'It is off: [bridge.jobs] in config.toml says so.' };
    case 'quota': return { can: 'none', why: 'The subscription’s quota is spent.' };
    case 'no_route': return { can: 'none', why: 'No model can serve it now.' };
    default: return { can: 'none', why: 'The daemon did not say whether it can run.' };
  }
}

/** The words the dialog picks from: short and plain, so they are typed, not pasted from somewhere. */
const WORDS = ['harbour', 'lantern', 'meadow', 'pebble', 'thistle', 'walnut', 'kestrel', 'saffron', 'quarry', 'beacon', 'juniper', 'oxbow'];
/** A word chosen at random for the dialog. `pick` is for tests. */
export const confirmWord = (pick: () => number = Math.random): string => WORDS[Math.floor(pick() * WORDS.length) % WORDS.length]!;
/** Whether what was typed is the word: exactly it, apart from spaces around it and case. */
export const typedBack = (typed: string, word: string): boolean => typed.trim().toLowerCase() === word;

/** What the bridge is asked for: the preflight, or the job, `confirmed` only after the dialog passed. */
export const preflightRequest = (job: Job): Request => ({ what: 'job.preflight', arg: { job } });
export const startRequest = (job: Job, confirmed: boolean): Request => ({ what: 'job.start', arg: { job, confirmed } });

/** Whether this window may start jobs: attached with a key it proved, and that key holds `jobs`. */
export const canRunJobs = (conn: Conn): boolean => conn.connected && !!conn.paired && (conn.grants ?? []).includes('jobs');

/** What a job that ran answered, in a line: what it did, and what it spent where the daemon says. */
export function resultWords(job: Job, reply: unknown): string {
  const r = (reply ?? {}) as Record<string, unknown>;
  const n = (k: string) => num(r[k]);
  const list = (k: string) => (Array.isArray(r[k]) ? (r[k] as unknown[]).length : 0);
  const stopped = typeof r.stopped === 'string' && r.stopped ? ` Stopped: ${r.stopped}` : '';
  switch (job) {
    case 'pages': return `${list('built')} of ${n('topics')} due pages rebuilt${list('failed') ? `, ${list('failed')} did not land` : ''}.${stopped}`;
    case 'consolidation': return `${n('merged')} merged, ${n('proposed')} proposed, ${n('tokens').toLocaleString('en-US')} tokens.`;
    case 'validation': return `${n('checked')} claims checked.${stopped}`;
  }
}
